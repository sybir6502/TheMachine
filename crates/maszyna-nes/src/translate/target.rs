//! Platforma, z której pochodzi tłumaczony kod 6502: NES albo Atari 800.
//!
//! Opisuje wszystko, czym platformy się różnią dla tłumacza: obraz pamięci
//! stałej (kod i dane), położenie RAM, rejestry układów i ich odpowiedniki
//! w przestrzeni Maszyny, położenie zmiennych biblioteki oraz tryb dziesiętny.

/// Rodzaj platformy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Nes,
    Atari,
}

/// Atari: przełączanie banków kartridża (zapis pod `$D500-$D5FF`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Banking {
    /// Zwykły kartridż 8 lub 16 KB.
    None,
    /// XEGS: banki 8 KB w `$8000-$9FFF` (numer = wartość & (banki-1)), ostatni bank
    /// na stałe w `$A000-$BFFF`; `switchable` – bit 7 wyłącza kartridż (RAM).
    Xegs { banks: usize, switchable: bool },
    /// MegaCart: banki 16 KB w `$8000-$BFFF`, bit 7 wyłącza kartridż.
    Mega { banks: usize },
}

impl Banking {
    /// Liczba banków (1 – bez przełączania).
    pub fn banks(&self) -> usize {
        match *self {
            Banking::None => 1,
            Banking::Xegs { banks, .. } | Banking::Mega { banks } => banks,
        }
    }

    /// Okno przełączane `[od, do)`.
    pub fn window(&self) -> (u16, u32) {
        match self {
            Banking::None => (0, 0),
            Banking::Xegs { .. } => (0x8000, 0xA000),
            Banking::Mega { .. } => (0x8000, 0xC000),
        }
    }

    /// Czy bit 7 zapisu wyłącza kartridż.
    pub fn can_disable(&self) -> bool {
        matches!(self, Banking::Xegs { switchable: true, .. } | Banking::Mega { .. })
    }

    /// Stan po zapisie wartości `v` pod `$D5xx`: (bank, kartridż włączony).
    pub fn select(&self, v: u8) -> (usize, bool) {
        let bank = v as usize & (self.banks() - 1);
        (bank, !(self.can_disable() && v & 0x80 != 0))
    }

    /// Obraz 16 KB `$8000-$BFFF` przy banku `k` (`data` – cały kartridż).
    pub fn view(&self, data: &[u8], k: usize) -> Vec<u8> {
        match *self {
            Banking::None => {
                let mut v = vec![0xFF; 0x4000 - data.len()];
                v.extend_from_slice(data);
                v
            }
            Banking::Xegs { banks, .. } => {
                let mut v = data[k * 0x2000..(k + 1) * 0x2000].to_vec();
                v.extend_from_slice(&data[(banks - 1) * 0x2000..banks * 0x2000]);
                v
            }
            Banking::Mega { .. } => data[k * 0x4000..(k + 1) * 0x4000].to_vec(),
        }
    }
}

/// Gdzie leży bajt pamięci 6502 (adres stały).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loc {
    /// RAM w stronie zerowej (adresowanie bezpośrednie 6809).
    Dp(u8),
    /// RAM (`true`) lub ROM pod adresem 6809.
    Mem(u16, bool),
    /// Rejestr urządzenia pod adresem 6809.
    Io(u16),
    /// Nic (odczyt daje stałą wartość, zapis jest ignorowany).
    Open(u8),
    /// ROM poza oknami Maszyny (system Atari): odczyt przez bibliotekę.
    Far,
}

