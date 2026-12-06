//! ANTIC: wykonuje display listę, pobiera dane obrazu (DMA, które zabiera
//! procesorowi cykle) i przygotowuje linię pola gry dla GTIA. Rejestry `$D400-$D40F`.
//!
//! Linia obrazu jest opisana w taktach koloru (cc): szeroki ekran to cc 32-223,
//! normalny 48-207, wąski 64-191. Linia ma 114 cykli procesora (228 cc).

use super::AtariMem;

/// Liczba taktów koloru opisywanych w linii (od cc 32).
pub const PF_CC: usize = 192;
pub const CC0: usize = 32;

/// Klasy punktów pola gry (dla GTIA).
pub const BAK: u8 = 0;
pub const PF0: u8 = 1;
pub const PF1: u8 = 2;
pub const PF2: u8 = 3;
pub const PF3: u8 = 4;

/// Liczba linii ekranu i takty koloru na bajt danych dla trybów 2-15.
const LINES: [u8; 16] = [1, 1, 8, 10, 8, 16, 8, 16, 8, 4, 4, 2, 1, 2, 1, 1];
const CC_PER_BYTE: [u8; 16] = [0, 0, 4, 4, 4, 4, 8, 8, 16, 16, 8, 8, 8, 4, 4, 4];

/// Linia pola gry przygotowana dla GTIA.
pub struct LineGfx {
    /// Klasa punktu w każdym takcie koloru (BAK, PF0-PF3).
    pub class: [u8; PF_CC],
    /// Tryby wysokiej rozdzielczości (2, 3, F): zapalone półtakty (b1 lewy, b0 prawy).
    pub hires: [u8; PF_CC],
    pub is_hires: bool,
}

impl LineGfx {
    pub const fn new() -> Self {
        LineGfx { class: [0; PF_CC], hires: [0; PF_CC], is_hires: false }
    }
}

impl Default for LineGfx {
    fn default() -> Self {
        Self::new()
    }
}

/// Bieżąca linia trybu (pobrana z display listy).
#[derive(Clone, Copy, Default)]
struct ModeLine {
    mode: u8,
    row: u8,
    left: u8,
    first: bool,
    addr: u16,
    dli: bool,
    hs: bool,
    bytes: u16,
}

#[derive(Clone)]
pub struct Antic {
    pub dmactl: u8,
    pub chactl: u8,
    pub dlist: u16,
    pub hscrol: u8,
    pub vscrol: u8,
    pub pmbase: u8,
    pub chbase: u8,
    pub nmien: u8,
    pub nmist: u8,
    memscan: u16,
    cur: ModeLine,
    wait_vbl: bool,
    prev_vs: bool,
    /// Linia trybu wyświetlana w bieżącej linii ekranu.
    active: bool,
}

impl Default for Antic {
    fn default() -> Self {
        Self::new()
    }
}

/// Lewa krawędź i szerokość pola gry (cc) dla szerokości z DMACTL (1-3).
fn window(w: u8) -> (usize, usize) {
    match w {
        1 => (64, 128),
        2 => (48, 160),
        _ => (32, 192),
    }
}

impl Antic {
    pub const fn new() -> Self {
        Antic {
            dmactl: 0,
            chactl: 0,
            dlist: 0,
            hscrol: 0,
            vscrol: 0,
            pmbase: 0,
            chbase: 0,
            nmien: 0,
            nmist: 0x1F,
            memscan: 0,
            cur: ModeLine { mode: 0, row: 0, left: 0, first: false, addr: 0, dli: false, hs: false, bytes: 0 },
            wait_vbl: false,
            prev_vs: false,
            active: false,
        }
    }

    pub fn power_on(&mut self) {
        *self = Antic::new();
    }

    fn dl_next(&mut self, mem: &impl AtariMem) -> u8 {
        let b = mem.read(self.dlist);
        // licznik display listy ma 10 bitów (nie przekracza granicy 1 KB)
        self.dlist = (self.dlist & 0xFC00) | (self.dlist.wrapping_add(1) & 0x03FF);
        b
    }

