# Atari 800 cartridges on the Machine

*English translation of [ATARI.md](../ATARI.md).*

The goal is the same as for the NES ([NES.md](NES.md)). `atari2m` takes the **binary**
of an Atari 800 cartridge and makes a Machine boot disk with the 6502 code translated to
6809. An optional **Atari card** for the Machine provides the hardware, with chips in
the style of ANTIC, GTIA, POKEY and the PIA. The result is checked frame by frame
against a reference emulator.

The work goes in stages:

| stage | scope | status |
|---|---|---|
| 1 | Atari card, reference emulator, own operating system, test cartridge | **done** |
| 2 | 6502 → 6809 translator generalised from the NES one, `atari2m translate` / `compare` / `side` | **done** |
| 3 | real 8 and 16 KB cartridges: AltirraOS and Altirra BASIC, keyboard, 16 KB cartridge | **done** |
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
START/SELECT/OPTION, the PC keyboard is the Atari keyboard (letters, digits, symbols,
Return, Backspace, Shift and Ctrl, CapsLock), and **Esc** quits.
Without a file (`atari2m play`), only the system starts: the screen editor under AltirraOS,
or "BRAK KARTRIDZA" (no cartridge) under the Machine's system (`--os maszyna`).

Altirra BASIC is built in, so `basic` can be given instead of a file:

```bash
./target/release/atari2m play basic
./target/release/atari2m compare basic --trace 2000 --frames 2000 --input '200:"10 FOR I=1 TO 10\nRUN\n"'
./target/release/atari2m side basic --trace 3000
```

`--os` selects the operating system: `altirra` (the default, AltirraOS 3.11), `maszyna`
(the small system from this repository) or a file with a 10 KB image from `$D800`.

Headless, for tests and screenshots:

```bash
./target/release/atari2m play demo.rom --frames 200 --png demo.png --input 100:18,130:0a,160:00
```

The `--input` script is a list of `frame:value` entries, separated by commas, spaces or
new lines. `@FILE` reads the script from a file.

| entry | meaning |
|---|---|
| `100:18` | joystick and console bits (hex): b0 up, b1 down, b2 left, b3 right, b4 fire, b5 START, b6 SELECT, b7 OPTION |
| `100:k0C`, `120:k-` | press the key with Atari code `$0C` (Return; `$40` = with Shift, `$80` = with Ctrl) and release the key |
| `100:"RUN\n"` | text typed from frame 100: one character every 6 frames (3 held, 3 released), `\n` is Return, `\"` a quote, `\\` a backslash |

![Altirra BASIC: reference and the Machine](../img/atari_basic.png)

*`atari2m side basic`: an Altirra BASIC program typed in by the `--input` script
(GRAPHICS 7, PLOT, DRAWTO, SOUND). Left: the reference. Right: BASIC and AltirraOS
translated to 6809. The picture is identical in every frame.*

### Translating for the Machine

```bash
./target/release/atari2m translate demo.rom --name demo           # disk in the library
./target/release/maszyna run --disk demo --video --ram 1024 --sound  # in the monitor: B
./target/release/atari2m compare demo.rom --frames 300 --input 100:18,130:0a,160:00
./target/release/atari2m side demo.rom                             # reference and Machine side by side
```

`translate -o FILE.img` writes a disk image instead of using the library, and
`--listing FILE.asm` saves the generated 6809 code. Without a cartridge file, only the
system is translated.

In `maszyna run` the arrows are the joystick, X/Z/Space is fire, Enter is START and
Shift/Tab is SELECT. In `atari2m side` the controls are the same as in `play`.

![Reference and the Machine side by side](../img/atari_side.png)

*`atari2m side`: the reference on the left; on the right, the test cartridge translated to
6809 and running on the Machine with the Atari card. The picture is identical in every
frame.*

## The Atari card (`maszyna-core`, feature `atari`)

The card counts virtual time in 6502 cycles (1.79 MHz, NTSC), like the NES card.
The same chip code runs in the reference emulator and on the Machine's bus.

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
  * the serial transmitter (SEROUT, the "byte needed" and "transmit done" interrupts),
    with no devices attached, so SIO ends with a timeout, as on a real Atari without a
    disk drive;
  * audio samples for the host.
* **PIA**: joysticks through PORTA (PACTL/DDR).
* **Picture**: 384×240 pixels in Atari colours. The 128-colour NTSC palette is computed from YIQ.

### The card in the Machine's address space

`SYSCTL` b2 (`$FF00`) enables the card. It then hides ROM and RAM at these addresses:

| addresses | meaning |
|---|---|
| `$FC00-$FDFF` | 512 B of card memory: the translator library's variables and the 6809 stack (shared by all code banks) |
| `$FE00-$FEFF` | timing port (as on the NES card): reading `$FE00+n` is a time window of `n` cycles (`n` < `$80`; the card answers `RTS`, or `JMP` to precise mode when an interrupt may come in that time), `$FE80-$FEBF` is an idle loop, `$FEC0-$FEDF` a step, `$FEE0-$FEFF` a step with an interrupt check |
| `$FF88` | b0 = the Machine window shows the Atari picture |
| `$FF89` | the 6502 I flag (IRQ masked) |
| `$FF8A-$FF8B` | entry address of precise mode |
| `$FF8C` | write ≠ 0: one extra cycle (page crossing) |
| `$FF8E` | write `$A5`: power on the chips |
| `$FF90-$FF93` | Machine RAM pages holding Atari memory `$0000`, `$4000`, `$8000`, `$C000` (for display DMA) |
| `$FF98-$FF9B`, `$FF9C-$FF9F` | cycle counter and frame counter (read) |
| `$FFA0-$FFBF` | GTIA (`$D000-$D01F`) |
| `$FFC0-$FFCF` | POKEY (`$D200-$D20F`) |
| `$FFD0-$FFDF` | ANTIC (`$D400-$D40F`) |
| `$FFE0-$FFE3` | PIA (`$D300-$D303`) |

To predict interrupts, the card does a dry run on a copy of ANTIC. It counts the CPU
cycles left until the next NMI edge (DLI, VBI), POKEY timer IRQ or key IRQ, taking DMA
cycle stealing and `WSYNC` waits into account.

## Operating system

Cartridges use the Atari system's vectors, shadow registers and routines. The Atari ROM
cannot be redistributed, so there are two free systems (the `--os` option):

* **AltirraOS 3.11** (the default): a full replacement for the Atari 400/800 system by
  Avery Lee (screen editor, CIO, SIO, floating point, character set). **Altirra BASIC**
  (an 8 KB cartridge) comes with it. Both files (`crates/maszyna-atari/roms/`) are taken
  from the atari800 emulator's sources under a permissive licence (copying and changes
  are allowed if the copyright notice is kept; see `roms/README.md`).
* **The Machine's system** (`--os maszyna`, `crates/maszyna-atari/src/os.asm`, assembled
  at build time): a small system written from scratch, described below.

The translator gets entry points from the system: the routines stored in RAM vectors
(`VDSLST`…`CDTMA2`, `DOSVEC`, `DOSINI`). It reads them from the reference's RAM after
the system starts without a cartridge, so this works with any system.

The Machine's own system does what a typical cartridge needs:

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

The NES translator's 6502 interpreter has an optional decimal mode (`ADC`/`SBC`
after `SED`, as on the NMOS 6502). Around it are the Atari card, the system and the
cartridge. The same emulator is the reference for `compare` and `side`.

The crate also has a simple 6502 assembler (`asm6502.rs`). It assembles the system and
test programs (`atari2m asm`). The syntax:

* `label:` and local `@name` labels;
* `NAME = expression`;
* the directives `.org`, `.byte`, `.word`, `.ds` and `.align`;
* `[ ]` brackets in expressions.

Symbols are case-insensitive, so a double definition (such as `TEXT` and `text:`) is an error.

## The 6502 → 6809 translator

The `nes2m` translator is now general. A `Target`
(`crates/maszyna-nes/src/translate/target.rs`) describes the platform, NES or Atari:
the image of fixed memory, where RAM is, the chip registers and their places in the
Machine's address space, where the library variables live, and decimal mode. The rest
(code analysis, time windows, precise mode, the interpreter, code banks, dynamic jumps)
is shared and described in [NES.md](NES.md).