/// Opis platformy dla tłumacza.
#[derive(Clone)]
pub struct Target {
    pub kind: Kind,
    /// Obraz pamięci 6502 (64 KB): kod i dane stałe pod swoimi adresami.
    pub image: Vec<u8>,
    /// Bajty ROM (tu może leżeć tłumaczony kod).
    pub rom: Vec<bool>,
    /// NES: rozmiar PRG-ROM (16 lub 32 KB).
    pub prg_size: usize,
    /// Atari: koniec RAM (wyłącznie), np. `$A000` przy kartridżu 8 KB.
    pub ram_end: u16,
    /// Atari: obszar kartridża `[początek, koniec)`.
    pub cart: (u16, u32),
    /// Adres zmiennych biblioteki (R_XH...).
    pub rb: u16,
    /// Początek biblioteki.
    pub rt_base: u16,
    /// Atari: plik dla portu programu karty (np. `.xex`), może być pusty.
    pub program: Vec<u8>,
    /// Bajty RAM, w których może leżeć tłumaczony kod (np. segmenty `.xex`; obraz
    /// w `image` – zawartość oczekiwana, pilnowana w czasie działania).
    pub ram_code: Vec<bool>,
    /// Atari: przełączanie banków kartridża i pełny obraz kartridża.
    pub banking: Banking,
    pub cart_data: Vec<u8>,
    /// Bank pokazany w oknie przełączanym (`Some` – program tłumaczony dla tego banku:
    /// kod tylko w oknie; `None` – kod poza oknem).
    pub bank: Option<usize>,
}

/// Rejestry karty Atari w przestrzeni Maszyny.
pub const ATARI_GTIA: u16 = 0xFFA0;
pub const ATARI_POKEY: u16 = 0xFFC0;
pub const ATARI_ANTIC: u16 = 0xFFD0;
pub const ATARI_PIA: u16 = 0xFFE0;
/// Port programu karty (`$D100` dane, `$D101` stan).
pub const ATARI_XPORT: u16 = 0xFFE4;
/// Początek systemu operacyjnego Atari (ROM poza oknami Maszyny).
pub const ATARI_OS: u16 = 0xD800;

impl Target {
    /// Gra NES (PRG-ROM 16 lub 32 KB od `$8000`).
    pub fn nes(prg_image: Vec<u8>, prg_size: usize) -> Target {
        let mut image = vec![0u8; 0x10000];
        image[0x8000..].copy_from_slice(&prg_image);
        let rom = (0..0x10000).map(|a| a >= 0x8000).collect();
        Target { kind: Kind::Nes, image, rom, prg_size, ram_end: 0x0800, cart: (0x8000, 0x10000), rb: 0x0800, rt_base: 0x0A00, program: Vec::new(), ram_code: vec![false; 0x10000], banking: Banking::None, cart_data: Vec::new(), bank: None }
    }

    /// Atari 800: kartridż `cart` od `base` i system operacyjny od `$D800`.
    pub fn atari(cart: &[u8], base: u16, os: &[u8]) -> Target {
        let mut image = vec![0xFFu8; 0x10000];
        let mut rom = vec![false; 0x10000];
        let end = base as usize + cart.len();
        image[base as usize..end].copy_from_slice(cart);
        rom[base as usize..end].iter_mut().for_each(|r| *r = true);
        let os_at = 0x10000 - os.len();
        image[os_at..].copy_from_slice(os);
        rom[os_at..].iter_mut().for_each(|r| *r = true);
        let ram_end = if cart.is_empty() { 0xC000 } else { base };
        Target { kind: Kind::Atari, image, rom, prg_size: 0, ram_end, cart: (base, end as u32), rb: 0xFC00, rt_base: 0xC000, program: Vec::new(), ram_code: vec![false; 0x10000], banking: Banking::None, cart_data: Vec::new(), bank: None }
    }

    pub fn is_atari(&self) -> bool {
        self.kind == Kind::Atari
    }

    /// Bajt obrazu pamięci stałej.
    #[inline]
    pub fn read(&self, a: u16) -> u8 {
        self.image[a as usize]
    }

    #[inline]
    pub fn is_rom(&self, a: u16) -> bool {
        self.rom[a as usize]
    }

    /// ROM, którego treść się nie zmienia (poza oknem banków kartridża).
    #[inline]
    pub fn is_fixed_rom(&self, a: u16) -> bool {
        self.rom[a as usize] && !(self.banking != Banking::None && self.in_window(a))
    }

