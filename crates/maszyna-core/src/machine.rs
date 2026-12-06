//! Maszyna: CPU + pamięć z MMU (banki 16 KB) + ROM + urządzenia.
//!
//! ## Mapa pamięci (przestrzeń CPU 64 KB)
//!
//! ```text
//! $0000-$3FFF  okno 0  -> strona fizyczna wg MMU[0] (po resecie 0)
//! $4000-$7FFF  okno 1  -> strona wg MMU[1]         (po resecie 1)
//! $8000-$BFFF  okno 2  -> strona wg MMU[2]         (po resecie 2)
//! $C000-$FFFF  okno 3  -> strona wg MMU[3]         (po resecie 3)
//! $E000-$FFFF  ROM (do 8 KB, wyrównany do końca), gdy SYSCTL.b0 = 1 (zapis trafia do RAM pod spodem)
//! $FF00-$FF7F  urządzenia wejścia/wyjścia (zawsze)
//! ```
//!
//! RAM fizyczny dzieli się na strony 16 KB; 512 KB = 32 strony, 256 KB = 16 stron.
//!
//! ## Rejestry wejścia/wyjścia
//!
//! ```text
//! $FF00 SYSCTL  R/W  b0 = ROM włączony, b1 = karta NES widoczna ($FE00-$FEFF, $FF80-$FFBF), b2 = karta Atari ($FE00-$FEFF, $FF80-$FFEF)
//! $FF01 EXIT    W    zatrzymanie emulatora z kodem wyjścia (dla hosta/testów)
//! $FF02 ID      R    'M' (identyfikator Maszyny)
//! $FF03 PAGES   R    liczba stron RAM (16 KB każda; 0 = 256 stron)
//! $FF08-$FF0B   R/W  MMU: numer strony fizycznej dla okien 0-3
//! $FF10-$FF12        terminal (patrz devices::terminal)
//! $FF20-$FF2B        dysk, 4 napędy (patrz devices::disk)
//! $FF30-$FF3A        zegar 50 Hz i zegar czasu rzeczywistego (patrz devices::timer)
//! $FF40-$FF4C        karta graficzna (patrz devices::video)
//! $FF60-$FF61        dźwięk zgodny z AY-3-8912: numer rejestru, wartość (patrz devices::sound)
//! $FF50 KEYS    R    stan klawiszy (wciśnięte teraz): b0 ←, b1 →, b2 ↑, b3 ↓, b4 spacja
//! $FF52-$FF53        pamięć ustawień (numer stacji, nazwa sieci; patrz devices::nvram)
//! $FF54-$FF56        port szeregowy AUX (patrz devices::aux)
//! $FF70-$FF7C        kontroler sieci (patrz devices::net)
//! $FE00-$FEFF        karta NES: port czasu (gdy SYSCTL b1 = 1; patrz devices::nes)
//! $FF80-$FFBF        karta NES: rejestry PPU, APU, padów (gdy SYSCTL b1 = 1)
//! $FE00-$FEFF        karta Atari: port czasu (gdy SYSCTL b2 = 1; patrz devices::atari)
//! $FF80-$FFEF        karta Atari: sterowanie, GTIA, POKEY, ANTIC, PIA (gdy SYSCTL b2 = 1)
//! ```

use crate::bus::Bus;
use crate::devices::aux::AuxPort;
use crate::cpu::Cpu;
use crate::devices::disk::{DiskAction, DiskController};
use crate::devices::net::{NetCmd, NetController, MAX_DATA};
use crate::devices::nvram::Nvram;
use crate::devices::terminal::TerminalPort;
use crate::devices::sound::Psg;
use crate::devices::timer::Timer;
use crate::devices::video::{Video, WIDTH};
use crate::devices::{DiskRecord, Storage, Terminal, RECORD_SIZE, SECTOR_SIZE};

pub const PAGE_SIZE: usize = 0x4000;
pub const IO_BASE: u16 = 0xFF00;
pub const IO_END: u16 = 0xFF7F;
/// Początek pełnego (8 KB) ROM-u; krótszy ROM zaczyna się wyżej, tak by kończył się na $FFFF.
pub const ROM_BASE: u16 = 0xE000;
pub const ROM_SIZE: usize = 0x2000;
pub const MACHINE_ID: u8 = b'M';

