//! Kartridże Atari 800: surowy obraz (`.rom`, 8 lub 16 KB) albo plik `.car`
//! (nagłówek „CART”, typ i suma kontrolna, potem dane). Obsługiwane typy `.car`:
//!
//! | typ | kartridż | banki |
//! |---|---|---|
//! | 1, 2 | zwykły 8 / 16 KB | – |
//! | 12-14, 23-25 | XEGS 32 KB - 1 MB | 8 KB w `$8000-$9FFF`, ostatni na stałe w `$A000-$BFFF` |
//! | 33-38 | XEGS z wyłączaniem 32 KB - 1 MB | jak XEGS; bit 7 wyłącza kartridż |
//! | 26-32 | MegaCart 16 KB - 1 MB | 16 KB w `$8000-$BFFF`; bit 7 wyłącza kartridż |
//!
//! Bank wybiera zapis pod dowolny adres `$D500-$D5FF` (numer = wartość & (banki-1)).
//! Po włączeniu – bank 0.

pub use maszyna_nes::translate::target::Banking;

#[derive(Clone, Debug)]
pub struct Cart {
    pub data: Vec<u8>,
    /// Adres początku: `$A000` (8 KB) albo `$8000` (16 KB i kartridże z bankami).
    pub base: u16,
    pub banking: Banking,
    /// Stan: bank w oknie i czy kartridż jest włączony.
    pub bank: usize,
    pub enabled: bool,
}

/// Typ `.car` -> (przełączanie banków, rozmiar danych).
fn car_kind(kind: u32) -> Option<(Banking, usize)> {
    const K: usize = 1024;
    let xegs = |banks: usize, switchable: bool| Some((Banking::Xegs { banks, switchable }, banks * 8 * K));
    let mega = |banks: usize| Some((Banking::Mega { banks }, banks * 16 * K));
    match kind {
        1 => Some((Banking::None, 8 * K)),
        2 => Some((Banking::None, 16 * K)),
        12 => xegs(4, false),
        13 => xegs(8, false),
        14 => xegs(16, false),
        23 => xegs(32, false),
        24 => xegs(64, false),
        25 => xegs(128, false),
        33..=38 => xegs(4 << (kind - 33), true),
        26..=32 => mega(1 << (kind - 26)),
        _ => None,
    }
}

impl Cart {
    pub fn parse(file: &[u8]) -> Result<Cart, String> {
        let (data, banking) = if file.len() >= 16 && &file[..4] == b"CART" {
            let kind = u32::from_be_bytes([file[4], file[5], file[6], file[7]]);
            let data = &file[16..];
            let Some((banking, size)) = car_kind(kind) else {
                return Err(format!(
                    "kartridż typu {kind} nie jest obsługiwany (są: 1, 2 – 8 / 16 KB, 12-14 i 23-25 – XEGS, 33-38 – XEGS z wyłączaniem, 26-32 – MegaCart)"
                ));
            };
            if data.len() != size {
                return Err(format!("plik .car typu {kind}: zła długość danych ({} B zamiast {size})", data.len()));
            }
            (data.to_vec(), banking)
        } else {
            (file.to_vec(), Banking::None)
        };
        let base = match (data.len(), banking) {
            (8192, Banking::None) => 0xA000,
            (16384, Banking::None) => 0x8000,
            (n, Banking::None) => return Err(format!("obraz kartridża ma {n} B (obsługiwane: 8 i 16 KB; większe – jako plik .car z typem)")),
            _ => 0x8000,
        };
        Ok(Cart { data, base, banking, bank: 0, enabled: true })
    }

    /// Bajt kartridża pod adresem Atari (`None` poza kartridżem albo gdy wyłączony).
    #[inline]
    pub fn get(&self, addr: u16) -> Option<u8> {
        if !self.enabled || addr < self.base || addr >= 0xC000 {
            return None;
        }
        let off = (addr - 0x8000) as usize;
        Some(match self.banking {
            Banking::None => self.data[(addr - self.base) as usize],
            Banking::Xegs { banks, .. } => {
                if off < 0x2000 {
                    self.data[self.bank * 0x2000 + off]
                } else {
                    self.data[(banks - 1) * 0x2000 + off - 0x2000]
                }
            }
            Banking::Mega { .. } => self.data[self.bank * 0x4000 + off],
        })
    }

    /// Zapis pod `$D5xx`.
    pub fn control(&mut self, v: u8) {
        if self.banking != Banking::None {
            (self.bank, self.enabled) = self.banking.select(v);
        }
    }

    /// Bank pokazany pod adresem `a` (`None`: poza oknem przełączanym, kartridż
    /// bez banków albo wyłączony).
    pub fn bank_at(&self, a: u16) -> Option<usize> {
        let (lo, hi) = self.banking.window();
        (self.enabled && a >= lo && (a as u32) < hi).then_some(self.bank)
    }

    /// Adres w oknie przełączanym (niezależnie od stanu).
    pub fn in_window(&self, a: u16) -> bool {
        let (lo, hi) = self.banking.window();
        a >= lo && (a as u32) < hi
    }

    /// Plik `.car` z danymi `data` i typem `kind`.
    pub fn car_file(kind: u32, data: &[u8]) -> Vec<u8> {
        let sum = data.iter().fold(0u32, |s, &b| s.wrapping_add(b as u32));
        let mut f = b"CART".to_vec();
        f.extend_from_slice(&kind.to_be_bytes());
        f.extend_from_slice(&sum.to_be_bytes());
        f.extend_from_slice(&[0; 4]);
        f.extend_from_slice(data);
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xegs_banks() {
        let mut d = vec![0u8; 0x8000];
        for k in 0..4 {
            d[k * 0x2000] = k as u8;
        }
        let mut c = Cart::parse(&Cart::car_file(12, &d)).unwrap();
        assert_eq!((c.get(0x8000), c.get(0xA000)), (Some(0), Some(3)));
        c.control(2);
        assert_eq!(c.get(0x8000), Some(2));
        c.control(0x85);
        assert_eq!((c.get(0x8000), c.bank), (Some(1), 1));
        let mut s = Cart::parse(&Cart::car_file(33, &d)).unwrap();
        s.control(0x80);
        assert_eq!(s.get(0x8000), None);
        assert!(Cart::parse(&Cart::car_file(12, &d[..0x4000])).is_err());
    }
}
