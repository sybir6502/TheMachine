# Kartridże Atari 800 na Maszynie

*Wersja angielska: [en/ATARI.md](en/ATARI.md).*

Cel jest taki sam jak przy NES-ie ([NES.md](NES.md)): `atari2m` bierze **kod binarny**
kartridża Atari 800 i robi z niego dysk startowy Maszyny z kodem 6502 przetłumaczonym
na 6809. Sprzęt Atari daje opcjonalna **karta Atari** Maszyny (układy w stylu ANTIC,
GTIA, POKEY i PIA). Wynik jest sprawdzany klatka po klatce z wzorcowym emulatorem.

Prace idą etapami:

| etap | zakres | stan |
|---|---|---|
| 1 | karta Atari, wzorcowy emulator, własny system operacyjny, kartridż testowy | **gotowy** |
| 2 | tłumacz 6502 → 6809 uogólniony z NES-a, `atari2m translate` / `compare` / `side` | **gotowy** |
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

### Tłumaczenie na Maszynę

```bash
./target/release/atari2m translate demo.rom --name demo           # dysk w bibliotece
./target/release/maszyna run --disk demo --video --ram 1024 --sound  # w monitorze: B
./target/release/atari2m compare demo.rom --frames 300 --input 100:18,130:0a,160:00
./target/release/atari2m side demo.rom                             # wzorzec i Maszyna obok siebie
```

`translate -o PLIK.img` zapisuje obraz dysku zamiast do biblioteki, `--listing PLIK.asm`
zapisuje wygenerowany kod 6809. Bez pliku kartridża tłumaczony jest sam system.

W `maszyna run` strzałki to joystick, X/Z/Spacja to przycisk, Enter to START, a Shift/Tab
to SELECT. W `atari2m side` sterowanie jest takie jak w `play`.

![Wzorzec i Maszyna obok siebie](img/atari_side.png)

*`atari2m side`: z lewej wzorzec, z prawej kartridż testowy przetłumaczony na 6809 i
uruchomiony na Maszynie z kartą Atari. Obraz jest identyczny w każdej klatce.*

## Karta Atari (`maszyna-core`, cecha `atari`)

Karta liczy czas wirtualny w cyklach 6502 (1,79 MHz, NTSC), tak jak karta NES.
Ten sam kod układów działa we wzorcowym emulatorze i na szynie Maszyny.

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

### Karta w przestrzeni Maszyny

Kartę włącza `SYSCTL` b2 (`$FF00`). Wtedy przesłania ROM i RAM pod tymi adresami:

| adresy | znaczenie |
|---|---|
| `$FC00-$FDFF` | 512 B pamięci karty: zmienne biblioteki tłumacza i stos 6809 (wspólne dla wszystkich banków kodu) |
| `$FE00-$FEFF` | port czasu (jak w karcie NES): odczyt `$FE00+n` – okno czasu dla `n` cykli (`n` < `$80`; karta odpowiada `RTS` albo, gdy w tym czasie może przyjść przerwanie, `JMP` do trybu dokładnego), `$FE80-$FEBF` – pętla czekania, `$FEC0-$FEDF` – krok, `$FEE0-$FEFF` – krok i sprawdzenie przerwań |
| `$FF88` | b0 = okno Maszyny pokazuje obraz Atari |
| `$FF89` | znacznik I procesora 6502 (IRQ zablokowane) |
| `$FF8A-$FF8B` | adres wejścia do trybu dokładnego |
| `$FF8C` | zapis ≠ 0: dodatkowy cykl (przekroczenie strony) |
| `$FF8E` | zapis `$A5`: włączenie zasilania układów |
| `$FF90-$FF93` | strony RAM Maszyny z pamięcią Atari `$0000`, `$4000`, `$8000`, `$C000` (dla DMA obrazu) |
| `$FF98-$FF9B`, `$FF9C-$FF9F` | licznik cykli i licznik klatek (odczyt) |
| `$FFA0-$FFBF` | GTIA (`$D000-$D01F`) |
| `$FFC0-$FFCF` | POKEY (`$D200-$D20F`) |
| `$FFD0-$FFDF` | ANTIC (`$D400-$D40F`) |
| `$FFE0-$FFE3` | PIA (`$D300-$D303`) |

Przed przewidzeniem przerwania karta liczy „na sucho” na kopii ANTIC-a, ile cykli
procesora zostało do najbliższego zbocza NMI (DLI, VBI), IRQ timera POKEY albo przyjęcia
klawisza – z cyklami zabieranymi przez DMA i czekaniem po `WSYNC`.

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

Interpreter 6502 z tłumacza NES ma włączany tryb dziesiętny (`ADC`/`SBC`
po `SED`, jak w NMOS 6502). Do tego dochodzą karta Atari, system i kartridż. Ten sam
emulator jest wzorcem dla `compare` i `side`.

W skrzynce jest też prosty asembler 6502 (`asm6502.rs`). Asembluje system i programy
testowe (`atari2m asm`). Składnia:

* `etykieta:` oraz lokalne `@nazwa`;
* `NAZWA = wyrażenie`;
* dyrektywy `.org`, `.byte`, `.word`, `.ds`, `.align`;
* nawiasy `[ ]` w wyrażeniach.

Wielkość liter nie ma znaczenia, więc podwójna definicja (np. `TEXT` i `text:`) jest błędem.

## Tłumacz 6502 → 6809

