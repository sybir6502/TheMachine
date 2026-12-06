# Gry NES na Maszynie

*Wersja angielska: [en/NES.md](en/NES.md).*

`nes2m translate` bierze **kod binarny** gry NES (plik iNES `.nes`, mapper 0 /
NROM) i tworzy **kod binarny** dla Maszyny: dysk startowy z kodem 6502 gry
przetłumaczonym na kod 6809. Źródła gry nie są do tego potrzebne. Przetłumaczona gra
działa na procesorze 6809 Maszyny, a `nes2m compare` / `nes2m side`
sprawdzają klatka po klatce, że zachowuje się dokładnie tak jak oryginał na NES-ie.

`nes2m` to osobne narzędzie (`crates/nes2m`). Grę uruchamia zwykły emulator Maszyny
(`maszyna run --video`), bo karta NES jest częścią sprzętu Maszyny. `nes2m` bez argumentów
wypisuje pomoc, a `nes2m GRA.nes` to skrót od `nes2m translate GRA.nes`.

![NES i Maszyna obok siebie](img/nes_side.png)

*`nes2m side`: z lewej wzorcowy NES (interpreter 6502), z prawej ta sama gra
przetłumaczona na 6809 i uruchomiona na Maszynie. Ten sam pad, każda klatka porównana.*

## Gry

Tłumacz jest sprawdzany na grach homebrew, których licencje pozwalają je zmieniać
i tłumaczyć. `tools/pobierz-gry-nes.sh` pobiera je do `gry-nes/` (nie są częścią
repozytorium):

| gra | autor | licencja | płytka | uwagi |
|---|---|---|---|---|
| **Thwaite** (w stylu Missile Command) | Damian Yerrick | GPL-3.0 | NROM-128, CHR-ROM | podział ekranu na duszku 0, opóźnienia odliczane w cyklach, rozpoznawanie NTSC/PAL przez liczenie cykli, tablice skoków (`JMP (wektor)` w środek rozwiniętej pętli, sztuczka z RTS), sztuczki ze stosem (`TSX`/`TXS`), muzyka Pently |
| Concentration Room | Damian Yerrick | GPL-3.0 | NROM-128 | maszyny stanów na sztuczce z RTS |
| robotfindskitten | Damian Yerrick | zlib | NROM-256, CHR-RAM | 32 KB PRG, grafika ładowana do CHR-RAM |
| openNES Snake | Sebastian Dine | zlib | NROM-128 | napisana w C (cc65): kod z kompilatora, dwa banki kodu |

Licencje GPL i zlib pozwalają tłumaczyć program; obraz dysku z przetłumaczoną grą GPL
jest utworem zależnym na tej samej licencji (źródła gier są w repozytoriach podanych
w skrypcie).

## Szybki start

```bash
./tools/pobierz-gry-nes.sh
cargo build --release
./target/release/nes2m translate gry-nes/thwaite.nes --name thwaite
./target/release/maszyna run --disk thwaite --video --sound
```

W monitorze wpisz `B`. Okno przełącza się na obraz NES (256×240).
Pad: **strzałki**, **X** = A, **Z** = B, **Enter** = Start, **Shift/Tab** = Select.

Bez `--mhz` procesor 6809 dostaje tyle cykli, ile gra potrzebuje, a tempo wyznacza zegar
NES (60,1 klatki na sekundę). Z `--mhz N` 6809 ma N MHz; gra, która potrzebuje więcej,
po prostu zwalnia (wynik jest ten sam, klatka w klatkę).

Porównanie z NES-em:

```bash
./target/release/nes2m compare gry-nes/thwaite.nes --frames 3000 --input 200:08,210:00,300:08,310:00,400:08,410:00
./target/release/nes2m side gry-nes/thwaite.nes
```

`compare` uruchamia oba komputery z tym samym ciągiem przycisków i sprawdza:

* każdą **klatkę** (numery kolorów NES wszystkich 256×240 punktów i podkreślenie kolorów),
* przy każdym **NMI**: czas wirtualny (cykl procesora), rejestry 6502 PC, A, X, Y, S,
  całe **2 KB RAM** (także bajty odkładane na stos przez przerwanie, więc i znaczniki)
  oraz sumę kontrolną próbek **dźwięku**,
* każdy **dostęp do rejestru NES** (PPU, APU, pady): cykl, adres, wartość.

Skrypt przycisków: `klatka:przyciski` szesnastkowo, od tego VBlank; bity: b0 A, b1 B,
b2 Select, b3 Start, b4 góra, b5 dół, b6 lewo, b7 prawo. `@plik` czyta skrypt z pliku.

