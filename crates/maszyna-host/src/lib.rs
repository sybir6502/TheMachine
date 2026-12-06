//! Elementy Maszyny specyficzne dla komputera-hosta (Linux/Ubuntu):
//! ROM monitora, dysk w pliku obrazu, terminal na stdin/stdout.

pub mod audio;
pub mod aux;
pub mod disk;
pub mod nesview;
pub mod net;
pub mod nvram;
pub mod psm;
pub mod term;
pub mod video;

/// ROM monitora (8 KB od $E000), asemblowany z `rom/monitor.asm` podczas kompilacji.
pub static MONITOR_ROM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/monitor.bin"));

/// Typowe taktowanie MC68B09: 2 MHz.
pub const DEFAULT_CLOCK_HZ: u32 = 2_000_000;
