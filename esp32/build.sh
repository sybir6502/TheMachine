#!/usr/bin/env bash
# Buduje firmware Maszyny dla ESP32 (FabGL VGA32).
#
#   ./build.sh            – biblioteka Rust + firmware (arduino-cli)
#   ./build.sh lib        – tylko biblioteka Rust (libmaszyna_esp32.a)
#   ./build.sh upload PORT – buduje i wgrywa (np. /dev/ttyUSB0)
#
# Wymaga: espup (Rust dla Xtensa), arduino-cli z rdzeniem esp32:esp32 2.0.17
# i biblioteką FabGL – patrz README.md.
set -euo pipefail
cd "$(dirname "$0")"
HERE=$PWD

FQBN="esp32:esp32:esp32:PSRAM=enabled,PartitionScheme=default"
LIBDIR="$HERE/firmware/libraries/Maszyna/src/esp32"

# --- biblioteka Rust ---
if [ -f "$HOME/export-esp.sh" ]; then . "$HOME/export-esp.sh"; fi
(cd rust && cargo +esp build --release --target xtensa-esp32-none-elf -Zbuild-std=core)
mkdir -p "$LIBDIR"
cp rust/target/xtensa-esp32-none-elf/release/libmaszyna_esp32.a "$LIBDIR/"
echo "biblioteka: $LIBDIR/libmaszyna_esp32.a"
[ "${1:-}" = lib ] && exit 0

# --- firmware ---
# partitions.csv w katalogu szkicu zastępuje tablicę partycji; aplikacja ma 1,875 MB
arduino-cli compile --fqbn "$FQBN" \
  --libraries "$HERE/firmware/libraries" \
  --build-property upload.maximum_size=1966080 \
  --output-dir "$HERE/firmware/build" \
  firmware/maszyna_vga32
if [ "${1:-}" = upload ]; then
  arduino-cli upload --fqbn "$FQBN" -p "${2:?podaj port, np. /dev/ttyUSB0}" \
    --input-dir "$HERE/firmware/build" firmware/maszyna_vga32
fi