### Wyniki

| gra | klatek | klatki identyczne | NMI identyczne | dostępy do rejestrów identyczne | 6809 dla pełnej prędkości |
|---|---|---|---|---|---|
| Thwaite (gra z losowym padem) | 8000 | 8000 | 7998/7998 | 290 340/290 340 | ok. 1,9 MHz (menu) – 3,7 MHz (intensywna gra) |
| Concentration Room | 1500 | 1500 | wszystkie | wszystkie | 1,5 MHz |
| robotfindskitten | 1500 | 1500 | wszystkie | wszystkie | 2,7 MHz |
| openNES Snake | 1500 | 1500 | wszystkie | wszystkie | 2,9 MHz |

Do tego `cargo test` tłumaczy **losowe programy 6502** (wszystkie stabilne rozkazy
oficjalne i nieudokumentowane, wszystkie tryby adresowania, odbicia RAM, zapisy do ROM,
przekroczenia stron, skoki w przód, operacje na stosie, NMI w przypadkowych miejscach;
co drugi program odblokowuje też IRQ licznika ramek APU losowymi `CLI`/`SEI`, a jego
obsługa potwierdza je tylko co czwarty raz) i wymaga tej samej zgodności. Wejścia
dynamiczne pochodzą z czterokrotnie krótszego przebiegu wzorcowego, więc późniejsze
przerwania wracają w miejsca, których śledzenie nie oznaczyło. W trakcie prac
sprawdzono 300 programów
(`MASZYNA_NES_RANDOM=300 cargo test --release -p maszyna-nes --test random`).

Sam emulator wzorcowy sprawdzono niezależnie:

* interpreter 6502 przechodzi **nestest** rozkaz po rozkazie (rejestry, cykle, położenie
  PPU; `MASZYNA_NES_TESTS=katalog cargo test -p maszyna-nes --test nestest`),
* PPU zgadza się z **TetaNES** (osobny emulator w Ruście): Thwaite 600/600 klatek
  identycznych, Snake 599/599, Concentration Room 599/600, robotfindskitten 599/600
  (`tools/nes-crosscheck`).

## Jak to działa

### Karta NES

Karta graficzna Maszyny pokazuje bitmapy 320×200 w 16 stałych kolorach, a 6809 ma
2 MHz – nie narysuje programowo grafiki NES (256×240, kafelki i duszki, 25 z 64 kolorów).
Maszyna dostała więc opcjonalną kartę rozszerzeń (`maszyna-core`, `devices::nes`), jak
układy kafelkowe komputerów 8-bitowych:

* układ obrazu zgodny z **PPU 2C02** (punkt po punkcie: rejestry przewijania loopy,
  8 duszków w linii, trafienie duszka 0, przepełnienie, odbicia, paleta, podkreślenie),
* układ dźwięku zgodny z **APU 2A03** (2 prostokątne, trójkątny, szum, DMC, licznik
  ramek, nieliniowy mikser),
* dwa porty padów NES,
* **zegar wirtualny NES** (1 789 773 Hz) – niżej.

Karta jest widoczna tylko przy ustawionym bicie 1 rejestru `SYSCTL`, więc dotychczasowa
Maszyna działa bez zmian. W rdzeniu to cecha `nes`, domyślnie wyłączona (ok. 150 KB
stanu, niepotrzebnych w wersji na mikrokontroler bez gier NES); włączają ją
`maszyna-host` i `maszyna-nes`.

*Program* gry to w całości kod 6809; karta zastępuje tylko sprzęt, którego Maszyna nie
ma. Wzorcowy emulator NES w `maszyna-nes` używa tej samej karty z interpreterem 6502.

### Czas wirtualny

PPU, APU i NMI muszą widzieć dokładnie ten sam czas co na NES-ie, choć kod 6809 trwa
inną liczbę cykli. Dlatego karta liczy czas w **cyklach procesora NES**. Kod tłumaczony
dzieli się na *segmenty*; każdy zaczyna się **oknem czasu**:

```text
        JSR >$FE00+n     ; „kolejne rozkazy trwają n cykli 6502”
```

Karta odpowiada, podając procesorowi rozkaz: `RTS`, gdy w tych n cyklach nie wypada
przerwanie (czas rośnie o n), albo `JMP PRECISE`, gdy wypada (czas stoi). `JSR`/`RTS`
nie zmieniają znaczników 6809.

* Dostęp do rejestru PPU/APU kończy segment, więc następuje w dokładnie tym cyklu co
  na NES-ie (okno liczy cykle do chwili dostępu).
