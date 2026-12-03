//! System plików PS/M na obrazie dysku (opis formatu: docs/SYSTEM.md).
//!
//! Używane przez `maszyna fs` (przenoszenie plików między PC a dyskami Maszyny)
//! i w testach do sprawdzania, co zapisał system działający na Maszynie.

use maszyna_core::devices::disk::{label_from_sector, write_label};
use maszyna_core::SECTOR_SIZE;

/// System PS/M (kod od $C000), asemblowany z `sw/psm/psm.asm` podczas kompilacji.
pub static PSM_SYSTEM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/psm.bin"));

pub const LOAD: u16 = 0xC000;
/// Pierwszy sektor bloków.
pub const DSTART: usize = 32;
pub const BLOCK: usize = 2048;
const SECTORS_PER_BLOCK: usize = BLOCK / SECTOR_SIZE;
pub const RECORD: usize = 128;
pub const NDIR: usize = 128;
const DIR_BLOCKS: usize = 2;
pub const MAX_BLOCKS: usize = 2048;
const EXTENT_RECORDS: usize = 128;
const FREE: u8 = 0xE5;
const CTRL_Z: u8 = 0x1A;

/// Plik na dysku PS/M.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
    /// `NAZWA.TYP` (bez spacji).
    pub name: String,
    /// Rozmiar w rekordach 128 B.
    pub records: usize,
    pub read_only: bool,
    pub system: bool,
}

/// Nazwa w formacie katalogu: 8 + 3 znaki, wielkie litery, spacje.
pub fn fcb_name(name: &str) -> Result<[u8; 11], String> {
    let up = name.trim().to_ascii_uppercase();
    let (base, ext) = match up.rsplit_once('.') {
        Some((b, e)) => (b, e),
        None => (up.as_str(), ""),
    };
    let ok = |s: &str, max: usize| {
        !s.is_empty() && s.len() <= max && s.bytes().all(|c| c.is_ascii_graphic() && !b".:;,=<>|[]*?/".contains(&c))
    };
    if !ok(base, 8) || !(ext.is_empty() || ok(ext, 3)) {
        return Err(format!("niepoprawna nazwa pliku PS/M: {name} (8 znaków, kropka, 3 znaki)"));
    }
    let mut n = [b' '; 11];
    n[..base.len()].copy_from_slice(base.as_bytes());
    n[8..8 + ext.len()].copy_from_slice(ext.as_bytes());
    Ok(n)
}

fn display_name(n: &[u8]) -> String {
    let s = |b: &[u8]| b.iter().map(|&c| (c & 0x7F) as char).collect::<String>().trim_end().to_string();
    let (base, ext) = (s(&n[0..8]), s(&n[8..11]));
    if ext.is_empty() {
        base
    } else {
        format!("{base}.{ext}")
    }
}

/// Dysk PS/M w pamięci (cały obraz).
pub struct PsmFs<'a> {
    img: &'a mut [u8],
    blocks: usize,
}

/// Zapisuje sektor startowy z systemem (pliki zostają nietknięte).
pub fn install_system(img: &mut [u8]) -> Result<(), String> {
    let n = PSM_SYSTEM.len().div_ceil(SECTOR_SIZE);
    if n > DSTART - 1 {
        return Err("system nie mieści się w sektorach 1-31".into());
    }
    img[0..2].copy_from_slice(b"M9");
    img[2..4].copy_from_slice(&LOAD.to_be_bytes());
    img[4..6].copy_from_slice(&LOAD.to_be_bytes());
    img[6..8].copy_from_slice(&(n as u16).to_be_bytes());
    let sys = &mut img[SECTOR_SIZE..DSTART * SECTOR_SIZE];
    sys.fill(0);
    sys[..PSM_SYSTEM.len()].copy_from_slice(PSM_SYSTEM);
    Ok(())
}

/// Formatuje obraz: system, parametry, pusty katalog. Etykieta zostaje, jeśli `label` jest `None`.
pub fn format(img: &mut [u8], label: Option<&str>) -> Result<(), String> {
    let sectors = img.len() / SECTOR_SIZE;
    if sectors < DSTART + (DIR_BLOCKS + 1) * SECTORS_PER_BLOCK {
        return Err("dysk za mały dla PS/M (najmniej 24 KB)".into());
    }
    let blocks = ((sectors - DSTART) / SECTORS_PER_BLOCK).min(MAX_BLOCKS);
    let old_label = label_from_sector(&img[..SECTOR_SIZE]).to_vec();
    img[..SECTOR_SIZE].fill(0);
    write_label(&mut img[..SECTOR_SIZE], label.map(str::as_bytes).unwrap_or(&old_label));
    img[0x30..0x34].copy_from_slice(b"PSM1");
    img[0x34..0x36].copy_from_slice(&(DSTART as u16).to_be_bytes());
    img[0x36..0x38].copy_from_slice(&(blocks as u16).to_be_bytes());
    img[0x38] = DIR_BLOCKS as u8;
    install_system(img)?;
    let dir = DSTART * SECTOR_SIZE;
    img[dir..dir + DIR_BLOCKS * BLOCK].fill(FREE);
    Ok(())
}