    /// Czy pod adresem może leżeć tłumaczony kod (ROM albo kod w RAM)? Przy
    /// kartridżu z bankami: w oknie przełączanym tylko w programie banku, poza
    /// oknem tylko w programie głównym.
    #[inline]
    pub fn is_code(&self, a: u16) -> bool {
        if self.in_window(a) != self.bank.is_some() {
            return false;
        }
        self.rom[a as usize] || self.ram_code[a as usize]
    }

    /// Adres w oknie przełączanym kartridża.
    #[inline]
    pub fn in_window(&self, a: u16) -> bool {
        let (lo, hi) = self.banking.window();
        a >= lo && (a as u32) < hi
    }

    /// Atari, kartridż z bankami: obraz z bankiem `k` w oknie (program tego banku).
    pub fn with_bank(&self, k: usize) -> Target {
        let mut t = self.clone();
        let v = self.banking.view(&self.cart_data, k);
        t.image[0x8000..0xC000].copy_from_slice(&v);
        t.bank = Some(k);
        t
    }

    /// Atari: kartridż z bankami (`data` – cały obraz); okno pokazuje bank 0.
    pub fn atari_banked(data: &[u8], banking: Banking, os: &[u8]) -> Target {
        let view = banking.view(data, 0);
        let mut t = Target::atari(&view, 0x8000, os);
        t.banking = banking;
        t.cart_data = data.to_vec();
        t
    }

    /// Zapis pod adres sterujący kartridżem (`$D5xx`), gdy ma banki.
    pub fn is_cctl(&self, a: u16) -> bool {
        self.banking != Banking::None && a >> 8 == 0xD5
    }

    /// Zapis, który musi przejść przez bibliotekę (przełączenie banku albo RAM pod
    /// kartridżem, który można wyłączyć).
    pub fn lib_store(&self, a: u16) -> bool {
        self.is_cctl(a) || (self.banking.can_disable() && (0x8000..0xC000).contains(&a))
    }

    /// Zakres `[b, b+255]` dotyka adresów [`Self::lib_store`]?
    pub fn lib_store_range(&self, b: u16) -> bool {
        if self.banking == Banking::None {
            return false;
        }
        let e = (b as u32 + 255).min(0xFFFF) as u16;
        let (p0, p1) = (b >> 8, e >> 8);
        (p0..=p1).any(|p| self.lib_store(p << 8))
    }

    /// Atari: kod w RAM (`segs` – adres i bajty, w kolejności ładowania; później
    /// nadpisują wcześniejsze). Strony `$00-$03` (zmienne systemu, stos) i ROM pomijane.
    pub fn add_ram_code(&mut self, segs: &[(u16, Vec<u8>)]) {
        for (start, data) in segs {
            for (k, &b) in data.iter().enumerate() {
                let a = *start as usize + k;
                if (0x0400..0xC000).contains(&a) && !self.rom[a] {
                    self.image[a] = b;
                    self.ram_code[a] = true;
                }
            }
        }
    }

    /// Adres 6809 zmiennej biblioteki (przesunięcie od R_XH).
    #[inline]
    pub fn r(&self, off: u16) -> u16 {
        self.rb + off
    }

    /// NES: adres 6809 bajtu PRG-ROM spod adresu NES `a` (>= $8000).
    pub fn prg6809(&self, a: u16) -> u16 {
        if self.prg_size == 0x4000 {
            0x8000 | (a & 0x3FFF)
        } else {
            a - 0x4000
        }
    }

    /// Czy adres to rejestr urządzenia (dostęp w dokładnym cyklu)?
    pub fn is_io(&self, a: u16) -> bool {
        match self.kind {
            Kind::Nes => (0x2000..=0x401F).contains(&a),
            Kind::Atari => matches!(a >> 8, 0xD0..=0xD4),
        }
    }

    /// Najmniejszy i największy adres rejestrów urządzeń.
    pub fn io_range(&self) -> (u16, u16) {
        match self.kind {
            Kind::Nes => (0x2000, 0x401F),
            Kind::Atari => (0xD000, 0xD4FF),
        }
    }

