//! Dysk Maszyny w postaci pliku-obrazu (ciąg sektorów po 512 B).

use maszyna_core::{BlockDevice, SECTOR_SIZE};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

pub struct FileDisk {
    file: File,
    sectors: u32,
    read_only: bool,
}

impl FileDisk {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let (file, read_only) = match OpenOptions::new().read(true).write(true).open(path) {
            Ok(f) => (f, false),
            Err(_) => (File::open(path)?, true),
        };
        let sectors = (file.metadata()?.len() / SECTOR_SIZE as u64) as u32;
        Ok(FileDisk { file, sectors, read_only })
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }
}

impl BlockDevice for FileDisk {
    fn sectors(&self) -> u32 {
        self.sectors
    }

    fn read_sector(&mut self, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool {
        lba < self.sectors
            && self.file.seek(SeekFrom::Start(lba as u64 * SECTOR_SIZE as u64)).is_ok()
            && self.file.read_exact(buf).is_ok()
    }

    fn write_sector(&mut self, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool {
        !self.read_only
            && lba < self.sectors
            && self.file.seek(SeekFrom::Start(lba as u64 * SECTOR_SIZE as u64)).is_ok()
            && self.file.write_all(buf).is_ok()
    }
}

/// Sygnatura sektora startowego: "M9".
pub const BOOT_MAGIC: [u8; 2] = *b"M9";

/// Buduje obraz dysku startowego.
///
/// Sektor 0: `"M9"`, adres ładowania (BE), adres startu (BE), liczba sektorów programu (BE).
/// Program zajmuje kolejne sektory od LBA 1; monitor ładuje go poleceniem `B`.
pub fn boot_image(program: &[u8], load: u16, exec: u16, total_sectors: u32) -> Result<Vec<u8>, String> {
    let n = program.len().div_ceil(SECTOR_SIZE);
    if load as usize + program.len() > 0xE000 {
        return Err("program nie mieści się poniżej ROM ($E000)".into());
    }
    if (1 + n) as u32 > total_sectors {
        return Err(format!("program ({n} sekt.) nie mieści się na dysku ({total_sectors} sekt.)"));
    }
    let mut img = vec![0u8; total_sectors as usize * SECTOR_SIZE];
    img[0..2].copy_from_slice(&BOOT_MAGIC);
    img[2..4].copy_from_slice(&load.to_be_bytes());
    img[4..6].copy_from_slice(&exec.to_be_bytes());
    img[6..8].copy_from_slice(&(n as u16).to_be_bytes());
    img[SECTOR_SIZE..SECTOR_SIZE + program.len()].copy_from_slice(program);
    Ok(img)
}

// ---------------------------------------------------------------------
// Biblioteka dysków
// ---------------------------------------------------------------------

use maszyna_core::devices::disk::{label_from_sector, write_label};
use maszyna_core::devices::{until_nul, NAME_LEN};
use maszyna_core::{DiskError, DiskRecord, LibraryOp, Storage, DRIVES};
use std::path::PathBuf;

/// Największy dysk, jaki można utworzyć: 32 MB.
pub const MAX_DISK_KB: u32 = 32 * 1024;

/// Opis dysku w bibliotece.
#[derive(Debug, Clone)]
pub struct DiskEntry {
    pub name: String,
    pub path: PathBuf,
    pub sectors: u32,
    pub label: String,
}

/// Katalog z obrazami dysków (`NAZWA.img`) i cztery napędy Maszyny.
///
/// Nazwy dysków: 1-15 znaków `A-Z 0-9 _ -`, bez rozróżniania wielkości liter.
pub struct DiskLibrary {
    dir: PathBuf,
    drives: [Option<Mounted>; DRIVES as usize],
}

struct Mounted {
    name: String,
    path: PathBuf,
    disk: FileDisk,
}

/// Sprawdza i normalizuje nazwę dysku (wielkie litery).
pub fn normalize_name(name: &str) -> Result<String, DiskError> {
    let n = name.trim().to_ascii_uppercase();
    let ok = !n.is_empty()
        && n.len() <= NAME_LEN
        && n.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_' || c == b'-');
    if ok {
        Ok(n)
    } else {
        Err(DiskError::Invalid)
    }
}

pub fn error_text(e: DiskError) -> &'static str {
    match e {
        DiskError::NotFound => "nie ma takiego dysku",
        DiskError::Exists => "dysk o tej nazwie już istnieje",
        DiskError::Busy => "dysk jest podłączony do napędu",
        DiskError::Invalid => "niepoprawna nazwa, rozmiar lub numer napędu",
        DiskError::Io => "błąd wejścia/wyjścia",
        DiskError::Unsupported => "operacja niedostępna",
        DiskError::NoMedia => "napęd jest pusty",
    }
}

/// Odczytuje etykietę z sektora 0 pliku obrazu.
pub fn read_label(path: &Path) -> String {
    let mut sec = [0u8; SECTOR_SIZE];
    match File::open(path).and_then(|mut f| f.read_exact(&mut sec)) {
        Ok(()) => String::from_utf8_lossy(label_from_sector(&sec)).into_owned(),
        Err(_) => String::new(),
    }
}

/// Zapisuje etykietę w sektorze 0 pliku obrazu.
pub fn store_label(path: &Path, label: &str) -> std::io::Result<()> {
    let mut f = OpenOptions::new().read(true).write(true).open(path)?;
    let mut sec = [0u8; SECTOR_SIZE];
    f.read_exact(&mut sec)?;
    write_label(&mut sec, label.as_bytes());
    f.seek(SeekFrom::Start(0))?;
    f.write_all(&sec)
}

impl DiskLibrary {
    /// Otwiera (i w razie potrzeby tworzy) katalog biblioteki.
    pub fn open(dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        Ok(DiskLibrary { dir: dir.to_path_buf(), drives: Default::default() })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Dyski w bibliotece, posortowane według nazwy.
    pub fn entries(&self) -> Vec<DiskEntry> {
        let mut v = vec![];
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let path = e.path();
                if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("img")) {
                    continue;
                }
                let Some(name) = path.file_stem().and_then(|s| s.to_str()).and_then(|s| normalize_name(s).ok()) else {
                    continue;
                };
                let sectors = e.metadata().map(|m| (m.len() / SECTOR_SIZE as u64) as u32).unwrap_or(0);
                let label = read_label(&path);
                v.push(DiskEntry { name, path, sectors, label });
            }
        }
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    pub fn find(&self, name: &str) -> Result<DiskEntry, DiskError> {
        let n = normalize_name(name)?;
        self.entries().into_iter().find(|e| e.name == n).ok_or(DiskError::NotFound)
    }

