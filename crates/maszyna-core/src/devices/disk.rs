//! Kontroler dysków (4 napędy). Rejestry względem $FF20:
//!
//! | off | R                         | W                               |
//! |-----|---------------------------|---------------------------------|
//! | 0   | status                    | rozkaz                          |
//! | 1-3 | LBA (b23-16, b15-8, b7-0) | LBA                             |
//! | 4   | dane z bufora (PIO)       | dane do bufora (PIO)            |
//! | 5-6 | adres DMA (hi, lo)        | adres DMA                       |
//! | 7-9 | pojemność wybranego napędu w sektorach | –                  |
//! | A   | wybrany napęd (0-3)       | wybór napędu                    |
//! | B   | kod błędu ostatniej operacji (0 = brak) | –                 |
//!
//! Status: b7 = nośnik w wybranym napędzie, b6 = błąd ostatniej operacji,
//! b0 = bufor ma dane do odczytu.
//!
//! Rozkazy sektorowe (dotyczą wybranego napędu):
//! `$00` zeruj wskaźnik bufora i błąd, `$01` czytaj sektor do bufora,
//! `$02` zapisz bufor do sektora, `$03` czytaj sektor przez DMA do pamięci,
//! `$04` zapisz sektor z pamięci przez DMA. Po udanej operacji LBA rośnie o 1,
//! a adres DMA o 512.
//!
//! Rozkazy biblioteki dysków (64-bajtowy rekord [`DiskRecord`] pod adresem DMA):
//! `$10` opis dysku nr LBA z biblioteki, `$11` utwórz dysk, `$12` usuń dysk,
//! `$13` podłącz dysk do wybranego napędu, `$14` odłącz wybrany napęd,
//! `$15` opis dysku w wybranym napędzie, `$16` ustaw etykietę dysku w wybranym napędzie.
//!
//! Etykieta dysku jest przechowywana w samym obrazie: sektor 0, bajty $10-$2F.

use super::{DiskError, DiskRecord, LibraryOp, Storage, DRIVES, LABEL_LEN, LABEL_OFFSET, SECTOR_SIZE};

pub const CMD_RESET_PTR: u8 = 0x00;
pub const CMD_READ: u8 = 0x01;
pub const CMD_WRITE: u8 = 0x02;
pub const CMD_READ_DMA: u8 = 0x03;
pub const CMD_WRITE_DMA: u8 = 0x04;
pub const CMD_DIR_ENTRY: u8 = 0x10;
pub const CMD_CREATE: u8 = 0x11;
pub const CMD_DELETE: u8 = 0x12;
pub const CMD_MOUNT: u8 = 0x13;
pub const CMD_UNMOUNT: u8 = 0x14;
pub const CMD_INFO: u8 = 0x15;
pub const CMD_SET_LABEL: u8 = 0x16;

pub struct DiskController<S: Storage> {
    pub dev: S,
    pub buf: [u8; SECTOR_SIZE],
    ptr: usize,
    lba: u32,
    pub dma: u16,
    drive: u8,
    error: u8,
    readable: bool,
}

/// Co Maszyna ma zrobić po rozkazie (DMA wymaga dostępu do pamięci).
pub enum DiskAction {
    None,
    DmaToMemory,
    DmaFromMemory,
    /// Rozkaz biblioteki: wczytaj rekord spod adresu DMA, wywołaj
    /// [`DiskController::record_command`], a dla `write_back` zapisz rekord z powrotem.
    Record { cmd: u8, write_back: bool },
}

impl<S: Storage> DiskController<S> {
    pub fn new(dev: S) -> Self {
        DiskController { dev, buf: [0; SECTOR_SIZE], ptr: 0, lba: 0, dma: 0, drive: 0, error: 0, readable: false }
    }

    pub fn reset(&mut self) {
        self.ptr = 0;
        self.lba = 0;
        self.dma = 0;
        self.drive = 0;
        self.error = 0;
        self.readable = false;
    }

