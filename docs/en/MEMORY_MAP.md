# Maszyna 6809 Memory Map

*English translation of [MAPA_PAMIECI.md](../MAPA_PAMIECI.md).*

This document describes where RAM, ROM and device registers are located in the machine,
and how the monitor, BASIC and the sample programs use that space.
All addresses are hexadecimal.

## 1. Two levels of memory

The 6809 CPU sees only **64 KB** of addresses (`$0000-$FFFF`). The machine has much more
RAM (**512 KB** by default), divided into **16 KB pages**. The MMU splits the CPU address
space into **4 windows of 16 KB** and maps a chosen RAM page into each window.

```text
   CPU address space (64 KB)                 Physical RAM (512 KB = 32 pages)

   $0000 ┌──────────────────┐   MMU[0]=0      page  0 ┌───────────┐ ← system, programs
         │ window 0         │ ───────────────►        ├───────────┤
   $4000 ├──────────────────┤   MMU[1]=1      page  1 │           │
         │ window 1         │ ───────────────►        ├───────────┤
   $8000 ├──────────────────┤   MMU[2]=2      page  2 │           │
         │ window 2         │ ───────────────►        ├───────────┤
   $C000 ├──────────────────┤   MMU[3]=3      page  3 │           │
         │ window 3         │ ───────────────►        ├───────────┤
         │ ┌──────────────┐ │                 page  4 │ image     │ ← video card
   $E000 │ │ ROM (8 KB)   │ │                         ├───────────┤
   $FF00 │ │ I/O          │ │                 page  5 │ free      │
   $FF80 │ │ ROM          │ │                   ...   │ ...       │
   $FFFF └─┴──────────────┴─┘                 page 31 └───────────┘
```

After reset the windows show pages 0, 1, 2 and 3 in order, so a program that does not
touch the MMU sees an ordinary 64 KB. Changing the number in an MMU register immediately
replaces the contents of that window.

## 2. Physical RAM

| page | physical addresses | visible by default in | purpose |
|---|---|---|---|
| 0 | `$00000-$03FFF` | window 0 (`$0000-$3FFF`) | monitor variables and stack, programs from `$1000` |
| 1 | `$04000-$07FFF` | window 1 (`$4000-$7FFF`) | rest of programs (BASIC: program and arrays) |
| 2 | `$08000-$0BFFF` | window 2 (`$8000-$BFFF`) | free; window 2 is used for bank switching |
| 3 | `$0C000-$0FFFF` | window 3 (`$C000-$FFFF`) | RAM under the ROM and I/O |
| 4 | `$10000-$13FFF` | – | **image memory** of the video card (register `$FF41`) |
| 5-31 | `$14000-$7FFFF` | – | free pages for programs (BANK, MMU) |

The RAM size is set with `maszyna run --ram KB` (from 64 KB to 4 MB, a multiple of 16 KB).
A program can read the number of pages from register `$FF03`. The page number is taken
modulo the number of pages.

Rules followed by the monitor and the sample programs:

* **Do not remap window 0.** It holds the monitor variables, the CPU stack and the program itself.
* **Window 2 (`$8000-$BFFF`)** is the place for banks: a program maps the page it needs
  there and then restores the previous one (BASIC does this for `BANK n` and when drawing).
* **Page 4** is taken by the image while the video card is in use. For your own data,
  pages 5 and up are the safest choice.

## 3. CPU address space (64 KB)

