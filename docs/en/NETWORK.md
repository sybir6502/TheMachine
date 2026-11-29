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
| 2 | network controller, UDP transport, announcements, acknowledgements, BASIC commands, the `czat.bas` chat program | **done** |
| 3 | file server: the SERWER program, network drive on the client | planned |
| 4 | direct operations with approval | planned |
| 5 | more network commands in BASIC (e.g. network drives) | planned |
| 6 | Pico 2 W: the same protocol over Wi-Fi | when the hardware arrives |

Assumptions:

* **Range:** a home network. Machines on one IP network can see each other.
* **Running on a PC:** `maszyna run` always attaches the network (UDP, port 6809); it is
  active when the Machine has a station number. Several Machines can run on one computer,
  each with its own settings file:

  ```bash
  maszyna run --disk basic --nvram station1.nvram --station 1 --net DOM
  maszyna run --disk basic --nvram station2.nvram --station 2 --net DOM
  ```

  Options: `--net-port N` changes the port (all Machines on a network must use the same one),
  `--net-bcast ADDRESS` sets the broadcast address (default `255.255.255.255`; when the
  computer is not connected to any network, `127.255.255.255` works on a single computer).
  If the Ubuntu firewall (`ufw`) is enabled, allow UDP from the home network, e.g.
  `sudo ufw allow from 192.168.0.0/16 proto udp`.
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

## 2. Network packet (UDP, port 6809) – done

| field | size | meaning |
|---|---|---|
| marker and version | 4 B | `M9N` + version; foreign packets are dropped at once |
| network name | 16 B | a different name = packet ignored |
| source, destination | 1 + 1 B | station numbers |
| port | 1 B | service on the destination station |
| kind | 1 B | data, acknowledgement, refusal (with a reason), station announcement |
| sequence number | 2 B | to detect repeats |
| length + data | 2 B + up to 512 B | contents (e.g. one sector) |

Packet kinds: 1 data, 2 acknowledgement, 3 refusal (reason in the data: 1 = port closed),
4 "hello" (start-up announcement; other stations reply), 5 "I am" (the reply, and the
announcement every 30 s). Announcements carry a random Machine identifier (4 B).

On the PC every Machine has two UDP sockets: the shared port 6809 (with `SO_REUSEADDR`, so
several Machines can listen on it at once) receives broadcasts, and its own socket on a
random port sends everything and receives packets addressed to this station.

* **Announcements:** a station announces itself at start-up (and after a change of number
  or network name) and every 30 s with a message to everyone (UDP broadcast); whoever hears
  the start-up announcement replies at once, so a new station knows the network quickly.
  Every Machine keeps a "station number → IP address and port" table. A station silent for
  more than 95 s drops out of the table.
* **Number conflict:** when two Machines have the same number (they tell each other apart
  by the identifier), both turn the network off and set the conflict bit. Changing the
  number (`N`, `STATION`) or command 6 turns the network back on.
* **Acknowledgements:** a data packet must get an acknowledgement or a refusal within about
  200 ms. Otherwise the controller repeats it up to 3 times and only then reports "station
  not responding". The sequence number lets the receiver skip a repeated packet it has
  already accepted.

## 3. Network controller (`$FF70-$FF7C`) – done

| address | R/W | meaning |
|---|---|---|
| `$FF70` | R | status: b7 sending in progress, b6 packet waiting, b5 network on, b4 number conflict |
| `$FF70` | W | command (table below) |
| `$FF71` | R | result of the last command (table below) |
| `$FF72` | R/W | destination station (255 = everyone) |
| `$FF73` | R/W | port (1-255) |
| `$FF74-$FF75` | R/W | data address in memory (DMA, through the MMU) |
| `$FF76-$FF77` | R/W | length of the data to send (up to 512); after receiving – length received |
| `$FF78` | R | source of the received packet |
| `$FF79` | R | port of the received packet |
| `$FF7A` | R/W | b0 = IRQ while a packet is waiting |
| `$FF7B` | R | own station number (0 = network off or conflict) |
| `$FF7C` | R | number of packets waiting (the controller holds 4) |

| command | effect |
|---|---|
| 1 | send `$FF76` bytes from `$FF74` to station `$FF72`, port `$FF73`; wait until status b7 clears |
| 2 | receive the oldest packet into `$FF74`; sets `$FF76`, `$FF78`, `$FF79` |
| 3 / 4 | open / close port `$FF73` |
| 5 | write the station table to `$FF74`: 32 B, bit n = station n is on the network (own included) |
| 6 | announce again (clears a number conflict) |
| 7 | close all ports |

| result | meaning |
|---|---|
| 0 | success |
| 1 | station not responding (no acknowledgement after 4 attempts, 200 ms apart) |
| 2 | refused: port closed at the receiver |
| 3 | no such station on the network |
| 4 | network off |
| 5 | invalid arguments (port 0, length over 512, sending to yourself) |
| 6 | no packet to receive |
| 7 | the previous send is still in progress |

Messages to everyone (station 255) are not acknowledged. When the inbox is full the
receiver does not acknowledge the packet, so the sender repeats it. A repeated packet (same
sequence number) is acknowledged again but does not enter the inbox twice. A reset of the
Machine closes the ports and empties the inbox.

Port convention: 1-127 for user programs (the chat uses port 1), from 128 system services:
128 – file server, 129 – direct operations.

Assembler example (constants from `sw/rom.inc`): sending 6 bytes from `$2000` to station 2,
port 7.

```asm
        LDD #$0207
        STD NDST        ; station 2, port 7
        LDD #$2000
        STD NDMA
        LDD #6
        STD NLEN
        LDA #1
        STA NSTAT       ; send
WAIT    LDA NSTAT
        BMI WAIT        ; b7 = still waiting for the acknowledgement
        LDA NRES        ; 0 = delivered
```

## 3a. Network in BASIC – done

The `STATION`, `STATIONS`, `NETOPEN`, `NETCLOSE`, `NETSEND` statements and the `NET(n)`,
`NET$` and `INKEY$` functions are described in [BASIC.md](BASIC.md#network). The
`sw/czat.bas` program is a chat: messages from others appear while you type your own.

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
