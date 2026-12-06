# LOG – an amateur radio logbook

LOG is a contact (QSO) logbook for PS/M, written in the Machine's Pascal
([PASCAL.md](PASCAL.md)). It keeps contacts in `LOG.DBF`, a dBASE file, so they can also be
browsed, searched and corrected with BAZA ([BAZA.md](BAZA.md)). It exports the log to an
ADIF file, which other programs and services read (QRZ.com, LoTW, eQSL, Club Log). The time
of a contact comes from the Machine's clock (UTC), and the frequency and mode can come from an
FT-817 radio over CAT.

The program and its messages are in Polish. Source: `sw/pascal/log.pas`. It uses the
`sw/pascal/dbf.inc` and `sw/pascal/ft817.inc` modules.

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
Zapisano QSO nr 1: SP5XYZ 40m 7.074 FT8 -10/-12
```

The questions are: frequency, mode, RST sent, RST received, name, QTH, locator and notes.
The value in brackets is the default, which plain Enter accepts. Frequency and mode default
to those of the previous contact. LOG works out the band from the frequency (160 m to
70 cm) and rejects frequencies outside the bands. RST defaults to 59, or 599 for CW and RTTY.

A contact can also be entered in one line. LOG then asks nothing and saves it at once:

```text
SP9ABC 14:52z> sp5gdx cw 144.050 599 579 good signal
Zapisano QSO nr 2: SP5GDX 2m 144.050 CW 599/579 good signal
```

After the callsign, in any order: the mode (`CW`, `SSB`, `FT8`…), the frequency (with a dot
or a comma: `144.050`, `7,074`) and the reports (the first is sent, the second received;
`-10` for FT8 works too). The first word that is none of these starts the notes, which run
to the end of the line. Anything left out takes its default: frequency and mode from the
previous contact or the radio, report 59 (599 for CW and RTTY), and name, QTH and locator
from the last contact with that station. `N CALL data` works the same way.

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
| `CALL data` | a contact in one line (above) |
| `N` | a new contact (LOG asks for the callsign) |
| `L [n]` | the latest contacts, or contacts from number n |
| `S text` | search for callsigns containing the text |
| `U n` | delete a contact (marked `*`; BAZA's `PACK` removes it from the file) |
| `E` | export to `LOG.ADI` (ADIF) |
| `W` | statistics: contacts per band |
| `Z` | set the UTC date and time |
| `R [MHz\|mode]` | the radio over CAT (below) |
| `C` | change your callsign, locator and CAT speed |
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

## Radio control over CAT (FT-817)

LOG reads the frequency and mode from a Yaesu FT-817 (also FT-818, FT-857, FT-897) and
tunes it with the `R` command. The radio is connected to the Machine's AUX serial port. The
CAT code is the `sw/pascal/ft817.inc` module, which other Pascal programs can use too
([PASCAL.md](PASCAL.md)).

**A Bluetooth interface on the PC.** Pair the Bluetooth interface plugged into the radio's
ACC socket with the computer. It then shows up as a serial port:

- Linux: `sudo rfcomm bind 0 AA:BB:CC:DD:EE:FF` (the interface address from
  `bluetoothctl devices`) creates `/dev/rfcomm0`;
- Windows: after pairing the interface gets a `COMx` port (Settings → Bluetooth → More
  Bluetooth options → COM Ports, the "outgoing" port).

Then:

```bash
maszyna run --disk psm --aux /dev/rfcomm0      # Windows: --aux COM5
```

**A cable** (a USB-UART adapter to the ACC socket): `--aux /dev/ttyUSB0`. **A WiFi↔serial
bridge** (for example on an ESP8266/ESP8285): `--aux tcp:192.168.1.50:23`. **No radio:**
`--aux ft817` starts an FT-817 simulator (14.200 MHz USB, S9 at start).

On the Pico the AUX port is UART1 (GP4, GP5, [pico/README.md](../../pico/README.md)).

Set the CAT speed in LOG with `C`. It must match CAT RATE in the radio's menu (4800, 9600 or
38400; FT-817: menu 14). With a Bluetooth interface, the speed between the interface and the
radio is what counts. LOG asks for the speed only when the AUX port is connected. `0` turns
CAT off.

When the radio answers:

- LOG prints `Radio: 14.200 MHz SSB` at start, and the prompt shows the current frequency and
  mode: `SP9ABC 14:30z 7.074 CW> `;
- the frequency and mode from the radio are the defaults for a new contact (just press Enter);
- modes from the radio are turned into log names: LSB and USB become SSB, CWR becomes CW and
  WFM becomes FM. For DIG and PKT the last digital mode typed in (such as FT8) stays; if there
  was none, DIG is logged.

| command | what it does |
|---|---|
| `R` | radio status: frequency, band, mode, S-meter |
| `R 7.074` | tune the radio (amateur bands only) |
| `R CW` | change the mode (LSB, USB, CW, CWR, AM, FM, DIG, PKT; SSB = LSB below 10 MHz, USB above) |

If the radio does not answer within 0.5 s (switched off, wrong speed), LOG carries on without
it and tries again at the next contact or `R` command. The emulator must run at its normal
clock rate then: with `--mhz 0` the wait for the radio's answer is too short.
