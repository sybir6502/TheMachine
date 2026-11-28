//! Testy całej Maszyny: ROM monitora + programy z katalogu sw/ startowane z dysku.

use maszyna_core::{Machine, NullDisk, RamDisk, StopReason};
use maszyna_host::disk::boot_image;
use maszyna_host::term::ScriptTerminal;
use maszyna_host::MONITOR_ROM;
use std::path::Path;

const CLOCK: u32 = 2_000_000;

fn sw(name: &str) -> (Vec<u8>, u16, u16) {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw").join(name);
    let a = maszyna_asm::assemble_file(&p).unwrap_or_else(|e| panic!("{e:?}"));
    let (lo, hi) = a.range().unwrap();
    (a.image(lo, hi, 0), lo, a.entry.unwrap_or(lo))
}

/// Uruchamia Maszynę z podanym wejściem; zwraca (wyjście terminala, powód zatrzymania, cykle).
fn session(disk: Option<&mut [u8]>, ram_kb: usize, input: &str, max_cycles: u64) -> (String, StopReason, u64) {
    let mut ram = vec![0u8; ram_kb * 1024];
    let term = ScriptTerminal::new(input);
    macro_rules! go {
        ($m:expr) => {{
            let mut m = $m;
            let r = m.run(max_cycles);
            (m.sys.terminal.host.output_text(), r, m.cpu.cycles)
        }};
    }
    match disk {
        Some(d) => go!(Machine::new(&mut ram, MONITOR_ROM, term, RamDisk { data: d }, CLOCK)),
        None => go!(Machine::new(&mut ram, MONITOR_ROM, term, NullDisk, CLOCK)),
    }
}

fn boot_disk(name: &str) -> Vec<u8> {
    let (prog, load, exec) = sw(name);
    boot_image(&prog, load, exec, 256).unwrap()
}

#[test]
fn monitor_starts_and_quits() {
    let (out, stop, _) = session(None, 512, "I\nQ\n", 10_000_000);
    assert_eq!(stop, StopReason::Exit(0));
    assert!(out.contains("MASZYNA 6809"), "{out}");
    assert!(out.contains("RAM: 512 KB"), "{out}");
    assert!(out.contains("Dysk: brak"), "{out}");
}

#[test]
fn monitor_memory_commands() {
    let (out, _, _) = session(None, 256, "E 2000 48 49 21\nD 2000 10\nF 2100 10 5A\nD 2100 10\nM 2 7\nM\nQ\n", 10_000_000);
    assert!(out.contains("2000: 48 49 21"), "{out}");
    assert!(out.contains("HI!"), "{out}");
    assert!(out.contains("2100: 5A 5A 5A"), "{out}");
    assert!(out.contains("MMU: 00 01 07 03"), "{out}");
}

#[test]
fn boot_hello_from_disk() {
    let mut disk = boot_disk("hello.asm");
    let (out, stop, _) = session(Some(&mut disk), 512, "B\nQ\n", 10_000_000);
    assert_eq!(stop, StopReason::Exit(0));
    assert!(out.contains("Witaj! Tu program z dysku"), "{out}");
}

#[test]
fn bank_switching_256k_and_512k() {
    for kb in [256usize, 512] {
        let mut disk = boot_disk("banktest.asm");
        let (out, stop, _) = session(Some(&mut disk), kb, "B\nQ\n", 50_000_000);
        assert_eq!(stop, StopReason::Exit(0), "{out}");
        assert!(out.contains(&format!("OK, sprawne: {kb} KB RAM")), "{out}");
    }
}

#[test]
fn disk_write_and_read_back() {
    let mut disk = vec![0u8; 64 * 512];
    let (out, _, _) = session(Some(&mut disk), 256, "F 3000 200 C3\nW 7 3000\nQ\n", 10_000_000);
    assert!(!out.contains("Blad"), "{out}");
    assert!(disk[7 * 512..8 * 512].iter().all(|&b| b == 0xC3));
    assert!(disk[6 * 512..7 * 512].iter().all(|&b| b == 0));
    let (out, _, _) = session(Some(&mut disk), 256, "L 7 4000\nD 41F0 10\nL 64 4000\nQ\n", 10_000_000);
    assert!(out.contains("41F0: C3 C3"), "{out}");
    assert!(out.contains("Blad dysku"), "{out}"); // LBA $64 = 100 > 64 sektory
}

#[test]
fn timer_interrupts_count_seconds() {
    let mut disk = boot_disk("timer.asm");
    let (out, stop, cycles) = session(Some(&mut disk), 256, "B\nQ\n", 30_000_000);
    assert_eq!(stop, StopReason::Exit(0), "{out}");
    assert!(out.contains("1 2 3 4 5"), "{out}");
    // 5 s przy 2 MHz = 10 mln cykli
    assert!((10_000_000..11_000_000).contains(&cycles), "cykle: {cycles}");
}

#[test]
fn swi_breakpoint_dumps_registers() {
    let (out, _, _) = session(None, 256, "E 2000 86 42 C6 07 3F\nG 2000\nQ\n", 10_000_000);
    assert!(out.contains("A=42 B=07"), "{out}");
    assert!(out.contains("PC=2005"), "{out}");
}

#[test]
fn rom_api_table_matches_include() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom/monitor.asm");
    let rom = maszyna_asm::assemble_file(&p).unwrap();
    let inc = maszyna_asm::assemble(&std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/rom.inc"),
    ).unwrap()).unwrap();
    // każdy wpis tablicy skoków (JMP xxxx) prowadzi do procedury o tej samej nazwie
    for name in ["WARM", "GETC", "PUTC", "PUTS", "PUTHEX", "CRLF", "CHKC", "DREAD", "DWRITE", "GETLINE", "PUTHEX4"] {
        let slot = inc.symbol(name).unwrap() as usize;
        assert_eq!(rom.mem[slot], Some(0x7E), "{name}");
        let target = u16::from_be_bytes([rom.mem[slot + 1].unwrap(), rom.mem[slot + 2].unwrap()]);
        assert_eq!(Some(target), rom.symbol(name), "{name}");
    }
    let end = rom.symbol("ROMEND").unwrap();
    assert!(end < 0xFF00, "ROM za duży: ${end:04X}");
}

#[test]
fn basic_interpreter() {
    let mut disk = boot_image(&sw("basic.asm").0, 0x1000, 0x1000, 1024).unwrap();
    let input = "B
10 FOR I=1 TO 3
20 GOSUB 100
30 NEXT I
40 PRINT \"S=\";S
50 END
100 S=S+I*I:RETURN
RUN
PRINT 7/2, -7 MOD 3, 2+3*4, (1<2) AND (3>2), $10
SAVE 2
NEW
LOAD 2
LIST 20
BANK 9:POKE $8000,77:BANK 10:POKE $8000,88:BANK 9:PRINT PEEK($8000):BANK 2
PRINT 1/0
BYE
Q
";
    let (out, stop, _) = session(Some(&mut disk), 512, input, 200_000_000);
    assert_eq!(stop, StopReason::Exit(0), "{out}");
    assert!(out.contains("MASZYNA BASIC"), "{out}");
    assert!(out.contains("S=14\r\n"), "{out}");
    assert!(out.contains("3       -1      14      1       16"), "{out}");
    assert!(out.contains("20 GOSUB 100\r\nOK"), "{out}");
    assert!(out.contains("77\r\n"), "{out}");
    assert!(out.contains("?DZIELENIE PRZEZ ZERO"), "{out}");
    // program zapisany w slocie 2 (LBA 128 + 2*64)
    assert_eq!(&disk[256 * 512..256 * 512 + 2], b"BP");
}
