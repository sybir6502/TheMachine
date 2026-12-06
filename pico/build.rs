//! Przygotowuje dane do flasha: ROM monitora, dysk startowy z MASZYNA BASIC oraz dyski
//! PS/M: systemowy (PSM) i z bazą danych (BAZA) oraz dziennikiem łączności LOG.

use maszyna_core::devices::psmfs;
use std::path::{Path, PathBuf};

fn asm(root: &Path, file: &str) -> maszyna_asm::Assembly {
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

    // dyski PS/M
    for f in ["sw/psm/psm.inc", "sw/psm/lib.inc", "sw/psm/dsk.inc"] {
        println!("cargo:rerun-if-changed={}", root.join(f).display());
    }
    for f in ["tekst.inc", "liczby.inc", "dbf.inc", "wyraz.inc"] {
        println!("cargo:rerun-if-changed={}", root.join("sw/baza").join(f).display());
    }
    let sys = asm(&root, "sw/psm/psm.asm");
    let (lo, hi) = sys.range().unwrap();
    assert!(lo == psmfs::LOAD && hi < 0xD400, "kod PS/M poza $C000-$D3FF");
    let system = sys.image(lo, hi, 0);
    let com = |file: &str| {
        let a = asm(&root, file);
        let (lo, hi) = a.range().unwrap();
        assert_eq!(lo, 0x1000, "{file}: program .COM musi zaczynać się od $1000");
        a.image(lo, hi, 0)
    };
    let stat = com("sw/psm/stat.asm");
    let pip = com("sw/psm/pip.asm");
    disk(
        &out.join("psm_disk.bin"),
        PSM_KB,
        &system,
        b"PS/M (Pico)",
        &[
            ("STAT.COM", stat.clone()),
            ("PIP.COM", pip.clone()),
            ("FORMAT.COM", com("sw/psm/format.asm")),
            ("DUMP.COM", com("sw/psm/dump.asm")),
            ("HELLO.COM", com("sw/psm/hello.asm")),
            ("BASIC.COM", prog),
        ],
    );
    disk(
        &out.join("baza_disk.bin"),
        BAZA_KB,
        &system,
        b"BAZA (Pico)",
        &[
            ("BAZA.COM", com("sw/baza/baza.asm")),
            ("LOG.COM", pascal(&root, "sw/pascal/log.pas")),
            ("STAT.COM", stat),
            ("PIP.COM", pip),
            ("KLIENCI.DBF", klienci()),
        ],
    );
}

/// Program w Pascalu skompilowany do .COM.
fn pascal(root: &Path, file: &str) -> Vec<u8> {
    let p = root.join(file);
    for f in std::fs::read_dir(p.parent().unwrap()).unwrap() {
        println!("cargo:rerun-if-changed={}", f.unwrap().path().display());
    }
    maszyna_pascal::compile_file(&p).unwrap_or_else(|e| panic!("{e}")).com
}

/// Rozmiary dysków PS/M – muszą się zgadzać z `pico/src/main.rs`.
const PSM_KB: usize = 384;
const BAZA_KB: usize = 256;

/// Obraz dysku PS/M bez końcowych zer.
fn disk(path: &Path, kb: usize, system: &[u8], label: &[u8], files: &[(&str, Vec<u8>)]) {
    let mut img = vec![0u8; kb * 1024];
    assert!(psmfs::format(&mut img, system, label));
    for (name, data) in files {
        assert!(psmfs::add_file(&mut img, name.as_bytes(), data), "{name} nie mieści się na dysku");
    }
    let len = psmfs::seal(&mut img);
    std::fs::write(path, &img[..len]).unwrap();
}

/// Przykładowa baza KLIENCI.DBF (format dBASE III).
fn klienci() -> Vec<u8> {
    let fields: &[(&str, u8, u8, u8)] = &[
        ("NAZWISKO", b'C', 15, 0),
        ("MIASTO", b'C', 12, 0),
        ("WIEK", b'N', 3, 0),
        ("SALDO", b'N', 10, 2),
        ("URODZ", b'D', 8, 0),
        ("VIP", b'L', 1, 0),
    ];
    let rows: &[[&str; 6]] = &[
        ["Kowalski", "Warszawa", "45", "1234.50", "19810312", "T"],
        ["Nowak", "Krakow", "32", "-150.00", "19940701", "F"],
        ["Wisniewska", "Gdansk", "58", "98000.00", "19680123", "T"],
        ["Zielinski", "Poznan", "27", "0.00", "19991105", "F"],
        ["Lewandowska", "Wroclaw", "41", "5600.75", "19850630", "F"],
        ["Kaminski", "Lodz", "66", "21000.00", "19600214", "T"],
    ];
    let reclen: usize = 1 + fields.iter().map(|f| f.2 as usize).sum::<usize>();
    let hdrlen = 32 + 32 * fields.len() + 1;
    let mut d = vec![0u8; 32];
    d[0] = 3;
    d[1..4].copy_from_slice(&[126, 12, 3]);
    d[4..8].copy_from_slice(&(rows.len() as u32).to_le_bytes());
    d[8..10].copy_from_slice(&(hdrlen as u16).to_le_bytes());
    d[10..12].copy_from_slice(&(reclen as u16).to_le_bytes());
    for (name, t, len, dec) in fields {
        let mut f = [0u8; 32];
        f[..name.len()].copy_from_slice(name.as_bytes());
        f[11] = *t;
        f[16] = *len;
        f[17] = *dec;
        d.extend_from_slice(&f);
    }
    d.push(0x0D);
    for row in rows {
        d.push(b' ');
        for ((_, t, len, _), v) in fields.iter().zip(row) {
            let len = *len as usize;
            let cell = if *t == b'N' { format!("{v:>len$}") } else { format!("{v:<len$}") };
            d.extend_from_slice(cell.as_bytes());
        }
    }
    d.push(0x1A);
    d
}
