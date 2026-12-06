//! Porównanie przebiegów: wzorcowe Atari kontra program przetłumaczony na 6809
//! i uruchomiony na Maszynie z kartą Atari.
//!
//! Oba przebiegi dostają ten sam ciąg stanów joysticka i klawiszy konsoli
//! (przyjmowany przez kartę na początku VBI). Porównywane są: każda klatka obrazu,
//! w chwili przyjęcia każdego NMI (DLI, VBI) – czas wirtualny, rejestry 6502,
//! pamięć Atari `$0000-$BFFF` (strona 0-7 bajt po bajcie, reszta sumą kontrolną)
//! i suma kontrolna dźwięku – oraz każdy dostęp do rejestru układu.

use crate::cart::Cart;
use crate::refatari::RefAtari;
use maszyna_core::devices::atari::{AtariCard, Controls};
use maszyna_core::{Machine, RamDisk, Terminal};
use std::collections::VecDeque;
use std::fmt::Write;

/// Bajty pamięci porównywane dokładnie (strony 0-7: zmienne, stos, system).
const LOW_RAM: usize = 0x800;

/// Stan w chwili przyjęcia NMI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snap {
    pub cycle: u64,
    pub pc: u16,
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub low: Vec<u8>,
    /// Suma kontrolna pamięci `$0800-$BFFF`.
    pub high: u64,
    pub sound: u32,
}

impl Snap {
    #[allow(clippy::too_many_arguments)]
    pub fn new(cycle: u64, pc: u16, a: u8, x: u8, y: u8, s: u8, mem: impl Fn(u16) -> u8, sound: u32) -> Snap {
        let low = (0..LOW_RAM as u16).map(&mem).collect();
        let mut h: u64 = 0xCBF2_9CE4_8422_2325;
        for a in LOW_RAM as u16..0xC000 {
            h = (h ^ mem(a) as u64).wrapping_mul(0x100_0000_01B3);
        }
        Snap { cycle, pc, a, x, y, s, low, high: h, sound }
    }
}

#[derive(Default)]
pub struct Run {
    pub frames: Vec<Vec<u8>>,
    pub nmis: Vec<Snap>,
    pub error: Option<String>,
    pub cpu6809_cycles: u64,
    pub atari_cycles: u64,
    pub card: Option<maszyna_core::devices::atari::CardStats>,
    pub interpreted: u64,
    pub dyn_io: u64,
    pub io: Vec<(u64, u16, u8, bool)>,
    pub terminal: String,
}

