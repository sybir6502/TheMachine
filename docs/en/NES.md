# NES games on the Machine

*English translation of [NES.md](../NES.md).*

`nes2m translate` takes the **binary** of an NES game (an iNES `.nes` file, mapper 0 /
NROM) and produces a **binary** for the Machine: a boot disk with the game's 6502 code
translated into native 6809 code. No source code of the game is used. The translated game
runs on the Machine's 6809, and `nes2m compare` / `nes2m side` prove frame by
frame that it behaves exactly like the original on an NES.

`nes2m` is a separate tool (`crates/nes2m`). The game runs in the ordinary Machine emulator
(`maszyna run --video`), because the NES card is part of the Machine's hardware. `nes2m`
without arguments prints help, and `nes2m GAME.nes` is short for `nes2m translate GAME.nes`.

![NES and the Machine side by side](../img/nes_side.png)

*`nes2m side`: on the left the reference NES (6502 interpreter), on the right the same
game translated to 6809 and running on the Machine. Same pad, every frame compared.*

## Games

The translator is tested on homebrew games whose licences allow modification and
translation. `tools/pobierz-gry-nes.sh` downloads them into `gry-nes/` (they are not part
of the repository):

| game | author | licence | board | notes |
|---|---|---|---|---|
| **Thwaite** (Missile Command style) | Damian Yerrick | GPL-3.0 | NROM-128, CHR-ROM | sprite-0 split, cycle-counted delays, NTSC/PAL detection by counting cycles, jump tables (`JMP (vec)` into unrolled code, RTS trick), stack tricks (`TSX`/`TXS`), Pently music |
| Concentration Room | Damian Yerrick | GPL-3.0 | NROM-128 | RTS-trick state machines |
| robotfindskitten | Damian Yerrick | zlib | NROM-256, CHR-RAM | 32 KB PRG, graphics uploaded to CHR-RAM |
| openNES Snake | Sebastian Dine | zlib | NROM-128 | written in C (cc65): compiler-generated code, two code banks |

The GPL and zlib licences allow translating the program; a disk image with a translated
GPL game is a derived work under the same licence (the game's sources are in the
repositories listed in the script).

## Quick start

```bash
./tools/pobierz-gry-nes.sh
cargo build --release
./target/release/nes2m translate gry-nes/thwaite.nes --name thwaite
./target/release/maszyna run --disk thwaite --video --sound
```

Type `B` in the monitor. The window switches to the NES picture (256×240).
Pad: **arrows**, **X** = A, **Z** = B, **Enter** = Start, **Shift/Tab** = Select.

Without `--mhz` the 6809 gets as many cycles as the game needs and time is paced by the
NES clock (60.1 frames per second). With `--mhz N` the 6809 is limited to N MHz; a game
that needs more simply runs slower (the result is the same, frame for frame).

Comparing with an NES:

```bash
./target/release/nes2m compare gry-nes/thwaite.nes --frames 3000 --input 200:08,210:00,300:08,310:00,400:08,410:00
./target/release/nes2m side gry-nes/thwaite.nes
```

`compare` runs both machines with the same button script and checks:

* every **frame** (NES colour numbers of all 256×240 pixels and colour emphasis),
* at every **NMI**: the virtual time (CPU cycle), the 6502 registers PC, A, X, Y, S,
  the whole **2 KB of RAM** (including the bytes the interrupt pushes on the stack, so
  the flags too) and a checksum of the **sound** samples,
* every **access to an NES register** (PPU, APU, pads): cycle, address, value.

Button script: `frame:buttons` in hex, from that vblank on; bits: b0 A, b1 B, b2 Select,
b3 Start, b4 up, b5 down, b6 left, b7 right. `@file` reads the script from a file.

### Results

| game | frames | frames identical | NMI identical | register accesses identical | 6809 needed for full speed |
|---|---|---|---|---|---|
| Thwaite (play with random input) | 8000 | 8000 | 7998/7998 | 290 340/290 340 | ~1.9 MHz (menus) – 3.7 MHz (heavy play) |
| Concentration Room | 1500 | 1500 | all | all | 1.5 MHz |
| robotfindskitten | 1500 | 1500 | all | all | 2.7 MHz |
| openNES Snake | 1500 | 1500 | all | all | 2.9 MHz |

Additionally `cargo test` translates **random 6502 programs** (every stable official and
undocumented opcode, every addressing mode, RAM mirrors, ROM writes, page crossings,
forward branches, stack operations, NMI interrupting at random points; every second
program also unmasks the APU frame IRQ with random `CLI`/`SEI`, and its handler
acknowledges it only every fourth time) and requires the same identity. Dynamic entry
points come from a reference run four times shorter, so later interrupts return to
places the trace did not mark. 300 programs were checked during development
(`MASZYNA_NES_RANDOM=300 cargo test --release -p maszyna-nes --test random`).

