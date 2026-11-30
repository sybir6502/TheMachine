//! Karta NES: układ graficzny zgodny z PPU 2C02, dźwiękowy zgodny z APU 2A03,
//! dwa porty pada NES i zegar czasu wirtualnego procesora NES.
//!
//! Karta pozwala uruchamiać na Maszynie gry NES przetłumaczone na kod 6809
//! (`maszyna nes translate`). Program gry jest w całości kodem 6809; karta
//! zastępuje tylko sprzęt, którego Maszyna nie ma: grafikę z kafelków i duszków
//! oraz dźwięk NES.
//!
//! ## Czas wirtualny
//!
//! Karta liczy czas w cyklach procesora NES (1 789 773 Hz), a nie w cyklach 6809.
//! Przetłumaczony kod co kawałek („segment”) zgłasza, ile cykli zajęłyby jego
//! rozkazy na oryginalnym procesorze 6502; PPU i APU posuwają się dokładnie o tyle.
//! Dzięki temu obraz, dźwięk i chwile przerwań nie zależą od szybkości 6809.
//!
//! ## Rejestry (widoczne, gdy SYSCTL b1 = 1)
//!
//! | adres | znaczenie |
//! |---|---|
//! | `$FE00-$FE7F` | okno czasu: pobranie rozkazu spod `$FE00+n` zgłasza segment n cykli. Gdy w tym czasie nie wypada przerwanie, czas rośnie o n i karta podaje rozkaz `RTS`; w przeciwnym razie czas stoi, a karta podaje `JMP` pod adres trybu dokładnego (`$FF8A`). Program wchodzi tu przez `JSR` (bez zmiany znaczników). |
//! | `$FE80-$FE9F` | pętla czekania na zmianę RAM (okres p = adres-$FE80): karta przewija czas o całe obroty pętli aż do przerwania; podaje `RTS` |
//! | `$FEA0-$FEBF` | jak wyżej, dla pętli czytających `$2002` (zatrzymuje się też przed zmianą stanu PPU) |
//! | `$FEC0-$FEDF` | krok: czas rośnie o n (bez sprawdzania przerwań); podaje `RTS` |
//! | `$FEE0-$FEFF` | krok o n cykli kończący rozkaz: odczyt daje b7 = NMI, b6 = IRQ do przyjęcia teraz |
//! | `$FF80-$FF87` | rejestry PPU `$2000-$2007` |
//! | `$FF88` | W: b0 = wyświetlaj obraz NES, b1 = CHR jako RAM, b2-4 = odbicia (0 poziome, 1 pionowe, 2/3 jeden ekran, 4 cztery ekrany). R: b0 = obraz NES włączony |
//! | `$FF89` | W: b0 = znacznik I procesora 6502 (IRQ zablokowane) |
//! | `$FF8A-$FF8B` | W: adres procedury trybu dokładnego (starszy, młodszy bajt) |
//! | `$FF8C-$FF8D` | W (16 bitów, np. `STX`): starszy bajt ≠ 0 dodaje 1 cykl (przekroczenie strony) |
//! | `$FF8E` | W: `$A5` = włączenie zasilania NES (czas 0, PPU i APU od nowa; CHR zostaje) |
//! | `$FF8F` | W: załaduj CHR (8 KB) z podanej strony fizycznej RAM |
//! | `$FF90-$FF92` | W: strony fizyczne: RAM NES, PRG `$8000-$BFFF`, PRG `$C000-$FFFF` (dla DMA i DMC) |
//! | `$FF98-$FF9B` | R: licznik cykli wirtualnych (młodsze 32 bity, od najstarszego bajtu) |
//! | `$FF9C-$FF9F` | R: licznik klatek PPU (32 bity) |
//! | `$FFA0-$FFBF` | rejestry `$4000-$401F`: APU, `$4014` DMA do OAM, `$4016`/`$4017` pady |

pub mod apu;
pub mod palette;
pub mod ppu;

use apu::Apu;
use ppu::{Mirroring, Ppu};

