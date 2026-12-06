# Kartridże Atari 800 na Maszynie

*Wersja angielska: [en/ATARI.md](en/ATARI.md).*

Cel jest taki sam jak przy NES-ie ([NES.md](NES.md)): `atari2m` ma brać **kod binarny**
kartridża Atari 800 i robić z niego dysk startowy Maszyny z kodem 6502 przetłumaczonym
na 6809. Sprzęt Atari ma dawać opcjonalna **karta Atari** Maszyny (układy w stylu ANTIC,
GTIA, POKEY i PIA). Wynik ma być sprawdzany klatka po klatce z wzorcowym emulatorem.

Prace idą etapami:

| etap | zakres | stan |
|---|---|---|
| 1 | karta Atari, wzorcowy emulator, własny system operacyjny, kartridż testowy | **gotowy** |
| 2 | tłumacz 6502 → 6809 uogólniony z NES-a, `atari2m translate` / `compare` / `side` | w planach |
| 3 | prawdziwe kartridże 8 i 16 KB | w planach |
| 4 | pliki `.xex` i kartridże z przełączaniem banków | w planach |

![Kartridż testowy w atari2m](img/atari_demo.png)

*`atari2m play`: kartridż testowy `sw/atari/demo.asm`. Tytuł w trybie 7, paski
kolorów z przerwania DLI, grafika trybu D, tekst trybu 2, gracz sterowany joystickiem
i wynik w BCD.*

## Szybki start

```bash
cargo build --release
./target/release/atari2m asm sw/atari/demo.asm -o demo.rom
./target/release/atari2m play demo.rom
```

Sterowanie: **strzałki** to joystick, **Spacja/Ctrl** to przycisk, **F2/F3/F4** to
START/SELECT/OPTION, litery i cyfry to klawiatura Atari, **Esc** kończy.
Bez pliku (`atari2m play`) startuje sam system i pokazuje „BRAK KARTRIDZA”.

Bez okna (do testów i zrzutów):

```bash
./target/release/atari2m play demo.rom --frames 200 --png demo.png --input 100:18,130:0a,160:00
```

Skrypt `--input` to pary `klatka:bity` (szesnastkowo): b0 góra, b1 dół, b2 lewo,
b3 prawo, b4 przycisk, b5 START, b6 SELECT, b7 OPTION. `@PLIK` czyta skrypt z pliku.

## Karta Atari (`maszyna-core`, cecha `atari`)

Karta liczy czas wirtualny w cyklach 6502 (1,79 MHz, NTSC), tak jak karta NES.
Na tym etapie działa we wzorcowym emulatorze. Jej rejestry w przestrzeni Maszyny
przyjdą w etapie 2.

* **Czas**: linia ma 114 cykli, klatka 262 linie, a obraz zajmuje linie 8–247.
  VBI przychodzi w linii 248, DLI w ostatniej linii wiersza trybu. DMA zabiera
  procesorowi cykle na odświeżanie, display listę, dane obrazu oraz graczy i pociski.
  `WSYNC` zatrzymuje procesor do cyklu 105.
* **ANTIC**:
  * display lista: puste linie, LMS, JMP/JVB, DLI;
  * tryby 2–F;
  * przewijanie VSCROL/HSCROL;
  * szerokości pola 32/40/48;
  * CHACTL (odwrócenie, ukrycie, odbicie);
  * VCOUNT, NMIST/NMIRES (DLI ustawia $9F, VBI $5F).
* **GTIA**:
  * gracze i pociski z DMA lub z rejestrów GRAF;
  * szerokości, piąty gracz, kolory wielobarwne;
  * priorytety PRIOR;
  * kolizje i HITCLR;
  * tryby GTIA 9/10/11;
  * jasność trybów hires;
  * TRIG i CONSOL.
* **POKEY**:
  * 4 kanały z wielomianami 4/5/9/17 bitów;
  * łączenie kanałów i zegary 1,79 MHz / 64 kHz / 15 kHz;
  * filtry górnoprzepustowe;
  * RANDOM;
  * timery z IRQ;
  * klawiatura (KBCODE, SKSTAT);
  * próbki dźwięku dla hosta.
