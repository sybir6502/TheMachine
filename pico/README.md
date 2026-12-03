# Maszyna 6809 na Raspberry Pi Pico

*English below.*

Firmware dla Raspberry Pi Pico / Pico H (RP2040). Maszyna działa na płytce, a terminalem
jest port szeregowy przez USB.

| element | na Pico |
|---|---|
| RAM Maszyny | 128 KB (8 stron po 16 KB) |
| ROM | monitor 8 KB, ten sam co na PC |
| terminal | USB (port szeregowy, na Linuksie zwykle `/dev/ttyACM0`) i jednocześnie UART na pinach (niżej) |
| dyski | biblioteka dysków we flashu, 1,5 MB: dysk `BASIC` (w napędzie 0, `B` w monitorze) i własne dyski (niżej) |
| zapis | trwały – `SAVE`, dane programów zostają po odłączeniu zasilania i po wgraniu nowej wersji firmware |
| obraz, dźwięk, sieć | brak (Pico H nie ma wyjścia obrazu ani Wi-Fi) |
| Ctrl+B | przerwanie programu, `C` wznawia (jak na PC) |
| dioda na płytce | świeci, gdy Maszyna działa |

## Wgrywanie

1. Wciśnij i trzymaj przycisk **BOOTSEL** na Pico, podłącz kabel USB, puść przycisk.
   Pojawi się dysk **RPI-RP2**.
2. Skopiuj na niego plik `maszyna-pico.uf2`. Pico samo się zrestartuje z Maszyną.
3. Otwórz terminal na porcie Pico, np.:

   ```bash
   picocom /dev/ttyACM0
   ```

   (instalacja: `sudo apt install picocom`; wyjście z picocom: Ctrl+A, potem Ctrl+X).
   Pojawi się `[Maszyna 6809 - nacisnij Enter]`; po Enter widać znak zachęty monitora.
   Jeśli Linux nie pozwala otworzyć portu, dodaj się do grupy `dialout`:
   `sudo usermod -aG dialout $USER` i zaloguj ponownie.
4. W monitorze `B` uruchamia BASIC.

`Q` w monitorze na Pico nie ma dokąd wyjść, więc uruchamia Maszynę od nowa.

Maszyna rusza od razu po włączeniu zasilania. Po otwarciu terminala na USB pojawia się
`[Maszyna 6809 - nacisnij Enter]`; Enter wyświetla znak zachęty `>`.

## Dyski

Druga część flasha Pico (od 512 KB do 2 MB) to biblioteka dysków, jak katalog `dyski`
na PC. Dyskami zarządza się z BASIC-a, tymi samymi poleceniami co na PC:

| polecenie | działanie |
|---|---|
| `DISKS` | lista dysków w bibliotece (nazwa, rozmiar, napęd, etykieta) |
| `MKDISK "DANE",384,"Moje programy"` | nowy dysk: nazwa, rozmiar w KB, etykieta (nieobowiązkowa) |
| `MOUNT "DANE",1` | podłącza dysk do napędu 1 (napędy 0-3) |
| `DRIVES` | co jest w napędach |
| `DRIVE 1` | napęd dla `SAVE` i `LOAD` |
| `SAVE 0` ... `SAVE 9`, `LOAD n` | zapis i odczyt programu |
| `LABEL 1,"Nowa etykieta"` | zmiana etykiety |
| `UNMOUNT 1`, `RMDISK "DANE"` | odłączenie, usunięcie dysku |

Przykład:

```text
MKDISK "GRY",384
MOUNT "GRY",1
DRIVE 1
SAVE 0
```

* **Rozmiar:** program nr *n* zajmuje sektory 128+64·*n* do 191+64·*n*, więc dysk na wszystkie
  10 programów musi mieć **384 KB**; mniejszy dysk mieści mniej (96 KB – tylko `SAVE 0`,
  128 KB – 0 i 1 itd.). Rozmiar zaokrągla się w górę do wielokrotności 4 KB. Miejsca jest
  na ok. 1,5 MB dysków, najwyżej 60 dysków.
