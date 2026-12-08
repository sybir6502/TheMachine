# TheMachine – Maszyna 6809

*Virtual computer with ISA of Motorola 6809.*

**[English](#english)** | **[Polski](#polski)**

## English

A prototype of a virtual 8-bit computer with a **Motorola 6809**-compatible CPU,
written in Rust. The core is `no_std` (no allocation), so the same code runs on a PC
(Ubuntu) and on microcontrollers (RP2040/RP2350, ESP32 …). The machine is called
*Maszyna* ("the Machine" in Polish); its own messages (monitor, BASIC) are in Polish.

* **6809 CPU**: the complete documented instruction set (pages 0/2/3), all addressing
  modes, NMI/FIRQ/IRQ interrupts, SWI1-3, CWAI, SYNC, cycle counting
* **Banked memory**: MMU with 4 windows of 16 KB, from 64 KB to 4 MB of RAM (512 KB by default)
* **ASCII character terminal**: ACIA-style port with an optional receive interrupt
* **Disks**: 4 drives, images with 512-byte sectors, PIO or DMA transfer; a disk library
  (create, mount, delete, labels, list) available from the host and from inside the machine
* **50 Hz timer** raising IRQ interrupts, and a **real-time clock** (date and time)
* **Video card**: 40×25 text in 16 colours, 320×200 graphics in 4 colours and 160×200
  in 16 colours; the image lives in a RAM page and is shown in a separate window on the PC (`--video`)
* **Sound** compatible with the AY-3-8912: 3 channels, noise, envelope; on the PC through
  the system audio player (`--sound`) or into a WAV file (`--wav`)
* **ROM monitor** (8 KB): memory dump and editing, 6809 disassembler, scrolling with the arrow
  keys, breaking any program with Ctrl+B and continuing it (`C`), MMU, sector read and
  write, booting from disk, SWI trap with register display, an API jump table for programs
* **Network of Machines** inspired by the BBC Micro's Econet: station numbers kept in a
  non-volatile settings memory, packets over UDP on the home network, BASIC commands and
  a chat program ([docs/en/NETWORK.md](docs/en/NETWORK.md))
* **NES games translated to 6809**: `nes2m translate` turns the binary of an NES game
  (mapper 0) into a Machine boot disk with native 6809 code; an optional NES card (2C02-style
  picture chip, 2A03-style sound, pads) provides the hardware; `nes2m compare` and
  `nes2m side` prove frame by frame that the result is identical to an NES
  ([docs/en/NES.md](docs/en/NES.md))
* **Atari 800 software**: an Atari card (ANTIC, GTIA,
  POKEY and PIA-style chips), a reference emulator with AltirraOS (or the Machine's own
  Atari system), built-in Altirra BASIC, 8 and 16 KB cartridges, bank-switched XEGS and
  MegaCart cartridges, `.xex` programs (with code in RAM), and the 6502 → 6809
  translator: `atari2m translate` makes a boot disk,
  `atari2m compare` and `atari2m side` check it frame by frame against the reference
  ([docs/en/ATARI.md](docs/en/ATARI.md))
* **6809 assembler** (`maszyna asm`), used to build the ROM and the programs
* **MASZYNA BASIC**: a BASIC interpreter with string variables, arrays (`DIM`),
  graphics (`SCREEN`, `PLOT`, `LINE`…), sound (`SOUND`, `ENVELOPE`), program saving
  and disk management (see [docs/en/BASIC.md](docs/en/BASIC.md))

| text mode | 320×200, 4 colours | 160×200, 16 colours |
|---|---|---|
| ![mode 1](docs/img/tryb1.png) | ![mode 2](docs/img/tryb2.png) | ![mode 3](docs/img/tryb3.png) |

### BASIC

```bash
./target/release/maszyna disk create basic --boot sw/basic.asm --label "MASZYNA BASIC"
```
```bash
./target/release/maszyna run --disk basic --video
```

The `--video` option opens a window with the video card's image; without it the machine
runs in the terminal only. Type `B` in the monitor (`bajtow wolnych` = bytes free,
`znaki` = characters, `pusty` = empty):

```text
MASZYNA BASIC v0.2
17044 bajtow wolnych
OK
10 DIM N$(2): N$(1)="Ala": N$(2)="Ola"
20 FOR I=1 TO 2: PRINT I;". ";N$(I);" (";LEN(N$(I));" znaki)": NEXT I
RUN
1. Ala (3 znaki)
2. Ola (3 znaki)
OK
MKDISK "games", 512, "My games"
OK
MOUNT "games", 1
OK
DRIVES
0: BASIC          1024 KB        MASZYNA BASIC
1: GAMES          512 KB         My games
2: (pusty)
3: (pusty)
OK
```

### The CEGIELKI game

A game written in 6809 assembler (*cegiełki* = "little bricks"): bounce the ball with the
paddle to break all the bricks. There are 4 level layouts, 3 lives, points depending on the
brick row, and a high score.

```bash
./target/release/maszyna disk create cegielki --boot sw/cegielki.asm --label "Gra CEGIELKI"
```
```bash
./target/release/maszyna run --disk cegielki --video --sound
```

Type `B` in the terminal, then click the window. Controls: arrows ← → (or A, D),
space launches the ball, Q quits. The game has sound effects: bounces, broken bricks
(higher row – higher pitch), losing the ball, a new level.

![CEGIELKI](docs/img/cegielki.png)

### Demo

A showcase of the machine in 6809 assembler (`sw/demo.asm`): a starfield in three layers,
bars waving along a sine curve, a rainbow scrolling text and volume meters, plus music:
"Nocny lot" ("Night Flight"), an original piece in the style of 1980s electronic music
(chord arpeggios, a melody with swell and vibrato, a pulsing bass), played from the 50 Hz
timer interrupt. The border flashes at the start of every bar. Everything fits into
40 000 cycles per frame, so it runs smoothly at 50 frames per second.

```bash
./target/release/maszyna disk create demo --boot sw/demo.asm --label "DEMO 6809"
```
```bash
./target/release/maszyna run --disk demo --video --sound
```

Type `B` in the terminal; `Q` ends the demo.

![Demo](docs/img/demo.png)

### ARKUSZ 6809 spreadsheet

An original spreadsheet written in 6809 assembler (`sw/arkusz.asm`, *arkusz* = "sheet"),
in the spirit of 1980s spreadsheets: a grid of columns A-Z and rows 1-64, numbers with two
decimal places (32-bit fixed point), text, and formulas with automatic recalculation.

```bash
./target/release/maszyna disk create arkusz --boot sw/arkusz.asm --label "ARKUSZ 6809"
```
```bash
./target/release/maszyna run --disk arkusz --video
```

| input | example |
|---|---|
| number | `1500`, `-3,5`, `1200.75` (comma or dot) |
| text | `Rent`; a leading `"` forces text: `"123` |
| formula | `=B2+C2`, `=(A1+A2)*3`, `=$A$1*B3` (`$` = absolute reference) |
| functions | `=SUMA(B2:B6)` (sum), `=SREDNIA(…)` (average), `=MIN(…)`, `=MAX(…)`, `=ILE(…)` (count) |

Arrows move the cursor, typing starts a new entry, Enter edits the current cell, an arrow
key confirms an entry and moves on. The `/` key opens the commands: **Z** save (slot 0-9 on
the disk), **W** load, **K** copy the current cell to a range (formula references are
shifted, `$` parts stay), **U** delete, **S** column width, **I** go to cell, **N** new
sheet, **X** quit. A formula error shows as `#BLAD` (error).

![ARKUSZ 6809](docs/img/arkusz.png)

### NES games

`nes2m translate` translates an NES game binary (iNES file, mapper 0) into 6809 code
for the Machine – binary to binary, without the game's source. The test games have free
licences (Thwaite and Concentration Room – GPL-3.0, robotfindskitten and openNES Snake –
zlib); `tools/pobierz-gry-nes.sh` downloads them.

```bash
./tools/pobierz-gry-nes.sh
./target/release/nes2m translate gry-nes/thwaite.nes --name thwaite
./target/release/maszyna run --disk thwaite --video --sound
```

Type `B`; pad: arrows, X = A, Z = B, Enter = Start, Shift/Tab = Select. Comparison with an
NES (every frame, the full 6502 state at every NMI, every register access):

```bash
./target/release/nes2m compare gry-nes/thwaite.nes --frames 3000 --input 200:08,210:00,300:08,310:00
./target/release/nes2m side gry-nes/thwaite.nes
```

![NES and the Machine side by side](docs/img/nes_side.png)

Details, results and limitations: [docs/en/NES.md](docs/en/NES.md).

### Atari 800 cartridges

The same path as for the NES, for Atari 800 cartridges and `.xex` programs. There is an
Atari card, a reference emulator with AltirraOS and Altirra BASIC (free replacements, so
the Atari ROM is not needed; `--os maszyna` selects the Machine's own small system), a
6502 assembler, a test cartridge and the translator:

```bash
./target/release/atari2m asm sw/atari/demo.asm -o demo.rom
./target/release/atari2m play demo.rom                     # reference emulator
./target/release/atari2m translate demo.rom --name demo    # 6809 boot disk
./target/release/maszyna run --disk demo --video --ram 1024 --sound   # then B in the monitor
./target/release/atari2m side demo.rom                     # reference and Machine side by side
./target/release/atari2m side basic --trace 3000           # Altirra BASIC; keys go to both sides
./target/release/atari2m asm sw/atari/xexdemo.asm -o xexdemo.xex
./target/release/atari2m compare xexdemo.xex --frames 300  # .xex program loaded into RAM
```

![The test cartridge: reference and the Machine side by side](docs/img/atari_side.png)

Plan, the card, the system and limitations: [docs/en/ATARI.md](docs/en/ATARI.md).

### Network and chat

Machines on one home network (or several on one computer) talk to each other like BBC
Micros on Econet. Give each one a station number and a shared network name, then run the
`sw/czat.bas` chat (BASIC commands: `STATION`, `STATIONS`, `NETOPEN`, `NETSEND`, `NET$`):

```bash
maszyna run --disk basic --nvram station1.nvram --station 1 --net DOM
maszyna run --disk basic --nvram station2.nvram --station 2 --net DOM
```

Details: [docs/en/NETWORK.md](docs/en/NETWORK.md).

### PS/M operating system

A simple disk operating system modelled on CP/M 2.2: the `A>` prompt, 8.3 file names on
drives A:-D:, `DIR`, `TYPE`, `ERA`, `REN`, `SAVE`, `.COM` programs loaded at `$1000` and system
calls with the CP/M function numbers. Programs: `STAT` (free space, file attributes, the disk
library), `PIP` (copying), `FORMAT` (new bootable disks) and `BASIC` saving programs to files.
Network drives: `SERWER.COM` on station 254 shares its library disks, and `NET E: 254 DANE`
mounts one as drive E: or F: on another Machine (many read, one writes). `BAZA` is a
database modelled on dBASE IV that keeps its data in real `.DBF` files. Programs can also
be written in Pascal: `maszyna pascal` compiles a Turbo Pascal-style dialect to `.COM`.
`maszyna fs` moves files between the PC and PS/M disks:

```bash
maszyna fs format psm                    # bootable PS/M disk
maszyna fs put psm sw/psm/stat.asm sw/psm/pip.asm sw/psm/format.asm sw/basic.asm
maszyna fs put psm sw/psm/serwer.asm sw/psm/net.asm sw/baza/baza.asm
maszyna fs put psm sw/pascal/hanoi.pas   # Pascal, compiled to HANOI.COM
maszyna run --disk psm                   # in the monitor: B
```

Details: [docs/en/SYSTEM.md](docs/en/SYSTEM.md), the database: [docs/en/BAZA.md](docs/en/BAZA.md),
Pascal: [docs/en/PASCAL.md](docs/en/PASCAL.md). Written in Pascal: `LOG`, an amateur radio
logbook on `.DBF` files with ADIF export and FT-817 radio control over CAT
([docs/en/LOG.md](docs/en/LOG.md)).

### Raspberry Pi Pico

The [`pico/`](pico/README.md) directory has firmware for the Raspberry Pi Pico (RP2040):
the Machine runs on the board with a USB or UART serial terminal, BASIC and a disk library
in flash (create disks and save programs, kept after power-off). Built-in disks also hold
the PS/M system with its programs and the BAZA database (`B PSM`, `B BAZA` in the monitor).

### ESP32 (FabGL VGA32)

The [`esp32/`](esp32/README.md) directory has experimental firmware for the FabGL / TTGO VGA32
board: the Machine with a VGA screen (80×25 terminal and Machine graphics), a PS/2 keyboard,
sound through the board's DAC and the same disk library in flash as on the Pico.

### Quick start (Ubuntu)

```bash
curl --proto '=https' -sSf https://sh.rustup.rs | sh     # if Rust is missing (>= 1.87 required)
cargo build --release
```

```bash
./target/release/maszyna mkdisk disk.img --boot sw/banktest.asm
```

```bash
./target/release/maszyna run --disk disk.img
```

Example session (`Dysk` = disk, `sektorow` = sectors, `Test bankow pamieci` = memory bank
test, `sprawne` = working):

```text
MASZYNA 6809  monitor v0.1
RAM: 512 KB
Dysk: $000800 sektorow
> B
Start od $1000
Test bankow pamieci (okno $8000):
...............................
OK, sprawne: 512 KB RAM
> D F000 20
F000: 7E F0 61 7E F2 E3 7E F2 D4 7E F2 FE 7E F3 19 7E  ~.a~..~..~..~..~
> Q
```

`Ctrl+]` stops the emulator at any time. `Ctrl+B` breaks the running program and shows where it
stopped (`C` continues it). The `H` command shows the monitor help.

The disassembler (`U address [count]`) shows instructions from the given address;
`U` without an address continues where the previous listing ended:

```text
> U 1618 4
1618  34 16             PSHS  A,B,X
161A  34 02             PSHS  A
161C  86 50             LDA   #$50
161E  3D                MUL
```

#### `maszyna` commands

| command | description |
|---|---|
| `maszyna run [--disk P] [--ram KB] [--mhz N] [--rom P] [--trace]` | run the machine; `--mhz 0` = full speed |
| `maszyna run --video [--scale N]` | as above, with an image window (you can type in it too); `--png FILE` saves the last frame |
| `maszyna run --sound [--wav FILE]` | with sound (needs `pacat`, `pw-cat` or `aplay`); `--wav` records the sound to a file |
| `maszyna run --disk psm --aux PORT` | connect the Machine's AUX serial port: a serial port (`/dev/ttyUSB0`, Bluetooth `/dev/rfcomm0`, `COM5`), `tcp:HOST:PORT` or `ft817` (a radio simulator); used by LOG for CAT |
| `maszyna run --station N --net NAME [--nvram FILE]` | save the station number and network name in the settings memory (kept after restart); `--net-port`, `--net-bcast` set the UDP port and broadcast address |
| `maszyna asm file.asm [-o file.bin] [-l listing.txt]` | assemble a program |
| `maszyna mkdisk disk.img [--size KB] [--label T] [--boot prog.asm] [--force]` | create a (bootable) disk image anywhere |
| `nes2m translate GAME.nes [-o FILE.img \| --name NAME] [--listing FILE.asm] [--trace N]` | translate an NES game (mapper 0) to a 6809 boot disk |
| `nes2m compare GAME.nes [--frames N] [--input SCRIPT\|@FILE] [--png DIR]` | run the reference NES and the translated game, compare frames, NMI states, register accesses |
| `nes2m side GAME.nes [--scale N] [--frames N] [--png FILE]` | window: NES and the Machine side by side, same pad |
| `atari2m play [GAME.rom\|GAME.car\|basic] [--os OS] [--scale N] [--frames N] [--png FILE] [--input SCRIPT\|@FILE] [--mute]` | run an Atari 800 cartridge in the reference emulator (window, or headless with `--frames`) |
| `atari2m translate [GAME.rom\|basic] [--os OS] [-o FILE.img \| --name NAME] [--listing FILE.asm] [--trace N]` | translate an Atari 800 cartridge (with the system) to a 6809 boot disk |
| `atari2m compare [GAME.rom\|basic] [--os OS] [--frames N] [--input SCRIPT\|@FILE] [--trace N]` | run the reference and the translated program, compare frames, NMI states, chip accesses |
| `atari2m side [GAME.rom\|basic] [--os OS] [--scale N] [--frames N --png FILE] [--input ...] [--mute]` | window: reference Atari and the Machine side by side, same joystick and keyboard |
| `atari2m asm FILE.asm [-o FILE.rom]` | assemble a 6502 program into an 8 or 16 KB cartridge |
| `maszyna disk list` | list disks in the library (`./dyski` or `$MASZYNA_DYSKI`) |
| `maszyna disk create NAME [--size KB] [--label T] [--boot prog.asm]` | create a disk in the library |
| `maszyna disk delete NAME` / `maszyna disk label NAME TEXT` | delete a disk / change its label |

`run --disk` takes a library name or a path to an image; `--mount N=NAME` mounts a disk
in drive N (1-3).

Input can also be piped, e.g. `printf 'B\nQ\n' | maszyna run --disk disk.img --mhz 0`.

#### Sample programs (`sw/`)

| file | what it shows |
|---|---|
| `basic.asm` | the MASZYNA BASIC interpreter |
| `zgadnij.bas` | "guess the number" game in BASIC |
| `grafika.bas` | graphics modes demonstration |
| `gama.bas` | C major scale on the sound generator |
| `czat.bas` | chat between Machines over the network |
| `demo.asm` | demo: stars, bars, scrolling text and the "Nocny lot" music in an interrupt (assembler) |
| `cegielki.asm` | CEGIELKI game: paddle, ball and bricks (assembler, 160×200 mode) |
| `arkusz.asm` | ARKUSZ 6809 spreadsheet (assembler, text mode) |
| `hello.asm` | calling the monitor API |
| `litera.asm` | the smallest program: prints "A" |
| `banktest.asm` | bank switching: writes and verifies every 16 KB page |
| `timer.asm` | 50 Hz timer IRQ interrupts, the `SYNC` instruction |
| `rom.inc` | monitor API and I/O register addresses for inclusion (`INCLUDE`) |

### Structure

```text
crates/maszyna-core   no_std: CPU, MMU/bus, devices, Machine
crates/maszyna-asm    6809 assembler (library)
crates/maszyna-host   the `maszyna` program for Linux: terminal, file-backed disks, CLI
crates/maszyna-pascal Pascal compiler (Pascal → 6809 assembly → PS/M .COM)
crates/maszyna-nes    NES: 6502 → 6809 translator, reference NES emulator, comparisons
crates/nes2m          the `nes2m` program: NES game → Machine boot disk, comparisons with the NES
crates/maszyna-atari  Atari 800: reference emulator, AltirraOS/BASIC, the Machine's Atari OS, 6502 assembler, cartridges
crates/atari2m        the `atari2m` program: running and assembling Atari cartridges
tools/                NES game download script, cross-check against TetaNES
rom/monitor.asm       ROM source (assembled automatically by `cargo build`)
sw/                   sample programs (sw/psm: the PS/M system and .COM programs, sw/baza: the database, sw/pascal: Pascal, sw/atari: Atari test cartridge)
docs/en/MEMORY_MAP.md memory map: RAM pages, MMU windows, ROM, I/O registers, programs, disk
docs/en/ARCHITECTURE.md  how the devices work, ROM API, porting to a microcontroller
docs/en/NETWORK.md    network of Machines (Econet-style): design and progress
docs/en/SYSTEM.md     the PS/M operating system (CP/M-style): commands, BDOS calls, disk format
docs/en/BASIC.md      the MASZYNA BASIC language
docs/en/BAZA.md       BAZA, the dBASE-style database for PS/M (.DBF files)
docs/en/PASCAL.md     the Pascal compiler: language, built-ins, files, how it works
docs/en/LOG.md        LOG, the amateur radio logbook in Pascal
docs/en/NES.md        NES games: the translator, the NES card, verification
docs/en/ATARI.md      Atari 800 cartridges: plan, the Atari card, the system, atari2m
```

(The Polish originals of these documents are in `docs/`.)

### Tests

```bash
cargo test
```

86 tests: CPU instructions (flags, DAA, MUL, indexed modes, stack, interrupts, NMI, cycle
counts, sieve of Eratosthenes), assembler encoding, and whole-machine tests (monitor,
booting from disk, 256/512 KB banks, disk read and write, timer interrupts, the real-time clock calendar, BASIC: arrays,
strings, disks, command history, graphics, sound; disk library, video modes, sound generator
(frequency, envelope, noise), the game with an automatic player, the monitor disassembler
(every 6809 opcode and every indexed postbyte assembled back), the demo (50 frames per
second, music, cleanup on exit), the spreadsheet (formulas, functions, copying with
reference shifting, saving and loading), the settings memory, the network (several Machines
over real UDP, duplicate station numbers, the BASIC chat), the disk library in flash memory
(as on the Pico: creating, deleting, batched writes, a torn directory write, BASIC saving to
it and loading after a power cycle), the PS/M operating system (built-in commands, .COM
programs, files spanning several directory entries, random access, two drives, the PC-side
file system, BASIC saving to files, STAT, PIP and FORMAT on the disk library, a disk server with two
clients over UDP), the BAZA database (expressions and BCD arithmetic, CREATE/APPEND/LIST/
REPLACE/LOCATE/PACK, .DBF files checked on the PC side and PC-made files read, a file of
several extents, compacting the string heap), the Pascal compiler (programs run under PS/M:
arithmetic, recursion and nested procedures, records, pointers and the heap, sets, strings,
keyboard input, runtime and compile errors, the example programs, text, typed and untyped
files, the clock, the dbf.inc module with BAZA reading its files, the LOG logbook, FT-817 CAT on a simulated
radio), the Pico's built-in PS/M and BAZA disks
(`B PSM` / `B BAZA` from the monitor, refreshing system and files after a firmware update
while keeping user files), and breaking a program with Ctrl+B,
continuing it and scrolling with the arrow keys in the monitor.

NES tests (`maszyna-nes`, `maszyna-core`): the NES card (vblank and NMI timing, time
windows, idle loops, pads, OAM DMA), random 6502 programs translated to 6809 and compared
with the reference emulator (`MASZYNA_NES_RANDOM=N` for more), real games from `gry-nes/`
(if downloaded) and nestest (`MASZYNA_NES_TESTS=dir`).

Atari tests (`maszyna-atari`, `maszyna-core` with the `atari` feature): frame and VBI timing,
display lists, POKEY, the 6502 assembler and decimal mode, `.car` files, the Machine's Atari
system without a cartridge, and the test cartridge (movement, BCD score, DLI bars, sound,
collisions).

Checking that the core builds for a microcontroller (Cortex-M0+, as in the RP2040):

```bash
rustup target add thumbv6m-none-eabi
```

```bash
cargo build -p maszyna-core --target thumbv6m-none-eabi
```

### License

MIT – see [LICENSE](LICENSE).

---

## Polski

Prototyp wirtualnego komputera 8-bitowego z procesorem zgodnym z **Motorola 6809**,
napisany w Ruście. Rdzeń jest `no_std` (bez alokacji), więc ten sam kod działa
na PC (Ubuntu) i na mikrokontrolerach (RP2040/RP2350, ESP32 …).

* **CPU 6809**: pełna udokumentowana lista rozkazów (strony 0/2/3), wszystkie tryby
  adresowania, przerwania NMI/FIRQ/IRQ, SWI1-3, CWAI, SYNC, liczenie cykli
* **Pamięć z bankami**: MMU z 4 oknami po 16 KB, od 64 KB do 4 MB RAM (domyślnie 512 KB)
* **Terminal znakowy ASCII**: port w stylu ACIA, z opcjonalnym przerwaniem przy odbiorze
* **Dyski**: 4 napędy, obrazy z sektorami 512 B, transfer PIO lub DMA; biblioteka dysków
  (tworzenie, podłączanie, usuwanie, etykiety, lista) dostępna z hosta i z wnętrza Maszyny
* **Zegar 50 Hz** generujący przerwania IRQ i **zegar czasu rzeczywistego** (data i godzina)
* **Karta graficzna**: tekst 40×25 w 16 kolorach, grafika 320×200 w 4 kolorach i 160×200
  w 16 kolorach; obraz w stronie RAM, na PC w osobnym oknie (`--video`)
* **Dźwięk** zgodny z AY-3-8912: 3 kanały, szum, obwiednia; na PC przez systemowy
  odtwarzacz (`--sound`) lub do pliku WAV (`--wav`)
* **Monitor w ROM** (8 KB): zrzut i edycja pamięci, deasembler 6809, przewijanie strzałkami,
  przerwanie dowolnego programu Ctrl+B i jego wznowienie (`C`), MMU, odczyt i zapis sektorów,
  start z dysku, pułapka SWI z podglądem rejestrów, tablica wywołań API dla programów
* **Sieć Maszyn** wzorowana na Econecie z BBC Micro: numery stacji w nieulotnej pamięci
  ustawień, pakiety UDP w sieci domowej, polecenia BASIC-a i program do czatu
  ([docs/SIEC.md](docs/SIEC.md))
* **Gry NES przetłumaczone na 6809**: `nes2m translate` zamienia kod binarny gry NES
  (mapper 0) na dysk startowy Maszyny z kodem 6809; opcjonalna karta NES (układ obrazu jak
  2C02, dźwięku jak 2A03, pady) zastępuje sprzęt; `nes2m compare` i `nes2m side`
  sprawdzają klatka po klatce, że wynik jest identyczny jak na NES-ie ([docs/NES.md](docs/NES.md))
* **Assembler 6809** (`maszyna asm`), którym budowany jest ROM i programy
* **MASZYNA BASIC**: interpreter BASIC-a ze zmiennymi tekstowymi, tablicami (`DIM`),
  grafiką (`SCREEN`, `PLOT`, `LINE`…), dźwiękiem (`SOUND`, `ENVELOPE`), zapisem programów
  i zarządzaniem dyskami
  (opis w [docs/BASIC.md](docs/BASIC.md))

| tryb tekstowy | 320×200, 4 kolory | 160×200, 16 kolorów |
|---|---|---|
| ![tryb 1](docs/img/tryb1.png) | ![tryb 2](docs/img/tryb2.png) | ![tryb 3](docs/img/tryb3.png) |

### BASIC

```bash
./target/release/maszyna disk create basic --boot sw/basic.asm --label "MASZYNA BASIC"
```
```bash
./target/release/maszyna run --disk basic --video
```

Opcja `--video` otwiera okno z obrazem karty graficznej; bez niej Maszyna działa w samym terminalu.
W monitorze wpisz `B`:

```text
MASZYNA BASIC v0.2
17044 bajtow wolnych
OK
10 DIM N$(2): N$(1)="Ala": N$(2)="Ola"
20 FOR I=1 TO 2: PRINT I;". ";N$(I);" (";LEN(N$(I));" znaki)": NEXT I
RUN
1. Ala (3 znaki)
2. Ola (3 znaki)
OK
MKDISK "gry", 512, "Moje gry"
OK
MOUNT "gry", 1
OK
DRIVES
0: BASIC          1024 KB        MASZYNA BASIC
1: GRY            512 KB         Moje gry
2: (pusty)
3: (pusty)
OK
```

### Gra CEGIEŁKI

Gra napisana w asemblerze 6809: paletką odbija się piłkę, żeby rozbić wszystkie cegły.
Są 4 wzory poziomów, 3 życia, punkty zależne od rzędu cegły i rekord.

```bash
./target/release/maszyna disk create cegielki --boot sw/cegielki.asm --label "Gra CEGIELKI"
```
```bash
./target/release/maszyna run --disk cegielki --video --sound
```

W terminalu wpisz `B`, potem kliknij okno. Sterowanie: strzałki ← → (lub A, D),
spacja wyrzuca piłkę, Q kończy grę. Gra ma efekty dźwiękowe: odbicia, rozbite cegły
(wyżej – wyższy ton), utrata piłki, nowy poziom.

![CEGIEŁKI](docs/img/cegielki.png)

### Demo

Pokaz możliwości Maszyny w asemblerze 6809 (`sw/demo.asm`): gwiazdy w trzech warstwach,
paski falujące po sinusoidzie, tęczowy przewijany napis i wskaźniki głośności, a do tego
muzyka: „Nocny lot”, własny utwór w klimacie elektroniki lat 80. (arpeggio z akordów,
melodia z narastaniem i vibrato, pulsujący bas), grany w przerwaniu zegara 50 Hz.
Ramka rozbłyskuje na początku każdego taktu. Całość mieści się w 40 000 cykli na klatkę,
więc chodzi płynnie w 50 klatkach na sekundę.

```bash
./target/release/maszyna disk create demo --boot sw/demo.asm --label "DEMO 6809"
```
```bash
./target/release/maszyna run --disk demo --video --sound
```

W terminalu wpisz `B`; `Q` kończy demo.

![Demo](docs/img/demo.png)

### Arkusz kalkulacyjny ARKUSZ 6809

Własny arkusz kalkulacyjny w asemblerze 6809 (`sw/arkusz.asm`), w duchu arkuszy z lat 80.:
siatka kolumn A-Z i wierszy 1-64, liczby z dwoma miejscami po przecinku (32-bitowe,
stałoprzecinkowe), teksty i formuły z automatycznym przeliczaniem.

```bash
./target/release/maszyna disk create arkusz --boot sw/arkusz.asm --label "ARKUSZ 6809"
```
```bash
./target/release/maszyna run --disk arkusz --video
```

| wpis | przykład |
|---|---|
| liczba | `1500`, `-3,5`, `1200.75` (przecinek lub kropka) |
| tekst | `Czynsz`; `"` na początku wymusza tekst: `"123` |
| formuła | `=B2+C2`, `=(A1+A2)*3`, `=$A$1*B3` (`$` = odwołanie bezwzględne) |
| funkcje | `=SUMA(B2:B6)`, `=SREDNIA(…)`, `=MIN(…)`, `=MAX(…)`, `=ILE(…)` |

Strzałki przesuwają kursor, pisanie zaczyna nowy wpis, Enter poprawia komórkę, a strzałka
zatwierdza wpis i przechodzi dalej. Klawisz `/` otwiera polecenia: **Z** zapisz (slot 0-9
na dysku), **W** wczytaj, **K** kopiuj komórkę na zakres (odwołania w formułach się
przesuwają, części z `$` zostają), **U** usuń, **S** szerokość kolumny, **I** idź do
komórki, **N** nowy arkusz, **X** koniec. Błąd w formule pokazuje się jako `#BLAD`.

![ARKUSZ 6809](docs/img/arkusz.png)

### Gry NES

`nes2m translate` tłumaczy kod binarny gry NES (plik iNES, mapper 0) na kod 6809
Maszyny – z binarnego na binarny, bez źródeł gry. Gry testowe mają wolne licencje
(Thwaite i Concentration Room – GPL-3.0, robotfindskitten i openNES Snake – zlib);
pobiera je `tools/pobierz-gry-nes.sh`.

```bash
./tools/pobierz-gry-nes.sh
./target/release/nes2m translate gry-nes/thwaite.nes --name thwaite
./target/release/maszyna run --disk thwaite --video --sound
```

Wpisz `B`; pad: strzałki, X = A, Z = B, Enter = Start, Shift/Tab = Select. Porównanie
z NES-em (każda klatka, cały stan 6502 przy każdym NMI, każdy dostęp do rejestrów):

```bash
./target/release/nes2m compare gry-nes/thwaite.nes --frames 3000 --input 200:08,210:00,300:08,310:00
./target/release/nes2m side gry-nes/thwaite.nes
```

![NES i Maszyna obok siebie](docs/img/nes_side.png)

Szczegóły, wyniki i ograniczenia: [docs/NES.md](docs/NES.md).

### Sieć i czat

Maszyny w jednej sieci domowej (albo kilka na jednym komputerze) rozmawiają ze sobą jak
BBC Micro w Econecie. Każda dostaje numer stacji i wspólną nazwę sieci, a potem można
uruchomić czat `sw/czat.bas` (polecenia BASIC-a: `STATION`, `STATIONS`, `NETOPEN`,
`NETSEND`, `NET$`):

```bash
maszyna run --disk basic --nvram stacja1.nvram --station 1 --net DOM
maszyna run --disk basic --nvram stacja2.nvram --station 2 --net DOM
```

Szczegóły: [docs/SIEC.md](docs/SIEC.md).

### System operacyjny PS/M

Prosty system dyskowy na wzór CP/M 2.2: znak zachęty `A>`, pliki o nazwach 8.3 na dyskach
A:-D:, polecenia `DIR`, `TYPE`, `ERA`, `REN`, `SAVE`, programy `.COM` ładowane od `$1000`
i wywołania systemowe o numerach z CP/M. Programy: `STAT` (wolne miejsce, atrybuty plików,
biblioteka dysków), `PIP` (kopiowanie), `FORMAT` (nowe dyski startowe) i `BASIC` zapisujący
programy do plików. Dyski sieciowe: `SERWER.COM` na stacji 254 udostępnia dyski ze swojej
biblioteki, a `NET E: 254 DANE` podłącza jeden z nich jako napęd E: lub F: innej Maszyny
(wielu czyta, jeden pisze). `BAZA` to baza danych wzorowana na dBASE IV, trzymająca dane
w prawdziwych plikach `.DBF`. Programy można też pisać w Pascalu: `maszyna pascal` kompiluje
dialekt wzorowany na Turbo Pascalu do `.COM`. Pliki między PC a dyskami PS/M przenosi `maszyna fs`:

```bash
maszyna fs format psm                    # dysk startowy z PS/M
maszyna fs put psm sw/psm/stat.asm sw/psm/pip.asm sw/psm/format.asm sw/basic.asm
maszyna fs put psm sw/psm/serwer.asm sw/psm/net.asm sw/baza/baza.asm
maszyna fs put psm sw/pascal/hanoi.pas   # Pascal, kompilowany do HANOI.COM
maszyna run --disk psm                   # w monitorze: B
```

Szczegóły: [docs/SYSTEM.md](docs/SYSTEM.md), baza danych: [docs/BAZA.md](docs/BAZA.md),
Pascal: [docs/PASCAL.md](docs/PASCAL.md). W Pascalu napisany jest `LOG` – dziennik łączności
krótkofalarskich na plikach `.DBF` z eksportem ADIF i sterowaniem radiem FT-817 przez CAT
([docs/LOG.md](docs/LOG.md)).

### Raspberry Pi Pico

W katalogu [`pico/`](pico/README.md) jest firmware dla Raspberry Pi Pico (RP2040):
Maszyna działa na płytce, terminalem jest port szeregowy USB lub UART, a we flashu są BASIC
i biblioteka dysków (tworzenie dysków i zapis programów, trwały po wyłączeniu zasilania).
Wbudowane dyski zawierają też system PS/M z programami i bazę danych BAZA (`B PSM`, `B BAZA`
w monitorze).

### ESP32 (FabGL VGA32)

W katalogu [`esp32/`](esp32/README.md) jest eksperymentalny firmware dla płytki FabGL / TTGO
VGA32: Maszyna z obrazem VGA (terminal 80×25 i grafika Maszyny), klawiaturą PS/2, dźwiękiem
przez DAC płytki i tą samą biblioteką dysków we flashu co na Pico.

### Szybki start (Ubuntu)

```bash
curl --proto '=https' -sSf https://sh.rustup.rs | sh     # jeśli brak Rusta (wymagany >= 1.87)
cargo build --release
```

```bash
./target/release/maszyna mkdisk dysk.img --boot sw/banktest.asm
```

```bash
./target/release/maszyna run --disk dysk.img
```

Przykładowa sesja:

```text
MASZYNA 6809  monitor v0.1
RAM: 512 KB
Dysk: $000800 sektorow
> B
Start od $1000
Test bankow pamieci (okno $8000):
...............................
OK, sprawne: 512 KB RAM
> D F000 20
F000: 7E F0 61 7E F2 E3 7E F2 D4 7E F2 FE 7E F3 19 7E  ~.a~..~..~..~..~
> Q
```

`Ctrl+]` kończy emulator w dowolnym momencie. `Ctrl+B` przerywa działający program i pokazuje,
gdzie stanął (`C` go wznawia). Polecenie `H` wyświetla pomoc monitora.

Deasembler (`U adres [ile]`) pokazuje rozkazy od podanego adresu; `U` bez adresu wyświetla dalszy ciąg:

```text
> U 1618 4
1618  34 16             PSHS  A,B,X
161A  34 02             PSHS  A
161C  86 50             LDA   #$50
161E  3D                MUL
```

#### Polecenia `maszyna`

| polecenie | opis |
|---|---|
| `maszyna run [--disk P] [--ram KB] [--mhz N] [--rom P] [--trace]` | uruchom Maszynę; `--mhz 0` = maksymalna prędkość |
| `maszyna run --video [--scale N]` | jak wyżej, z oknem obrazu (można w nim też pisać); `--png PLIK` zapisuje ostatnią klatkę |
| `maszyna run --sound [--wav PLIK]` | z dźwiękiem (wymaga `pacat`, `pw-cat` lub `aplay`); `--wav` nagrywa dźwięk do pliku |
| `maszyna run --disk psm --aux PORT` | podłącz port szeregowy AUX Maszyny: port komputera (`/dev/ttyUSB0`, Bluetooth `/dev/rfcomm0`, `COM5`), `tcp:HOST:PORT` albo `ft817` (symulator radia); z niego korzysta CAT w LOG |
| `maszyna run --station N --net NAZWA [--nvram PLIK]` | zapisz numer stacji i nazwę sieci w pamięci ustawień (pamiętane po restarcie); `--net-port`, `--net-bcast` – port UDP i adres rozgłoszeń |
| `maszyna asm plik.asm [-o plik.bin] [-l listing.txt]` | asembluj program |
| `maszyna mkdisk dysk.img [--size KB] [--label T] [--boot prog.asm] [--force]` | utwórz (startowy) obraz dysku w dowolnym miejscu |
| `nes2m translate GRA.nes [-o PLIK.img \| --name NAZWA] [--listing PLIK.asm] [--trace N]` | przetłumacz grę NES (mapper 0) na dysk startowy 6809 |
| `nes2m compare GRA.nes [--frames N] [--input SKRYPT\|@PLIK] [--png KATALOG]` | uruchom wzorcowy NES i przetłumaczoną grę, porównaj klatki, stan przy NMI, dostępy do rejestrów |
| `nes2m side GRA.nes [--scale N] [--frames N] [--png PLIK]` | okno: NES i Maszyna obok siebie, ten sam pad |
| `maszyna disk list` | lista dysków w bibliotece (`./dyski` lub `$MASZYNA_DYSKI`) |
| `maszyna disk create NAZWA [--size KB] [--label T] [--boot prog.asm]` | utwórz dysk w bibliotece |
| `maszyna disk delete NAZWA` / `maszyna disk label NAZWA TEKST` | usuń dysk / zmień etykietę |

`run --disk` przyjmuje nazwę z biblioteki lub ścieżkę do obrazu; `--mount N=NAZWA` podłącza
dysk do napędu N (1-3).

Wejście można też podać potokiem, np. `printf 'B\nQ\n' | maszyna run --disk dysk.img --mhz 0`.

#### Programy przykładowe (`sw/`)

| plik | co pokazuje |
|---|---|
| `basic.asm` | interpreter MASZYNA BASIC |
| `zgadnij.bas` | gra w BASIC-u „zgadnij liczbę” |
| `grafika.bas` | demonstracja trybów graficznych |
| `gama.bas` | gama c-dur na generatorze dźwięku |
| `czat.bas` | czat między Maszynami przez sieć |
| `demo.asm` | demo: gwiazdy, paski, przewijany napis i utwór „Nocny lot” w przerwaniu (asembler) |
| `cegielki.asm` | gra CEGIEŁKI: paletka, piłka i cegły (asembler, tryb 160×200) |
| `arkusz.asm` | arkusz kalkulacyjny ARKUSZ 6809 (asembler, tryb tekstowy) |
| `hello.asm` | wywołania API monitora |
| `litera.asm` | najmniejszy program: wypisuje „A” |
| `banktest.asm` | przełączanie banków: zapisuje i weryfikuje każdą stronę 16 KB |
| `timer.asm` | przerwania IRQ zegara 50 Hz, rozkaz `SYNC` |
| `rom.inc` | adresy API monitora i rejestrów I/O do dołączania (`INCLUDE`) |

### Struktura

```text
crates/maszyna-core   no_std: CPU, MMU/magistrala, urządzenia, Machine
crates/maszyna-asm    assembler 6809 (biblioteka)
crates/maszyna-host   program `maszyna` dla Linuksa: terminal, dysk w pliku, CLI
crates/maszyna-pascal kompilator Pascala (Pascal → asembler 6809 → .COM dla PS/M)
crates/maszyna-nes    NES: tłumacz 6502 → 6809, wzorcowy emulator NES, porównania
crates/nes2m          program `nes2m`: gra NES → dysk startowy Maszyny, porównania z NES
tools/                pobieranie gier NES, porównanie z TetaNES
rom/monitor.asm       źródło ROM (asemblowane automatycznie przy `cargo build`)
sw/                   programy przykładowe (sw/psm: system PS/M i programy .COM, sw/baza: baza danych, sw/pascal: Pascal)
docs/MAPA_PAMIECI.md  mapa pamięci: strony RAM, okna MMU, ROM, rejestry I/O, programy, dysk
docs/ARCHITEKTURA.md  działanie urządzeń, API ROM, przenoszenie na MCU
docs/BASIC.md         opis języka MASZYNA BASIC
docs/BAZA.md          BAZA – baza danych dla PS/M na wzór dBASE (pliki .DBF)
docs/PASCAL.md        kompilator Pascala: język, procedury wbudowane, pliki, jak działa
docs/LOG.md           LOG – dziennik łączności krótkofalarskich w Pascalu
docs/SIEC.md          sieć Maszyn (wzorowana na Econecie): projekt i stan prac
docs/SYSTEM.md        system operacyjny PS/M (na wzór CP/M): polecenia, wywołania BDOS, format dysku
docs/NES.md           gry NES: tłumacz, karta NES, sprawdzanie zgodności
docs/en/              angielskie wersje dokumentów
```

### Testy

```bash
cargo test
```

86 testów: rozkazy CPU (flagi, DAA, MUL, tryby indeksowe, stos, przerwania, NMI, liczba cykli,
sito Eratostenesa), kodowanie w assemblerze oraz testy całej Maszyny (monitor, start z dysku,
banki 256/512 KB, zapis i odczyt dysku, przerwania zegara, kalendarz zegara czasu rzeczywistego, BASIC: tablice, teksty, dyski,
historia poleceń, grafika, dźwięk; biblioteka dysków, tryby karty graficznej, generator
dźwięku (częstotliwość, obwiednia, szum), gra z automatycznym graczem, deasembler monitora
(każdy kod 6809 i każdy bajt trybu indeksowego złożony z powrotem assemblerem), demo
(50 klatek na sekundę, muzyka, sprzątanie po wyjściu), arkusz (formuły, funkcje, kopiowanie
z przesuwaniem odwołań, zapis i wczytanie), pamięć ustawień, sieć (kilka Maszyn przez prawdziwe
UDP, powtórzony numer stacji, czat w BASIC-u), biblioteka dysków w pamięci flash (jak na Pico:
tworzenie, usuwanie, grupowanie zapisów, przerwany zapis katalogu, BASIC zapisujący program
i wczytujący go po wyłączeniu zasilania), system PS/M (polecenia wbudowane, programy .COM,
pliki wieloczęściowe, dostęp swobodny, dwa dyski, system plików po stronie PC, BASIC
zapisujący do plików, STAT, PIP i FORMAT na bibliotece dysków, serwer dysków z dwoma
klientami przez UDP), baza danych BAZA (wyrażenia i arytmetyka BCD, CREATE/APPEND/LIST/
REPLACE/LOCATE/PACK, pliki .DBF sprawdzane po stronie PC i pliki z PC czytane przez BAZA,
plik wieloczęściowy, upakowanie sterty napisów), kompilator Pascala (programy uruchamiane
w PS/M: arytmetyka, rekurencja i procedury zagnieżdżone, rekordy, wskaźniki i sterta, zbiory,
napisy, czytanie z klawiatury, błędy wykonania i kompilacji, programy przykładowe, pliki
tekstowe, typowane i bez typu, zegar, moduł dbf.inc z plikami czytanymi przez BAZA, dziennik LOG, CAT FT-817 na symulatorze radia), wbudowane dyski PS/M i BAZA z Pico
(`B PSM` / `B BAZA` w monitorze, odświeżanie systemu i plików po aktualizacji firmware
z zachowaniem plików użytkownika) oraz przerwanie programu Ctrl+B, wznowienie
i przewijanie strzałkami w monitorze.

Testy NES (`maszyna-nes`, `maszyna-core`): karta NES (czas VBlank i NMI, okna czasu, pętle
czekania, pady, DMA do OAM), losowe programy 6502 tłumaczone na 6809 i porównywane
z emulatorem wzorcowym (`MASZYNA_NES_RANDOM=N` – więcej programów), prawdziwe gry z `gry-nes/`
(jeśli pobrane) i nestest (`MASZYNA_NES_TESTS=katalog`).

Sprawdzenie, czy rdzeń kompiluje się na mikrokontroler (Cortex-M0+, jak w RP2040):

```bash
rustup target add thumbv6m-none-eabi
```

```bash
cargo build -p maszyna-core --target thumbv6m-none-eabi
```

### Licencja

MIT – patrz [LICENSE](LICENSE).