/// Zapas (w cyklach) przy przewidywaniu przerwań w oknie czasu: obejmuje
/// cykle doliczane wewnątrz segmentu (przekroczenia stron, skoki).
pub const MARGIN: u64 = 24;

pub const OP_RTS: u8 = 0x39;
pub const OP_JMP: u8 = 0x7E;

/// Statystyki pracy karty (do diagnostyki i porównań).
#[derive(Clone, Copy, Debug, Default)]
pub struct CardStats {
    pub windows: u64,
    pub precise: u64,
    pub steps: u64,
    pub idle_calls: u64,
    pub idle_skipped: u64,
}

pub struct NesCard {
    pub ppu: Ppu,
    pub apu: Apu,
    /// Czas wirtualny w cyklach procesora NES.
    pub cycles: u64,
    /// Rejestry karty widoczne w przestrzeni adresowej Maszyny.
    pub enabled: bool,
    /// Obraz NES zastępuje obraz zwykłej karty graficznej.
    pub display: bool,
    /// Stan przycisków padów (ustawia platforma): b0 A, b1 B, b2 Select,
    /// b3 Start, b4 ↑, b5 ↓, b6 ←, b7 →.
    pub pads: [u8; 2],
    /// Nowy stan padów, przyjmowany na początku najbliższego VBlank
    /// (tak samo w Maszynie i w emulatorze wzorcowym).
    pub pads_next: Option<[u8; 2]>,
    /// Liczba przyjętych NMI.
    pub nmis_taken: u64,
    /// Liczba przyjętych przerwań (NMI i IRQ) – do pętli czekania.
    ints_taken: u64,
    /// Stan przy poprzednim wywołaniu pętli czekania: (ważny, liczba przerwań).
    idle_mark: (bool, u64),
    shift: [u8; 2],
    strobe: bool,
    nmi_pending: bool,
    nmi_cycle: u64,
    /// Znacznik I procesora 6502 (IRQ zablokowane).
    pub i_flag: bool,
    /// Cykle zatrzymania procesora (DMA) do doliczenia przy najbliższym zgłoszeniu.
    pub stall: u32,
    serve: [u8; 2],
    serve_left: u8,
    /// Adres procedury trybu dokładnego (podawany jako cel `JMP`).
    pub precise_vec: u16,
    /// Strony fizyczne Maszyny: RAM NES, PRG $8000-$BFFF, PRG $C000-$FFFF.
    pub mem_pages: [u8; 3],
    pub stats: CardStats,
    /// Śledzenie dostępów do rejestrów NES (cykl, adres, wartość, zapis) – diagnostyka.
    pub io_hook: Option<fn(u64, u16, u8, bool)>,
}

/// Działanie, które musi wykonać Maszyna po zapisie do karty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAction {
    None,
    /// DMA do OAM ze strony NES.
    OamDma(u8),
    /// Załadowanie CHR ze strony fizycznej.
    ChrLoad(u8),
}

impl Default for NesCard {
    fn default() -> Self {
        Self::new()
    }
}

/// Odczyt bajtu pamięci procesora NES (dla DMC i DMA).
pub trait NesMem {
    fn read(&self, addr: u16) -> u8;
}

impl<F: Fn(u16) -> u8> NesMem for F {
    fn read(&self, addr: u16) -> u8 {
        self(addr)
    }
}

impl NesCard {
    pub fn new() -> Self {
        NesCard {
            ppu: Ppu::new(),
            apu: Apu::new(),
            cycles: 0,
            enabled: false,
            display: false,
            pads: [0; 2],
            pads_next: None,
            nmis_taken: 0,
            ints_taken: 0,
            idle_mark: (false, 0),
            shift: [0; 2],
            strobe: false,
            nmi_pending: false,
            nmi_cycle: 0,
            i_flag: true,
            stall: 0,
            serve: [0; 2],
            serve_left: 0,
            precise_vec: 0,
            mem_pages: [0, 0, 0],
            stats: CardStats::default(),
            io_hook: None,
        }
    }

