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
    /// Przyjęte przerwania (NMI i IRQ) – do pętli czekania.
    ints_taken: u64,
    idle_mark: (bool, u64),
    /// Karta widoczna w przestrzeni Maszyny (SYSCTL b2).
    pub enabled: bool,
    /// Obraz Atari zastępuje obraz zwykłej karty graficznej.
    pub display: bool,
    /// Adres procedury trybu dokładnego.
    pub precise_vec: u16,
    serve: [u8; 2],
    serve_left: u8,
    /// Strony fizyczne Maszyny z pamięcią Atari `$0000`, `$4000`, `$8000`, `$C000`.
    pub mem_pages: [u8; 4],
    pub stats: CardStats,
    /// Śledzenie dostępów do rejestrów (cykl, adres, wartość, zapis).
    pub io_hook: Option<fn(u64, u16, u8, bool)>,
    /// Pamięć karty `$FC00-$FDFF` (zmienne i stos biblioteki tłumaczonego programu –
    /// wspólne dla wszystkich banków kodu w oknie 3).
    pub sram: [u8; SRAM_SIZE],
    /// Port programu: plik (np. `.xex`) czytany przez 6502 bajt po bajcie spod `$D100`
    /// (`$D101` = 1, dopóki zostały bajty). Na Maszynie wgrywany przez `$FF8D`/`$FF8F`.
    program: [u8; PROGRAM_MAX],
    program_len: usize,
    program_pos: usize,
}

/// Największy plik w porcie programu.
pub const PROGRAM_MAX: usize = 0x10000;

/// Pamięć karty pod `$FC00`.
pub const SRAM_BASE: u16 = 0xFC00;
pub const SRAM_SIZE: usize = 0x200;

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
            ints_taken: 0,
            idle_mark: (false, 0),
            enabled: false,
            display: false,
            precise_vec: 0,
            serve: [0; 2],
            serve_left: 0,
            mem_pages: [0; 4],
            stats: CardStats::default(),
            io_hook: None,
            sram: [0; SRAM_SIZE],
            program: [0; PROGRAM_MAX],
            program_len: 0,
            program_pos: 0,
        }
    }

    /// Wstawia plik do portu programu (`false`, gdy za duży).
    pub fn set_program(&mut self, data: &[u8]) -> bool {
        if data.len() > PROGRAM_MAX {
            return false;
        }
        self.program[..data.len()].copy_from_slice(data);
        self.program_len = data.len();
        self.program_pos = 0;
        true
    }

    /// Stan po włączeniu zasilania.
    pub fn power_on(&mut self) {
        self.program_pos = 0;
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
        self.ints_taken = 0;
        self.idle_mark = (false, 0);
        self.serve_left = 0;
        self.stats = CardStats::default();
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

    /// ANTIC na początku linii `line`: (cykle zabrane przez DMA, DLI w tej linii).
    fn antic_line<M: AtariMem>(antic: &mut Antic, line: u16, mem: &M) -> (u8, bool) {
        if (FIRST_LINE..VBLANK_LINE).contains(&(line.wrapping_sub(1) % LINES)) || line == 0 {
            antic.end_line();
        }
        if (FIRST_LINE..VBLANK_LINE).contains(&line) {
            let (s, dli) = antic.start_line(line, mem);
            let pm = (antic.dmactl & 0x08 != 0) as u8 * 4 + (antic.dmactl & 0x0C != 0) as u8;
            ((REFRESH + s + pm).min(WSYNC_POS - STEAL_START - 1), dli)
        } else {
            (REFRESH, false)
        }
    }

    /// Początek linii.
    fn line_start<M: AtariMem>(&mut self, mem: &M) {
        let (steal, dli) = Self::antic_line(&mut self.antic, self.line, mem);
        self.steal = steal;
        self.dli_here = dli;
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
            self.ints_taken += 1;
            return 0x80;
        }
        if !self.i_flag && self.pokey.irq() {
            self.ints_taken += 1;
            return 0x40;
        }
        0
    }

    /// Odczyt rejestru (adres w przestrzeni Atari).
    pub fn cpu_read(&mut self, addr: u16) -> u8 {
        let v = self.cpu_read_inner(addr);
        if let Some(h) = self.io_hook {
            h(self.cycles, Self::canon(addr), v, false);
        }
        v
    }

    /// Adres rejestru bez odbić.
    pub fn canon(addr: u16) -> u16 {
        addr & match addr >> 8 {
            0xD0 => 0xFF1F,
            0xD1 => 0xFF01,
            0xD3 => 0xFF03,
            _ => 0xFF0F,
        }
    }

    fn cpu_read_inner(&mut self, addr: u16) -> u8 {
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
            0xD1 => {
                let left = self.program_pos < self.program_len;
                if r & 1 != 0 {
                    left as u8
                } else if left {
                    self.program_pos += 1;
                    self.program[self.program_pos - 1]
                } else {
                    0xFF
                }
            }
            _ => 0xFF,
        }
    }

    /// Zapis rejestru (adres w przestrzeni Atari).
    pub fn cpu_write(&mut self, addr: u16, val: u8) {
        if let Some(h) = self.io_hook {
            h(self.cycles, Self::canon(addr), val, true);
        }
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
        matches!(addr >> 8, 0xD0..=0xD4)
    }
}

