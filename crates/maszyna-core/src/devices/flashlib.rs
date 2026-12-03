//! Biblioteka dysków w pamięci flash NOR (Raspberry Pi Pico i podobne).
//!
//! Obszar flasha jest podzielony na bloki po 4 KB (najmniejsza jednostka kasowania):
//!
//! * bloki 0 i 1 – dwie kopie katalogu, zapisywane na przemian; obowiązuje poprawna
//!   kopia o wyższym numerze kolejnym (zanik zasilania w trakcie zapisu katalogu
//!   zostawia starszą, poprawną kopię);
//! * bloki 2.. – dane dysków; każdy dysk zajmuje ciągły ciąg bloków.
//!
//! Katalog (4096 B):
//!
//! | bajty    | zawartość |
//! |----------|-----------|
//! | 0-3      | `M9FS` |
//! | 4        | wersja (1) |
//! | 8-11     | numer kolejny (LE) |
//! | 12-15    | suma kontrolna FNV-1a bajtów 16-4095 (LE) |
//! | 16-17    | liczba bloków obszaru (LE) |
//! | 64-191   | mapa bloków zapisanych (bit = blok ma ważną treść) |
//! | 256-4095 | 60 wpisów po 64 B: nazwa (16 B, 0 = wpis wolny), pierwszy blok (2 B LE), liczba bloków (2 B LE) |
//!
//! Nowo utworzony dysk nie wymaga kasowania flasha: bloki bez bitu w mapie czytają
//! się jako zera. Pierwszy zapis do takiego bloku ustawia bit (zapis katalogu).
//!
//! Zapisy sektorów trafiają do pamięci podręcznej jednego bloku w RAM; blok jest
//! zapisywany do flasha, gdy program sięga do innego bloku, po chwili bezczynności
//! ([`FlashLibrary::idle`]) albo przy [`FlashLibrary::flush`].

use super::disk::{label_from_sector, write_label};
use super::psmfs;
use super::{until_nul, DiskError, DiskRecord, LibraryOp, Storage, DRIVES, LABEL_LEN, LABEL_OFFSET, NAME_LEN, SECTOR_SIZE};

/// Rozmiar bloku kasowania flasha.
pub const BLOCK: usize = 4096;
const SECTORS_PER_BLOCK: u32 = (BLOCK / SECTOR_SIZE) as u32;
/// Pierwszy blok danych.
const DATA_START: u32 = 2;
const MAGIC: &[u8; 4] = b"M9FS";
const VERSION: u8 = 1;
const MAP_OFFSET: usize = 64;
const MAP_BYTES: usize = 128;
/// Największy obsługiwany obszar: 1024 bloki = 4 MB.
pub const MAX_BLOCKS: u32 = (MAP_BYTES * 8) as u32;
const ENTRY_OFFSET: usize = 256;
const ENTRY_SIZE: usize = 64;
/// Największa liczba dysków w bibliotece.
pub const MAX_DISKS: usize = (BLOCK - ENTRY_OFFSET) / ENTRY_SIZE;
/// Czas bezczynności, po którym zmieniony blok trafia do flasha.
pub const FLUSH_DELAY_MS: u32 = 300;

/// Obszar pamięci flash przeznaczony na bibliotekę.
pub trait Flash {
    /// Rozmiar obszaru w bajtach (wielokrotność [`BLOCK`]).
    fn size(&self) -> u32;
    /// Czyta bajty spod przesunięcia `offset` w obszarze.
    fn read(&mut self, offset: u32, buf: &mut [u8]);
    /// Kasuje blok spod przesunięcia `offset` (wielokrotność [`BLOCK`]) i zapisuje go danymi.
    fn write_block(&mut self, offset: u32, data: &[u8; BLOCK]) -> bool;
}

/// Dysk wbudowany w oprogramowanie (np. z interpreterem BASIC). Tworzony przy pierwszym
/// starcie; przy kolejnych jego początek jest odświeżany z obrazu (z zachowaniem
/// etykiety), więc nowa wersja oprogramowania przynosi nową wersję programu, a dane
/// zapisane dalej na dysku zostają.
///
/// Obraz dysku PS/M (zbudowany przez [`psmfs`](super::psmfs) i zamknięty
/// [`psmfs::seal`]) jest odświeżany plikami: nowy system i zmienione pliki obrazu
/// trafiają na dysk, pliki użytkownika zostają ([`psmfs::refresh`]).
pub struct Builtin {
    pub name: &'static [u8],
    pub image: &'static [u8],
    pub kb: u32,
}