    /// Stan po włączeniu zasilania NES (CHR i odbicia zostają).
    pub fn power_on(&mut self) {
        self.ppu.power_on();
        self.apu.power_on();
        self.cycles = 0;
        self.shift = [0; 2];
        self.strobe = false;
        self.nmi_pending = false;
        self.nmi_cycle = 0;
        self.nmis_taken = 0;
        self.ints_taken = 0;
        self.idle_mark = (false, 0);
        self.i_flag = true;
        self.stall = 0;
        self.serve_left = 0;
        self.stats = CardStats::default();
    }

    /// Reset Maszyny wyłącza kartę (zawartość zostaje).
    pub fn reset(&mut self) {
        self.enabled = false;
        self.display = false;
        self.serve_left = 0;
    }

    pub fn set_mirroring(&mut self, m: u8) {
        self.ppu.mirroring = match m {
            1 => Mirroring::Vertical,
            2 => Mirroring::Single0,
            3 => Mirroring::Single1,
            4 => Mirroring::FourScreen,
            _ => Mirroring::Horizontal,
        };
    }

    // ------------------------------------------------------------------
    // Czas
    // ------------------------------------------------------------------

    /// Zbocze NMI zgłoszone przez PPU (także zapisem $2000 między wywołaniami) –
    /// zapamiętane z chwilą bieżącego cyklu.
    fn take_nmi_edge(&mut self) {
        if self.ppu.nmi_edge {
            self.ppu.nmi_edge = false;
            self.nmi_pending = true;
            self.nmi_cycle = self.cycles;
        }
    }

    /// Posuwa czas o `n` cykli (plus zaległe zatrzymania DMA do OAM). Pobranie bajtu
    /// przez DMC zatrzymuje procesor od razu (w tym samym wywołaniu), więc wynik nie
    /// zależy od tego, jak czas podzielono na wywołania.
    pub fn advance<M: NesMem>(&mut self, n: u32, mem: &M) {
        self.take_nmi_edge();
        let mut remaining = n + core::mem::take(&mut self.stall);
        let read = |a: u16| mem.read(a);
        while remaining > 0 {
            remaining -= 1;
            self.ppu.tick();
            self.ppu.tick();
            self.ppu.tick();
            self.take_nmi_edge();
            if self.ppu.scanline == ppu::VBLANK_LINE && self.ppu.dot <= 3 && self.ppu.dot >= 1 {
                if let Some(p) = self.pads_next.take() {
                    self.pads = p;
                }
            }
            self.apu.tick(&read);
            self.cycles += 1;
            remaining += core::mem::take(&mut self.apu.stall);
        }
    }

    /// Koniec rozkazu: czy przyjąć teraz przerwanie? b7 = NMI, b6 = IRQ.
    /// NMI jest przyjmowane, jeśli jego zbocze nastąpiło najpóźniej w przedostatnim
    /// cyklu rozkazu (jak w 6502).
    pub fn poll_interrupt(&mut self) -> u8 {
        if self.nmi_pending && self.nmi_cycle + 2 <= self.cycles {
            self.nmi_pending = false;
            self.nmis_taken += 1;
            self.ints_taken += 1;
            return 0x80;
        }
        if !self.i_flag && self.apu.irq() {
            self.ints_taken += 1;
            return 0x40;
        }
        0
    }

    /// Najbliższa chwila (cykl), w której może trzeba będzie przyjąć przerwanie.
    fn next_interrupt(&self) -> u64 {
        // zbocze z zapisu $2000 (NMI włączone w czasie VBlank) jeszcze nieprzeniesione
        if self.nmi_pending || self.ppu.nmi_edge {
            return self.cycles;
        }
        let mut next = u64::MAX;
        if self.ppu.nmi_enabled() {
            next = self.cycles + self.ppu.dots_to_vblank() as u64 / 3;
        }
        if !self.i_flag {
            if let Some(c) = self.apu.cycles_to_irq() {
                next = next.min(self.cycles + c as u64);
            }
        }
        next
    }

    /// Okno czasu dla segmentu `n` cykli: `true` = w tym czasie wypada przerwanie,
    /// czas nie został przesunięty i segment trzeba wykonać rozkaz po rozkazie.
    pub fn window<M: NesMem>(&mut self, n: u32, mem: &M) -> bool {
        self.stats.windows += 1;
        let end = self.cycles + self.stall as u64 + n as u64 + MARGIN;
        if self.next_interrupt() <= end {
            self.stats.precise += 1;
            return true;
        }
        self.advance(n, mem);
        false
    }

