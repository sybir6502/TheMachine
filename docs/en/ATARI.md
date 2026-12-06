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
| 4 | `.xex` files (code in RAM) and bank-switched cartridges (XEGS, MegaCart) | **done** |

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

A `.xex` program (DOS format) and a bank-switched cartridge (`.car`) run the same way:

```bash
./target/release/atari2m asm sw/atari/xexdemo.asm -o xexdemo.xex
./target/release/atari2m play xexdemo.xex
./target/release/atari2m compare xexdemo.xex --frames 300 --input 100:14,150:08,170:00
./target/release/atari2m compare game.car --trace 2000 --frames 2000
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
| `$FF8D` | write `$A5`: empty the program port |
| `$FF8E` | write `$A5`: power on the chips |
| `$FF8F` | write: append a byte to the program port (up to 64 KB) |
| `$FF90-$FF93` | Machine RAM pages holding Atari memory `$0000`, `$4000`, `$8000`, `$C000` (for display DMA) |
| `$FF98-$FF9B`, `$FF9C-$FF9F` | cycle counter and frame counter (read) |
| `$FFA0-$FFBF` | GTIA (`$D000-$D01F`) |
| `$FFC0-$FFCF` | POKEY (`$D200-$D20F`) |
| `$FFD0-$FFDF` | ANTIC (`$D400-$D40F`) |
| `$FFE0-$FFE3` | PIA (`$D300-$D303`) |
| `$FFE4-$FFE5` | program port (`$D100-$D101`): `$D100` gives the next byte of the file, `$D101` = 1 while bytes remain |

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

## `.xex` files

A DOS executable: segments of `start, end, data` (a `$FFFF` header before the first),
`INITAD` (`$02E2`) called after the segment that set it, `RUNAD` (`$02E0`) at the end.
There is no disk drive or DOS here, so the file sits in the Atari card's **program
port**: `$D100` gives the next byte, `$D101` = 1 while bytes remain (on the Machine the
library writes the file into the card through `$FF8D`/`$FF8F` before starting). A small
6502 loader added to AltirraOS in free ROM space (`$F315`, 217 bytes of `$FF`) loads it,
called in place of the disk boot. It copies the segments, calls `INITAD` after each one,
and at the end sets `DOSVEC` to `RUNAD` (by default the start of the first segment), so
after start-up the system jumps to the program as if DOS had loaded it. `.xex` files work
only with AltirraOS 3.11 (the default system); segments must lie in RAM (up to `$BFFF`).

`atari2m asm FILE.asm -o FILE.xex` builds the file from the segments in `.org` order
(also without `-o` when the program has bytes below `$8000`). Example:
`sw/atari/xexdemo.asm` (an INIT segment, output through CIO, a BCD counter through
`(SAVMSC),Y`, self-modifying code, joystick and sound).

**Code in RAM.** The translator gets the bytes loaded from the file (the final image
after all segments) and translates code in RAM like code in ROM. But RAM can change:

* an instruction changed by a store to a fixed address (`INC insn+1`, `STA insn+2`) runs
  in the interpreter, and the next instruction starts a block, so self-modifying code
  works without run-time checks;
* each 6502 page with translated code in RAM (at most 128) has a **validity flag** in
  the card's memory. Entering a block checks the flags of its pages (`TST`/`BNE`,
  keeping the 6502 flags); if a page no longer matches the translation, the interpreter
  runs the block. Stores to such a page through a pointer or with an index go through
  the library (`MAPWR`), which compares the byte with the expected one and keeps a count
  of mismatching code bytes for the page. The page goes back to translated code when the
  code matches again (for example a routine copied to the same place later). A page is
  valid at start-up if its code bytes are zero (RAM after power-on);
* the dynamic jump table (`LOOKUP`) covers all 64 KB and sends mismatching pages to the
  interpreter.

## Bank-switched cartridges

| `.car` type | cartridge | switched window | notes |
|---|---|---|---|
| 1, 2 | 8 / 16 KB | – | |
| 12-14, 23-25 | XEGS 32 KB - 1 MB | 8 KB `$8000-$9FFF` | last bank fixed at `$A000-$BFFF` |
| 33-38 | switchable XEGS 32 KB - 1 MB | as XEGS | bit 7 disables the cartridge (RAM) |
| 26-32 | MegaCart 16 KB - 1 MB | 16 KB `$8000-$BFFF` | bit 7 disables the cartridge |

A store to any address `$D500-$D5FF` selects the bank (number = value & (banks-1));
bank 0 is selected at power-on. The reference switches on the last cycle of the store
instruction (as for chip accesses).

**On the Machine** window 2 shows the 16 KB `$8000-$BFFF` of the current bank: for XEGS
an image of "bank k + last bank", for MegaCart the bank itself (bank 0 is the normal
cartridge page, every other bank has its own page). A disabled cartridge is a RAM page.
The `RT_CCTL` routine changes the page in window 2 and the card's DMA page (`$FF92`), so
ANTIC reads characters and data from the right bank.

**Translation.** Code outside the window (the system, the last XEGS bank) is the main
program, and each bank has its own program: a separate analysis of the image "window =
this bank" and labels with a bank suffix (`L8000K2`). A bank's entries are jumps from the
main program into the window, the cartridge vectors and hints from a reference run
(`--trace` collects them per bank); jumps from a bank out of the window are entries of
the main program (repeated until nothing changes). A jump between programs goes through
`RT_GOTO` (the current bank's jump table, or the interpreter if there is no block).
`LOOKUP` for an address in the window uses the current bank's jump tables; banks without
code (data only) share one set of empty tables. Stores to `$D5xx` (and stores to RAM
under a cartridge that can be disabled) run in the interpreter: it switches the bank on
the exact cycle and then looks for the next block in the new bank, so switching from code
inside the window (continuing in another bank) also works. `JMP (ptr)` with the pointer in
the window is always a dynamic jump.

Memory: large cartridges need more than 1 MB of Machine RAM (up to 4 MB);
`atari2m translate` prints the right `--ram`, and the disk's loader checks that there is
enough memory.

## Cartridge files

The tool takes `.rom` files (a raw 8 KB image at `$A000` or 16 KB at `$8000`) and `.car`
files ("CART" header, the types in the table above). A 16 KB cartridge occupies
`$8000-$BFFF`; ANTIC reads its data (such as a display list and text) straight from the
cartridge, also after translation. A bank-switched cartridge must be a `.car` file (a raw
image larger than 16 KB does not say what type it is).

## Tests

`cargo test -p maszyna-atari -p maszyna-core --features maszyna-core/atari`:

* translation identical to the reference: the Machine's system without a cartridge
  (120 frames), the test cartridge (300 frames), a 16 KB cartridge with its display list
  in the lower half, AltirraOS without a cartridge (90 frames), and Altirra BASIC with a
  program typed in by a script (420 frames, `1 4 9` on the screen);
* `.xex`: `xexdemo` (200 frames with the joystick) and changing code in RAM (an INIT
  segment overwritten by the program, code changed through a pointer, so the page loses
  and regains its match, a routine copied at run time);
* bank-switched cartridges: XEGS 32 KB and switchable XEGS (code in three banks,
  characters read from the window changed in the middle of a frame, a bank switch from
  code inside the window), XEGS 512 KB (64 banks, more than 1 MB of Machine RAM),
  MegaCart 64 KB (the same main code in every bank, a routine in RAM disables the
  cartridge and writes RAM under it), without hints and with `--trace`;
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
* `.car` files (including XEGS banks and disabling) and `.xex` files (segments, the
  loader fits in AltirraOS);
* the test cartridge: player movement, the BCD score on screen, DLI bars, sound on fire,
  and collision with the wall.

## Limitations

* NTSC only.
* `.xex` files only with AltirraOS 3.11; segments only in RAM `$0000-$BFFF` (no loading
  under the OS or into 130XE extended memory), files up to 64 KB. Programs that read more
  data through SIO themselves (multi-part ones) will not load it.
* Code in RAM that is not in the `.xex` file (for example unpacked or loaded later) runs
  in the interpreter; at most 128 6502 pages of translated code in RAM.
* Bank-switched cartridges: XEGS, switchable XEGS and MegaCart only (no other schemes
  such as OSS, SpartaDOS X, Williams, AtariMax). 1 MB XEGS and 1 MB MegaCart fit in the
  Machine's 4 MB only if code lies in some of the banks. Code in RAM under a disabled
  cartridge and stores there run in the interpreter.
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