* **PIA**: joysticki przez PORTA (PACTL/DDR).
* **Obraz**: 384×240 punktów w kolorach Atari (paleta 128 kolorów NTSC liczona z YIQ).

## System operacyjny

Kartridże korzystają z wektorów, rejestrów-cieni i procedur systemu Atari. ROM-u Atari
nie można rozpowszechniać, więc Maszyna ma **własny system** (`crates/maszyna-atari/src/os.asm`,
od `$D800`, asemblowany przy budowie). Robi to, czego potrzebuje typowy kartridż:

* **Start**:
  * test pamięci (RAMTOP), czyszczenie RAM, domyślne wektory i kolory;
  * ekran GR.0 pod RAMTOP;
  * sprawdzenie kartridża (`$BFFC` = 0), skok przez `$BFFE` (init), potem przez `$BFFA`,
    jeśli bit 2 w `$BFFD` jest ustawiony.
* **NMI**:
  * DLI przez `VDSLST`;
  * VBI przez `VVBLKI` / `VVBLKD`;
  * zegar RTCLOK i timer CDTMV1;
  * kopiowanie cieni (display lista, DMACTL, PRIOR, CHACTL, CHBASE, kolory);
  * STICK/STRIG/PADDL i CONSOL;
  * CRITIC i pomijanie części drugiej, gdy przerwany kod miał zablokowane IRQ.
* **IRQ**: BRK, klawiatura (do `CH`), timery 1/2/4, klawisz BREAK.
* **Tablica skoków** pod `$E450`, z tymi samymi adresami co w Atari: SETVBV, SYSVBV, XITVBV.
  CIOV i SIOV na razie zwracają błąd.
* **Znaki** pod `$E000` (CHBAS `$E0`): czcionka Maszyny w kolejności kodów wewnętrznych Atari.

## Wzorcowy emulator (`crates/maszyna-atari`)

Interpreter 6502 z tłumacza NES ma teraz włączany tryb dziesiętny (`ADC`/`SBC`
po `SED`, jak w NMOS 6502). Do tego dochodzą karta Atari, system i kartridż. Ten sam
emulator posłuży w etapie 2 jako wzorzec dla `compare`.

W skrzynce jest też prosty asembler 6502 (`asm6502.rs`). Asembluje system i programy
testowe (`atari2m asm`). Składnia:

* `etykieta:` oraz lokalne `@nazwa`;
* `NAZWA = wyrażenie`;
* dyrektywy `.org`, `.byte`, `.word`, `.ds`, `.align`;
* nawiasy `[ ]` w wyrażeniach.

Wielkość liter nie ma znaczenia, więc podwójna definicja (np. `TEXT` i `text:`) jest błędem.

## Pliki kartridży

`.rom` (surowy obraz 8 KB od `$A000` albo 16 KB od `$8000`) i `.car` (nagłówek „CART”,
typ 1 lub 2). Inne typy `.car` (z przełączaniem banków) dają czytelny błąd i przyjdą
w etapie 4.

## Testy

`cargo test -p maszyna-atari -p maszyna-core --features maszyna-core/atari`:

* czas klatki i VBI;
* display lista z tekstem i graczami;
* timery i ton POKEY;
* asembler 6502;
* system bez kartridża (napis na ekranie);
* tryb dziesiętny 6502;
* pliki `.car`;
* kartridż testowy: ruch gracza, wynik BCD na ekranie, paski DLI, dźwięk po przycisku,
  kolizja ze ścianą.

## Ograniczenia etapu 1

* Tylko NTSC.
* Bez dysku i magnetofonu (SIO), bez edytora ekranowego i CIO, bez BASIC-a Atari.
* Gry, które wołają procedury ROM Atari spoza tablicy skoków, nie zadziałają.
* Wiosła (POT) zwracają stałą wartość.