Tłumacz z `nes2m` jest uogólniony: platformę (NES albo Atari) opisuje `Target`
(`crates/maszyna-nes/src/translate/target.rs`) – obraz pamięci stałej, położenie RAM,
rejestry układów i ich odpowiedniki w przestrzeni Maszyny, położenie zmiennych biblioteki
i tryb dziesiętny. Reszta (analiza kodu, okna czasu, tryb dokładny, interpreter, banki
kodu, skoki dynamiczne) jest wspólna i opisana w [NES.md](NES.md).

**Pamięć na Maszynie.** Okna 0–2 trzymają pamięć Atari `$0000-$BFFF` pod tymi samymi
adresami (strony 8, 9, 10), więc dostęp 6502 do RAM i kartridża to zwykły rozkaz 6809.
System operacyjny Atari (`$C000-$FFFF`) leży w stronie 11, poza oknami: jego dane i
wektory czyta biblioteka, na chwilę włączając tę stronę w oknie 2. Przetłumaczony kod
(także systemu) i biblioteka są w bankach od strony 12, w oknie 3 (`$C000-$FBFF`, każdy
bank ma własną kopię biblioteki, ok. 12 KB, na kod zostaje ok. 3 KB). Do 24 banków.

**Rejestry układów** pod stałym adresem stają się dostępem do karty w dokładnym cyklu
(jak na NES-ie); przez wskaźnik – przez bibliotekę (`IORD`/`IOWR`).

**Tryb dziesiętny.** Tłumacz śledzi w bloku znacznik D (`SED`, `CLD`; po `PLP` i na
początku bloku – nieznany). Przy znanym D=0 `ADC`/`SBC` to zwykłe `ADCA`/`SBCA`, przy D=1
– procedury biblioteki `RT_ADCD`/`RT_SBCD` (semantyka NMOS: N i V z wyniku pośredniego,
Z z sumy binarnej; przy `SBC` znaczniki jak w trybie binarnym). Przy nieznanym D kod
sprawdza znacznik w czasie działania. Programy bez `SED` nie płacą nic. Interpreter
(tryb dokładny) też liczy dziesiętnie.

**Wejścia do kodu.** Oprócz wektorów 6502 i skoków widocznych w kodzie tłumacz dostaje
procedury systemu wołane przez wektory w RAM (`VDSLST`, `VVBLKI`...) oraz adresy, które
program wpisuje stałymi do wektorów systemu (`LDA #<p / STA VDSLST / LDA #>p /
STA VDSLST+1`, `LDY #<p / LDX #>p / JSR SETVBV`). Dzięki temu procedury DLI i VBI
kartridża są tłumaczone bez śladu wzorcowego. `--trace N` dokłada wejścia z przebiegu
wzorca (wykonane rozkazy, cele skoków dynamicznych, rozkazy sięgające do układów).

**Wyniki** (kartridż testowy, 300 klatek, z ruchem joysticka):

| | |
|---|---|
| tłumaczenie | 118 bloków, 511 rozkazów 6502 → 2952 B kodu 6809, 1 bank |
| zgodność | 300/300 klatek, 562/562 NMI (DLI i VBI), wszystkie dostępy do układów |
| potrzebne taktowanie 6809 | średnio ok. 4 MHz (sam system bez kartridża: ok. 4,7 MHz) |

Przy `maszyna run` bez `--mhz` Maszyna dostaje tyle cykli 6809, ile trzeba, a czas
płynie według zegara karty (59,9 klatki na sekundę).

## Pliki kartridży

`.rom` (surowy obraz 8 KB od `$A000` albo 16 KB od `$8000`) i `.car` (nagłówek „CART”,
typ 1 lub 2). Inne typy `.car` (z przełączaniem banków) dają czytelny błąd i przyjdą
w etapie 4.

## Testy

`cargo test -p maszyna-atari -p maszyna-core --features maszyna-core/atari`:

* tłumaczenie: system bez kartridża (120 klatek) i kartridż testowy (300 klatek)
  identyczne ze wzorcem;
* tryb dziesiętny po tłumaczeniu: `ADC`/`SBC` ze znanym i nieznanym D, wszystkie
  przeniesienia, znaczniki przez `PHP`;
* losowe programy 6502 w kartridżu (wszystkie stabilne rozkazy i tryby adresowania,
  losowe `SED`/`CLD`, skoki, operacje na stosie), przerywane przez NMI systemu
  w przypadkowych miejscach; liczbę programów i klatek zmieniają `MASZYNA_ATARI_RANDOM`
  (domyślnie 6) i `MASZYNA_ATARI_RANDOM_FRAMES` (domyślnie 40) – sprawdzone na 250
  programach po 40 klatek i 60 po 120;

* czas klatki i VBI;
* display lista z tekstem i graczami;
* timery i ton POKEY;
* asembler 6502;
* system bez kartridża (napis na ekranie);
* tryb dziesiętny 6502;
* pliki `.car`;
* kartridż testowy: ruch gracza, wynik BCD na ekranie, paski DLI, dźwięk po przycisku,
  kolizja ze ścianą.

## Ograniczenia

* Tylko NTSC.
* Tłumaczenie: kartridże 8 i 16 KB bez przełączania banków (prawdziwe gry – etap 3).
* Nieudokumentowane `RRA`/`ISC` w trybie dziesiętnym liczą binarnie (wzorzec tak samo).
* Stos 6502 zawijany przez `$0100`/`$01FF` nie jest obsługiwany (jak na NES-ie).
* Kod wykonywany z obszaru rejestrów układów czyta je bez dokładnego czasu.
* Bez dysku i magnetofonu (SIO), bez edytora ekranowego i CIO, bez BASIC-a Atari.
* Gry, które wołają procedury ROM Atari spoza tablicy skoków, nie zadziałają.
* Wiosła (POT) zwracają stałą wartość.