    pub fn has_error(&self) -> bool {
        self.error != 0
    }

    pub fn read(&mut self, reg: u8) -> u8 {
        let size = self.dev.sectors(self.drive);
        match reg {
            0 => {
                let mut s = 0;
                if size > 0 {
                    s |= 0x80;
                }
                if self.error != 0 {
                    s |= 0x40;
                }
                if self.readable && self.ptr < SECTOR_SIZE {
                    s |= 0x01;
                }
                s
            }
            1 => (self.lba >> 16) as u8,
            2 => (self.lba >> 8) as u8,
            3 => self.lba as u8,
            4 => {
                let v = self.buf[self.ptr % SECTOR_SIZE];
                self.ptr = (self.ptr + 1).min(SECTOR_SIZE);
                v
            }
            5 => (self.dma >> 8) as u8,
            6 => self.dma as u8,
            7 => (size >> 16) as u8,
            8 => (size >> 8) as u8,
            9 => size as u8,
            0xA => self.drive,
            0xB => self.error,
            _ => 0xFF,
        }
    }

    /// Zapis rejestru. Dla rozkazów DMA i biblioteki zwraca akcję, którą wykona `System`.
    pub fn write(&mut self, reg: u8, val: u8) -> DiskAction {
        match reg {
            0 => return self.command(val),
            1 => self.lba = (self.lba & 0x00FFFF) | (val as u32) << 16,
            2 => self.lba = (self.lba & 0xFF00FF) | (val as u32) << 8,
            3 => self.lba = (self.lba & 0xFFFF00) | val as u32,
            4 => {
                if self.ptr < SECTOR_SIZE {
                    self.buf[self.ptr] = val;
                    self.ptr += 1;
                }
                self.readable = false;
            }
            5 => self.dma = (self.dma & 0x00FF) | (val as u16) << 8,
            6 => self.dma = (self.dma & 0xFF00) | val as u16,
            0xA => self.drive = val % DRIVES,
            _ => {}
        }
        DiskAction::None
    }

    fn set_result(&mut self, r: Result<(), DiskError>) {
        self.error = match r {
            Ok(()) => 0,
            Err(e) => e as u8,
        };
    }

    /// Sprawdza nośnik i zakres LBA przed operacją sektorową.
    fn check_lba(&self) -> Result<(), DiskError> {
        let size = self.dev.sectors(self.drive);
        if size == 0 {
            Err(DiskError::NoMedia)
        } else if self.lba >= size {
            Err(DiskError::Invalid)
        } else {
            Ok(())
        }
    }

    fn command(&mut self, cmd: u8) -> DiskAction {
        self.ptr = 0;
        match cmd {
            CMD_RESET_PTR => {
                self.error = 0;
                DiskAction::None
            }
            CMD_READ | CMD_READ_DMA => {
                let r = self.check_lba().and_then(|_| {
                    if self.dev.read_sector(self.drive, self.lba, &mut self.buf) {
                        Ok(())
                    } else {
                        Err(DiskError::Io)
                    }
                });
                let ok = r.is_ok();
                self.finish(r);
                self.readable = ok && cmd == CMD_READ;
                if ok && cmd == CMD_READ_DMA {
                    DiskAction::DmaToMemory
                } else {
                    DiskAction::None
                }
            }
            CMD_WRITE => {
                let r = self.check_lba().and_then(|_| self.write_buf());
                self.finish(r);
                DiskAction::None
            }
            CMD_WRITE_DMA => match self.check_lba() {
                Ok(()) => DiskAction::DmaFromMemory,
                Err(e) => {
                    self.finish(Err(e));
                    DiskAction::None
                }
            },
            CMD_DIR_ENTRY | CMD_INFO => DiskAction::Record { cmd, write_back: true },
            CMD_CREATE | CMD_DELETE | CMD_MOUNT | CMD_UNMOUNT | CMD_SET_LABEL => {
                DiskAction::Record { cmd, write_back: false }
            }
            _ => {
                self.error = DiskError::Invalid as u8;
                DiskAction::None
            }
        }
    }

