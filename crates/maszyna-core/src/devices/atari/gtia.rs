//! GTIA: kolory, gracze i pociski, priorytety, kolizje, przyciski joysticków
//! i klawisze konsoli. Rejestry `$D000-$D01F` (odbicia co 32 B).

use super::antic::{LineGfx, BAK, CC0, PF0, PF1, PF2, PF3, PF_CC};

/// Punkty obrazu w linii: dwa na takt koloru.
pub const LINE_PX: usize = PF_CC * 2;

pub struct Gtia {
    pub hposp: [u8; 4],
    pub hposm: [u8; 4],
    pub sizep: [u8; 4],
    pub sizem: u8,
    pub grafp: [u8; 4],
    pub grafm: u8,
    pub colpm: [u8; 4],
    pub colpf: [u8; 4],
    pub colbk: u8,
    pub prior: u8,
    pub vdelay: u8,
    pub gractl: u8,
    pub consol_out: u8,
    m_pf: [u8; 4],
    p_pf: [u8; 4],
    m_pl: [u8; 4],
    p_pl: [u8; 4],
    /// Przyciski joysticków 0-3 (b n = wciśnięty), ustawia platforma.
    pub trig: u8,
    /// Klawisze konsoli: b0 START, b1 SELECT, b2 OPTION (1 = wciśnięty).
    pub consol_keys: u8,
}

impl Default for Gtia {
    fn default() -> Self {
        Self::new()
    }
}

fn width(size: u8) -> usize {
    match size & 3 {
        1 => 2,
        3 => 4,
        _ => 1,
    }
}

impl Gtia {
    pub const fn new() -> Self {
        Gtia {
            hposp: [0; 4],
            hposm: [0; 4],
            sizep: [0; 4],
            sizem: 0,
            grafp: [0; 4],
            grafm: 0,
            colpm: [0; 4],
            colpf: [0; 4],
            colbk: 0,
            prior: 0,
            vdelay: 0,
            gractl: 0,
            consol_out: 0,
            m_pf: [0; 4],
            p_pf: [0; 4],
            m_pl: [0; 4],
            p_pl: [0; 4],
            trig: 0,
            consol_keys: 0,
        }
    }

    pub fn power_on(&mut self) {
        let (trig, keys) = (self.trig, self.consol_keys);
        *self = Gtia::new();
        self.trig = trig;
        self.consol_keys = keys;
    }

    pub fn read(&self, reg: u8) -> u8 {
        match reg & 0x1F {
            r @ 0x00..=0x03 => self.m_pf[r as usize],
            r @ 0x04..=0x07 => self.p_pf[r as usize - 4],
            r @ 0x08..=0x0B => self.m_pl[r as usize - 8],
            r @ 0x0C..=0x0F => self.p_pl[r as usize - 12],
            r @ 0x10..=0x13 => (self.trig >> (r - 0x10)) & 1 ^ 1,
            0x14 => 0x0F, // NTSC
            0x1F => !self.consol_keys & 7,
            _ => 0x0F,
        }
    }

    pub fn write(&mut self, reg: u8, val: u8) {
        match reg & 0x1F {
            r @ 0x00..=0x03 => self.hposp[r as usize] = val,
            r @ 0x04..=0x07 => self.hposm[r as usize - 4] = val,
            r @ 0x08..=0x0B => self.sizep[r as usize - 8] = val,
            0x0C => self.sizem = val,
            r @ 0x0D..=0x10 => self.grafp[r as usize - 0x0D] = val,
            0x11 => self.grafm = val,
            r @ 0x12..=0x15 => self.colpm[r as usize - 0x12] = val,
            r @ 0x16..=0x19 => self.colpf[r as usize - 0x16] = val,
            0x1A => self.colbk = val,
            0x1B => self.prior = val,
            0x1C => self.vdelay = val,
            0x1D => self.gractl = val,
            0x1E => {
                self.m_pf = [0; 4];
                self.p_pf = [0; 4];
                self.m_pl = [0; 4];
                self.p_pl = [0; 4];
            }
            0x1F => self.consol_out = val,
            _ => {}
        }
    }

