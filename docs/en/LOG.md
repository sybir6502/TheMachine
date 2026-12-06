# LOG – an amateur radio logbook

LOG is a contact (QSO) logbook for PS/M, written in the Machine's Pascal
([PASCAL.md](PASCAL.md)). It keeps contacts in `LOG.DBF`, a dBASE file, so they can also be
browsed, searched and corrected with BAZA ([BAZA.md](BAZA.md)). It exports the log to an
ADIF file, which other programs and services read (QRZ.com, LoTW, eQSL, Club Log). The time
of a contact comes from the Machine's clock (UTC).

The program and its messages are in Polish. Source: `sw/pascal/log.pas`. It uses the
`sw/pascal/dbf.inc` module.

## Running it

On the PC:

```bash
maszyna fs put psm sw/pascal/log.pas      # compiles and copies to the disk as LOG.COM
maszyna run --disk psm                    # in the monitor: B, then A>LOG
```

On the Pico the program is on the built-in `BAZA` disk: `B BAZA` in the monitor, then `A>LOG`.

On the first run LOG asks for the station callsign and locator (saved in `LOG.CFG`) and
creates an empty `LOG.DBF`. On the PC the Machine's clock is set from the computer's clock.
On the Pico the clock is not set after power-on, so LOG first asks for the UTC date and time
(`2026-12-06 14:30`).

## Logging

The prompt shows your callsign and the UTC time:

```text
SP9ABC 14:30z> sp5xyz
Czestotliwosc MHz [14.200]: 7.074
Emisja (SSB, CW, FM, FT8...) [SSB]: ft8
RST nadany [59]: -10
RST odebrany [59]: -12
Imie: Jan
QTH: Warszawa
Lokator: KO02
Uwagi:
Zapisano QSO nr 1: SP5XYZ 40m FT8
```

The questions are: frequency, mode, RST sent, RST received, name, QTH, locator and notes.
The value in brackets is the default, which plain Enter accepts. Frequency and mode default
to those of the previous contact. LOG works out the band from the frequency (160 m to
70 cm) and rejects frequencies outside the bands. RST defaults to 59, or 599 for CW and RTTY.

If the station has been worked before, LOG says so ("Juz bylo") and suggests the name, QTH
and locator from the last contact:

```text
SP9ABC 14:41z> sp5xyz
Juz bylo 1 QSO z SP5XYZ, ostatnie:
   1 06.12 14:30 SP5XYZ       40m       7.074 FT8    -10 -12 Jan
```

| command | what it does |
|---|---|
| `CALL` (3 or more characters) | a new contact with that callsign |
| `N` | a new contact (LOG asks for the callsign) |
| `L [n]` | the latest contacts, or contacts from number n |
| `S text` | search for callsigns containing the text |
| `U n` | delete a contact (marked `*`; BAZA's `PACK` removes it from the file) |
| `E` | export to `LOG.ADI` (ADIF) |
| `W` | statistics: contacts per band |
| `Z` | set the UTC date and time |
| `C` | change your callsign and locator |
| `K`, `Q` | quit |
| `?`, `H`, `P` | help |

Each contact is written to disk as soon as it is entered.

## The LOG.DBF file

| field | type | contents |
|---|---|---|
| `DATA` | D 8 | UTC date (`YYYYMMDD`) |
| `CZAS` | C 4 | UTC time (`HHMM`) |
| `ZNAK` | C 12 | the other station's callsign |
| `PASMO` | C 5 | band (`20m`, `70cm`) |
| `MHZ` | N 10.5 | frequency in MHz |
| `EMISJA` | C 6 | mode (`SSB`, `CW`, `FT8`…) |
| `RST_N`, `RST_O` | C 3 | report sent and received |
| `IMIE` | C 12 | operator's name |
| `QTH` | C 20 | location |
| `LOKATOR` | C 6 | QTH locator |
| `UWAGI` | C 30 | notes |

An example in BAZA:

```text
A>BAZA
. USE LOG
. LIST ZNAK, PASMO, EMISJA FOR PASMO = "40m"
. LIST ZNAK, DATA FOR EMISJA = "CW"
```

## ADIF export

`E` writes all contacts that are not deleted to `LOG.ADI` (ADIF 3.1.4). `USB` and `LSB` are
written as `MODE` `SSB` with a `SUBMODE`, and `CWR` as `CW`. Every contact also gets
`STATION_CALLSIGN` and `MY_GRIDSQUARE` from the configuration. Copy the file to the PC with
`maszyna fs get psm LOG.ADI`.

## Limits

- The log holds up to 32767 contacts. Checking for earlier contacts is fast for the first
  3000. Beyond that LOG compares by reading records from disk, which takes longer.
- `LOG.DBF`, `LOG.CFG` and `LOG.ADI` are on the current disk.

## Plans

The next stage is radio control over CAT (starting with the Yaesu FT-817): reading the
frequency and mode from the radio while logging, and tuning the radio from the log. The
Machine will get a serial port. On the PC the emulator will connect it over TCP to a
WiFi↔serial bridge (an ESP8285 module at the radio's ACC socket) or to the computer's serial
port. On the Pico the port will go to a UART.