/// Co kilka cykli sprawdzać wejście terminala (dla przerwań).
const TERM_POLL_CYCLES: u32 = 2000;

/// Wszystko poza CPU: pamięć, MMU i urządzenia. Implementuje [`Bus`].
pub struct System<'a, T: Terminal, D: Storage> {
    ram: &'a mut [u8],
    rom: &'a [u8],
    rom_base: u32,
    pages: usize,
    pub mmu: [u8; 4],
    pub rom_enabled: bool,
    pub terminal: TerminalPort<T>,
    pub disk: DiskController<D>,
    pub timer: Timer,
    pub video: Video,
    pub sound: Psg,
    /// Pamięć ustawień – jej zawartość nie zmienia się przy resecie.
    pub nvram: Nvram,
    pub net: NetController<'a>,
    /// Port szeregowy AUX (np. CAT radia).
    pub aux: AuxPort<'a>,
    /// Karta NES (grafika, dźwięk i pady NES; patrz [`crate::devices::nes`]).
    #[cfg(feature = "nes")]
    pub nes: crate::devices::nes::NesCard,
    /// Karta Atari (ANTIC, GTIA, POKEY, PIA; patrz [`crate::devices::atari`]).
    #[cfg(feature = "atari")]
    pub atari: crate::devices::atari::AtariCard,
    /// Stan klawiszy do gier (rejestr $FF50), ustawiany przez platformę:
    /// b0 ←, b1 →, b2 ↑, b3 ↓, b4 spacja. Bez klawiatury z takim stanem pozostaje 0.
    pub keys: u8,
    pub exit_code: Option<u8>,
    poll_acc: u32,
}

impl<'a, T: Terminal, D: Storage> System<'a, T, D> {
    /// Tłumaczy adres CPU na indeks w fizycznym RAM.
    #[inline]
    pub fn phys(&self, addr: u16) -> usize {
        let slot = (addr >> 14) as usize;
        let page = self.mmu[slot] as usize % self.pages;
        page * PAGE_SIZE + (addr as usize & (PAGE_SIZE - 1))
    }

    /// Bajt RAM pod adresem procesora z pominięciem ROM i urządzeń (np. dla DMA).
    #[inline]
    pub fn peek_ram(&self, addr: u16) -> u8 {
        self.ram[self.phys(addr)]
    }

    /// Bezpośredni dostęp do fizycznego RAM (debugowanie, ładowanie programów).
    pub fn ram(&mut self) -> &mut [u8] {
        self.ram
    }

    pub fn pages(&self) -> usize {
        self.pages
    }

    /// Strona RAM, którą wyświetla karta graficzna.
    pub fn video_page(&self) -> &[u8] {
        let p = self.video.page as usize % self.pages;
        &self.ram[p * PAGE_SIZE..(p + 1) * PAGE_SIZE]
    }

    /// Jedna linia obrazu (0-199) jako numery kolorów 0-15; patrz [`crate::devices::video`].
    pub fn render_line(&self, y: usize, out: &mut [u8; WIDTH]) {
        self.video.render_line(self.video_page(), y, out);
    }

    fn reset(&mut self) {
        self.mmu = [0, 1, 2, 3];
        self.rom_enabled = true;
        self.exit_code = None;
        self.terminal.reset();
        self.disk.reset();
        self.timer.reset();
        self.aux.reset();
        self.video.reset();
        self.sound.reset();
        self.nvram.reset();
        self.net.reset();
        #[cfg(feature = "nes")]
        self.nes.reset();
        #[cfg(feature = "atari")]
        self.atari.reset();
    }

    pub fn irq(&self) -> bool {
        self.terminal.irq() || self.timer.irq() || self.video.irq() || self.net.irq()
    }

    fn tick(&mut self, cycles: u32) {
        self.timer.tick(cycles);
        self.video.tick(cycles);
        self.sound.tick(cycles);
        self.poll_acc += cycles;
        if self.poll_acc >= TERM_POLL_CYCLES {
            self.poll_acc = 0;
            self.terminal.poll();
            self.net.poll(&self.nvram);
        }
    }

