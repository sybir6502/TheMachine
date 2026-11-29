//! Pamięć ustawień (64 bajty, nieulotna – trwa po restarcie i wyłączeniu).
//!
//! Odpowiednik zworek z numerem stacji w Econecie albo pamięci CMOS w późniejszych
//! komputerach. Platforma przechowuje zawartość w pliku (PC) lub we flashu (Pico)
//! i zapisuje ją, gdy [`Nvram::take_dirty`] zwróci `true`.
//!
//! Rejestry względem $FF52:
//!
//! | off | R                                   | W                          |
//! |-----|-------------------------------------|----------------------------|
//! | 0   | numer bajtu (0-63)                  | numer bajtu (0-63)         |
//! | 1   | wartość bajtu, potem numer + 1      | wartość bajtu, potem numer + 1 |
//!
//! Układ zawartości:
//!
//! | bajty | znaczenie |
//! |-------|-----------|
//! | 0-1   | znacznik „NV” (tylko do odczytu dla programu) |
//! | 2     | numer stacji 1-254; 0 = sieć wyłączona |
//! | 3-18  | nazwa sieci (ASCII, uzupełniona zerami) |
//! | 19    | zgoda na operacje bezpośrednie: 0 nie, 1 tak (z zatwierdzaniem) |
//! | 20-63 | zapas |

pub const NVRAM_SIZE: usize = 64;
pub const NV_MAGIC: [u8; 2] = *b"NV";
pub const NV_STATION: usize = 2;
pub const NV_NET: usize = 3;
pub const NET_NAME_LEN: usize = 16;
pub const NV_DIRECT: usize = 19;

pub struct Nvram {
    data: [u8; NVRAM_SIZE],
    addr: u8,
    dirty: bool,
}

impl Default for Nvram {
    fn default() -> Self {
        Self::new()
    }
}

impl Nvram {
    /// Pusta (sformatowana) pamięć: znacznik, sieć wyłączona.
    pub fn new() -> Self {
        let mut data = [0; NVRAM_SIZE];
        data[..2].copy_from_slice(&NV_MAGIC);
        Nvram { data, addr: 0, dirty: false }
    }

    /// Wczytuje zapisaną zawartość. Zwraca `false` (i zostawia pustą pamięć),
    /// gdy dane mają zły rozmiar lub znacznik.
    pub fn load(&mut self, bytes: &[u8]) -> bool {
        if bytes.len() != NVRAM_SIZE || bytes[..2] != NV_MAGIC {
            *self = Self::new();
            return false;
        }
        self.data.copy_from_slice(bytes);
        self.dirty = false;
        true
    }

    pub fn bytes(&self) -> &[u8; NVRAM_SIZE] {
        &self.data
    }

    /// Czy zawartość zmieniła się od ostatniego wywołania (do zapisania przez platformę).
    pub fn take_dirty(&mut self) -> bool {
        core::mem::take(&mut self.dirty)
    }

    pub fn station(&self) -> u8 {
        self.data[NV_STATION]
    }

    pub fn net_name(&self) -> &[u8] {
        super::until_nul(&self.data[NV_NET..NV_NET + NET_NAME_LEN])
    }

    pub fn direct_ops(&self) -> bool {
        self.data[NV_DIRECT] != 0
    }

    pub fn set(&mut self, index: usize, val: u8) {
        if (2..NVRAM_SIZE).contains(&index) && self.data[index] != val {
            self.data[index] = val;
            self.dirty = true;
        }
    }

    /// Numer stacji (255 – „wszyscy” – jest niedozwolony i zamieniany na 0).
    pub fn set_station(&mut self, n: u8) {
        self.set(NV_STATION, if n == 255 { 0 } else { n });
    }

    /// Nazwa sieci: do 16 znaków, małe litery zamieniane na wielkie.
    pub fn set_net_name(&mut self, name: &[u8]) {
        for i in 0..NET_NAME_LEN {
            let c = name.get(i).copied().unwrap_or(0).to_ascii_uppercase();
            self.set(NV_NET + i, c);
        }
    }

    pub fn set_direct_ops(&mut self, on: bool) {
        self.set(NV_DIRECT, on as u8);
    }

    pub fn reset(&mut self) {
        self.addr = 0;
    }

    fn next(&mut self) {
        self.addr = (self.addr + 1) % NVRAM_SIZE as u8;
    }

    pub fn read(&mut self, reg: u8) -> u8 {
        match reg {
            0 => self.addr,
            1 => {
                let v = self.data[self.addr as usize];
                self.next();
                v
            }
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, reg: u8, val: u8) {
        match reg {
            0 => self.addr = val % NVRAM_SIZE as u8,
            1 => {
                self.set(self.addr as usize, val);
                self.next();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_and_persistence() {
        let mut n = Nvram::new();
        n.write(0, NV_STATION as u8);
        n.write(1, 5);
        for &c in b"DOM\0" {
            n.write(1, c);
        }
        assert!(n.take_dirty());
        assert!(!n.take_dirty());
        assert_eq!(n.station(), 5);
        assert_eq!(n.net_name(), b"DOM");
        // znacznik chroniony przed zapisem
        n.write(0, 0);
        n.write(1, 0);
        assert_eq!(n.bytes()[0], b'N');
        // odczyt z autoinkrementacją
        n.write(0, 2);
        assert_eq!((n.read(1), n.read(1), n.read(0)), (5, b'D', 4));

        let saved = *n.bytes();
        let mut m = Nvram::new();
        assert!(m.load(&saved));
        assert_eq!(m.station(), 5);
        assert!(!m.load(&[0; 64]));
        assert_eq!(m.station(), 0);
        m.set_net_name(b"siec-domowa-z-dlugaa");
        assert_eq!(m.net_name(), b"SIEC-DOMOWA-Z-DL");
        m.set_station(255);
        assert_eq!(m.station(), 0);
    }
}
