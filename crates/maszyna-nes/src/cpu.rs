//! Wzorcowy interpreter procesora 6502 (2A03, bez trybu dziesiętnego).
//!
//! Liczy cykle dokładnie (z karami za przekroczenie strony i skoki warunkowe)
//! i przestrzega tego samego protokołu czasu co przetłumaczony kod: dostęp do
//! rejestrów urządzeń następuje w ostatnim cyklu rozkazu, a przerwania są
//! sprawdzane po każdym rozkazie.

use crate::opcodes::{decode, Mnem, Mode};

pub const N: u8 = 0x80;
pub const V: u8 = 0x40;
pub const U: u8 = 0x20;
pub const B: u8 = 0x10;
pub const D: u8 = 0x08;
pub const I: u8 = 0x04;
pub const Z: u8 = 0x02;
pub const C: u8 = 0x01;

/// Szyna widziana przez procesor.
pub trait CpuBus {
    /// Odczyt pamięci (RAM, ROM) – bez efektów ubocznych czasu.
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, val: u8);
    /// Czy adres to rejestr urządzenia (dostęp wymaga zgodności czasu)?
    fn is_io(&self, addr: u16) -> bool;
    /// Posuwa czas o `n` cykli.
    fn advance(&mut self, n: u32);
    /// Koniec rozkazu: b7 = NMI, b6 = IRQ do przyjęcia.
    fn poll(&mut self) -> u8;
    /// Zmiana znacznika I (dla karty).
    fn set_i(&mut self, _i: bool) {}
    /// Wykonanie rozkazu spod adresu (śledzenie pokrycia kodu).
    fn on_exec(&mut self, _pc: u16) {}
    /// Skok o celu znanym dopiero w czasie działania (RTS, RTI, JMP (ind)).
    fn on_dynamic(&mut self, _from: u16, _to: u16) {}
    /// Przyjęcie NMI (przed odłożeniem stanu na stos).
    fn on_nmi(&mut self, _r: &Regs) {}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Regs {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub p: u8,
    pub pc: u16,
}

pub struct Cpu {
    pub r: Regs,
    /// Cykle rozkazu zgłoszone już szynie.
    done: u32,
    /// Łączna liczba cykli rozkazu.
    total: u32,
    pub halted: Option<(u16, u8)>,
    pub instructions: u64,
    /// Tryb dziesiętny (znacznik D) działa jak w NMOS 6502 (Atari); w 2A03 (NES) go nie ma.
    pub decimal: bool,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    pub fn new() -> Self {
        Cpu { r: Regs { a: 0, x: 0, y: 0, s: 0xFD, p: U | I, pc: 0 }, done: 0, total: 0, halted: None, instructions: 0, decimal: false }
    }

    /// Reset: PC z wektora $FFFC (sekwencja trwa 7 cykli).
    pub fn reset<Bs: CpuBus>(&mut self, bus: &mut Bs) {
        self.r.s = 0xFD;
        self.r.p = U | I;
        bus.set_i(true);
        self.r.pc = u16::from_le_bytes([bus.read(0xFFFC), bus.read(0xFFFD)]);
        bus.advance(7);
    }

    fn rd<Bs: CpuBus>(&mut self, bus: &mut Bs, addr: u16) -> u8 {
        if bus.is_io(addr) {
            self.sync_io(bus);
        }
        bus.read(addr)
    }

    fn wr<Bs: CpuBus>(&mut self, bus: &mut Bs, addr: u16, val: u8) {
        if bus.is_io(addr) {
            self.sync_io(bus);
        }
        bus.write(addr, val);
    }

    /// Przed dostępem do urządzenia: czas do początku ostatniego cyklu rozkazu.
    fn sync_io<Bs: CpuBus>(&mut self, bus: &mut Bs) {
        let target = self.total - 1;
        if target > self.done {
            bus.advance(target - self.done);
            self.done = target;
        }
    }

    fn push<Bs: CpuBus>(&mut self, bus: &mut Bs, v: u8) {
        bus.write(0x0100 | self.r.s as u16, v);
        self.r.s = self.r.s.wrapping_sub(1);
    }

    fn pull<Bs: CpuBus>(&mut self, bus: &mut Bs) -> u8 {
        self.r.s = self.r.s.wrapping_add(1);
        bus.read(0x0100 | self.r.s as u16)
    }

