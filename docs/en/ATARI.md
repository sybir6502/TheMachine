# Atari 800 cartridges on the Machine

*English translation of [ATARI.md](../ATARI.md).*

The goal is the same as for the NES ([NES.md](NES.md)). `atari2m` will take the **binary**
of an Atari 800 cartridge and make a Machine boot disk with the 6502 code translated to
6809. An optional **Atari card** for the Machine will provide the hardware, with chips in
the style of ANTIC, GTIA, POKEY and the PIA. The result will be checked frame by frame
against a reference emulator.

The work goes in stages:

| stage | scope | status |
|---|---|---|
| 1 | Atari card, reference emulator, own operating system, test cartridge | **done** |
| 2 | 6502 → 6809 translator generalised from the NES one, `atari2m translate` / `compare` / `side` | planned |
| 3 | real 8 and 16 KB cartridges | planned |
| 4 | `.xex` files and bank-switched cartridges | planned |

![The test cartridge in atari2m](../img/atari_demo.png)

*`atari2m play`: the test cartridge `sw/atari/demo.asm`. It shows a mode 7 title,
DLI colour bars, mode D graphics, mode 2 text, a joystick-driven player and a BCD score.*

## Quick start

```bash
cargo build --release
./target/release/atari2m asm sw/atari/demo.asm -o demo.rom
./target/release/atari2m play demo.rom
```

Controls: **arrows** are the joystick, **Space/Ctrl** is fire, **F2/F3/F4** are
START/SELECT/OPTION, letters and digits are the Atari keyboard, and **Esc** quits.
Without a file (`atari2m play`), only the system starts, showing "BRAK KARTRIDZA" (no cartridge).

Headless, for tests and screenshots:

```bash
./target/release/atari2m play demo.rom --frames 200 --png demo.png --input 100:18,130:0a,160:00
```

The `--input` script is a list of `frame:bits` pairs (hex). The bits are b0 up, b1 down,
b2 left, b3 right, b4 fire, b5 START, b6 SELECT and b7 OPTION. `@FILE` reads the script
from a file.

## The Atari card (`maszyna-core`, feature `atari`)

The card counts virtual time in 6502 cycles (1.79 MHz, NTSC), like the NES card.
At this stage it runs only in the reference emulator. Its registers in the Machine's
address space come in stage 2.

* **Timing**: 114 cycles per line and 262 lines per frame. The picture is on lines 8–247.
  The VBI comes on line 248, and a DLI on the last line of a mode line. DMA takes CPU cycles
  for refresh, the display list, playfield data, and players and missiles. `WSYNC` stalls
  the CPU until cycle 105.
* **ANTIC**:
  * display list: blank lines, LMS, JMP/JVB and DLI;
  * modes 2–F;
  * VSCROL/HSCROL scrolling;
  * playfield widths 32/40/48;
  * CHACTL (inverse, blank, reflect);
  * VCOUNT and NMIST/NMIRES (a DLI sets $9F, a VBI $5F).
* **GTIA**:
  * players and missiles from DMA or the GRAF registers;
  * sizes, the fifth player and multicolour players;
  * PRIOR priorities;
  * collisions and HITCLR;
  * GTIA modes 9/10/11;
  * hires luminance;
  * TRIG and CONSOL.
* **POKEY**:
  * four channels with 4/5/9/17-bit polynomials;
  * joined channels and 1.79 MHz / 64 kHz / 15 kHz clocks;
  * high-pass filters;
  * RANDOM;
  * timers with IRQ;
  * keyboard (KBCODE, SKSTAT);
  * audio samples for the host.
* **PIA**: joysticks through PORTA (PACTL/DDR).
* **Picture**: 384×240 pixels in Atari colours. The 128-colour NTSC palette is computed from YIQ.

## Operating system

Cartridges use the Atari system's vectors, shadow registers and routines. The Atari ROM
cannot be redistributed, so the Machine has its **own system**
(`crates/maszyna-atari/src/os.asm`, from `$D800`, assembled at build time). It does what a
typical cartridge needs:

* **Start-up**:
  * memory test (RAMTOP), RAM clear, default vectors and colours;
  * a GR.0 screen below RAMTOP;
  * cartridge check (`$BFFC` = 0), a jump through `$BFFE` (init), then through `$BFFA`
    if bit 2 of `$BFFD` is set.
* **NMI**:
  * DLI through `VDSLST`;
  * VBI through `VVBLKI` / `VVBLKD`;
  * the RTCLOK clock and the CDTMV1 timer;
  * shadow copies (display list, DMACTL, PRIOR, CHACTL, CHBASE, colours);
  * STICK/STRIG/PADDL and CONSOL;
  * CRITIC, and skipping stage 2 when the interrupted code had IRQs masked.
* **IRQ**: BRK, keyboard (into `CH`), timers 1/2/4 and the BREAK key.
* **Jump table** at `$E450`, at the same addresses as on the Atari: SETVBV, SYSVBV and XITVBV.
  CIOV and SIOV return an error for now.
* **Characters** at `$E000` (CHBAS `$E0`): the Machine font in Atari internal code order.

## Reference emulator (`crates/maszyna-atari`)

The NES translator's 6502 interpreter now has an optional decimal mode (`ADC`/`SBC`
after `SED`, as on the NMOS 6502). Around it are the Atari card, the system and the
cartridge. In stage 2 the same emulator will be the reference for `compare`.

The crate also has a simple 6502 assembler (`asm6502.rs`). It assembles the system and
test programs (`atari2m asm`). The syntax:

* `label:` and local `@name` labels;
* `NAME = expression`;
* the directives `.org`, `.byte`, `.word`, `.ds` and `.align`;
* `[ ]` brackets in expressions.

Symbols are case-insensitive, so a double definition (such as `TEXT` and `text:`) is an error.

## Cartridge files

The tool takes `.rom` files (a raw 8 KB image at `$A000` or 16 KB at `$8000`) and `.car`
files ("CART" header, type 1 or 2). Other `.car` types (bank-switched) give a clear error
and come in stage 4.

## Tests

`cargo test -p maszyna-atari -p maszyna-core --features maszyna-core/atari`:

* frame and VBI timing;
* a display list with text and players;
* POKEY timers and tone;
* the 6502 assembler;
* the system without a cartridge (the message on screen);
* 6502 decimal mode;
* `.car` files;
* the test cartridge: player movement, the BCD score on screen, DLI bars, sound on fire,
  and collision with the wall.

## Stage 1 limitations

* NTSC only.
* No disk or tape (SIO), no screen editor or CIO, and no Atari BASIC.
* Games that call Atari ROM routines outside the jump table will not work.
* Paddles (POT) return a constant value.
