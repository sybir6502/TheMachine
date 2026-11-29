# Network of Machines (design)

*English translation of [SIEC.md](../SIEC.md).*

A simple home network of a few Machines, modelled on the BBC Micro's Econet: every
Machine has a station number, messages go to "ports" on the destination station, and
the first service is a file server. Instead of a cable and a custom electrical protocol
we use the home network (Wi-Fi or LAN) and UDP packets.

Progress:

| stage | scope | status |
|---|---|---|
| 1 | settings memory, station number and network name, `N` command | **done** |
| 2 | network controller, UDP transport, announcements, acknowledgements, a "chat" program | planned |
| 3 | file server: the SERWER program, network drive on the client | planned |
| 4 | direct operations with approval | planned |
| 5 | network commands in BASIC | planned |
| 6 | Pico 2 W: the same protocol over Wi-Fi | when the hardware arrives |

Assumptions:

* **Range:** a home network. Machines on one IP network can see each other.
* **Protection:** the network name is enough. Packets with a different name are ignored.
  This protects against mistakes, not against intruders.
* **Station numbers as in Econet:** 1-254 are stations, 255 means "everyone", 0 means
  no number (network off). By convention **254 is the file server**.
* **Direct operations** (reading and writing another Machine's memory, running code)
  need approval on the Machine that receives the request.
* **Network drive:** many read, one writes.

## 1. Settings memory (done)

In Econet the station number was set with jumpers on the board. The Machine has 64 bytes
of non-volatile memory for this, which survive a reset and a power-off.

| bytes | contents |
|---|---|
| 0-1 | `NV` marker (programs cannot change it) |
| 2 | station number 1-254; 0 = network off |
| 3-18 | network name, up to 16 ASCII characters, padded with zeros |
| 19 | consent to direct operations: 0 no, 1 yes (each one still needs approval) |
| 20-63 | reserved |

Registers:

| address | R/W | meaning |
|---|---|---|
| `$FF52` | R/W | byte number 0-63 |
| `$FF53` | R/W | byte value; the byte number grows by 1 after every read and write |

Example: reading the station number in assembler.

```asm
        LDA #2
        STA $FF52       ; byte 2
        LDB $FF53       ; B = station number
```

**Where the contents are kept:**

* on the PC in a file, by default `maszyna.nvram` in the disk library directory
  (`./dyski` or `$MASZYNA_DYSKI`); `--nvram FILE` selects another file;
* on the Pico 2 in a piece of flash memory (written with a delay, to spare the flash).

Several Machines started on one computer need **separate files**, otherwise they would
share the number:

```bash
maszyna run --nvram station1.nvram
maszyna run --nvram server.nvram
```

**Setting the number:**

* in the monitor: `N 5 DOM` – station 5 on network DOM (decimal number, name in capitals);
  `N 7` changes only the number, `N 0` turns the network off, `N` alone shows the settings;
* from the command line: `maszyna run --station 5 --net DOM` (saved to the file, later
  runs remember it);
* from a program: through registers `$FF52-$FF53`.

The monitor shows the settings at start-up and with the `I` command
(`Stacja` = station, `siec` = network, `brak` = none):

```text
MASZYNA 6809  monitor v0.1
RAM: 512 KB
Dysk: brak
Stacja: 5, siec DOM
>
```

## 2. Network packet (UDP, port 6809)

| field | size | meaning |
|---|---|---|
| marker and version | 4 B | `M9N` + version; foreign packets are dropped at once |
| network name | 16 B | a different name = packet ignored |
| source, destination | 1 + 1 B | station numbers |
| port | 1 B | service on the destination station |
| kind | 1 B | data, acknowledgement, refusal (with a reason), station announcement |
| sequence number | 2 B | to detect repeats |
| length + data | 2 B + up to 512 B | contents (e.g. one sector) |

* **Announcements:** a station announces itself at start-up and about every 30 s with a
  message to everyone (UDP broadcast). Every Machine keeps a "station number → IP address"
  table. When two Machines have the same number, both turn the network off with a message.
* **Acknowledgements:** a data packet must get an acknowledgement or a refusal within about
  200 ms. Otherwise the controller repeats it up to 3 times and only then reports "station
  not responding". The sequence number lets the receiver skip a repeated packet it has
  already accepted.

## 3. Network controller (`$FF70-$FF7F`)

* **Registers:** own station number (a copy from the settings memory); destination station,
  port, data address (DMA) and length; command; status (ready / busy / packet waiting) and
  result code; source and length of the received packet; IRQ enable.
* **Commands:** send, open port (with a receive buffer), close port, read station table.
* **Ports:** 1-127 for user programs, from 128 system services:
  128 – file server, 129 – direct operations.

Sending takes milliseconds rather than an instant as with the disk, so the controller has a
**"busy" bit**: the program waits for the result or for an interrupt.

The first test of this stage: a "chat" program that sends typed lines to a chosen station
and prints whatever arrives.

## 4. File server: network drive

The **server** is a Machine (station 254) running the **SERWER** assembler program:

* it shares the disks in its library;
* it handles requests: list disks, mount (read-only or with writing), unmount,
  read sector, write sector;
* it enforces **"many read, one writes"**: a second write request is refused with the reason
  "disk busy for writing by station 7";
* it shows a log on screen: who is connected and who reads or writes what.

The **client** mounts a server disk as one of its drives, e.g. "drive 2 = disk DANE from
station 254". The disk controller does this: it turns ordinary sector commands on such a
drive into requests to the server. So the monitor, BASIC, the game and the spreadsheet work
over the network unchanged: `B` boots a program from the server, and `SAVE`/`LOAD` and
saving a spreadsheet go to the server.

One small ROM change is needed: the sector read and write routines (`DREAD`, `DWRITE`)
must wait until the disk is no longer "busy". Today they assume the operation finishes at
once. There are 44 bytes left in the ROM for this.

## 5. Direct operations with approval

* **Operations:** read a memory block, write a memory block, run code at an address,
  view the screen.
* **Off by default.** They work only if consent is enabled in the settings memory of the
  target Machine (byte 19).
* **The controller approves,** not a program, so a request can be accepted whatever is
  running (a game, the spreadsheet, BASIC). The target Machine's window (on the Pico, its
  screen) shows a message over the image:

  ```text
  Stacja 5 chce ZAPISAC 200 B od $1000. Zezwolic? T - raz, N - nie, Z - do konca sesji
  ```

  ("Station 5 wants to WRITE 200 B at $1000. Allow? T – once, N – no, Z – until the end
  of the session"). Without an answer within 30 s the request is refused and the sender
  gets "refused".
* **Every operation is logged** on the target Machine.

## 6. Tests

Every stage ends with automated tests. Several Machines can run in one test process,
checking that they really exchange data over UDP.
