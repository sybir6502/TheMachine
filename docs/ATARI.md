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
| 3 | prawdziwe kartridże 8 i 16 KB: AltirraOS i Altirra BASIC, klawiatura, kartridż 16 KB | **gotowy** |
| 4 | pliki `.xex` (kod w RAM) i kartridże z przełączaniem banków (XEGS, MegaCart) | **gotowy** |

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
START/SELECT/OPTION, klawiatura PC to klawiatura Atari (litery, cyfry, znaki, Return,
Backspace, Shift i Ctrl, CapsLock), **Esc** kończy.
Bez pliku (`atari2m play`) startuje sam system: pod AltirraOS ekran edytora, pod
systemem Maszyny (`--os maszyna`) napis „BRAK KARTRIDZA”.

Altirra BASIC jest wbudowany – zamiast pliku wystarczy `basic`:

```bash
./target/release/atari2m play basic
./target/release/atari2m compare basic --trace 2000 --frames 2000 --input '200:"10 FOR I=1 TO 10\nRUN\n"'
./target/release/atari2m side basic --trace 3000
```

Program `.xex` (format DOS) i kartridż z bankami (`.car`) uruchamia się tak samo:

```bash
./target/release/atari2m asm sw/atari/xexdemo.asm -o xexdemo.xex
./target/release/atari2m play xexdemo.xex
./target/release/atari2m compare xexdemo.xex --frames 300 --input 100:14,150:08,170:00
./target/release/atari2m compare gra.car --trace 2000 --frames 2000
```

`--os` wybiera system operacyjny: `altirra` (domyślnie, AltirraOS 3.11), `maszyna`
(mały system z tego repozytorium) albo plik z obrazem 10 KB od `$D800`.

Bez okna (do testów i zrzutów):

```bash
./target/release/atari2m play demo.rom --frames 200 --png demo.png --input 100:18,130:0a,160:00
```

Skrypt `--input` to wpisy `klatka:wartość`, rozdzielone przecinkiem, spacją lub nową
linią. `@PLIK` czyta skrypt z pliku.

| wpis | znaczenie |
|---|---|
| `100:18` | bity joysticka i konsoli (szesnastkowo): b0 góra, b1 dół, b2 lewo, b3 prawo, b4 przycisk, b5 START, b6 SELECT, b7 OPTION |
| `100:k0C`, `120:k-` | naciśnięcie klawisza o kodzie Atari `$0C` (Return; `$40` = z Shift, `$80` = z Ctrl) i puszczenie klawisza |
| `100:"RUN\n"` | tekst wpisywany od klatki 100: znak co 6 klatek (3 wciśnięty, 3 przerwy), `\n` to Return, `\"` cudzysłów, `\\` ukośnik |

![Altirra BASIC: wzorzec i Maszyna](img/atari_basic.png)

*`atari2m side basic`: program w Altirra BASIC wpisany skryptem `--input` (GRAPHICS 7,
PLOT, DRAWTO, SOUND), z lewej wzorzec, z prawej BASIC i AltirraOS przetłumaczone na 6809.
Obraz jest identyczny w każdej klatce.*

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
  * nadajnik szeregowy (SEROUT, przerwania „potrzebny bajt” i „nadawanie skończone”);
    bez podłączonych urządzeń, więc SIO kończy się przekroczeniem czasu, jak w
    prawdziwym Atari bez stacji dysków;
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
| `$FF8D` | zapis `$A5`: opróżnienie portu programu |
| `$FF8E` | zapis `$A5`: włączenie zasilania układów |
| `$FF8F` | zapis: dopisanie bajtu do portu programu (do 64 KB) |
| `$FF90-$FF93` | strony RAM Maszyny z pamięcią Atari `$0000`, `$4000`, `$8000`, `$C000` (dla DMA obrazu) |
| `$FF98-$FF9B`, `$FF9C-$FF9F` | licznik cykli i licznik klatek (odczyt) |
| `$FFA0-$FFBF` | GTIA (`$D000-$D01F`) |
| `$FFC0-$FFCF` | POKEY (`$D200-$D20F`) |
| `$FFD0-$FFDF` | ANTIC (`$D400-$D40F`) |
| `$FFE0-$FFE3` | PIA (`$D300-$D303`) |
| `$FFE4-$FFE5` | port programu (`$D100-$D101`): `$D100` – następny bajt pliku, `$D101` = 1, dopóki zostały bajty |