// ----------------------------------------------------------------------
// Karta w przestrzeni Maszyny (gdy SYSCTL b2 = 1)
// ----------------------------------------------------------------------

/// Zapas (w cyklach) przy przewidywaniu przerwań w oknie czasu.
pub const MARGIN: u32 = 24;
pub const OP_RTS: u8 = 0x39;
pub const OP_JMP: u8 = 0x7E;

/// Statystyki pracy karty.
#[derive(Clone, Copy, Debug, Default)]
pub struct CardStats {
    pub windows: u64,
    pub precise: u64,
    pub steps: u64,
    pub idle_calls: u64,
    pub idle_skipped: u64,
}

impl AtariCard {
    /// Ile cykli procesora (najwyżej `limit`) minie do najbliższej chwili, w której
    /// może pojawić się przerwanie: zbocze NMI (DLI, VBI), IRQ timera POKEY, klawisz
    /// przyjmowany na początku VBI. Liczone „na sucho” na kopii stanu ANTIC-a
    /// (z cyklami zabieranymi przez DMA i czekaniem po `WSYNC`). Gdy `frame_end`,
    /// początek VBI (koniec klatki) też jest zdarzeniem.
    pub fn cpu_cycles_to_event<M: AtariMem>(&self, limit: u32, frame_end: bool, mem: &M) -> u32 {
        if self.nmi_pending {
            return 0;
        }
        let irq = if self.i_flag { None } else { self.pokey.cycles_to_irq() };
        if irq == Some(0) {
            return 0;
        }
        let mut antic = self.antic.clone();
        let (mut line, mut hpos, mut steal, mut dli) = (self.line, self.hpos, self.steal, self.dli_here);
        // 0 = bez WSYNC, 1 = czekanie na początek linii, 2 = czekanie na cykl 105
        let mut ws = match (self.wsync, self.hpos >= WSYNC_POS) {
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => 2,
        };
        let (mut ticks, mut cpu) = (0u32, 0u32);
        loop {
            let stolen = hpos >= STEAL_START && hpos < STEAL_START + steal;
            hpos += 1;
            if hpos == CYCLES_PER_LINE {
                hpos = 0;
                line = (line + 1) % LINES;
                let (s, d) = Self::antic_line(&mut antic, line, mem);
                steal = s;
                dli = d;
                if line == VBLANK_LINE && (frame_end || (!self.i_flag && self.pokey.irqen & 0xC0 != 0)) {
                    return cpu;
                }
            }
            if (hpos == 7 && line == VBLANK_LINE && antic.nmien & 0x40 != 0) || (hpos == 8 && dli && antic.nmien & 0x80 != 0) {
                return cpu;
            }
            ticks += 1;
            if irq.is_some_and(|t| ticks >= t) {
                return cpu;
            }
            match ws {
                1 => {
                    if hpos == 0 {
                        ws = 2;
                    }
                }
                2 => {
                    if hpos >= WSYNC_POS {
                        ws = 0;
                    }
                }
                _ => {
                    if !stolen {
                        cpu += 1;
                        if cpu >= limit {
                            return limit;
                        }
                    }
                }
            }
        }
    }