    /// Napęd, do którego podłączono plik (porównanie ścieżek kanonicznych).
    pub fn mounted_drive(&self, path: &Path) -> Option<u8> {
        let canon = path.canonicalize().ok()?;
        self.drives.iter().position(|d| d.as_ref().is_some_and(|m| m.path.canonicalize().ok().as_ref() == Some(&canon))).map(|i| i as u8)
    }

    pub fn create(&mut self, name: &str, size_kb: u32, label: &str) -> Result<DiskEntry, DiskError> {
        let n = normalize_name(name)?;
        if size_kb == 0 || size_kb > MAX_DISK_KB {
            return Err(DiskError::Invalid);
        }
        if self.find(&n).is_ok() {
            return Err(DiskError::Exists);
        }
        let path = self.dir.join(format!("{n}.img"));
        let f = OpenOptions::new().write(true).create_new(true).open(&path).map_err(|_| DiskError::Io)?;
        f.set_len(size_kb as u64 * 1024).map_err(|_| DiskError::Io)?;
        drop(f);
        if !label.is_empty() {
            store_label(&path, label).map_err(|_| DiskError::Io)?;
        }
        self.find(&n)
    }

    pub fn delete(&mut self, name: &str) -> Result<(), DiskError> {
        let e = self.find(name)?;
        if self.mounted_drive(&e.path).is_some() {
            return Err(DiskError::Busy);
        }
        std::fs::remove_file(&e.path).map_err(|_| DiskError::Io)
    }

    pub fn set_label(&mut self, name: &str, label: &str) -> Result<(), DiskError> {
        let e = self.find(name)?;
        store_label(&e.path, label).map_err(|_| DiskError::Io)
    }