    /// Pętla czekania o okresie `p` cykli: przewija czas o całe obroty, dopóki
    /// nie zbliży się przerwanie (lub, gdy `status`, zmiana rejestru $2002).
    pub fn idle<M: NesMem>(&mut self, p: u32, status: bool, mem: &M) {
        self.stats.idle_calls += 1;
        // Obrót pętli, który właśnie się skończył, odczytał pamięć po poprzednim wywołaniu.
        // Przewijać wolno tylko, jeśli od tamtej chwili nie przyjęto przerwania (które
        // mogło zmienić RAM), a dla pętli czytającej $2002 – jeśli stan PPU się nie
        // zmienił od jej odczytu i odczyt ten nie skasował flagi VBlank.
        let fresh = self.idle_mark == (true, self.ints_taken);
        self.idle_mark = (true, self.ints_taken);
        if p == 0 || !fresh || (status && (self.ppu.status_dirty || self.ppu.last_read_vblank)) {
            return;
        }
        // najbliższe zdarzenie liczone raz: w czasie przewijania program nic nie
        // zapisuje, więc przewidywania (bezwzględne chwile) się nie zmieniają;
        // najdalej do najbliższego VBlank (koniec klatki widoczny dla platformy)
        let mut next = self.next_interrupt().min(self.cycles + self.ppu.dots_to_vblank() as u64 / 3);
        if status {
            next = next.min(self.cycles + self.ppu.dots_to_status_change() as u64 / 3);
        }
        // po obrocie (pobrania DMC wydłużają czas o zatrzymania – sprawdzane co obrót)
        while self.cycles + self.stall as u64 + 2 * p as u64 + MARGIN < next {
            self.advance(p, mem);
            self.stats.idle_skipped += 1;
        }
    }

    // ------------------------------------------------------------------
    // Rejestry NES ($2000-$3FFF, $4000-$401F)
    // ------------------------------------------------------------------

    /// Adres rejestru bez odbić ($2000-$3FFF -> $2000-$2007).
    fn canon(addr: u16) -> u16 {
        if (0x2000..0x4000).contains(&addr) {
            0x2000 | (addr & 7)
        } else {
            addr
        }
    }

    /// Odczyt rejestru NES (adres w przestrzeni NES).
    pub fn cpu_read(&mut self, addr: u16) -> u8 {
        let v = self.cpu_read_inner(addr);
        if let Some(h) = self.io_hook {
            h(self.cycles, Self::canon(addr), v, false);
        }
        v
    }

    fn cpu_read_inner(&mut self, addr: u16) -> u8 {
        match addr {
            0x2000..=0x3FFF => self.ppu.read_reg((addr & 7) as u8),
            0x4015 => self.apu.read_status(),
            0x4016 | 0x4017 => {
                let i = (addr - 0x4016) as usize;
                let bit = if self.strobe {
                    self.pads[i] & 1
                } else {
                    let b = self.shift[i] & 1;
                    self.shift[i] = (self.shift[i] >> 1) | 0x80;
                    b
                };
                0x40 | bit
            }
            _ => (addr >> 8) as u8,
        }
    }

    /// Zapis rejestru NES. Zwraca `Some(strona)`, gdy trzeba wykonać DMA do OAM
    /// ([`NesCard::oam_dma`]).
    pub fn cpu_write(&mut self, addr: u16, val: u8) -> Option<u8> {
        if let Some(h) = self.io_hook {
            h(self.cycles, Self::canon(addr), val, true);
        }
        match addr {
            0x2000..=0x3FFF => self.ppu.write_reg((addr & 7) as u8, val),
            0x4014 => return Some(val),
            0x4016 => {
                self.strobe = val & 1 != 0;
                if self.strobe {
                    self.shift = self.pads;
                }
            }
            0x4000..=0x4013 | 0x4015 | 0x4017 => self.apu.write(addr, val),
            _ => {}
        }
        None
    }

