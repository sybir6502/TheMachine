//! # maszyna-nes
//!
//! Gry NES na Maszynie 6809:
//!
//! * [`ines`] – wczytywanie plików `.nes`,
//! * [`opcodes`], [`cpu`] – tablica rozkazów i wzorcowy interpreter 6502,
//! * [`refnes`] – wzorcowy emulator NES (do porównań klatka po klatce),


pub mod compare;
pub mod cpu;
pub mod ines;
pub mod opcodes;
pub mod refnes;
pub mod translate;
