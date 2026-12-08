//! Przygotowuje dane do flasha (wspólne z ESP32: `tools/firmware_disks.rs`).

use std::path::{Path, PathBuf};

include!("../tools/firmware_disks.rs");

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    // memory.x dla linkera
    std::fs::copy("memory.x", out.join("memory.x")).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed={}", root.join("tools/firmware_disks.rs").display());
    build_disks(&root, &out, "Pico");
}
