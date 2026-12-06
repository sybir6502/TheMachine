//! Karta Atari 800: układy ANTIC (display lista, DMA obrazu), GTIA (kolory,
//! gracze i pociski, kolizje), POKEY (dźwięk, timery, klawiatura) i PIA (joysticki).
//!
//! Tak jak karta NES ([`super::nes`]), karta liczy czas wirtualny w cyklach
//! procesora 6502 (1,79 MHz, NTSC): linia ma 114 cykli, klatka 262 linie.
//! Część cykli linii zabiera DMA układu ANTIC (odświeżanie pamięci, display
//! lista, dane obrazu, gracze i pociski) – procesor dostaje tylko pozostałe.
//! Zapis `WSYNC` zatrzymuje procesor do cyklu 105 linii.
//!
//! Linia obrazu jest składana w chwili [`RENDER_POS`] (cykl linii): zmiany
//! rejestrów wcześniej w linii są w niej widoczne, późniejsze – od następnej.
//!
//! Rejestry są w przestrzeni adresowej Atari (`$D000-$D4FF`): [`AtariCard::cpu_read`]
//! i [`AtariCard::cpu_write`]. Pamięć (display lista, ekran, znaki, gracze)
//! karta czyta przez [`AtariMem`].

pub mod antic;
pub mod gtia;
pub mod palette;
pub mod pokey;

use antic::{Antic, LineGfx};
use gtia::{Gtia, LINE_PX};
use pokey::Pokey;

pub const CPU_HZ: u32 = 1_789_773;
pub const CYCLES_PER_LINE: u8 = 114;
pub const LINES: u16 = 262;
/// Pierwsza linia obrazu i początek wygaszania pionowego (VBI).
pub const FIRST_LINE: u16 = 8;
pub const VBLANK_LINE: u16 = 248;
/// Obraz: 384 × 240 punktów (takty koloru 32-223, po 2 punkty; linie 8-247).
pub const WIDTH: usize = LINE_PX;
pub const HEIGHT: usize = (VBLANK_LINE - FIRST_LINE) as usize;
/// Cykl linii, w którym linia obrazu jest składana.
pub const RENDER_POS: u8 = 24;
/// Pierwszy cykl linii zabierany przez DMA.
const STEAL_START: u8 = 10;
/// Cykle odświeżania pamięci w każdej linii.
const REFRESH: u8 = 9;
/// Cykl linii, do którego `WSYNC` zatrzymuje procesor.
const WSYNC_POS: u8 = 105;

/// Odczyt pamięci Atari przez kartę (DMA układu ANTIC).
pub trait AtariMem {
    fn read(&self, addr: u16) -> u8;
}

impl<F: Fn(u16) -> u8> AtariMem for F {
    fn read(&self, addr: u16) -> u8 {
        self(addr)
    }
}

/// Stan joysticków i klawiszy ustawiany przez platformę.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Controls {
    /// Joystick 0 (b0-3) i 1 (b4-7): b0 góra, b1 dół, b2 lewo, b3 prawo (1 = wychylony).
    pub sticks: u8,
    /// Przyciski joysticków (b0 = joystick 0).
    pub trig: u8,
    /// Klawisze konsoli: b0 START, b1 SELECT, b2 OPTION.
    pub consol: u8,
    /// Wciśnięty klawisz (kod klawiatury Atari).
    pub key: Option<u8>,
}

pub struct AtariCard {
    pub antic: Antic,
    pub gtia: Gtia,
    pub pokey: Pokey,
    /// Czas wirtualny w cyklach (z cyklami zabranymi przez DMA).
    pub cycles: u64,
    pub line: u16,
    pub hpos: u8,
    steal: u8,
    dli_here: bool,
    gfx: LineGfx,
    /// Obraz: kolory Atari, [`WIDTH`] × [`HEIGHT`].
    pub frame: [u8; WIDTH * HEIGHT],
    pub frames_done: u64,
    pub controls: Controls,
    /// Nowy stan sterowania, przyjmowany na początku najbliższego VBI.
    pub controls_next: Option<Controls>,
    pactl: u8,
    pbctl: u8,
    ddra: u8,
    ddrb: u8,
    wsync: bool,
    nmi_pending: bool,
    nmi_cycle: u64,
    /// Znacznik I procesora 6502.
    pub i_flag: bool,
    pub nmis_taken: u64,
}

