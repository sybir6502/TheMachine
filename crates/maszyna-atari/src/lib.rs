//! Atari 800 dla Maszyny: wzorcowy emulator, system operacyjny, kartridże,
//! asembler 6502.

pub mod asm6502;
pub mod cart;
pub mod compare;
pub mod os;
pub mod refatari;
pub mod xex;

pub use refatari::Software;
