# Mapa pamięci Maszyny 6809

*English version: [en/MEMORY_MAP.md](en/MEMORY_MAP.md)*

Ten dokument opisuje, gdzie w Maszynie leży pamięć RAM, ROM i rejestry urządzeń,
oraz jak z tej przestrzeni korzystają monitor, BASIC i programy przykładowe.
Wszystkie adresy są szesnastkowe.

## 1. Dwa poziomy pamięci

Procesor 6809 widzi tylko **64 KB** adresów (`$0000-$FFFF`). Maszyna ma znacznie więcej
RAM-u (domyślnie **512 KB**), podzielonego na **strony po 16 KB**. Układ MMU dzieli przestrzeń
procesora na **4 okna po 16 KB** i do każdego okna włącza wybraną stronę RAM.

```text
   Przestrzeń procesora (64 KB)              RAM fizyczny (512 KB = 32 strony)

   $0000 ┌──────────────────┐   MMU[0]=0      strona  0 ┌───────────┐ ← system, programy
         │ okno 0           │ ───────────────►          ├───────────┤
   $4000 ├──────────────────┤   MMU[1]=1      strona  1 │           │
         │ okno 1           │ ───────────────►          ├───────────┤
   $8000 ├──────────────────┤   MMU[2]=2      strona  2 │           │
         │ okno 2           │ ───────────────►          ├───────────┤
   $C000 ├──────────────────┤   MMU[3]=3      strona  3 │           │
         │ okno 3           │ ───────────────►          ├───────────┤
         │ ┌──────────────┐ │                 strona  4 │ obraz     │ ← karta graficzna
   $E000 │ │ ROM (8 KB)   │ │                           ├───────────┤
   $FF00 │ │ I/O          │ │                 strona  5 │ wolna     │
   $FF80 │ │ ROM          │ │                    ...    │ ...       │
   $FFFF └─┴──────────────┴─┘                 strona 31 └───────────┘
```

Po resecie okna pokazują kolejno strony 0, 1, 2 i 3, więc program, który nie dotyka MMU,
widzi zwykłe 64 KB. Zmiana numeru w rejestrze MMU od razu podmienia zawartość okna.

## 2. RAM fizyczny

| strona | adresy fizyczne | domyślnie widoczna w | przeznaczenie |
|---|---|---|---|
| 0 | `$00000-$03FFF` | okno 0 (`$0000-$3FFF`) | zmienne i stos monitora, programy od `$1000` |
| 1 | `$04000-$07FFF` | okno 1 (`$4000-$7FFF`) | dalsza część programów (BASIC: program i tablice) |
| 2 | `$08000-$0BFFF` | okno 2 (`$8000-$BFFF`) | wolna; okno 2 służy do przełączania banków |
| 3 | `$0C000-$0FFFF` | okno 3 (`$C000-$FFFF`) | RAM pod ROM-em i I/O |
| 4 | `$10000-$13FFF` | – | **pamięć obrazu** karty graficznej (rejestr `$FF41`) |
| 5-31 | `$14000-$7FFFF` | – | wolne strony dla programów (BANK, MMU) |

Rozmiar RAM ustawia opcja `maszyna run --ram KB` (od 64 KB do 4 MB, wielokrotność 16 KB).
Liczbę stron program odczyta z rejestru `$FF03`. Numer strony jest brany modulo liczba stron.

Zasady, których trzymają się monitor i programy przykładowe:

* **Okna 0 nie należy przełączać.** Leżą w nim zmienne monitora, stos procesora i sam program.
* **Okno 2 (`$8000-$BFFF`)** to miejsce na banki: program włącza tam potrzebną stronę,
  a potem przywraca poprzednią (np. BASIC robi tak przy `BANK n` i przy rysowaniu).
* **Strona 4** jest zajęta przez obraz, gdy karta graficzna pracuje. Na własne dane
  najbezpieczniej brać strony od 5 wzwyż.

## 3. Przestrzeń procesora (64 KB)