    /// Początek widocznej linii ekranu (8-247): w razie potrzeby pobiera rozkaz
    /// display listy. Zwraca (cykle zabrane procesorowi przez DMA, przerwanie DLI
    /// w tej linii).
    pub fn start_line(&mut self, line: u16, mem: &impl AtariMem) -> (u8, bool) {
        if line == 8 {
            self.wait_vbl = false;
        }
        self.active = false;
        if self.dmactl & 0x20 == 0 || self.wait_vbl {
            return (0, false);
        }
        let mut steal = 0u8;
        if self.cur.left == 0 {
            steal += 1;
            let ir = self.dl_next(mem);
            let mut ml = ModeLine { mode: ir & 15, first: true, dli: ir & 0x80 != 0, ..ModeLine::default() };
            match ir & 15 {
                0 => {
                    ml.left = ((ir >> 4) & 7) + 1;
                }
                1 => {
                    let lo = self.dl_next(mem) as u16;
                    let hi = self.dl_next(mem) as u16;
                    self.dlist = hi << 8 | lo;
                    steal += 2;
                    ml.left = 1;
                    if ir & 0x40 != 0 {
                        self.wait_vbl = true;
                    }
                }
                m => {
                    if ir & 0x40 != 0 {
                        let lo = self.dl_next(mem) as u16;
                        let hi = self.dl_next(mem) as u16;
                        self.memscan = hi << 8 | lo;
                        steal += 2;
                    }
                    let lines = LINES[m as usize];
                    let vs = ir & 0x20 != 0;
                    let start = if vs && !self.prev_vs { self.vscrol & 15 } else { 0 };
                    let end = if !vs && self.prev_vs { self.vscrol & 15 } else { lines - 1 };
                    self.prev_vs = vs;
                    ml.row = start;
                    ml.left = (end.wrapping_sub(start) & 15) + 1;
                    ml.hs = ir & 0x10 != 0;
                    let mut w = self.dmactl & 3;
                    if ml.hs && (1..=2).contains(&w) {
                        w += 1;
                    }
                    ml.bytes = if w == 0 { 0 } else { (window(w).1 / CC_PER_BYTE[m as usize] as usize) as u16 };
                    ml.addr = self.memscan;
                }
            }
            if ml.mode < 2 {
                self.prev_vs = false;
            }
            self.cur = ml;
        }
        self.active = true;
        let m = self.cur.mode;
        if m >= 2 && self.cur.bytes > 0 {
            let b = self.cur.bytes.min(48) as u8;
            if m <= 7 {
                // znaki: kody w pierwszej linii, wzory w każdej
                steal += b + if self.cur.first { b } else { 0 };
            } else if self.cur.first {
                steal += b;
            }
        }
        (steal, self.cur.dli && self.cur.left == 1)
    }

    /// Koniec linii ekranu: następny wiersz linii trybu.
    pub fn end_line(&mut self) {
        if !self.active {
            return;
        }
        self.cur.first = false;
        self.cur.row = (self.cur.row + 1) & 15;
        self.cur.left -= 1;
        if self.cur.left == 0 && self.cur.mode >= 2 {
            // licznik pamięci obrazu ma 12 bitów (nie przekracza granicy 4 KB)
            self.memscan = (self.memscan & 0xF000) | (self.memscan.wrapping_add(self.cur.bytes) & 0x0FFF);
        }
    }