    /// Okno czasu dla segmentu `n` cykli: `true` = w tym czasie może wypaść
    /// przerwanie, czas stoi i segment trzeba wykonać rozkaz po rozkazie.
    pub fn window<M: AtariMem>(&mut self, n: u32, mem: &M) -> bool {
        self.stats.windows += 1;
        if self.cpu_cycles_to_event(n + MARGIN + 1, false, mem) <= n + MARGIN {
            self.stats.precise += 1;
            return true;
        }
        self.advance(n, mem);
        false
    }

    /// Pętla czekania o okresie `p` cykli: przewija czas o całe obroty, dopóki
    /// nie zbliży się przerwanie albo koniec klatki.
    pub fn idle<M: AtariMem>(&mut self, p: u32, mem: &M) {
        self.stats.idle_calls += 1;
        let fresh = self.idle_mark == (true, self.ints_taken);
        self.idle_mark = (true, self.ints_taken);
        if p == 0 || !fresh {
            return;
        }
        let e = self.cpu_cycles_to_event(40_000, true, mem);
        let mut used = 0;
        while used + 2 * p + MARGIN < e {
            self.advance(p, mem);
            used += p;
            self.stats.idle_skipped += 1;
        }
    }

    /// Czy adres Maszyny należy do karty (gdy jest włączona)?
    #[inline]
    pub fn decodes(&self, addr: u16) -> bool {
        self.enabled && ((SRAM_BASE..=0xFEFF).contains(&addr) || (0xFF80..=0xFFEF).contains(&addr))
    }

    /// Adres Atari rejestru układu spod adresu Maszyny `$FFA0-$FFE5`.
    fn atari_addr(off: u16) -> Option<u16> {
        match off {
            0x20..=0x3F => Some(0xD000 + off - 0x20),
            0x40..=0x4F => Some(0xD200 + off - 0x40),
            0x50..=0x5F => Some(0xD400 + off - 0x50),
            0x60..=0x63 => Some(0xD300 + off - 0x60),
            0x64..=0x65 => Some(0xD100 + off - 0x64),
            _ => None,
        }
    }

    /// Odczyt z przestrzeni Maszyny (`$FC00-$FEFF`, `$FF80-$FFEF`).
    pub fn read<M: AtariMem>(&mut self, addr: u16, mem: &M) -> u8 {
        if addr < 0xFE00 {
            return self.sram[(addr - SRAM_BASE) as usize];
        }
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
                0x80..=0xBF => {
                    self.idle(off & 0x1F, mem);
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
        if let Some(a) = Self::atari_addr(off) {
            self.advance(0, mem);
            return self.cpu_read(a);
        }
        match off {
            0x08 => self.display as u8,
            0x18..=0x1B => (self.cycles as u32).to_be_bytes()[(off - 0x18) as usize],
            0x1C..=0x1F => (self.frames_done as u32).to_be_bytes()[(off - 0x1C) as usize],
            _ => 0xFF,
        }
    }

    /// Zapis z przestrzeni Maszyny.
    pub fn write<M: AtariMem>(&mut self, addr: u16, val: u8, mem: &M) {
        if addr < 0xFE00 {
            self.sram[(addr - SRAM_BASE) as usize] = val;
            return;
        }
        if addr < 0xFF00 {
            return;
        }
        let off = addr - 0xFF80;
        if let Some(a) = Self::atari_addr(off) {
            self.advance(0, mem);
            self.cpu_write(a, val);
            return;
        }
        match off {
            0x08 => self.display = val & 1 != 0,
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
            0x10..=0x13 => self.mem_pages[(off - 0x10) as usize] = val,
            0x0D => {
                if val == 0xA5 {
                    self.program_len = 0;
                    self.program_pos = 0;
                }
            }
            0x0F if self.program_len < PROGRAM_MAX => {
                self.program[self.program_len] = val;
                self.program_len += 1;
            }
            _ => {}
        }
    }

    /// Reset Maszyny wyłącza kartę.
    pub fn reset(&mut self) {
        self.enabled = false;
        self.display = false;
        self.serve_left = 0;
    }

    /// Położenie bajtu pamięci Atari w fizycznym RAM Maszyny (strony 16 KB:
    /// `$0000`, `$4000`, `$8000`, `$C000` – ta ostatnia z systemem operacyjnym).
    pub fn phys(pages: [u8; 4], a: u16) -> usize {
        pages[(a >> 14) as usize] as usize * 0x4000 + (a as usize & 0x3FFF)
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
