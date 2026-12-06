//! Urządzenia zewnętrzne Maszyny i interfejsy, które implementuje platforma.

#[cfg(feature = "atari")]
pub mod atari;
pub mod aux;
pub mod disk;
pub mod flashlib;
#[cfg(feature = "nes")]
pub mod nes;
pub mod net;
pub mod nvram;
pub mod psmfs;
pub mod sound;
pub mod terminal;
pub mod timer;
pub mod video;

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

/// Liczba napędów kontrolera dysków.
pub const DRIVES: u8 = 4;
/// Maksymalna długość nazwy dysku (bez kończącego zera).
pub const NAME_LEN: usize = 15;
/// Maksymalna długość etykiety (bez kończącego zera).
pub const LABEL_LEN: usize = 31;
/// Położenie etykiety w sektorze 0 dysku.
pub const LABEL_OFFSET: usize = 0x10;

/// Kody błędów kontrolera dysków (rejestr $FF2B).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum DiskError {
    NotFound = 1,
    Exists = 2,
    Busy = 3,
    Invalid = 4,
    Io = 5,
    Unsupported = 6,
    NoMedia = 7,
}

/// Opis dysku wymieniany z programem przez DMA (64 bajty):
///
/// | bajty | pole |
/// |-------|------|
/// | 0-15  | nazwa (ASCII, zakończona 0) |
/// | 16-47 | etykieta (ASCII, zakończona 0) |
/// | 48-50 | rozmiar w sektorach (big-endian) |
/// | 51    | napęd, w którym dysk jest podłączony ($FF = żaden) |
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskRecord {
    pub name: [u8; 16],
    pub label: [u8; 32],
    pub sectors: u32,
    pub drive: u8,
}

pub const RECORD_SIZE: usize = 64;

impl Default for DiskRecord {
    fn default() -> Self {
        DiskRecord { name: [0; 16], label: [0; 32], sectors: 0, drive: 0xFF }
    }
}

impl DiskRecord {
    pub fn from_bytes(b: &[u8; RECORD_SIZE]) -> Self {
        let mut r = DiskRecord::default();
        r.name.copy_from_slice(&b[0..16]);
        r.label.copy_from_slice(&b[16..48]);
        r.name[NAME_LEN] = 0;
        r.label[LABEL_LEN] = 0;
        r.sectors = u32::from_be_bytes([0, b[48], b[49], b[50]]);
        r.drive = b[51];
        r
    }

    pub fn to_bytes(&self) -> [u8; RECORD_SIZE] {
        let mut b = [0u8; RECORD_SIZE];
        b[0..16].copy_from_slice(&self.name);
        b[16..48].copy_from_slice(&self.label);
        b[48..51].copy_from_slice(&self.sectors.to_be_bytes()[1..]);
        b[51] = self.drive;
        b
    }

    /// Nazwa jako bajty do pierwszego zera.
    pub fn name_str(&self) -> &[u8] {
        until_nul(&self.name)
    }

    pub fn label_str(&self) -> &[u8] {
        until_nul(&self.label)
    }

    pub fn set_name(&mut self, s: &[u8]) {
        self.name = [0; 16];
        let n = s.len().min(NAME_LEN);
        self.name[..n].copy_from_slice(&s[..n]);
    }

    pub fn set_label(&mut self, s: &[u8]) {
        self.label = [0; 32];
        let n = s.len().min(LABEL_LEN);
        self.label[..n].copy_from_slice(&s[..n]);
    }
}

pub fn until_nul(b: &[u8]) -> &[u8] {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    &b[..n]
}

/// Operacje na bibliotece dysków (zbiorze obrazów dostępnych dla Maszyny).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryOp {
    /// Wypełnij rekord opisem n-tego dysku w bibliotece.
    Entry(u32),
    /// Utwórz dysk o nazwie, rozmiarze i etykiecie z rekordu.
    Create,
    /// Usuń dysk o nazwie z rekordu.
    Delete,
    /// Podłącz dysk o nazwie z rekordu do napędu.
    Mount(u8),
    /// Odłącz dysk od napędu.
    Unmount(u8),
}

/// Pamięć masowa Maszyny: napędy 0-3 i (opcjonalnie) biblioteka dysków.
///
/// Każde [`BlockDevice`] jest automatycznie jednonapędowym `Storage` (napęd 0)
/// bez biblioteki – tak działają `RamDisk` i `NullDisk`.
pub trait Storage {
    /// Liczba sektorów dysku w napędzie; 0 = napęd pusty.
    fn sectors(&self, drive: u8) -> u32;
    fn read_sector(&mut self, drive: u8, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool;
    fn write_sector(&mut self, drive: u8, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool;

    /// Nazwa dysku podłączonego do napędu.
    fn drive_name(&self, drive: u8, name: &mut [u8; 16]) -> bool {
        if self.sectors(drive) == 0 {
            return false;
        }
        *name = *b"DYSK\0\0\0\0\0\0\0\0\0\0\0\0";
        name[4] = b'0' + drive;
        true
    }

    /// Operacje na bibliotece dysków. Domyślnie niedostępne.
    fn library(&mut self, _op: LibraryOp, _rec: &mut DiskRecord) -> Result<(), DiskError> {
        Err(DiskError::Unsupported)
    }
}

impl<B: BlockDevice> Storage for B {
    fn sectors(&self, drive: u8) -> u32 {
        if drive == 0 {
            BlockDevice::sectors(self)
        } else {
            0
        }
    }
    fn read_sector(&mut self, drive: u8, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool {
        drive == 0 && BlockDevice::read_sector(self, lba, buf)
    }
    fn write_sector(&mut self, drive: u8, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool {
        drive == 0 && BlockDevice::write_sector(self, lba, buf)
    }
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
