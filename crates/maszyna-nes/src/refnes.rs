//! Wzorcowy emulator NES: interpreter 6502 + ta sama karta NES (PPU, APU, pady),
//! którą ma Maszyna. Służy do porównań klatka po klatce z przetłumaczoną grą
//! i do zbierania śladu wykonania (pokrycie kodu, cele skoków dynamicznych).

use crate::compare::Snap;
use crate::cpu::{Cpu, CpuBus, Regs};
use crate::ines::Rom;
use maszyna_core::devices::nes::NesCard;
use std::collections::BTreeSet;

pub struct NesBus {
    pub ram: [u8; 0x800],
    pub prg: Vec<u8>,
    pub card: NesCard,
    /// Wykonane adresy rozkazów.
    pub executed: Option<Box<[bool; 0x10000]>>,
    /// Cele skoków dynamicznych (RTS, RTI, JMP (ind)).
    pub dynamic: BTreeSet<u16>,
    /// Stan w chwilach przyjęcia NMI (gdy włączone).
    pub snaps: Option<Vec<Snap>>,
    /// Rozkazy, które sięgały do rejestrów urządzeń (przy śledzeniu).
    pub io_pcs: BTreeSet<u16>,
    cur_pc: u16,
}

impl NesBus {
    fn mem(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x1FFF => self.ram[(addr & 0x7FF) as usize],
            0x8000..=0xFFFF => self.prg[(addr - 0x8000) as usize],
            _ => (addr >> 8) as u8,
        }
    }
}

impl CpuBus for NesBus {
    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0x2000..=0x3FFF | 0x4000..=0x401F => {
                if self.executed.is_some() {
                    self.io_pcs.insert(self.cur_pc);
                }
                self.card.cpu_read(addr)
            }
            _ => self.mem(addr),
        }
    }

    fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x1FFF => self.ram[(addr & 0x7FF) as usize] = val,
            0x2000..=0x3FFF | 0x4000..=0x401F => {
                if self.executed.is_some() {
                    self.io_pcs.insert(self.cur_pc);
                }
                if let Some(page) = self.card.cpu_write(addr, val) {
                    let mut data = [0u8; 256];
                    for (i, b) in data.iter_mut().enumerate() {
                        *b = self.mem((page as u16) << 8 | i as u16);
                    }
                    self.card.oam_dma(&data);
                }
            }
            _ => {}
        }
    }

    fn is_io(&self, addr: u16) -> bool {
        (0x2000..=0x401F).contains(&addr)
    }

    fn advance(&mut self, n: u32) {
        let (ram, prg) = (&self.ram, &self.prg);
        let mem = |a: u16| -> u8 {
            match a {
                0x0000..=0x1FFF => ram[(a & 0x7FF) as usize],
                0x8000..=0xFFFF => prg[(a - 0x8000) as usize],
                _ => (a >> 8) as u8,
            }
        };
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

    fn on_nmi(&mut self, r: &Regs) {
        if let Some(v) = self.snaps.as_mut() {
            v.push(Snap {
                cycle: self.card.cycles,
                pc: r.pc,
                a: r.a,
                x: r.x,
                y: r.y,
                s: r.s,
                ram: self.ram.to_vec(),
                apu: self.card.apu.checksum,
            });
        }
    }
}

pub struct RefNes {
    pub cpu: Cpu,
    pub bus: NesBus,
}

impl RefNes {
    pub fn new(rom: &Rom) -> Self {
        Self::with_sample_rate(rom, 0)
    }

    /// Jak [`RefNes::new`], z próbkowaniem dźwięku od pierwszego cyklu.
    pub fn with_sample_rate(rom: &Rom, rate: u32) -> Self {
        let mut card = NesCard::new();
        card.apu.set_sample_rate(rate);
        if rom.chr_ram() {
            card.ppu.chr_writable = true;
        } else {
            card.ppu.chr.copy_from_slice(&rom.chr);
        }
        card.set_mirroring(rom.mirroring);
        card.power_on();
        let bus = NesBus { ram: [0; 0x800], prg: rom.prg_image(), card, executed: None, dynamic: BTreeSet::new(), snaps: None, io_pcs: BTreeSet::new(), cur_pc: 0 };
        let mut n = RefNes { cpu: Cpu::new(), bus };
        n.cpu.reset(&mut n.bus);
        n
    }

    /// Włącza zbieranie śladu wykonania.
    pub fn trace(&mut self) {
        self.bus.executed = Some(Box::new([false; 0x10000]));
    }

    pub fn card(&mut self) -> &mut NesCard {
        &mut self.bus.card
    }

    /// Wykonuje rozkazy aż do początku następnej klatki (VBlank).
    /// Zwraca `false`, gdy procesor się zatrzymał.
    pub fn run_frame(&mut self) -> bool {
        let target = self.bus.card.ppu.frames_done + 1;
        while self.bus.card.ppu.frames_done < target {
            if self.cpu.halted.is_some() {
                return false;
            }
            self.cpu.step(&mut self.bus);
        }
        true
    }
}

/// Przebieg wzorcowy zbierający wskazówki dla tłumacza: wykonane rozkazy,
/// cele skoków dynamicznych i rozkazy sięgające do urządzeń.
pub fn trace_hints(rom: &Rom, frames: usize, input: &crate::compare::Input) -> crate::translate::Options {
    let mut nes = RefNes::new(rom);
    nes.trace();
    input.apply_pub(&mut nes.bus.card);
    for _ in 0..frames {
        if !nes.run_frame() {
            break;
        }
        input.apply_pub(&mut nes.bus.card);
    }
    let executed = nes.bus.executed.as_ref().unwrap();
    crate::translate::Options {
        entries: nes.bus.dynamic.iter().copied().filter(|&a| a >= 0x8000).collect(),
        executed: (0x8000..=0xFFFFu32).filter(|&a| executed[a as usize]).map(|a| a as u16).collect(),
        io_sites: nes.bus.io_pcs.clone(),
        ram_code: Vec::new(),
        bank_hints: Default::default(),
    }
}