    fn nes_enabled(&self) -> bool {
        #[cfg(feature = "nes")]
        return self.nes.enabled;
        #[cfg(not(feature = "nes"))]
        return false;
    }

    /// Bajt pamięci procesora NES widziany przez kartę (DMC, DMA) – według stron
    /// fizycznych ustawionych w karcie ($FF90-$FF92).
    #[cfg(feature = "nes")]
    fn nes_mem(ram: &[u8], nes_pages: [u8; 3], addr: u16) -> u8 {
        match crate::devices::nes::NesCard::phys(nes_pages, addr) {
            Some(p) if p < ram.len() => ram[p],
            _ => (addr >> 8) as u8,
        }
    }

    #[cfg(feature = "nes")]
    fn nes_read(&mut self, addr: u16) -> u8 {
        let (ram, np) = (&*self.ram, self.nes.mem_pages);
        self.nes.read(addr, &|a: u16| Self::nes_mem(ram, np, a))
    }

    #[cfg(feature = "nes")]
    fn nes_write(&mut self, addr: u16, val: u8) {
        use crate::devices::nes::CardAction;
        let np = self.nes.mem_pages;
        let ram = &*self.ram;
        match self.nes.write(addr, val, &|a: u16| Self::nes_mem(ram, np, a)) {
            CardAction::None => {}
            CardAction::OamDma(page) => {
                let mut data = [0u8; 256];
                for (i, b) in data.iter_mut().enumerate() {
                    *b = Self::nes_mem(self.ram, np, (page as u16) << 8 | i as u16);
                }
                self.nes.oam_dma(&data);
            }
            CardAction::ChrLoad(p) => {
                let base = (p as usize % self.pages) * PAGE_SIZE;
                self.nes.ppu.chr.copy_from_slice(&self.ram[base..base + 0x2000]);
            }
        }
    }

    fn atari_enabled(&self) -> bool {
        #[cfg(feature = "atari")]
        return self.atari.enabled;
        #[cfg(not(feature = "atari"))]
        return false;
    }

    /// Bajt pamięci Atari widziany przez kartę (DMA) – według stron fizycznych $FF90-$FF93.
    #[cfg(feature = "atari")]
    fn atari_mem(ram: &[u8], pages: [u8; 4], addr: u16) -> u8 {
        let p = crate::devices::atari::AtariCard::phys(pages, addr);
        if p < ram.len() {
            ram[p]
        } else {
            0xFF
        }
    }

    #[cfg(feature = "atari")]
    fn atari_read(&mut self, addr: u16) -> u8 {
        let (ram, ap) = (&*self.ram, self.atari.mem_pages);
        self.atari.read(addr, &|a: u16| Self::atari_mem(ram, ap, a))
    }

    #[cfg(feature = "atari")]
    fn atari_write(&mut self, addr: u16, val: u8) {
        let (ram, ap) = (&*self.ram, self.atari.mem_pages);
        self.atari.write(addr, val, &|a: u16| Self::atari_mem(ram, ap, a));
    }

    fn io_read(&mut self, addr: u16) -> u8 {
        let off = (addr & 0x7F) as u8;
        match off {
            0x00 => self.rom_enabled as u8 | (self.nes_enabled() as u8) << 1 | (self.atari_enabled() as u8) << 2,
            0x02 => MACHINE_ID,
            0x03 => self.pages as u8,
            0x08..=0x0B => self.mmu[(off - 8) as usize],
            0x10..=0x1F => self.terminal.read(off - 0x10),
            0x20..=0x2F => self.disk.read(off - 0x20),
            0x30..=0x3F => self.timer.read(off - 0x30),
            0x40..=0x4F => self.video.read(off - 0x40),
            0x50 => self.keys,
            0x52..=0x53 => self.nvram.read(off - 0x52),
            0x54..=0x56 => self.aux.read(off - 0x54),
            0x60..=0x6F => self.sound.read(off - 0x60),
            0x70..=0x7F => self.net.read(off - 0x70),
            _ => 0xFF,
        }
    }