    /// Składa linię obrazu: pole gry, gracze i pociski; liczy kolizje.
    /// `out` – kolory Atari, 2 punkty na takt koloru (od cc 32).
    pub fn compose(&mut self, g: &LineGfx, out: &mut [u8]) {
        let fifth = self.prior & 0x10 != 0;
        let multi = self.prior & 0x20 != 0;
        let gmode = self.prior >> 6;
        let pri = self.prior & 15;
        for i in 0..PF_CC {
            let x = CC0 + i;
            // gracze i pociski w tym takcie
            let mut p = 0u8;
            for n in 0..4 {
                let pos = self.hposp[n] as usize;
                let w = width(self.sizep[n]);
                if x >= pos && x < pos + 8 * w && self.grafp[n] & (0x80 >> ((x - pos) / w)) != 0 {
                    p |= 1 << n;
                }
            }
            let mut m = 0u8;
            for n in 0..4 {
                let pos = self.hposm[n] as usize;
                let w = width(self.sizem >> (2 * n));
                let bits = (self.grafm >> (2 * n)) & 3;
                if x >= pos && x < pos + 2 * w && bits & (2 >> ((x - pos) / w)) != 0 {
                    m |= 1 << n;
                }
            }
            let mut class = g.class[i];
            let hi = g.hires[i];
            // kolizje z polem gry
            let pfbit = if gmode != 0 {
                0
            } else if g.is_hires {
                if hi != 0 {
                    4
                } else {
                    0
                }
            } else if class == BAK {
                0
            } else {
                1 << (class - 1)
            };
            if p | m != 0 {
                for n in 0..4 {
                    if p & (1 << n) != 0 {
                        self.p_pf[n] |= pfbit;
                        self.p_pl[n] |= p & !(1 << n);
                    }
                    if m & (1 << n) != 0 {
                        self.m_pf[n] |= pfbit;
                        self.m_pl[n] |= p;
                    }
                }
            }
            // piąty gracz: pociski w kolorze PF3, z jego priorytetem
            let mut pm = p;
            if fifth {
                if m != 0 {
                    class = PF3;
                }
            } else {
                pm |= m;
            }
            let pf01 = class == PF0 || class == PF1;
            let pf23 = class == PF2 || class == PF3;
            let p01 = pm & 3 != 0;
            let p23 = pm & 12 != 0;
            // kolejność warstw (od przodu)
            let order: [u8; 4] = match pri {
                2 => [0, 2, 3, 1],
                4 => [2, 3, 0, 1],
                8 => [2, 0, 1, 3],
                _ => [0, 1, 2, 3],
            };
            let mut layer = 4;
            for &l in &order {
                let present = match l {
                    0 => p01,
                    1 => p23,
                    2 => pf01,
                    _ => pf23,
                };
                if present {
                    layer = l;
                    break;
                }
            }
            let pcolor = |lo: usize| -> u8 {
                let (a, b) = (pm & (1 << lo) != 0, pm & (2 << lo) != 0);
                if multi && a && b {
                    self.colpm[lo] | self.colpm[lo + 1]
                } else if a {
                    self.colpm[lo]
                } else {
                    self.colpm[lo + 1]
                }
            };
            let (c0, c1) = match layer {
                0 => (pcolor(0), pcolor(0)),
                1 => (pcolor(2), pcolor(2)),
                _ if gmode != 0 && (layer == 4 || class == PF2) && g.is_hires => {
                    // tryby GTIA 9/10/11: 4 bity na 2 takty koloru
                    let k = i & !1;
                    let nib = g.hires[k] << 2 | g.hires[k + 1];
                    let c = match gmode {
                        1 => (self.colbk & 0xF0) | nib,
                        3 => {
                            if nib == 0 {
                                self.colbk & 0xF0
                            } else {
                                nib << 4 | (self.colbk & 0x0F)
                            }
                        }
                        _ => match nib {
                            0..=3 => self.colpm[nib as usize],
                            4..=7 => self.colpf[nib as usize - 4],
                            _ => self.colbk,
                        },
                    };
                    (c, c)
                }
                2 | 3 => {
                    if g.is_hires && class == PF2 {
                        let lit = (self.colpf[2] & 0xF0) | (self.colpf[1] & 0x0F);
                        let bg = self.colpf[2];
                        (if hi & 2 != 0 { lit } else { bg }, if hi & 1 != 0 { lit } else { bg })
                    } else {
                        let c = self.colpf[(class - PF0) as usize];
                        (c, c)
                    }
                }
                _ => (self.colbk, self.colbk),
            };
            out[2 * i] = c0 & 0xFE;
            out[2 * i + 1] = c1 & 0xFE;
        }
        let _ = PF1;
    }
}
