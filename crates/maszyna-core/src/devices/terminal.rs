//! Port terminala (styl ACIA). Rejestry względem $FF10:
//!
//! | off | R                                   | W                     |
//! |-----|-------------------------------------|-----------------------|
//! | 0   | status: b0 RX gotowy, b1 TX wolny, b7 IRQ | –               |
//! | 1   | odebrany znak                       | znak do wysłania      |
//! | 2   | sterowanie                          | b0 = IRQ przy odbiorze |

use super::Terminal;

pub struct TerminalPort<T: Terminal> {
    pub host: T,
    rx: Option<u8>,
    ctrl: u8,
}

impl<T: Terminal> TerminalPort<T> {
    pub fn new(host: T) -> Self {
        TerminalPort { host, rx: None, ctrl: 0 }
    }

    pub fn reset(&mut self) {
        self.ctrl = 0;
    }

    /// Wypełnia zatrzask odbiornika, jeśli jest pusty.
    pub fn poll(&mut self) {
        if self.rx.is_none() {
            self.rx = self.host.poll();
        }
    }

    pub fn irq(&self) -> bool {
        self.ctrl & 1 != 0 && self.rx.is_some()
    }

    pub fn read(&mut self, reg: u8) -> u8 {
        match reg {
            0 => {
                self.poll();
                let mut s = 0x02;
                if self.rx.is_some() {
                    s |= 0x01;
                }
                if self.irq() {
                    s |= 0x80;
                }
                s
            }
            1 => {
                self.poll();
                self.rx.take().unwrap_or(0)
            }
            2 => self.ctrl,
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, reg: u8, val: u8) {
        match reg {
            1 => self.host.put(val),
            2 => self.ctrl = val,
            _ => {}
        }
    }
}