impl Default for AtariCard {
    fn default() -> Self {
        Self::new()
    }
}

impl AtariCard {
    pub fn new() -> Self {
        AtariCard {
            antic: Antic::new(),
            gtia: Gtia::new(),
            pokey: Pokey::new(),
            cycles: 0,
            line: 0,
            hpos: 0,
            steal: REFRESH,
            dli_here: false,
            gfx: LineGfx::new(),
            frame: [0; WIDTH * HEIGHT],
            frames_done: 0,
            controls: Controls::default(),
            controls_next: None,
            pactl: 0,
            pbctl: 0,
            ddra: 0,
            ddrb: 0,
            wsync: false,
            nmi_pending: false,
            nmi_cycle: 0,
            i_flag: true,
            nmis_taken: 0,
        }
    }

    /// Stan po włączeniu zasilania.
    pub fn power_on(&mut self) {
        self.antic.power_on();
        self.gtia.power_on();
        self.pokey.power_on();
        self.cycles = 0;
        self.line = 0;
        self.hpos = 0;
        self.steal = REFRESH;
        self.dli_here = false;
        self.frames_done = 0;
        self.pactl = 0;
        self.pbctl = 0;
        self.ddra = 0;
        self.ddrb = 0;
        self.wsync = false;
        self.nmi_pending = false;
        self.nmi_cycle = 0;
        self.i_flag = true;
        self.nmis_taken = 0;
        self.apply_controls();
    }

    fn apply_controls(&mut self) {
        let c = self.controls;
        self.gtia.trig = c.trig;
        self.gtia.consol_keys = c.consol;
        match c.key {
            Some(k) if self.pokey.kbcode != k || !self.key_held() => self.pokey.key_press(k),
            Some(_) => {}
            None => self.pokey.key_release(),
        }
    }

    fn key_held(&self) -> bool {
        self.pokey.key_down()
    }

    fn nmi(&mut self, bit: u8) {
        // DLI ($80) i VBI ($40) ustawiają swój bit i kasują drugi (DLI → $9F, VBI → $5F)
        self.antic.nmist = (self.antic.nmist & 0x20) | 0x1F | bit;
        if self.antic.nmien & bit != 0 {
            self.nmi_pending = true;
            self.nmi_cycle = self.cycles;
        }
    }

    fn stolen(&self, hpos: u8) -> bool {
        hpos >= STEAL_START && hpos < STEAL_START + self.steal
    }

    /// Początek linii.
    fn line_start<M: AtariMem>(&mut self, mem: &M) {
        if (FIRST_LINE..VBLANK_LINE).contains(&(self.line.wrapping_sub(1) % LINES)) || self.line == 0 {
            self.antic.end_line();
        }
        self.steal = REFRESH;
        self.dli_here = false;
        if (FIRST_LINE..VBLANK_LINE).contains(&self.line) {
            let (s, dli) = self.antic.start_line(self.line, mem);
            let pm = (self.antic.dmactl & 0x08 != 0) as u8 * 4 + (self.antic.dmactl & 0x0C != 0) as u8;
            self.steal = (REFRESH + s + pm).min(WSYNC_POS - STEAL_START - 1);
            self.dli_here = dli;
        }
        if self.line == VBLANK_LINE {
            self.frames_done += 1;
            if let Some(c) = self.controls_next.take() {
                self.controls = c;
            }
            self.apply_controls();
        }
    }