    /// Podłącza dysk z biblioteki do napędu.
    pub fn mount(&mut self, drive: u8, name: &str) -> Result<(), DiskError> {
        let e = self.find(name)?;
        self.mount_path(drive, &e.path, &e.name)
    }

    /// Podłącza dowolny plik obrazu (także spoza biblioteki).
    pub fn mount_path(&mut self, drive: u8, path: &Path, name: &str) -> Result<(), DiskError> {
        if drive >= DRIVES {
            return Err(DiskError::Invalid);
        }
        if let Some(d) = self.mounted_drive(path) {
            if d != drive {
                return Err(DiskError::Busy);
            }
        }
        let disk = FileDisk::open(path).map_err(|_| DiskError::NotFound)?;
        let name: String = name.to_ascii_uppercase().chars().take(NAME_LEN).collect();
        self.drives[drive as usize] = Some(Mounted { name, path: path.to_path_buf(), disk });
        Ok(())
    }

    pub fn unmount(&mut self, drive: u8) -> Result<(), DiskError> {
        match self.drives.get_mut(drive as usize) {
            Some(d @ Some(_)) => {
                *d = None;
                Ok(())
            }
            Some(None) => Err(DiskError::NoMedia),
            None => Err(DiskError::Invalid),
        }
    }

    /// (napęd, nazwa, ścieżka) podłączonych dysków.
    pub fn mounted(&self) -> Vec<(u8, String, PathBuf)> {
        self.drives
            .iter()
            .enumerate()
            .filter_map(|(i, d)| d.as_ref().map(|m| (i as u8, m.name.clone(), m.path.clone())))
            .collect()
    }

    fn drive(&mut self, drive: u8) -> Option<&mut FileDisk> {
        self.drives.get_mut(drive as usize)?.as_mut().map(|m| &mut m.disk)
    }

    fn record_name(rec: &DiskRecord) -> Result<String, DiskError> {
        let s = std::str::from_utf8(until_nul(&rec.name)).map_err(|_| DiskError::Invalid)?;
        normalize_name(s)
    }
}

impl Storage for DiskLibrary {
    fn sectors(&self, drive: u8) -> u32 {
        match self.drives.get(drive as usize) {
            Some(Some(m)) => BlockDevice::sectors(&m.disk),
            _ => 0,
        }
    }

    fn read_sector(&mut self, drive: u8, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool {
        self.drive(drive).is_some_and(|d| BlockDevice::read_sector(d, lba, buf))
    }

    fn write_sector(&mut self, drive: u8, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool {
        self.drive(drive).is_some_and(|d| BlockDevice::write_sector(d, lba, buf))
    }

    fn drive_name(&self, drive: u8, name: &mut [u8; 16]) -> bool {
        match self.drives.get(drive as usize) {
            Some(Some(m)) => {
                *name = [0; 16];
                let b = m.name.as_bytes();
                let n = b.len().min(NAME_LEN);
                name[..n].copy_from_slice(&b[..n]);
                true
            }
            _ => false,
        }
    }

    fn library(&mut self, op: LibraryOp, rec: &mut DiskRecord) -> Result<(), DiskError> {
        match op {
            LibraryOp::Entry(i) => {
                let e = self.entries().into_iter().nth(i as usize).ok_or(DiskError::NotFound)?;
                *rec = DiskRecord::default();
                rec.set_name(e.name.as_bytes());
                rec.set_label(e.label.as_bytes());
                rec.sectors = e.sectors;
                rec.drive = self.mounted_drive(&e.path).unwrap_or(0xFF);
                Ok(())
            }
            LibraryOp::Create => {
                let name = Self::record_name(rec)?;
                let label = String::from_utf8_lossy(rec.label_str()).into_owned();
                let kb = rec.sectors / 2;
                if !rec.sectors.is_multiple_of(2) {
                    return Err(DiskError::Invalid);
                }
                self.create(&name, kb, &label).map(|_| ())
            }
            LibraryOp::Delete => {
                let name = Self::record_name(rec)?;
                self.delete(&name)
            }
            LibraryOp::Mount(d) => {
                let name = Self::record_name(rec)?;
                self.mount(d, &name)
            }
            LibraryOp::Unmount(d) => self.unmount(d),
        }
    }
}