impl<'a> PsmFs<'a> {
    pub fn open(img: &'a mut [u8]) -> Result<Self, String> {
        if img.len() < SECTOR_SIZE || &img[0x30..0x34] != b"PSM1" {
            return Err("dysk nie jest sformatowany dla PS/M (maszyna fs format)".into());
        }
        let blocks = (u16::from_be_bytes([img[0x36], img[0x37]]) as usize)
            .min(MAX_BLOCKS)
            .min((img.len() / SECTOR_SIZE).saturating_sub(DSTART) / SECTORS_PER_BLOCK);
        Ok(PsmFs { img, blocks })
    }

    fn entry(&self, i: usize) -> &[u8] {
        let o = DSTART * SECTOR_SIZE + i * 32;
        &self.img[o..o + 32]
    }

    fn entry_mut(&mut self, i: usize) -> &mut [u8] {
        let o = DSTART * SECTOR_SIZE + i * 32;
        &mut self.img[o..o + 32]
    }

    fn used(&self, i: usize) -> bool {
        self.entry(i)[0] < 16
    }

    fn name_eq(&self, i: usize, n: &[u8; 11]) -> bool {
        self.used(i) && self.entry(i)[1..12].iter().zip(n).all(|(a, b)| a & 0x7F == *b)
    }

    fn extent_no(e: &[u8]) -> usize {
        e[12] as usize + 32 * e[14] as usize
    }

