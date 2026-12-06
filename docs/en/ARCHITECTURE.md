# Maszyna 6809 Architecture

*English translation of [ARCHITEKTURA.md](../ARCHITEKTURA.md). The machine's own messages
(monitor, BASIC) are in Polish; they are quoted here unchanged, with their meaning explained.*

## Layers

```text
┌───────────────────────────── platform (host / MCU) ──────────────────────────────┐
│  RAM: &mut [u8]   ROM: &[u8]   impl Terminal   impl Storage       run() loop      │
└──────────────────────────────────────┬────────────────────────────────────────────┘
                                       │
┌──────────────────────────── maszyna-core (no_std) ────────────────────────────────┐
│  Machine { cpu: Cpu, sys: System }                                                │
│     Cpu ── Bus::read/write ──> System: MMU + ROM + I/O                            │
│                                  ├─ TerminalPort<T>   ($FF10)                     │
│                                  ├─ DiskController<S> ($FF20, 4 drives, DMA)      │
│                                  ├─ Timer 50 Hz       ($FF30)                     │
│                                  ├─ Video             ($FF40, image in a RAM page)│
│                                  ├─ Psg (AY-3-8912)   ($FF60, samples for host)   │
│                                  ├─ Nvram             ($FF52, settings memory)    │
│                                  ├─ AuxPort           ($FF54, via impl AuxLink)   │
│                                  ├─ NetController     ($FF70, via impl NetLink)   │
│                                  └─ NesCard (PPU, APU, NES pads; when SYSCTL b1)  │
└───────────────────────────────────────────────────────────────────────────────────┘
```

`Machine::run(cycles)` executes instructions until the cycle budget is used up or the
machine stops (`StopReason::Exit` after a write to `$FF01`, `IllegalOpcode` on an
unknown opcode). The platform controls the speed: the host sleeps between 10 ms slices
to keep the requested MHz.

## Memory map

A full description, with the registers of every device and the memory layout used by
the monitor, BASIC and the programs, is in [MEMORY_MAP.md](MEMORY_MAP.md). A summary:

The CPU address space (64 KB) consists of 4 windows of 16 KB. Each window shows any
page of physical RAM selected by an MMU register.

| CPU addresses | contents |
|---|---|
| `$0000-$3FFF` | window 0 → page `MMU[0]` (0 after reset) |
| `$4000-$7FFF` | window 1 → page `MMU[1]` (1 after reset) |
| `$8000-$BFFF` | window 2 → page `MMU[2]` (2 after reset) |
| `$C000-$FFFF` | window 3 → page `MMU[3]` (3 after reset) |
| `$E000-$FFFF` | 8 KB ROM when `SYSCTL.b0=1`; writes go to the RAM underneath |
| `$FF00-$FF7F` | I/O registers (always; they hide ROM and RAM) |

Number of pages = RAM / 16 KB: 256 KB = 16 pages, 512 KB = 32, 1 MB = 64.
The page number is taken modulo the number of pages.

With the ROM switched off (`SYSCTL=0`) the whole `$E000-$FFFF` area (except I/O) is RAM.
A shorter ROM (the `--rom` option, e.g. an old 4 KB one) is placed so that it ends at `$FFFF`.
The program must then provide its own interrupt vectors at `$FFF0-$FFFF`.

### I/O registers