* **Dysk BASIC** (384 KB) powstaje przy pierwszym starcie. Ma wolne sloty `SAVE 0-9`, więc
  można na nim od razu zapisywać programy. Nowa wersja firmware odświeża na nim tylko
  interpreter, a zapisane programy i etykieta zostają. Po `RMDISK "BASIC"` (najpierw
  `UNMOUNT 0`) przy następnym starcie powstaje czysty dysk BASIC.
* **Zapis do flasha:** zmienione dane trafiają do flasha ok. 0,3 s po ostatnim zapisie.
  Po `SAVE` odczekaj chwilę przed odłączeniem zasilania. W czasie zapisu (ok. 0,1 s)
  Maszyna stoi; szybko wklejany tekst na UART może wtedy zgubić znaki.
* **Po włączeniu** w napędzie 0 jest zawsze dysk BASIC, pozostałe napędy są puste.
* **Czyszczenie:** wgranie innego programu na Pico zwykle nie kasuje biblioteki. Całość kasuje
  `flash_nuke.uf2` z dokumentacji Raspberry Pi; przy następnym starcie Maszyna zakłada pustą
  bibliotekę z dyskiem BASIC.

## Konsola na pinach (UART)

Konsola jest dostępna jednocześnie przez USB i przez UART0. Wyjście trafia na oba porty,
klawisze przyjmowane są z obu (Ctrl+B również).

| pin Pico | funkcja |
|---|---|
| GP0 (nóżka 1) | TX – Maszyna nadaje |
| GP1 (nóżka 2) | RX – Maszyna odbiera |
| GND (nóżka 3) | masa |

Ustawienia: **115200 b/s, 8N1**, bez sterowania przepływem. Linie łączy się na krzyż
(TX do RX drugiego urządzenia i odwrotnie), masy razem.

**Poziomy 3,3 V, nie RS-232.** Inny mikrokontroler albo przejściówkę USB-UART 3,3 V
podłącza się bezpośrednio, np. przejściówka na PC:

```bash
picocom -b 115200 /dev/ttyUSB0
```

Stary terminal lub port COM (±12 V) wymaga konwertera na układzie MAX3232 –
bezpośrednie połączenie uszkodzi Pico.

## Budowanie

```bash
cd pico
cargo build --release
python3 elf2uf2.py target/thumbv6m-none-eabi/release/maszyna-pico maszyna-pico.uf2
```

Potrzebny jest cel `thumbv6m-none-eabi` (`rustup target add thumbv6m-none-eabi`).
Z narzędziem `elf2uf2-rs` (`cargo install elf2uf2-rs`) i Pico w trybie BOOTSEL
`cargo run --release` od razu wgrywa firmware.

---

## English

Firmware for the Raspberry Pi Pico / Pico H (RP2040): 128 KB of Machine RAM, the same 8 KB
monitor ROM, a USB serial terminal and at the same time a UART console on GP0 (TX) / GP1 (RX),
115200 baud 8N1, 3.3 V levels (not RS-232 – an old terminal or COM port needs a MAX3232
converter), a 1.5 MB disk library in flash, Ctrl+B to break a program and `C` to continue. No video, sound or network on the Pico H.

Flashing: hold **BOOTSEL**, plug in USB, release; copy `maszyna-pico.uf2` to the **RPI-RP2**
drive; open the port, e.g. `picocom /dev/ttyACM0`. The Machine starts at power-up; when the USB
terminal opens it shows `[Maszyna 6809 - nacisnij Enter]` (press Enter).
Building: see the commands above.

Disks: the flash from 512 KB to 2 MB holds a disk library, managed from BASIC with the same
commands as on the PC: `DISKS`, `MKDISK "DATA",384,"label"`, `MOUNT "DATA",1`, `DRIVES`,
`DRIVE 1`, `SAVE n` / `LOAD n`, `LABEL`, `UNMOUNT`, `RMDISK`. A disk holding all 10 `SAVE`
slots needs 384 KB (96 KB holds only slot 0); sizes round up to 4 KB; up to 60 disks.
The `BASIC` disk (384 KB, in drive 0 at power-up) is created on first start; a firmware update
refreshes only the interpreter on it and keeps saved programs. Changes reach the flash about
0.3 s after the last write, so wait a moment after `SAVE` before unplugging. Flashing a new
firmware keeps the library; `flash_nuke.uf2` erases it.
