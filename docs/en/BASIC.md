# MASZYNA BASIC

*English translation of [BASIC.md](../BASIC.md). The interpreter's own messages are in
Polish; they are quoted here unchanged, with their meaning explained.*

A BASIC interpreter for Maszyna 6809, written in assembler (`sw/basic.asm`, about 5 KB of
code). Numbers are 16-bit signed integers (-32768 to 32767). There are also string
variables, arrays, graphics, sound and commands for managing disks.

## Starting

The easiest way is through the disk library (the `dyski/` directory, see
[ARCHITECTURE.md](ARCHITECTURE.md#disk-library)):

```bash
./target/release/maszyna disk create basic --boot sw/basic.asm --label "MASZYNA BASIC"
```
```bash
./target/release/maszyna run --disk basic
```

Type `B` in the monitor. BASIC answers with `OK`.
`BYE` returns to the monitor, `Ctrl+C` stops a running program or listing,
and `Ctrl+]` closes the whole emulator.

## Working with a program

A line that starts with a number (1-32767) is stored in the program. A line with the same
number replaces the old one, and a number on its own deletes the line. A line without a
number is executed immediately. Several statements can be put on one line, separated by `:`.
Lower-case letters outside quotes are converted to upper case.

Line editing:

| key | action |
|---|---|
| Backspace | deletes the last character |
| up arrow | inserts the previous command; further presses go further back (last 8 commands) |
| down arrow | clears the line |

The history covers commands and program lines typed at the prompt, but not answers to
`INPUT` (the up arrow does nothing there). Repeated identical commands are stored once.
Changing the program clears variables and arrays, because arrays live in memory right
after the program.

| command | action |
|---|---|
| `RUN` | run the program (clears variables) |
| `LIST` / `LIST n` / `LIST n,` / `LIST n,m` | whole program / line n / from n / from n to m |
| `NEW` | delete the program |
| `SAVE n` / `LOAD n` | save or load the program in slot n (0-9) on the disk in the drive selected with `DRIVE` (`LOAD` ends the line); under PS/M: `SAVE "name"` / `LOAD "name"` – a file (see [Under PS/M](#under-psm)) |
| `BYE` | return to the monitor (under PS/M – to `A>`) |

## Statements

| statement | example |
|---|---|
| `PRINT` or `?` | `PRINT "X=";X, A$` (`;` no gap, `,` next 8-character column, `;` at the end = no new line) |
| `LET` (optional) | `LET A=5`, `B$="text"`, `T(3)=7`, `N$(I)=A$` |
| `IF … THEN` | `IF A>B THEN PRINT "more"`, `IF A$="T" THEN 100` |
| `GOTO n` / `GOSUB n` / `RETURN` | the line number may be an expression |
| `FOR … TO … [STEP …]` / `NEXT [v]` | `FOR I=10 TO 1 STEP -1` |
| `INPUT` | `INPUT "How many";N`, `INPUT "Name";N$`, `INPUT A,B` |
| `DIM` | `DIM T(100), N$(20)` creates arrays (indices from 0 to the given number); `DIM A$` or `DIM X` without brackets only declares an ordinary variable |
| `REM` | comment to the end of the line |
| `END` / `STOP` | end of the program |
| `POKE addr,value` | write a byte to memory |
| `BANK n` | maps RAM page n (16 KB) into the `$8000-$BFFF` window |
| `CLS` | clears the terminal screen (ANSI) and the image in the current mode |

## Variables

| kind | names | notes |
|---|---|---|
| numbers | `A`-`Z` | 16-bit signed |
| strings | `A$`-`Z$` | up to 80 characters; longer ones are truncated |
| numeric arrays | `A()`-`Z()` | `DIM A(n)`: n+1 elements, up to 16000 |
| string arrays | `A$()`-`Z$()` | `DIM A$(n)`: each element up to 80 characters, up to 400 elements |

`A`, `A$`, `A()` and `A$()` are four different variables. An array used without `DIM`
automatically gets indices 0-10. `DIM` of an existing array is an error.
`INPUT` into a string variable stores the whole typed line, keeping letter case.

## Expressions

* **Numbers:** decimal `123` or hexadecimal `$FF00`.
* **Numeric operators**, from highest precedence:
  1. unary `-`, `( )`
  2. `*`, `/`, `MOD`
  3. `+`, `-`
  4. `=`, `<>`, `<`, `>`, `<=`, `>=` (true = 1, false = 0)
  5. `AND`, `OR` (bitwise)
* **Strings:** `"constants"`, `+` joins strings, and comparisons (`=`, `<>`, `<`, `>`, `<=`, `>=`)
  work alphabetically by ASCII code, e.g. `IF A$<"M" AND B$<>"" THEN …`.

### Functions

| function | result |
|---|---|
| `RND(n)` | random number from 1 to n (`RND(0)`: from 0 to 32767) |
| `ABS(n)` | absolute value |
| `PEEK(addr)` | byte from memory |
| `USR(addr)` | calls a machine-code routine (`JSR`), returns register D |
| `FRE(0)` | free memory for arrays (bytes) |
| `LEN(s$)` | string length |
| `ASC(s$)` | code of the first character (0 for an empty string) |
| `VAL(s$)` | number written in the string (0 if it is not a number) |
| `CHR$(n)` | character with code n |
| `STR$(n)` | number as a string |
| `LEFT$(s$,n)` / `RIGHT$(s$,n)` | first / last n characters |
| `MID$(s$,p[,n])` | n characters from position p (counting from 1); without n – to the end |
| `INKEY$` | the key pressed, or `""` if none (does not wait) |
| `NET$` | the oldest network message, or `""` (does not wait); see [Network](#network) |
| `NET(n)` | network state, see [Network](#network) |

## Disks

The machine has 4 drives (0-3). Disks live in the library, a directory on the host
computer, and BASIC can manage them. Disk names have 1-15 characters `A-Z 0-9 _ -`
(case-insensitive). A label is any description of up to 31 characters, stored on the disk itself.

| command | action |
|---|---|
| `DISKS` | list disks in the library: name, size, `[n]` = mounted in drive n, label |
| `DRIVES` | contents of drives 0-3 |
| `MKDISK name$, kb [, label$]` | create a disk (1-32767 KB) |
| `RMDISK name$` | delete a disk (it must not be mounted) |
| `MOUNT name$, n` | mount a disk in drive n |
| `UNMOUNT n` | unmount the disk from drive n |
| `LABEL n, label$` | change the label of the disk in drive n |
| `DRIVE n` | drive used by `SAVE` and `LOAD` (0 after start) |

Example (`(pusty)` means "(empty)"):

```basic
MKDISK "games", 512, "My games"
MOUNT "games", 1
DRIVE 1
SAVE 0
DRIVES
0: BASIC          1024 KB        MASZYNA BASIC
1: GAMES          512 KB         My games
2: (pusty)
3: (pusty)
```

Names and labels may be string expressions, e.g. `MOUNT N$, D`.

`SAVE n` stores the program in slot n: sectors 128+64·n to 191+64·n of the selected drive.
The header sector contains `"BP"` and the program length. A 1 MB disk holds all
10 slots; a smaller one only those that do not go past its end.

### Under PS/M

BASIC stored on a PS/M disk as `BASIC.COM` (`maszyna fs put DISK sw/basic.asm`) and started from
the `A>` prompt detects the system and keeps programs in files:

| command | effect |
|---|---|
| `SAVE "name"` | saves the program to `NAME.BAS` on the current drive (an old file is replaced) |
| `LOAD "name"` | loads a program from a file |
| `FILES` / `FILES "pattern"` | lists files, e.g. `FILES "*.BAS"`, `FILES "B:*.*"` (system files hidden) |
| `KILL "name"` | deletes a file (`*` and `?` allowed) |
| `BYE` | back to `A>` |

A name may include a drive and a type: `SAVE "B:GAME"`, `LOAD "DEMO.TXT"`; without a type –
`.BAS`. The file has a header record (`"BP"` and the program length) followed by the program
text. After `MOUNT`, `UNMOUNT` and `LABEL` the system reads directories again. Outside PS/M,
`FILES` and `KILL` report `?TYLKO POD PS/M` (only under PS/M). Other errors: `?ZLA NAZWA PLIKU`
(bad file name), `?BRAK PLIKU` (no file), `?DYSK PELNY` (disk full).

## Graphics

The machine has a video card. The image is shown in a window opened with the `--video`
option (`maszyna run --disk basic --video`); you can also type commands in that window
as in the terminal.

| statement | action |
|---|---|
| `SCREEN n` | image mode (clears the screen): 0 off, 1 text 40×25 in 16 colours, 2 graphics 320×200 in 4 colours, 3 graphics 160×200 in 16 colours |
| `COLOR c [, b]` | drawing and text colour (0-15), optionally text background colour |
| `BORDER c` | colour of the border around the image |
| `PALETTE i, c` | in mode 2: colour number i (0-3) is shown as colour c (0-15); after start 0, 11, 13, 15 |
| `PLOT x, y [, c]` | pixel (modes 2 and 3); without c – the `COLOR` colour |
| `LINE x1, y1, x2, y2 [, c]` | line segment (modes 2 and 3) |
| `LOCATE column, row` | text position on screen (mode 1) |
| `VSYNC` | waits for the next image frame (50 per second), for smooth animation |

In mode 2 the colour of `PLOT`/`LINE` is a palette number 0-3, in mode 3 one of 16 colours.
Pixels outside the screen are skipped, so line segments may extend beyond the image.

In text mode (`SCREEN 1`) everything BASIC prints and everything you type appears on the
screen, with a blinking cursor and scrolling. In graphics modes text goes only to the terminal.

| colours 0-15 | |
|---|---|
| 0 black, 1 dark blue, 2 green, 3 teal | 4 red, 5 purple, 6 brown, 7 light grey |
| 8 dark grey, 9 blue, 10 light green, 11 light blue | 12 light red, 13 pink, 14 yellow, 15 white |

Example (`sw/grafika.bas`):

```basic
20 SCREEN 3:BORDER 1
30 FOR I=0 TO 159 STEP 2:LINE 80,100,I,0,1+I/2 MOD 15:NEXT
```

![Mode 3: 160×200, 16 colours](../img/tryb3.png)

## Sound

The machine has an AY-3-8912-compatible sound generator: 3 tone channels (0 = A, 1 = B,
2 = C), noise and a volume envelope. Sound is heard when started with the `--sound` option
(`maszyna run --disk basic --video --sound`); `--wav FILE` records it to a file.

| statement | action |
|---|---|
| `SOUND channel, period, volume` | tone on channel 0-2; frequency = 125000 / period Hz (period 1-4095, 0 turns the tone off); volume 0-15 or 16 = use envelope |
| `ENVELOPE shape, period` | volume envelope for channels with volume 16; shape 0-15 as in the AY, one cycle lasts period × 256 / 2 000 000 s |
| `PSG register, value` | direct write to a chip register (0-15), e.g. noise: `PSG 6,period` and mixer `PSG 7,…` |

When a program ends (`END`, error, Ctrl+C) BASIC silences all channels.

| note | period | | note | period |
|---|---|---|---|---|
| C4 (262 Hz) | 478 | | G4 (392 Hz) | 319 |
| D4 (294 Hz) | 426 | | A4 (440 Hz) | 284 |
| E4 (330 Hz) | 379 | | B4 (494 Hz) | 253 |
| F4 (349 Hz) | 358 | | C5 (523 Hz) | 239 |

The most common envelope shapes: 0 – single decay, 13 – rise and hold full volume,
8 – repeated decay (sawtooth), 14 – repeated rise and decay (triangle),
12 – repeated rise.

Example – a C major scale with decaying notes (`sw/gama.bas`):

```basic
10 DIM P(7):P(0)=478:P(1)=426:P(2)=379:P(3)=358
20 P(4)=319:P(5)=284:P(6)=253:P(7)=239
30 FOR N=0 TO 7:ENVELOPE 0,1500:SOUND 0,P(N),16
40 FOR T=1 TO 12:VSYNC:NEXT T:NEXT N
```

## Network

Machines on one home network talk to each other over UDP (design and protocol:
[NETWORK.md](NETWORK.md)). Every Machine needs a station number and a shared network name.

| statement | effect |
|---|---|
| `STATION n[,net$]` | saves the station number (1-254; 0 turns the network off) and the network name in the settings memory; kept after power-off |
| `STATIONS` | lists the stations present on the network; your own with an asterisk, e.g. `1 2* 254` |
| `NETOPEN p` | opens port p (1-255) for receiving messages |
| `NETCLOSE p` | closes port p |
| `NETSEND s,p,t$` | sends a string to port p of station s (255 = everyone) and waits for the acknowledgement (up to about 1 s) |

| function | result |
|---|---|
| `NET(0)` | own station number; 0 = network off |
| `NET(1)` | result of the last operation: 0 success, 1 station not responding, 2 port closed, 3 no such station on the network, 4 network off, 5 invalid arguments, 6 no message |
| `NET(2)` / `NET(3)` | source / port of the last message received with `NET$` |
| `NET(4)` | how many messages are waiting |
| `NET$` | the oldest message from the open ports (up to 80 characters), or `""` |

`NETSEND` does not stop the program on failure: check the result in `NET(1)`.
A message sent to everyone (station 255) is not acknowledged.
After `STATION` the network switches over within milliseconds, so `NET(0)` on the same
line may still show the previous number.

Example: receiving messages on port 5 (`pisze` = writes).

```basic
10 NETOPEN 5
20 M$=NET$:IF M$="" THEN 20
30 PRINT "Stacja";NET(2);"pisze: ";M$:GOTO 20
```

The `sw/czat.bas` program is a chat between Machines: messages from other stations appear
while you are typing your own (thanks to `INKEY$`). Running it on two Machines
(`jestes stacja` = you are station, `W sieci` = on the network, `Do kogo` = to whom,
`wszystkich` = everyone):

```text
STATION 1,"DOM"         (on the second Machine: STATION 2,"DOM")
(type in or load the czat.bas program)
RUN
CZAT - jestes stacja 1. W sieci: 1* 2
Do kogo (255 = do wszystkich)? 2
Pisz i naciskaj Enter. Pusta linia konczy czat.
Hi!
[2] Hello, station 2 here
```

## Memory and banks

| area | purpose |
|---|---|
| `$1000-…` | the interpreter and its data (including string variables) |
| after the interpreter, up to `$7FFF` | the program, followed by arrays (about 17 KB together) |
| `$8000-$BFFF` | window free for the program: `BANK n` maps any RAM page into it (BASIC also briefly maps the image page here while drawing) |

Through `BANK` and `PEEK`/`POKE` a BASIC program can reach all of the machine's memory:

```basic
10 FOR B=5 TO 31: BANK B: POKE $8000,B: NEXT B
20 FOR B=5 TO 31: BANK B: PRINT PEEK($8000);" ";: NEXT B
30 BANK 2
```

Pages 0 and 1 are used by BASIC itself, the program and arrays. Page 2 is the default
window contents, page 3 lies under the ROM and I/O, and page 4 is the image memory.
Pages 5 and up are therefore safe to use.

## Error messages

| message | meaning |
|---|---|
| `?BLAD SKLADNI` | syntax error |
| `?ZLY TRYB EKRANU` | wrong screen mode: `PLOT`/`LINE` outside a graphics mode, or `SCREEN` outside 0-3 |
| `?ZLY TYP` | type mismatch: a string where a number was expected, or the other way round |
| `?ZLY INDEKS` | array index out of range |
| `?TABLICA JUZ ISTNIEJE` | array already exists (repeated `DIM`) |
| `?ZA DLUGI TEKST` | string too long: result longer than 255 characters or no room for temporary strings |
| `?BRAK LINII`, `?RETURN BEZ GOSUB`, `?NEXT BEZ FOR` | no such line, RETURN without GOSUB, NEXT without FOR |
| `?ZBYT GLEBOKIE ZAGNIEZDZENIE` | nesting too deep: more than 16 `GOSUB` or 8 `FOR` |
| `?DZIELENIE PRZEZ ZERO`, `?BRAK PAMIECI` | division by zero, out of memory |
| `?NIE MA TAKIEGO DYSKU`, `?DYSK JUZ ISTNIEJE`, `?DYSK JEST PODLACZONY` | no such disk, disk already exists, disk is mounted |
| `?ZLA NAZWA LUB ROZMIAR`, `?NAPED PUSTY`, `?NAPED 0-3` | invalid name or size, drive empty, drive must be 0-3 |
| `?BRAK BIBLIOTEKI DYSKOW` | no disk library on this platform (e.g. a plain in-memory image) |
| `?BLAD DYSKU`, `?BRAK PROGRAMU`, `?SLOT 0-9`, `?SLOT POZA DYSKIEM` | `SAVE`/`LOAD`: disk error, no program, slot must be 0-9, slot beyond the end of the disk |
| `?SIEC WYLACZONA`, `?STACJA 0-254` | network off (`STATIONS` without a station number), invalid number in `STATION` |

Inside a program the message is followed by `W LINII n` ("in line n").

## Limitations

* No floating-point numbers.
* Arrays are one-dimensional.
* A line has at most 78 characters; the left/right arrows do not move the cursor (editing works from the end of the line).
* The program is stored as text (not tokenised), which keeps the interpreter simple at the cost of speed.
* Characters typed ahead at the moment of `BYE` (already taken by BASIC) do not reach the monitor.

## Example

`sw/zgadnij.bas` is a "guess the number" game. The easiest way is to paste it into a
running BASIC and type `RUN`, then save it to disk with `SAVE 0`.