Przed przewidzeniem przerwania karta liczy „na sucho” na kopii ANTIC-a, ile cykli
procesora zostało do najbliższego zbocza NMI (DLI, VBI), IRQ timera POKEY albo przyjęcia
klawisza – z cyklami zabieranymi przez DMA i czekaniem po `WSYNC`.

## System operacyjny

Kartridże korzystają z wektorów, rejestrów-cieni i procedur systemu Atari. ROM-u Atari
nie można rozpowszechniać, więc są dwa wolne systemy (opcja `--os`):

* **AltirraOS 3.11** (domyślny) – pełny zamiennik systemu Atari 400/800 autorstwa
  Avery'ego Lee (edytor ekranowy, CIO, SIO, procedury matematyczne, zestaw znaków).
  Razem z nim w repozytorium jest **Altirra BASIC** (kartridż 8 KB). Oba pliki
  (`crates/maszyna-atari/roms/`) pochodzą ze źródeł emulatora atari800 i mają wolną
  licencję (kopiowanie i modyfikacja dozwolone z zachowaniem noty o prawach autorskich,
  szczegóły w `roms/README.md`).
* **System Maszyny** (`--os maszyna`, `crates/maszyna-atari/src/os.asm`, asemblowany
  przy budowie) – mały system napisany od zera, opisany niżej.

Tłumacz dostaje od systemu punkty wejścia: procedury wpisane do wektorów w RAM
(`VDSLST`…`CDTMA2`, `DOSVEC`, `DOSINI`). Odczytuje je z RAM wzorca po starcie systemu
bez kartridża, więc działa to z każdym systemem.

Własny system Maszyny robi to, czego potrzebuje typowy kartridż:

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

**Zapis do pamięci obrazu.** ANTIC czyta pamięć sam, w chwili rysowania linii, a 6502
zapisuje w określonym cyklu rozkazu. Przetłumaczony segment najpierw przesuwa czas o
wszystkie swoje cykle, a potem wykonuje kod – zapis do pamięci ekranu mógłby więc trafić
do linii, która powinna jeszcze pokazać starą wartość. Dlatego na Atari zapis do RAM
(adres bezwzględny od `$0400`, indeksowany albo przez wskaźnik) zamyka segment: czas
sprzed zapisu mija przed nim, a cykle samego rozkazu dochodzą w następnym oknie, jak
przy dostępie do układów. Strona zerowa, stos i zmienne systemu (`$0000-$03FF`) nie
dzielą segmentów.

**Wyniki** (300 klatek kartridża testowego z ruchem joysticka; BASIC: wpisanie i
uruchomienie programu z `FOR`/`PRINT`/`SQR`, 1600 klatek):

| | kartridż testowy, system Maszyny | kartridż testowy, AltirraOS | Altirra BASIC + AltirraOS |
|---|---|---|---|
| tłumaczenie | 118 bloków, 511 rozkazów 6502, 1 bank | 828 bloków, 2468 rozkazów, 6 banków | 1952 bloki, 5267 rozkazów, 13 banków (z `--trace`: 2162 bloki, 14 banków) |
| zgodność | 300/300 klatek, wszystkie NMI i dostępy do układów | to samo | 1600/1600 klatek, 1583/1583 NMI, 60 176 dostępów do układów |
| taktowanie 6809 (średnio) | ok. 4,5 MHz | ok. 5 MHz | ok. 5,2 MHz (z `--trace`: 3,2 MHz) |

Rysowanie w BASIC-u (GRAPHICS 7, `PLOT`/`DRAWTO`) wymaga chwilowo nawet ok. 25 MHz,
średnio ok. 9 MHz.

Przy `maszyna run` bez `--mhz` Maszyna dostaje tyle cykli 6809, ile trzeba, a czas
płynie według zegara karty (59,9 klatki na sekundę).

## Pliki `.xex`

Plik wykonywalny DOS-a: segmenty `początek, koniec, dane` (nagłówek `$FFFF` przed
pierwszym), `INITAD` (`$02E2`) wołany po segmencie, który go ustawił, `RUNAD` (`$02E0`)
na końcu. Nie ma tu stacji dysków ani DOS-u, więc plik leży w **porcie programu** karty
Atari: `$D100` daje kolejny bajt, `$D101` = 1, dopóki zostały bajty (na Maszynie
biblioteka wpisuje plik do karty przez `$FF8D`/`$FF8F` przed startem). Ładuje go mała
ładowarka 6502 dopisana do AltirraOS w wolne miejsce ROM (`$F315`, 217 bajtów `$FF`) i
wołana zamiast startu z dyskietki: kopiuje segmenty, po każdym woła `INITAD`, na końcu
ustawia `DOSVEC` na `RUNAD` (domyślnie początek pierwszego segmentu), więc system po
starcie skacze do programu jak po wczytaniu przez DOS. Pliki `.xex` działają tylko
z AltirraOS 3.11 (domyślny system); segmenty muszą leżeć w RAM (do `$BFFF`).