    fn block_numbers(e: &[u8]) -> impl Iterator<Item = usize> + '_ {
        (0..8).map(|k| u16::from_be_bytes([e[16 + 2 * k], e[17 + 2 * k]]) as usize)
    }

    /// Mapa zajętości bloków.
    fn bitmap(&self) -> Vec<bool> {
        let mut m = vec![false; self.blocks];
        for b in m.iter_mut().take(DIR_BLOCKS) {
            *b = true;
        }
        for i in (0..NDIR).filter(|&i| self.used(i)) {
            for b in Self::block_numbers(self.entry(i)) {
                if b != 0 && b < self.blocks {
                    m[b] = true;
                }
            }
        }
        m
    }

    pub fn free_kb(&self) -> usize {
        self.bitmap().iter().filter(|&&u| !u).count() * BLOCK / 1024
    }

    pub fn label(&self) -> String {
        String::from_utf8_lossy(label_from_sector(&self.img[..SECTOR_SIZE])).into_owned()
    }

    /// Pliki posortowane według nazwy.
    pub fn list(&self) -> Vec<FileInfo> {
        let mut files: Vec<FileInfo> = vec![];
        for i in (0..NDIR).filter(|&i| self.used(i)) {
            let e = self.entry(i);
            let name = display_name(&e[1..12]);
            let end = Self::extent_no(e) * EXTENT_RECORDS + e[15] as usize;
            match files.iter_mut().find(|f| f.name == name) {
                Some(f) => f.records = f.records.max(end),
                None => files.push(FileInfo { name, records: end, read_only: e[9] & 0x80 != 0, system: e[10] & 0x80 != 0 }),
            }
        }
        files.sort_by(|a, b| a.name.cmp(&b.name));
        files
    }

    /// Zawartość pliku (pełne rekordy; brakujące bloki jako zera).
    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let n = fcb_name(name)?;
        let ext: Vec<usize> = (0..NDIR).filter(|&i| self.name_eq(i, &n)).collect();
        if ext.is_empty() {
            return Err(format!("nie ma pliku {}", display_name(&n)));
        }
        let size = ext.iter().map(|&i| Self::extent_no(self.entry(i)) * EXTENT_RECORDS + self.entry(i)[15] as usize).max().unwrap();
        let mut data = vec![0u8; size * RECORD];
        for &i in &ext {
            let e = self.entry(i);
            let base = Self::extent_no(e) * EXTENT_RECORDS * RECORD;
            for (k, b) in Self::block_numbers(e).enumerate() {
                if b == 0 || b >= self.blocks {
                    continue;
                }
                let from = (DSTART + b * SECTORS_PER_BLOCK) * SECTOR_SIZE;
                let to = base + k * BLOCK;
                if to >= data.len() {
                    continue;
                }
                let len = BLOCK.min(data.len() - to);
                data[to..to + len].copy_from_slice(&self.img[from..from + len]);
            }
        }
        Ok(data)
    }

    pub fn exists(&self, name: &str) -> bool {
        fcb_name(name).is_ok_and(|n| (0..NDIR).any(|i| self.name_eq(i, &n)))
    }

    pub fn delete(&mut self, name: &str) -> Result<(), String> {
        let n = fcb_name(name)?;
        let mut found = false;
        for i in 0..NDIR {
            if self.name_eq(i, &n) {
                self.entry_mut(i)[0] = FREE;
                found = true;
            }
        }
        if found {
            Ok(())
        } else {
            Err(format!("nie ma pliku {}", display_name(&n)))
        }
    }

    /// Zapisuje plik (istniejący o tej nazwie jest zastępowany). Ostatni rekord
    /// jest dopełniany znakami Ctrl+Z, jak w CP/M.
    pub fn write(&mut self, name: &str, data: &[u8]) -> Result<(), String> {
        let n = fcb_name(name)?;
        if self.exists(name) {
            self.delete(name)?;
        }
        let records = data.len().div_ceil(RECORD);
        let nblocks = data.len().div_ceil(BLOCK);
        let extents = records.div_ceil(EXTENT_RECORDS).max(1);
        let mut map = self.bitmap();
        let free: Vec<usize> = (0..self.blocks).filter(|&b| !map[b]).take(nblocks).collect();
        if free.len() < nblocks {
            return Err(format!("brak miejsca na dysku (wolne {} KB)", self.free_kb()));
        }
        let slots: Vec<usize> = (0..NDIR).filter(|&i| !self.used(i)).take(extents).collect();
        if slots.len() < extents {
            return Err("katalog pełny".into());
        }
        for &b in &free {
            map[b] = true;
            let o = (DSTART + b * SECTORS_PER_BLOCK) * SECTOR_SIZE;
            self.img[o..o + BLOCK].fill(CTRL_Z);
        }
        for (k, &b) in free.iter().enumerate() {
            let o = (DSTART + b * SECTORS_PER_BLOCK) * SECTOR_SIZE;
            let chunk = &data[k * BLOCK..data.len().min((k + 1) * BLOCK)];
            self.img[o..o + chunk.len()].copy_from_slice(chunk);
        }
        for (x, &slot) in slots.iter().enumerate() {
            let e = self.entry_mut(slot);
            e.fill(0);
            e[1..12].copy_from_slice(&n);
            e[12] = (x % 32) as u8;
            e[14] = (x / 32) as u8;
            e[15] = (records - x * EXTENT_RECORDS).min(EXTENT_RECORDS) as u8;
            for k in 0..8 {
                if let Some(&b) = free.get(x * 8 + k) {
                    e[16 + 2 * k..18 + 2 * k].copy_from_slice(&(b as u16).to_be_bytes());
                }
            }
        }
        Ok(())
    }
}

/// Obcina dopełnienie Ctrl+Z z ostatniego rekordu pliku tekstowego.
pub fn trim_text(mut data: Vec<u8>) -> Vec<u8> {
    let last = data.len().saturating_sub(RECORD);
    if !data.contains(&0) {
        if let Some(p) = data[last..].iter().position(|&c| c == CTRL_Z) {
            data.truncate(last + p);
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_write_read_delete() {
        let mut img = vec![0u8; 256 * 1024];
        format(&mut img, Some("Testowy")).unwrap();
        let mut fs = PsmFs::open(&mut img).unwrap();
        assert_eq!(fs.label(), "Testowy");
        assert!(fs.list().is_empty());
        let free = fs.free_kb();
        assert_eq!(free, (256 * 1024 / 512 - 32) / 4 * 2 - 4);
        let big: Vec<u8> = (0..40000u32).map(|i| (i % 251) as u8).collect();
        fs.write("duzy.dat", &big).unwrap();
        fs.write("a.txt", b"Ala ma kota\n").unwrap();
        let l = fs.list();
        assert_eq!(l.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["A.TXT", "DUZY.DAT"]);
        assert_eq!(l[1].records, 313);
        assert_eq!(&fs.read("DUZY.DAT").unwrap()[..40000], &big[..]);
        assert_eq!(trim_text(fs.read("a.txt").unwrap()), b"Ala ma kota\n");
        assert_eq!(fs.free_kb(), free - 40 - 2);
        fs.delete("duzy.dat").unwrap();
        assert_eq!(fs.free_kb(), free - 2);
        assert!(fcb_name("za_dluga_nazwa.txt").is_err());
        assert!(fcb_name("a*.txt").is_err());
    }
}
