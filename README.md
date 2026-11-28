# TheMachine – Maszyna 6809

*Virtual computer with ISA of Motorola 6809.*

Prototyp wirtualnego komputera 8-bitowego z procesorem zgodnym z **Motorola 6809**,
napisany w Ruście. Rdzeń jest `no_std` (bez alokacji), więc ten sam kod działa
na PC (Ubuntu) i na mikrokontrolerach (RP2040/RP2350, ESP32 …).

* **CPU 6809**: pełna udokumentowana lista rozkazów (strony 0/2/3), wszystkie tryby
  adresowania, przerwania NMI/FIRQ/IRQ, SWI1-3, CWAI, SYNC, liczenie cykli
* **Pamięć z bankami**: MMU z 4 oknami po 16 KB, od 64 KB do 4 MB RAM (domyślnie 512 KB)
* **Terminal znakowy ASCII**: port w stylu ACIA, z opcjonalnym przerwaniem przy odbiorze
* **Dysk**: obraz dysku (plik) z sektorami 512 B, transfer PIO lub DMA
* **Zegar 50 Hz** generujący przerwania IRQ
* **Monitor w ROM** (4 KB): zrzut i edycja pamięci, MMU, odczyt i zapis sektorów,
  start z dysku, pułapka SWI z podglądem rejestrów, tablica wywołań API dla programów
* **Assembler 6809** (`maszyna asm`), którym budowany jest ROM i programy
* **MASZYNA BASIC**: interpreter BASIC-a z zapisem programów na dysku (opis w [docs/BASIC.md](docs/BASIC.md))

## BASIC

```bash
./target/release/maszyna mkdisk basic.img --boot sw/basic.asm
```
```bash
./target/release/maszyna run --disk basic.img
```

W monitorze wpisz `B`:

```text
MASZYNA BASIC v0.1
24779 bajtow wolnych
OK
10 FOR I=1 TO 3: PRINT I;" ";I*I: NEXT I
RUN
1 1
2 4
3 9
OK
```

## Szybki start (Ubuntu)

```bash
curl --proto '=https' -sSf https://sh.rustup.rs | sh     # jeśli brak Rusta (wymagany >= 1.87)
cargo build --release
```

```bash
./target/release/maszyna mkdisk dysk.img --boot sw/banktest.asm
```

```bash
./target/release/maszyna run --disk dysk.img
```

Przykładowa sesja:

```text
MASZYNA 6809  monitor v0.1
RAM: 512 KB
Dysk: $000800 sektorow
> B
Start od $1000
Test bankow pamieci (okno $8000):
...............................
OK, sprawne: 512 KB RAM
> D F000 20
F000: 7E F0 61 7E F2 E3 7E F2 D4 7E F2 FE 7E F3 19 7E  ~.a~..~..~..~..~
> Q
```

`Ctrl+]` kończy emulator w dowolnym momencie. Polecenie `H` wyświetla pomoc monitora.

### Polecenia `maszyna`

| polecenie | opis |
|---|---|
| `maszyna run [--disk P] [--ram KB] [--mhz N] [--rom P] [--trace]` | uruchom Maszynę; `--mhz 0` = maksymalna prędkość |
| `maszyna asm plik.asm [-o plik.bin] [-l listing.txt]` | asembluj program |
| `maszyna mkdisk dysk.img [--size KB] [--boot prog.asm] [--force]` | utwórz (startowy) obraz dysku |

Wejście można też podać potokiem, np. `printf 'B\nQ\n' | maszyna run --disk dysk.img --mhz 0`.

### Programy przykładowe (`sw/`)

| plik | co pokazuje |
|---|---|
| `basic.asm` | interpreter MASZYNA BASIC |
| `zgadnij.bas` | gra w BASIC-u „zgadnij liczbę” |
| `hello.asm` | wywołania API monitora |
| `litera.asm` | najmniejszy program: wypisuje „A” |
| `banktest.asm` | przełączanie banków: zapisuje i weryfikuje każdą stronę 16 KB |
| `timer.asm` | przerwania IRQ zegara 50 Hz, rozkaz `SYNC` |
| `rom.inc` | adresy API monitora i rejestrów I/O do dołączania (`INCLUDE`) |

## Struktura

```text
crates/maszyna-core   no_std: CPU, MMU/magistrala, urządzenia, Machine
crates/maszyna-asm    assembler 6809 (biblioteka)
crates/maszyna-host   program `maszyna` dla Linuksa: terminal, dysk w pliku, CLI
rom/monitor.asm       źródło ROM (asemblowane automatycznie przy `cargo build`)
sw/                   programy przykładowe
docs/ARCHITEKTURA.md  mapa pamięci, rejestry urządzeń, API ROM, przenoszenie na MCU
docs/BASIC.md         opis języka MASZYNA BASIC
```

## Testy

```bash
cargo test
```

25 testów: rozkazy CPU (flagi, DAA, MUL, tryby indeksowe, stos, przerwania, NMI, liczba cykli,
sito Eratostenesa), kodowanie w assemblerze oraz testy całej Maszyny (monitor, start z dysku,
banki 256/512 KB, zapis i odczyt dysku, przerwania zegara, BASIC).

Sprawdzenie, czy rdzeń kompiluje się na mikrokontroler (Cortex-M0+, jak w RP2040):

```bash
rustup target add thumbv6m-none-eabi
```

```bash
cargo build -p maszyna-core --target thumbv6m-none-eabi
```

## Licencja

MIT – patrz [LICENSE](LICENSE).