`atari2m asm PLIK.asm -o PLIK.xex` składa plik z segmentów w kolejności `.org` (także
bez `-o`, gdy program ma bajty poniżej `$8000`). Przykład: `sw/atari/xexdemo.asm`
(segment INIT, wydruk przez CIO, licznik BCD przez `(SAVMSC),Y`, kod samomodyfikujący
się, joystick i dźwięk).

**Kod w RAM.** Tłumacz dostaje bajty wczytywane z pliku (końcowy obraz po wszystkich
segmentach) i tłumaczy kod leżący w RAM tak jak kod z ROM. RAM może się jednak zmienić:

* rozkaz zmieniany zapisem pod stały adres (`INC rozkaz+1`, `STA rozkaz+2`) wykonuje
  interpreter, a następny rozkaz zaczyna blok – kod samomodyfikujący się działa bez
  sprawdzania w czasie działania;
* każda strona 6502 z przetłumaczonym kodem w RAM (najwyżej 128) ma **znacznik
  ważności** w pamięci karty. Wejście do bloku sprawdza znaczniki jego stron
  (`TST`/`BNE`, z zachowaniem znaczników 6502); strona niezgodna z tłumaczeniem –
  blok wykonuje interpreter. Zapis do takiej strony przez wskaźnik albo z indeksem idzie
  przez bibliotekę (`MAPWR`), która porównuje bajt z oczekiwanym i prowadzi licznik
  niezgodnych bajtów kodu strony – strona wraca do tłumaczenia, gdy kod znów jest taki
  jak przy tłumaczeniu (np. procedura skopiowana później w to samo miejsce). Strona
  ważna na starcie, gdy jej bajty kodu są zerami (RAM po włączeniu);
* tablica skoków dynamicznych (`LOOKUP`) obejmuje całe 64 KB i dla stron niezgodnych
  odsyła do interpretera.

## Kartridże z przełączaniem banków

| typ `.car` | kartridż | okno przełączane | uwagi |
|---|---|---|---|
| 1, 2 | 8 / 16 KB | – | |
| 12-14, 23-25 | XEGS 32 KB - 1 MB | 8 KB `$8000-$9FFF` | ostatni bank na stałe w `$A000-$BFFF` |
| 33-38 | XEGS z wyłączaniem 32 KB - 1 MB | jak XEGS | bit 7 wyłącza kartridż (RAM) |
| 26-32 | MegaCart 16 KB - 1 MB | 16 KB `$8000-$BFFF` | bit 7 wyłącza kartridż |

Bank wybiera zapis pod dowolny adres `$D500-$D5FF` (numer = wartość & (banki-1)), po
włączeniu jest bank 0. Wzorzec przełącza w ostatnim cyklu rozkazu zapisu (jak przy
dostępie do układów).

**Na Maszynie** okno 2 pokazuje 16 KB `$8000-$BFFF` aktualnego banku: dla XEGS obraz
„bank k + ostatni bank”, dla MegaCart sam bank (bank 0 to zwykła strona kartridża,
dla każdego następnego jest osobna strona). Wyłączony kartridż to strona RAM.
Procedura `RT_CCTL` zmienia stronę w oknie 2 i stronę DMA karty (`$FF92`), więc ANTIC
czyta znaki i dane z właściwego banku.

**Tłumaczenie.** Kod poza oknem (system, ostatni bank XEGS) to program główny, a każdy
bank ma własny program: osobną analizę obrazu „okno = ten bank” i etykiety
z przyrostkiem banku (`L8000K2`). Wejściami banku są skoki z programu głównego do okna,
wektory kartridża i wskazówki z przebiegu wzorca (`--trace` zbiera je według banku);
skoki z banku poza okno są wejściami programu głównego (powtarzane, aż się ustali).
Skok między programami idzie przez `RT_GOTO` (tablica skoków bieżącego banku, bez bloku
– interpreter). `LOOKUP` dla adresu w oknie bierze tablice skoków bieżącego banku;
banki bez kodu (same dane) mają wspólne puste tablice. Zapis pod `$D5xx` (i zapis do
RAM pod kartridżem, który można wyłączyć) wykonuje interpreter – przełącza bank w
dokładnym cyklu, a dalej szuka bloku już w nowym banku, więc działa także przełączanie
z kodu leżącego w oknie (dalszy ciąg w innym banku). `JMP (wsk)` ze wskaźnikiem
w oknie jest zawsze skokiem dynamicznym.