The reference emulator itself was checked independently:

* the 6502 interpreter passes **nestest** instruction by instruction (registers, cycles,
  PPU position; `MASZYNA_NES_TESTS=dir cargo test -p maszyna-nes --test nestest`),
* the PPU matches **TetaNES** (a separate Rust emulator): Thwaite 600/600 frames identical,
  Snake 599/599, Concentration Room 599/600, robotfindskitten 599/600
  (`tools/nes-crosscheck`).

## How it works

### The NES card

The Machine's video card shows 320×200 bitmaps in 16 fixed colours and the 6809 runs at
2 MHz – it cannot draw NES graphics (256×240, tiles and sprites, 25 of 64 colours) in
software. So the Machine got an optional expansion card (`maszyna-core`,
`devices::nes`), like the tile/sprite video chips of 8-bit computers:

* a picture chip compatible with the **2C02 PPU** (dot by dot: loopy scroll registers,
  8 sprites per line, sprite-0 hit, overflow, mirroring, palette, emphasis),
* a sound chip compatible with the **2A03 APU** (2 pulse, triangle, noise, DMC, frame
  counter, non-linear mixer),
* two NES pad ports,
* a **virtual NES clock** (1 789 773 Hz) – see below.

The card is visible only when `SYSCTL` bit 1 is set, so the existing Machine is
unchanged. In the core it is the cargo feature `nes`, off by default (about 150 KB of
state, which a microcontroller build without NES games does not need); `maszyna-host`
and `maszyna-nes` turn it on.

The translated *program* is entirely 6809 code; the card only replaces hardware the
Machine lacks. The reference NES emulator in `maszyna-nes` uses the same card with a
6502 interpreter.

### Virtual time

The PPU, APU and NMI must see exactly the same timing as on an NES, although the 6809
code takes a different number of cycles. Therefore the card counts time in **NES CPU
cycles**. The translated code is divided into *segments*; each one starts with a
**time window**:

```text
        JSR >$FE00+n     ; "the next instructions take n 6502 cycles"
```

The card answers by serving an instruction to the 6809: `RTS` when no interrupt falls
into those n cycles (time advances by n), or `JMP PRECISE` when one does (time stands
still). `JSR`/`RTS` leave the 6809 flags untouched.

* An access to a PPU/APU register ends a segment, so it happens in exactly the right
  cycle (the window counts the cycles up to the access).
* Taken branches have their own block entries that add +1/+2 cycles; page crossings
  add a cycle through a card register.
* **Precise mode**: when an NMI/IRQ is due inside a segment, the 6809 enters a **6502
  interpreter written in 6809** that executes instruction by instruction and accepts
  the interrupt after exactly the same instruction as the 6502 would. Then it returns
  to translated code at the next block. Like the 6502, it executes the first instruction
  of an interrupt handler before checking for interrupts again, and checks right after an
  `RTI` that unmasks a pending IRQ. `CLI` and `PLP` end a segment, so an IRQ that is
  already pending is taken right after them.
* DMC sample fetches stall the CPU for 4 cycles as soon as they happen, so the total time
  does not depend on how it was split into windows.
* **Idle loops** (e.g. `lda nmis : cmp nmis : beq :-`, `bit $2002 : bpl :-`, or
  `jmp *` in games that do all their work in the NMI) are recognised by the translator; the card skips whole iterations up to the next event,
  keeping the loop phase – this is why menus cost so few 6809 cycles.

### Translating 6502 to 6809

* Registers: A → A, X and Y → bytes in memory, S → U (`U = $0101 + S`, so
  `PHA` = `STA ,-U`), the NES zero page is the 6809 direct page (`DP = 0`), NES RAM lies
  at the same addresses.
* Flags N, Z, V, C live in the 6809 CC. The translator computes **flag liveness**
  over the whole program and protects only those flags that are still needed (including
  at every point where an interrupt may be accepted). The 6502 carry after subtraction is
  the inverse of the 6809 one – the translator tracks the **polarity** of C statically
  (`CMP; BCS` becomes `CMPA; BLO`, `SEC; SBC` becomes `ANDCC #$FE; SBCA`). V, destroyed
  by almost every 6809 instruction, lives in an exact copy in memory updated by the
  instructions that set V; `BVC`/`BVS`, `PHP`, `BRK` and interrupts read it from there,
  so V never has to be preserved in CC.
* Indexed, indirect and page-crossing addressing, ROM writes (ignored), RAM mirrors,
  open bus and undocumented opcodes (LAX, SAX, DCP, ISC, SLO, RLA, SRE, RRA, ANC, ALR,
  ARR, AXS, NOPs) are translated exactly; the unstable ones (XAA, AHX, …) stop the
  Machine (see Limitations).
