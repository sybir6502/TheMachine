//! Profil: na co idą cykle 6809 (biblioteka wg procedur, kod tłumaczony wg bloków NES).
use maszyna_nes::compare::Input;
use maszyna_nes::ines::Rom;
use maszyna_nes::translate::{translate, Options};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let rom = Rom::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    let frames: u64 = a[2].parse().unwrap();
    let input = Input::parse(a.get(3).map(|s| s.as_str()).unwrap_or("")).unwrap();
    let mon = maszyna_asm::assemble_file(std::path::Path::new("rom/monitor.asm")).unwrap();
    let monitor = mon.image(0xE000, 0xFFFF, 0xFF);
    let out = translate(&rom, &Options::default()).unwrap();
    // symbole biblioteki z pierwszej części źródła
    let rt_end = out.symbols["RT_END"];
    let is_code_label = |n: &str| (n.starts_with('L') && n.len() >= 5 && u16::from_str_radix(&n[1..5], 16).is_ok()) || n.starts_with('W') || n.starts_with('Z') || n.starts_with('F');
    let mut rt: Vec<(u16, String)> = out.symbols.iter().filter(|(n, a)| **a >= 0x0A00 && **a < rt_end && !is_code_label(n) && !(n.starts_with('H') && n.len() == 3) && !n.starts_with("H") ).map(|(n, a)| (*a, n.clone())).collect();
    rt.push((rt_end, "RT_END".into()));
    rt.sort();
    let mut ram = vec![0u8; 512 * 1024];
    let mut data = out.disk.clone();
    struct T(std::collections::VecDeque<u8>);
    impl maszyna_core::Terminal for T { fn poll(&mut self) -> Option<u8> { self.0.pop_front() } fn put(&mut self, _b: u8) {} }
    let mut m = maszyna_core::Machine::new(&mut ram, &monitor, T(b"B\r".iter().copied().collect()), maszyna_core::RamDisk { data: &mut data }, 2_000_000);
    input.apply_pub(&mut m.sys.nes);
    let mut hist: std::collections::HashMap<String, u64> = Default::default();
    let mut groups: std::collections::BTreeMap<&str, u64> = Default::default();
    let mut lf = 0;
    let mut cur_block = String::from("?");
    let entries: std::collections::HashMap<(u16, u8), u16> = out.entries.iter().map(|(n, a)| ((*a, out.entry_banks[n]), *n)).collect();
    let mut interp_c = 0u64;
    while m.sys.nes.ppu.frames_done < frames {
        let pc = m.cpu.r.pc;
        let bank = if pc >= 0xC000 { m.sys.mmu[3] } else { 0 };
        if let Some(n) = entries.get(&(pc, bank)) { cur_block = format!("blok {n:04X}"); }
        let c = m.step() as u64;
        let key = if (0x0A00..rt_end).contains(&pc) && rt.first().is_some_and(|f| pc >= f.0) {
            let i = rt.partition_point(|(a, _)| *a <= pc) - 1;
            let name = &rt[i].1;
            if name.starts_with("I_") || name.starts_with("H") { interp_c += c; }
            let group = if name.starts_with("I_") || name == "IHND" || name == "ICYC" || name == "ILEN" || name == "MAPCODE" { "interpreter" }
                else if matches!(name.as_str(), "LOOKUP" | "LK_FIX" | "LK_NONE" | "RT_RTS" | "RT_DISP" | "RT_TOI" | "RT_RTI" | "RTI_I" | "RT_JMPI" | "RT_FAR") { "skoki dynamiczne/dalekie" }
                else if matches!(name.as_str(), "PRECISE" | "REVLOOK" ) || name.starts_with("RVL") { "tryb dokładny" }
                else { "procedury pomocnicze" };
            *groups.entry(group).or_default() += c;
            format!("rt {name}")
        } else if pc >= 0xFE00 { *groups.entry("okna czasu (karta)").or_default() += c; "karta".into() } else { *groups.entry("kod tłumaczony").or_default() += c; cur_block.clone() };
        *hist.entry(key).or_default() += c;
        if m.sys.nes.ppu.frames_done != lf { lf = m.sys.nes.ppu.frames_done; input.apply_pub(&mut m.sys.nes); }
    }
    let total: u64 = hist.values().sum();
    let mut v: Vec<_> = hist.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    println!("razem {total} cykli 6809 ({:.2} MHz przy 60 kl/s)", total as f64 / frames as f64 * 60.0 / 1e6);
    for (g, c) in &groups { println!("  {:6.2}%  {g}", *c as f64 * 100.0 / total as f64); }
    for (k, c) in v.iter().take(25) { println!("{:6.2}%  {c:10}  {k}", *c as f64 * 100.0 / total as f64); }
    let _ = interp_c;
}
