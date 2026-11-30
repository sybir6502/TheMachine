//! Porównanie przebiegów: wzorcowy NES kontra przetłumaczona gra na Maszynie.
//!
//! Oba przebiegi dostają ten sam ciąg stanów pada (przyjmowany przez kartę na
//! początku VBlank). Porównywane są: każda klatka obrazu (numery kolorów NES
//! i podkreślenie kolorów w każdej linii) oraz – w chwili przyjęcia każdego NMI –
//! czas wirtualny, rejestry 6502 (PC, A, X, Y, S), cała pamięć RAM NES i suma
//! kontrolna próbek dźwięku.

use crate::ines::Rom;
use crate::refnes::RefNes;
use maszyna_core::devices::nes::NesCard;
use maszyna_core::{Machine, RamDisk, Terminal};
use std::collections::VecDeque;
use std::fmt::Write;

/// Stan w chwili przyjęcia NMI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snap {
    pub cycle: u64,
    pub pc: u16,
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub ram: Vec<u8>,
    pub apu: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    pub pixels: Vec<u8>,
    pub emphasis: Vec<u8>,
}

#[derive(Default)]
pub struct Run {
    pub frames: Vec<Frame>,
    pub nmis: Vec<Snap>,
    /// Błąd zatrzymujący przebieg (np. zatrzymanie 6809).
    pub error: Option<String>,
    /// Cykle 6809 (tylko Maszyna).
    pub cpu6809_cycles: u64,
    pub nes_cycles: u64,
    pub card: Option<maszyna_core::devices::nes::CardStats>,
    /// Rozkazy wykonane przez interpreter 6502 w 6809 / dostępy dynamiczne do urządzeń.
    pub interpreted: u64,
    pub dyn_io: u64,
    pub terminal: String,
    /// Dostępy do rejestrów NES: (cykl, adres, wartość, zapis), bez odczytów $2002,
    /// które nie zmieniają stanu PPU (bit 7 = 0) – takie odczyty w pętlach czekania
    /// karta przewija; moment wyjścia z pętli widać po kolejnych zapisach.
    pub io: Vec<(u64, u16, u8, bool)>,
}

