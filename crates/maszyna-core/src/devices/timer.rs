//! Zegar systemowy 50 Hz i zegar czasu rzeczywistego (data i godzina), oba liczone
//! w cyklach emulowanego CPU. Rejestry względem $FF30:
//!
//! | off | R                                              | W              |
//! |-----|------------------------------------------------|----------------|
//! | 0   | b7 = tyknięcie oczekuje (odczyt kasuje), b0 = IRQ włączone | b0 = IRQ włącz |
//! | 1   | licznik tyknięć (mod 256)                       | –              |
//! | 2   | b0 = zegar ustawiony                           | 1 = zatrzaśnij czas w rejestrach 3-10, 2 = ustaw zegar z rejestrów 3-9 |
//! | 3-9 | sekunda, minuta, godzina, dzień, miesiąc, rok (starszy, młodszy bajt) | wartości do ustawienia |
//! | 10  | dzień tygodnia (0 = niedziela)                  | –              |
//!
//! Zegar liczy czas od 2000-01-01 (lata 2000-2135); reset Maszyny go nie zmienia.

pub const TICK_HZ: u32 = 50;

pub struct Timer {
    period: u32,
    acc: u32,
    pending: bool,
    enabled: bool,
    count: u8,
    /// Sekundy od 2000-01-01 00:00:00 i tyknięcia w bieżącej sekundzie.
    secs: u32,
    sub: u8,
    valid: bool,
    regs: [u8; 8],
}

impl Timer {
    pub fn new(clock_hz: u32) -> Self {
        Timer {
            period: (clock_hz / TICK_HZ).max(1),
            acc: 0,
            pending: false,
            enabled: false,
            count: 0,
            secs: 0,
            sub: 0,
            valid: false,
            regs: [0; 8],
        }
    }

    pub fn reset(&mut self) {
        self.acc = 0;
        self.pending = false;
        self.enabled = false;
    }

    pub fn tick(&mut self, cycles: u32) {
        self.acc += cycles;
        while self.acc >= self.period {
            self.acc -= self.period;
            self.pending = true;
            self.count = self.count.wrapping_add(1);
            self.sub += 1;
            if self.sub as u32 >= TICK_HZ {
                self.sub = 0;
                self.secs = self.secs.wrapping_add(1);
            }
        }
    }

    /// Ustawia zegar czasu rzeczywistego (sekundy od 1970-01-01 UTC, jak `time()`).
    pub fn set_unix_time(&mut self, unix: u64) {
        self.secs = unix.saturating_sub(UNIX_2000) as u32;
        self.sub = 0;
        self.valid = true;
    }

    /// Czas zegara w sekundach od 1970-01-01 (None, gdy nie był ustawiony).
    pub fn unix_time(&self) -> Option<u64> {
        self.valid.then_some(self.secs as u64 + UNIX_2000)
    }

    fn latch(&mut self) {
        let days = self.secs / 86400;
        let t = self.secs % 86400;
        let (y, m, d) = civil_from_days(days as i64 + DAYS_1970_2000);
        self.regs = [(t % 60) as u8, (t / 60 % 60) as u8, (t / 3600) as u8, d as u8, m as u8, (y >> 8) as u8, y as u8, ((days + 6) % 7) as u8];
    }

    fn set_from_regs(&mut self) {
        let r = &self.regs;
        let y = (r[5] as i64) << 8 | r[6] as i64;
        let (m, d) = (r[4].clamp(1, 12) as i64, r[3].clamp(1, 31) as i64);
        let days = days_from_civil(y.clamp(2000, 2135), m, d) - DAYS_1970_2000;
        self.secs = (days * 86400 + r[2].min(23) as i64 * 3600 + r[1].min(59) as i64 * 60 + r[0].min(59) as i64) as u32;
        self.sub = 0;
        self.valid = true;
    }

    pub fn irq(&self) -> bool {
        self.enabled && self.pending
    }

    pub fn read(&mut self, reg: u8) -> u8 {
        match reg {
            0 => {
                let v = (self.pending as u8) << 7 | self.enabled as u8;
                self.pending = false;
                v
            }
            1 => self.count,
            2 => self.valid as u8,
            3..=10 => self.regs[reg as usize - 3],
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, reg: u8, val: u8) {
        match reg {
            0 => self.enabled = val & 1 != 0,
            2 if val == 1 => self.latch(),
            2 if val == 2 => self.set_from_regs(),
            3..=9 => self.regs[reg as usize - 3] = val,
            _ => {}
        }
    }
}

const UNIX_2000: u64 = 946_684_800;
const DAYS_1970_2000: i64 = 10_957;

/// Dni od 1970-01-01 -> (rok, miesiąc, dzień) (algorytm H. Hinnanta).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

/// (rok, miesiąc, dzień) -> dni od 1970-01-01.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar() {
        let mut t = Timer::new(50);
        t.set_unix_time(1_796_601_599); // 2026-12-06 23:59:59 UTC, niedziela
        t.write(2, 1);
        assert_eq!([t.read(3), t.read(4), t.read(5), t.read(6), t.read(7), t.read(8), t.read(9), t.read(10)], [59, 59, 23, 6, 12, 0x07, 0xEA, 0]);
        t.tick(50); // 1 s przy taktowaniu 50 Hz
        t.write(2, 1);
        assert_eq!([t.read(3), t.read(5), t.read(6), t.read(7), t.read(10)], [0, 0, 7, 12, 1]);
        for (r, v) in [(3, 30), (4, 15), (5, 12), (6, 29), (7, 2), (8, 0x07), (9, 0xD0)] {
            t.write(r, v);
        }
        t.write(2, 2); // 2000-02-29 12:15:30
        assert_eq!(t.unix_time(), Some(951_826_530));
        t.write(2, 1);
        assert_eq!(t.read(10), 2); // wtorek
    }
}
