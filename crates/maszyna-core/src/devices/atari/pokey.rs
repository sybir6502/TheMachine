//! POKEY: 4 kanały dźwięku z licznikami wielomianowymi, timery z przerwaniami,
//! klawiatura, liczby losowe (`RANDOM`), nadajnik szeregowy (SIO bez podłączonych
//! urządzeń: bajty wychodzą w takcie kanału 4, nic nie odpowiada).
//! Rejestry `$D200-$D20F` (odbicia co 16 B).
//!
//! Wszystko jest liczone w cyklach procesora (1,79 MHz), więc wynik (także
//! `RANDOM` i dźwięk) zależy tylko od czasu wirtualnego.

const BUF: usize = 4096;

pub struct Pokey {
    pub audf: [u8; 4],
    pub audc: [u8; 4],
    pub audctl: u8,
    pub skctl: u8,
    pub irqen: u8,
    /// Zgłoszenia przerwań (aktywne zerem, jak w układzie).
    pub irqst: u8,
    pub kbcode: u8,
    key_down: bool,
    /// Nadajnik: pozostałe półbity bajtu w rejestrze przesuwnym (0 = wolny)
    /// i bajt czekający w SEROUT.
    ser_left: u32,
    ser_pending: bool,
    /// Liczba wysłanych bajtów.
    pub ser_bytes: u32,
    counter: [u32; 4],
    out: [bool; 4],
    filt: [bool; 2],
    base: u32,
    poly4: u8,
    poly5: u8,
    poly9: u16,
    poly17: u32,
    // próbkowanie dźwięku
    rate: u32,
    acc: u64,
    sum: u32,
    sum_n: u32,
    buf: [i16; BUF],
    head: usize,
    len: usize,
    /// Suma kontrolna wyjścia dźwięku (do porównań).
    pub checksum: u32,
}

impl Default for Pokey {
    fn default() -> Self {
        Self::new()
    }
}

impl Pokey {
    pub fn new() -> Self {
        Pokey {
            audf: [0; 4],
            audc: [0; 4],
            audctl: 0,
            skctl: 0,
            irqen: 0,
            irqst: 0xFF,
            kbcode: 0xFF,
            key_down: false,
            ser_left: 0,
            ser_pending: false,
            ser_bytes: 0,
            counter: [1; 4],
            out: [false; 4],
            filt: [false; 2],
            base: 28,
            poly4: 0x0F,
            poly5: 0x1F,
            poly9: 0x1FF,
            poly17: 0x1FFFF,
            rate: 0,
            acc: 0,
            sum: 0,
            sum_n: 0,
            buf: [0; BUF],
            head: 0,
            len: 0,
            checksum: 0,
        }
    }

    pub fn power_on(&mut self) {
        let rate = self.rate;
        *self = Pokey::new();
        self.rate = rate;
    }

    pub fn set_sample_rate(&mut self, rate: u32) {
        self.rate = rate;
    }

    /// Pobiera próbki dźwięku (mono, 16 bitów).
    pub fn read_samples(&mut self, out: &mut [i16]) -> usize {
        let n = out.len().min(self.len);
        for o in out[..n].iter_mut() {
            *o = self.buf[self.head];
            self.head = (self.head + 1) % BUF;
        }
        self.len -= n;
        n
    }

    /// Wciśnięcie klawisza (kod klawiatury Atari, b6 = Shift, b7 = Control).
    pub fn key_press(&mut self, code: u8) {
        self.kbcode = code;
        self.key_down = true;
        if self.irqen & 0x40 != 0 {
            self.irqst &= !0x40;
        }
    }

    pub fn key_down(&self) -> bool {
        self.key_down
    }

    pub fn key_release(&mut self) {
        self.key_down = false;
    }

    /// Przerwanie IRQ zgłoszone (i włączone).
    pub fn irq(&self) -> bool {
        !self.status() & self.irqen != 0
    }

    /// IRQST z poziomem „nadawanie zakończone” (b3, aktywne zerem, nie zatrzaskiwane).
    fn status(&self) -> u8 {
        if self.ser_left == 0 && !self.ser_pending {
            self.irqst & !0x08
        } else {
            self.irqst | 0x08
        }
    }

    /// Bajt do rejestru przesuwnego: 10 bitów po dwa przepełnienia kanału 4;
    /// „potrzebny następny bajt” (b4).
    fn ser_load(&mut self) {
        self.ser_pending = false;
        self.ser_left = 20;
        self.ser_bytes += 1;
        if self.irqen & 0x10 != 0 {
            self.irqst &= !0x10;
        }
    }

