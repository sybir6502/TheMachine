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
    if load as usize + program.len() > 0xF000 {
        return Err("program nie mieści się poniżej ROM ($F000)".into());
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