    fn io_write(&mut self, addr: u16, val: u8) {
        let off = (addr & 0x7F) as u8;
        match off {
            0x00 => {
                self.rom_enabled = val & 1 != 0;
                #[cfg(feature = "nes")]
                {
                    self.nes.enabled = val & 2 != 0;
                }
                #[cfg(feature = "atari")]
                {
                    self.atari.enabled = val & 4 != 0;
                }
            }
            0x01 => self.exit_code = Some(val),
            0x08..=0x0B => self.mmu[(off - 8) as usize] = val,
            0x10..=0x1F => self.terminal.write(off - 0x10, val),
            0x20..=0x2F => match self.disk.write(off - 0x20, val) {
                DiskAction::None => {}
                DiskAction::DmaToMemory => {
                    let base = self.disk.dma;
                    for i in 0..SECTOR_SIZE {
                        let p = self.phys(base.wrapping_add(i as u16));
                        self.ram[p] = self.disk.buf[i];
                    }
                    self.disk.advance_dma();
                }
                DiskAction::DmaFromMemory => {
                    let base = self.disk.dma;
                    for i in 0..SECTOR_SIZE {
                        let p = self.phys(base.wrapping_add(i as u16));
                        self.disk.buf[i] = self.ram[p];
                    }
                    self.disk.complete_write_dma();
                    if !self.disk.has_error() {
                        self.disk.advance_dma();
                    }
                }
                DiskAction::Record { cmd, write_back } => {
                    let base = self.disk.dma;
                    let mut raw = [0u8; RECORD_SIZE];
                    for (i, b) in raw.iter_mut().enumerate() {
                        *b = self.ram[self.phys(base.wrapping_add(i as u16))];
                    }
                    let mut rec = DiskRecord::from_bytes(&raw);
                    self.disk.record_command(cmd, &mut rec);
                    if write_back && !self.disk.has_error() {
                        for (i, b) in rec.to_bytes().iter().enumerate() {
                            let p = self.phys(base.wrapping_add(i as u16));
                            self.ram[p] = *b;
                        }
                    }
                }
            },
            0x30..=0x3F => self.timer.write(off - 0x30, val),
            0x40..=0x4F => self.video.write(off - 0x40, val),
            0x52..=0x53 => self.nvram.write(off - 0x52, val),
            0x54..=0x56 => self.aux.write(off - 0x54, val),
            0x60..=0x6F => self.sound.write(off - 0x60, val),
            0x70..=0x7F => match self.net.write(off - 0x70, val) {
                NetCmd::None => {}
                NetCmd::Send => {
                    let len = (self.net.len as usize).min(MAX_DATA + 1);
                    let mut buf = [0u8; MAX_DATA + 1];
                    for (i, b) in buf[..len].iter_mut().enumerate() {
                        *b = self.ram[self.phys(self.net.dma.wrapping_add(i as u16))];
                    }
                    self.net.send(&buf[..len]);
                }
                NetCmd::Recv => {
                    let base = self.net.dma;
                    let mut buf = [0u8; MAX_DATA];
                    let n = match self.net.receive() {
                        Some(d) => {
                            buf[..d.len()].copy_from_slice(d);
                            d.len()
                        }
                        None => 0,
                    };
                    for (i, b) in buf[..n].iter().enumerate() {
                        let p = self.phys(base.wrapping_add(i as u16));
                        self.ram[p] = *b;
                    }
                }
                NetCmd::Table => {
                    let base = self.net.dma;
                    for (i, b) in self.net.station_table().iter().enumerate() {
                        let p = self.phys(base.wrapping_add(i as u16));
                        self.ram[p] = *b;
                    }
                }
            },
            _ => {}
        }
    }
}

