//! Wzorcowy emulator Atari 800: interpreter 6502 (z trybem dziesiętnym), 48 KB RAM,
//! kartridż, system operacyjny (Maszyny albo inny, np. AltirraOS – [`crate::os`]) i ta
//! sama karta Atari ([`AtariCard`]), którą ma Maszyna.

use crate::cart::Cart;
use crate::os;
use maszyna_core::devices::atari::{AtariCard, Controls};
use maszyna_nes::cpu::{Cpu, CpuBus};

pub struct AtariBus {
    pub ram: Vec<u8>,
    pub cart: Option<Cart>,
    pub os: &'static [u8],
    pub card: Box<AtariCard>,
    /// Stan w chwilach przyjęcia NMI (gdy włączone).
    pub snaps: Option<Vec<crate::compare::Snap>>,
    /// Wykonane adresy rozkazów (śledzenie pokrycia kodu).
    pub executed: Option<Box<[bool; 0x10000]>>,
    /// Cele skoków dynamicznych (RTS, RTI, JMP (ind)).
    pub dynamic: std::collections::BTreeSet<u16>,
    /// Rozkazy, które sięgały do rejestrów układów (przy śledzeniu).
    pub io_pcs: std::collections::BTreeSet<u16>,
    cur_pc: u16,
}

/// Pamięć Atari widziana przez procesor i DMA (bez rejestrów układów).
fn mem_read(ram: &[u8], cart: &Option<Cart>, rom: &[u8], addr: u16) -> u8 {
    match addr {
        0x0000..=0x7FFF => ram[addr as usize],
        0x8000..=0xBFFF => match cart.as_ref().and_then(|c| c.get(addr)) {
            Some(b) => b,
            None => ram[addr as usize],
        },
        0xC000..=0xD7FF => 0xFF,
        _ => rom[(addr - os::OS_BASE) as usize],
    }
}

impl AtariBus {
    pub fn mem(&self, addr: u16) -> u8 {
        mem_read(&self.ram, &self.cart, self.os, addr)
    }
}

impl CpuBus for AtariBus {
    fn read(&mut self, addr: u16) -> u8 {
        if AtariCard::is_io(addr) {
            if self.executed.is_some() {
                self.io_pcs.insert(self.cur_pc);
            }
            self.card.cpu_read(addr)
        } else {
            self.mem(addr)
        }
    }

    fn write(&mut self, addr: u16, val: u8) {
        if AtariCard::is_io(addr) {
            if self.executed.is_some() {
                self.io_pcs.insert(self.cur_pc);
            }
            self.card.cpu_write(addr, val);
        } else if addr < 0xC000 && self.cart.as_ref().and_then(|c| c.get(addr)).is_none() {
            self.ram[addr as usize] = val;
        }
    }

    fn is_io(&self, addr: u16) -> bool {
        AtariCard::is_io(addr)
    }

    fn advance(&mut self, n: u32) {
        let (ram, cart, rom) = (&self.ram, &self.cart, self.os);
        let mem = |a: u16| mem_read(ram, cart, rom, a);
        self.card.advance(n, &mem);
    }

    fn poll(&mut self) -> u8 {
        self.card.poll_interrupt()
    }

    fn set_i(&mut self, i: bool) {
        self.card.i_flag = i;
    }

    fn on_exec(&mut self, pc: u16) {
        self.cur_pc = pc;
        if let Some(e) = self.executed.as_mut() {
            e[pc as usize] = true;
        }
    }

    fn on_dynamic(&mut self, _from: u16, to: u16) {
        if self.executed.is_some() {
            self.dynamic.insert(to);
        }
    }

    fn on_nmi(&mut self, r: &maszyna_nes::cpu::Regs) {
        if self.snaps.is_none() {
            return;
        }
        let snap = crate::compare::Snap::new(self.card.cycles, r.pc, r.a, r.x, r.y, r.s, |a| self.mem(a), self.card.pokey.checksum);
        if let Some(s) = self.snaps.as_mut() {
            s.push(snap);
        }
    }
}

pub struct RefAtari {
    pub cpu: Cpu,
    pub bus: AtariBus,
}

impl RefAtari {
    pub fn new(cart: Option<Cart>) -> Self {
        Self::with_sample_rate(cart, 0)
    }

    pub fn with_sample_rate(cart: Option<Cart>, rate: u32) -> Self {
        Self::with_os(cart, os::rom(), rate)
    }

    /// Atari z podanym systemem operacyjnym (10 KB od `$D800`).
    pub fn with_os(cart: Option<Cart>, os: &'static [u8], rate: u32) -> Self {
        assert_eq!(os.len(), os::OS_SIZE, "system operacyjny musi mieć 10 KB");
        let mut card = Box::new(AtariCard::new());
        card.pokey.set_sample_rate(rate);
        card.power_on();
        let bus = AtariBus { ram: vec![0; 0x10000], cart, os, card, snaps: None, executed: None, dynamic: Default::default(), io_pcs: Default::default(), cur_pc: 0 };
        let mut cpu = Cpu::new();
        cpu.decimal = true;
        let mut a = RefAtari { cpu, bus };
        a.cpu.reset(&mut a.bus);
        a
    }

    /// Stan joysticków i klawiszy od najbliższego VBI.
    pub fn set_controls(&mut self, c: Controls) {
        self.bus.card.controls_next = Some(c);
    }

    /// Wykonuje rozkazy do początku następnej klatki (VBI).
    /// Zwraca `false`, gdy procesor się zatrzymał.
    pub fn run_frame(&mut self) -> bool {
        let target = self.bus.card.frames_done + 1;
        while self.bus.card.frames_done < target {
            if self.cpu.halted.is_some() {
                return false;
            }
            self.cpu.step(&mut self.bus);
        }
        true
    }

    /// Obraz jako 0xRRGGBB.
    pub fn frame_rgb(&self, out: &mut Vec<u32>) {
        out.clear();
        out.extend(self.bus.card.frame.iter().map(|&c| maszyna_core::devices::atari::palette::rgb(c)));
    }
}

/// Przebieg wzorcowy zbierający wskazówki dla tłumacza: wykonane rozkazy
/// cele skoków dynamicznych w ROM (kartridż, system) i rozkazy sięgające do układów.
pub fn trace_hints(cart: Option<Cart>, os: &'static [u8], frames: usize, input: &crate::compare::Input) -> maszyna_nes::translate::Options {
    let mut at = RefAtari::with_os(cart, os, 0);
    at.bus.executed = Some(Box::new([false; 0x10000]));
    input.apply(&mut at.bus.card);
    for _ in 0..frames {
        if !at.run_frame() {
            break;
        }
        input.apply(&mut at.bus.card);
    }
    let rom = |a: u16| a >= 0xD800 || at.bus.cart.as_ref().is_some_and(|c| c.get(a).is_some());
    let executed = at.bus.executed.as_ref().unwrap();
    maszyna_nes::translate::Options {
        entries: at.bus.dynamic.iter().copied().filter(|&a| rom(a)).collect(),
        executed: (0..=0xFFFFu32).map(|a| a as u16).filter(|&a| executed[a as usize] && rom(a)).collect(),
        io_sites: at.bus.io_pcs.iter().copied().filter(|&a| rom(a)).collect(),
    }
}
