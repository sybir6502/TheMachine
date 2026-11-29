# Maszyna 6809 na Raspberry Pi Pico

*English below.*

Firmware dla Raspberry Pi Pico / Pico H (RP2040). Maszyna działa na płytce, a terminalem
jest port szeregowy przez USB.

| element | na Pico |
|---|---|
| RAM Maszyny | 128 KB (8 stron po 16 KB) |
| ROM | monitor 8 KB, ten sam co na PC |
| terminal | USB (port szeregowy, na Linuksie zwykle `/dev/ttyACM0`) |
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
   Maszyna rusza w chwili otwarcia terminala, więc od razu widać powitanie monitora.
   Jeśli Linux nie pozwala otworzyć portu, dodaj się do grupy `dialout`:
   `sudo usermod -aG dialout $USER` i zaloguj ponownie.
4. W monitorze `B` uruchamia BASIC.

`Q` w monitorze na Pico nie ma dokąd wyjść, więc uruchamia Maszynę od nowa.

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
monitor ROM, a USB serial terminal, MASZYNA BASIC on a boot disk in flash (`B` in the monitor),
`SAVE` into a 32 KB RAM cache (lost on power-off), Ctrl+B to break a program and `C` to
continue. No video, sound or network on the Pico H.

Flashing: hold **BOOTSEL**, plug in USB, release; copy `maszyna-pico.uf2` to the **RPI-RP2**
drive; open the port, e.g. `picocom /dev/ttyACM0` (the Machine starts when the terminal opens).
Building: see the commands above.
