//! Generator dźwięku zgodny z AY-3-8912 (PSG).
//!
//! Trzy kanały tonowe (A, B, C), generator szumu, obwiednia głośności i mikser,
//! z tym samym układem 16 rejestrów co w AY-3-8912. Układ taktowany jest zegarem
//! Maszyny (domyślnie 2 MHz), więc częstotliwość tonu = zegar / (16 × okres),
//! czyli przy 2 MHz: 125 000 / okres Hz.
//!
//! ## Dostęp z programu
//!
//! | adres | R/W | znaczenie |
//! |---|---|---|
//! | `$FF60` | R/W | numer rejestru PSG (0-15) |
//! | `$FF61` | R/W | zawartość wybranego rejestru |
//!
//! ## Rejestry PSG
//!
//! | nr | znaczenie |
//! |---|---|
//! | 0, 1 | kanał A: okres tonu (12 bitów: R0 młodszy bajt, R1 b0-3 starszy) |
//! | 2, 3 | kanał B: okres tonu |
//! | 4, 5 | kanał C: okres tonu |
//! | 6 | okres szumu (5 bitów) |
//! | 7 | mikser: b0-2 = ton A/B/C wyłączony, b3-5 = szum A/B/C wyłączony (1 = wyłączony) |
//! | 8, 9, 10 | głośność A, B, C: b0-3 poziom 0-15, b4 = sterowana obwiednią |
//! | 11, 12 | okres obwiedni (16 bitów: R11 młodszy, R12 starszy) |
//! | 13 | kształt obwiedni (zapis uruchamia ją od nowa) |
//! | 14 | port wejścia/wyjścia A (tylko pamięta wartość) |
//! | 15 | port B (AY-3-8912 go nie ma; tylko pamięta wartość) |
//!
//! ## Próbki
//!
//! Platforma ustawia częstotliwość próbkowania [`Psg::set_sample_rate`]
//! (0 = dźwięk wyłączony, bez kosztu obliczeń) i odbiera gotowe próbki
//! [`Psg::read_samples`]. Próbki powstają w rytmie emulowanego czasu, a zapis
//! rejestru działa od właściwej chwili (z dokładnością do jednej próbki).

/// Pojemność bufora próbek (ok. 0,18 s przy 44,1 kHz).
pub const RING: usize = 8192;

/// Głośność 16 poziomów (krok ok. 3 dB), skala 0-10922 (3 kanały mieszczą się w i16).
const LEVELS: [u16; 16] = [0, 77, 109, 154, 218, 308, 435, 615, 869, 1229, 1738, 2458, 3476, 4915, 6951, 10922];

pub struct Psg {
    regs: [u8; 16],
    sel: u8,
    clock: u32,
    sample_rate: u32,
    // generatory (licznik w „tyknięciach” = zegar / 8)
    tone_cnt: [u16; 3],
    tone_out: [bool; 3],
    noise_cnt: u16,
    noise_lfsr: u32,
    noise_out: bool,
    noise_half: bool,
    env_cnt: u32,
    env_step: i8,
    env_attack: u8,
    env_hold: bool,
    env_alt: bool,
    env_holding: bool,
    // próbkowanie
    pending: u32,
    tick_acc: u32,
    dc: i32,
    ring: [i16; RING],
    head: usize,
    len: usize,
}

impl Psg {
    pub fn new(clock_hz: u32) -> Self {
        let mut p = Psg {
            regs: [0; 16],
            sel: 0,
            clock: clock_hz,
            sample_rate: 0,
            tone_cnt: [0; 3],
            tone_out: [false; 3],
            noise_cnt: 0,
            noise_lfsr: 1,
            noise_out: false,
            noise_half: false,
            env_cnt: 0,
            env_step: 15,
            env_attack: 0,
            env_hold: true,
            env_alt: false,
            env_holding: true,
            pending: 0,
            tick_acc: 0,
            dc: 0,
            ring: [0; RING],
            head: 0,
            len: 0,
        };
        p.reset();
        p
    }

    pub fn reset(&mut self) {
        self.regs = [0; 16];
        self.regs[7] = 0x3F; // wszystko wyłączone
        self.sel = 0;
        self.env_holding = true;
        self.env_step = 0;
        self.env_attack = 0;
    }