* Code discovery: from the vectors along all jumps, plus **jump tables** recognised in
  ROM (the RTS trick `lda hi,x : pha : lda lo,x : pha`, `JMP (pointer)` filled from a
  table, and **jump engines** – routines that pop their return address and jump through
  a table of addresses placed right after the calling `JSR`, as in many Nintendo games),
  plus optionally addresses seen in a reference run (`--trace N`).
* Dynamic jumps (`RTS`, `RTI`, `JMP (ind)`) go through a table NES address → 6809
  address (+ bank). The 6502 stack holds exactly the same bytes as on an NES (return
  addresses of `JSR`, interrupt frames), so tricks with the stack work. An address not
  translated (code in RAM, unrecognised table) is executed by the interpreter – the
  result is still correct, only slower.
* Layout: the translated code is placed in fixed memory (window 0 after the library,
  window 1) and in **code banks** – 16 KB pages switched into window 3; jumps between
  banks go through a short routine that preserves all flags.

### Memory of the Machine during a game

| window | NROM-128 | NROM-256 |
|---|---|---|
| 0 `$0000-$3FFF` | NES RAM `$0000-$07FF`, library variables `$0800`, 6809 stack `$0900`, library and interpreter `$0A00`, fixed code | same |
| 1 `$4000-$7FFF` | fixed code | PRG `$8000-$BFFF` |
| 2 `$8000-$BFFF` | PRG (16 KB) | PRG `$C000-$FFFF` |
| 3 `$C000-$FDFF` | code banks | code banks |

Physical pages from 8 up: game page, window 1, PRG, banks, dispatch tables (NES →
6809, 4 + 2 pages), reverse tables for precise mode (one per code area), CHR.

### The boot disk

Sector 0 – the standard boot header; sectors 1+ – a small loader (started with `B`),
which reads the pages into RAM (checks that the Machine has enough), copies a trampoline
to `$3F00`, switches the MMU, turns off the ROM, turns on the NES card, loads CHR, sets
mirroring and starts the game from the 6502 RESET vector.

## NES card registers (when `SYSCTL` b1 = 1)

| address | meaning |
|---|---|
| `$FE00-$FE7F` | time window: an instruction fetch from `$FE00+n` reports a segment of n cycles; the card serves `RTS` or `JMP` to the precise-mode routine |
| `$FE80-$FE9F`, `$FEA0-$FEBF` | idle loop with period p (RAM loop / loop reading `$2002`); serves `RTS` |
| `$FEC0-$FEDF` | step: time += n; serves `RTS` |
| `$FEE0-$FEFF` | step that ends an instruction: time += n, read gives b7 = NMI, b6 = IRQ to accept now |
| `$FF80-$FF87` | PPU registers `$2000-$2007` |
| `$FF88` | W: b0 = show NES picture, b1 = CHR is RAM, b2-4 = mirroring (0 horizontal, 1 vertical, 2/3 single screen, 4 four screens) |
| `$FF89` | W: b0 = 6502 I flag |
| `$FF8A-$FF8B` | W: address of the precise-mode routine |
| `$FF8C-$FF8D` | W (16 bits): high byte ≠ 0 adds 1 cycle (page crossing) |
| `$FF8E` | W: `$A5` = NES power on |
| `$FF8F` | W: load CHR (8 KB) from a physical page |
| `$FF90-$FF92` | W: physical pages of NES RAM, PRG `$8000`, PRG `$C000` (for DMA and DMC) |
| `$FF98-$FF9F` | R: virtual cycle counter, frame counter |
| `$FFA0-$FFBF` | registers `$4000-$401F`: APU, `$4014` OAM DMA, `$4016`/`$4017` pads |

## Tools for checking the translation

| command | what it does |
|---|---|
| `nes2m compare` | runs both and compares frames, NMI states and register accesses |
| `nes2m side` | live window with both pictures and a running comparison (`--frames`, `--png`) |
| `cargo run -p maszyna-nes --example lockstep -- game.nes N` | at every entry into a translated block compares the whole 6502 state (registers, flags, RAM, cycle) with the reference – points at the first wrong block |
| `cargo run -p maszyna-nes --example profile -- game.nes N` | where the 6809 cycles go (library routines, blocks) |
| `tools/nes-crosscheck` | the reference emulator against TetaNES |

## Limitations

* Mapper 0 (NROM) only; other mappers switch PRG/CHR banks and need more work.
* A **6502 stack that wraps** around `$0100`/`$01FF` (S going below 0 or above $FF) is
  not supported – no working game does this.
* An access to an NES register through a pointer (`(zp),Y` → `$2007`) is timed exactly
  only when the reference run (`--trace`) has seen it; otherwise it happens at the end of
  its segment (the library counts such accesses).
* Unstable undocumented opcodes stop the Machine (as `KIL` does).
* Code must fit into fixed memory + 6 banks of 15.5 KB (with 512 KB of RAM).
