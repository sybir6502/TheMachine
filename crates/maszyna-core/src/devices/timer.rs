//! Zegar systemowy 50 Hz (liczony w cyklach emulowanego CPU). Rejestry względem $FF30:
//!
//! | off | R                                              | W              |
//! |-----|------------------------------------------------|----------------|
//! | 0   | b7 = tyknięcie oczekuje (odczyt kasuje), b0 = IRQ włączone | b0 = IRQ włącz |
//! | 1   | licznik tyknięć (mod 256)                       | –              |

pub const TICK_HZ: u32 = 50;

pub struct Timer {
    period: u32,
    acc: u32,
    pending: bool,
    enabled: bool,
    count: u8,
}

impl Timer {
    pub fn new(clock_hz: u32) -> Self {
        Timer { period: (clock_hz / TICK_HZ).max(1), acc: 0, pending: false, enabled: false, count: 0 }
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
        }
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
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, reg: u8, val: u8) {
        if reg == 0 {
            self.enabled = val & 1 != 0;
        }
    }
}
