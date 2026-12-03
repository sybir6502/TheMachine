//! Asembluje ROM monitora (rom/monitor.asm) przy każdej kompilacji.

use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let src = root.join("rom/monitor.asm");
    println!("cargo:rerun-if-changed={}", src.display());

    let asm = match maszyna_asm::assemble_file(&src) {
        Ok(a) => a,
        Err(errs) => {
            for e in &errs {
                println!("cargo:warning={e}");
            }
            panic!("błędy asemblacji ROM ({})", errs.len());
        }
    };
    if let Some(a) = (0xFF00..=0xFF7F).find(|&a| asm.mem[a].is_some()) {
        panic!("ROM zawiera dane w obszarze I/O (${a:04X}) – kod monitora jest za długi");
    }
    if (0..0xE000).any(|a| asm.mem[a].is_some()) {
        panic!("ROM zawiera dane poniżej $E000");
    }
    let image = asm.image(0xE000, 0xFFFF, 0xFF);
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("monitor.bin");
    std::fs::write(out, image).unwrap();

    // system PS/M: kod $C000-$D3FF (dane systemu od $D400)
    for f in ["sw/psm/psm.asm", "sw/psm/psm.inc", "sw/rom.inc"] {
        println!("cargo:rerun-if-changed={}", root.join(f).display());
    }
    let psm = match maszyna_asm::assemble_file(&root.join("sw/psm/psm.asm")) {
        Ok(a) => a,
        Err(errs) => {
            for e in &errs {
                println!("cargo:warning={e}");
            }
            panic!("błędy asemblacji PS/M ({})", errs.len());
        }
    };
    let (lo, hi) = psm.range().unwrap();
    if lo != 0xC000 || hi >= 0xD400 {
        panic!("kod PS/M poza obszarem $C000-$D3FF (${lo:04X}-${hi:04X})");
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("psm.bin");
    std::fs::write(out, psm.image(lo, hi, 0)).unwrap();
}