    /// Cykle do najbliższego przepełnienia kanału `ch` (bez łączenia z sąsiednim).
    fn cycles_to_under(&self, ch: usize) -> u32 {
        let fast = match ch {
            1 if self.audctl & 0x10 != 0 => self.audctl & 0x40 != 0,
            3 if self.audctl & 0x08 != 0 => self.audctl & 0x20 != 0,
            _ => (ch == 0 && self.audctl & 0x40 != 0) || (ch == 2 && self.audctl & 0x20 != 0),
        };
        let basep = if self.audctl & 1 != 0 { 114 } else { 28 };
        let n = self.counter[ch].max(1);
        if fast {
            n
        } else {
            self.base + (n - 1) * basep
        }
    }

    /// Cykle na pełny okres kanału `ch`.
    fn period_cycles(&self, ch: usize) -> u32 {
        let fast = match ch {
            1 if self.audctl & 0x10 != 0 => self.audctl & 0x40 != 0,
            3 if self.audctl & 0x08 != 0 => self.audctl & 0x20 != 0,
            _ => (ch == 0 && self.audctl & 0x40 != 0) || (ch == 2 && self.audctl & 0x20 != 0),
        };
        let basep = if self.audctl & 1 != 0 { 114 } else { 28 };
        if fast {
            self.period(ch)
        } else {
            self.period(ch) * basep
        }
    }

    fn period(&self, ch: usize) -> u32 {
        let fast = (ch == 0 && self.audctl & 0x40 != 0) || (ch == 2 && self.audctl & 0x20 != 0);
        let joined = (ch == 1 && self.audctl & 0x10 != 0) || (ch == 3 && self.audctl & 0x08 != 0);
        if joined {
            let lo_fast = (ch == 1 && self.audctl & 0x40 != 0) || (ch == 3 && self.audctl & 0x20 != 0);
            let v = (self.audf[ch] as u32) << 8 | self.audf[ch - 1] as u32;
            v + if lo_fast { 7 } else { 1 }
        } else {
            self.audf[ch] as u32 + if fast { 4 } else { 1 }
        }
    }

    /// Najmniej cykli do zgłoszenia przerwania timera (1, 2 lub 4); `Some(0)` –
    /// przerwanie już zgłoszone, `None` – żaden włączony timer nie przerwie.
    pub fn cycles_to_irq(&self) -> Option<u32> {
        if self.irq() {
            return Some(0);
        }
        let mut best: Option<u32> = None;
        for (ch, bit) in [(0usize, 1u8), (1, 2), (3, 4)] {
            if self.irqen & bit == 0 || self.joined_lo(ch) {
                continue;
            }
            let t = self.cycles_to_under(ch);
            best = Some(best.map_or(t, |b| b.min(t)));
        }
        // koniec bajtu w nadajniku: następny bajt (b4) albo koniec nadawania (b3)
        if self.ser_left > 0 && self.irqen & 0x18 != 0 && !self.joined_lo(3) {
            let t = self.cycles_to_under(3) + (self.ser_left - 1) * self.period_cycles(3);
            best = Some(best.map_or(t, |b| b.min(t)));
        }
        best
    }

    fn joined_lo(&self, ch: usize) -> bool {
        (ch == 0 && self.audctl & 0x10 != 0) || (ch == 2 && self.audctl & 0x08 != 0)
    }