    /// Linia pola gry dla bieżącej linii ekranu.
    pub fn render(&self, mem: &impl AtariMem, g: &mut LineGfx) {
        g.class = [BAK; PF_CC];
        g.hires = [0; PF_CC];
        g.is_hires = false;
        let m = self.cur.mode;
        let w = self.dmactl & 3;
        if !self.active || m < 2 || w == 0 {
            return;
        }
        let (wl, ww) = window(w);
        let mut fw = w;
        if self.cur.hs && (1..=2).contains(&fw) {
            fw += 1;
        }
        let xs = window(fw).0 + if self.cur.hs { (self.hscrol & 15) as usize } else { 0 };
        let ccb = CC_PER_BYTE[m as usize] as usize;
        let hires = matches!(m, 2 | 3 | 15);
        g.is_hires = hires;
        if hires {
            for c in g.class[wl - CC0..wl - CC0 + ww].iter_mut() {
                *c = PF2;
            }
        }
        let row = self.cur.row;
        let chactl = self.chactl;
        let mut put = |x: usize, class: u8, hi: u8| {
            if x >= wl && x < wl + ww {
                if hires {
                    g.hires[x - CC0] = hi;
                } else {
                    g.class[x - CC0] = class;
                }
            }
        };
        for i in 0..self.cur.bytes as usize {
            let addr = (self.cur.addr & 0xF000) | (self.cur.addr.wrapping_add(i as u16) & 0x0FFF);
            let b = mem.read(addr);
            let x0 = xs + i * ccb;
            match m {
                2 | 3 => {
                    let (r, blank) = if m == 2 {
                        ((row & 7) as u16, false)
                    } else {
                        let r = row % 10;
                        if b & 0x7F >= 0x60 {
                            // małe litery: wiersze 0-1 wzoru na dole znaku
                            match r {
                                0 | 1 => (0, true),
                                8 | 9 => ((r - 8) as u16, false),
                                _ => (r as u16, false),
                            }
                        } else if r >= 8 {
                            (0, true)
                        } else {
                            (r as u16, false)
                        }
                    };
                    let r = if chactl & 4 != 0 { 7 - r } else { r };
                    let mut d = if blank { 0 } else { mem.read(((self.chbase as u16 & 0xFC) << 8) + (b as u16 & 0x7F) * 8 + r) };
                    if b & 0x80 != 0 {
                        if chactl & 1 != 0 {
                            d = 0;
                        }
                        if chactl & 2 != 0 {
                            d = !d;
                        }
                    }
                    for k in 0..4 {
                        put(x0 + k, PF2, (d >> (6 - 2 * k)) & 3);
                    }
                }
                4 | 5 => {
                    let r = if m == 5 { (row >> 1) & 7 } else { row & 7 } as u16;
                    let r = if chactl & 4 != 0 { 7 - r } else { r };
                    let d = mem.read(((self.chbase as u16 & 0xFC) << 8) + (b as u16 & 0x7F) * 8 + r);
                    for k in 0..4 {
                        let px = (d >> (6 - 2 * k)) & 3;
                        let class = match px {
                            0 => BAK,
                            1 => PF0,
                            2 => PF1,
                            _ if b & 0x80 != 0 => PF3,
                            _ => PF2,
                        };
                        put(x0 + k, class, 0);
                    }
                }
                6 | 7 => {
                    let r = if m == 7 { (row >> 1) & 7 } else { row & 7 } as u16;
                    let r = if chactl & 4 != 0 { 7 - r } else { r };
                    let d = mem.read(((self.chbase as u16 & 0xFE) << 8) + (b as u16 & 0x3F) * 8 + r);
                    let color = PF0 + (b >> 6);
                    for k in 0..8 {
                        put(x0 + k, if d & (0x80 >> k) != 0 { color } else { BAK }, 0);
                    }
                }
                8 | 10 | 13 | 14 => {
                    let pw = ccb / 4;
                    for k in 0..4 {
                        let class = (b >> (6 - 2 * k)) & 3; // 0 BAK, 1 PF0, 2 PF1, 3 PF2
                        for j in 0..pw {
                            put(x0 + k * pw + j, class, 0);
                        }
                    }
                }
                9 | 11 | 12 => {
                    let pw = ccb / 8;
                    for k in 0..8 {
                        let class = if b & (0x80 >> k) != 0 { PF0 } else { BAK };
                        for j in 0..pw {
                            put(x0 + k * pw + j, class, 0);
                        }
                    }
                }
                _ => {
                    // tryb F: 8 punktów po pół taktu
                    for k in 0..4 {
                        put(x0 + k, PF2, (b >> (6 - 2 * k)) & 3);
                    }
                }
            }
        }
    }

    pub fn read(&self, reg: u8, line: u16) -> u8 {
        match reg & 0x0F {
            0x0B => (line >> 1) as u8, // VCOUNT
            0x0C | 0x0D => 0,          // pióro świetlne
            0x0F => self.nmist,
            _ => 0xFF,
        }
    }

    /// Zapis rejestru; `true` = WSYNC (zatrzymanie procesora do końca linii).
    pub fn write(&mut self, reg: u8, val: u8) -> bool {
        match reg & 0x0F {
            0x00 => self.dmactl = val,
            0x01 => self.chactl = val,
            0x02 => self.dlist = (self.dlist & 0xFF00) | val as u16,
            0x03 => self.dlist = (self.dlist & 0x00FF) | (val as u16) << 8,
            0x04 => self.hscrol = val & 15,
            0x05 => self.vscrol = val & 15,
            0x07 => self.pmbase = val,
            0x09 => self.chbase = val,
            0x0A => return true,
            0x0E => self.nmien = val,
            0x0F => self.nmist = 0x1F, // NMIRES
            _ => {}
        }
        false
    }

    /// Adresy danych graczy i pocisków dla linii ekranu (`None` = DMA wyłączone):
    /// (pociski, gracze 0-3).
    pub fn pm_addrs(&self, line: u16, vdelay: u8) -> (Option<u16>, [Option<u16>; 4]) {
        let single = self.dmactl & 0x10 != 0;
        let base = if single { (self.pmbase as u16 & 0xF8) << 8 } else { (self.pmbase as u16 & 0xFC) << 8 };
        let idx = |delayed: bool| -> u16 {
            if single {
                line & 0xFF
            } else if delayed {
                (line.wrapping_sub(1) >> 1) & 0x7F
            } else {
                (line >> 1) & 0x7F
            }
        };
        let pl = self.dmactl & 0x08 != 0;
        let mis = pl || self.dmactl & 0x04 != 0;
        let m = mis.then(|| base + if single { 0x300 } else { 0x180 } + idx(vdelay & 1 != 0));
        let mut p = [None; 4];
        if pl {
            for (n, a) in p.iter_mut().enumerate() {
                let off = if single { 0x400 + 0x100 * n as u16 } else { 0x200 + 0x80 * n as u16 };
                *a = Some(base + off + idx(vdelay & (0x10 << n) != 0));
            }
        }
        (m, p)
    }
}