* Wykonane skoki warunkowe mają własne wejścia do bloku, doliczające +1/+2 cykle;
  przekroczenie strony dolicza cykl przez rejestr karty.
* **Tryb dokładny**: gdy NMI/IRQ wypada w środku segmentu, 6809 przechodzi do
  **interpretera 6502 napisanego w asemblerze 6809**, który wykonuje rozkaz po rozkazie
  i przyjmuje przerwanie po dokładnie tym samym rozkazie co 6502. Potem wraca do kodu
  tłumaczonego na najbliższym bloku. Jak 6502 wykonuje pierwszy rozkaz obsługi
  przerwania, zanim znów sprawdzi przerwania, i sprawdza je zaraz po `RTI`, które
  odblokowuje zgłoszone IRQ. `CLI` i `PLP` kończą segment, więc zgłoszone już IRQ jest
  przyjmowane tuż po nich.
* Pobranie bajtu próbki przez DMC zatrzymuje procesor na 4 cykle od razu, więc łączny
  czas nie zależy od podziału na okna.
* **Pętle czekania** (np. `lda nmis : cmp nmis : beq :-`, `bit $2002 : bpl :-` albo
  `jmp *` w grach robiących wszystko w NMI) tłumacz rozpoznaje, a karta przewija całe obroty pętli do najbliższego zdarzenia, zachowując
  fazę pętli – dlatego menu kosztują tak mało cykli 6809.

### Tłumaczenie 6502 na 6809

* Rejestry: A → A, X i Y → bajty w pamięci, S → U (`U = $0101 + S`, więc
  `PHA` = `STA ,-U`), strona zerowa NES to strona bezpośrednia 6809 (`DP = 0`), RAM NES
  leży pod tymi samymi adresami.
* Znaczniki N, Z, V, C żyją w CC 6809. Tłumacz wylicza **żywotność znaczników** w całym
  programie i chroni tylko te, które są jeszcze potrzebne (także w każdym miejscu, gdzie
  może zostać przyjęte przerwanie). Przeniesienie 6502 po odejmowaniu jest odwrotne niż
  w 6809 – tłumacz śledzi statycznie **biegunowość** C (`CMP; BCS` daje `CMPA; BLO`,
  `SEC; SBC` daje `ANDCC #$FE; SBCA`). V, niszczone przez prawie każdy rozkaz 6809, żyje
  w dokładnej kopii w pamięci, uaktualnianej przez rozkazy ustawiające V; `BVC`/`BVS`,
  `PHP`, `BRK` i przerwania biorą je stamtąd, więc V nigdy nie trzeba chronić w CC.
* Adresowanie indeksowe, pośrednie i z przekroczeniem strony, zapisy do ROM
  (ignorowane), odbicia RAM, pusta szyna i rozkazy nieudokumentowane (LAX, SAX, DCP,
  ISC, SLO, RLA, SRE, RRA, ANC, ALR, ARR, AXS, NOP-y) są tłumaczone dokładnie;
  niestabilne (XAA, AHX, …) zatrzymują Maszynę (zob. Ograniczenia).
* Odnajdywanie kodu: od wektorów po wszystkich skokach, do tego **tablice skoków**
  rozpoznane w ROM (sztuczka z RTS `lda hi,x : pha : lda lo,x : pha`, `JMP (wskaźnik)`
  wypełniany z tablicy i **silniki skoków** – procedury, które zdejmują adres powrotu
  i skaczą według tablicy adresów umieszczonej tuż za wywołującym `JSR`, jak w wielu
  grach Nintendo), opcjonalnie adresy z przebiegu wzorcowego (`--trace N`).
* Skoki dynamiczne (`RTS`, `RTI`, `JMP (ind)`) idą przez tablicę adres NES → adres 6809
  (+ bank). Stos 6502 zawiera dokładnie te same bajty co na NES-ie (adresy powrotu z
  `JSR`, ramki przerwań), więc sztuczki ze stosem działają. Adres nieprzetłumaczony
  (kod w RAM, nierozpoznana tablica) wykonuje interpreter – wynik nadal jest poprawny,
  tylko wolniejszy.
* Rozmieszczenie: kod tłumaczony leży w pamięci stałej (okno 0 za biblioteką, okno 1)
  i w **bankach kodu** – stronach 16 KB przełączanych w oknie 3; skoki między bankami
  przechodzą przez krótką procedurę zachowującą wszystkie znaczniki.

### Pamięć Maszyny w czasie gry

