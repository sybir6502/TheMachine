//! Emulator procesora zgodnego z listą rozkazów Motorola 6809.
//!
//! Zaimplementowane są wszystkie udokumentowane rozkazy (strony 0, 2 i 3),
//! wszystkie tryby adresowania (w tym pośrednie indeksowe), przerwania
//! NMI/FIRQ/IRQ, SWI/SWI2/SWI3, CWAI oraz SYNC. Liczba cykli odpowiada
//! tabelom z karty katalogowej MC6809 (bez cykli „martwych” magistrali).
//! Nieudokumentowane kody operacji zatrzymują procesor (stan `Halted`),
//! co ułatwia wyszukiwanie błędów w oprogramowaniu Maszyny.

use crate::bus::Bus;

/// Bity rejestru warunków (CC).
pub mod cc {
    pub const C: u8 = 0x01;
    pub const V: u8 = 0x02;
    pub const Z: u8 = 0x04;
    pub const N: u8 = 0x08;
    pub const I: u8 = 0x10;
    pub const H: u8 = 0x20;
    pub const F: u8 = 0x40;
    pub const E: u8 = 0x80;
}

/// Wektory przerwań.
pub mod vec {
    pub const SWI3: u16 = 0xFFF2;
    pub const SWI2: u16 = 0xFFF4;
    pub const FIRQ: u16 = 0xFFF6;
    pub const IRQ: u16 = 0xFFF8;
    pub const SWI: u16 = 0xFFFA;
    pub const NMI: u16 = 0xFFFC;
    pub const RESET: u16 = 0xFFFE;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Registers {
    pub a: u8,
    pub b: u8,
    pub dp: u8,
    pub cc: u8,
    pub x: u16,
    pub y: u16,
    pub u: u16,
    pub s: u16,
    pub pc: u16,
}

impl Registers {
    #[inline]
    pub fn d(&self) -> u16 {
        u16::from_be_bytes([self.a, self.b])
    }
    #[inline]
    pub fn set_d(&mut self, v: u16) {
        let [a, b] = v.to_be_bytes();
        self.a = a;
        self.b = b;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuState {
    Running,
    /// Po CWAI: stan już odłożony na stos, czekamy na przerwanie.
    Cwai,
    /// Po SYNC: czekamy na dowolną linię przerwania.
    Sync,
    /// Napotkano nieprawidłowy kod operacji.
    Halted { pc: u16, opcode: u16 },
}

pub struct Cpu {
    pub r: Registers,
    pub state: CpuState,
    /// Łączna liczba wykonanych cykli.
    pub cycles: u64,
    irq: bool,
    firq: bool,
    nmi_pending: bool,
    nmi_armed: bool,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    pub const fn new() -> Self {
        Cpu {
            r: Registers { a: 0, b: 0, dp: 0, cc: cc::I | cc::F, x: 0, y: 0, u: 0, s: 0, pc: 0 },
            state: CpuState::Running,
            cycles: 0,
            irq: false,
            firq: false,
            nmi_pending: false,
            nmi_armed: false,
        }
    }

    pub fn reset<B: Bus>(&mut self, bus: &mut B) {
        self.r.dp = 0;
        self.r.cc |= cc::I | cc::F;
        self.state = CpuState::Running;
        self.nmi_pending = false;
        self.nmi_armed = false;
        self.r.pc = read16(bus, vec::RESET);
    }

    /// Poziom linii IRQ (aktywna, dopóki urządzenie jej nie zwolni).
    pub fn set_irq(&mut self, active: bool) {
        self.irq = active;
    }
    /// Poziom linii FIRQ.
    pub fn set_firq(&mut self, active: bool) {
        self.firq = active;
    }
    /// Zbocze NMI (zapamiętywane do obsłużenia).
    pub fn nmi(&mut self) {
        self.nmi_pending = true;
    }

    pub fn is_halted(&self) -> bool {
        matches!(self.state, CpuState::Halted { .. })
    }

    /// Wykonuje jeden rozkaz (lub obsługę przerwania). Zwraca liczbę cykli.
    pub fn step<B: Bus>(&mut self, bus: &mut B) -> u32 {
        if self.is_halted() {
            self.cycles += 1;
            return 1;
        }
        let c = if let Some(c) = self.service_interrupts(bus) {
            c
        } else {
            match self.state {
                CpuState::Running => self.execute(bus),
                _ => 1,
            }
        };
        self.cycles += c as u64;
        c
    }

    fn service_interrupts<B: Bus>(&mut self, bus: &mut B) -> Option<u32> {
        let waiting = self.state == CpuState::Cwai;
        if self.nmi_pending && self.nmi_armed {
            self.nmi_pending = false;
            if !waiting {
                self.r.cc |= cc::E;
                self.push_entire(bus);
            }
            self.r.cc |= cc::I | cc::F;
            self.r.pc = read16(bus, vec::NMI);
            self.state = CpuState::Running;
            return Some(19);
        }
        if self.firq && self.r.cc & cc::F == 0 {
            if !waiting {
                self.r.cc &= !cc::E;
                let pc = self.r.pc;
                self.push16(bus, false, pc);
                let c = self.r.cc;
                self.push8(bus, false, c);
            }
            self.r.cc |= cc::I | cc::F;
            self.r.pc = read16(bus, vec::FIRQ);
            self.state = CpuState::Running;
            return Some(10);
        }
        if self.irq && self.r.cc & cc::I == 0 {
            if !waiting {
                self.r.cc |= cc::E;
                self.push_entire(bus);
            }
            self.r.cc |= cc::I;
            self.r.pc = read16(bus, vec::IRQ);
            self.state = CpuState::Running;
            return Some(19);
        }
        if self.state == CpuState::Sync && (self.irq || self.firq || self.nmi_pending) {
            // Przerwanie zamaskowane: SYNC kończy się, wykonanie trwa dalej.
            self.state = CpuState::Running;
        }
        None
    }

    // ------------------------------------------------------------------
    // Pobieranie, stos
    // ------------------------------------------------------------------

    #[inline]
    fn fetch8<B: Bus>(&mut self, bus: &mut B) -> u8 {
        let v = bus.read(self.r.pc);
        self.r.pc = self.r.pc.wrapping_add(1);
        v
    }
    #[inline]
    fn fetch16<B: Bus>(&mut self, bus: &mut B) -> u16 {
        let hi = self.fetch8(bus);
        let lo = self.fetch8(bus);
        u16::from_be_bytes([hi, lo])
    }

    fn push8<B: Bus>(&mut self, bus: &mut B, user: bool, v: u8) {
        let sp = if user { &mut self.r.u } else { &mut self.r.s };
        *sp = sp.wrapping_sub(1);
        bus.write(*sp, v);
    }
    fn push16<B: Bus>(&mut self, bus: &mut B, user: bool, v: u16) {
        self.push8(bus, user, v as u8);
        self.push8(bus, user, (v >> 8) as u8);
    }
    fn pull8<B: Bus>(&mut self, bus: &mut B, user: bool) -> u8 {
        let sp = if user { &mut self.r.u } else { &mut self.r.s };
        let v = bus.read(*sp);
        *sp = sp.wrapping_add(1);
        v
    }
    fn pull16<B: Bus>(&mut self, bus: &mut B, user: bool) -> u16 {
        let hi = self.pull8(bus, user);
        let lo = self.pull8(bus, user);
        u16::from_be_bytes([hi, lo])
    }

    fn push_entire<B: Bus>(&mut self, bus: &mut B) {
        let r = self.r;
        self.push16(bus, false, r.pc);
        self.push16(bus, false, r.u);
        self.push16(bus, false, r.y);
        self.push16(bus, false, r.x);
        self.push8(bus, false, r.dp);
        self.push8(bus, false, r.b);
        self.push8(bus, false, r.a);
        self.push8(bus, false, r.cc);
    }

    /// PSHS/PSHU. Zwraca liczbę odłożonych bajtów.
    fn push_regs<B: Bus>(&mut self, bus: &mut B, user: bool, mask: u8) -> u32 {
        let mut n = 0;
        if mask & 0x80 != 0 {
            let v = self.r.pc;
            self.push16(bus, user, v);
            n += 2;
        }
        if mask & 0x40 != 0 {
            let v = if user { self.r.s } else { self.r.u };
            self.push16(bus, user, v);
            n += 2;
        }
        if mask & 0x20 != 0 {
            let v = self.r.y;
            self.push16(bus, user, v);
            n += 2;
        }
        if mask & 0x10 != 0 {
            let v = self.r.x;
            self.push16(bus, user, v);
            n += 2;
        }
        if mask & 0x08 != 0 {
            let v = self.r.dp;
            self.push8(bus, user, v);
            n += 1;
        }
        if mask & 0x04 != 0 {
            let v = self.r.b;
            self.push8(bus, user, v);
            n += 1;
        }
        if mask & 0x02 != 0 {
            let v = self.r.a;
            self.push8(bus, user, v);
            n += 1;
        }
        if mask & 0x01 != 0 {
            let v = self.r.cc;
            self.push8(bus, user, v);
            n += 1;
        }
        n
    }

    /// PULS/PULU. Zwraca liczbę zdjętych bajtów.
    fn pull_regs<B: Bus>(&mut self, bus: &mut B, user: bool, mask: u8) -> u32 {
        let mut n = 0;
        if mask & 0x01 != 0 {
            self.r.cc = self.pull8(bus, user);
            n += 1;
        }
        if mask & 0x02 != 0 {
            self.r.a = self.pull8(bus, user);
            n += 1;
        }
        if mask & 0x04 != 0 {
            self.r.b = self.pull8(bus, user);
            n += 1;
        }
        if mask & 0x08 != 0 {
            self.r.dp = self.pull8(bus, user);
            n += 1;
        }
        if mask & 0x10 != 0 {
            self.r.x = self.pull16(bus, user);
            n += 2;
        }
        if mask & 0x20 != 0 {
            self.r.y = self.pull16(bus, user);
            n += 2;
        }
        if mask & 0x40 != 0 {
            let v = self.pull16(bus, user);
            if user {
                self.r.s = v;
                self.nmi_armed = true;
            } else {
                self.r.u = v;
            }
            n += 2;
        }
        if mask & 0x80 != 0 {
            self.r.pc = self.pull16(bus, user);
            n += 2;
        }
        n
    }

    // ------------------------------------------------------------------
    // Adresowanie
    // ------------------------------------------------------------------

    fn ea_direct<B: Bus>(&mut self, bus: &mut B) -> u16 {
        let lo = self.fetch8(bus);
        u16::from_be_bytes([self.r.dp, lo])
    }

    fn ireg(&self, sel: u8) -> u16 {
        match sel & 3 {
            0 => self.r.x,
            1 => self.r.y,
            2 => self.r.u,
            _ => self.r.s,
        }
    }
    fn set_ireg(&mut self, sel: u8, v: u16) {
        match sel & 3 {
            0 => self.r.x = v,
            1 => self.r.y = v,
            2 => self.r.u = v,
            _ => self.r.s = v,
        }
    }

    /// Adres efektywny trybu indeksowego. Zwraca (adres, dodatkowe cykle).
    fn ea_indexed<B: Bus>(&mut self, bus: &mut B) -> (u16, u32) {
        let post = self.fetch8(bus);
        let sel = (post >> 5) & 3;
        let reg = self.ireg(sel);
        if post & 0x80 == 0 {
            // 5-bitowe przesunięcie ze znakiem
            let off = (((post & 0x1F) << 3) as i8 >> 3) as i16 as u16;
            return (reg.wrapping_add(off), 1);
        }
        let (addr, extra) = match post & 0x0F {
            0x0 => {
                self.set_ireg(sel, reg.wrapping_add(1));
                (reg, 2)
            }
            0x1 => {
                self.set_ireg(sel, reg.wrapping_add(2));
                (reg, 3)
            }
            0x2 => {
                let r = reg.wrapping_sub(1);
                self.set_ireg(sel, r);
                (r, 2)
            }
            0x3 => {
                let r = reg.wrapping_sub(2);
                self.set_ireg(sel, r);
                (r, 3)
            }
            0x4 => (reg, 0),
            0x5 => (reg.wrapping_add(self.r.b as i8 as i16 as u16), 1),
            0x6 => (reg.wrapping_add(self.r.a as i8 as i16 as u16), 1),
            0x8 => {
                let o = self.fetch8(bus) as i8 as i16 as u16;
                (reg.wrapping_add(o), 1)
            }
            0x9 => {
                let o = self.fetch16(bus);
                (reg.wrapping_add(o), 4)
            }
            0xB => (reg.wrapping_add(self.r.d()), 4),
            0xC => {
                let o = self.fetch8(bus) as i8 as i16 as u16;
                (self.r.pc.wrapping_add(o), 1)
            }
            0xD => {
                let o = self.fetch16(bus);
                (self.r.pc.wrapping_add(o), 5)
            }
            0xF => (self.fetch16(bus), 2),
            // 0x7, 0xA, 0xE: nieudokumentowane, traktujemy jak ,R
            _ => (reg, 0),
        };
        if post & 0x10 != 0 {
            (read16(bus, addr), extra + 3)
        } else {
            (addr, extra)
        }
    }

    /// Adres dla trybu: 1 = bezpośredni, 2 = indeksowy, 3 = rozszerzony.
    fn ea_mode<B: Bus>(&mut self, bus: &mut B, mode: u8) -> (u16, u32) {
        match mode {
            1 => (self.ea_direct(bus), 0),
            2 => self.ea_indexed(bus),
            _ => (self.fetch16(bus), 0),
        }
    }

    fn operand8<B: Bus>(&mut self, bus: &mut B, mode: u8) -> (u8, u32) {
        if mode == 0 {
            (self.fetch8(bus), 0)
        } else {
            let (a, e) = self.ea_mode(bus, mode);
            (bus.read(a), e)
        }
    }

    fn operand16<B: Bus>(&mut self, bus: &mut B, mode: u8) -> (u16, u32) {
        if mode == 0 {
            (self.fetch16(bus), 0)
        } else {
            let (a, e) = self.ea_mode(bus, mode);
            (read16(bus, a), e)
        }
    }

    // ------------------------------------------------------------------
    // Flagi i ALU
    // ------------------------------------------------------------------

    #[inline]
    fn set_flag(&mut self, f: u8, on: bool) {
        if on {
            self.r.cc |= f;
        } else {
            self.r.cc &= !f;
        }
    }
    #[inline]
    fn flag(&self, f: u8) -> bool {
        self.r.cc & f != 0
    }
    #[inline]
    fn nz8(&mut self, v: u8) {
        self.set_flag(cc::N, v & 0x80 != 0);
        self.set_flag(cc::Z, v == 0);
    }
    #[inline]
    fn nz16(&mut self, v: u16) {
        self.set_flag(cc::N, v & 0x8000 != 0);
        self.set_flag(cc::Z, v == 0);
    }
    /// N, Z według wartości, V = 0 (ładowanie, zapis, operacje logiczne).
    #[inline]
    fn logic8(&mut self, v: u8) {
        self.nz8(v);
        self.set_flag(cc::V, false);
    }
    #[inline]
    fn logic16(&mut self, v: u16) {
        self.nz16(v);
        self.set_flag(cc::V, false);
    }

    fn add8(&mut self, a: u8, b: u8, carry: bool) -> u8 {
        let c = carry as u16;
        let r = a as u16 + b as u16 + c;
        let res = r as u8;
        self.set_flag(cc::H, (a & 0xF) as u16 + (b & 0xF) as u16 + c > 0xF);
        self.set_flag(cc::V, (a ^ res) & (b ^ res) & 0x80 != 0);
        self.set_flag(cc::C, r > 0xFF);
        self.nz8(res);
        res
    }

    fn sub8(&mut self, a: u8, b: u8, borrow: bool) -> u8 {
        let c = borrow as u16;
        let res = (a as u16).wrapping_sub(b as u16).wrapping_sub(c) as u8;
        self.set_flag(cc::V, (a ^ b) & (a ^ res) & 0x80 != 0);
        self.set_flag(cc::C, (a as u16) < b as u16 + c);
        self.nz8(res);
        res
    }

    fn add16(&mut self, a: u16, b: u16) -> u16 {
        let r = a as u32 + b as u32;
        let res = r as u16;
        self.set_flag(cc::V, (a ^ res) & (b ^ res) & 0x8000 != 0);
        self.set_flag(cc::C, r > 0xFFFF);
        self.nz16(res);
        res
    }

    fn sub16(&mut self, a: u16, b: u16) -> u16 {
        let res = a.wrapping_sub(b);
        self.set_flag(cc::V, (a ^ b) & (a ^ res) & 0x8000 != 0);
        self.set_flag(cc::C, a < b);
        self.nz16(res);
        res
    }

    /// Operacje jednoargumentowe (NEG, COM, LSR, ROR, ASR, ASL, ROL, DEC, INC, TST, CLR)
    /// wg młodszej tetrady kodu operacji.
    fn unary(&mut self, kind: u8, v: u8) -> u8 {
        match kind {
            0x0 => {
                // NEG
                let r = 0u8.wrapping_sub(v);
                self.set_flag(cc::V, v == 0x80);
                self.set_flag(cc::C, v != 0);
                self.nz8(r);
                r
            }
            0x3 => {
                // COM
                let r = !v;
                self.logic8(r);
                self.set_flag(cc::C, true);
                r
            }
            0x4 => {
                // LSR
                let r = v >> 1;
                self.set_flag(cc::C, v & 1 != 0);
                self.nz8(r);
                r
            }
            0x6 => {
                // ROR
                let r = (v >> 1) | if self.flag(cc::C) { 0x80 } else { 0 };
                self.set_flag(cc::C, v & 1 != 0);
                self.nz8(r);
                r
            }
            0x7 => {
                // ASR
                let r = (v >> 1) | (v & 0x80);
                self.set_flag(cc::C, v & 1 != 0);
                self.nz8(r);
                r
            }
            0x8 => {
                // ASL / LSL
                let r = v << 1;
                self.set_flag(cc::C, v & 0x80 != 0);
                self.set_flag(cc::V, (v ^ (v << 1)) & 0x80 != 0);
                self.nz8(r);
                r
            }
            0x9 => {
                // ROL
                let r = (v << 1) | self.flag(cc::C) as u8;
                self.set_flag(cc::C, v & 0x80 != 0);
                self.set_flag(cc::V, (v ^ (v << 1)) & 0x80 != 0);
                self.nz8(r);
                r
            }
            0xA => {
                // DEC
                let r = v.wrapping_sub(1);
                self.set_flag(cc::V, v == 0x80);
                self.nz8(r);
                r
            }
            0xC => {
                // INC
                let r = v.wrapping_add(1);
                self.set_flag(cc::V, v == 0x7F);
                self.nz8(r);
                r
            }
            0xD => {
                // TST
                self.logic8(v);
                v
            }
            _ => {
                // 0xF: CLR
                self.r.cc = (self.r.cc & !(cc::N | cc::V | cc::C)) | cc::Z;
                0
            }
        }
    }

    fn cond(&self, c: u8) -> bool {
        let cf = self.flag(cc::C);
        let v = self.flag(cc::V);
        let z = self.flag(cc::Z);
        let n = self.flag(cc::N);
        match c & 0xF {
            0x0 => true,
            0x1 => false,
            0x2 => !(cf || z),
            0x3 => cf || z,
            0x4 => !cf,
            0x5 => cf,
            0x6 => !z,
            0x7 => z,
            0x8 => !v,
            0x9 => v,
            0xA => !n,
            0xB => n,
            0xC => n == v,
            0xD => n != v,
            0xE => !z && n == v,
            _ => z || n != v,
        }
    }

    /// Odczyt rejestru wg kodu TFR/EXG. Rejestry 8-bitowe dają $FFxx.
    fn tfr_get(&self, code: u8) -> u16 {
        match code {
            0x0 => self.r.d(),
            0x1 => self.r.x,
            0x2 => self.r.y,
            0x3 => self.r.u,
            0x4 => self.r.s,
            0x5 => self.r.pc,
            0x8 => 0xFF00 | self.r.a as u16,
            0x9 => 0xFF00 | self.r.b as u16,
            0xA => 0xFF00 | self.r.cc as u16,
            0xB => 0xFF00 | self.r.dp as u16,
            _ => 0xFFFF,
        }
    }
    fn tfr_set(&mut self, code: u8, v: u16) {
        match code {
            0x0 => self.r.set_d(v),
            0x1 => self.r.x = v,
            0x2 => self.r.y = v,
            0x3 => self.r.u = v,
            0x4 => {
                self.r.s = v;
                self.nmi_armed = true;
            }
            0x5 => self.r.pc = v,
            0x8 => self.r.a = v as u8,
            0x9 => self.r.b = v as u8,
            0xA => self.r.cc = v as u8,
            0xB => self.r.dp = v as u8,
            _ => {}
        }
    }

    fn illegal(&mut self, pc: u16, opcode: u16) -> u32 {
        self.state = CpuState::Halted { pc, opcode };
        1
    }

    // ------------------------------------------------------------------
    // Wykonanie
    // ------------------------------------------------------------------

    fn execute<B: Bus>(&mut self, bus: &mut B) -> u32 {
        let start = self.r.pc;
        let op = self.fetch8(bus);
        match op {
            0x10 => self.page2(bus, start),
            0x11 => self.page3(bus, start),
            0x00..=0x0F | 0x40..=0x7F => self.rmw(bus, op, start),
            0x80..=0xFF => self.alu(bus, op, start),
            0x12 => 2, // NOP
            0x13 => {
                self.state = CpuState::Sync;
                4
            }
            0x16 => {
                let o = self.fetch16(bus);
                self.r.pc = self.r.pc.wrapping_add(o);
                5
            }
            0x17 => {
                let o = self.fetch16(bus);
                let pc = self.r.pc;
                self.push16(bus, false, pc);
                self.r.pc = pc.wrapping_add(o);
                9
            }
            0x19 => {
                // DAA
                let a = self.r.a;
                let lsn = a & 0x0F;
                let msn = a & 0xF0;
                let mut cf: u16 = 0;
                if self.flag(cc::H) || lsn > 9 {
                    cf |= 0x06;
                }
                if (msn > 0x80 && lsn > 9) || msn > 0x90 || self.flag(cc::C) {
                    cf |= 0x60;
                }
                let t = a as u16 + cf;
                self.r.a = t as u8;
                if t > 0xFF {
                    self.set_flag(cc::C, true);
                }
                self.nz8(t as u8);
                self.set_flag(cc::V, false);
                2
            }
            0x1A => {
                let m = self.fetch8(bus);
                self.r.cc |= m;
                3
            }
            0x1C => {
                let m = self.fetch8(bus);
                self.r.cc &= m;
                3
            }
            0x1D => {
                // SEX
                self.r.a = if self.r.b & 0x80 != 0 { 0xFF } else { 0 };
                let d = self.r.d();
                self.nz16(d);
                2
            }
            0x1E => {
                let p = self.fetch8(bus);
                let (r1, r2) = (p >> 4, p & 0xF);
                let v1 = self.tfr_get(r1);
                let v2 = self.tfr_get(r2);
                self.tfr_set(r1, v2);
                self.tfr_set(r2, v1);
                8
            }
            0x1F => {
                let p = self.fetch8(bus);
                let v = self.tfr_get(p >> 4);
                self.tfr_set(p & 0xF, v);
                6
            }
            0x20..=0x2F => {
                let o = self.fetch8(bus) as i8 as i16 as u16;
                if self.cond(op) {
                    self.r.pc = self.r.pc.wrapping_add(o);
                }
                3
            }
            0x30..=0x33 => {
                let (ea, e) = self.ea_indexed(bus);
                match op {
                    0x30 => {
                        self.r.x = ea;
                        self.set_flag(cc::Z, ea == 0);
                    }
                    0x31 => {
                        self.r.y = ea;
                        self.set_flag(cc::Z, ea == 0);
                    }
                    0x32 => {
                        self.r.s = ea;
                        self.nmi_armed = true;
                    }
                    _ => self.r.u = ea,
                }
                4 + e
            }
            0x34 => {
                let m = self.fetch8(bus);
                5 + self.push_regs(bus, false, m)
            }
            0x35 => {
                let m = self.fetch8(bus);
                5 + self.pull_regs(bus, false, m)
            }
            0x36 => {
                let m = self.fetch8(bus);
                5 + self.push_regs(bus, true, m)
            }
            0x37 => {
                let m = self.fetch8(bus);
                5 + self.pull_regs(bus, true, m)
            }
            0x39 => {
                self.r.pc = self.pull16(bus, false);
                5
            }
            0x3A => {
                self.r.x = self.r.x.wrapping_add(self.r.b as u16);
                3
            }
            0x3B => {
                // RTI
                self.r.cc = self.pull8(bus, false);
                if self.flag(cc::E) {
                    self.r.a = self.pull8(bus, false);
                    self.r.b = self.pull8(bus, false);
                    self.r.dp = self.pull8(bus, false);
                    self.r.x = self.pull16(bus, false);
                    self.r.y = self.pull16(bus, false);
                    self.r.u = self.pull16(bus, false);
                    self.r.pc = self.pull16(bus, false);
                    15
                } else {
                    self.r.pc = self.pull16(bus, false);
                    6
                }
            }
            0x3C => {
                // CWAI
                let m = self.fetch8(bus);
                self.r.cc &= m;
                self.r.cc |= cc::E;
                self.push_entire(bus);
                self.state = CpuState::Cwai;
                20
            }
            0x3D => {
                // MUL
                let d = self.r.a as u16 * self.r.b as u16;
                self.r.set_d(d);
                self.set_flag(cc::Z, d == 0);
                self.set_flag(cc::C, d & 0x80 != 0);
                11
            }
            0x3F => {
                self.r.cc |= cc::E;
                self.push_entire(bus);
                self.r.cc |= cc::I | cc::F;
                self.r.pc = read16(bus, vec::SWI);
                19
            }
            _ => self.illegal(start, op as u16),
        }
    }

    /// Rozkazy modyfikujące: $00-$0F (bezp.), $40-$5F (A/B), $60-$6F (ind.), $70-$7F (rozsz.).
    fn rmw<B: Bus>(&mut self, bus: &mut B, op: u8, start: u16) -> u32 {
        let kind = op & 0x0F;
        let target = op >> 4;
        if matches!(kind, 0x1 | 0x2 | 0x5 | 0xB) {
            return self.illegal(start, op as u16);
        }
        if kind == 0xE {
            // JMP
            return match target {
                0x0 => {
                    self.r.pc = self.ea_direct(bus);
                    3
                }
                0x6 => {
                    let (a, e) = self.ea_indexed(bus);
                    self.r.pc = a;
                    3 + e
                }
                0x7 => {
                    self.r.pc = self.fetch16(bus);
                    4
                }
                _ => self.illegal(start, op as u16),
            };
        }
        match target {
            0x4 => {
                self.r.a = self.unary(kind, self.r.a);
                2
            }
            0x5 => {
                self.r.b = self.unary(kind, self.r.b);
                2
            }
            _ => {
                let (addr, cyc) = match target {
                    0x0 => (self.ea_direct(bus), 6),
                    0x6 => {
                        let (a, e) = self.ea_indexed(bus);
                        (a, 6 + e)
                    }
                    _ => (self.fetch16(bus), 7),
                };
                let v = bus.read(addr);
                let r = self.unary(kind, v);
                if kind != 0xD {
                    bus.write(addr, r);
                }
                cyc
            }
        }
    }

    /// Rozkazy $80-$FF: arytmetyka/logika na A, B, D, X, U, ładowanie i zapis.
    fn alu<B: Bus>(&mut self, bus: &mut B, op: u8, start: u16) -> u32 {
        let use_b = op & 0x40 != 0;
        let mode = (op >> 4) & 3;
        let low = op & 0x0F;
        const C8: [u32; 4] = [2, 4, 4, 5];
        const C16A: [u32; 4] = [4, 6, 6, 7];
        const C16L: [u32; 4] = [3, 5, 5, 6];
        let m = mode as usize;

        match low {
            0x3 | 0xC | 0xE => {
                // SUBD/ADDD, CMPX/LDD, LDX/LDU
                let (v, e) = self.operand16(bus, mode);
                match (low, use_b) {
                    (0x3, false) => {
                        let r = self.sub16(self.r.d(), v);
                        self.r.set_d(r);
                        C16A[m] + e
                    }
                    (0x3, true) => {
                        let r = self.add16(self.r.d(), v);
                        self.r.set_d(r);
                        C16A[m] + e
                    }
                    (0xC, false) => {
                        self.sub16(self.r.x, v);
                        C16A[m] + e
                    }
                    (0xC, true) => {
                        self.r.set_d(v);
                        self.logic16(v);
                        C16L[m] + e
                    }
                    (_, false) => {
                        self.r.x = v;
                        self.logic16(v);
                        C16L[m] + e
                    }
                    (_, true) => {
                        self.r.u = v;
                        self.logic16(v);
                        C16L[m] + e
                    }
                }
            }
            0x7 => {
                // STA/STB
                if mode == 0 {
                    return self.illegal(start, op as u16);
                }
                let (a, e) = self.ea_mode(bus, mode);
                let v = if use_b { self.r.b } else { self.r.a };
                bus.write(a, v);
                self.logic8(v);
                C8[m] + e
            }
            0xD => {
                if !use_b {
                    if mode == 0 {
                        // BSR
                        let o = self.fetch8(bus) as i8 as i16 as u16;
                        let pc = self.r.pc;
                        self.push16(bus, false, pc);
                        self.r.pc = pc.wrapping_add(o);
                        return 7;
                    }
                    // JSR
                    let (a, e) = self.ea_mode(bus, mode);
                    let pc = self.r.pc;
                    self.push16(bus, false, pc);
                    self.r.pc = a;
                    return [0, 7, 7, 8][m] + e;
                }
                // STD
                if mode == 0 {
                    return self.illegal(start, op as u16);
                }
                let (a, e) = self.ea_mode(bus, mode);
                let v = self.r.d();
                write16(bus, a, v);
                self.logic16(v);
                C16L[m] + e
            }
            0xF => {
                // STX/STU
                if mode == 0 {
                    return self.illegal(start, op as u16);
                }
                let (a, e) = self.ea_mode(bus, mode);
                let v = if use_b { self.r.u } else { self.r.x };
                write16(bus, a, v);
                self.logic16(v);
                C16L[m] + e
            }
            _ => {
                let (v, e) = self.operand8(bus, mode);
                let acc = if use_b { self.r.b } else { self.r.a };
                let result = match low {
                    0x0 => Some(self.sub8(acc, v, false)),
                    0x1 => {
                        self.sub8(acc, v, false);
                        None
                    }
                    0x2 => {
                        let c = self.flag(cc::C);
                        Some(self.sub8(acc, v, c))
                    }
                    0x4 => {
                        let r = acc & v;
                        self.logic8(r);
                        Some(r)
                    }
                    0x5 => {
                        self.logic8(acc & v);
                        None
                    }
                    0x6 => {
                        self.logic8(v);
                        Some(v)
                    }
                    0x8 => {
                        let r = acc ^ v;
                        self.logic8(r);
                        Some(r)
                    }
                    0x9 => {
                        let c = self.flag(cc::C);
                        Some(self.add8(acc, v, c))
                    }
                    0xA => {
                        let r = acc | v;
                        self.logic8(r);
                        Some(r)
                    }
                    _ => Some(self.add8(acc, v, false)), // 0xB ADD
                };
                if let Some(r) = result {
                    if use_b {
                        self.r.b = r;
                    } else {
                        self.r.a = r;
                    }
                }
                C8[m] + e
            }
        }
    }

    fn page2<B: Bus>(&mut self, bus: &mut B, start: u16) -> u32 {
        let op = self.fetch8(bus);
        let mode = (op >> 4) & 3;
        let m = mode as usize;
        match op {
            0x21..=0x2F => {
                let o = self.fetch16(bus);
                if self.cond(op) {
                    self.r.pc = self.r.pc.wrapping_add(o);
                    6
                } else {
                    5
                }
            }
            0x3F => {
                self.r.cc |= cc::E;
                self.push_entire(bus);
                self.r.pc = read16(bus, vec::SWI2);
                20
            }
            0x83 | 0x93 | 0xA3 | 0xB3 => {
                let (v, e) = self.operand16(bus, mode);
                self.sub16(self.r.d(), v);
                [5, 7, 7, 8][m] + e
            }
            0x8C | 0x9C | 0xAC | 0xBC => {
                let (v, e) = self.operand16(bus, mode);
                self.sub16(self.r.y, v);
                [5, 7, 7, 8][m] + e
            }
            0x8E | 0x9E | 0xAE | 0xBE => {
                let (v, e) = self.operand16(bus, mode);
                self.r.y = v;
                self.logic16(v);
                [4, 6, 6, 7][m] + e
            }
            0xCE | 0xDE | 0xEE | 0xFE => {
                let (v, e) = self.operand16(bus, mode);
                self.r.s = v;
                self.nmi_armed = true;
                self.logic16(v);
                [4, 6, 6, 7][m] + e
            }
            0x9F | 0xAF | 0xBF | 0xDF | 0xEF | 0xFF => {
                let (a, e) = self.ea_mode(bus, mode);
                let v = if op & 0x40 != 0 { self.r.s } else { self.r.y };
                write16(bus, a, v);
                self.logic16(v);
                [0, 6, 6, 7][m] + e
            }
            _ => self.illegal(start, 0x1000 | op as u16),
        }
    }

    fn page3<B: Bus>(&mut self, bus: &mut B, start: u16) -> u32 {
        let op = self.fetch8(bus);
        let mode = (op >> 4) & 3;
        let m = mode as usize;
        match op {
            0x3F => {
                self.r.cc |= cc::E;
                self.push_entire(bus);
                self.r.pc = read16(bus, vec::SWI3);
                20
            }
            0x83 | 0x93 | 0xA3 | 0xB3 => {
                let (v, e) = self.operand16(bus, mode);
                self.sub16(self.r.u, v);
                [5, 7, 7, 8][m] + e
            }
            0x8C | 0x9C | 0xAC | 0xBC => {
                let (v, e) = self.operand16(bus, mode);
                self.sub16(self.r.s, v);
                [5, 7, 7, 8][m] + e
            }
            _ => self.illegal(start, 0x1100 | op as u16),
        }
    }
}

#[inline]
pub fn read16<B: Bus>(bus: &mut B, addr: u16) -> u16 {
    let hi = bus.read(addr);
    let lo = bus.read(addr.wrapping_add(1));
    u16::from_be_bytes([hi, lo])
}

#[inline]
pub fn write16<B: Bus>(bus: &mut B, addr: u16, v: u16) {
    bus.write(addr, (v >> 8) as u8);
    bus.write(addr.wrapping_add(1), v as u8);
}
