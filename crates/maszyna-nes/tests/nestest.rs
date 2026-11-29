//! Interpreter 6502 kontra wzorcowy ślad nestest (kevtris): rejestry, cykle i
//! położenie PPU po każdym rozkazie. ROM testowy nie jest częścią repozytorium –
//! test działa, gdy zmienna MASZYNA_NES_TESTS wskazuje katalog z nestest.nes i nestest.log.

use maszyna_nes::ines::Rom;
use maszyna_nes::refnes::RefNes;

#[test]
fn nestest_log() {
    let Ok(dir) = std::env::var("MASZYNA_NES_TESTS") else {
        eprintln!("pominięto: brak MASZYNA_NES_TESTS");
        return;
    };
    let dir = std::path::Path::new(&dir);
    let rom = Rom::parse(&std::fs::read(dir.join("nestest.nes")).unwrap()).unwrap();
    let log = std::fs::read_to_string(dir.join("nestest.log")).unwrap();
    let mut nes = RefNes::new(&rom);
    nes.cpu.r.pc = 0xC000;
    nes.cpu.r.p = 0x24;
    for (n, line) in log.lines().enumerate() {
        let pc = u16::from_str_radix(&line[0..4], 16).unwrap();
        let field = |name: &str| -> u64 {
            let i = line.find(name).unwrap() + name.len();
            let rest = line[i..].trim_start();
            let end = rest.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(rest.len());
            let radix = if name == "CYC:" { 10 } else { 16 };
            u64::from_str_radix(&rest[..end], radix).unwrap()
        };
        let r = nes.cpu.r;
        let got = (r.pc, r.a, r.x, r.y, r.p, r.s, nes.bus.card.cycles);
        let want = (pc, field("A:") as u8, field("X:") as u8, field("Y:") as u8, field("P:") as u8, field("SP:") as u8, field("CYC:"));
        assert_eq!(got, want, "linia {}: {line}", n + 1);
        let ppu = &line[line.find("PPU:").unwrap() + 4..];
        let mut it = ppu.split(',').map(|s| s.trim().split_whitespace().next().unwrap().parse::<u16>().unwrap());
        let (sl, dot) = (it.next().unwrap(), it.next().unwrap());
        let p = &nes.bus.card.ppu;
        // nestest liczy linie od -1 (= 261)
        let our_sl = if p.scanline == 261 { 261 } else { p.scanline };
        assert_eq!((our_sl, p.dot), (if sl > 261 { 261 } else { sl }, dot), "PPU, linia {}: {line}", n + 1);
        nes.cpu.step(&mut nes.bus);
    }
    // wynik testu: $02 i $03 = 0
    assert_eq!((nes.bus.ram[2], nes.bus.ram[3]), (0, 0));
}