| adresy | zawartość |
|---|---|
| `$0000-$3FFF` | okno 0 → strona `MMU[0]` (po resecie 0) |
| `$4000-$7FFF` | okno 1 → strona `MMU[1]` (po resecie 1) |
| `$8000-$BFFF` | okno 2 → strona `MMU[2]` (po resecie 2) |
| `$C000-$DFFF` | okno 3 → strona `MMU[3]` (po resecie 3) |
| `$E000-$FEFF` | ROM monitora (8 KB), gdy `SYSCTL` b0 = 1 (po resecie); inaczej RAM okna 3 |
| `$FF00-$FF7F` | **rejestry urządzeń** – zawsze, przesłaniają ROM i RAM |
| `$FF80-$FFFF` | ROM (w tym wektory przerwań `$FFF0-$FFFF`), gdy ROM jest włączony |
| `$FE00-$FEFF`, `$FF80-$FFBF` | **karta NES**, gdy `SYSCTL` b1 = 1 (przesłania ROM i RAM; patrz [NES.md](NES.md)) |
| `$FC00-$FEFF`, `$FF80-$FFEF` | **karta Atari**, gdy `SYSCTL` b2 = 1 (przesłania ROM i RAM; patrz [ATARI.md](ATARI.md#karta-w-przestrzeni-maszyny)) |

Zapisy pod adresy ROM-u trafiają do RAM-u leżącego pod spodem. Po wyłączeniu ROM-u
(`SYSCTL` = 0) cały obszar `$E000-$FFFF` poza I/O jest RAM-em i program musi sam
umieścić wektory przerwań pod `$FFF0-$FFFF`.

## 4. Strona 0 według monitora

| adresy | rozmiar | przeznaczenie |
|---|---|---|
| `$0000-$00FF` | 256 B | wolne – strona bezpośrednia (DP) dla programów |
| `$0100-$010B` | 12 B | wektory przerwań w RAM (tabela niżej) |
| `$0110-$011D` | 14 B | zmienne monitora (bufor liczby, ostatni adres `D`, licznik, LBA…) |
| `$0120-$012B` | 12 B | zmienne deasemblera (polecenie `U`) |
| `$0130-$014F` | 32 B | tekst argumentu deasemblera |
| `$0150-$017F` | 48 B | zmienne monitora: przerwanie (Ctrl+B, `C`), przewijanie strzałkami, historia `U` |
| `$0180-$01FF` | 128 B | wolne |
| `$0200-$02FF` | 256 B | bufor linii wpisywanej w monitorze |
| `$0300-$04FF` | 512 B | bufor sektora dysku (polecenie `B`) |
| `$0500-$07FF` | 768 B | stos procesora S (szczyt `$0800`, rośnie w dół) |
| `$0800-$0FFF` | 2 KB | wolne |
| `$1000-$3FFF` | 12 KB | programy użytkownika (zalecany adres startu `$1000`); dalej okno 1 |

### Wektory przerwań

Procesor pobiera adres obsługi z ROM-u (`$FFF2-$FFFF`). Obsługa w ROM-ie skacze dalej
przez wektor w RAM-ie, więc program może podmienić obsługę przerwania, wpisując własny adres:

| przerwanie | wektor w ROM | wektor w RAM | domyślna obsługa |
|---|---|---|---|
| SWI3 | `$FFF2` | `$0100` | `RTI` |
| SWI2 | `$FFF4` | `$0102` | `RTI` |
| FIRQ | `$FFF6` | `$0104` | `RTI` |
| IRQ | `$FFF8` | `$0106` | `RTI` |
| SWI | `$FFFA` | `$0108` | wypisanie rejestrów i przejście do monitora (`C` wznawia) |
| NMI | `$FFFC` | `$010A` | Ctrl+B: `STOP`, rejestry, monitor (`C` wznawia) |
| RESET | `$FFFE` | – | start monitora (`$F021`) |

Przykład: demo i program `sw/timer.asm` wpisują pod `$0106` adres własnej obsługi IRQ,
a przy wyjściu przywracają poprzednią wartość.

## 5. ROM monitora (`$E000-$FFFF`)

| adresy | zawartość |
|---|---|
| `$E000-$E206` | przerwanie programu (Ctrl+B, SWI), polecenie `C`, przewijanie strzałkami, linie `D` i `U` |
| `$E207-$E40A` | tekst pomocy |
| `$E40B-$EFFF` | wolne (ok. 3 KB, wypełnione `$FF`) |
| `$F000-$F020` | **tablica skoków API** (stałe adresy, tabela niżej) |
| `$F021-$F4B2` | start (`RESET`), polecenia monitora, wejście/wyjście, obsługa przerwań |
| `$F4B3-$F5B6` | teksty (powitanie, komunikaty) |
| `$F5B7-$F954` | deasembler (polecenie `U`) |
| `$F955-$FC90` | tablice deasemblera: kody rozkazów i mnemoniki |
| `$FC91-$FEFF` | wolne (623 B, wypełnione `$FF`) |
| `$FF00-$FF7F` | niewidoczne – w tym miejscu są rejestry urządzeń |
| `$FF80-$FFEF` | wolne |
| `$FFF0-$FFFF` | wektory przerwań i RESET |

Dokładne granice wewnątrz ROM-u mogą się przesunąć przy zmianach monitora.
Stałe pozostają tylko tablica API pod `$F000` i wektory pod `$FFF0`.

### API monitora

Programy wywołują procedury monitora przez `JSR` pod stały adres (plik `sw/rom.inc`):

| adres | nazwa | działanie |
|---|---|---|
| `$F000` | WARM | powrót do monitora |
| `$F003` | GETC | czekaj na znak → A |
| `$F006` | PUTC | wyślij znak z A |
| `$F009` | PUTS | wypisz napis spod X (zakończony 0) |
| `$F00C` | PUTHEX | A szesnastkowo |
| `$F00F` | CRLF | nowa linia |
| `$F012` | CHKC | C=1 i A=znak, jeśli jakiś czeka |
| `$F015` | DREAD | sektor D (LBA) → pamięć od X; C=1 błąd |
| `$F018` | DWRITE | pamięć od X → sektor D; C=1 błąd |
| `$F01B` | GETLINE | linia do bufora X, maks. B znaków → B = długość |
| `$F01E` | PUTHEX4 | D szesnastkowo |

## 6. Rejestry urządzeń (`$FF00-$FF7F`)

Nieużywane adresy z tego obszaru zwracają przy odczycie `$FF`, a zapis do nich nic nie robi.

### System i MMU

| adres | R/W | nazwa | znaczenie |
|---|---|---|---|
| `$FF00` | R/W | SYSCTL | b0 = ROM włączony, b1 = karta NES widoczna (`$FE00-$FEFF`, `$FF80-$FFBF`), b2 = karta Atari widoczna (`$FC00-$FEFF`, `$FF80-$FFEF`) |
| `$FF01` | W | EXIT | zatrzymanie emulatora z kodem wyjścia = zapisana wartość |
| `$FF02` | R | ID | `'M'` – identyfikator Maszyny |
| `$FF03` | R | PAGES | liczba stron RAM po 16 KB (0 = 256) |
| `$FF08` | R/W | MMU0 | strona RAM w oknie 0 (`$0000-$3FFF`) |
| `$FF09` | R/W | MMU1 | strona RAM w oknie 1 (`$4000-$7FFF`) |
| `$FF0A` | R/W | MMU2 | strona RAM w oknie 2 (`$8000-$BFFF`) |
| `$FF0B` | R/W | MMU3 | strona RAM w oknie 3 (`$C000-$FFFF`) |

### Terminal znakowy

| adres | R/W | znaczenie |
|---|---|---|
| `$FF10` | R | status: b0 = znak odebrany, b1 = nadajnik wolny, b7 = przerwanie zgłoszone |
| `$FF11` | R/W | odczyt: odebrany znak; zapis: znak do wysłania |
| `$FF12` | R/W | sterowanie: b0 = przerwanie IRQ przy odebraniu znaku |

### Dysk (4 napędy)

| adres | R/W | znaczenie |
|---|---|---|
| `$FF20` | R/W | zapis: rozkaz; odczyt: status (b7 = nośnik w napędzie, b6 = błąd, b0 = dane w buforze) |
| `$FF21-$FF23` | R/W | numer sektora LBA (24 bity, najstarszy bajt pierwszy) |
| `$FF24` | R/W | port danych bufora sektora (transfer bajt po bajcie) |
| `$FF25-$FF26` | R/W | adres DMA (adres procesora, tłumaczony przez MMU) |
| `$FF27-$FF29` | R | pojemność wybranego napędu w sektorach |
| `$FF2A` | R/W | wybrany napęd 0-3 |
| `$FF2B` | R | kod błędu ostatniej operacji (0 = brak) |

Rozkazy i kody błędów opisuje [ARCHITEKTURA.md](ARCHITEKTURA.md#rejestry-io).

### Zegar 50 Hz

| adres | R/W | znaczenie |
|---|---|---|
| `$FF30` | R/W | zapis: b0 = przerwanie IRQ co tyknięcie; odczyt: b7 = było tyknięcie (odczyt kasuje), b0 = IRQ włączone |
| `$FF31` | R | licznik tyknięć modulo 256 |

### Zegar czasu rzeczywistego

Data i godzina (UTC) liczone w cyklach procesora, od 2000-01-01 do 2135 roku. Reset Maszyny
nie zmienia zegara. Na PC emulator ustawia go przy starcie z zegara komputera. Na Pico po
włączeniu zasilania zegar nie jest ustawiony, więc trzeba go ustawić programem (np. LOG pyta
o datę i godzinę).

| adres | R/W | znaczenie |
|---|---|---|
| `$FF32` | R/W | zapis: 1 = zatrzaśnij bieżący czas w `$FF33-$FF3A`, 2 = ustaw zegar z `$FF33-$FF39`; odczyt: b0 = zegar ustawiony |
| `$FF33` | R/W | sekunda 0-59 |
| `$FF34` | R/W | minuta 0-59 |
| `$FF35` | R/W | godzina 0-23 |
| `$FF36` | R/W | dzień 1-31 |
| `$FF37` | R/W | miesiąc 1-12 |
| `$FF38-$FF39` | R/W | rok (starszy bajt pierwszy) |
| `$FF3A` | R | dzień tygodnia (0 = niedziela) |

Odczyt: zapisz 1 do `$FF32`, potem odczytaj rejestry (zatrzaśnięte, więc spójne).
Ustawienie: zapisz 1 do `$FF32` (bieżące wartości), zmień wybrane rejestry, zapisz 2 do `$FF32`.

### Port szeregowy AUX

Port do urządzeń zewnętrznych, np. do sterowania radiem przez CAT
([LOG.md](LOG.md), moduł `sw/pascal/ft817.inc`). Na PC emulator łączy go z portem
szeregowym komputera, z połączeniem TCP albo z symulatorem radia (`maszyna run --aux`).
Na Pico to UART1 na pinach GP4 (TX) i GP5 (RX). Odebrane bajty czekają w kolejce
(64 bajty).

| adres | R/W | znaczenie |
|---|---|---|
| `$FF54` | R/W | odczyt: b0 = bajt czeka, b1 = można wysyłać, b7 = port podłączony; zapis 1 = wyczyść odebrane |
| `$FF55` | R/W | odczyt: odebrany bajt (zdejmuje go z kolejki); zapis: bajt do wysłania |
| `$FF56` | R/W | prędkość w jednostkach 1200 b/s: 4 = 4800, 8 = 9600 (po starcie), 32 = 38400 |

### Karta graficzna

| adres | R/W | znaczenie |
|---|---|---|
| `$FF40` | R/W | tryb: 0 wyłączony, 1 tekst 40×25, 2 grafika 320×200 / 4 kolory, 3 grafika 160×200 / 16 kolorów |
| `$FF41` | R/W | strona RAM z obrazem (po resecie 4) |
| `$FF42` | R/W | kolor ramki 0-15 |
| `$FF43` | R/W | b0 = przerwanie IRQ na początku każdej klatki |
| `$FF44` | R | b7 = nowa klatka (odczyt kasuje) |
| `$FF45` | R | licznik klatek (50 na sekundę) |
| `$FF46-$FF49` | R/W | PAL0-PAL3: kolory 0-15 dla trybu 2 |
| `$FF4A` | R/W | kursor tekstowy: kolumna |
| `$FF4B` | R/W | kursor tekstowy: wiersz |
| `$FF4C` | R/W | b0 = kursor widoczny (miga) |

### Klawisze, pamięć ustawień i dźwięk

| adres | R/W | znaczenie |
|---|---|---|
| `$FF50` | R | stan klawiszy (1 = wciśnięty teraz): b0 ←, b1 →, b2 ↑, b3 ↓, b4 spacja |
| `$FF52` | R/W | pamięć ustawień: numer bajtu 0-63 |
| `$FF53` | R/W | pamięć ustawień: wartość bajtu (numer rośnie o 1 po każdym dostępie) |
| `$FF60` | R/W | dźwięk: numer rejestru układu zgodnego z AY-3-8912 (0-15) |
| `$FF61` | R/W | dźwięk: zawartość wybranego rejestru |
| `$FF70-$FF7C` | R/W | kontroler sieci: status/rozkaz, wynik, stacja, port, DMA, długość, odebrany pakiet; opis w [SIEC.md](SIEC.md) |

Rejestry układu dźwiękowego opisuje [ARCHITEKTURA.md](ARCHITEKTURA.md#dźwięk), a zawartość
pamięci ustawień (numer stacji, nazwa sieci) – [SIEC.md](SIEC.md#1-pamięć-ustawień-gotowe).

### Mapa całego obszaru I/O

```text
$FF00-$FF03  system      $FF30-$FF3A  zegary          $FF60-$FF61  dźwięk
$FF04-$FF07  wolne       $FF3B-$FF3F  wolne           $FF62-$FF6F  wolne
                                                      $FF70-$FF7C  sieć
                                                      $FF7D-$FF7F  wolne
$FF08-$FF0B  MMU         $FF40-$FF4C  karta graficzna
$FF0C-$FF0F  wolne       $FF4D-$FF4F  wolne
$FF10-$FF12  terminal    $FF50        klawisze
$FF13-$FF1F  wolne       $FF51        wolne
$FF20-$FF2B  dysk        $FF52-$FF53  pamięć ustawień
$FF2C-$FF2F  wolne       $FF54-$FF56  port AUX

przy SYSCTL b1 = 1: $FE00-$FEFF port czasu karty NES, $FF80-$FFBF rejestry karty NES
(PPU, sterowanie, APU i pady) – szczegóły w NES.md
przy SYSCTL b2 = 1: $FC00-$FDFF pamięć karty Atari, $FE00-$FEFF jej port czasu,
$FF80-$FFEF rejestry karty Atari (sterowanie, GTIA, POKEY, ANTIC, PIA) – szczegóły w ATARI.md
```

## 7. Pamięć obrazu (strona 4)

Obraz zajmuje jedną stronę RAM. Program rysuje, włączając ją w okno (zwykle okno 2:
`$8000-$BFFF`) i zapisując bajty. Adresy niżej są przesunięciami od początku strony.

| tryb | układ |
|---|---|
| 1: tekst 40×25 | `$0000-$03E7` kody znaków (wiersz po 40), `$0400-$07E7` atrybuty: b0-3 kolor znaku, b4-7 tło; znak ≥ 128 rysowany w negatywie |
| 2: 320×200, 4 kolory | `$0000-$3E7F`: 80 bajtów na linię, 2 bity na punkt (b7-6 = punkt lewy) |
| 3: 160×200, 16 kolorów | `$0000-$3E7F`: 80 bajtów na linię, 4 bity na punkt (b7-4 = punkt lewy) |

Przykład: punkt (x, y) w trybie 3 leży w bajcie `$8000 + y*80 + x/2` (przy obrazie
w oknie 2); punkt parzysty to starsze 4 bity, nieparzysty – młodsze.

## 8. Pamięć programów

### MASZYNA BASIC

| adresy | zawartość |
|---|---|
| `$1000-$2964` | kod interpretera i tablice słów kluczowych |
| `$2965-$3B9F` | dane interpretera: zmienne `A-Z`, opisy tablic, zmienne `A$-Z$` (26 × 81 B), stos tekstów tymczasowych, historia poleceń, bufory linii i sektora |
| `$3BA0-…` | **program BASIC**, a zaraz za nim tablice (`DIM`) |
| `…-$7FFF` | koniec obszaru programu i tablic (razem ok. 17,5 KB) |
| `$8000-$BFFF` | okno 2: `BANK n` włącza tu dowolną stronę; rysowanie chwilowo włącza tu stronę obrazu |

Adres `$3BA0` może się zmienić, gdy interpreter urośnie. Aktualną wolną pamięć podaje
`FRE(0)` i komunikat po starcie BASIC-a.

### Gra CEGIEŁKI, DEMO 6809 i ARKUSZ 6809

| program | kod i dane | uwagi |
|---|---|---|
| `sw/cegielki.asm` | `$1000-$1959` | obraz w oknie 2 przez cały czas gry |
| `sw/demo.asm` | `$1000-$1BCC` | obraz w oknie 2; obsługa IRQ (muzyka) pod wektorem `$0106` |
| `sw/arkusz.asm` | `$1000-$2680` | komórki w oknie 1: rekordy `$4000-$72FF` (408 × 32 B), indeks `$7300-$7FFF`; obraz w oknie 2 |

### System PS/M

System zajmuje `$C000-$DFFF` (kod `$C000-$D3FF`, dane `$D400-$DFFF`), a programy `.COM`
ładuje od `$1000` (do `$BFFF`). Strona bazowa `$005C-$00FF` to FCB argumentów i bufor
`$0080`. Szczegóły: [SYSTEM.md](SYSTEM.md#3-pamięć).

## 9. Dysk

Dysk to ciąg sektorów po 512 B. Znaczenie mają tylko te obszary:

| sektory | zawartość |
|---|---|
| 0, bajty 0-7 | nagłówek dysku startowego: `"M9"`, adres ładowania, adres startu, liczba sektorów programu |
| 0, bajty `$10-$2F` | etykieta dysku (do 31 znaków, zakończona 0) |
| od 1 | program startowy (wczytywany przez polecenie `B` monitora) |
| 128 + 64·n do 191 + 64·n | slot `n` (0-9) programu BASIC (`SAVE n` / `LOAD n`) |
| 800 + 40·n do 832 + 40·n | slot `n` (0-9) arkusza ARKUSZ 6809 (nagłówek + 32 sektory) |

Dysk 1 MB (2048 sektorów) mieści wszystkie 10 slotów BASIC-a.

Dysk sformatowany dla systemu PS/M ma inny układ (system w sektorach 1-31, katalog i pliki
od sektora 32) – opis w [SYSTEM.md](SYSTEM.md#5-format-dysku).

## Zobacz też

* [ARCHITEKTURA.md](ARCHITEKTURA.md) – działanie urządzeń, rozkazy dysku, rejestry dźwięku
* [BASIC.md](BASIC.md) – język MASZYNA BASIC
* [SYSTEM.md](SYSTEM.md) – system operacyjny PS/M
* `sw/rom.inc` – nazwy adresów API i rejestrów do dołączania w asemblerze
