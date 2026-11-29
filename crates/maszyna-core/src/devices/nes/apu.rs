//! Układ dźwiękowy zgodny z APU 2A03 (NES, NTSC).
//!
//! Dwa kanały prostokątne (wypełnienie, obwiednia, przemiatanie, licznik
//! długości), trójkątny (licznik liniowy), szum (rejestr LFSR, dwa tryby),
//! DMC (odtwarzanie próbek 1-bitowych delta z pamięci procesora), licznik
//! ramek (tryb 4- i 5-krokowy, przerwanie IRQ) i nieliniowy mikser.
//! Taktowany cyklami procesora NES (1 789 773 Hz).

/// Pojemność bufora próbek.
pub const RING: usize = 8192;
pub const CPU_HZ: u32 = 1_789_773;

const LENGTH: [u8; 32] = [
    10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22, 192, 24, 72, 26, 16, 28,
    32, 30,
];
const DUTY: [[u8; 8]; 4] =
    [[0, 1, 0, 0, 0, 0, 0, 0], [0, 1, 1, 0, 0, 0, 0, 0], [0, 1, 1, 1, 1, 0, 0, 0], [1, 0, 0, 1, 1, 1, 1, 1]];
const TRIANGLE: [u8; 32] =
    [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const NOISE_PERIOD: [u16; 16] = [4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068];
const DMC_RATE: [u16; 16] = [428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54];

/// Kroki licznika ramek (w cyklach procesora od zapisu $4017).
const STEP4: [u32; 4] = [7457, 14913, 22371, 29829];
const STEP5: [u32; 5] = [7457, 14913, 22371, 29829, 37281];
const PERIOD4: u32 = 29830;
const PERIOD5: u32 = 37282;

#[derive(Clone, Copy, Default)]
struct Envelope {
    start: bool,
    divider: u8,
    decay: u8,
    loop_: bool,
    constant: bool,
    volume: u8,
}

impl Envelope {
    fn clock(&mut self) {
        if self.start {
            self.start = false;
            self.decay = 15;
            self.divider = self.volume;
        } else if self.divider == 0 {
            self.divider = self.volume;
            if self.decay > 0 {
                self.decay -= 1;
            } else if self.loop_ {
                self.decay = 15;
            }
        } else {
            self.divider -= 1;
        }
    }
    fn output(&self) -> u8 {
        if self.constant {
            self.volume
        } else {
            self.decay
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Pulse {
    one: bool,
    enabled: bool,
    duty: u8,
    step: u8,
    period: u16,
    timer: u16,
    length: u8,
    halt: bool,
    env: Envelope,
    sweep_en: bool,
    sweep_period: u8,
    sweep_neg: bool,
    sweep_shift: u8,
    sweep_div: u8,
    sweep_reload: bool,
}

impl Pulse {
    fn write(&mut self, reg: u8, val: u8) {
        match reg {
            0 => {
                self.duty = val >> 6;
                self.halt = val & 0x20 != 0;
                self.env.loop_ = self.halt;
                self.env.constant = val & 0x10 != 0;
                self.env.volume = val & 15;
            }
            1 => {
                self.sweep_en = val & 0x80 != 0;
                self.sweep_period = (val >> 4) & 7;
                self.sweep_neg = val & 8 != 0;
                self.sweep_shift = val & 7;
                self.sweep_reload = true;
            }
            2 => self.period = (self.period & 0x700) | val as u16,
            _ => {
                self.period = (self.period & 0xFF) | ((val as u16 & 7) << 8);
                if self.enabled {
                    self.length = LENGTH[(val >> 3) as usize];
                }
                self.step = 0;
                self.env.start = true;
            }
        }
    }
    fn target(&self) -> u16 {
        let delta = self.period >> self.sweep_shift;
        if self.sweep_neg {
            let d = if self.one { delta + 1 } else { delta };
            self.period.saturating_sub(d)
        } else {
            self.period + delta
        }
    }
    fn muted(&self) -> bool {
        self.period < 8 || (!self.sweep_neg && self.target() > 0x7FF)
    }
    fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.period;
            self.step = (self.step + 1) & 7;
        } else {
            self.timer -= 1;
        }
    }
    fn clock_length(&mut self) {
        if !self.halt && self.length > 0 {
            self.length -= 1;
        }
    }
    fn clock_sweep(&mut self) {
        if self.sweep_div == 0 && self.sweep_en && self.sweep_shift > 0 && !self.muted() {
            self.period = self.target();
        }
        if self.sweep_div == 0 || self.sweep_reload {
            self.sweep_div = self.sweep_period;
            self.sweep_reload = false;
        } else {
            self.sweep_div -= 1;
        }
    }
    fn output(&self) -> u8 {
        if !self.enabled || self.length == 0 || self.muted() || DUTY[self.duty as usize][self.step as usize] == 0 {
            0
        } else {
            self.env.output()
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Triangle {
    enabled: bool,
    period: u16,
    timer: u16,
    step: u8,
    length: u8,
    control: bool,
    linear_reload: u8,
    linear: u8,
    reload_flag: bool,
}

impl Triangle {
    fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.period;
            if self.length > 0 && self.linear > 0 {
                self.step = (self.step + 1) & 31;
            }
        } else {
            self.timer -= 1;
        }
    }
    fn clock_linear(&mut self) {
        if self.reload_flag {
            self.linear = self.linear_reload;
        } else if self.linear > 0 {
            self.linear -= 1;
        }
        if !self.control {
            self.reload_flag = false;
        }
    }
    fn clock_length(&mut self) {
        if !self.control && self.length > 0 {
            self.length -= 1;
        }
    }
    fn output(&self) -> u8 {
        TRIANGLE[self.step as usize]
    }
}

#[derive(Clone, Copy, Default)]
struct Noise {
    enabled: bool,
    mode: bool,
    period: u16,
    timer: u16,
    lfsr: u16,
    length: u8,
    halt: bool,
    env: Envelope,
}

impl Noise {
    /// Taktowany co cykl procesora; tablica okresów jest w cyklach procesora.
    fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.period - 1;
            let bit = if self.mode { 6 } else { 1 };
            let fb = (self.lfsr ^ (self.lfsr >> bit)) & 1;
            self.lfsr = (self.lfsr >> 1) | (fb << 14);
        } else {
            self.timer -= 1;
        }
    }
    fn clock_length(&mut self) {
        if !self.halt && self.length > 0 {
            self.length -= 1;
        }
    }
    fn output(&self) -> u8 {
        if !self.enabled || self.length == 0 || self.lfsr & 1 != 0 {
            0
        } else {
            self.env.output()
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Dmc {
    enabled: bool,
    irq_en: bool,
    loop_: bool,
    rate: u16,
    timer: u16,
    level: u8,
    sample_addr: u16,
    sample_len: u16,
    addr: u16,
    remaining: u16,
    buffer: Option<u8>,
    shift: u8,
    bits: u8,
    silence: bool,
    irq: bool,
}

pub struct Apu {
    p1: Pulse,
    p2: Pulse,
    tri: Triangle,
    noise: Noise,
    dmc: Dmc,
    five_step: bool,
    irq_inhibit: bool,
    frame_irq: bool,
    frame_cycle: u32,
    odd: bool,
    /// Cykle zatrzymania procesora przez pobrania DMC (odbiera karta).
    pub stall: u32,
    // próbkowanie
    sample_rate: u32,
    acc: f32,
    acc_n: u32,
    frac: u32,
    hp_prev_in: f32,
    hp_prev_out: f32,
    ring: [i16; RING],
    head: usize,
    len: usize,
    /// Suma kontrolna wszystkich wartości wyjścia (do porównań).
    pub checksum: u64,
    pulse_table: [f32; 31],
    tnd_table: [f32; 203],
}

impl Default for Apu {
    fn default() -> Self {
        Self::new()
    }
}

impl Apu {
    pub fn new() -> Self {
        let mut pulse_table = [0f32; 31];
        for (i, v) in pulse_table.iter_mut().enumerate().skip(1) {
            *v = 95.52 / (8128.0 / i as f32 + 100.0);
        }
        let mut tnd_table = [0f32; 203];
        for (i, v) in tnd_table.iter_mut().enumerate().skip(1) {
            *v = 163.67 / (24329.0 / i as f32 + 100.0);
        }
        let mut a = Apu {
            p1: Pulse { one: true, ..Pulse::default() },
            p2: Pulse::default(),
            tri: Triangle::default(),
            noise: Noise { lfsr: 1, period: NOISE_PERIOD[0], ..Noise::default() },
            dmc: Dmc { rate: DMC_RATE[0], silence: true, bits: 8, ..Dmc::default() },
            five_step: false,
            irq_inhibit: false,
            frame_irq: false,
            frame_cycle: 0,
            odd: false,
            stall: 0,
            sample_rate: 0,
            acc: 0.0,
            acc_n: 0,
            frac: 0,
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            ring: [0; RING],
            head: 0,
            len: 0,
            checksum: 0,
            pulse_table,
            tnd_table,
        };
        a.power_on();
        a
    }

    pub fn power_on(&mut self) {
        let rate = self.sample_rate;
        let (pt, tt) = (self.pulse_table, self.tnd_table);
        *self = Apu {
            p1: Pulse { one: true, ..Pulse::default() },
            p2: Pulse::default(),
            tri: Triangle::default(),
            noise: Noise { lfsr: 1, period: NOISE_PERIOD[0], ..Noise::default() },
            dmc: Dmc { rate: DMC_RATE[0], silence: true, bits: 8, ..Dmc::default() },
            five_step: false,
            irq_inhibit: false,
            frame_irq: false,
            frame_cycle: 0,
            odd: false,
            stall: 0,
            sample_rate: rate,
            acc: 0.0,
            acc_n: 0,
            frac: 0,
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            ring: [0; RING],
            head: 0,
            len: 0,
            checksum: 0,
            pulse_table: pt,
            tnd_table: tt,
        };
    }

    /// Częstotliwość próbkowania wyjścia (0 = bez próbek).
    pub fn set_sample_rate(&mut self, rate: u32) {
        self.sample_rate = rate;
    }

    pub fn irq(&self) -> bool {
        self.frame_irq || self.dmc.irq
    }

    /// Najbliższy cykl (względem teraz), w którym może pojawić się IRQ; `None` = nigdy.
    /// Przybliżenie od dołu.
    pub fn cycles_to_irq(&self) -> Option<u32> {
        if self.irq() {
            return Some(0);
        }
        let mut best: Option<u32> = None;
        if self.dmc.irq_en && !self.dmc.loop_ && self.dmc.remaining > 0 {
            // ostatni bajt próbki zostanie pobrany najwcześniej po (pozostałe-1)
            // kolejnych pobraniach, co 8 bitów po `rate` cykli
            best = Some((self.dmc.remaining as u32 - 1) * 8 * self.dmc.rate as u32);
        }
        if !self.five_step && !self.irq_inhibit {
            let f = (STEP4[3] - 1).saturating_sub(self.frame_cycle);
            best = Some(best.map_or(f, |b| b.min(f)));
        }
        best
    }

    pub fn read_status(&mut self) -> u8 {
        let mut r = 0;
        if self.p1.length > 0 {
            r |= 1;
        }
        if self.p2.length > 0 {
            r |= 2;
        }
        if self.tri.length > 0 {
            r |= 4;
        }
        if self.noise.length > 0 {
            r |= 8;
        }
        if self.dmc.remaining > 0 {
            r |= 0x10;
        }
        if self.frame_irq {
            r |= 0x40;
        }
        if self.dmc.irq {
            r |= 0x80;
        }
        self.frame_irq = false;
        r
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0x4000..=0x4003 => self.p1.write((addr & 3) as u8, val),
            0x4004..=0x4007 => self.p2.write((addr & 3) as u8, val),
            0x4008 => {
                self.tri.control = val & 0x80 != 0;
                self.tri.linear_reload = val & 0x7F;
            }
            0x400A => self.tri.period = (self.tri.period & 0x700) | val as u16,
            0x400B => {
                self.tri.period = (self.tri.period & 0xFF) | ((val as u16 & 7) << 8);
                if self.tri.enabled {
                    self.tri.length = LENGTH[(val >> 3) as usize];
                }
                self.tri.reload_flag = true;
            }
            0x400C => {
                self.noise.halt = val & 0x20 != 0;
                self.noise.env.loop_ = self.noise.halt;
                self.noise.env.constant = val & 0x10 != 0;
                self.noise.env.volume = val & 15;
            }
            0x400E => {
                self.noise.mode = val & 0x80 != 0;
                self.noise.period = NOISE_PERIOD[(val & 15) as usize];
            }
            0x400F => {
                if self.noise.enabled {
                    self.noise.length = LENGTH[(val >> 3) as usize];
                }
                self.noise.env.start = true;
            }
            0x4010 => {
                self.dmc.irq_en = val & 0x80 != 0;
                self.dmc.loop_ = val & 0x40 != 0;
                self.dmc.rate = DMC_RATE[(val & 15) as usize];
                if !self.dmc.irq_en {
                    self.dmc.irq = false;
                }
            }
            0x4011 => self.dmc.level = val & 0x7F,
            0x4012 => self.dmc.sample_addr = 0xC000 | ((val as u16) << 6),
            0x4013 => self.dmc.sample_len = ((val as u16) << 4) | 1,
            0x4015 => {
                self.p1.enabled = val & 1 != 0;
                self.p2.enabled = val & 2 != 0;
                self.tri.enabled = val & 4 != 0;
                self.noise.enabled = val & 8 != 0;
                self.dmc.enabled = val & 16 != 0;
                if !self.p1.enabled {
                    self.p1.length = 0;
                }
                if !self.p2.enabled {
                    self.p2.length = 0;
                }
                if !self.tri.enabled {
                    self.tri.length = 0;
                }
                if !self.noise.enabled {
                    self.noise.length = 0;
                }
                if !self.dmc.enabled {
                    self.dmc.remaining = 0;
                } else if self.dmc.remaining == 0 {
                    self.dmc.addr = self.dmc.sample_addr;
                    self.dmc.remaining = self.dmc.sample_len;
                }
                self.dmc.irq = false;
            }
            0x4017 => {
                self.five_step = val & 0x80 != 0;
                self.irq_inhibit = val & 0x40 != 0;
                if self.irq_inhibit {
                    self.frame_irq = false;
                }
                self.frame_cycle = 0;
                if self.five_step {
                    self.quarter();
                    self.half();
                }
            }
            _ => {}
        }
    }

    fn quarter(&mut self) {
        self.p1.env.clock();
        self.p2.env.clock();
        self.noise.env.clock();
        self.tri.clock_linear();
    }

    fn half(&mut self) {
        self.p1.clock_length();
        self.p2.clock_length();
        self.tri.clock_length();
        self.noise.clock_length();
        self.p1.clock_sweep();
        self.p2.clock_sweep();
    }

    fn clock_frame(&mut self) {
        self.frame_cycle += 1;
        let c = self.frame_cycle;
        if self.five_step {
            if c == STEP5[0] || c == STEP5[2] {
                self.quarter();
            } else if c == STEP5[1] || c == STEP5[4] {
                self.quarter();
                self.half();
            }
            if c >= PERIOD5 {
                self.frame_cycle = 0;
            }
        } else {
            if c == STEP4[0] || c == STEP4[2] {
                self.quarter();
            } else if c == STEP4[1] || c == STEP4[3] {
                self.quarter();
                self.half();
            }
            if (STEP4[3] - 1..=PERIOD4).contains(&c) && !self.irq_inhibit {
                self.frame_irq = true;
            }
            if c >= PERIOD4 {
                self.frame_cycle = 0;
            }
        }
    }

    fn clock_dmc<M: Fn(u16) -> u8>(&mut self, mem: &M) {
        if self.dmc.buffer.is_none() && self.dmc.remaining > 0 {
            self.dmc.buffer = Some(mem(self.dmc.addr));
            self.stall += 4;
            self.dmc.addr = if self.dmc.addr == 0xFFFF { 0x8000 } else { self.dmc.addr + 1 };
            self.dmc.remaining -= 1;
            if self.dmc.remaining == 0 {
                if self.dmc.loop_ {
                    self.dmc.addr = self.dmc.sample_addr;
                    self.dmc.remaining = self.dmc.sample_len;
                } else if self.dmc.irq_en {
                    self.dmc.irq = true;
                }
            }
        }
        if self.dmc.timer == 0 {
            self.dmc.timer = self.dmc.rate - 1;
            if !self.dmc.silence {
                if self.dmc.shift & 1 != 0 {
                    if self.dmc.level <= 125 {
                        self.dmc.level += 2;
                    }
                } else if self.dmc.level >= 2 {
                    self.dmc.level -= 2;
                }
            }
            self.dmc.shift >>= 1;
            self.dmc.bits -= 1;
            if self.dmc.bits == 0 {
                self.dmc.bits = 8;
                match self.dmc.buffer.take() {
                    Some(b) => {
                        self.dmc.silence = false;
                        self.dmc.shift = b;
                    }
                    None => self.dmc.silence = true,
                }
            }
        } else {
            self.dmc.timer -= 1;
        }
    }

    /// Jeden cykl procesora NES. `mem` czyta bajt pamięci procesora (dla DMC).
    #[inline]
    pub fn tick<M: Fn(u16) -> u8>(&mut self, mem: &M) {
        self.clock_frame();
        self.tri.clock_timer();
        self.noise.clock_timer();
        self.odd = !self.odd;
        if self.odd {
            self.p1.clock_timer();
            self.p2.clock_timer();
        }
        if self.dmc.enabled || self.dmc.remaining > 0 || !self.dmc.silence {
            self.clock_dmc(mem);
        } else if self.dmc.timer > 0 {
            self.dmc.timer -= 1;
        }
        if self.sample_rate != 0 {
            self.mix();
        }
    }

    /// Wyjście kanałów (do porównań): p1, p2, trójkąt, szum, DMC.
    pub fn outputs(&self) -> [u8; 5] {
        [self.p1.output(), self.p2.output(), self.tri.output(), self.noise.output(), self.dmc.level]
    }

    fn mix(&mut self) {
        let p = self.p1.output() as usize + self.p2.output() as usize;
        let tnd = 3 * self.tri.output() as usize + 2 * self.noise.output() as usize + self.dmc.level as usize;
        let out = self.pulse_table[p] + self.tnd_table[tnd];
        self.acc += out;
        self.acc_n += 1;
        self.frac += self.sample_rate;
        if self.frac >= CPU_HZ {
            self.frac -= CPU_HZ;
            let s = self.acc / self.acc_n as f32;
            self.acc = 0.0;
            self.acc_n = 0;
            // filtr górnoprzepustowy (ok. 90 Hz) usuwa składową stałą
            let y = 0.996 * (self.hp_prev_out + s - self.hp_prev_in);
            self.hp_prev_in = s;
            self.hp_prev_out = y;
            let v = (y * 40000.0).clamp(-32767.0, 32767.0) as i16;
            self.checksum = self.checksum.wrapping_mul(31).wrapping_add(v as u16 as u64);
            if self.len < RING {
                self.ring[(self.head + self.len) % RING] = v;
                self.len += 1;
            }
        }
    }

    /// Odbiera gotowe próbki; zwraca ich liczbę.
    pub fn read_samples(&mut self, out: &mut [i16]) -> usize {
        let n = self.len.min(out.len());
        for o in out.iter_mut().take(n) {
            *o = self.ring[self.head];
            self.head = (self.head + 1) % RING;
        }
        self.len -= n;
        n
    }
}
