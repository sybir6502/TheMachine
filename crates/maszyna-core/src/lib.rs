//! # maszyna-core
//!
//! Rdzeń „Maszyny” – wirtualnego komputera 8-bitowego z procesorem
//! zgodnym z Motorola 6809. Crate jest `no_std` i nie używa alokacji,
//! dzięki czemu można go uruchomić zarówno na PC, jak i na mikrokontrolerze
//! (RP2040/RP2350, ESP32 itp.). Pamięć RAM, ROM, terminal i dysk dostarcza
//! platforma docelowa.

#![no_std]

pub mod bus;
pub mod cpu;
pub mod devices;
pub mod machine;

pub use bus::Bus;
pub use cpu::{Cpu, CpuState, Registers};
pub use devices::{
    BlockDevice, DiskError, DiskRecord, LibraryOp, NullDisk, NullTerminal, RamDisk, Storage, Terminal, DRIVES, SECTOR_SIZE,
};
pub use devices::net::{NetLink, NetResult};
pub use devices::flashlib::{Builtin, Flash, FlashLibrary};
pub use devices::nvram::Nvram;
pub use machine::{Machine, StopReason, System};