    fn set_nz(&mut self, v: u8) {
        self.r.p &= !(N | Z);
        if v == 0 {
            self.r.p |= Z;
        }
        self.r.p |= v & N;
    }

    fn flag(&mut self, f: u8, on: bool) {
        if on {
            self.r.p |= f;
        } else {
            self.r.p &= !f;
        }
    }

    /// Wejście w przerwanie (NMI, IRQ) – 7 cykli.
    pub fn interrupt<Bs: CpuBus>(&mut self, bus: &mut Bs, vector: u16) {
        let pc = self.r.pc;
        self.push(bus, (pc >> 8) as u8);
        self.push(bus, pc as u8);
        let p = (self.r.p | U) & !B;
        self.push(bus, p);
        self.r.p |= I;
        bus.set_i(true);
        self.r.pc = u16::from_le_bytes([bus.read(vector), bus.read(vector + 1)]);
        bus.advance(7);
    }

    fn adc(&mut self, m: u8) {
        let a = self.r.a as u16;
        let s = a + m as u16 + (self.r.p & C) as u16;
        let r = s as u8;
        self.flag(C, s > 0xFF);
        self.flag(V, (!(self.r.a ^ m) & (self.r.a ^ r) & 0x80) != 0);
        self.r.a = r;
        self.set_nz(r);
    }

    /// ADC w trybie dziesiętnym (NMOS 6502: N i V z wyniku pośredniego, Z z binarnego).
    fn adc_dec(&mut self, m: u8) {
        let a = self.r.a;
        let c = (self.r.p & C) as u16;
        let mut al = (a & 0x0F) as u16 + (m & 0x0F) as u16 + c;
        if al > 9 {
            al = ((al + 6) & 0x0F) + 0x10;
        }
        let mut s = (a & 0xF0) as u16 + (m & 0xF0) as u16 + al;
        self.flag(Z, (a as u16 + m as u16 + c) as u8 == 0);
        self.flag(N, s & 0x80 != 0);
        self.flag(V, (!(a ^ m) & (a ^ s as u8) & 0x80) != 0);
        if s >= 0xA0 {
            s += 0x60;
        }
        self.flag(C, s >= 0x100);
        self.r.a = s as u8;
    }

    /// SBC w trybie dziesiętnym (NMOS 6502: znaczniki jak w trybie binarnym).
    fn sbc_dec(&mut self, m: u8) {
        let a = self.r.a;
        let borrow = 1 - (self.r.p & C) as i16;
        let mut al = (a & 0x0F) as i16 - (m & 0x0F) as i16 - borrow;
        if al < 0 {
            al = ((al - 6) & 0x0F) - 0x10;
        }
        let mut r = (a & 0xF0) as i16 - (m & 0xF0) as i16 + al;
        if r < 0 {
            r -= 0x60;
        }
        self.adc(!m); // znaczniki
        self.r.a = r as u8;
    }

    fn cmp(&mut self, reg: u8, m: u8) {
        let r = reg.wrapping_sub(m);
        self.flag(C, reg >= m);
        self.set_nz(r);
    }

    fn asl(&mut self, v: u8) -> u8 {
        self.flag(C, v & 0x80 != 0);
        let r = v << 1;
        self.set_nz(r);
        r
    }
    fn lsr(&mut self, v: u8) -> u8 {
        self.flag(C, v & 1 != 0);
        let r = v >> 1;
        self.set_nz(r);
        r
    }
    fn rol(&mut self, v: u8) -> u8 {
        let c = self.r.p & C;
        self.flag(C, v & 0x80 != 0);
        let r = (v << 1) | c;
        self.set_nz(r);
        r
    }
    fn ror(&mut self, v: u8) -> u8 {
        let c = self.r.p & C;
        self.flag(C, v & 1 != 0);
        let r = (v >> 1) | (c << 7);
        self.set_nz(r);
        r
    }