    fn write_buf(&mut self) -> Result<(), DiskError> {
        if self.dev.write_sector(self.drive, self.lba, &self.buf) {
            Ok(())
        } else {
            Err(DiskError::Io)
        }
    }

    /// Wywoływane przez `System` po skopiowaniu danych z pamięci do bufora.
    pub fn complete_write_dma(&mut self) {
        let r = self.write_buf();
        self.finish(r);
    }

    fn finish(&mut self, r: Result<(), DiskError>) {
        if r.is_ok() {
            self.lba = (self.lba + 1) & 0xFF_FFFF;
        }
        self.set_result(r);
    }

    pub fn advance_dma(&mut self) {
        self.dma = self.dma.wrapping_add(SECTOR_SIZE as u16);
    }

    /// Wykonuje rozkaz biblioteki na rekordzie wczytanym z pamięci.
    pub fn record_command(&mut self, cmd: u8, rec: &mut DiskRecord) {
        let d = self.drive;
        let r = match cmd {
            CMD_DIR_ENTRY => self.dev.library(LibraryOp::Entry(self.lba), rec),
            CMD_CREATE => self.dev.library(LibraryOp::Create, rec),
            CMD_DELETE => self.dev.library(LibraryOp::Delete, rec),
            CMD_MOUNT => self.dev.library(LibraryOp::Mount(d), rec),
            CMD_UNMOUNT => self.dev.library(LibraryOp::Unmount(d), rec),
            CMD_INFO => self.info(rec),
            CMD_SET_LABEL => self.set_label(&rec.label),
            _ => Err(DiskError::Invalid),
        };
        self.set_result(r);
    }

    fn info(&mut self, rec: &mut DiskRecord) -> Result<(), DiskError> {
        let d = self.drive;
        let sectors = self.dev.sectors(d);
        if sectors == 0 {
            return Err(DiskError::NoMedia);
        }
        *rec = DiskRecord::default();
        if !self.dev.drive_name(d, &mut rec.name) {
            return Err(DiskError::NoMedia);
        }
        rec.name[15] = 0;
        rec.sectors = sectors;
        rec.drive = d;
        let mut sec = [0u8; SECTOR_SIZE];
        if !self.dev.read_sector(d, 0, &mut sec) {
            return Err(DiskError::Io);
        }
        rec.set_label(label_from_sector(&sec));
        Ok(())
    }

    fn set_label(&mut self, label: &[u8; 32]) -> Result<(), DiskError> {
        let d = self.drive;
        if self.dev.sectors(d) == 0 {
            return Err(DiskError::NoMedia);
        }
        let mut sec = [0u8; SECTOR_SIZE];
        if !self.dev.read_sector(d, 0, &mut sec) {
            return Err(DiskError::Io);
        }
        write_label(&mut sec, super::until_nul(label));
        if self.dev.write_sector(d, 0, &sec) {
            Ok(())
        } else {
            Err(DiskError::Io)
        }
    }
}

/// Odczytuje etykietę z sektora 0 (do pierwszego zera lub znaku niedrukowalnego).
pub fn label_from_sector(sec: &[u8]) -> &[u8] {
    let area = &sec[LABEL_OFFSET..LABEL_OFFSET + LABEL_LEN];
    let n = area.iter().position(|&c| !(0x20..0x7F).contains(&c)).unwrap_or(area.len());
    &area[..n]
}

/// Zapisuje etykietę w sektorze 0 (pozostałe bajty pola zerowane).
pub fn write_label(sec: &mut [u8], label: &[u8]) {
    let area = &mut sec[LABEL_OFFSET..LABEL_OFFSET + LABEL_LEN + 1];
    area.fill(0);
    let n = label.len().min(LABEL_LEN);
    area[..n].copy_from_slice(&label[..n]);
}
