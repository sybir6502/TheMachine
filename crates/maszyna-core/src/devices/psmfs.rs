//! System plików PS/M bez alokacji (opis formatu: docs/SYSTEM.md).
//!
//! Służy do budowania obrazów dysków PS/M wbudowanych w oprogramowanie (np. Pico) i do
//! odświeżania takich dysków po aktualizacji oprogramowania: nowy system i nowe wersje
//! dołączonych plików trafiają na dysk, a pliki użytkownika i etykieta zostają.
//! Narzędzia na PC (`maszyna fs`) mają własną implementację w `maszyna-host`.

use super::disk::write_label;
use super::SECTOR_SIZE;

/// Adres ładowania i startu systemu.
pub const LOAD: u16 = 0xC000;
/// Pierwszy sektor bloków danych.
pub const DSTART: u32 = 32;
/// Rozmiar bloku danych.
pub const BLOCK: usize = 2048;
const SPB: u32 = (BLOCK / SECTOR_SIZE) as u32;
/// Rozmiar rekordu.
pub const RECORD: usize = 128;
/// Liczba wpisów katalogu.
pub const NDIR: usize = 128;
const DIR_BLOCKS: u32 = 2;
const DIR_BYTES: usize = NDIR * 32;
/// Największa liczba bloków na dysku.
pub const MAX_BLOCKS: u32 = 2048;
const EXTENT_RECORDS: u32 = 128;
const FREE: u8 = 0xE5;
const CTRL_Z: u8 = 0x1A;
/// Suma kontrolna obrazu wbudowanego (bajty 0x3C-0x3F sektora 0): pozwala pominąć
/// odświeżanie, gdy oprogramowanie się nie zmieniło.
const SUM_OFFSET: usize = 0x3C;

/// Dysk widziany jako ciąg sektorów 512 B.
pub trait Sectors {
    fn read(&mut self, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool;
    fn write(&mut self, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool;
}

/// Obraz dysku w pamięci.
pub struct Image<'a>(pub &'a mut [u8]);

impl Sectors for Image<'_> {
    fn read(&mut self, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool {
        let o = lba as usize * SECTOR_SIZE;
        match self.0.get(o..o + SECTOR_SIZE) {
            Some(s) => {
                buf.copy_from_slice(s);
                true
            }
            None => false,
        }
    }
    fn write(&mut self, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool {
        let o = lba as usize * SECTOR_SIZE;
        match self.0.get_mut(o..o + SECTOR_SIZE) {
            Some(s) => {
                s.copy_from_slice(buf);
                true
            }
            None => false,
        }
    }
}

/// Obraz tylko do odczytu, być może obcięty: sektory za końcem danych czytają się jako zera.
struct Source<'a>(&'a [u8]);

impl Source<'_> {
    fn sector(&self, lba: u32) -> [u8; SECTOR_SIZE] {
        let mut s = [0u8; SECTOR_SIZE];
        let o = lba as usize * SECTOR_SIZE;
        if o < self.0.len() {
            let end = self.0.len().min(o + SECTOR_SIZE);
            s[..end - o].copy_from_slice(&self.0[o..end]);
        }
        s
    }
}

impl Sectors for Source<'_> {
    fn read(&mut self, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool {
        *buf = self.sector(lba);
        true
    }
    fn write(&mut self, _: u32, _: &[u8; SECTOR_SIZE]) -> bool {
        false
    }
}

fn be16(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}