| address | R/W | meaning |
|---|---|---|
| `$FF00` | R/W | SYSCTL: b0 = ROM enabled |
| `$FF01` | W | EXIT: stop the emulator with exit code = value written |
| `$FF02` | R | identifier `'M'` |
| `$FF03` | R | number of RAM pages (0 = 256) |
| `$FF08-$FF0B` | R/W | MMU: page for windows 0-3 |
| `$FF10` | R | terminal status: b0 = character received, b1 = transmitter ready, b7 = IRQ |
| `$FF11` | R/W | terminal data |
| `$FF12` | R/W | terminal control: b0 = IRQ on character received |
| `$FF20` | R/W | disk: write = command, read = status (b7 medium in selected drive, b6 error, b0 data in buffer) |
| `$FF21-$FF23` | R/W | disk: LBA (24 bits, big-endian) |
| `$FF24` | R/W | disk: buffer data port (PIO) |
| `$FF25-$FF26` | R/W | disk: DMA address (CPU address, translated by the MMU) |
| `$FF27-$FF29` | R | disk: capacity of the selected drive in sectors |
| `$FF2A` | R/W | disk: selected drive 0-3 |
| `$FF2B` | R | disk: error code of the last operation (0 = none) |
| `$FF30` | R/W | timer: write b0 = IRQ enabled; read b7 = tick occurred (cleared on read) |
| `$FF31` | R | timer: tick counter mod 256 |
| `$FF32-$FF3A` | R/W | real-time clock (UTC date and time), see [MEMORY_MAP.md](MEMORY_MAP.md#real-time-clock) |
| `$FF40-$FF4C` | | video, see below |
| `$FF50` | R | key state for games: b0 ←, b1 →, b2 ↑, b3 ↓, b4 space (1 = held down now) |
| `$FF52-$FF53` | R/W | settings memory (64 B, non-volatile): byte number, value; see [NETWORK.md](NETWORK.md) |
| `$FF54-$FF56` | R/W | AUX serial port: status, data, speed; see [MEMORY_MAP.md](MEMORY_MAP.md#aux-serial-port) |
| `$FF60` | R/W | sound: register number of the AY-3-8912-compatible chip (0-15) |
| `$FF61` | R/W | sound: value of the selected register |
| `$FF70-$FF7C` | R/W | network controller (UDP), see [NETWORK.md](NETWORK.md) |

Sector commands (for the selected drive): `$00` reset buffer pointer and error,
`$01` read into buffer, `$02` write buffer, `$03` read via DMA, `$04` write via DMA.
Operations complete immediately. On success the LBA increases by 1 and the DMA address
by 512, so consecutive sectors are read by simply repeating the command.

Disk library commands exchange a 64-byte record with the program at the DMA address:

| bytes | field |
|---|---|
| 0-15 | disk name (ASCII, zero-terminated) |
| 16-47 | label (ASCII, zero-terminated) |
| 48-50 | size in sectors (big-endian) |
| 51 | drive the disk is mounted in (`$FF` = none) |

| command | action |
|---|---|
| `$10` | fill the record with library entry number LBA (alphabetical order; error 1 = end of list) |
| `$11` | create a disk: name, size (even number of sectors) and label from the record |
| `$12` | delete the disk named in the record |
| `$13` | mount the disk named in the record in the selected drive |
| `$14` | unmount the selected drive |
| `$15` | fill the record with the description of the disk in the selected drive |
| `$16` | set the label (from the record) of the disk in the selected drive |

Error codes (`$FF2B`): 1 no such disk, 2 disk already exists, 3 disk is mounted,
4 invalid name, size or sector, 5 I/O error, 6 operation not available, 7 drive empty.

The **label** is stored in the image itself: sector 0, bytes `$10-$2F` (zero-terminated).
It does not clash with the boot header (bytes 0-7). A program that overwrites the whole
sector 0 also erases the label.

### Video

The image is one RAM page (16 KB, page 4 by default); a program draws by writing bytes
into it, e.g. after mapping it into an MMU window. The picture area is 320×200 pixels
surrounded by a border.

| mode | image page layout |
|---|---|
| 0 off | – (only the border is visible) |
| 1 text 40×25 | `$0000` 1000 character codes (40 per row), `$0400` 1000 attributes: b0-3 foreground, b4-7 background; characters ≥ 128 are drawn inverted |
| 2 graphics 320×200, 4 colours | 80 bytes per line, 2 bits per pixel (b7-6 = leftmost pixel), colours via PAL0-3 |
| 3 graphics 160×200, 16 colours | 80 bytes per line, 4 bits per pixel (b7-4 = leftmost pixel), pixels doubled horizontally |

| address | R/W | meaning |
|---|---|---|
| `$FF40` | R/W | mode 0-3 |
| `$FF41` | R/W | RAM page holding the image |
| `$FF42` | R/W | border colour 0-15 |
| `$FF43` | R/W | b0 = IRQ at the start of every frame |
| `$FF44` | R | b7 = new frame (cleared on read) |
| `$FF45` | R | frame counter (50 per second) |
| `$FF46-$FF49` | R/W | PAL0-PAL3: colours 0-15 for mode 2 |
| `$FF4A-$FF4B` | R/W | text cursor: column, row |
| `$FF4C` | R/W | b0 = cursor visible (blinking) |

The 16-colour palette is fixed (`PALETTE_RGB` in `devices/video.rs`); characters are drawn
with the 8×8 font from the `font8x8` crate (MIT licence).

The platform displays the image through `System::render_line(y, &mut [u8; 320])`, which
returns the colour numbers of one line. On the PC this builds the window frame
(`maszyna run --video`, minifb crate) and the PNG snapshot (`--png FILE`). On a Pico 2 the
same function can feed the HDMI output line by line, e.g. on the second core, without
copying the whole image.

### Sound

An AY-3-8912-compatible generator: 3 tone channels, noise (17-bit shift register),
an envelope with 16 shapes and a mixer, with the same 16 registers as the original.
A program selects a register at `$FF60` and writes or reads it at `$FF61`.

| register | meaning |
|---|---|
| 0-1, 2-3, 4-5 | tone period of channels A, B, C (12 bits; low byte, then b0-3 of the high byte) |
| 6 | noise period (5 bits) |
| 7 | mixer: b0-2 tone A/B/C off, b3-5 noise A/B/C off (1 = off) |
| 8-10 | volume A, B, C: b0-3 level, b4 = use envelope |
| 11-12 | envelope period (16 bits) |
| 13 | envelope shape; writing restarts the envelope |
| 14-15 | I/O ports (only store the value) |

The chip is clocked by the machine clock (2 MHz), so the tone frequency is
125 000 / period Hz. Volume has 16 levels about 3 dB apart. As in the original, a channel
with both tone and noise off outputs a constant level; a high-pass filter on the output
removes the DC component.

The core computes samples itself, in step with emulated time, and a register write takes
effect from the correct sample. The platform sets the sample rate
(`sys.sound.set_sample_rate`; 0 = off, no cost) and collects samples
(`sys.sound.read_samples`). On the PC `run --sound` sends them to `pacat`, `pw-cat`
or `aplay`, so no ALSA development libraries are needed to build, and `--wav FILE`
records them to a file. On a Pico 2 the same samples can go to PWM or an I²S DAC.

### NES card

An optional expansion card (`devices::nes`, cargo feature `nes`) with a picture chip
compatible with the 2C02 PPU, a sound chip compatible with the 2A03 APU, two NES pad ports
and a virtual NES clock. Bit 1 of `SYSCTL` enables it; it then occupies `$FE00-$FEFF`
(timing port) and `$FF80-$FFBF` (registers). It serves NES games translated to 6809 code by
`maszyna nes translate` – description, registers and comparison results in [NES.md](NES.md).
On the PC the `--video` window then shows the 256×240 NES picture, the keyboard acts as the
pad and the APU sound goes to `--sound`/`--wav`.

### Key state

The terminal only delivers characters, but games need to know whether a key is held
down right now. Register `$FF50` provides this for the arrow keys and space. The platform
sets it through the `System::keys` field. On the PC the `--video` window does this;
on a Pico 2 a USB keyboard could. Without a window the register reads 0, and programs
(e.g. `sw/cegielki.asm`) can fall back to terminal characters.

Interrupts: the terminal, the timer and the video card raise **IRQ** (level-triggered).
**NMI** is raised by the Ctrl+B key (breaking a program, see below). FIRQ is available in the
core API (`Cpu::set_firq`) for future devices.

## ROM monitor

RAM layout of page 0 (window 0 should not be remapped, because the stack lives there):

| addresses | purpose |
|---|---|
| `$0000-$00FF` | free (direct page for programs) |
| `$0100-$010B` | interrupt vectors in RAM: SWI3, SWI2, FIRQ, IRQ, SWI, NMI |
| `$0110-$01FF` | monitor variables |
| `$0200-$02FF` | line buffer |
| `$0300-$04FF` | sector buffer |
| `$0500-$07FF` | system stack (top at `$0800`) |
| `$0800-…` | programs (recommended start address `$1000`) |

Monitor commands (numbers in hex): `D [addr [count]]` memory dump, `U [addr [count]]`
disassembler, `E addr bb …` enter bytes, `F addr count bb` fill, `G addr` run (JSR),
`M [window page]` MMU, `L lba addr` / `W lba addr` read / write a sector, `B [disk]` boot
from disk (with a name: from that library disk, mounted in drive 0 first), `I` information, `C` continue after Ctrl+B or SWI, `N [no [net]]` station number (decimal 1-254, 0 = network off) and
network name, `Q` quit the emulator, `H` or `?` help. The network is described in
[NETWORK.md](NETWORK.md).

The `U addr [count]` command is a disassembler: it translates the bytes starting at the
given address into 6809 instructions (all opcode pages and addressing modes; branches
show their target address). The output uses the Maszyna assembler syntax. Where the
assembler would choose a shorter form, the disassembler adds a `<`/`>` size override, so
the text assembles back to the same bytes. Unknown opcodes and undocumented indexed
modes are shown as `???`. The program cannot tell code from data: the user decides by
choosing the start address.

The ROM vectors execute `JMP [ram_vector]`, so a program replaces an interrupt handler
by writing its address to e.g. `$0106` (IRQ), as `sw/timer.asm` does. By default SWI
prints the registers and returns to the monitor, which works as a breakpoint.


### Breaking a program (Ctrl+B) and continuing (C)

**Ctrl+B** (in the terminal or the window; in the window also the Pause key) raises an NMI.
It always works, even when the program hangs or does not read the keyboard. The monitor
prints the registers at the point of interruption and waits for commands:

```text
STOP CC=D0 A=20 B=00 DP=00 X=1234 Y=2000 U=0000 PC=200A S=07FA
> U 200A
```

The register frame stays on the program's stack, and the monitor keeps working on the stack
**below** it, so it does not destroy the program's stack. You can inspect and change memory
(`D`, `U`, `E`, `M`), and **`C`** resumes the program exactly where it stopped, with all its
registers. While stopped, the monitor silences the sound and restores it on `C`. The `SWI`
trap works the same way (`C` then continues after the `SWI` instruction). `C` without an
earlier break prints `?`.

Limitation: if the program has switched window 0 (the page with the vectors and the monitor
stack) or turned the ROM off, the NMI goes to its own vectors and the monitor does not appear.

### Scrolling with the arrow keys

After a `D` or `U` command the **down** and **up** arrows on an empty line scroll the listing
by one line (16 bytes or one instruction). The line replaces the prompt and the prompt moves
below it. A terminal cannot scroll back, so with the up arrow the earlier lines are printed
below, "in reverse".

Going back in `U` is harder, because 6809 instructions are 1 to 5 bytes long. The monitor
remembers the last 16 instructions shown, so it goes back over them exactly. Beyond that it
guesses: it disassembles from 16, 15, … bytes earlier and takes the first start whose
instructions (with no unknown opcodes) end exactly at the current one. In code it is right;
in data the boundaries are arbitrary.

### API (jump table)

| address | name | action |
|---|---|---|
| `$F000` | WARM | return to the monitor |
| `$F003` | GETC | wait for a character → A |
| `$F006` | PUTC | send the character in A |
| `$F009` | PUTS | print the string at X (zero-terminated) |
| `$F00C` | PUTHEX | A in hex |
| `$F00F` | CRLF | new line |
| `$F012` | CHKC | C=1 and A=character if one is waiting |
| `$F015` | DREAD | sector D (LBA) → memory at X; C=1 on error |
| `$F018` | DWRITE | memory at X → sector D; C=1 on error |
| `$F01B` | GETLINE | read a line into buffer X, max. B characters → B=length |
| `$F01E` | PUTHEX4 | D in hex |

### Boot disk

Sector 0: `"M9"`, load address (2 B), start address (2 B), number of program sectors
(2 B), all big-endian. The program occupies sectors from LBA 1. The `B` command loads
and calls it; the program's `RTS` returns to the monitor. `B NAME` first mounts the library
disk of that name in drive 0 (replacing the disk that was there), e.g. `B PSM` boots PS/M
from the `PSM` disk; when there is no such disk or it is in another drive the monitor prints
`Nie ma takiego dysku albo jest w innym napedzie` (no such disk, or it is in another drive). The image is created with
`maszyna mkdisk --boot` or `maszyna disk create --boot`.

## Disk library

On the host the library is a directory of `NAME.img` files. By default it is `./dyski`;
the `MASZYNA_DYSKI` environment variable or the `--lib DIR` option changes it. The
directory is created automatically.

```bash
maszyna disk create basic --boot sw/basic.asm --label "MASZYNA BASIC"
```
```bash
maszyna disk create data --size 512 --label "My data"
```
```bash
maszyna disk list
```
```bash
maszyna run --disk basic --mount 1=data
```

`--disk` (drive 0) and `--mount N=…` accept a library name or a path to any image file.
From inside the machine the library is managed with commands `$10-$16`; in BASIC with
`DISKS`, `DRIVES`, `MKDISK`, `RMDISK`, `MOUNT`, `UNMOUNT`, `LABEL`.

In the core (`no_std`) mass storage is described by the `Storage` trait: sectors for
drives 0-3 and an optional `library()` method. Every `BlockDevice` (e.g. `RamDisk`) is
automatically a single-drive `Storage` without a library. On a microcontroller a library
could be built e.g. from files on an SD card.

## Assembler

Motorola-style syntax. Labels start in the first column or end with `:`, comments
start with `;`. Numbers: `$FF`, `%1010`, `'A'`; `*` is the current address.
Directives: `ORG EQU FCB FDB FCC RMB FILL SETDP INCLUDE END`.
The assembler chooses the shortest mode (direct, 5/8/16-bit offset) when the value is
known in pass 1. Overrides: `<` (short) or `>` (long). Short (`Bxx`) and long (`LBxx`)
branches are chosen by the programmer. Duplicate labels are an error.

## Porting to a microcontroller

Ready firmware for the Raspberry Pi Pico (RP2040) is in the [`pico/`](../../pico/README.md)
directory: USB and UART terminal, 128 KB of RAM, a disk library in flash.
The library is `maszyna_core::FlashLibrary`, a `Storage` implementation on NOR flash (4 KB
blocks, two directory copies, a one-block write cache); the platform only provides
`impl Flash` (read, erase-and-program a block), so the Pico 2 can reuse it.

`maszyna-core` depends neither on `std` nor on an allocator. Building for Cortex-M0+
(RP2040) is checked with `cargo build -p maszyna-core --target thumbv6m-none-eabi`.
The firmware must provide:

```rust
static mut RAM: [u8; 128 * 1024] = [0; 128 * 1024];
static ROM: &[u8] = include_bytes!("monitor.bin"); // ROM image from the host build

struct Uart(/* HAL UART or USB CDC */);
impl maszyna_core::Terminal for Uart {
    fn poll(&mut self) -> Option<u8> { /* non-blocking read */ }
    fn put(&mut self, b: u8) { /* write */ }
}
// Disk: maszyna_core::RamDisk on an image in RAM/flash, or your own BlockDevice / Storage on an SD card (SPI).
// Network (optional): impl maszyna_core::NetLink over Wi-Fi UDP (Pico 2 W) and m.sys.net.attach(..).
// Settings memory: m.sys.nvram.load(..) at start-up, write it to flash when m.sys.nvram.take_dirty().

let mut m = maszyna_core::Machine::new(unsafe { &mut RAM }, ROM, Uart(..), disk, 2_000_000);
loop {
    m.run(20_000);            // ~10 ms at 2 MHz
    // optionally: wait for a hardware timer to keep the pace
}
```

**RAM and the choice of chip:**

| chip | SRAM | realistic machine RAM |
|---|---|---|
| RP2040 | 264 KB | 128 KB (8 pages); 256 KB needs external PSRAM |
| RP2350 | 520 KB | 256-384 KB |
| ESP32-S3 + PSRAM | 512 KB + 2-8 MB | 512 KB and more |

On the RP2040 the "at least 256 KB" requirement can therefore be met with PSRAM on
SPI/QSPI. That needs a variant of `System` that accesses pages through a cache, because
the current `System` expects RAM as a plain `&mut [u8]` slice. Without PSRAM the simplest
choice is the RP2350.

## Prototype limitations / next steps

* Cycle counts follow the MC6809 tables (dead bus cycles are not emulated).
* Undocumented 6809 opcodes halt the CPU instead of imitating the silicon.
* No file system: BASIC programs use fixed slots. The next step could be a simple custom
  file system or a port of FLEX or OS-9 (Level II requires an MMU, so it would need adapting).
* No firmware for a specific board yet: the core is ready; what is missing is a crate with
  a HAL (rp235x-hal / embassy-rp) and UART/USB and SD-card drivers.
