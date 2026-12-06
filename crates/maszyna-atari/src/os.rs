//! System operacyjny dla kartridży Atari (`os.asm`): ROM `$D800-$FFFF` ze znakami
//! pod `$E000` (z czcionki Maszyny, w kolejności kodów wewnętrznych Atari).

use crate::asm6502::assemble;
use std::sync::OnceLock;

pub const OS_BASE: u16 = 0xD800;
pub const OS_SIZE: usize = 0x2800;
pub const SOURCE: &str = include_str!("os.asm");

/// Obraz ROM systemu (10 KB, od `$D800`).
pub fn rom() -> &'static [u8] {
    static ROM: OnceLock<Vec<u8>> = OnceLock::new();
    ROM.get_or_init(|| {
        let img = assemble(SOURCE).unwrap_or_else(|e| panic!("os.asm: {e}"));
        let mut rom = img.range(OS_BASE, 0x10000);
        let font = maszyna_core::devices::video::FONT;
        for code in 0..128usize {
            // kody wewnętrzne: 0-63 = ASCII 32-95, 64-95 = ASCII 0-31, 96-127 bez zmian
            let ascii = match code {
                0..=63 => code + 32,
                64..=95 => code - 64,
                _ => code,
            };
            for r in 0..8 {
                rom[0xE000 - OS_BASE as usize + code * 8 + r] = font[ascii][r].reverse_bits();
            }
        }
        rom
    })
}

/// AltirraOS 3.11 dla Atari 400/800 (Avery Lee, licencja w `roms/README.md`).
pub fn altirra() -> &'static [u8] {
    include_bytes!("../roms/altirraos_800.rom")
}

/// Altirra BASIC 1.58 – kartridż 8 KB (Avery Lee, licencja w `roms/README.md`).
pub fn altirra_basic() -> crate::cart::Cart {
    crate::cart::Cart::parse(include_bytes!("../roms/altirra_basic.rom")).expect("altirra_basic.rom")
}

/// System według nazwy (`maszyna`, `altirra`) albo pliku (10 KB, `$D800-$FFFF`).
pub fn by_name(name: &str) -> Result<&'static [u8], String> {
    match name {
        "maszyna" => Ok(rom()),
        "altirra" => Ok(altirra()),
        path => {
            let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
            if data.len() != OS_SIZE {
                return Err(format!("{path}: system operacyjny Atari 400/800 ma 10 KB ($D800-$FFFF), plik ma {} B", data.len()));
            }
            Ok(Box::leak(data.into_boxed_slice()))
        }
    }
}

/// Procedury systemu wywoływane przez wektory w RAM (`VDSLST`...`CDTMA2`, `DOSVEC`,
/// `DOSINI`): punkty wejścia dla tłumacza, który sam nie widzi skoków przez te wektory.
/// Odczytane z RAM po krótkim starcie systemu (bez kartridża) we wzorcu.
pub fn entries(os: &'static [u8]) -> Vec<u16> {
    let mut at = crate::refatari::RefAtari::with_os(None, os, 0);
    // system czyści RAM i ustawia wektory dopiero po kilkunastu klatkach: czekaj na
    // VVBLKI (`$0222`), potem jeszcze dwie klatki
    let mut left = None;
    for _ in 0..120 {
        if !at.run_frame() || left == Some(0) {
            break;
        }
        left = match left {
            Some(n) => Some(n - 1),
            None if at.bus.ram[0x222] != 0 || at.bus.ram[0x223] != 0 => Some(2),
            None => None,
        };
    }
    let word = |a: usize| u16::from_le_bytes([at.bus.ram[a], at.bus.ram[a + 1]]);
    let mut v: Vec<u16> = (0x200..0x230).step_by(2).chain([0x0A, 0x0C]).map(word).filter(|&a| a >= OS_BASE).collect();
    v.sort_unstable();
    v.dedup();
    v
}