    pub fn read(&mut self, reg: u8) -> u8 {
        match reg & 0x0F {
            0x00..=0x07 => 228, // potencjometry (bez wioseł)
            0x08 => 0,          // ALLPOT
            0x09 => self.kbcode,
            0x0A => {
                if self.audctl & 0x80 != 0 {
                    (self.poly9 & 0xFF) as u8
                } else {
                    (self.poly17 >> 9) as u8
                }
            }
            0x0D => 0, // SERIN
            0x0E => self.status(),
            0x0F => 0xF3 | if self.key_down { 0 } else { 4 } | 8,
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, reg: u8, val: u8) {
        match reg & 0x0F {
            r @ (0 | 2 | 4 | 6) => self.audf[r as usize / 2] = val,
            r @ (1 | 3 | 5 | 7) => self.audc[r as usize / 2] = val,
            0x08 => self.audctl = val,
            0x09 => {
                // STIMER: liczniki od nowa
                for ch in 0..4 {
                    self.counter[ch] = self.period(ch);
                    self.out[ch] = false;
                }
            }
            0x0D => {
                // SEROUT
                if self.ser_left == 0 {
                    self.ser_load();
                } else {
                    self.ser_pending = true;
                }
            }
            0x0E => {
                self.irqen = val;
                self.irqst |= !val;
            }
            0x0F => self.skctl = val,
            _ => {}
        }
    }

    fn poly_step(&mut self) {
        // x^4 + x^3 + 1, x^5 + x^3 + 1, x^9 + x^4 + 1, x^17 + x^5 + 1
        let b = (self.poly4 ^ (self.poly4 >> 1)) & 1;
        self.poly4 = (self.poly4 >> 1) | (b << 3);
        let b = (self.poly5 ^ (self.poly5 >> 2)) & 1;
        self.poly5 = (self.poly5 >> 1) | (b << 4);
        let b = (self.poly9 ^ (self.poly9 >> 5)) & 1;
        self.poly9 = (self.poly9 >> 1) | (b << 8);
        let b = (self.poly17 ^ (self.poly17 >> 5)) & 1;
        self.poly17 = (self.poly17 >> 1) | (b << 16);
    }

    fn fire(&mut self, ch: usize) {
        let c = self.audc[ch];
        if c & 0x80 != 0 || self.poly5 & 1 != 0 {
            self.out[ch] = if c & 0x20 != 0 {
                !self.out[ch]
            } else if c & 0x40 != 0 {
                self.poly4 & 1 != 0
            } else if self.audctl & 0x80 != 0 {
                self.poly9 & 1 != 0
            } else {
                self.poly17 & 1 != 0
            };
        }
        // filtry górnoprzepustowe: kanał 3 próbkuje kanał 1, kanał 4 – kanał 2
        if ch == 2 {
            self.filt[0] = self.out[0];
        }
        if ch == 3 {
            self.filt[1] = self.out[1];
        }
        let bit = match ch {
            0 => 1,
            1 => 2,
            3 => 4,
            _ => 0,
        };
        if self.irqen & bit != 0 {
            self.irqst &= !bit;
        }
    }

    fn level(&self) -> u32 {
        let mut s = 0;
        for ch in 0..4 {
            if self.joined_lo(ch) {
                continue;
            }
            let c = self.audc[ch];
            let vol = (c & 15) as u32;
            let mut on = self.out[ch];
            if ch == 0 && self.audctl & 4 != 0 {
                on ^= self.filt[0];
            }
            if ch == 1 && self.audctl & 2 != 0 {
                on ^= self.filt[1];
            }
            if c & 0x10 != 0 || on {
                s += vol;
            }
        }
        s
    }

    /// Jeden cykl procesora.
    #[allow(clippy::needless_range_loop)]
    pub fn tick(&mut self) {
        self.poly_step();
        self.base -= 1;
        let base_tick = self.base == 0;
        if base_tick {
            self.base = if self.audctl & 1 != 0 { 114 } else { 28 };
        }
        let mut under = [false; 4];
        for ch in 0..4 {
            let fast = (ch == 0 && self.audctl & 0x40 != 0) || (ch == 2 && self.audctl & 0x20 != 0);
            let clocked = match ch {
                1 if self.audctl & 0x10 != 0 => {
                    let lo_fast = self.audctl & 0x40 != 0;
                    lo_fast || base_tick
                }
                3 if self.audctl & 0x08 != 0 => {
                    let lo_fast = self.audctl & 0x20 != 0;
                    lo_fast || base_tick
                }
                _ => fast || base_tick,
            };
            if clocked && !self.joined_lo(ch) {
                self.counter[ch] = self.counter[ch].saturating_sub(1);
                if self.counter[ch] == 0 {
                    self.counter[ch] = self.period(ch);
                    under[ch] = true;
                }
            }
        }
        for (ch, &u) in under.iter().enumerate() {
            if u {
                self.fire(ch);
            }
        }
        if under[3] && self.ser_left > 0 {
            self.ser_left -= 1;
            if self.ser_left == 0 && self.ser_pending {
                self.ser_load();
            }
        }
        let lv = self.level();
        if base_tick {
            self.checksum = self.checksum.wrapping_mul(31).wrapping_add(lv);
        }
        if self.rate != 0 {
            self.sum += lv;
            self.sum_n += 1;
            self.acc += self.rate as u64;
            if self.acc >= super::CPU_HZ as u64 {
                self.acc -= super::CPU_HZ as u64;
                let v = (self.sum * 512 / self.sum_n.max(1)) as i32 - 4096;
                self.sum = 0;
                self.sum_n = 0;
                if self.len < BUF {
                    self.buf[(self.head + self.len) % BUF] = v.clamp(-32768, 32767) as i16;
                    self.len += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_irq_and_tone() {
        let mut p = Pokey::new();
        p.write(0x08, 0x00); // 64 kHz
        p.write(0x00, 9); // kanał 1: co 10 taktów 64 kHz = 280 cykli
        p.write(0x01, 0xAF); // czysty ton, głośność 15
        p.write(0x0E, 0x01); // IRQ timera 1
        p.write(0x09, 0);
        let mut n = 0;
        while !p.irq() {
            p.tick();
            n += 1;
        }
        assert!((270..=290).contains(&n), "{n}");
        p.write(0x0E, 0); // potwierdzenie
        p.write(0x0E, 1);
        assert!(!p.irq());
        let r1 = p.read(0x0A);
        p.tick();
        assert_ne!(r1, p.read(0x0A));
    }
}