    /// Rejestr stanu, którego odczyt w pętli czekania karta umie przewijać ($2002 NES).
    pub fn idle_status(&self, a: u16) -> bool {
        self.kind == Kind::Nes && (0x2000..0x4000).contains(&a) && a & 7 == 2
    }

    /// Atari: adres rejestru w przestrzeni Maszyny.
    pub fn atari_reg(a: u16) -> u16 {
        let r = a & 0xFF;
        match a >> 8 {
            0xD0 => ATARI_GTIA + (r & 0x1F),
            0xD2 => ATARI_POKEY + (r & 0x0F),
            0xD1 => ATARI_XPORT + (r & 0x01),
            0xD3 => ATARI_PIA + (r & 0x03),
            _ => ATARI_ANTIC + (r & 0x0F),
        }
    }

    pub fn loc(&self, a: u16) -> Loc {
        match self.kind {
            Kind::Nes => match a {
                0x0000..=0x1FFF => {
                    let r = a & 0x7FF;
                    if r < 0x100 {
                        Loc::Dp(r as u8)
                    } else {
                        Loc::Mem(r, true)
                    }
                }
                0x2000..=0x3FFF => Loc::Io(0xFF80 + (a & 7)),
                0x4000..=0x401F => Loc::Io(0xFFA0 + (a - 0x4000)),
                0x4020..=0x7FFF => Loc::Open((a >> 8) as u8),
                _ => Loc::Mem(self.prg6809(a), false),
            },
            Kind::Atari => {
                if a < 0x100 {
                    Loc::Dp(a as u8)
                } else if a < 0xC000 {
                    Loc::Mem(a, !self.is_rom(a))
                } else if self.is_io(a) {
                    Loc::Io(Self::atari_reg(a))
                } else if a >= ATARI_OS {
                    Loc::Far
                } else {
                    Loc::Open(0xFF)
                }
            }
        }
    }

    /// Zakres [b, b+255] odwzorowany liniowo? Zwraca (adres 6809 dla b, czy RAM do zapisu).
    pub fn linear(&self, b: u16) -> Option<(u16, bool)> {
        let end = b as u32 + 255;
        match self.kind {
            Kind::Nes => {
                if end <= 0x07FF {
                    return Some((b, true));
                }
                if b >= 0x8000 && end <= 0xFFFF {
                    let m0 = self.prg6809(b) as u32;
                    let m1 = self.prg6809(end as u16) as u32;
                    if m1 == m0 + 255 {
                        return Some((m0 as u16, false));
                    }
                }
                None
            }
            Kind::Atari => {
                if end >= 0xC000 {
                    return None;
                }
                let (r0, r1) = (self.is_rom(b), self.is_rom(end as u16));
                if r0 != r1 {
                    return None;
                }
                Some((b, !r0))
            }
        }
    }

    /// Strona 6502 -> starszy bajt adresu 6809 dla odczytu; `$FF` = urządzenie,
    /// pusta szyna lub ROM poza oknami (przez bibliotekę).
    pub fn rdmap(&self, h: u16) -> u8 {
        match self.kind {
            Kind::Nes => match h {
                0x00..=0x1F => (h & 7) as u8,
                0x20..=0x7F => 0xFF,
                _ => (self.prg6809(h << 8) >> 8) as u8,
            },
            Kind::Atari => {
                if h < 0xC0 {
                    h as u8
                } else {
                    0xFF
                }
            }
        }
    }

    /// Strona 6502 -> starszy bajt adresu 6809 dla zapisu; `$FF` = urządzenie lub ignorowany.
    pub fn wrmap(&self, h: u16) -> u8 {
        match self.kind {
            Kind::Nes => {
                if h < 0x20 {
                    (h & 7) as u8
                } else {
                    0xFF
                }
            }
            Kind::Atari => {
                if h < 0xC0 && !self.is_rom(h << 8) {
                    h as u8
                } else {
                    0xFF
                }
            }
        }
    }

    /// Czy ADC/SBC może działać w trybie dziesiętnym?
    pub fn decimal(&self) -> bool {
        self.kind == Kind::Atari
    }
}