| addresses | contents |
|---|---|
| `$0000-$3FFF` | window 0 → page `MMU[0]` (0 after reset) |
| `$4000-$7FFF` | window 1 → page `MMU[1]` (1 after reset) |
| `$8000-$BFFF` | window 2 → page `MMU[2]` (2 after reset) |
| `$C000-$DFFF` | window 3 → page `MMU[3]` (3 after reset) |
| `$E000-$FEFF` | monitor ROM (8 KB) when `SYSCTL` b0 = 1 (after reset); otherwise window 3 RAM |
| `$FF00-$FF7F` | **device registers** – always; they hide ROM and RAM |
| `$FF80-$FFFF` | ROM (including the interrupt vectors `$FFF0-$FFFF`) when the ROM is enabled |
| `$FE00-$FEFF`, `$FF80-$FFBF` | **NES card** when `SYSCTL` b1 = 1 (hides ROM and RAM; see [NES.md](NES.md)) |
| `$FC00-$FEFF`, `$FF80-$FFEF` | **Atari card** when `SYSCTL` b2 = 1 (hides ROM and RAM; see [ATARI.md](ATARI.md#the-card-in-the-machines-address-space)) |

Writes to ROM addresses go to the RAM underneath. With the ROM switched off
(`SYSCTL` = 0) the whole `$E000-$FFFF` area except I/O is RAM, and the program must
provide its own interrupt vectors at `$FFF0-$FFFF`.

## 4. Page 0 as used by the monitor

| addresses | size | purpose |
|---|---|---|
| `$0000-$00FF` | 256 B | free – direct page (DP) for programs |
| `$0100-$010B` | 12 B | interrupt vectors in RAM (table below) |
| `$0110-$011D` | 14 B | monitor variables (number buffer, last `D` address, counter, LBA…) |
| `$0120-$012B` | 12 B | disassembler variables (`U` command) |
| `$0130-$014F` | 32 B | disassembler operand text |
| `$0150-$017F` | 48 B | monitor variables: break (Ctrl+B, `C`), arrow scrolling, `U` history |
| `$0180-$01FF` | 128 B | free |
| `$0200-$02FF` | 256 B | buffer for the line typed in the monitor |
| `$0300-$04FF` | 512 B | disk sector buffer (`B` command) |
| `$0500-$07FF` | 768 B | CPU stack S (top at `$0800`, grows downwards) |
| `$0800-$0FFF` | 2 KB | free |
| `$1000-$3FFF` | 12 KB | user programs (recommended start address `$1000`); continues in window 1 |

### Interrupt vectors

The CPU fetches the handler address from ROM (`$FFF2-$FFFF`). The ROM handler jumps on
through a vector in RAM, so a program can replace an interrupt handler by writing its
own address:

| interrupt | ROM vector | RAM vector | default handler |
|---|---|---|---|
| SWI3 | `$FFF2` | `$0100` | `RTI` |
| SWI2 | `$FFF4` | `$0102` | `RTI` |
| FIRQ | `$FFF6` | `$0104` | `RTI` |
| IRQ | `$FFF8` | `$0106` | `RTI` |
| SWI | `$FFFA` | `$0108` | print registers and enter the monitor (`C` resumes) |
| NMI | `$FFFC` | `$010A` | Ctrl+B: `STOP`, registers, monitor (`C` resumes) |
| RESET | `$FFFE` | – | monitor start (`$F021`) |

Example: the demo and `sw/timer.asm` write the address of their own IRQ handler to
`$0106` and restore the previous value on exit.

## 5. Monitor ROM (`$E000-$FFFF`)

| addresses | contents |
|---|---|
| `$E000-$E206` | breaking a program (Ctrl+B, SWI), the `C` command, arrow scrolling, `D` and `U` lines |
| `$E207-$E40A` | help text |
| `$E40B-$EFFF` | free (about 3 KB, filled with `$FF`) |
| `$F000-$F020` | **API jump table** (fixed addresses, table below) |
| `$F021-$F4B2` | start (`RESET`), monitor commands, input/output, interrupt handlers |
| `$F4B3-$F5B6` | texts (banner, messages) |
| `$F5B7-$F954` | disassembler (`U` command) |
| `$F955-$FC90` | disassembler tables: opcodes and mnemonics |
| `$FC91-$FEFF` | free (623 B, filled with `$FF`) |
| `$FF00-$FF7F` | not visible – the device registers are here |
| `$FF80-$FFEF` | free |
| `$FFF0-$FFFF` | interrupt and RESET vectors |

The exact boundaries inside the ROM may move when the monitor changes.
Only the API table at `$F000` and the vectors at `$FFF0` are fixed.

### Monitor API

Programs call monitor routines with `JSR` to a fixed address (file `sw/rom.inc`):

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
| `$F01B` | GETLINE | read a line into buffer X, max. B characters → B = length |
| `$F01E` | PUTHEX4 | D in hex |

## 6. Device registers (`$FF00-$FF7F`)

Unused addresses in this area read as `$FF`; writes to them have no effect.

### System and MMU

| address | R/W | name | meaning |
|---|---|---|---|
| `$FF00` | R/W | SYSCTL | b0 = ROM enabled, b1 = NES card visible (`$FE00-$FEFF`, `$FF80-$FFBF`), b2 = Atari card visible (`$FC00-$FEFF`, `$FF80-$FFEF`) |
| `$FF01` | W | EXIT | stop the emulator with exit code = value written |
| `$FF02` | R | ID | `'M'` – machine identifier |
| `$FF03` | R | PAGES | number of 16 KB RAM pages (0 = 256) |
| `$FF08` | R/W | MMU0 | RAM page in window 0 (`$0000-$3FFF`) |
| `$FF09` | R/W | MMU1 | RAM page in window 1 (`$4000-$7FFF`) |
| `$FF0A` | R/W | MMU2 | RAM page in window 2 (`$8000-$BFFF`) |
| `$FF0B` | R/W | MMU3 | RAM page in window 3 (`$C000-$FFFF`) |

### Character terminal

| address | R/W | meaning |
|---|---|---|
| `$FF10` | R | status: b0 = character received, b1 = transmitter ready, b7 = interrupt pending |
| `$FF11` | R/W | read: received character; write: character to send |
| `$FF12` | R/W | control: b0 = IRQ when a character is received |

### Disk (4 drives)

| address | R/W | meaning |
|---|---|---|
| `$FF20` | R/W | write: command; read: status (b7 = medium in drive, b6 = error, b0 = data in buffer) |
| `$FF21-$FF23` | R/W | sector number LBA (24 bits, most significant byte first) |
| `$FF24` | R/W | sector buffer data port (byte-by-byte transfer) |
| `$FF25-$FF26` | R/W | DMA address (CPU address, translated by the MMU) |
| `$FF27-$FF29` | R | capacity of the selected drive in sectors |
| `$FF2A` | R/W | selected drive 0-3 |
| `$FF2B` | R | error code of the last operation (0 = none) |

Commands and error codes are described in [ARCHITECTURE.md](ARCHITECTURE.md#io-registers).

### 50 Hz timer

| address | R/W | meaning |
|---|---|---|
| `$FF30` | R/W | write: b0 = IRQ on every tick; read: b7 = tick occurred (cleared on read), b0 = IRQ enabled |
| `$FF31` | R | tick counter modulo 256 |

### Real-time clock

The UTC date and time, counted in CPU cycles, from 2000-01-01 to the year 2135. A reset of
the Machine does not change the clock. On the PC the emulator sets it at start from the
computer's clock. On the Pico the clock is not set after power-on, so a program has to set
it (for example LOG asks for the date and time).

| address | R/W | meaning |
|---|---|---|
| `$FF32` | R/W | write: 1 = latch the current time into `$FF33-$FF3A`, 2 = set the clock from `$FF33-$FF39`; read: b0 = clock set |
| `$FF33` | R/W | second 0-59 |
| `$FF34` | R/W | minute 0-59 |
| `$FF35` | R/W | hour 0-23 |
| `$FF36` | R/W | day 1-31 |
| `$FF37` | R/W | month 1-12 |
| `$FF38-$FF39` | R/W | year (high byte first) |
| `$FF3A` | R | day of the week (0 = Sunday) |

To read: write 1 to `$FF32`, then read the registers (latched, so consistent).
To set: write 1 to `$FF32` (current values), change some registers, write 2 to `$FF32`.

### AUX serial port

A port for external devices, for example controlling a radio over CAT
([LOG.md](LOG.md), the `sw/pascal/ft817.inc` module). On the PC the emulator connects it to
the computer's serial port, to a TCP connection or to a radio simulator (`maszyna run --aux`).
On the Pico it is UART1 on pins GP4 (TX) and GP5 (RX). Received bytes wait in a 64-byte queue.

| address | R/W | meaning |
|---|---|---|
| `$FF54` | R/W | read: b0 = a byte is waiting, b1 = ready to send, b7 = port connected; write 1 = discard received bytes |
| `$FF55` | R/W | read: the received byte (removes it from the queue); write: a byte to send |
| `$FF56` | R/W | speed in units of 1200 baud: 4 = 4800, 8 = 9600 (after start), 32 = 38400 |

### Video card

| address | R/W | meaning |
|---|---|---|
| `$FF40` | R/W | mode: 0 off, 1 text 40×25, 2 graphics 320×200 / 4 colours, 3 graphics 160×200 / 16 colours |
| `$FF41` | R/W | RAM page holding the image (4 after reset) |
| `$FF42` | R/W | border colour 0-15 |
| `$FF43` | R/W | b0 = IRQ at the start of every frame |
| `$FF44` | R | b7 = new frame (cleared on read) |
| `$FF45` | R | frame counter (50 per second) |
| `$FF46-$FF49` | R/W | PAL0-PAL3: colours 0-15 for mode 2 |
| `$FF4A` | R/W | text cursor: column |
| `$FF4B` | R/W | text cursor: row |
| `$FF4C` | R/W | b0 = cursor visible (blinking) |

### Keys and sound

| address | R/W | meaning |
|---|---|---|
| `$FF50` | R | key state (1 = held down now): b0 ←, b1 →, b2 ↑, b3 ↓, b4 space |
| `$FF52` | R/W | settings memory: byte number 0-63 |
| `$FF53` | R/W | settings memory: byte value (the number grows by 1 after every access) |
| `$FF60` | R/W | sound: register number of the AY-3-8912-compatible chip (0-15) |
| `$FF61` | R/W | sound: value of the selected register |
| `$FF70-$FF7C` | R/W | network controller: status/command, result, station, port, DMA, length, received packet; see [NETWORK.md](NETWORK.md) |

The sound chip registers are described in [ARCHITECTURE.md](ARCHITECTURE.md#sound).

### Map of the whole I/O area

```text
$FF00-$FF03  system      $FF30-$FF3A  clocks          $FF60-$FF61  sound
$FF04-$FF07  free        $FF3B-$FF3F  free            $FF62-$FF6F  free
                                                      $FF70-$FF7C  network
                                                      $FF7D-$FF7F  free
$FF08-$FF0B  MMU         $FF40-$FF4C  video card
$FF0C-$FF0F  free        $FF4D-$FF4F  free
$FF10-$FF12  terminal    $FF50        keys
$FF13-$FF1F  free        $FF51        free
$FF20-$FF2B  disk        $FF52-$FF53  settings memory
$FF2C-$FF2F  free        $FF54-$FF56  AUX port
$FF20-$FF2B  disk
$FF2C-$FF2F  free

with SYSCTL b1 = 1: $FE00-$FEFF NES card timing port, $FF80-$FFBF NES card registers
(PPU, control, APU and pads) – see NES.md
with SYSCTL b2 = 1: $FC00-$FDFF Atari card memory, $FE00-$FEFF its timing port,
$FF80-$FFEF Atari card registers (control, GTIA, POKEY, ANTIC, PIA) – see ATARI.md
```

## 7. Image memory (page 4)

The image occupies one RAM page. A program draws by mapping it into a window (usually
window 2: `$8000-$BFFF`) and writing bytes. The addresses below are offsets from the
start of the page.

| mode | layout |
|---|---|
| 1: text 40×25 | `$0000-$03E7` character codes (40 per row), `$0400-$07E7` attributes: b0-3 foreground, b4-7 background; characters ≥ 128 are drawn inverted |
| 2: 320×200, 4 colours | `$0000-$3E7F`: 80 bytes per line, 2 bits per pixel (b7-6 = leftmost pixel) |
| 3: 160×200, 16 colours | `$0000-$3E7F`: 80 bytes per line, 4 bits per pixel (b7-4 = leftmost pixel) |

Example: pixel (x, y) in mode 3 is in byte `$8000 + y*80 + x/2` (with the image in
window 2); an even pixel is the upper 4 bits, an odd one the lower 4 bits.

## 8. Program memory

### MASZYNA BASIC

| addresses | contents |
|---|---|
| `$1000-$2964` | interpreter code and keyword tables |
| `$2965-$3B9F` | interpreter data: variables `A-Z`, array descriptors, variables `A$-Z$` (26 × 81 B), temporary string stack, command history, line and sector buffers |
| `$3BA0-…` | **BASIC program**, followed directly by arrays (`DIM`) |
| `…-$7FFF` | end of the program and array area (about 17.5 KB together) |
| `$8000-$BFFF` | window 2: `BANK n` maps any page here; drawing briefly maps the image page here |

The address `$3BA0` may change when the interpreter grows. The current free memory is
shown by `FRE(0)` and by the message after BASIC starts.

### CEGIELKI game, DEMO 6809 and ARKUSZ 6809

| program | code and data | notes |
|---|---|---|
| `sw/cegielki.asm` | `$1000-$1959` | image in window 2 for the whole game |
| `sw/demo.asm` | `$1000-$1BCC` | image in window 2; IRQ handler (music) via vector `$0106` |
| `sw/arkusz.asm` | `$1000-$2680` | cells in window 1: records `$4000-$72FF` (408 × 32 B), index `$7300-$7FFF`; image in window 2 |

### The PS/M system

The system occupies `$C000-$DFFF` (code `$C000-$D3FF`, data `$D400-$DFFF`) and loads `.COM`
programs at `$1000` (up to `$BFFF`). The base page `$005C-$00FF` holds the argument FCBs and
the `$0080` buffer. Details: [SYSTEM.md](SYSTEM.md#3-memory).

## 9. Disk

A disk is a sequence of 512-byte sectors. Only these areas have a meaning:

| sectors | contents |
|---|---|
| 0, bytes 0-7 | boot disk header: `"M9"`, load address, start address, number of program sectors |
| 0, bytes `$10-$2F` | disk label (up to 31 characters, zero-terminated) |
| from 1 | boot program (loaded by the monitor's `B` command) |
| 128 + 64·n to 191 + 64·n | slot `n` (0-9) for a BASIC program (`SAVE n` / `LOAD n`) |
| 800 + 40·n to 832 + 40·n | slot `n` (0-9) for an ARKUSZ 6809 sheet (header + 32 sectors) |

A 1 MB disk (2048 sectors) holds all 10 BASIC slots.

A disk formatted for PS/M has a different layout (system in sectors 1-31, directory and
files from sector 32) – see [SYSTEM.md](SYSTEM.md#5-disk-format).

## See also

* [ARCHITECTURE.md](ARCHITECTURE.md) – how the devices work, disk commands, sound registers
* [BASIC.md](BASIC.md) – the MASZYNA BASIC language
* [SYSTEM.md](SYSTEM.md) – the PS/M operating system
* `sw/rom.inc` – names of API addresses and registers for inclusion in assembler programs
