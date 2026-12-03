//! Dyski PS/M wbudowane w firmware Pico: biblioteka dysków we flashu (symulowanym w RAM),
//! start `B PSM` / `B BAZA` z monitora i odświeżanie dysków po aktualizacji firmware.
//! Obrazy budowane tak jak w `pico/build.rs`.

use maszyna_core::devices::flashlib::BLOCK;
use maszyna_core::devices::psmfs;
use maszyna_core::{Builtin, Flash, FlashLibrary, Machine, StopReason, Storage};
use maszyna_host::psm::{PsmFs, PSM_SYSTEM};
use maszyna_host::term::ScriptTerminal;
use maszyna_host::MONITOR_ROM;
use std::path::Path;

struct RamFlash {
    mem: Vec<u8>,
    erases: usize,
}

impl Flash for &mut RamFlash {
    fn size(&self) -> u32 {
        self.mem.len() as u32
    }
    fn read(&mut self, offset: u32, buf: &mut [u8]) {
        let o = offset as usize;
        buf.copy_from_slice(&self.mem[o..o + buf.len()]);
    }
    fn write_block(&mut self, offset: u32, data: &[u8; BLOCK]) -> bool {
        let o = offset as usize;
        self.mem[o..o + BLOCK].copy_from_slice(data);
        self.erases += 1;
        true
    }
}

fn com(file: &str) -> Vec<u8> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw").join(file);
    let a = maszyna_asm::assemble_file(&p).unwrap_or_else(|e| panic!("{e:?}"));
    let (lo, hi) = a.range().unwrap();
    assert_eq!(lo, 0x1000);
    a.image(lo, hi, 0)
}

fn image(kb: usize, label: &str, files: &[(&str, Vec<u8>)]) -> &'static [u8] {
    let mut img = vec![0u8; kb * 1024];
    assert!(psmfs::format(&mut img, PSM_SYSTEM, label.as_bytes()));
    for (name, data) in files {
        assert!(psmfs::add_file(&mut img, name.as_bytes(), data), "{name}");
    }
    let len = psmfs::seal(&mut img);
    img.truncate(len);
    img.leak()
}

/// Uruchamia Maszynę z biblioteką we flashu; kończy się `Q` w monitorze.
fn run(flash: &mut RamFlash, builtins: &[Builtin], input: &str) -> String {
    let lib = FlashLibrary::open(flash, builtins);
    let mut ram = vec![0u8; 128 * 1024];
    let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(input), lib, 2_000_000);
    m.sys.disk.dev.mount(0, b"BASIC").unwrap();
    let r = m.run(400_000_000);
    let out = m.sys.terminal.host.output_text();
    assert_eq!(r, StopReason::Exit(0), "{out}");
    m.sys.disk.dev.flush();
    out
}

#[test]
fn psm_and_baza_disks_in_flash() {
    static BASIC: [u8; 512] = [0; 512];
    let stat = com("psm/stat.asm");
    let psm1 = image(384, "PS/M (Pico)", &[("STAT.COM", stat.clone()), ("HELLO.COM", com("psm/hello.asm"))]);
    let baza = image(256, "BAZA (Pico)", &[("BAZA.COM", com("baza/baza.asm")), ("STAT.COM", stat.clone())]);
    let v1 = [
        Builtin { name: b"BASIC", image: &BASIC, kb: 64 },
        Builtin { name: b"PSM", image: psm1, kb: 384 },
        Builtin { name: b"BAZA", image: baza, kb: 256 },
    ];
    let mut flash = RamFlash { mem: vec![0xFF; 1536 * 1024], erases: 0 };

    let out = run(
        &mut flash,
        &v1,
        "B nie-ma\nB psm\nDIR\nHELLO\nSAVE 2 MOJ.BIN\nBYE\nB BAZA\nBAZA\n\
         CREATE OSOBY\nIMIE,C,10\n\nAPPEND\nAla\nOla\n\nLIST\nQUIT\nDIR\nBYE\nQ\n",
    );
    assert!(out.contains("Nie ma takiego dysku"), "{out}");
    assert!(out.contains("PS/M 1.0 dla Maszyny 6809"), "{out}");
    assert!(out.contains("A: STAT     COM : HELLO    COM\r\n"), "{out}");
    assert!(out.contains("Witaj w PS/M!"), "{out}");
    assert!(out.contains("BAZA 1.0"), "{out}");
    assert!(out.contains("      2  Ola"), "{out}");
    assert!(out.contains("A: BAZA     COM : STAT     COM : OSOBY    DBF"), "{out}");

    // ten sam firmware jeszcze raz: nic nie jest zapisywane do flasha
    let before = flash.erases;
    drop(FlashLibrary::open(&mut flash, &v1));
    assert_eq!(flash.erases, before);

    // nowy firmware: zmieniony HELLO.COM, nowy PIP.COM; pliki użytkownika zostają
    let psm2 = image(
        384,
        "PS/M (Pico)",
        &[("STAT.COM", stat), ("HELLO.COM", com("psm/dump.asm")), ("PIP.COM", com("psm/pip.asm"))],
    );
    let v2 = [
        Builtin { name: b"BASIC", image: &BASIC, kb: 64 },
        Builtin { name: b"PSM", image: psm2, kb: 384 },
        Builtin { name: b"BAZA", image: baza, kb: 256 },
    ];
    let out = run(&mut flash, &v2, "B PSM\nDIR\nHELLO\nBYE\nQ\n");
    assert!(out.contains("A: STAT     COM : HELLO    COM : MOJ      BIN : PIP      COM"), "{out}");
    assert!(!out.contains("Witaj w PS/M!"), "HELLO.COM to teraz DUMP: {out}");

    // obraz dysku PSM czytany narzędziami z PC
    let mut lib = FlashLibrary::open(&mut flash, &v2);
    lib.mount(0, b"PSM").unwrap();
    let mut img = vec![0u8; 384 * 1024];
    for (lba, sec) in img.chunks_mut(512).enumerate() {
        lib.read_sector(0, lba as u32, sec.try_into().unwrap());
    }
    let fs = PsmFs::open(&mut img).unwrap();
    assert_eq!(fs.label(), "PS/M (Pico)");
    assert_eq!(fs.read("MOJ.BIN").unwrap().len(), 2 * 256);
}