    /// Częstotliwość próbkowania wyjścia; 0 wyłącza generowanie próbek.
    pub fn set_sample_rate(&mut self, rate: u32) {
        self.sample_rate = rate;
        self.pending = 0;
        self.len = 0;
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Wartość rejestru PSG.
    pub fn reg(&self, r: u8) -> u8 {
        self.regs[(r & 15) as usize]
    }

    /// Upływ czasu w cyklach zegara Maszyny.
    pub fn tick(&mut self, cycles: u32) {
        if self.sample_rate == 0 {
            return;
        }
        self.pending += cycles;
        // generuj na bieżąco, żeby bufor nie zalegał
        if self.pending >= 512 {
            self.catch_up();
        }
    }

    /// Ile próbek czeka w buforze.
    pub fn available(&self) -> usize {
        self.len
    }

    /// Odbiera do `out.len()` próbek; zwraca ich liczbę.
    pub fn read_samples(&mut self, out: &mut [i16]) -> usize {
        self.catch_up();
        let n = out.len().min(self.len);
        let start = (self.head + RING - self.len) % RING;
        for (i, o) in out[..n].iter_mut().enumerate() {
            *o = self.ring[(start + i) % RING];
        }
        self.len -= n;
        n
    }

    pub fn read(&mut self, reg: u8) -> u8 {
        match reg {
            0 => self.sel,
            1 => self.regs[self.sel as usize],
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, reg: u8, val: u8) {
        match reg {
            0 => self.sel = val & 15,
            1 => {
                self.catch_up(); // zmiana działa od tej chwili
                let r = self.sel as usize;
                self.regs[r] = val;
                if r == 13 {
                    self.start_envelope(val);
                }
            }
            _ => {}
        }
    }

    fn start_envelope(&mut self, shape: u8) {
        self.env_attack = if shape & 4 != 0 { 15 } else { 0 };
        if shape & 8 == 0 {
            // bez powtarzania: jeden przebieg, potem cisza (lub ostatni poziom)
            self.env_hold = true;
            self.env_alt = self.env_attack != 0;
        } else {
            self.env_hold = shape & 1 != 0;
            self.env_alt = shape & 2 != 0;
        }
        self.env_step = 15;
        self.env_cnt = 0;
        self.env_holding = false;
    }

    fn tone_period(&self, ch: usize) -> u16 {
        let p = self.regs[ch * 2] as u16 | ((self.regs[ch * 2 + 1] as u16 & 15) << 8);
        p.max(1)
    }

    /// Jedno „tyknięcie” generatorów (zegar / 8).
    fn step(&mut self) {
        for ch in 0..3 {
            self.tone_cnt[ch] += 1;
            if self.tone_cnt[ch] >= self.tone_period(ch) {
                self.tone_cnt[ch] = 0;
                self.tone_out[ch] = !self.tone_out[ch];
            }
        }
        // szum i obwiednia pracują dwa razy wolniej (zegar / 16)
        self.noise_half = !self.noise_half;
        if !self.noise_half {
            return;
        }
        self.noise_cnt += 1;
        if self.noise_cnt >= (self.regs[6] as u16 & 31).max(1) {
            self.noise_cnt = 0;
            let bit = (self.noise_lfsr ^ (self.noise_lfsr >> 3)) & 1;
            self.noise_lfsr = (self.noise_lfsr >> 1) | (bit << 16);
            self.noise_out = self.noise_lfsr & 1 != 0;
        }
        if !self.env_holding {
            self.env_cnt += 1;
            let period = (self.regs[11] as u32 | (self.regs[12] as u32) << 8).max(1);
            if self.env_cnt >= period {
                self.env_cnt = 0;
                self.env_step -= 1;
                if self.env_step < 0 {
                    if self.env_hold {
                        if self.env_alt {
                            self.env_attack ^= 15;
                        }
                        self.env_holding = true;
                        self.env_step = 0;
                    } else {
                        if self.env_alt {
                            self.env_attack ^= 15;
                        }
                        self.env_step = 15;
                    }
                }
            }
        }
    }

    /// Chwilowa wartość wyjścia (suma trzech kanałów, bez składowej stałej).
    fn output(&self) -> u32 {
        let mixer = self.regs[7];
        let env = (self.env_step as u8 ^ self.env_attack) & 15;
        let mut sum = 0u32;
        for ch in 0..3 {
            let tone = self.tone_out[ch] || mixer & (1 << ch) != 0;
            let noise = self.noise_out || mixer & (8 << ch) != 0;
            if tone && noise {
                let v = self.regs[8 + ch];
                let level = if v & 16 != 0 { env } else { v & 15 };
                sum += LEVELS[level as usize] as u32;
            }
        }
        sum
    }

    /// Dogenerowuje próbki za czas, który upłynął od ostatniego wywołania.
    fn catch_up(&mut self) {
        if self.sample_rate == 0 || self.clock == 0 {
            self.pending = 0;
            return;
        }
        // tyknięcia generatorów = cykle / 8; próbka co clock/8/sample_rate tyknięć
        let tick_rate = self.clock / 8;
        let ticks = self.pending / 8;
        self.pending %= 8;
        let mut sum = 0u32;
        let mut n = 0u32;
        for _ in 0..ticks {
            self.step();
            sum += self.output();
            n += 1;
            self.tick_acc += self.sample_rate;
            if self.tick_acc >= tick_rate {
                self.tick_acc -= tick_rate;
                let avg = (sum / n) as i32;
                // filtr górnoprzepustowy usuwa składową stałą (AY daje tylko dodatnie napięcie)
                self.dc += (avg * 256 - self.dc) >> 10;
                let s = (avg - (self.dc >> 8)).clamp(-32768, 32767) as i16;
                self.push(s);
                sum = 0;
                n = 0;
            }
        }
    }

    fn push(&mut self, s: i16) {
        self.ring[self.head] = s;
        self.head = (self.head + 1) % RING;
        if self.len < RING {
            self.len += 1;
        }
        // pełny bufor: najstarsza próbka przepada
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn psg() -> Psg {
        let mut p = Psg::new(2_000_000);
        p.set_sample_rate(50_000);
        p
    }

    fn set(p: &mut Psg, r: u8, v: u8) {
        p.write(0, r);
        p.write(1, v);
    }

    /// Liczba przejść przez zero w `n` próbkach (2 na okres).
    fn crossings(p: &mut Psg, n: usize) -> usize {
        let mut buf = [0i16; RING];
        let mut total = 0;
        let mut prev = 0i16;
        let mut got = 0;
        while got < n {
            p.tick(20_000);
            let k = p.read_samples(&mut buf[..(n - got).min(RING)]);
            for &s in &buf[..k] {
                if (s >= 0) != (prev >= 0) {
                    total += 1;
                }
                prev = s;
            }
            got += k;
        }
        total
    }

    #[test]
    fn tone_frequency() {
        let mut p = psg();
        set(&mut p, 0, 250); // 125000 / 250 = 500 Hz
        set(&mut p, 7, 0b111110); // tylko ton A
        set(&mut p, 8, 15);
        crossings(&mut p, 5_000); // rozbieg filtra
        let c = crossings(&mut p, 50_000); // 1 s
        assert!((990..=1010).contains(&c), "przejścia przez zero: {c}");
    }

    #[test]
    fn disabled_mixer_gives_dc_which_is_filtered_out() {
        // jak w AY: ton i szum wyłączone -> stałe napięcie o zadanej głośności;
        // filtr usuwa składową stałą, więc po chwili jest cisza
        let mut p = psg();
        set(&mut p, 0, 100);
        set(&mut p, 8, 15); // mikser po resecie wszystko wyłącza
        assert_eq!(p.output(), LEVELS[15] as u32);
        let mut buf = [0i16; 1000];
        for _ in 0..10 {
            p.tick(40_000); // 1000 próbek
            assert_eq!(p.read_samples(&mut buf), 1000);
        }
        assert!(buf.iter().all(|&s| s.abs() < 20), "{:?}", &buf[..10]);
    }

    #[test]
    fn envelope_decay_ends_in_silence() {
        let mut p = psg();
        set(&mut p, 0, 50);
        set(&mut p, 7, 0b111110);
        set(&mut p, 8, 16); // głośność z obwiedni
        set(&mut p, 11, 100); // krok obwiedni 1600 cykli, przebieg 25600 cykli
        set(&mut p, 13, 0); // \___
        assert_eq!(p.output(), LEVELS[15] as u32 * p.tone_out[0] as u32);
        p.tick(40_000);
        assert!(p.env_holding);
        assert_eq!(p.output(), 0);
        set(&mut p, 13, 0b1101); // /¯¯¯ - narasta i zostaje na maksimum
        p.tick(40_000);
        assert!(p.env_holding);
        assert_eq!((p.env_step as u8 ^ p.env_attack) & 15, 15);
    }

    #[test]
    fn noise_is_not_periodic_tone() {
        let mut p = psg();
        set(&mut p, 6, 1);
        set(&mut p, 7, 0b110111); // tylko szum A
        set(&mut p, 8, 15);
        let c = crossings(&mut p, 50_000);
        assert!(c > 5_000, "szum powinien często zmieniać znak: {c}");
    }
}