Pamięć: duże kartridże potrzebują więcej niż 1 MB RAM Maszyny (do 4 MB);
`atari2m translate` podaje właściwe `--ram`, a program ładujący dysku sprawdza, czy
pamięci starczy.

## Pliki kartridży

`.rom` (surowy obraz 8 KB od `$A000` albo 16 KB od `$8000`) i `.car` (nagłówek „CART”,
typy z tabeli wyżej). Kartridż 16 KB zajmuje `$8000-$BFFF`; jego dane (np. display lista
i tekst) ANTIC czyta prosto z kartridża, także po tłumaczeniu. Kartridż z bankami musi
być plikiem `.car` (surowy obraz większy niż 16 KB nie mówi, jaki to typ).

## Testy

`cargo test -p maszyna-atari -p maszyna-core --features maszyna-core/atari`:

* tłumaczenie identyczne ze wzorcem: system Maszyny bez kartridża (120 klatek),
  kartridż testowy (300 klatek), kartridż 16 KB z display listą w dolnej połówce,
  AltirraOS bez kartridża (90 klatek) i Altirra BASIC z programem wpisanym skryptem
  (420 klatek, wynik `1 4 9` na ekranie);
* `.xex`: `xexdemo` (200 klatek z joystickiem) i kod w RAM, który się zmienia (segment
  INIT nadpisany przez program, zmiana kodu przez wskaźnik – strona traci i odzyskuje
  zgodność, procedura kopiowana w czasie działania);
* kartridże z bankami: XEGS 32 KB i XEGS z wyłączaniem (kod w trzech bankach, znaki
  z okna zmieniane w środku klatki, przełączenie banku z kodu w oknie), XEGS 512 KB
  (64 banki, ponad 1 MB RAM Maszyny), MegaCart 64 KB (ten sam kod główny w każdym
  banku, procedura w RAM wyłącza kartridż i pisze RAM pod nim) – bez wskazówek i
  z `--trace`;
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
* pliki `.car` (także banki XEGS i wyłączanie) i `.xex` (segmenty, ładowarka mieści się
  w AltirraOS);
* kartridż testowy: ruch gracza, wynik BCD na ekranie, paski DLI, dźwięk po przycisku,
  kolizja ze ścianą.

## Ograniczenia

* Tylko NTSC.
* Pliki `.xex` tylko z AltirraOS 3.11; segmenty tylko w RAM `$0000-$BFFF` (bez
  ładowania pod system ani rozszerzonej pamięci 130XE), plik do 64 KB. Programy,
  które same czytają dalsze dane przez SIO (wieloczęściowe), nie wczytają ich.
* Kod w RAM poza plikiem `.xex` (np. rozpakowany albo wczytany później) wykonuje
  interpreter; najwyżej 128 stron 6502 z przetłumaczonym kodem w RAM.
* Kartridże z bankami: typy XEGS, XEGS z wyłączaniem i MegaCart (bez innych schematów,
  np. OSS, SpartaDOS X, Williams, AtariMax). XEGS 1 MB i MegaCart 1 MB mieszczą się
  w 4 MB Maszyny tylko wtedy, gdy kod leży w części banków. Kod w RAM pod wyłączonym
  kartridżem i zapisy tam wykonuje interpreter.
* Duże programy (BASIC) potrzebują szybkiej Maszyny: średnio 5–9 MHz, chwilami więcej.
  `--trace N` (wskazówki z przebiegu wzorca) zmniejsza udział interpretera.
* Nieudokumentowane `RRA`/`ISC` w trybie dziesiętnym liczą binarnie (wzorzec tak samo).
* Stos 6502 zawijany przez `$0100`/`$01FF` nie jest obsługiwany (jak na NES-ie).
* Kod wykonywany z obszaru rejestrów układów czyta je bez dokładnego czasu.
* Bez stacji dysków i magnetofonu: SIO kończy się przekroczeniem czasu (BASIC nie
  zapisze ani nie wczyta programu). Odbiornik szeregowy POKEY-a nie jest zrobiony.
* System Maszyny (`--os maszyna`) nie ma edytora ekranowego ani CIO; gry wołające
  procedury ROM spoza tablicy skoków działają tylko z AltirraOS.
* Wiosła (POT) zwracają stałą wartość.
