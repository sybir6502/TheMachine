//! Przygotowuje dane do flasha: ROM monitora i dysk startowy z MASZYNA BASIC.

use std::path::PathBuf;

fn asm(root: &std::path::Path, file: &str) -> maszyna_asm::Assembly {
    let p = root.join(file);
    println!("cargo:rerun-if-changed={}", p.display());
    maszyna_asm::assemble_file(&p).unwrap_or_else(|errs| {
        for e in &errs {
            println!("cargo:warning={e}");
        }
        panic!("błędy asemblacji {file}")
    })
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    // memory.x dla linkera
    std::fs::copy("memory.x", out.join("memory.x")).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed={}", root.join("sw/rom.inc").display());

    // ROM monitora $E000-$FFFF
    let rom = asm(&root, "rom/monitor.asm");
    std::fs::write(out.join("monitor.bin"), rom.image(0xE000, 0xFFFF, 0xFF)).unwrap();

    // dysk startowy: sektor 0 = "M9", adres ładowania, startu, liczba sektorów, etykieta;
    // dalej program. Reszta dysku (sloty SAVE) to zera – nie zajmuje flasha.
    let basic = asm(&root, "sw/basic.asm");
    let (lo, hi) = basic.range().unwrap();
    let prog = basic.image(lo, hi, 0);
    let n = prog.len().div_ceil(512);
    let mut img = vec![0u8; (1 + n) * 512];
    img[0..2].copy_from_slice(b"M9");
    img[2..4].copy_from_slice(&lo.to_be_bytes());
    img[4..6].copy_from_slice(&basic.entry.unwrap_or(lo).to_be_bytes());
    img[6..8].copy_from_slice(&(n as u16).to_be_bytes());
    let label = b"MASZYNA BASIC (Pico)";
    img[0x10..0x10 + label.len()].copy_from_slice(label);
    img[512..512 + prog.len()].copy_from_slice(&prog);
    std::fs::write(out.join("basic_disk.bin"), img).unwrap();
}