/// Suma FNV-1a.
pub fn checksum(data: &[u8]) -> u32 {
    let mut h: u32 = 0x811C_9DC5;
    for &b in data {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// Nazwa w formacie katalogu (8 + 3 znaki, wielkie litery, spacje); `None` – zła nazwa.
pub fn fcb_name(name: &[u8]) -> Option<[u8; 11]> {
    let (base, ext) = match name.iter().rposition(|&c| c == b'.') {
        Some(p) => (&name[..p], &name[p + 1..]),
        None => (name, &name[name.len()..]),
    };
    let ok = |s: &[u8]| s.iter().all(|&c| c.is_ascii_graphic() && !b".:;,=<>|[]*?/".contains(&c));
    if base.is_empty() || base.len() > 8 || ext.len() > 3 || !ok(base) || !ok(ext) {
        return None;
    }
    let mut n = [b' '; 11];
    for (d, s) in n.iter_mut().zip(base) {
        *d = s.to_ascii_uppercase();
    }
    for (d, s) in n[8..].iter_mut().zip(ext) {
        *d = s.to_ascii_uppercase();
    }
    Some(n)
}

/// Katalog dysku PS/M wczytany do pamięci.
pub struct Dir {
    buf: [u8; DIR_BYTES],
    blocks: u32,
}

impl Dir {
    /// Wczytuje katalog; `None`, jeśli dysk nie jest sformatowany dla PS/M.
    pub fn load<D: Sectors>(d: &mut D) -> Option<Dir> {
        let mut s = [0u8; SECTOR_SIZE];
        if !d.read(0, &mut s) || &s[0x30..0x34] != b"PSM1" || be16(&s[0x34..]) as u32 != DSTART {
            return None;
        }
        let mut dir = Dir { buf: [0; DIR_BYTES], blocks: (be16(&s[0x36..]) as u32).min(MAX_BLOCKS) };
        for (k, chunk) in dir.buf.chunks_mut(SECTOR_SIZE).enumerate() {
            if !d.read(DSTART + k as u32, &mut s) {
                return None;
            }
            chunk.copy_from_slice(&s);
        }
        Some(dir)
    }

    /// Zapisuje katalog (sektory bez zmian też – urządzenie może pominąć niezmienione).
    pub fn save<D: Sectors>(&self, d: &mut D) -> bool {
        self.buf.chunks(SECTOR_SIZE).enumerate().all(|(k, chunk)| d.write(DSTART + k as u32, chunk.try_into().unwrap()))
    }

    fn entry(&self, i: usize) -> &[u8] {
        &self.buf[i * 32..i * 32 + 32]
    }

    fn used(&self, i: usize) -> bool {
        self.entry(i)[0] < 16
    }

    fn is(&self, i: usize, n: &[u8; 11]) -> bool {
        self.used(i) && self.entry(i)[1..12].iter().zip(n).all(|(a, b)| a & 0x7F == *b)
    }

    fn extent_no(e: &[u8]) -> u32 {
        e[12] as u32 + 32 * e[14] as u32
    }

    /// Nazwy plików (z pierwszych wpisów każdego pliku).
    pub fn names(&self) -> impl Iterator<Item = [u8; 11]> + '_ {
        (0..NDIR).filter(|&i| self.used(i)).filter_map(move |i| {
            let mut n = [0u8; 11];
            for (d, s) in n.iter_mut().zip(&self.entry(i)[1..12]) {
                *d = s & 0x7F;
            }
            // tylko pierwsze wystąpienie nazwy
            (!(0..i).any(|j| self.is(j, &n))).then_some(n)
        })
    }

    /// Długość pliku w rekordach.
    pub fn records(&self, n: &[u8; 11]) -> Option<u32> {
        (0..NDIR)
            .filter(|&i| self.is(i, n))
            .map(|i| Self::extent_no(self.entry(i)) * EXTENT_RECORDS + self.entry(i)[15] as u32)
            .max()
    }

    /// Numer `k`-tego bloku pliku (0 – brak).
    fn file_block(&self, n: &[u8; 11], k: u32) -> u32 {
        (0..NDIR)
            .find(|&i| self.is(i, n) && Self::extent_no(self.entry(i)) == k / 8)
            .map_or(0, |i| be16(&self.entry(i)[16 + 2 * (k % 8) as usize..]) as u32)
    }

    /// Czyta `s`-ty sektor danych pliku (zera, gdy brak bloku).
    fn read_file_sector<D: Sectors>(&self, d: &mut D, n: &[u8; 11], s: u32, buf: &mut [u8; SECTOR_SIZE]) {
        let b = self.file_block(n, s / SPB);
        if b == 0 || b >= self.blocks || !d.read(DSTART + b * SPB + s % SPB, buf) {
            buf.fill(0);
        }
    }

    /// Mapa zajętości bloków; wpisy pliku `skip` są pomijane.
    fn bitmap(&self, skip: Option<&[u8; 11]>) -> [u8; MAX_BLOCKS as usize / 8] {
        let mut m = [0u8; MAX_BLOCKS as usize / 8];
        m[0] |= (1 << DIR_BLOCKS) - 1;
        for i in (0..NDIR).filter(|&i| self.used(i) && skip.is_none_or(|n| !self.is(i, n))) {
            for k in 0..8 {
                let b = be16(&self.entry(i)[16 + 2 * k..]) as usize;
                if b < self.blocks as usize {
                    m[b / 8] |= 1 << (b % 8);
                }
            }
        }
        m
    }

    /// Zapisuje plik o długości `records` rekordów; `fill(s, buf)` podaje jego `s`-ty
    /// sektor. Najpierw dane w wolnych blokach, na końcu katalog, więc stara wersja pliku
    /// ginie dopiero przy zapisie katalogu. Gdy miejsca brakuje, używa bloków starej wersji.
    pub fn write_file<D: Sectors>(
        &mut self,
        d: &mut D,
        n: &[u8; 11],
        records: u32,
        mut fill: impl FnMut(u32, &mut [u8; SECTOR_SIZE]),
    ) -> bool {
        let nblocks = records.div_ceil(SPB * 4);
        let extents = records.div_ceil(EXTENT_RECORDS).max(1);
        if extents as usize > NDIR {
            return false;
        }
        let exists = self.records(n).is_some();
        for keep_old in [true, false] {
            if !keep_old && !exists {
                break;
            }
            let map = self.bitmap(if keep_old { None } else { Some(n) });
            let free_slots = (0..NDIR).filter(|&i| !self.used(i) || (!keep_old && self.is(i, n))).count();
            let free_blocks = (0..self.blocks).filter(|&b| map[b as usize / 8] & (1 << (b % 8)) == 0).count();
            if free_slots < extents as usize || free_blocks < nblocks as usize {
                continue;
            }
            let mut blocks = (0..self.blocks).filter(|&b| map[b as usize / 8] & (1 << (b % 8)) == 0);
            // dane
            let mut list = [0u16; 8];
            let mut e = 0u32;
            let mut ok = true;
            let mut written = [0u8; DIR_BYTES];
            let mut nw = 0;
            while e < extents {
                list.fill(0);
                for (k, slot) in list.iter_mut().enumerate() {
                    let fb = e * 8 + k as u32;
                    if fb >= nblocks {
                        break;
                    }
                    let b = blocks.next().unwrap();
                    *slot = b as u16;
                    for s in 0..SPB {
                        let idx = fb * SPB + s;
                        let mut sec = [CTRL_Z; SECTOR_SIZE];
                        if idx * 4 < records {
                            fill(idx, &mut sec);
                        }
                        ok &= d.write(DSTART + b * SPB + s, &sec);
                    }
                }
                let ent = &mut written[nw * 32..nw * 32 + 32];
                ent.fill(0);
                ent[1..12].copy_from_slice(n);
                ent[12] = (e % 32) as u8;
                ent[14] = (e / 32) as u8;
                ent[15] = (records - e * EXTENT_RECORDS).min(EXTENT_RECORDS) as u8;
                for (k, &b) in list.iter().enumerate() {
                    ent[16 + 2 * k..18 + 2 * k].copy_from_slice(&b.to_be_bytes());
                }
                nw += 1;
                e += 1;
            }
            if !ok {
                return false;
            }
            // katalog: stare wpisy wolne, nowe w wolnych miejscach
            for i in 0..NDIR {
                if self.is(i, n) {
                    self.buf[i * 32] = FREE;
                }
            }
            let mut w = 0;
            for i in 0..NDIR {
                if w < nw && !self.used(i) {
                    self.buf[i * 32..i * 32 + 32].copy_from_slice(&written[w * 32..w * 32 + 32]);
                    w += 1;
                }
            }
            return self.save(d);
        }
        false
    }
}

/// Formatuje obraz: sektor startowy z systemem, parametry, pusty katalog.
pub fn format(img: &mut [u8], system: &[u8], label: &[u8]) -> bool {
    let sectors = (img.len() / SECTOR_SIZE) as u32;
    if sectors < DSTART + (DIR_BLOCKS + 1) * SPB || system.len() > (DSTART as usize - 1) * SECTOR_SIZE {
        return false;
    }
    let blocks = ((sectors - DSTART) / SPB).min(MAX_BLOCKS);
    img[..DSTART as usize * SECTOR_SIZE].fill(0);
    img[0..2].copy_from_slice(b"M9");
    img[2..4].copy_from_slice(&LOAD.to_be_bytes());
    img[4..6].copy_from_slice(&LOAD.to_be_bytes());
    img[6..8].copy_from_slice(&(system.len().div_ceil(SECTOR_SIZE) as u16).to_be_bytes());
    write_label(&mut img[..SECTOR_SIZE], label);
    img[0x30..0x34].copy_from_slice(b"PSM1");
    img[0x34..0x36].copy_from_slice(&(DSTART as u16).to_be_bytes());
    img[0x36..0x38].copy_from_slice(&(blocks as u16).to_be_bytes());
    img[0x38] = DIR_BLOCKS as u8;
    img[SECTOR_SIZE..SECTOR_SIZE + system.len()].copy_from_slice(system);
    let dir = DSTART as usize * SECTOR_SIZE;
    img[dir..dir + DIR_BYTES].fill(FREE);
    true
}

/// Dodaje plik do obrazu (dopełniony znakami Ctrl+Z do pełnego rekordu).
pub fn add_file(img: &mut [u8], name: &[u8], data: &[u8]) -> bool {
    let Some(n) = fcb_name(name) else { return false };
    let mut d = Image(img);
    let Some(mut dir) = Dir::load(&mut d) else { return false };
    let records = data.len().div_ceil(RECORD) as u32;
    dir.write_file(&mut d, &n, records, |s, buf| {
        let o = s as usize * SECTOR_SIZE;
        let chunk = &data[o.min(data.len())..data.len().min(o + SECTOR_SIZE)];
        buf[..chunk.len()].copy_from_slice(chunk);
    })
}

/// Kończy obraz wbudowany: zapisuje sumę kontrolną i zwraca długość obrazu bez końcowych
/// zer (reszta dysku czyta się jako zera, więc nie musi zajmować miejsca w programie).
pub fn seal(img: &mut [u8]) -> usize {
    let len = img.iter().rposition(|&b| b != 0).map_or(0, |p| p + 1);
    let len = len.max(SUM_OFFSET + 4).div_ceil(SECTOR_SIZE) * SECTOR_SIZE;
    img[SUM_OFFSET..SUM_OFFSET + 4].fill(0);
    let sum = checksum(&img[..len]);
    img[SUM_OFFSET..SUM_OFFSET + 4].copy_from_slice(&sum.to_be_bytes());
    len
}

/// Czy obraz to dysk PS/M.
pub fn is_psm(img: &[u8]) -> bool {
    img.len() >= SECTOR_SIZE && &img[0x30..0x34] == b"PSM1"
}

/// Wynik [`refresh`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refresh {
    /// Dysk już zawiera tę wersję obrazu.
    Current,
    /// Odświeżono system i podaną liczbę plików.
    Updated(u32),
    /// Dysk nie jest sformatowany dla PS/M.
    NotPsm,
    /// Błąd zapisu albo brak miejsca na którykolwiek z plików.
    Failed,
}

