//! Kartridże Atari 800: surowy obraz (`.rom`, 8 lub 16 KB) albo plik `.car`
//! (nagłówek „CART”, typ 1 = 8 KB, 2 = 16 KB). Kartridże z przełączaniem
//! banków przyjdą później.

#[derive(Clone, Debug)]
pub struct Cart {
    pub data: Vec<u8>,
    /// Adres początku: `$A000` (8 KB) albo `$8000` (16 KB).
    pub base: u16,
}

impl Cart {
    pub fn parse(file: &[u8]) -> Result<Cart, String> {
        let data = if file.len() >= 16 && &file[..4] == b"CART" {
            let kind = u32::from_be_bytes([file[4], file[5], file[6], file[7]]);
            let data = &file[16..];
            match (kind, data.len()) {
                (1, 8192) | (2, 16384) => data.to_vec(),
                (1 | 2, n) => return Err(format!("plik .car: zła długość danych ({n} B)")),
                (k, _) => return Err(format!("kartridż typu {k} nie jest jeszcze obsługiwany (są: 1 = 8 KB, 2 = 16 KB)")),
            }
        } else {
            file.to_vec()
        };
        let base = match data.len() {
            8192 => 0xA000,
            16384 => 0x8000,
            n => return Err(format!("obraz kartridża ma {n} B (obsługiwane: 8 i 16 KB)")),
        };
        Ok(Cart { data, base })
    }

    /// Bajt kartridża pod adresem Atari (`None` poza kartridżem).
    #[inline]
    pub fn get(&self, addr: u16) -> Option<u8> {
        (addr >= self.base && addr < 0xC000).then(|| self.data[(addr - self.base) as usize])
    }
}
