# Maszyna 6809 na ESP32 (FabGL VGA32)

*English below.*

Firmware dla płytki **FabGL / TTGO VGA32** (ESP32 z wyjściem VGA, gniazdami PS/2
i wyjściem audio). Maszyna działa na płytce z własnym monitorem i klawiaturą – także
z grafiką i dźwiękiem.

> **Stan:** wersja eksperymentalna, jeszcze nie sprawdzona na płytce. Rdzeń (biblioteka
> Rust) jest przetestowany na PC (start, BASIC, grafika, dźwięk) i linkuje się z GCC
> dla ESP32; szkicu Arduino nie skompilowano jeszcze z rdzeniem esp32 i FabGL.

| element | na VGA32 |
|---|---|
| obraz | VGA 640×240, 60 Hz, 16 kolorów: terminal 80×25 albo grafika Maszyny 320×200 (gdy program ją włączy, np. `SCREEN 3`) |
| klawiatura | PS/2 (gniazdo KBD, układ US); równolegle port szeregowy USB 115200 b/s |
| dźwięk | generator AY Maszyny, 16 kHz, przez DAC (GPIO 25) na gniazdo audio |
| RAM Maszyny | 512 KB w PSRAM (moduł **WROVER**); bez PSRAM 64 KB |
| dyski | biblioteka dysków w partycji flasha `maszyna` (2 MB): `BASIC` w napędzie 0, `PSM`, `BAZA` i własne – jak na Pico, zapis trwały |
| F12 | przełącza terminal / grafikę |
| Ctrl+B, Pause | przerwanie programu (NMI), `C` w monitorze wznawia |
| strzałki, spacja | sekwencje ESC [A-D dla programów i rejestr `$FF50` dla gier |

Wi-Fi (karta sieciowa Maszyny) i karta SD są w planach.

## Wymagania

* płytka VGA32 (v1.4 lub inna z ESP32-WROVER – z PSRAM), monitor VGA, klawiatura PS/2
  (albo USB z przejściówką, jeśli obsługuje PS/2);
* na PC:
  * [arduino-cli](https://arduino.github.io/arduino-cli/) z rdzeniem **esp32:esp32 w wersji
    2.0.17** (FabGL nie działa z rdzeniem 3.x) i biblioteką **FabGL**;
  * do przebudowania rdzenia Maszyny: Rust dla Xtensa (`espup`).

Biblioteka `firmware/libraries/Maszyna/src/esp32/libmaszyna_esp32.a` jest w repozytorium,
więc do samego wgrania firmware Rust nie jest potrzebny.

### Instalacja narzędzi (Ubuntu)

```bash
curl -fsSL https://raw.githubusercontent.com/arduino/arduino-cli/master/install.sh | BINDIR=$HOME/.local/bin sh
```

```bash
arduino-cli config init
```

```bash
arduino-cli config add board_manager.additional_urls https://espressif.github.io/arduino-esp32/package_esp32_index.json
```

```bash
arduino-cli core update-index && arduino-cli core install esp32:esp32@2.0.17
```

```bash
arduino-cli lib install FabGL
```

Dostęp do portu szeregowego (potem wyloguj się i zaloguj):

```bash
sudo usermod -aG dialout $USER
```

Rust dla ESP32 (tylko do zmian w rdzeniu Maszyny):

```bash
cargo install espup && espup install
```

## Budowanie i wgrywanie

```bash
cd esp32
```

Firmware (biblioteka Rust, jeśli jest `espup`, i szkic):

```bash
./build.sh
```

Wgranie na płytkę podłączoną przez USB:

```bash
./build.sh upload /dev/ttyUSB0
```

Bez Rusta: uruchom same polecenia `arduino-cli compile` / `upload` z `build.sh` albo otwórz `firmware/maszyna_vga32` w Arduino IDE 2
(płytka „ESP32 Dev Module”, PSRAM: Enabled, katalog `firmware/libraries/Maszyna` skopiuj
do bibliotek szkicownika). Plik `partitions.csv` w katalogu szkicu ustawia partycje:
aplikacja 1,875 MB i dyski Maszyny 2 MB (flash 4 MB).

Po starcie na ekranie jest monitor Maszyny; `B` uruchamia BASIC, `B PSM` – PS/M.
Ten sam terminal jest na porcie USB (np. `picocom -b 115200 /dev/ttyUSB0`).

## Jak to działa

* `rust/` – crate `maszyna-esp32`: `maszyna-core` jako biblioteka statyczna z interfejsem C
  (`firmware/libraries/Maszyna/src/maszyna.h`), terminal ANSI 80×25 i składanie obrazu.
  ROM monitora i dyski budowane są jak na Pico (`tools/firmware_disks.rs`).
* `firmware/maszyna_vga32/` – szkic Arduino: FabGL (VGA16Controller, PS2Controller,
  SoundGenerator), partycja flasha na dyski, RAM w PSRAM i tempo 2 MHz.
* Test na PC (z obrazem w pliku PPM):

  ```bash
  cd esp32/rust && MASZYNA_ESP32_PPM=/tmp/ekran.ppm cargo test --release
  ```

---

# The Machine 6809 on ESP32 (FabGL VGA32)

Firmware for the **FabGL / TTGO VGA32** board (ESP32 with VGA output, PS/2 ports and audio
out). The Machine runs with its own screen and keyboard, including graphics and sound.

> **Status:** experimental, not yet tried on the board. The core (Rust library) is tested on
> a PC (boot, BASIC, graphics, sound) and links with GCC for ESP32; the Arduino sketch has not
> been compiled with the esp32 core and FabGL yet.

| item | on VGA32 |
|---|---|
| video | VGA 640×240, 60 Hz, 16 colours: 80×25 terminal or Machine graphics 320×200 (when a program enables it, e.g. `SCREEN 3`) |
| keyboard | PS/2 (KBD port, US layout); USB serial port at 115200 baud as well |
| sound | the Machine's AY generator, 16 kHz, DAC (GPIO 25) to the audio jack |
| Machine RAM | 512 KB in PSRAM (**WROVER** module); 64 KB without PSRAM |
| disks | disk library in the `maszyna` flash partition (2 MB): `BASIC` in drive 0, `PSM`, `BAZA` and your own – as on the Pico, persistent |
| F12 | toggles terminal / graphics |
| Ctrl+B, Pause | break (NMI), `C` in the monitor resumes |
| arrows, space | ESC [A-D sequences for programs and the `$FF50` register for games |

Wi-Fi (the Machine's network card) and the SD card are planned.

## Requirements

* a VGA32 board (v1.4 or another one with ESP32-WROVER, i.e. with PSRAM), a VGA monitor, a PS/2
  keyboard;
* on the PC: [arduino-cli](https://arduino.github.io/arduino-cli/) with the **esp32:esp32
  2.0.17** core (FabGL does not work with core 3.x) and the **FabGL** library; Rust for Xtensa
  (`espup`) only to rebuild the Machine core.

`firmware/libraries/Maszyna/src/esp32/libmaszyna_esp32.a` is committed, so flashing the
firmware does not need Rust. Tool installation: see the commands in the Polish section above.

## Building and flashing

```bash
cd esp32
```

```bash
./build.sh
```

```bash
./build.sh upload /dev/ttyUSB0
```

Without Rust, run just the `arduino-cli compile` / `upload` commands from `build.sh`, or open
`firmware/maszyna_vga32` in Arduino IDE 2 (board "ESP32 Dev Module", PSRAM: Enabled, copy
`firmware/libraries/Maszyna` into the sketchbook libraries). `partitions.csv` in the sketch
folder sets a 1.875 MB app and a 2 MB Machine disk partition (4 MB flash).

After boot the Machine monitor is on screen; `B` starts BASIC, `B PSM` starts PS/M. The same
terminal is on the USB port (e.g. `picocom -b 115200 /dev/ttyUSB0`).

## How it works

* `rust/` – the `maszyna-esp32` crate: `maszyna-core` as a static library with a C interface
  (`firmware/libraries/Maszyna/src/maszyna.h`), an 80×25 ANSI terminal and frame composition.
  The monitor ROM and disks are built as for the Pico (`tools/firmware_disks.rs`).
* `firmware/maszyna_vga32/` – the Arduino sketch: FabGL (VGA16Controller, PS2Controller,
  SoundGenerator), a flash partition for disks, RAM in PSRAM and 2 MHz pacing.
* PC test (with the screen saved as PPM): `cd esp32/rust && MASZYNA_ESP32_PPM=/tmp/screen.ppm
  cargo test --release`.
