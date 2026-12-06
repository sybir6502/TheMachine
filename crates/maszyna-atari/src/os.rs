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

/// Procedury systemu wywoływane przez wektory w RAM (`VDSLST`...`CDTMA2`):
/// punkty wejścia dla tłumacza, który sam nie widzi skoków przez te wektory.
pub fn entries() -> Vec<u16> {
    static E: OnceLock<Vec<u16>> = OnceLock::new();
    E.get_or_init(|| {
        let img = assemble(SOURCE).unwrap_or_else(|e| panic!("os.asm: {e}"));
        let t = img.sym("vectab") as usize;
        let mut v: Vec<u16> = (0..21).map(|k| u16::from_le_bytes([img.mem[t + 2 * k], img.mem[t + 2 * k + 1]])).filter(|&a| a >= OS_BASE).collect();
        v.sort_unstable();
        v.dedup();
        v
    })
    .clone()
}