/// Odświeża dysk PS/M z nowszego obrazu wbudowanego (zamkniętego przez [`seal`]):
/// system (sektory 1-31 i nagłówek startowy) oraz każdy plik obrazu, który na dysku
/// różni się albo którego brak. Pliki użytkownika, etykieta i rozmiar dysku zostają.
/// Gdy suma kontrolna obrazu jest ta sama co przy poprzednim odświeżeniu – nic nie robi
/// (pliki zmienione lub usunięte przez użytkownika zostają wtedy takie, jakie są).
pub fn refresh<D: Sectors>(d: &mut D, image: &[u8]) -> Refresh {
    let mut src = Source(image);
    let new0 = src.sector(0);
    let mut s0 = [0u8; SECTOR_SIZE];
    if !d.read(0, &mut s0) {
        return Refresh::Failed;
    }
    if &s0[0x30..0x34] != b"PSM1" {
        return Refresh::NotPsm;
    }
    if s0[SUM_OFFSET..SUM_OFFSET + 4] == new0[SUM_OFFSET..SUM_OFFSET + 4] {
        return Refresh::Current;
    }
    let (Some(mut dir), Some(sdir)) = (Dir::load(d), Dir::load(&mut src)) else {
        return Refresh::NotPsm;
    };
    // system
    let mut ok = true;
    for lba in 1..DSTART {
        let new = src.sector(lba);
        let mut old = [0u8; SECTOR_SIZE];
        if !d.read(lba, &mut old) || old != new {
            ok &= d.write(lba, &new);
        }
    }
    // pliki
    let mut updated = 0;
    for n in sdir.names() {
        let records = sdir.records(&n).unwrap_or(0);
        let mut same = dir.records(&n) == Some(records);
        let sectors = (records * RECORD as u32).div_ceil(SECTOR_SIZE as u32);
        let (mut a, mut b) = ([0u8; SECTOR_SIZE], [0u8; SECTOR_SIZE]);
        let mut s = 0;
        while same && s < sectors {
            sdir.read_file_sector(&mut src, &n, s, &mut a);
            dir.read_file_sector(d, &n, s, &mut b);
            let used = (records as usize * RECORD - s as usize * SECTOR_SIZE).min(SECTOR_SIZE);
            same = a[..used] == b[..used];
            s += 1;
        }
        if !same {
            if dir.write_file(d, &n, records, |s, buf| sdir.read_file_sector(&mut src, &n, s, buf)) {
                updated += 1;
            } else {
                ok = false;
            }
        }
    }
    // nagłówek startowy i suma (etykieta i parametry dysku zostają)
    if ok {
        s0[0..8].copy_from_slice(&new0[0..8]);
        s0[SUM_OFFSET..SUM_OFFSET + 4].copy_from_slice(&new0[SUM_OFFSET..SUM_OFFSET + 4]);
        ok = d.write(0, &s0);
    }
    if ok {
        Refresh::Updated(updated)
    } else {
        Refresh::Failed
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec;

    fn read_file(img: &mut [u8], name: &[u8]) -> Option<std::vec::Vec<u8>> {
        let n = fcb_name(name)?;
        let mut d = Image(img);
        let dir = Dir::load(&mut d)?;
        let r = dir.records(&n)?;
        let mut out = vec![0u8; r as usize * RECORD];
        for (s, chunk) in out.chunks_mut(SECTOR_SIZE).enumerate() {
            let mut buf = [0u8; SECTOR_SIZE];
            dir.read_file_sector(&mut d, &n, s as u32, &mut buf);
            chunk.copy_from_slice(&buf[..chunk.len()]);
        }
        Some(out)
    }

    #[test]
    fn build_and_refresh() {
        let sys = [0x12u8; 3000];
        let big: std::vec::Vec<u8> = (0..40000u32).map(|i| (i % 251) as u8).collect();
        let mut img = vec![0u8; 256 * 1024];
        assert!(format(&mut img, &sys, b"System"));
        assert!(add_file(&mut img, b"big.dat", &big));
        assert!(add_file(&mut img, b"A.TXT", b"Ala"));
        let len = seal(&mut img);
        assert!(len < 70 * 1024); // katalog, system, 21 bloków plików
        let v1 = img[..len].to_vec();
        let a = read_file(&mut img, b"A.TXT").unwrap();
        assert_eq!(&a[..4], b"Ala\x1A");
        assert_eq!(&read_file(&mut img, b"BIG.DAT").unwrap()[..40000], &big[..]);

        // dysk użytkownika = obraz v1 + własny plik i etykieta
        let mut disk = vec![0u8; 256 * 1024];
        disk[..len].copy_from_slice(&v1);
        assert!(add_file(&mut disk, b"MOJ.TXT", b"moje"));
        write_label(&mut disk[..SECTOR_SIZE], b"Moj dysk");
        assert_eq!(refresh(&mut Image(&mut disk), &v1), Refresh::Current);

        // v2: nowy system, zmieniony A.TXT, nowy B.TXT, BIG bez zmian
        let mut img2 = vec![0u8; 256 * 1024];
        format(&mut img2, &[0x34u8; 2000], b"System");
        add_file(&mut img2, b"big.dat", &big);
        add_file(&mut img2, b"A.TXT", b"Ala ma kota");
        add_file(&mut img2, b"B.TXT", b"nowy");
        let len2 = seal(&mut img2);
        assert_eq!(refresh(&mut Image(&mut disk), &img2[..len2]), Refresh::Updated(2));
        assert_eq!(&read_file(&mut disk, b"A.TXT").unwrap()[..12], b"Ala ma kota\x1A");
        assert_eq!(&read_file(&mut disk, b"B.TXT").unwrap()[..4], b"nowy");
        assert_eq!(&read_file(&mut disk, b"MOJ.TXT").unwrap()[..4], b"moje");
        assert_eq!(&read_file(&mut disk, b"BIG.DAT").unwrap()[..40000], &big[..]);
        assert_eq!(&disk[512..512 + 2000], &[0x34u8; 2000][..]);
        assert_eq!(&disk[512 + 2000..512 + 3000], &[0u8; 1000][..]);
        assert_eq!(super::super::disk::label_from_sector(&disk[..512]), b"Moj dysk");
        assert_eq!(&disk[6..8], &[0, 4]);
        assert_eq!(refresh(&mut Image(&mut disk), &img2[..len2]), Refresh::Current);
        assert_eq!(refresh(&mut Image(&mut vec![0u8; 8192]), &img2[..len2]), Refresh::NotPsm);
    }

    #[test]
    fn replace_uses_old_blocks_when_full() {
        let mut img = vec![0u8; 64 * 1024]; // 24 bloki, 22 na pliki
        format(&mut img, &[1u8; 100], b"");
        assert!(add_file(&mut img, b"X", &[7u8; 24000])); // 12 bloków
        assert!(add_file(&mut img, b"X", &[8u8; 24000])); // 12 nowych się nie zmieści
        assert_eq!(read_file(&mut img, b"X").unwrap()[23999], 8);
        assert!(!add_file(&mut img, b"Y", &[9u8; 30000]));
        assert!(add_file(&mut img, b"Y", &[9u8; 20000]));
        assert!(fcb_name(b"zadluganazwa.txt").is_none());
        assert_eq!(&fcb_name(b"pip.com").unwrap(), b"PIP     COM");
    }
}