    fn render<M: AtariMem>(&mut self, mem: &M) {
        let y = (self.line - FIRST_LINE) as usize;
        // gracze i pociski z pamięci (DMA)
        let (m, p) = self.antic.pm_addrs(self.line, self.gtia.vdelay);
        if self.gtia.gractl & 1 != 0 {
            if let Some(a) = m {
                self.gtia.grafm = mem.read(a);
            }
        }
        if self.gtia.gractl & 2 != 0 {
            for (n, a) in p.iter().enumerate() {
                if let Some(a) = a {
                    self.gtia.grafp[n] = mem.read(*a);
                }
            }
        }
        self.antic.render(mem, &mut self.gfx);
        let out = &mut self.frame[y * WIDTH..(y + 1) * WIDTH];
        self.gtia.compose(&self.gfx, out);
    }

    /// Jeden cykl linii.
    fn tick<M: AtariMem>(&mut self, mem: &M) {
        self.hpos += 1;
        if self.hpos == CYCLES_PER_LINE {
            self.hpos = 0;
            self.line = (self.line + 1) % LINES;
            self.line_start(mem);
        }
        if self.hpos == 7 && self.line == VBLANK_LINE {
            self.nmi(0x40);
        }
        if self.hpos == 8 && self.dli_here {
            self.nmi(0x80);
        }
        if self.hpos == RENDER_POS && (FIRST_LINE..VBLANK_LINE).contains(&self.line) {
            self.render(mem);
        }
        self.pokey.tick();
        self.cycles += 1;
    }

    /// Posuwa czas o `n` cykli procesora (cykle zabrane przez DMA i czekanie
    /// po `WSYNC` dochodzą same).
    pub fn advance<M: AtariMem>(&mut self, n: u32, mem: &M) {
        if self.wsync {
            self.wsync = false;
            // do cyklu 105 tej linii albo następnej, jeśli już minął
            if self.hpos >= WSYNC_POS {
                while self.hpos != 0 {
                    self.tick(mem);
                }
            }
            while self.hpos < WSYNC_POS {
                self.tick(mem);
            }
        }
        let mut left = n;
        while left > 0 {
            let stolen = self.stolen(self.hpos);
            self.tick(mem);
            if !stolen {
                left -= 1;
            }
        }
    }

    /// Koniec rozkazu: czy przyjąć teraz przerwanie? b7 = NMI, b6 = IRQ.
    pub fn poll_interrupt(&mut self) -> u8 {
        if self.nmi_pending && self.nmi_cycle + 2 <= self.cycles {
            self.nmi_pending = false;
            self.nmis_taken += 1;
            return 0x80;
        }
        if !self.i_flag && self.pokey.irq() {
            return 0x40;
        }
        0
    }

    /// Odczyt rejestru (adres w przestrzeni Atari).
    pub fn cpu_read(&mut self, addr: u16) -> u8 {
        let r = addr as u8;
        match addr >> 8 {
            0xD0 => self.gtia.read(r),
            0xD2 => self.pokey.read(r),
            0xD3 => match r & 3 {
                0 => {
                    if self.pactl & 4 != 0 {
                        !self.controls.sticks
                    } else {
                        self.ddra
                    }
                }
                1 => {
                    if self.pbctl & 4 != 0 {
                        0xFF
                    } else {
                        self.ddrb
                    }
                }
                2 => self.pactl & 0x3F,
                _ => self.pbctl & 0x3F,
            },
            0xD4 => self.antic.read(r, self.line),
            _ => 0xFF,
        }
    }

    /// Zapis rejestru (adres w przestrzeni Atari).
    pub fn cpu_write(&mut self, addr: u16, val: u8) {
        let r = addr as u8;
        match addr >> 8 {
            0xD0 => self.gtia.write(r, val),
            0xD2 => self.pokey.write(r, val),
            0xD3 => match r & 3 {
                0 => {
                    if self.pactl & 4 == 0 {
                        self.ddra = val
                    }
                }
                1 => {
                    if self.pbctl & 4 == 0 {
                        self.ddrb = val
                    }
                }
                2 => self.pactl = val,
                _ => self.pbctl = val,
            },
            0xD4 => self.wsync |= self.antic.write(r, val),
            _ => {}
        }
    }

