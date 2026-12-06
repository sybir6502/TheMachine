//! Wzorcowy emulator Atari 800: interpreter 6502 (z trybem dziesiętnym), 48 KB RAM,
//! kartridż, system operacyjny Maszyny ([`crate::os`]) i ta sama karta Atari
//! ([`AtariCard`]), którą ma Maszyna.

use crate::cart::Cart;
use crate::os;
use maszyna_core::devices::atari::{AtariCard, Controls};
use maszyna_nes::cpu::{Cpu, CpuBus};

pub struct AtariBus {
    pub ram: Vec<u8>,
    pub cart: Option<Cart>,
    pub os: &'static [u8],
    pub card: Box<AtariCard>,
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
            self.card.cpu_read(addr)
        } else {
            self.mem(addr)
        }
    }

    fn write(&mut self, addr: u16, val: u8) {
        if AtariCard::is_io(addr) {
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
        let mut card = Box::new(AtariCard::new());
        card.pokey.set_sample_rate(rate);
        card.power_on();
        let bus = AtariBus { ram: vec![0; 0x10000], cart, os: os::rom(), card };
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