#[derive(Clone, Copy, Default)]
struct Entry {
    start: u16,
    blocks: u16,
}

pub struct FlashLibrary<F: Flash> {
    pub flash: F,
    dir: [u8; BLOCK],
    /// Kopia katalogu (0 lub 1), w której jest aktualna wersja.
    dir_copy: u32,
    blocks: u32,
    cache: [u8; BLOCK],
    cache_block: Option<u32>,
    dirty: bool,
    last_write_ms: u32,
    /// Numer wpisu katalogu podłączonego do napędu.
    drives: [Option<u8>; DRIVES as usize],
}

fn fnv(data: &[u8]) -> u32 {
    let mut h: u32 = 0x811C_9DC5;
    for &b in data {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn le16(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}

fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// Sprawdza i normalizuje nazwę dysku: 1-15 znaków `A-Z 0-9 _ -` (małe litery zamieniane).
fn normalize(raw: &[u8]) -> Result<[u8; 16], DiskError> {
    let mut s = until_nul(raw);
    while let [b' ', rest @ ..] = s {
        s = rest;
    }
    while let [rest @ .., b' '] = s {
        s = rest;
    }
    if s.is_empty() || s.len() > NAME_LEN {
        return Err(DiskError::Invalid);
    }
    let mut n = [0u8; 16];
    for (i, &c) in s.iter().enumerate() {
        let c = c.to_ascii_uppercase();
        if !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_' || c == b'-') {
            return Err(DiskError::Invalid);
        }
        n[i] = c;
    }
    Ok(n)
}

impl<F: Flash> FlashLibrary<F> {
    /// Otwiera bibliotekę; jeśli flash nie zawiera poprawnego katalogu, zakłada pustą.
    /// Następnie tworzy lub odświeża dyski wbudowane.
    pub fn open(flash: F, builtins: &[Builtin]) -> Self {
        let blocks = (flash.size() / BLOCK as u32).min(MAX_BLOCKS);
        let mut lib = FlashLibrary {
            flash,
            dir: [0; BLOCK],
            dir_copy: 1,
            blocks,
            cache: [0; BLOCK],
            cache_block: None,
            dirty: false,
            last_write_ms: 0,
            drives: [None; DRIVES as usize],
        };
        if !lib.load_dir() {
            lib.format();
        }
        for b in builtins {
            lib.install(b);
        }
        lib
    }

    /// Wczytuje nowszą poprawną kopię katalogu.
    fn load_dir(&mut self) -> bool {
        let mut best: Option<(u32, u32)> = None;
        for copy in 0..2 {
            self.flash.read(copy * BLOCK as u32, &mut self.cache);
            let c = &self.cache;
            let ok = &c[0..4] == MAGIC
                && c[4] == VERSION
                && le32(&c[12..16]) == fnv(&c[16..])
                && le16(&c[16..18]) as u32 == self.blocks;
            if ok {
                let seq = le32(&c[8..12]);
                if best.is_none_or(|(s, _)| seq.wrapping_sub(s) as i32 > 0) {
                    best = Some((seq, copy));
                }
            }
        }
        let Some((_, copy)) = best else {
            return false;
        };
        self.flash.read(copy * BLOCK as u32, &mut self.dir);
        self.dir_copy = copy;
        true
    }

    /// Zakłada pusty katalog (dane dysków przepadają).
    pub fn format(&mut self) {
        self.dir = [0; BLOCK];
        self.dir[0..4].copy_from_slice(MAGIC);
        self.dir[4] = VERSION;
        self.dir[16..18].copy_from_slice(&(self.blocks as u16).to_le_bytes());
        self.drives = [None; DRIVES as usize];
        self.cache_block = None;
        self.dirty = false;
        self.save_dir();
    }

    /// Zapisuje katalog do drugiej kopii z numerem kolejnym większym o 1.
    fn save_dir(&mut self) -> bool {
        let seq = le32(&self.dir[8..12]).wrapping_add(1);
        self.dir[8..12].copy_from_slice(&seq.to_le_bytes());
        let sum = fnv(&self.dir[16..]);
        self.dir[12..16].copy_from_slice(&sum.to_le_bytes());
        let copy = 1 - self.dir_copy;
        let ok = self.flash.write_block(copy * BLOCK as u32, &self.dir);
        if ok {
            self.dir_copy = copy;
        }
        ok
    }

    fn entry_bytes(&self, i: usize) -> &[u8] {
        &self.dir[ENTRY_OFFSET + i * ENTRY_SIZE..ENTRY_OFFSET + (i + 1) * ENTRY_SIZE]
    }

    fn entry_name(&self, i: usize) -> &[u8] {
        until_nul(&self.entry_bytes(i)[0..16])
    }

    fn entry(&self, i: usize) -> Option<Entry> {
        let e = self.entry_bytes(i);
        if e[0] == 0 {
            return None;
        }
        Some(Entry { start: le16(&e[16..18]), blocks: le16(&e[18..20]) })
    }

    fn find(&self, name: &[u8; 16]) -> Option<usize> {
        (0..MAX_DISKS).find(|&i| self.entry(i).is_some() && self.entry_name(i) == until_nul(name))
    }

    fn mapped(&self, block: u32) -> bool {
        let b = block as usize;
        self.dir[MAP_OFFSET + b / 8] & (1 << (b % 8)) != 0
    }

    fn set_mapped(&mut self, block: u32, on: bool) {
        let b = block as usize;
        let m = &mut self.dir[MAP_OFFSET + b / 8];
        if on {
            *m |= 1 << (b % 8);
        } else {
            *m &= !(1 << (b % 8));
        }
    }

    /// Pierwszy wolny ciąg `n` bloków.
    fn allocate(&self, n: u32) -> Option<u32> {
        let mut start = DATA_START;
        loop {
            if start + n > self.blocks {
                return None;
            }
            // pierwszy dysk, który nachodzi na [start, start+n)
            let clash = (0..MAX_DISKS)
                .filter_map(|i| self.entry(i))
                .filter(|e| (e.start as u32) < start + n && start < e.start as u32 + e.blocks as u32)
                .map(|e| e.start as u32 + e.blocks as u32)
                .max();
            match clash {
                None => return Some(start),
                Some(end) => start = end,
            }
        }
    }

    /// Wolne miejsce w KB (suma, nie największy ciągły obszar).
    pub fn free_kb(&self) -> u32 {
        let used: u32 = (0..MAX_DISKS).filter_map(|i| self.entry(i)).map(|e| e.blocks as u32).sum();
        (self.blocks.saturating_sub(DATA_START) - used) * (BLOCK as u32 / 1024)
    }

    /// Tworzy dysk; zwraca numer wpisu.
    fn create(&mut self, name: &[u8; 16], sectors: u32, label: &[u8]) -> Result<usize, DiskError> {
        if self.find(name).is_some() {
            return Err(DiskError::Exists);
        }
        let n = sectors.div_ceil(SECTORS_PER_BLOCK);
        if n == 0 || n > u16::MAX as u32 {
            return Err(DiskError::Invalid);
        }
        let slot = (0..MAX_DISKS).find(|&i| self.entry(i).is_none()).ok_or(DiskError::Io)?;
        let start = self.allocate(n).ok_or(DiskError::Io)?;
        self.flush();
        if self.cache_block.is_some_and(|b| b >= start && b < start + n) {
            self.cache_block = None;
        }
        for b in start..start + n {
            self.set_mapped(b, false);
        }
        let e = &mut self.dir[ENTRY_OFFSET + slot * ENTRY_SIZE..ENTRY_OFFSET + (slot + 1) * ENTRY_SIZE];
        e.fill(0);
        e[0..16].copy_from_slice(name);
        e[16..18].copy_from_slice(&(start as u16).to_le_bytes());
        e[18..20].copy_from_slice(&(n as u16).to_le_bytes());
        if !self.save_dir() {
            return Err(DiskError::Io);
        }
        if !label.is_empty() {
            let mut sec = [0u8; SECTOR_SIZE];
            write_label(&mut sec, label);
            if !self.write_entry(slot, 0, &sec) {
                return Err(DiskError::Io);
            }
        }
        Ok(slot)
    }

    fn delete(&mut self, name: &[u8; 16]) -> Result<(), DiskError> {
        let i = self.find(name).ok_or(DiskError::NotFound)?;
        if self.drives.contains(&Some(i as u8)) {
            return Err(DiskError::Busy);
        }
        let e = self.entry(i).unwrap();
        self.flush();
        if let Some(b) = self.cache_block {
            if b >= e.start as u32 && b < e.start as u32 + e.blocks as u32 {
                self.cache_block = None;
            }
        }
        self.dir[ENTRY_OFFSET + i * ENTRY_SIZE..ENTRY_OFFSET + (i + 1) * ENTRY_SIZE].fill(0);
        if self.save_dir() {
            Ok(())
        } else {
            Err(DiskError::Io)
        }
    }

    /// Tworzy dysk wbudowany albo odświeża jego początek z obrazu.
    fn install(&mut self, b: &Builtin) {
        let Ok(name) = normalize(b.name) else { return };
        let i = match self.find(&name) {
            Some(i) => {
                if psmfs::is_psm(b.image) {
                    let r = psmfs::refresh(&mut EntryDisk { lib: self, i }, b.image);
                    self.flush();
                    if r != psmfs::Refresh::NotPsm {
                        return;
                    }
                }
                i
            }
            None => match self.create(&name, b.kb * 2, &[]) {
                Ok(i) => i,
                Err(_) => return,
            },
        };
        let e = self.entry(i).unwrap();
        let len = b.image.len().min(e.blocks as usize * BLOCK);
        let mut label = [0u8; LABEL_LEN + 1];
        let mut keep_label = false;
        for (k, chunk) in b.image[..len].chunks(SECTOR_SIZE).enumerate() {
            let mut sec = [0u8; SECTOR_SIZE];
            self.read_entry(i, k as u32, &mut sec);
            if k == 0 {
                // etykieta nadana przez użytkownika zostaje
                let l = label_from_sector(&sec);
                if !l.is_empty() {
                    label[..l.len()].copy_from_slice(l);
                    keep_label = true;
                }
            }
            let mut new = sec;
            new[..chunk.len()].copy_from_slice(chunk);
            if k == 0 && keep_label {
                new[LABEL_OFFSET..LABEL_OFFSET + LABEL_LEN + 1].copy_from_slice(&label);
            }
            if new != sec {
                self.write_entry(i, k as u32, &new);
            }
        }
        self.flush();
    }

    /// Przelicza sektor dysku na (blok, przesunięcie w bloku).
    fn locate(&self, i: usize, lba: u32) -> Option<(u32, usize)> {
        let e = self.entry(i)?;
        if lba >= e.blocks as u32 * SECTORS_PER_BLOCK {
            return None;
        }
        let block = e.start as u32 + lba / SECTORS_PER_BLOCK;
        Some((block, (lba % SECTORS_PER_BLOCK) as usize * SECTOR_SIZE))
    }

    fn read_entry(&mut self, i: usize, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool {
        let Some((block, off)) = self.locate(i, lba) else {
            return false;
        };
        if self.cache_block == Some(block) {
            buf.copy_from_slice(&self.cache[off..off + SECTOR_SIZE]);
        } else if self.mapped(block) {
            self.flash.read(block * BLOCK as u32 + off as u32, buf);
        } else {
            buf.fill(0);
        }
        true
    }

    fn write_entry(&mut self, i: usize, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool {
        let Some((block, off)) = self.locate(i, lba) else {
            return false;
        };
        if self.cache_block != Some(block) {
            if !self.flush() {
                return false;
            }
            if self.mapped(block) {
                self.flash.read(block * BLOCK as u32, &mut self.cache);
            } else {
                self.cache.fill(0);
            }
            self.cache_block = Some(block);
        }
        if self.cache[off..off + SECTOR_SIZE] != buf[..] {
            self.cache[off..off + SECTOR_SIZE].copy_from_slice(buf);
            self.dirty = true;
        }
        true
    }

    /// Zapisuje zmieniony blok z pamięci podręcznej do flasha.
    pub fn flush(&mut self) -> bool {
        let Some(block) = self.cache_block else {
            return true;
        };
        if !self.dirty {
            return true;
        }
        if !self.flash.write_block(block * BLOCK as u32, &self.cache) {
            return false;
        }
        self.dirty = false;
        if !self.mapped(block) {
            self.set_mapped(block, true);
            return self.save_dir();
        }
        true
    }

    /// Wywoływane regularnie przez platformę: po [`FLUSH_DELAY_MS`] bez zapisów zmieniony
    /// blok trafia do flasha. `now_ms` – czas w milisekundach (może się przekręcać).
    pub fn idle(&mut self, now_ms: u32) {
        if !self.dirty {
            self.last_write_ms = now_ms;
        } else if now_ms.wrapping_sub(self.last_write_ms) >= FLUSH_DELAY_MS {
            self.flush();
        }
    }

    /// Czy w pamięci podręcznej czekają dane do zapisu.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Podłącza dysk o podanej nazwie do napędu.
    pub fn mount(&mut self, drive: u8, name: &[u8]) -> Result<(), DiskError> {
        let name = normalize(name)?;
        if drive >= DRIVES {
            return Err(DiskError::Invalid);
        }
        let i = self.find(&name).ok_or(DiskError::NotFound)?;
        if let Some(d) = self.drives.iter().position(|&x| x == Some(i as u8)) {
            if d != drive as usize {
                return Err(DiskError::Busy);
            }
        }
        self.drives[drive as usize] = Some(i as u8);
        Ok(())
    }

    fn drive_entry(&self, drive: u8) -> Option<usize> {
        self.drives.get(drive as usize).copied().flatten().map(|i| i as usize)
    }

    /// Numery wpisów posortowane według nazw.
    fn sorted(&self) -> ([u8; MAX_DISKS], usize) {
        let mut idx = [0u8; MAX_DISKS];
        let mut n = 0;
        for i in 0..MAX_DISKS {
            if self.entry(i).is_some() {
                idx[n] = i as u8;
                n += 1;
            }
        }
        for a in 1..n {
            let mut b = a;
            while b > 0 && self.entry_name(idx[b - 1] as usize) > self.entry_name(idx[b] as usize) {
                idx.swap(b - 1, b);
                b -= 1;
            }
        }
        (idx, n)
    }
}

/// Dysk z biblioteki widziany jako ciąg sektorów (dla [`psmfs`]).
struct EntryDisk<'a, F: Flash> {
    lib: &'a mut FlashLibrary<F>,
    i: usize,
}

impl<F: Flash> psmfs::Sectors for EntryDisk<'_, F> {
    fn read(&mut self, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool {
        self.lib.read_entry(self.i, lba, buf)
    }
    fn write(&mut self, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool {
        self.lib.write_entry(self.i, lba, buf)
    }
}

impl<F: Flash> Storage for FlashLibrary<F> {
    fn sectors(&self, drive: u8) -> u32 {
        self.drive_entry(drive).and_then(|i| self.entry(i)).map_or(0, |e| e.blocks as u32 * SECTORS_PER_BLOCK)
    }

    fn read_sector(&mut self, drive: u8, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool {
        self.drive_entry(drive).is_some_and(|i| self.read_entry(i, lba, buf))
    }

    fn write_sector(&mut self, drive: u8, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool {
        self.drive_entry(drive).is_some_and(|i| self.write_entry(i, lba, buf))
    }

    fn drive_name(&self, drive: u8, name: &mut [u8; 16]) -> bool {
        match self.drive_entry(drive) {
            Some(i) => {
                name.copy_from_slice(&self.entry_bytes(i)[0..16]);
                true
            }
            None => false,
        }
    }

    fn library(&mut self, op: LibraryOp, rec: &mut DiskRecord) -> Result<(), DiskError> {
        match op {
            LibraryOp::Entry(n) => {
                let (idx, count) = self.sorted();
                if n as usize >= count {
                    return Err(DiskError::NotFound);
                }
                let i = idx[n as usize] as usize;
                let e = self.entry(i).unwrap();
                let mut sec = [0u8; SECTOR_SIZE];
                self.read_entry(i, 0, &mut sec);
                *rec = DiskRecord::default();
                rec.name.copy_from_slice(&self.entry_bytes(i)[0..16]);
                rec.set_label(label_from_sector(&sec));
                rec.sectors = e.blocks as u32 * SECTORS_PER_BLOCK;
                rec.drive = self.drives.iter().position(|&x| x == Some(i as u8)).map_or(0xFF, |d| d as u8);
                Ok(())
            }
            LibraryOp::Create => {
                let name = normalize(&rec.name)?;
                let label = rec.label;
                self.create(&name, rec.sectors, until_nul(&label)).map(|_| ())
            }
            LibraryOp::Delete => {
                let name = normalize(&rec.name)?;
                self.delete(&name)
            }
            LibraryOp::Mount(d) => self.mount(d, &rec.name),
            LibraryOp::Unmount(d) => match self.drives.get_mut(d as usize) {
                Some(x @ Some(_)) => {
                    *x = None;
                    Ok(())
                }
                Some(None) => Err(DiskError::NoMedia),
                None => Err(DiskError::Invalid),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec;
    use std::vec::Vec;

    struct RamFlash {
        mem: Vec<u8>,
        erases: usize,
    }

    impl RamFlash {
        fn new(kb: usize) -> Self {
            RamFlash { mem: vec![0xFF; kb * 1024], erases: 0 }
        }
    }

    impl Flash for &mut RamFlash {
        fn size(&self) -> u32 {
            self.mem.len() as u32
        }
        fn read(&mut self, offset: u32, buf: &mut [u8]) {
            let o = offset as usize;
            buf.copy_from_slice(&self.mem[o..o + buf.len()]);
        }
        fn write_block(&mut self, offset: u32, data: &[u8; BLOCK]) -> bool {
            let o = offset as usize;
            self.mem[o..o + BLOCK].copy_from_slice(data);
            self.erases += 1;
            true
        }
    }

    fn rec(name: &[u8], kb: u32, label: &[u8]) -> DiskRecord {
        let mut r = DiskRecord::default();
        r.set_name(name);
        r.set_label(label);
        r.sectors = kb * 2;
        r
    }

    static IMG: [u8; 1000] = {
        let mut a = [7u8; 1000];
        a[0] = b'M';
        a[1] = b'9';
        a
    };
    const BASIC: Builtin = Builtin { name: b"BASIC", image: &IMG, kb: 64 };

    #[test]
    fn create_write_survives_reopen() {
        let mut f = RamFlash::new(256);
        {
            let mut lib = FlashLibrary::open(&mut f, &[BASIC]);
            let mut r = rec(b"dane", 22, b"Moje dane");
            lib.library(LibraryOp::Create, &mut r).unwrap();
            assert_eq!(lib.library(LibraryOp::Create, &mut r), Err(DiskError::Exists));
            lib.library(LibraryOp::Mount(1), &mut r).unwrap();
            assert_eq!(lib.sectors(1), 48); // 22 KB zaokrąglone do 24 KB
            let mut sec = [0u8; SECTOR_SIZE];
            assert!(lib.read_sector(1, 5, &mut sec));
            assert!(sec.iter().all(|&b| b == 0), "nowy dysk czyta się jako zera");
            sec.fill(0x5A);
            assert!(lib.write_sector(1, 5, &sec));
            assert!(lib.write_sector(1, 47, &sec));
            assert!(!lib.write_sector(1, 48, &sec));
            lib.flush();
        }
        let mut lib = FlashLibrary::open(&mut f, &[BASIC]);
        let mut r = DiskRecord::default();
        lib.library(LibraryOp::Entry(1), &mut r).unwrap();
        assert_eq!(r.name_str(), b"DANE");
        assert_eq!(r.label_str(), b"Moje dane");
        assert_eq!(r.drive, 0xFF);
        lib.library(LibraryOp::Mount(2), &mut r).unwrap();
        let mut sec = [0u8; SECTOR_SIZE];
        lib.read_sector(2, 47, &mut sec);
        assert!(sec.iter().all(|&b| b == 0x5A));
        lib.read_sector(2, 4, &mut sec);
        assert!(sec.iter().all(|&b| b == 0));
        // BASIC wbudowany
        lib.library(LibraryOp::Entry(0), &mut r).unwrap();
        assert_eq!(r.name_str(), b"BASIC");
        lib.mount(0, b"BASIC").unwrap();
        lib.read_sector(0, 1, &mut sec);
        assert_eq!(&sec[..1000 - 512], &IMG[512..]);
        assert_eq!(lib.library(LibraryOp::Mount(3), &mut rec(b"BASIC", 0, b"")), Err(DiskError::Busy));
    }

    #[test]
    fn delete_and_reuse_space() {
        let mut f = RamFlash::new(64); // 16 bloków, 14 na dane
        let mut lib = FlashLibrary::open(&mut f, &[]);
        assert_eq!(lib.free_kb(), 56);
        lib.library(LibraryOp::Create, &mut rec(b"A", 24, b"")).unwrap();
        lib.library(LibraryOp::Create, &mut rec(b"B", 24, b"")).unwrap();
        assert_eq!(lib.library(LibraryOp::Create, &mut rec(b"C", 12, b"")), Err(DiskError::Io));
        lib.mount(0, b"A").unwrap();
        let mut sec = [0x33u8; SECTOR_SIZE];
        lib.write_sector(0, 0, &sec);
        assert_eq!(lib.library(LibraryOp::Delete, &mut rec(b"A", 0, b"")), Err(DiskError::Busy));
        lib.library(LibraryOp::Unmount(0), &mut rec(b"", 0, b"")).unwrap();
        lib.library(LibraryOp::Delete, &mut rec(b"a", 0, b"")).unwrap();
        lib.library(LibraryOp::Create, &mut rec(b"C", 24, b"")).unwrap();
        lib.mount(0, b"C").unwrap();
        lib.read_sector(0, 0, &mut sec);
        assert!(sec.iter().all(|&b| b == 0), "nowy dysk w miejscu starego czyta się jako zera");
        assert_eq!(lib.library(LibraryOp::Create, &mut rec(b"zly!", 4, b"")), Err(DiskError::Invalid));
    }

    #[test]
    fn writes_are_batched_and_survive_torn_directory() {
        let mut f = RamFlash::new(128);
        {
            let mut lib = FlashLibrary::open(&mut f, &[]);
            lib.library(LibraryOp::Create, &mut rec(b"X", 8, b"")).unwrap();
            lib.mount(0, b"X").unwrap();
            let sec = [1u8; SECTOR_SIZE];
            for lba in 0..8 {
                lib.write_sector(0, lba, &sec);
            }
            lib.idle(0);
            lib.idle(FLUSH_DELAY_MS - 1);
            assert!(lib.is_dirty());
            lib.idle(FLUSH_DELAY_MS + 5);
            assert!(!lib.is_dirty());
        }
        let erases = f.erases;
        // format + create + 1 blok danych + katalog z mapą
        assert_eq!(erases, 4);
        // uszkodzona nowsza kopia katalogu: obowiązuje starsza (dysk istnieje, mapa bez bitu)
        let newest = if f.mem[8] > f.mem[BLOCK + 8] { 0 } else { BLOCK };
        f.mem[newest + 300] ^= 0xFF;
        let mut lib = FlashLibrary::open(&mut f, &[]);
        lib.mount(0, b"X").unwrap();
        let mut sec = [9u8; SECTOR_SIZE];
        lib.read_sector(0, 0, &mut sec);
        assert!(sec.iter().all(|&b| b == 0));
    }

    #[test]
    fn builtin_refresh_keeps_label_and_data() {
        let mut f = RamFlash::new(256);
        {
            let mut lib = FlashLibrary::open(&mut f, &[BASIC]);
            lib.mount(0, b"BASIC").unwrap();
            let mut sec = [0u8; SECTOR_SIZE];
            lib.read_sector(0, 0, &mut sec);
            write_label(&mut sec, b"MOJ BASIC");
            lib.write_sector(0, 0, &sec);
            lib.write_sector(0, 100, &[0x44; SECTOR_SIZE]);
            lib.flush();
        }
        static IMG2: [u8; 600] = [8u8; 600];
        let new = Builtin { name: b"BASIC", image: &IMG2, kb: 64 };
        let mut lib = FlashLibrary::open(&mut f, &[new]);
        lib.mount(0, b"BASIC").unwrap();
        let mut sec = [0u8; SECTOR_SIZE];
        lib.read_sector(0, 0, &mut sec);
        assert_eq!(label_from_sector(&sec), b"MOJ BASIC");
        assert_eq!(sec[0], 8);
        lib.read_sector(0, 1, &mut sec);
        assert_eq!(sec[0], 8);
        assert_eq!(sec[100], 7, "bajty za nowym obrazem nie są ruszane");
        lib.read_sector(0, 100, &mut sec);
        assert!(sec.iter().all(|&b| b == 0x44));
    }
}
