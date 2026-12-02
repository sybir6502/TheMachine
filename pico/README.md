# Maszyna 6809 na Raspberry Pi Pico

*English below.*

Firmware dla Raspberry Pi Pico / Pico H (RP2040). Maszyna działa na płytce, a terminalem
jest port szeregowy przez USB.

| element | na Pico |
|---|---|
| RAM Maszyny | 128 KB (8 stron po 16 KB) |
| ROM | monitor 8 KB, ten sam co na PC |
| terminal | USB (port szeregowy, na Linuksie zwykle `/dev/ttyACM0`) i jednocześnie UART na pinach (niżej) |
| napęd 0 | dysk startowy z MASZYNA BASIC we flashu (`B` w monitorze) |
| zapis (`SAVE`) | do 32 KB pamięci podręcznej w RAM; **ginie po odłączeniu zasilania** |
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
converter), MASZYNA BASIC on a boot disk in flash (`B` in the monitor),
`SAVE` into a 32 KB RAM cache (lost on power-off), Ctrl+B to break a program and `C` to
continue. No video, sound or network on the Pico H.

Flashing: hold **BOOTSEL**, plug in USB, release; copy `maszyna-pico.uf2` to the **RPI-RP2**
drive; open the port, e.g. `picocom /dev/ttyACM0`. The Machine starts at power-up; when the USB
terminal opens it shows `[Maszyna 6809 - nacisnij Enter]` (press Enter).
Building: see the commands above.