**Memory on the Machine.** Windows 0–2 hold Atari memory `$0000-$BFFF` at the same
addresses (pages 8, 9, 10), so a 6502 access to RAM or the cartridge is a plain 6809
instruction. The Atari operating system (`$C000-$FFFF`) is in page 11, outside the
windows: the library reads its data and vectors by mapping that page into window 2 for a
moment. Translated code (the system's too) and the library are in banks from page 12, in
window 3 (`$C000-$FBFF`). Each bank has its own copy of the library (about 12 KB), which
leaves about 3 KB for code. There can be up to 24 banks.

**Chip registers** at a fixed address become a card access at the exact cycle (as on the
NES). Through a pointer, they go through the library (`IORD`/`IOWR`).

**Decimal mode.** The translator tracks the D flag within a block (`SED`, `CLD`; after
`PLP` and at the start of a block it is unknown). With D=0 known, `ADC`/`SBC` are plain
`ADCA`/`SBCA`. With D=1 they call the library routines `RT_ADCD`/`RT_SBCD`, with NMOS
semantics: N and V from the intermediate result, Z from the binary sum, and for `SBC`
the flags of binary mode. With D unknown, the code checks the flag at run time. Programs
without `SED` pay nothing. The interpreter (precise mode) also does decimal arithmetic.

**Code entries.** Besides the 6502 vectors and jumps visible in the code, the translator
gets:

* the system routines called through RAM vectors (`VDSLST`, `VVBLKI`, ...);
* addresses that the program stores as constants into system vectors (`LDA #<p /
  STA VDSLST / LDA #>p / STA VDSLST+1`, `LDY #<p / LDX #>p / JSR SETVBV`).

So the cartridge's DLI and VBI routines are translated without a reference trace.
`--trace N` adds entries from a reference run: executed instructions, dynamic jump
targets and instructions that access chips.

**Stores to display memory.** ANTIC reads memory on its own, when it draws a line, and
the 6502 writes in a given cycle of an instruction. A translated segment first advances
time by all its cycles and then runs the code, so a store to screen memory could land in
a line that should still show the old value. So on the Atari, a store to RAM (absolute
from `$0400`, indexed, or through a pointer) ends a segment: the time before the store
passes before it, and the instruction's own cycles come in the next window, as with chip
accesses. Zero page, the stack and system variables (`$0000-$03FF`) do not split
segments.

**Results** (300 frames of the test cartridge with joystick movement; BASIC: typing and
running a program with `FOR`/`PRINT`/`SQR`, 1600 frames):

| | test cartridge, Machine's system | test cartridge, AltirraOS | Altirra BASIC + AltirraOS |
|---|---|---|---|
| translation | 118 blocks, 511 6502 instructions, 1 bank | 828 blocks, 2468 instructions, 6 banks | 1952 blocks, 5267 instructions, 13 banks (with `--trace`: 2162 blocks, 14 banks) |
| match | 300/300 frames, all NMIs and chip accesses | the same | 1600/1600 frames, 1583/1583 NMIs, 60,176 chip accesses |
| 6809 clock (average) | about 4.5 MHz | about 5 MHz | about 5.2 MHz (with `--trace`: 3.2 MHz) |

Drawing in BASIC (GRAPHICS 7, `PLOT`/`DRAWTO`) briefly needs up to about 25 MHz, about
9 MHz on average.

With `maszyna run` without `--mhz`, the Machine gets as many 6809 cycles as it needs,
and time follows the card's clock (59.9 frames per second).

## Cartridge files

The tool takes `.rom` files (a raw 8 KB image at `$A000` or 16 KB at `$8000`) and `.car`
files ("CART" header, type 1 or 2). A 16 KB cartridge occupies `$8000-$BFFF`; ANTIC
reads its data (such as a display list and text) straight from the cartridge, also after
translation. Other `.car` types (bank-switched) give a clear error
and come in stage 4.

## Tests

`cargo test -p maszyna-atari -p maszyna-core --features maszyna-core/atari`:

* translation identical to the reference: the Machine's system without a cartridge
  (120 frames), the test cartridge (300 frames), a 16 KB cartridge with its display list
  in the lower half, AltirraOS without a cartridge (90 frames), and Altirra BASIC with a
  program typed in by a script (420 frames, `1 4 9` on the screen);
* decimal mode after translation: `ADC`/`SBC` with D known and unknown, all carries,
  flags through `PHP`;
* random 6502 programs in a cartridge (all stable instructions and addressing modes,
  random `SED`/`CLD`, branches, stack operations), interrupted by the system's NMI at
  random places. `MASZYNA_ATARI_RANDOM` (default 6) and `MASZYNA_ATARI_RANDOM_FRAMES`
  (default 40) set the number of programs and frames. Checked on 250 programs of 40
  frames and 60 of 120;

* frame and VBI timing;
* a display list with text and players;
* POKEY timers and tone;
* the 6502 assembler;
* the system without a cartridge (the message on screen);
* 6502 decimal mode;
* `.car` files;
* the test cartridge: player movement, the BCD score on screen, DLI bars, sound on fire,
  and collision with the wall.

## Limitations

* NTSC only.
* Translation: 8 and 16 KB cartridges without bank switching (bank switching and
  `.xex` files come in stage 4).
* Large programs (BASIC) need a fast Machine: 5–9 MHz on average, more at times.
  `--trace N` (hints from a reference run) reduces how much runs in the interpreter.
* The undocumented `RRA`/`ISC` in decimal mode compute in binary (so does the reference).
* A 6502 stack that wraps through `$0100`/`$01FF` is not supported (as on the NES).
* Code run from the chip register area reads them without exact timing.
* No disk drive or tape: SIO ends with a timeout (BASIC cannot save or load programs).
  The POKEY serial receiver is not implemented.
* The Machine's system (`--os maszyna`) has no screen editor or CIO; games that call ROM
  routines outside the jump table work only with AltirraOS.
* Paddles (POT) return a constant value.