    /// Czy adres Atari to rejestr układu (a nie pamięć)?
    pub fn is_io(addr: u16) -> bool {
        (0xD000..=0xD4FF).contains(&addr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_timing_and_vbi() {
        let mem = |_: u16| 0u8;
        let mut c = AtariCard::new();
        c.power_on();
        c.cpu_write(0xD40E, 0x40); // NMIEN: VBI
        // bez DMA obrazu procesor ma 105 cykli w linii
        let mut cpu = 0u64;
        while c.frames_done < 1 {
            c.advance(1, &mem);
            cpu += 1;
        }
        assert_eq!(c.line, VBLANK_LINE);
        assert_eq!(cpu, VBLANK_LINE as u64 * 105);
        c.advance(10, &mem);
        assert_eq!(c.poll_interrupt(), 0x80);
        assert_eq!(c.cpu_read(0xD40F) & 0x40, 0x40);
        c.cpu_write(0xD40F, 0);
        // WSYNC: następny rozkaz zaczyna się w cyklu 105
        c.cpu_write(0xD40A, 0);
        c.advance(1, &mem);
        assert_eq!(c.hpos, WSYNC_POS + 1);
        // pełna klatka: 262 × 114 cykli
        let t = c.cycles;
        let f = c.frames_done;
        while c.frames_done == f {
            c.advance(1, &mem);
        }
        let t2 = c.cycles;
        while c.frames_done == f + 1 {
            c.advance(1, &mem);
        }
        assert_eq!(c.cycles - t2, 262 * 114);
        let _ = t;
    }

    #[test]
    fn display_list_text_and_players() {
        // display lista: 1 linia trybu 2 z LMS, potem JVB
        let mut ram = [0u8; 0x10000];
        ram[0x1000..0x1006].copy_from_slice(&[0x70, 0x42, 0x00, 0x20, 0x41, 0x00]);
        ram[0x1006] = 0x10;
        ram[0x2000] = 0x21; // 'A' w kodzie wewnętrznym
        ram[0xE000 + 0x21 * 8] = 0xF0; // wiersz 0 znaku: 4 punkty z lewej
        let mem = |a: u16| ram[a as usize];
        let mut c = AtariCard::new();
        c.power_on();
        c.cpu_write(0xD402, 0x00);
        c.cpu_write(0xD403, 0x10);
        c.cpu_write(0xD409, 0xE0);
        c.cpu_write(0xD400, 0x22); // DL + normalna szerokość
        c.cpu_write(0xD016 + 1, 0x0E); // COLPF1: jasny
        c.cpu_write(0xD016 + 2, 0x94); // COLPF2: niebieski
        c.cpu_write(0xD01A, 0x00);
        c.cpu_write(0xD000, 100); // gracz 0 na cc 100
        c.cpu_write(0xD00D, 0x80);
        c.cpu_write(0xD012, 0x46);
        while c.frames_done < 2 {
            c.advance(1, &mem);
        }
        // linia ekranu 16 (8 pustych + pierwsza linia znaku), x = (48 - 32) * 2
        let row = &c.frame[8 * WIDTH..9 * WIDTH];
        assert_eq!(row[0], 0x00); // ramka
        assert_eq!(&row[32..36], &[0x9E, 0x9E, 0x9E, 0x9E]); // zapalone punkty: odcień PF2, jasność PF1
        assert_eq!(row[36], 0x94);
        assert_eq!(row[(100 - 32) * 2], 0x46); // gracz przed polem gry
        assert_eq!(c.cpu_read(0xD004), 0); // P0PF: gracz nie dotyka zapalonych punktów
    }
}
