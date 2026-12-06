//! Port szeregowy AUX (np. sterowanie radiem przez CAT). Rejestry względem $FF54:
//!
//! | off | R                                                        | W                       |
//! |-----|----------------------------------------------------------|-------------------------|
//! | 0   | status: b0 = bajt czeka, b1 = można wysyłać, b7 = port podłączony | 1 = wyczyść odebrane |
//! | 1   | odebrany bajt (odczyt zdejmuje go z kolejki)             | bajt do wysłania        |
//! | 2   | prędkość w jednostkach 1200 b/s (4 = 4800, 8 = 9600, 32 = 38400) | = |
//!
//! Połączenie (port szeregowy komputera, Bluetooth, TCP, UART mikrokontrolera)
//! dostarcza platforma przez [`AuxLink`]. Bez połączenia status ma b7 = 0,
//! a wysyłane bajty przepadają.

/// Połączenie szeregowe dostarczane przez platformę.
pub trait AuxLink {
    /// Odbiera bajt, jeśli czeka (nie blokuje).
    fn read(&mut self) -> Option<u8>;
    /// Wysyła bajt.
    fn write(&mut self, byte: u8);
    /// Zmiana prędkości (b/s); łącza bez prędkości (TCP, Bluetooth) ją pomijają.
    fn set_baud(&mut self, _baud: u32) {}
}

const BUF: usize = 64;

pub struct AuxPort<'a> {
    link: Option<&'a mut dyn AuxLink>,
    rx: [u8; BUF],
    head: usize,
    len: usize,
    speed: u8,
}

impl Default for AuxPort<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> AuxPort<'a> {
    pub fn new() -> Self {
        AuxPort { link: None, rx: [0; BUF], head: 0, len: 0, speed: 8 }
    }

    pub fn attach(&mut self, link: &'a mut dyn AuxLink) {
        link.set_baud(self.speed as u32 * 1200);
        self.link = Some(link);
    }

    pub fn reset(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    /// Przenosi czekające bajty z połączenia do kolejki.
    pub fn poll(&mut self) {
        if let Some(l) = self.link.as_deref_mut() {
            while self.len < BUF {
                match l.read() {
                    Some(b) => {
                        self.rx[(self.head + self.len) % BUF] = b;
                        self.len += 1;
                    }
                    None => break,
                }
            }
        }
    }

    pub fn read(&mut self, reg: u8) -> u8 {
        match reg {
            0 => {
                if self.len == 0 {
                    self.poll();
                }
                (self.len > 0) as u8 | 2 | (self.link.is_some() as u8) << 7
            }
            1 => {
                if self.len == 0 {
                    self.poll();
                }
                if self.len == 0 {
                    return 0;
                }
                let b = self.rx[self.head];
                self.head = (self.head + 1) % BUF;
                self.len -= 1;
                b
            }
            2 => self.speed,
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, reg: u8, val: u8) {
        match reg {
            0 if val == 1 => {
                self.poll();
                self.reset();
            }
            1 => {
                if let Some(l) = self.link.as_deref_mut() {
                    l.write(val)
                }
            }
            2 => {
                self.speed = val.max(1);
                if let Some(l) = self.link.as_deref_mut() {
                    l.set_baud(val.max(1) as u32 * 1200)
                }
            }
            _ => {}
        }
    }
}