std::thread_local! {
    static IOLOG: std::cell::RefCell<Vec<(u64, u16, u8, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn io_hook(c: u64, a: u16, v: u8, w: bool) {
    // odczyty VCOUNT w pętlach czekania karta może przewijać – nie zapisujemy ich
    if a == 0xD40B && !w {
        return;
    }
    IOLOG.with(|l| l.borrow_mut().push((c, a, v, w)));
}

/// Ciąg stanów sterowania: (klatka, bity) – od VBI o podanym numerze.
/// Bity: b0-3 joystick (góra, dół, lewo, prawo), b4 przycisk, b5 START, b6 SELECT, b7 OPTION.
#[derive(Clone, Debug, Default)]
pub struct Input(pub Vec<(u64, u8)>);

impl Input {
    /// Zapis typu "60:08,70:00" (klatka:bity szesnastkowo); `@plik` czyta z pliku.
    pub fn parse(s: &str) -> Result<Input, String> {
        let text = match s.strip_prefix('@') {
            Some(f) => std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?,
            None => s.to_string(),
        };
        let mut v = Vec::new();
        for it in text.split([',', '\n', ' ']).filter(|t| !t.trim().is_empty()) {
            let (f, b) = it.trim().split_once(':').ok_or(format!("skrypt wejścia: '{it}'"))?;
            let f: u64 = f.trim().parse().map_err(|_| format!("skrypt wejścia: '{it}'"))?;
            let b = u8::from_str_radix(b.trim(), 16).map_err(|_| format!("skrypt wejścia: '{it}'"))?;
            v.push((f, b));
        }
        v.sort();
        Ok(Input(v))
    }

    pub fn bits_at(&self, frame: u64) -> u8 {
        self.0.iter().rev().find(|(f, _)| *f <= frame).map_or(0, |&(_, b)| b)
    }

    /// Ustawia w karcie stan na następne VBI.
    pub fn apply(&self, card: &mut AtariCard) {
        let c = controls(self.bits_at(card.frames_done + 1), None);
        if c != card.controls {
            card.controls_next = Some(c);
        }
    }
}

pub fn controls(bits: u8, key: Option<u8>) -> Controls {
    Controls { sticks: bits & 15, trig: (bits >> 4) & 1, consol: (bits >> 5) & 7, key }
}

/// Przebieg wzorcowy.
pub fn run_reference(cart: Option<Cart>, frames: usize, input: &Input, sample_rate: u32) -> Run {
    let mut at = RefAtari::with_sample_rate(cart, sample_rate);
    at.bus.snaps = Some(Vec::new());
    IOLOG.with(|l| l.borrow_mut().clear());
    at.bus.card.io_hook = Some(io_hook);
    let mut run = Run::default();
    input.apply(&mut at.bus.card);
    while run.frames.len() < frames {
        if !at.run_frame() {
            run.error = Some(format!("6502 zatrzymany: {:?}", at.cpu.halted));
            break;
        }
        run.frames.push(at.bus.card.frame.to_vec());
        input.apply(&mut at.bus.card);
    }
    run.nmis = at.bus.snaps.take().unwrap();
    run.io = IOLOG.with(|l| std::mem::take(&mut *l.borrow_mut()));
    run.atari_cycles = at.bus.card.cycles;
    run
}

struct Term {
    input: VecDeque<u8>,
    out: String,
}

impl Terminal for Term {
    fn poll(&mut self) -> Option<u8> {
        self.input.pop_front()
    }
    fn put(&mut self, b: u8) {
        self.out.push(b as char);
    }
}

/// Rejestry 6502 w pamięci karty (zmienne biblioteki): PC, A, X, Y.
fn regs(card: &AtariCard) -> (u16, u8, u8, u8) {
    let r = &card.sram;
    (u16::from_be_bytes([r[6], r[7]]), r[4], r[1], r[3])
}

/// Przebieg przetłumaczonego programu na Maszynie: dysk startowy, ROM monitora, `B`.
pub fn run_machine(disk: &[u8], monitor: &[u8], frames: usize, input: &Input, sample_rate: u32, max_6809_cycles: u64) -> Run {
    let mut ram = vec![0u8; 1024 * 1024];
    let mut data = disk.to_vec();
    let term = Term { input: b"B\r".iter().copied().collect(), out: String::new() };
    let mut m = Machine::new(&mut ram, monitor, term, RamDisk { data: &mut data }, 2_000_000);
    m.sys.atari.pokey.set_sample_rate(sample_rate);
    IOLOG.with(|l| l.borrow_mut().clear());
    m.sys.atari.io_hook = Some(io_hook);
    let mut run = Run::default();
    input.apply(&mut m.sys.atari);
    let (mut last_frames, mut last_nmis) = (0u64, 0u64);
    loop {
        m.step();
        if let Some(code) = m.sys.exit_code {
            let (pc, ..) = regs(&m.sys.atari);
            run.error = Some(format!("Maszyna zatrzymana, kod ${code:02X}, PC 6502 = ${pc:04X}, PC 6809 = ${:04X}", m.cpu.r.pc));
            break;
        }
        if let maszyna_core::CpuState::Halted { pc, opcode } = m.cpu.state {
            run.error = Some(format!("6809: nieprawidłowy rozkaz ${opcode:04X} pod ${pc:04X}"));
            break;
        }
        if m.sys.atari.nmis_taken != last_nmis {
            last_nmis = m.sys.atari.nmis_taken;
            let s = m.cpu.r.u.wrapping_sub(0x0101) as u8;
            let (pages, cycles, sound) = (m.sys.atari.mem_pages, m.sys.atari.cycles, m.sys.atari.pokey.checksum);
            let (pc, a, x, y) = regs(&m.sys.atari);
            let r = m.sys.ram();
            run.nmis.push(Snap::new(cycles, pc, a, x, y, s, |ad| r.get(AtariCard::phys(pages, ad)).copied().unwrap_or(0xFF), sound));
        }
        let card = &mut m.sys.atari;
        if card.frames_done != last_frames {
            last_frames = card.frames_done;
            run.frames.push(card.frame.to_vec());
            input.apply(card);
            if run.frames.len() >= frames {
                break;
            }
        }
        if m.cpu.cycles > max_6809_cycles {
            run.error = Some(format!("przekroczono limit {max_6809_cycles} cykli 6809 (klatek: {})", run.frames.len()));
            break;
        }
    }
    run.io = IOLOG.with(|l| std::mem::take(&mut *l.borrow_mut()));
    run.cpu6809_cycles = m.cpu.cycles;
    run.atari_cycles = m.sys.atari.cycles;
    run.card = Some(m.sys.atari.stats);
    let r = &m.sys.atari.sram;
    run.interpreted = u32::from_be_bytes([r[0x24], r[0x25], r[0x26], r[0x27]]) as u64;
    run.dyn_io = u16::from_be_bytes([r[0x18], r[0x19]]) as u64;
    run.terminal = m.sys.terminal.host.out.clone();
    run
}

/// Wynik porównania.
pub struct Report {
    pub frames_compared: usize,
    pub frames_equal: usize,
    pub nmis_compared: usize,
    pub nmis_equal: usize,
    pub first_io_diff: Option<usize>,
    pub text: String,
}

impl Report {
    pub fn identical(&self) -> bool {
        self.frames_equal == self.frames_compared && self.nmis_equal == self.nmis_compared && self.first_io_diff.is_none() && self.frames_compared > 0
    }
}

pub fn compare(r: &Run, t: &Run) -> Report {
    let n = r.frames.len().min(t.frames.len());
    let mut eq = 0;
    let mut first = None;
    for k in 0..n {
        if r.frames[k] == t.frames[k] {
            eq += 1;
        } else if first.is_none() {
            let d = r.frames[k].iter().zip(&t.frames[k]).filter(|(a, b)| a != b).count();
            first = Some((k, d));
        }
    }
    let nn = r.nmis.len().min(t.nmis.len());
    let mut neq = 0;
    let mut first_nmi = None;
    for k in 0..nn {
        let (a, b) = (&r.nmis[k], &t.nmis[k]);
        if a == b {
            neq += 1;
        } else if first_nmi.is_none() {
            let mut s = format!("NMI #{k}: ");
            if a.cycle != b.cycle {
                let _ = write!(s, "cykl {} / {}; ", a.cycle, b.cycle);
            }
            if (a.pc, a.a, a.x, a.y, a.s) != (b.pc, b.a, b.x, b.y, b.s) {
                let _ = write!(
                    s,
                    "rejestry PC={:04X} A={:02X} X={:02X} Y={:02X} S={:02X} / PC={:04X} A={:02X} X={:02X} Y={:02X} S={:02X}; ",
                    a.pc, a.a, a.x, a.y, a.s, b.pc, b.a, b.x, b.y, b.s
                );
            }
            let diffs: Vec<usize> = (0..LOW_RAM).filter(|&i| a.low[i] != b.low[i]).collect();
            if !diffs.is_empty() {
                let list: Vec<String> = diffs.iter().take(12).map(|&i| format!("${i:04X}:{:02X}/{:02X}", a.low[i], b.low[i])).collect();
                let _ = write!(s, "RAM $0000-$07FF różni się w {} bajtach: {}; ", diffs.len(), list.join(" "));
            }
            if a.high != b.high {
                s.push_str("RAM $0800-$BFFF różna; ");
            }
            if a.sound != b.sound {
                s.push_str("dźwięk różny; ");
            }
            first_nmi = Some(s);
        }
    }
    let end = r.io.last().map_or(0, |e| e.0).min(t.io.last().map_or(0, |e| e.0));
    let ri: Vec<_> = r.io.iter().filter(|e| e.0 < end).collect();
    let ti: Vec<_> = t.io.iter().filter(|e| e.0 < end).collect();
    let first_io = (0..ri.len().max(ti.len())).find(|&k| ri.get(k) != ti.get(k));
    let mut text = String::new();
    let _ = writeln!(text, "dostępy do układów: {} porównanych, {}", ri.len(), match first_io {
        None => "identyczne (cykl, adres, wartość)".to_string(),
        Some(k) => format!("pierwsza różnica #{k}: wzorzec {:?} / Maszyna {:?}", ri.get(k), ti.get(k)),
    });
    let _ = writeln!(text, "klatki: {eq}/{n} identycznych");
    if let Some((k, d)) = first {
        let _ = writeln!(text, "  pierwsza różnica: klatka {k} ({d} punktów)");
    }
    let _ = writeln!(text, "NMI: {neq}/{nn} identycznych (czas, PC, A, X, Y, S, RAM, dźwięk)");
    if let Some(s) = &first_nmi {
        let _ = writeln!(text, "  pierwsza różnica: {s}");
    }
    if r.frames.len() != t.frames.len() {
        let _ = writeln!(text, "liczba klatek: wzorzec {}, Maszyna {}", r.frames.len(), t.frames.len());
    }
    Report { frames_compared: n, frames_equal: eq, nmis_compared: nn, nmis_equal: neq, first_io_diff: first_io, text }
}