    /// Jeden rozkaz wraz z ewentualnym przyjęciem przerwania po nim.
    pub fn step<Bs: CpuBus>(&mut self, bus: &mut Bs) {
        if self.halted.is_some() {
            bus.advance(1);
            return;
        }
        let pc = self.r.pc;
        bus.on_exec(pc);
        let opcode = bus.read(pc);
        let op = decode(opcode);
        let b1 = bus.read(pc.wrapping_add(1));
        let b2 = bus.read(pc.wrapping_add(2));
        let w = u16::from_le_bytes([b1, b2]);
        self.r.pc = pc.wrapping_add(op.mode.len());
        self.done = 0;
        self.total = op.cycles as u32;
        self.instructions += 1;

        // adres efektywny i kara za stronę
        let mut ea: u16 = 0;
        match op.mode {
            Mode::Imp | Mode::Acc | Mode::Imm | Mode::Rel => {}
            Mode::Zp => ea = b1 as u16,
            Mode::Zpx => ea = b1.wrapping_add(self.r.x) as u16,
            Mode::Zpy => ea = b1.wrapping_add(self.r.y) as u16,
            Mode::Abs => ea = w,
            Mode::Abx | Mode::Aby => {
                let i = if op.mode == Mode::Abx { self.r.x } else { self.r.y };
                ea = w.wrapping_add(i as u16);
                if op.page && (ea & 0xFF00) != (w & 0xFF00) {
                    self.total += 1;
                }
            }
            Mode::Ind => {
                let lo = bus.read(w);
                let hi = bus.read((w & 0xFF00) | (w.wrapping_add(1) & 0x00FF));
                ea = u16::from_le_bytes([lo, hi]);
            }
            Mode::Izx => {
                let z = b1.wrapping_add(self.r.x);
                ea = u16::from_le_bytes([bus.read(z as u16), bus.read(z.wrapping_add(1) as u16)]);
            }
            Mode::Izy => {
                let base = u16::from_le_bytes([bus.read(b1 as u16), bus.read(b1.wrapping_add(1) as u16)]);
                ea = base.wrapping_add(self.r.y as u16);
                if op.page && (ea & 0xFF00) != (base & 0xFF00) {
                    self.total += 1;
                }
            }
        }

        macro_rules! operand {
            () => {
                if op.mode == Mode::Imm {
                    b1
                } else {
                    self.rd(bus, ea)
                }
            };
        }
        macro_rules! rmw {
            ($f:expr) => {{
                if op.mode == Mode::Acc {
                    let a = self.r.a;
                    let r = $f(self, a);
                    self.r.a = r;
                } else {
                    let v = self.rd(bus, ea);
                    let r = $f(self, v);
                    self.wr(bus, ea, r);
                }
            }};
        }

        use Mnem::*;
        match op.mnem {
            Lda => {
                let v = operand!();
                self.r.a = v;
                self.set_nz(v);
            }
            Ldx => {
                let v = operand!();
                self.r.x = v;
                self.set_nz(v);
            }
            Ldy => {
                let v = operand!();
                self.r.y = v;
                self.set_nz(v);
            }
            Sta => {
                let a = self.r.a;
                self.wr(bus, ea, a)
            }
            Stx => {
                let x = self.r.x;
                self.wr(bus, ea, x)
            }
            Sty => {
                let y = self.r.y;
                self.wr(bus, ea, y)
            }
            Adc => {
                let m = operand!();
                if self.decimal && self.r.p & D != 0 {
                    self.adc_dec(m)
                } else {
                    self.adc(m)
                }
            }
            Sbc => {
                let m = operand!();
                if self.decimal && self.r.p & D != 0 {
                    self.sbc_dec(m)
                } else {
                    self.adc(!m)
                }
            }
            And => {
                let m = operand!();
                self.r.a &= m;
                let a = self.r.a;
                self.set_nz(a);
            }
            Ora => {
                let m = operand!();
                self.r.a |= m;
                let a = self.r.a;
                self.set_nz(a);
            }
            Eor => {
                let m = operand!();
                self.r.a ^= m;
                let a = self.r.a;
                self.set_nz(a);
            }
            Cmp => {
                let m = operand!();
                let a = self.r.a;
                self.cmp(a, m);
            }
            Cpx => {
                let m = operand!();
                let x = self.r.x;
                self.cmp(x, m);
            }
            Cpy => {
                let m = operand!();
                let y = self.r.y;
                self.cmp(y, m);
            }
            Bit => {
                let m = operand!();
                self.flag(Z, self.r.a & m == 0);
                self.r.p = (self.r.p & !(N | V)) | (m & (N | V));
            }
            Asl => rmw!(|c: &mut Self, v| c.asl(v)),
            Lsr => rmw!(|c: &mut Self, v| c.lsr(v)),
            Rol => rmw!(|c: &mut Self, v| c.rol(v)),
            Ror => rmw!(|c: &mut Self, v| c.ror(v)),
            Inc => rmw!(|c: &mut Self, v: u8| {
                let r = v.wrapping_add(1);
                c.set_nz(r);
                r
            }),
            Dec => rmw!(|c: &mut Self, v: u8| {
                let r = v.wrapping_sub(1);
                c.set_nz(r);
                r
            }),
            Inx => {
                self.r.x = self.r.x.wrapping_add(1);
                let x = self.r.x;
                self.set_nz(x);
            }
            Iny => {
                self.r.y = self.r.y.wrapping_add(1);
                let y = self.r.y;
                self.set_nz(y);
            }
            Dex => {
                self.r.x = self.r.x.wrapping_sub(1);
                let x = self.r.x;
                self.set_nz(x);
            }
            Dey => {
                self.r.y = self.r.y.wrapping_sub(1);
                let y = self.r.y;
                self.set_nz(y);
            }
            Tax => {
                self.r.x = self.r.a;
                let v = self.r.x;
                self.set_nz(v);
            }
            Tay => {
                self.r.y = self.r.a;
                let v = self.r.y;
                self.set_nz(v);
            }
            Txa => {
                self.r.a = self.r.x;
                let v = self.r.a;
                self.set_nz(v);
            }
            Tya => {
                self.r.a = self.r.y;
                let v = self.r.a;
                self.set_nz(v);
            }
            Tsx => {
                self.r.x = self.r.s;
                let v = self.r.x;
                self.set_nz(v);
            }
            Txs => self.r.s = self.r.x,
            Pha => {
                let a = self.r.a;
                self.push(bus, a)
            }
            Php => {
                let p = self.r.p | B | U;
                self.push(bus, p)
            }
            Pla => {
                let v = self.pull(bus);
                self.r.a = v;
                self.set_nz(v);
            }
            Plp => {
                let v = self.pull(bus);
                self.r.p = (v & !B) | U;
                bus.set_i(self.r.p & I != 0);
            }
            Clc => self.r.p &= !C,
            Sec => self.r.p |= C,
            Cli => {
                self.r.p &= !I;
                bus.set_i(false);
            }
            Sei => {
                self.r.p |= I;
                bus.set_i(true);
            }
            Cld => self.r.p &= !D,
            Sed => self.r.p |= D,
            Clv => self.r.p &= !V,
            Nop => {
                if !matches!(op.mode, Mode::Imp | Mode::Imm) {
                    let _ = self.rd(bus, ea);
                }
            }
            Bpl | Bmi | Bvc | Bvs | Bcc | Bcs | Bne | Beq => {
                let p = self.r.p;
                let take = match op.mnem {
                    Bpl => p & N == 0,
                    Bmi => p & N != 0,
                    Bvc => p & V == 0,
                    Bvs => p & V != 0,
                    Bcc => p & C == 0,
                    Bcs => p & C != 0,
                    Bne => p & Z == 0,
                    _ => p & Z != 0,
                };
                if take {
                    let target = self.r.pc.wrapping_add(b1 as i8 as u16);
                    self.total += 1;
                    if target & 0xFF00 != self.r.pc & 0xFF00 {
                        self.total += 1;
                    }
                    self.r.pc = target;
                }
            }
            Jmp => {
                if op.mode == Mode::Ind {
                    bus.on_dynamic(pc, ea);
                }
                self.r.pc = ea;
            }
            Jsr => {
                let ret = self.r.pc.wrapping_sub(1);
                self.push(bus, (ret >> 8) as u8);
                self.push(bus, ret as u8);
                self.r.pc = w;
            }
            Rts => {
                let lo = self.pull(bus);
                let hi = self.pull(bus);
                let t = u16::from_le_bytes([lo, hi]).wrapping_add(1);
                bus.on_dynamic(pc, t);
                self.r.pc = t;
            }
            Rti => {
                let p = self.pull(bus);
                self.r.p = (p & !B) | U;
                bus.set_i(self.r.p & I != 0);
                let lo = self.pull(bus);
                let hi = self.pull(bus);
                let t = u16::from_le_bytes([lo, hi]);
                bus.on_dynamic(pc, t);
                self.r.pc = t;
            }
            Brk => {
                let ret = pc.wrapping_add(2);
                self.push(bus, (ret >> 8) as u8);
                self.push(bus, ret as u8);
                let p = self.r.p | B | U;
                self.push(bus, p);
                self.r.p |= I;
                bus.set_i(true);
                self.r.pc = u16::from_le_bytes([bus.read(0xFFFE), bus.read(0xFFFF)]);
            }
            // --- nieudokumentowane ---
            Lax => {
                let v = operand!();
                self.r.a = v;
                self.r.x = v;
                self.set_nz(v);
            }
            Sax => {
                let v = self.r.a & self.r.x;
                self.wr(bus, ea, v)
            }
            Dcp => {
                let v = self.rd(bus, ea).wrapping_sub(1);
                self.wr(bus, ea, v);
                let a = self.r.a;
                self.cmp(a, v);
            }
            Isc => {
                let v = self.rd(bus, ea).wrapping_add(1);
                self.wr(bus, ea, v);
                self.adc(!v);
            }
            Slo => {
                let v = self.rd(bus, ea);
                let r = self.asl(v);
                self.wr(bus, ea, r);
                self.r.a |= r;
                let a = self.r.a;
                self.set_nz(a);
            }
            Rla => {
                let v = self.rd(bus, ea);
                let r = self.rol(v);
                self.wr(bus, ea, r);
                self.r.a &= r;
                let a = self.r.a;
                self.set_nz(a);
            }
            Sre => {
                let v = self.rd(bus, ea);
                let r = self.lsr(v);
                self.wr(bus, ea, r);
                self.r.a ^= r;
                let a = self.r.a;
                self.set_nz(a);
            }
            Rra => {
                let v = self.rd(bus, ea);
                let r = self.ror(v);
                self.wr(bus, ea, r);
                self.adc(r);
            }
            Anc => {
                self.r.a &= b1;
                let a = self.r.a;
                self.set_nz(a);
                self.flag(C, a & 0x80 != 0);
            }
            Alr => {
                self.r.a &= b1;
                let a = self.r.a;
                let r = self.lsr(a);
                self.r.a = r;
            }
            Arr => {
                self.r.a &= b1;
                let c = self.r.p & C;
                let r = (self.r.a >> 1) | (c << 7);
                self.r.a = r;
                self.set_nz(r);
                self.flag(C, r & 0x40 != 0);
                self.flag(V, ((r >> 6) ^ (r >> 5)) & 1 != 0);
            }
            Axs => {
                let ax = self.r.a & self.r.x;
                self.flag(C, ax >= b1);
                let r = ax.wrapping_sub(b1);
                self.r.x = r;
                self.set_nz(r);
            }
            Xaa => {
                let r = (self.r.a | 0xEE) & self.r.x & b1;
                self.r.a = r;
                self.set_nz(r);
            }
            Las => {
                let v = operand!() & self.r.s;
                self.r.a = v;
                self.r.x = v;
                self.r.s = v;
                self.set_nz(v);
            }
            Ahx | Shy | Shx | Tas => {
                let hi = ((ea >> 8) as u8).wrapping_add(1);
                let v = match op.mnem {
                    Ahx => self.r.a & self.r.x & hi,
                    Shy => self.r.y & hi,
                    Shx => self.r.x & hi,
                    _ => {
                        self.r.s = self.r.a & self.r.x;
                        self.r.s & hi
                    }
                };
                self.wr(bus, ea, v)
            }
            Kil => {
                self.halted = Some((pc, opcode));
                self.r.pc = pc;
            }
        }

        // reszta cykli rozkazu i sprawdzenie przerwań
        let rest = self.total - self.done;
        bus.advance(rest);
        let irq = bus.poll();
        if irq & 0x80 != 0 {
            bus.on_nmi(&self.r);
            self.interrupt(bus, 0xFFFA);
        } else if irq & 0x40 != 0 && self.r.p & I == 0 {
            self.interrupt(bus, 0xFFFE);
        }
    }
}
