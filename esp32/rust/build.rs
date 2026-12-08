use std::path::{Path, PathBuf};

include!("../../tools/firmware_disks.rs");

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed={}", root.join("tools/firmware_disks.rs").display());
    build_disks(&root, &out, "ESP32");
}
