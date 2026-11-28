//! Urządzenia zewnętrzne Maszyny i interfejsy, które implementuje platforma.

pub mod disk;
pub mod terminal;
pub mod timer;

pub const SECTOR_SIZE: usize = 512;

/// Terminal znakowy (ASCII). Implementuje go platforma (stdin/stdout, UART, USB CDC...).
pub trait Terminal {
    /// Zwraca znak, jeśli jakiś czeka (nie blokuje).
    fn poll(&mut self) -> Option<u8>;
    /// Wysyła znak.
    fn put(&mut self, byte: u8);
}

/// Urządzenie blokowe o sektorach 512 B (obraz dysku w pliku, karta SD, flash...).
pub trait BlockDevice {
    /// Liczba sektorów; 0 oznacza brak nośnika.
    fn sectors(&self) -> u32;
    fn read_sector(&mut self, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool;
    fn write_sector(&mut self, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool;
}

/// Brak terminala.
pub struct NullTerminal;
impl Terminal for NullTerminal {
    fn poll(&mut self) -> Option<u8> {
        None
    }
    fn put(&mut self, _byte: u8) {}
}

/// Brak dysku.
pub struct NullDisk;
impl BlockDevice for NullDisk {
    fn sectors(&self) -> u32 {
        0
    }
    fn read_sector(&mut self, _lba: u32, _buf: &mut [u8; SECTOR_SIZE]) -> bool {
        false
    }
    fn write_sector(&mut self, _lba: u32, _buf: &[u8; SECTOR_SIZE]) -> bool {
        false
    }
}

/// Dysk w buforze pamięci (np. obraz wkompilowany we flash mikrokontrolera).
pub struct RamDisk<'a> {
    pub data: &'a mut [u8],
}
impl BlockDevice for RamDisk<'_> {
    fn sectors(&self) -> u32 {
        (self.data.len() / SECTOR_SIZE) as u32
    }
    fn read_sector(&mut self, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool {
        let off = lba as usize * SECTOR_SIZE;
        match self.data.get(off..off + SECTOR_SIZE) {
            Some(s) => {
                buf.copy_from_slice(s);
                true
            }
            None => false,
        }
    }
    fn write_sector(&mut self, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool {
        let off = lba as usize * SECTOR_SIZE;
        match self.data.get_mut(off..off + SECTOR_SIZE) {
            Some(s) => {
                s.copy_from_slice(buf);
                true
            }
            None => false,
        }
    }
}
