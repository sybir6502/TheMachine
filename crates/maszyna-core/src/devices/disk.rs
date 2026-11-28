//! Kontroler dysku. Rejestry względem $FF20:
//!
//! | off | R                         | W                               |
//! |-----|---------------------------|---------------------------------|
//! | 0   | status                    | rozkaz                          |
//! | 1-3 | LBA (b23-16, b15-8, b7-0) | LBA                             |
//! | 4   | dane z bufora (PIO)       | dane do bufora (PIO)            |
//! | 5-6 | adres DMA (hi, lo)        | adres DMA                       |
//! | 7-9 | pojemność w sektorach     | –                               |
//!
//! Status: b7 = nośnik obecny, b6 = błąd ostatniej operacji, b0 = bufor ma dane do odczytu.
//!
//! Rozkazy: $00 zeruj wskaźnik bufora, $01 czytaj sektor do bufora,
//! $02 zapisz bufor do sektora, $03 czytaj sektor przez DMA do pamięci,
//! $04 zapisz sektor z pamięci przez DMA. Operacje wykonują się natychmiast.
//! Po udanej operacji LBA zwiększa się o 1, a adres DMA o 512 – kolejne
//! sektory można czytać po prostu powtarzając rozkaz.
//! Adres DMA jest adresem CPU (tłumaczonym przez MMU w chwili transferu).

use super::{BlockDevice, SECTOR_SIZE};

pub const CMD_RESET_PTR: u8 = 0x00;
pub const CMD_READ: u8 = 0x01;
pub const CMD_WRITE: u8 = 0x02;
pub const CMD_READ_DMA: u8 = 0x03;
pub const CMD_WRITE_DMA: u8 = 0x04;

pub struct DiskController<D: BlockDevice> {
    pub dev: D,
    pub buf: [u8; SECTOR_SIZE],
    ptr: usize,
    lba: u32,
    pub dma: u16,
    error: bool,
    readable: bool,
}

/// Co Maszyna ma zrobić po rozkazie (DMA wymaga dostępu do pamięci).
pub enum DiskAction {
    None,
    DmaToMemory,
    DmaFromMemory,
}

impl<D: BlockDevice> DiskController<D> {
    pub fn new(dev: D) -> Self {
        DiskController { dev, buf: [0; SECTOR_SIZE], ptr: 0, lba: 0, dma: 0, error: false, readable: false }
    }

    pub fn reset(&mut self) {
        self.ptr = 0;
        self.lba = 0;
        self.dma = 0;
        self.error = false;
        self.readable = false;
    }

    pub fn read(&mut self, reg: u8) -> u8 {
        let size = self.dev.sectors();
        match reg {
            0 => {
                let mut s = 0;
                if size > 0 {
                    s |= 0x80;
                }
                if self.error {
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
            _ => 0xFF,
        }
    }

    /// Zapis rejestru. Dla rozkazów DMA zwraca akcję, którą wykona `System`.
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
            _ => {}
        }
        DiskAction::None
    }

    fn command(&mut self, cmd: u8) -> DiskAction {
        self.ptr = 0;
        match cmd {
            CMD_RESET_PTR => {
                self.error = false;
                DiskAction::None
            }
            CMD_READ | CMD_READ_DMA => {
                let ok = self.lba < self.dev.sectors() && self.dev.read_sector(self.lba, &mut self.buf);
                self.finish(ok);
                self.readable = ok && cmd == CMD_READ;
                if ok && cmd == CMD_READ_DMA {
                    DiskAction::DmaToMemory
                } else {
                    DiskAction::None
                }
            }
            CMD_WRITE => {
                let ok = self.lba < self.dev.sectors() && self.dev.write_sector(self.lba, &self.buf);
                self.finish(ok);
                DiskAction::None
            }
            CMD_WRITE_DMA => {
                if self.lba < self.dev.sectors() {
                    DiskAction::DmaFromMemory
                } else {
                    self.finish(false);
                    DiskAction::None
                }
            }
            _ => {
                self.error = true;
                DiskAction::None
            }
        }
    }

    /// Wywoływane przez `System` po skopiowaniu danych z pamięci do bufora.
    pub fn complete_write_dma(&mut self) {
        let ok = self.dev.write_sector(self.lba, &self.buf);
        self.finish(ok);
    }

    fn finish(&mut self, ok: bool) {
        self.error = !ok;
        if ok {
            self.lba = (self.lba + 1) & 0xFF_FFFF;
        }
    }

    pub fn advance_dma(&mut self) {
        self.dma = self.dma.wrapping_add(SECTOR_SIZE as u16);
    }
}
