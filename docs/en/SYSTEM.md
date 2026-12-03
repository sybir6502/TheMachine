# PS/M – the Machine's operating system

*English translation of [SYSTEM.md](../SYSTEM.md).*

PS/M ("Program Sterujący dla Mikrokomputerów", the Polish expansion of "Control Program for
Microcomputers") is a simple disk operating system modelled on CP/M 2.2: the `A>` prompt,
8.3 file names on drives A:-D:, `.COM` programs and system calls with the same numbers as in
CP/M. Network drives from a sector server (Machine no. 254) will come later.

Progress:

| stage | scope | status |
|---|---|---|
| 1 | disk format, BIOS, BDOS, CCP (`DIR`, `TYPE`, `ERA`, `REN`, `SAVE`, `BYE`), `.COM` programs, `maszyna fs` on the PC | **done** |
| 2 | programs: `STAT` (free space, disk library), `PIP` (copying), `FORMAT`, `BASIC.COM` saving to files | **done** |
| 3 | network: `SERWER.COM` (sector server), network drives E:-H:, the `NET` command | planned |
| 4 | Pico: a system disk in the flash disk library | planned |

## 1. Quick start (PC)

```bash
maszyna fs format psm                        # new PSM disk (1024 KB) with the system
maszyna fs put psm sw/psm/stat.asm sw/psm/pip.asm sw/psm/format.asm sw/basic.asm
maszyna run --disk psm                       # in the monitor: B
```

`fs put` assembles `.asm` files to `NAME.COM` (here: `STAT.COM`, `PIP.COM`, `FORMAT.COM`,
`BASIC.COM`). Sample programs: `sw/psm/hello.asm` and `sw/psm/dump.asm`.

```text
> B
Start od $C000

PS/M 1.0 dla Maszyny 6809, programy: 44 KB
A>DIR
A: STAT     COM : PIP      COM : FORMAT   COM : BASIC    COM
A>FORMAT B: DANE 256
Utworzyc dysk DANE (256 KB) w napedzie B: (T/N)? T
Dysk B: sformatowany, na pliki: 236 KB
A>PIP B:=*.COM
```

(`Utworzyc dysk … (T/N)?` – create disk … (Y/N)?; `sformatowany, na pliki` – formatted,
space for files.)

`maszyna fs` moves files between the PC and a disk:

| command | effect |
|---|---|
| `maszyna fs format DISK [--size KB] [--label TEXT]` | creates (if needed) and formats the disk; writes the system |
| `maszyna fs sys DISK` | refreshes only the system on the disk (files stay) |
| `maszyna fs ls DISK` | list of files with sizes |
| `maszyna fs put DISK FILE... [--as NAME.TYP]` | copies files to the disk; an `.asm` file is assembled to `NAME.COM` |
| `maszyna fs get DISK NAME.TYP [-o FILE]` | copies a file from the disk |
| `maszyna fs rm DISK NAME.TYP` | deletes a file |

`DISK` is a name from the library (`./dyski`) or a path to an image. `--lib` works as with
`maszyna disk`.

## 2. Built-in commands (CCP)

| command | effect |
|---|---|
| `B:` | change the current drive (A:-D: = drives 0-3) |
| `DIR [d:][pattern]` | list files, e.g. `DIR *.COM`, `DIR B:` |
| `TYPE file` | show a text file (Ctrl+C or Esc stops) |
| `ERA pattern` | delete files (`ERA *.*` asks first) |
| `REN new=old` | rename |
| `SAVE n file` | save n 256-byte pages of memory from `$1000` |
| `BYE` | back to the monitor |
| `NAME [arguments]` | run `NAME.COM` from the current drive, or from A: if it is not there |

Patterns: `?` – any character, `*` – the rest of the name or type. An unknown command is
echoed with a question mark (`FOO?`), as in CP/M. Ctrl+C at the start of a line does a warm
start (back to `A>`, directories read again). Messages are in Polish (`Brak pliku` = no
file, `Zly argument` = bad argument, `Plik juz istnieje` = file exists, `Katalog pelny` =
directory full, `Brak miejsca na dysku` = disk full, `Za malo pamieci` = not enough memory).

### Utility programs

**STAT** – free space, files and the disk library:

| command | effect |
|---|---|
| `STAT` | free space on the drives in use: `A: wolne 418 KB z 496 KB` (free 418 KB of 496 KB) |
| `STAT d:` | free space on drive d: |
| `STAT [d:]pattern` | files: number of records, KB used, attributes (`R/O`, `R/W`, `(SYS)`) |
| `STAT pattern $R/O` | make files read-only (`$R/W` – writable again) |
| `STAT pattern $SYS` | make files system files, hidden from `DIR` (`$DIR` – normal) |
| `STAT DSK:` | disks in the library (name, size, drive, label) and the contents of the drives |
| `STAT d:=NAME` | mounts a library disk in drive B:-D: |
| `STAT d:=` | unmounts the disk in a drive |
| `STAT DEL:NAME` | deletes a disk from the library (asks first; the disk must not be mounted) |

`STAT` does not change drive A: (the system disk).

**PIP** – copying files: `PIP destination=source`.

| example | effect |
|---|---|
| `PIP B:=*.COM` | all `.COM` files from the current drive to B:, with the same names |
| `PIP B:=A:*.*` | the whole of drive A: to B: |
| `PIP KOPIA.TXT=TEKST.TXT` | a copy under another name |
| `PIP B:NOWY.BAS=C:STARY.BAS` | a copy between drives with a new name |

The source may contain `*` and `?`; the destination is a drive alone or a name (for one
file). PIP copies through a 40 KB buffer, so files of any size work; if the destination disk
fills up, the incomplete copy is deleted.

**FORMAT** – a new PS/M disk:

| command | effect |
|---|---|
| `FORMAT d:` | formats the disk in drive d: (the label stays); asks first |
| `FORMAT d: NAME [KB]` | creates a library disk (default 1024 KB, at most 4096), mounts it in d: and formats it |

The system is copied from memory, so every formatted disk is bootable. The answer to a
`(T/N)?` question (T = yes, N = no) is confirmed with Enter.

**BASIC** – `BASIC.COM` started from `A>` keeps programs in files: `SAVE "GAME"`,
`LOAD "GAME"` (file `GAME.BAS`), `FILES`, `KILL "GAME"`; `BYE` returns to `A>`
(see [BASIC.md](BASIC.md#under-psm)).

## 3. Memory

| addresses | contents |
|---|---|
| `$0000-$00FF` | base page: `$005C` FCB 1, `$006C` FCB 2, `$0080` arguments and default DMA buffer |
| `$0100-$07FF` | as in the monitor (vectors, variables, stack from `$0800` down) |
| `$1000-$BFFF` | **programs (TPA), 44 KB** – a `.COM` file is loaded at `$1000` |
| `$C000-$D7FF` | system code: CCP, BDOS, BIOS (about 3.6 KB of 6 KB used) |
| `$D800-$DFFF` | system data: block maps, sector buffer, variables |
| `$E000-$FFFF` | monitor ROM and I/O (the system uses the ROM API) |

MMU window 3 (`$C000`) must show page 3 – the system lives there. A warm start sets windows
1 and 2 back to pages 1 and 2. A program ends with `RTS` or function 0.

## 4. System calls (BDOS)

```asm
        INCLUDE "psm.inc"
        LDB #F_OPEN     ; function number in B (CP/M: register C)
        LDX #FCB        ; address in X (CP/M: DE), byte in A (CP/M: E)
        JSR BDOS        ; $C006; result in A (16 bits: in D); Y and U preserved
```

Fixed addresses: `$C000` cold start, `$C003` warm start (`WBOOT`), `$C006` `BDOS`.

| no. | name | input | result |
|---|---|---|---|
| 0 | warm start | – | (does not return) |
| 1 | key with echo | – | A = character |
| 2 | character to screen | A = character | – |
| 6 | direct I/O | A = `$FF` read without waiting (0 = none), `$FE` status, other – print | A |
| 9 | string | X = text ending with `$` | – |
| 10 | line from keyboard | X = buffer: [max][count][characters] | (no new line) |
| 11 | key waiting? | – | A = `$FF` yes, 0 no |
| 12 | version | – | A = `$10` (1.0) |
| 13 | reset disks | – | DMA = `$0080`, directories read again |
| 14 | select drive | A = 0-3 | – |
| 15 | open file | X = FCB | A = 0 found, `$FF` not found |
| 16 | close file | X = FCB | A = 0 / `$FF` |
| 17 | search first | X = FCB (pattern; `?` in byte 12 = all parts) | A = 0 and the directory entry (32 B) in DMA, `$FF` none |
| 18 | search next | – | as 17 |
| 19 | delete files | X = FCB (pattern) | A = 0 / `$FF` none |
| 20 | read record (sequential) | X = FCB | A = 0, 1 = end of file; 128 B to DMA |
| 21 | write record | X = FCB | A = 0, 1 = directory full, 2 = disk full |
| 22 | make file | X = FCB | A = 0, `$FF` directory full |
| 23 | rename | X = FCB, new name in bytes 17-27 | A = 0 / `$FF` |
| 24 | logged-in drives | – | D = bit mask |
| 25 | current drive | – | A = 0-3 |
| 26 | DMA address | X = address | – |
| 30 | attributes | X = FCB (bit 7 of bytes 9, 10) | A = 0 / `$FF` |
| 33 | read random | X = FCB, record number in bytes 33-35 | A = 0, 1 no data, 4 no such part, 6 out of range |
| 34 | write random | as 33 | A = 0, 2 disk full, 6 |
| 35 | file size | X = FCB | record number past the end in bytes 33-35 |
| 36 | current record number | X = FCB | bytes 33-35 |
| 46 | free space (as in CP/M 3) | A = drive 0-3 | D = free KB; in DMA: free records (3 B), number of blocks (2 B) |
| 152 | parse a file name (as in CP/M 3) | X = [text address][FCB address] | FCB filled in, D = address after the name |

Differences from CP/M: 16-bit numbers are stored high byte first (as on the 6809), including
the random record number (byte 33 = highest, 34-35 = number); functions 17/18 copy one entry
(32 B) to DMA, not a whole directory sector.

**FCB** (36 B, as in CP/M): 0 drive (0 = current, 1-4 = A-D), 1-8 name, 9-11 type (padded
with spaces), 12 part number (EX), 13 S1 (bit 7 – modified; set by the system), 14 S2,
15 records in this part (RC), 16-31 block numbers, 32 current record (CR), 33-35 random
record. A record is 128 bytes.

**Disk errors** are reported by the system: `Blad BDOS na B: ZLY SEKTOR` (BDOS error on B:
bad sector; also `BRAK DYSKU` – no disk, `NIE SFORMATOWANY` – not formatted,
`TYLKO DO ODCZYTU` – read-only), followed by a return to the prompt.

## 5. Disk format

512-byte sectors, **2 KB blocks** (4 sectors).

| sectors | contents |
|---|---|
| 0 | boot header (`M9`, load and start address `$C000`, number of system sectors), label `$10-$2F`, PS/M parameters from `$30` |
| 1-31 | the system (currently 8 sectors, about 3.6 KB; loaded by the monitor's `B` command) |
| 32- | blocks: block *n* = sectors 32+4*n* .. 35+4*n* |

Parameters in sector 0: `$30-$33` = `PSM1`, `$34-$35` = first block sector (32),
`$36-$37` = number of blocks, `$38` = number of directory blocks (2).

The **directory** occupies blocks 0-1: 128 entries of 32 bytes:

| bytes | contents |
|---|---|
| 0 | `$E5` – free entry; 0 – file |
| 1-11 | name and type (capitals, spaces); bit 7 of byte 9 = read-only, of byte 10 = system (hidden from `DIR`) |
| 12, 14 | part number: EX (0-31) + 32·S2 |
| 15 | number of 128-byte records in this part (0-128) |
| 16-31 | 8 block numbers (16-bit, high byte first); 0 = none |

One part (entry) covers 16 KB of a file. A disk can have up to 2048 blocks (4 MB).
The system builds the block map on the first access to a disk.

## 6. Network: sector server (stage 3, design)

The server is Machine no. 254 running `SERWER.COM`. It shares disks from its library on port
128. A client mounts a whole disk: `NET E: 254 DANE` – from then on the BIOS turns sector reads
and writes on drive E: into requests to the server. Rule "many read, one writes": the server
refuses a second station that asks to mount with writing. The protocol will be specified in
stage 3.