    /// DMA do OAM: 256 bajtów i zatrzymanie procesora na 513 lub 514 cykli.
    pub fn oam_dma(&mut self, data: &[u8; 256]) {
        for &b in data.iter() {
            self.ppu.oam_dma_byte(b);
        }
        // pierwszy cykl zgłoszenia (zapis) jest już policzony; +1 w cyklu nieparzystym
        self.stall += 513 + (self.cycles & 1) as u32;
    }

    // ------------------------------------------------------------------
    // Rejestry Maszyny
    // ------------------------------------------------------------------

    /// Czy adres należy do karty (gdy jest włączona)?
    #[inline]
    pub fn decodes(&self, addr: u16) -> bool {
        self.enabled && ((0xFE00..=0xFEFF).contains(&addr) || (0xFF80..=0xFFBF).contains(&addr))
    }

    /// Odczyt z przestrzeni Maszyny (`$FE00-$FEFF`, `$FF80-$FFBF`).
    pub fn read<M: NesMem>(&mut self, addr: u16, mem: &M) -> u8 {
        if addr < 0xFF00 {
            if self.serve_left > 0 {
                let b = self.serve[2 - self.serve_left as usize];
                self.serve_left -= 1;
                return b;
            }
            let off = (addr & 0xFF) as u32;
            return match off {
                0x00..=0x7F => {
                    if self.window(off, mem) {
                        self.serve = self.precise_vec.to_be_bytes();
                        self.serve_left = 2;
                        OP_JMP
                    } else {
                        OP_RTS
                    }
                }
                0x80..=0x9F => {
                    self.idle(off - 0x80, false, mem);
                    OP_RTS
                }
                0xA0..=0xBF => {
                    self.idle(off - 0xA0, true, mem);
                    OP_RTS
                }
                0xC0..=0xDF => {
                    self.stats.steps += 1;
                    self.advance(off - 0xC0, mem);
                    OP_RTS
                }
                _ => {
                    self.stats.steps += 1;
                    self.advance(off - 0xE0, mem);
                    self.poll_interrupt()
                }
            };
        }
        let off = addr - 0xFF80;
        match off {
            0x00..=0x07 => {
                self.advance(0, mem);
                self.cpu_read(0x2000 + off)
            }
            0x08 => self.display as u8,
            0x18..=0x1B => (self.cycles as u32).to_be_bytes()[(off - 0x18) as usize],
            0x1C..=0x1F => (self.ppu.frames_done as u32).to_be_bytes()[(off - 0x1C) as usize],
            0x20..=0x3F => {
                self.advance(0, mem);
                self.cpu_read(0x4000 + off - 0x20)
            }
            _ => 0xFF,
        }
    }

    /// Zapis z przestrzeni Maszyny.
    pub fn write<M: NesMem>(&mut self, addr: u16, val: u8, mem: &M) -> CardAction {
        if addr < 0xFF00 {
            return CardAction::None;
        }
        let off = addr - 0xFF80;
        let dma = |p: Option<u8>| p.map_or(CardAction::None, CardAction::OamDma);
        match off {
            0x00..=0x07 => {
                self.advance(0, mem);
                return dma(self.cpu_write(0x2000 + off, val));
            }
            0x08 => {
                self.display = val & 1 != 0;
                self.ppu.chr_writable = val & 2 != 0;
                self.set_mirroring((val >> 2) & 7);
            }
            0x09 => self.i_flag = val & 1 != 0,
            0x0A => self.precise_vec = (self.precise_vec & 0x00FF) | ((val as u16) << 8),
            0x0B => self.precise_vec = (self.precise_vec & 0xFF00) | val as u16,
            0x0C => {
                if val != 0 {
                    self.advance(1, mem);
                }
            }
            0x0E => {
                if val == 0xA5 {
                    self.power_on();
                }
            }
            0x0F => return CardAction::ChrLoad(val),
            0x10..=0x12 => self.mem_pages[(off - 0x10) as usize] = val,
            0x20..=0x3F => {
                self.advance(0, mem);
                return dma(self.cpu_write(0x4000 + off - 0x20, val));
            }
            _ => {}
        }
        CardAction::None
    }