impl<T: Terminal, D: Storage> Bus for System<'_, T, D> {
    #[inline]
    fn read(&mut self, addr: u16) -> u8 {
        if (IO_BASE..=IO_END).contains(&addr) {
            return self.io_read(addr);
        }
        #[cfg(feature = "nes")]
        if self.nes.decodes(addr) {
            return self.nes_read(addr);
        }
        #[cfg(feature = "atari")]
        if self.atari.decodes(addr) {
            return self.atari_read(addr);
        }
        if self.rom_enabled && addr as u32 >= self.rom_base {
            return self.rom[(addr as u32 - self.rom_base) as usize];
        }
        self.ram[self.phys(addr)]
    }

    #[inline]
    fn write(&mut self, addr: u16, val: u8) {
        if (IO_BASE..=IO_END).contains(&addr) {
            self.io_write(addr, val);
            return;
        }
        #[cfg(feature = "nes")]
        if self.nes.decodes(addr) {
            self.nes_write(addr, val);
            return;
        }
        #[cfg(feature = "atari")]
        if self.atari.decodes(addr) {
            self.atari_write(addr, val);
            return;
        }
        let p = self.phys(addr);
        self.ram[p] = val;
    }
}

/// Powód zatrzymania pętli [`Machine::run`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// Wykorzystano przydział cykli.
    Budget,
    /// Program zapisał rejestr EXIT.
    Exit(u8),
    /// Nieprawidłowy kod operacji.
    IllegalOpcode { pc: u16, opcode: u16 },
}

pub struct Machine<'a, T: Terminal, D: Storage> {
    pub cpu: Cpu,
    pub sys: System<'a, T, D>,
}

impl<'a, T: Terminal, D: Storage> Machine<'a, T, D> {
    /// `ram` – co najmniej 64 KB (4 strony), wielokrotność 16 KB;
    /// `rom` – do 8 KB, odwzorowany tak, by kończył się na $FFFF (8 KB = od $E000);
    /// `clock_hz` – nominalne taktowanie (dla zegara 50 Hz).
    pub fn new(ram: &'a mut [u8], rom: &'a [u8], terminal: T, disk: D, clock_hz: u32) -> Self {
        assert!(ram.len() >= 4 * PAGE_SIZE && ram.len().is_multiple_of(PAGE_SIZE), "RAM: min. 64 KB, wielokrotność 16 KB");
        assert!(ram.len() <= 256 * PAGE_SIZE, "RAM: maks. 4 MB");
        assert!(rom.len() <= ROM_SIZE, "ROM: maks. 8 KB");
        let pages = ram.len() / PAGE_SIZE;
        let mut m = Machine {
            cpu: Cpu::new(),
            sys: System {
                ram,
                rom,
                rom_base: 0x10000 - rom.len() as u32,
                pages,
                mmu: [0, 1, 2, 3],
                rom_enabled: true,
                terminal: TerminalPort::new(terminal),
                disk: DiskController::new(disk),
                timer: Timer::new(clock_hz),
                video: Video::new(clock_hz),
                sound: Psg::new(clock_hz),
                nvram: Nvram::new(),
                net: NetController::new(),
                aux: AuxPort::new(),
                #[cfg(feature = "nes")]
                nes: crate::devices::nes::NesCard::new(),
                #[cfg(feature = "atari")]
                atari: crate::devices::atari::AtariCard::new(),
                keys: 0,
                exit_code: None,
                poll_acc: 0,
            },
        };
        m.reset();
        m
    }

    pub fn reset(&mut self) {
        self.sys.reset();
        self.cpu.reset(&mut self.sys);
    }

    /// Jeden rozkaz. Zwraca liczbę cykli.
    #[inline]
    pub fn step(&mut self) -> u32 {
        let c = self.cpu.step(&mut self.sys);
        self.sys.tick(c);
        self.cpu.set_irq(self.sys.irq());
        c
    }

    /// Wykonuje rozkazy, aż zużyje około `cycles` cykli lub nastąpi zatrzymanie.
    pub fn run(&mut self, cycles: u64) -> StopReason {
        let target = self.cpu.cycles + cycles;
        while self.cpu.cycles < target {
            self.step();
            if let Some(code) = self.sys.exit_code {
                return StopReason::Exit(code);
            }
            if let crate::cpu::CpuState::Halted { pc, opcode } = self.cpu.state {
                return StopReason::IllegalOpcode { pc, opcode };
            }
        }
        StopReason::Budget
    }
}
