//! Porównanie w kroku: przy każdym wejściu do przetłumaczonego bloku stan 6502
//! Maszyny (A, X, Y, S, N Z C, V z kopii, RAM, cykl) kontra wzorzec w tym samym PC i cyklu.
use maszyna_nes::compare::Input;
use maszyna_nes::ines::Rom;
use maszyna_nes::refnes::{trace_hints, RefNes};
use maszyna_nes::translate::{translate, Options};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let rom = Rom::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    let frames: u64 = a[2].parse().unwrap();
    let input = Input::parse(a.get(3).map(|s| s.as_str()).unwrap_or("")).unwrap();
    let trace: usize = std::env::var("TRACE").ok().map(|s| s.parse().unwrap()).unwrap_or(0);
    let opts = if trace > 0 { trace_hints(&rom, trace, &input) } else { Options::default() };
    let mon = maszyna_asm::assemble_file(std::path::Path::new("rom/monitor.asm")).unwrap();
    let monitor = mon.image(0xE000, 0xFFFF, 0xFF);
    let out = translate(&rom, &opts).unwrap();
    if let Ok(p) = std::env::var("LISTING") { std::fs::write(p, &out.source).unwrap(); }
    let rev: std::collections::HashMap<(u16, u8), u16> = out.entries.iter().map(|(n, a)| ((*a, out.entry_banks[n]), *n)).collect();
    let mut nes = RefNes::new(&rom);
    let mut ram = vec![0u8; 512 * 1024];
    let mut data = out.disk.clone();
    struct T(std::collections::VecDeque<u8>);
    impl maszyna_core::Terminal for T { fn poll(&mut self) -> Option<u8> { self.0.pop_front() } fn put(&mut self, _b: u8) {} }
    let mut m = maszyna_core::Machine::new(&mut ram, &monitor, T(b"B\r".iter().copied().collect()), maszyna_core::RamDisk { data: &mut data }, 2_000_000);
    input.apply_pub(&mut m.sys.nes);
    input.apply_pub(&mut nes.bus.card);
    let low = 8 * 0x4000;
    let (mut lf, mut rf) = (0u64, 0u64);
    let mut checked = 0u64;
    let mut prev: Vec<u16> = Vec::new();
    let mut hist: std::collections::VecDeque<(u16, u8, u16)> = Default::default();
    while m.sys.nes.ppu.frames_done < frames {
        let pc = m.cpu.r.pc;
        if m.sys.nes.enabled {
            let bank = if pc >= 0xC000 { m.sys.mmu[3] } else { 0 };
            if let Some(&l) = rev.get(&(pc, bank)) {
                let t = m.sys.nes.cycles + m.sys.nes.stall as u64;
                // wzorzec do tego samego punktu
                while !(nes.cpu.r.pc == l && nes.bus.card.cycles + nes.bus.card.stall as u64 >= t) && nes.bus.card.cycles <= t + 100 {
                    nes.cpu.step(&mut nes.bus);
                    if nes.bus.card.ppu.frames_done != rf { rf = nes.bus.card.ppu.frames_done; input.apply_pub(&mut nes.bus.card); }
                }
                let r = m.sys.ram();
                let cc = m.cpu.r.cc;
                let p6809 = ((cc & 8) << 4) | ((r[low + 0x830] & 2) << 5) | ((cc & 4) >> 1) | (cc & 1);
                let st = (m.cpu.r.a, r[low + 0x801], r[low + 0x803], (m.cpu.r.u.wrapping_sub(0x101)) as u8);
                let rr = &nes.cpu.r;
                let rst = (rr.a, rr.x, rr.y, rr.s);
                let ramdiff: Vec<usize> = (0..0x800).filter(|&i| r[low + i] != nes.bus.ram[i]).collect();
                let pmask = 0xC3;
                if nes.cpu.r.pc != l || st != rst || (p6809 & pmask) != (rr.p & pmask) || !ramdiff.is_empty() || nes.bus.card.cycles + nes.bus.card.stall as u64 != t {
                    println!("RÓŻNICA przy wejściu do bloku {l:04X} (sprawdzono {checked}), cykl Maszyny {t}, wzorca {} (PC {:04X})", nes.bus.card.cycles, nes.cpu.r.pc);
                    println!("  Maszyna A={:02X} X={:02X} Y={:02X} S={:02X} P={:02X}", st.0, st.1, st.2, st.3, p6809);
                    println!("  wzorzec A={:02X} X={:02X} Y={:02X} S={:02X} P={:02X}", rst.0, rst.1, rst.2, rst.3, rr.p & pmask);
                    println!("  RAM: {:?}", ramdiff.iter().take(10).map(|&i| format!("{i:04X}:{:02X}/{:02X}", r[low + i], nes.bus.ram[i])).collect::<Vec<_>>());
                    println!("  poprzednie bloki: {:X?}", &prev[prev.len().saturating_sub(8)..]);
                    return;
                }
                checked += 1;
                prev.push(l);
                if prev.len() > 64 { prev.drain(..32); }
            }
        }
        hist.push_back((pc, m.sys.mmu[3], m.cpu.r.s));
        if hist.len() > 40 { hist.pop_front(); }
        m.step();
        if m.sys.exit_code.is_some() || m.cpu.is_halted() {
            println!("zatrzymanie: {:?}, ostatnie bloki {:X?}", m.cpu.state, &prev[prev.len().saturating_sub(8)..]);
            for (p, b, sp) in &hist { println!("  6809 {p:04X} bank {b} S={sp:04X}"); }
            return;
        }
        if m.sys.nes.ppu.frames_done != lf { lf = m.sys.nes.ppu.frames_done; input.apply_pub(&mut m.sys.nes); }
    }
    println!("zgodne: {checked} wejść do bloków");
}