| okno | NROM-128 | NROM-256 |
|---|---|---|
| 0 `$0000-$3FFF` | RAM NES `$0000-$07FF`, zmienne biblioteki `$0800`, stos 6809 `$0900`, biblioteka i interpreter `$0A00`, kod stały | to samo |
| 1 `$4000-$7FFF` | kod stały | PRG `$8000-$BFFF` |
| 2 `$8000-$BFFF` | PRG (16 KB) | PRG `$C000-$FFFF` |
| 3 `$C000-$FDFF` | banki kodu | banki kodu |

Strony fizyczne od 8: strona gry, okno 1, PRG, banki, tablice skoków (NES → 6809,
4 + 2 strony), tablice odwrotne trybu dokładnego (po jednej na obszar kodu), CHR.

### Dysk startowy

Sektor 0 – zwykły nagłówek dysku startowego; od sektora 1 – mały program ładujący
(uruchamiany przez `B`), który wczytuje strony do RAM (sprawdza, czy Maszyna ma dość
pamięci), kopiuje trampolinę pod `$3F00`, przełącza MMU, wyłącza ROM, włącza kartę NES,
ładuje CHR, ustawia odbicia i uruchamia grę od wektora RESET 6502.

## Rejestry karty NES (gdy `SYSCTL` b1 = 1)

| adres | znaczenie |
|---|---|
| `$FE00-$FE7F` | okno czasu: pobranie rozkazu spod `$FE00+n` zgłasza segment n cykli; karta podaje `RTS` albo `JMP` do procedury trybu dokładnego |
| `$FE80-$FE9F`, `$FEA0-$FEBF` | pętla czekania o okresie p (na RAM / czytająca `$2002`); podaje `RTS` |
| `$FEC0-$FEDF` | krok: czas += n; podaje `RTS` |
| `$FEE0-$FEFF` | krok kończący rozkaz: czas += n, odczyt daje b7 = NMI, b6 = IRQ do przyjęcia teraz |
| `$FF80-$FF87` | rejestry PPU `$2000-$2007` |
| `$FF88` | W: b0 = obraz NES w oknie, b1 = CHR jako RAM, b2-4 = odbicia (0 poziome, 1 pionowe, 2/3 jeden ekran, 4 cztery ekrany) |
| `$FF89` | W: b0 = znacznik I procesora 6502 |
| `$FF8A-$FF8B` | W: adres procedury trybu dokładnego |
| `$FF8C-$FF8D` | W (16 bitów): starszy bajt ≠ 0 dodaje 1 cykl (przekroczenie strony) |
| `$FF8E` | W: `$A5` = włączenie zasilania NES |
| `$FF8F` | W: załaduj CHR (8 KB) ze strony fizycznej |
| `$FF90-$FF92` | W: strony fizyczne RAM NES, PRG `$8000`, PRG `$C000` (dla DMA i DMC) |
| `$FF98-$FF9F` | R: licznik cykli wirtualnych, licznik klatek |
| `$FFA0-$FFBF` | rejestry `$4000-$401F`: APU, `$4014` DMA do OAM, `$4016`/`$4017` pady |

## Narzędzia do sprawdzania tłumaczenia

| polecenie | co robi |
|---|---|
| `nes2m compare` | uruchamia oba i porównuje klatki, stan przy NMI i dostępy do rejestrów |
| `nes2m side` | okno z oboma obrazami i porównaniem na żywo (`--frames`, `--png`) |
| `cargo run -p maszyna-nes --example lockstep -- gra.nes N` | przy każdym wejściu do przetłumaczonego bloku porównuje cały stan 6502 (rejestry, znaczniki, RAM, cykl) ze wzorcem – wskazuje pierwszy błędny blok |
| `cargo run -p maszyna-nes --example profile -- gra.nes N` | na co idą cykle 6809 (procedury biblioteki, bloki) |
| `tools/nes-crosscheck` | emulator wzorcowy kontra TetaNES |

## Ograniczenia

* Tylko mapper 0 (NROM); inne mappery przełączają banki PRG/CHR i wymagają dalszej pracy.
* **Stos 6502 zawijany** przez `$0100`/`$01FF` (S poniżej 0 lub ponad $FF) nie jest
  obsługiwany – żadna działająca gra tego nie robi.
* Dostęp do rejestru NES przez wskaźnik (`(zp),Y` → `$2007`) ma dokładny czas tylko
  wtedy, gdy zobaczył go przebieg wzorcowy (`--trace`); w przeciwnym razie następuje na
  końcu swojego segmentu (biblioteka liczy takie dostępy).
* Niestabilne rozkazy nieudokumentowane zatrzymują Maszynę (jak `KIL`).
* Kod musi się zmieścić w pamięci stałej + 6 bankach po 15,5 KB (przy 512 KB RAM).