std::thread_local! {
    static IOLOG: std::cell::RefCell<Vec<(u64, u16, u8, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn io_hook(c: u64, a: u16, v: u8, w: bool) {
    if a & 0xE007 == 0x2002 && !w && v & 0x80 == 0 {
        return;
    }
    IOLOG.with(|l| l.borrow_mut().push((c, a, v, w)));
}

/// Ciąg stanów pada: (klatka, przyciski) – od VBlank o podanym numerze.
#[derive(Clone, Debug, Default)]
pub struct Input(pub Vec<(u64, u8)>);

impl Input {
    /// Zapis typu "60:08,70:00,200:01" (klatka:przyciski szesnastkowo).
    pub fn parse(s: &str) -> Result<Input, String> {
        let mut v = Vec::new();
        for part in s.split(|c| c == ',' || c == ' ' || c == '\n').filter(|p| !p.trim().is_empty()) {
            let (f, p) = part.trim().split_once(':').ok_or(format!("'{part}': oczekiwano klatka:przyciski"))?;
            let f: u64 = f.trim().parse().map_err(|_| format!("'{part}': zła klatka"))?;
            let p = u8::from_str_radix(p.trim(), 16).map_err(|_| format!("'{part}': złe przyciski"))?;
            v.push((f, p));
        }
        v.sort();
        Ok(Input(v))
    }

    /// Ustawia w karcie stan, który ma obowiązywać od następnego VBlank.
    pub fn apply_pub(&self, card: &mut NesCard) {
        self.apply(card)
    }

    fn apply(&self, card: &mut NesCard) {
        let next = card.ppu.frames_done + 1;
        if let Some(&(_, p)) = self.0.iter().rev().find(|(f, _)| *f <= next) {
            if card.pads[0] != p {
                card.pads_next = Some([p, 0]);
            }
        }
    }
}

fn frame_of(card: &NesCard) -> Frame {
    Frame { pixels: card.ppu.frame_buf.to_vec(), emphasis: card.ppu.line_emphasis.to_vec() }
}

/// Przebieg wzorcowy.
pub fn run_reference(rom: &Rom, frames: usize, input: &Input, sample_rate: u32) -> Run {
    let mut nes = RefNes::with_sample_rate(rom, sample_rate);
    nes.bus.snaps = Some(Vec::new());
    IOLOG.with(|l| l.borrow_mut().clear());
    nes.bus.card.io_hook = Some(io_hook);
    let mut run = Run::default();
    input.apply(&mut nes.bus.card);
    while run.frames.len() < frames {
        if !nes.run_frame() {
            run.error = Some(format!("6502 zatrzymany: {:?}", nes.cpu.halted));
            break;
        }
        run.frames.push(frame_of(&nes.bus.card));
        input.apply(&mut nes.bus.card);
    }
    run.nmis = nes.bus.snaps.take().unwrap();
    run.io = IOLOG.with(|l| std::mem::take(&mut *l.borrow_mut()));
    run.nes_cycles = nes.bus.card.cycles;
    run.card = Some(nes.bus.card.stats);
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

/// Fizyczny adres strony gry (RAM NES i zmienne biblioteki).
const LOW: usize = crate::translate::P_LOW as usize * 0x4000;

/// Przebieg przetłumaczonej gry na Maszynie: dysk startowy, ROM monitora,
/// polecenie `B` w terminalu.
pub fn run_machine(disk: &[u8], monitor: &[u8], frames: usize, input: &Input, sample_rate: u32, max_6809_cycles: u64) -> Run {
    let mut ram = vec![0u8; 512 * 1024];
    let mut data = disk.to_vec();
    let term = Term { input: b"B\r".iter().copied().collect(), out: String::new() };
    let mut m = Machine::new(&mut ram, monitor, term, RamDisk { data: &mut data }, 2_000_000);
    m.sys.nes.apu.set_sample_rate(sample_rate);
    IOLOG.with(|l| l.borrow_mut().clear());
    m.sys.nes.io_hook = Some(io_hook);
    let mut run = Run::default();
    input.apply(&mut m.sys.nes);
    let (mut last_frames, mut last_nmis) = (0u64, 0u64);
    loop {
        m.step();
        if let Some(code) = m.sys.exit_code {
            let r = m.sys.ram();
            let pc = u16::from_be_bytes([r[LOW + 0x806], r[LOW + 0x807]]);
            run.error = Some(format!("Maszyna zatrzymana, kod ${code:02X}, PC 6502 = ${pc:04X}, PC 6809 = ${:04X}", m.cpu.r.pc));
            break;
        }
        if let maszyna_core::CpuState::Halted { pc, opcode } = m.cpu.state {
            run.error = Some(format!("6809: nieprawidłowy rozkaz ${opcode:04X} pod ${pc:04X}"));
            break;
        }
        if m.sys.nes.nmis_taken != last_nmis {
            last_nmis = m.sys.nes.nmis_taken;
            let (cycle, apu) = (m.sys.nes.cycles, m.sys.nes.apu.checksum);
            let u = m.cpu.r.u;
            let r = m.sys.ram();
            run.nmis.push(Snap {
                cycle,
                pc: u16::from_be_bytes([r[LOW + 0x806], r[LOW + 0x807]]),
                a: r[LOW + 0x804],
                x: r[LOW + 0x801],
                y: r[LOW + 0x803],
                s: (u.wrapping_sub(0x0101)) as u8,
                ram: r[LOW..LOW + 0x800].to_vec(),
                apu,
            });
        }
        let card = &mut m.sys.nes;
        if card.ppu.frames_done != last_frames {
            last_frames = card.ppu.frames_done;
            run.frames.push(frame_of(card));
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
    run.nes_cycles = m.sys.nes.cycles;
    run.card = Some(m.sys.nes.stats);
    let r = m.sys.ram();
    run.interpreted = u32::from_be_bytes([r[LOW + 0x824], r[LOW + 0x825], r[LOW + 0x826], r[LOW + 0x827]]) as u64;
    run.dyn_io = u16::from_be_bytes([r[LOW + 0x818], r[LOW + 0x819]]) as u64;
    run.terminal = m.sys.terminal.host.out.clone();
    run
}

/// Wynik porównania.
pub struct Report {
    pub frames_compared: usize,
    pub frames_equal: usize,
    pub first_frame_diff: Option<(usize, usize)>,
    pub nmis_compared: usize,
    pub nmis_equal: usize,
    pub first_nmi_diff: Option<String>,
    pub io_compared: usize,
    pub first_io_diff: Option<usize>,
    pub text: String,
}

impl Report {
    pub fn identical(&self) -> bool {
        self.frames_equal == self.frames_compared
            && self.nmis_equal == self.nmis_compared
            && self.first_io_diff.is_none()
            && self.frames_compared > 0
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
            let d = r.frames[k].pixels.iter().zip(&t.frames[k].pixels).filter(|(a, b)| a != b).count();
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
            let diffs: Vec<usize> = (0..0x800).filter(|&i| a.ram[i] != b.ram[i]).collect();
            if !diffs.is_empty() {
                let list: Vec<String> = diffs.iter().take(12).map(|&i| format!("${i:04X}:{:02X}/{:02X}", a.ram[i], b.ram[i])).collect();
                let _ = write!(s, "RAM różni się w {} bajtach: {}; ", diffs.len(), list.join(" "));
            }
            if a.apu != b.apu {
                s.push_str("dźwięk różny; ");
            }
            first_nmi = Some(s);
        }
    }
    // dzienniki urządzeń: porównaj wspólną część (do końca krótszego przebiegu)
    let end = r.io.last().map_or(0, |e| e.0).min(t.io.last().map_or(0, |e| e.0));
    let ri: Vec<_> = r.io.iter().filter(|e| e.0 < end).collect();
    let ti: Vec<_> = t.io.iter().filter(|e| e.0 < end).collect();
    let first_io = (0..ri.len().max(ti.len())).find(|&k| ri.get(k) != ti.get(k));
    let mut text = String::new();
    let _ = writeln!(text, "dostępy do urządzeń: {} porównanych, {}", ri.len(), match first_io {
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
    Report {
        frames_compared: n,
        frames_equal: eq,
        first_frame_diff: first,
        nmis_compared: nn,
        nmis_equal: neq,
        first_nmi_diff: first_nmi,
        io_compared: ri.len(),
        first_io_diff: first_io,
        text,
    }
}