    /// Położenie bajtu pamięci NES w fizycznym RAM Maszyny (`None` = urządzenie).
    pub fn phys(pages: [u8; 3], nes: u16) -> Option<usize> {
        const PAGE: usize = 0x4000;
        match nes {
            0x0000..=0x1FFF => Some(pages[0] as usize * PAGE + (nes as usize & 0x7FF)),
            0x8000..=0xBFFF => Some(pages[1] as usize * PAGE + (nes as usize & 0x3FFF)),
            0xC000..=0xFFFF => Some(pages[2] as usize * PAGE + (nes as usize & 0x3FFF)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem(_: u16) -> u8 {
        0
    }

    #[test]
    fn vblank_and_nmi_timing() {
        let mut c = NesCard::new();
        c.power_on();
        // PPU ignoruje zapisy przez pierwsze ok. 29 658 cykli
        c.cpu_write(0x2000, 0x80);
        assert!(!c.ppu.nmi_enabled());
        c.advance(30_000, &mem);
        c.cpu_write(0x2000, 0x80);
        assert!(c.ppu.nmi_enabled());
        // następny VBlank: linia 241, punkt 1 drugiej klatki
        let target = (262 * 341 + 241 * 341 + 1) / 3;
        while c.ppu.frames_done < 2 {
            c.advance(1, &mem);
        }
        assert!((c.cycles as i64 - target as i64).abs() <= 1, "VBlank w cyklu {}", c.cycles);
        // NMI przyjmowane po rozkazie, który skończył się co najmniej 2 cykle po zboczu
        c.advance(2, &mem);
        assert_eq!(c.poll_interrupt(), 0x80);
        assert_eq!(c.poll_interrupt(), 0);
    }

    #[test]
    fn window_stops_before_interrupt() {
        let mut c = NesCard::new();
        c.power_on();
        c.advance(30_000, &mem);
        c.cpu_write(0x2000, 0x80);
        // daleko od VBlank: okno przesuwa czas
        let t0 = c.cycles;
        assert!(!c.window(50, &mem));
        assert_eq!(c.cycles, t0 + 50);
        // tuż przed VBlank: okno odmawia, czas stoi
        while (c.ppu.dots_to_vblank() / 3) as u64 > 40 {
            c.advance(1, &mem);
        }
        let t1 = c.cycles;
        assert!(c.window(50, &mem));
        assert_eq!(c.cycles, t1);
    }

    #[test]
    fn idle_skips_whole_periods_and_needs_a_quiet_iteration() {
        let mut c = NesCard::new();
        c.power_on();
        c.advance(30_000, &mem);
        c.cpu_write(0x2000, 0x80);
        let t0 = c.cycles;
        c.idle(7, false, &mem); // pierwsze wywołanie: tylko zapamiętuje stan
        assert_eq!(c.cycles, t0);
        c.idle(7, false, &mem); // drugie: przewija o całe obroty pętli
        assert!(c.cycles > t0 && (c.cycles - t0) % 7 == 0);
        assert!(c.window(1, &mem) || c.ppu.dots_to_vblank() / 3 < 100);
    }

    #[test]
    fn pad_shift_register() {
        let mut c = NesCard::new();
        c.pads = [0b1000_0101, 0];
        c.cpu_write(0x4016, 1);
        c.cpu_write(0x4016, 0);
        let mut bits = [0u8; 9];
        for b in bits.iter_mut() {
            *b = c.cpu_read(0x4016) & 1;
        }
        assert_eq!(bits, [1, 0, 1, 0, 0, 0, 0, 1, 1]);
    }

    #[test]
    fn oam_dma_stalls_513_or_514() {
        let mut c = NesCard::new();
        c.power_on();
        c.cycles = 10;
        c.oam_dma(&[7; 256]);
        assert_eq!(c.stall, 513);
        c.stall = 0;
        c.cycles = 11;
        c.oam_dma(&[7; 256]);
        assert_eq!(c.stall, 514);
        assert!(c.ppu.oam.iter().all(|&b| b == 7));
    }
}
