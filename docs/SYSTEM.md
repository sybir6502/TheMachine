# PS/M – system operacyjny Maszyny

*English version: [en/SYSTEM.md](en/SYSTEM.md)*

PS/M („Program Sterujący dla Mikrokomputerów”) to prosty system dyskowy na wzór CP/M 2.2:
wiersz poleceń `A>`, pliki o nazwach 8.3 na dyskach A:-D:, programy `.COM` i wywołania
systemowe o tych samych numerach co w CP/M. Później dojdą dyski sieciowe z serwera
sektorów (Maszyna nr 254).

Postęp:

| etap | zakres | stan |
|---|---|---|
| 1 | format dysku, BIOS, BDOS, CCP (`DIR`, `TYPE`, `ERA`, `REN`, `SAVE`, `BYE`), programy `.COM`, `maszyna fs` na PC | **gotowe** |
| 2 | programy: `STAT` (wolne miejsce, biblioteka dysków), `PIP` (kopiowanie), `FORMAT`, `BASIC.COM` z zapisem do plików | **gotowe** |
| 3 | sieć: `SERWER.COM` (serwer sektorów), dyski sieciowe E:-H:, polecenie `NET` | planowany |
| 4 | Pico: dysk systemowy w bibliotece we flashu | planowany |

## 1. Szybki start (PC)

```bash
maszyna fs format psm                        # nowy dysk PSM (1024 KB) z systemem
maszyna fs put psm sw/psm/stat.asm sw/psm/pip.asm sw/psm/format.asm sw/basic.asm
maszyna run --disk psm                       # w monitorze: B
```

`fs put` asembluje pliki `.asm` do `NAZWA.COM` (tu: `STAT.COM`, `PIP.COM`, `FORMAT.COM`,
`BASIC.COM`). Przykładowe programy to `sw/psm/hello.asm` i `sw/psm/dump.asm`.

```text
> B
Start od $C000

PS/M 1.0 dla Maszyny 6809, programy: 44 KB
A>DIR
A: STAT     COM : PIP      COM : FORMAT   COM : BASIC    COM
A>FORMAT B: DANE 256
Utworzyc dysk DANE (256 KB) w napedzie B: (T/N)? T
Dysk B: sformatowany, na pliki: 236 KB
A>PIP B:=*.COM
```

Pliki między PC a dyskiem przenosi `maszyna fs`:

| polecenie | działanie |
|---|---|
| `maszyna fs format DYSK [--size KB] [--label TEKST]` | tworzy (jeśli trzeba) i formatuje dysk; zapisuje system |
| `maszyna fs sys DYSK` | odświeża sam system na dysku (pliki zostają) |
| `maszyna fs ls DYSK` | lista plików z rozmiarami |
| `maszyna fs put DYSK PLIK... [--as NAZWA.TYP]` | kopiuje pliki na dysk; plik `.asm` jest asemblowany do `NAZWA.COM` |
| `maszyna fs get DYSK NAZWA.TYP [-o PLIK]` | kopiuje plik z dysku |
| `maszyna fs rm DYSK NAZWA.TYP` | usuwa plik |

`DYSK` to nazwa z biblioteki (`./dyski`) albo ścieżka do obrazu. Opcja `--lib` jak przy
`maszyna disk`.

## 2. Polecenia wbudowane (CCP)

| polecenie | działanie |
|---|---|
| `B:` | zmiana bieżącego dysku (A:-D: = napędy 0-3) |
| `DIR [d:][wzorzec]` | lista plików, np. `DIR *.COM`, `DIR B:` |
| `TYPE plik` | wyświetla plik tekstowy (Ctrl+C lub Esc przerywa) |
| `ERA wzorzec` | usuwa pliki (`ERA *.*` pyta o zgodę) |
| `REN nowa=stara` | zmienia nazwę |
| `SAVE n plik` | zapisuje n stron po 256 B pamięci od `$1000` |
| `BYE` | powrót do monitora |
| `NAZWA [argumenty]` | uruchamia `NAZWA.COM` z bieżącego dysku, a gdy go tam nie ma – z A: |

Wzorce: `?` – dowolny znak, `*` – dowolna reszta nazwy lub typu. Nieznane polecenie
system powtarza ze znakiem zapytania (`FOO?`), jak CP/M. Ctrl+C na początku linii
wykonuje gorący start (powrót do `A>` z ponownym odczytem katalogów).

### Programy narzędziowe

**STAT** – wolne miejsce, pliki i biblioteka dysków:

| polecenie | działanie |
|---|---|
| `STAT` | wolne miejsce na używanych dyskach: `A: wolne 418 KB z 496 KB` |
| `STAT d:` | wolne miejsce na dysku d: |
| `STAT [d:]wzorzec` | pliki: liczba rekordów, zajęte KB, atrybuty (`R/O`, `R/W`, `(SYS)`) |
| `STAT wzorzec $R/O` | pliki tylko do odczytu (`$R/W` – znów do zapisu) |
| `STAT wzorzec $SYS` | pliki systemowe, ukryte w `DIR` (`$DIR` – zwykłe) |
| `STAT DSK:` | dyski w bibliotece (nazwa, rozmiar, napęd, etykieta) i zawartość napędów |
| `STAT d:=NAZWA` | podłącza dysk z biblioteki do napędu B:-D: |
| `STAT d:=` | odłącza dysk od napędu |
| `STAT DEL:NAZWA` | usuwa dysk z biblioteki (pyta o zgodę; dysk nie może być podłączony) |

Napędu A: (dysku z systemem) `STAT` nie zmienia.

**PIP** – kopiowanie plików: `PIP cel=źródło`.

| przykład | działanie |
|---|---|
| `PIP B:=*.COM` | wszystkie pliki `.COM` z bieżącego dysku na B:, pod tymi samymi nazwami |
| `PIP B:=A:*.*` | cały dysk A: na B: |
| `PIP KOPIA.TXT=TEKST.TXT` | kopia pod inną nazwą |
| `PIP B:NOWY.BAS=C:STARY.BAS` | kopia między dyskami ze zmianą nazwy |

Źródło może zawierać `*` i `?`, cel – sam dysk albo nazwę (dla jednego pliku). PIP kopiuje
przez bufor 40 KB, więc pliki dowolnej wielkości; gdy na dysku docelowym zabraknie miejsca,
niepełna kopia jest usuwana.

**FORMAT** – nowy dysk PS/M:

| polecenie | działanie |
|---|---|
| `FORMAT d:` | formatuje dysk w napędzie d: (etykieta zostaje); pyta o zgodę |
| `FORMAT d: NAZWA [KB]` | tworzy dysk w bibliotece (domyślnie 1024 KB, najwyżej 4096), podłącza go do d: i formatuje |

Na dysk trafia system z pamięci, więc każdy sformatowany dysk jest startowy. Odpowiedź na
pytanie `(T/N)?` zatwierdza się Enterem.

**BASIC** – `BASIC.COM` uruchomiony z `A>` zapisuje programy do plików: `SAVE "GRA"`,
`LOAD "GRA"` (plik `GRA.BAS`), `FILES`, `KILL "GRA"`; `BYE` wraca do `A>`
(zob. [BASIC.md](BASIC.md#pod-systemem-psm)).

## 3. Pamięć

| adresy | zawartość |
|---|---|
| `$0000-$00FF` | strona bazowa: `$005C` FCB 1, `$006C` FCB 2, `$0080` argumenty i domyślny bufor DMA |
| `$0100-$07FF` | jak w monitorze (wektory, zmienne, stos od `$0800` w dół) |
| `$1000-$BFFF` | **programy (TPA), 44 KB** – plik `.COM` ładowany od `$1000` |
| `$C000-$D7FF` | kod systemu: CCP, BDOS, BIOS (zajęte ok. 3,6 KB z 6 KB) |
| `$D800-$DFFF` | dane systemu: mapy zajętości dysków, bufor sektora, zmienne |
| `$E000-$FFFF` | ROM monitora i I/O (system korzysta z API ROM-u) |

Okno 3 MMU (`$C000`) musi pokazywać stronę 3 – tam jest system. Gorący start przywraca
okna 1 i 2 na strony 1 i 2. Program kończy się przez `RTS` albo funkcję 0.

## 4. Wywołania systemowe (BDOS)

```asm
        INCLUDE "psm.inc"
        LDB #F_OPEN     ; numer funkcji w B (w CP/M: rejestr C)
        LDX #FCB        ; adres w X (w CP/M: DE), bajt w A (w CP/M: E)
        JSR BDOS        ; $C006; wynik w A (16 bit: w D); Y i U zachowane
```

Stałe adresy: `$C000` zimny start, `$C003` gorący start (`WBOOT`), `$C006` `BDOS`.

| nr | nazwa | wejście | wynik |
|---|---|---|---|
| 0 | gorący start | – | (nie wraca) |
| 1 | znak z klawiatury z echem | – | A = znak |
| 2 | znak na ekran | A = znak | – |
| 6 | bezpośrednie we/wy | A = `$FF` czytaj bez czekania (0 = brak), `$FE` stan, inne – wypisz | A |
| 9 | napis | X = tekst zakończony `$` | – |
| 10 | linia z klawiatury | X = bufor: [maks][ile][znaki] | (nie przechodzi do nowej linii) |
| 11 | czy jest znak | – | A = `$FF` tak, 0 nie |
| 12 | wersja | – | A = `$10` (1.0) |
| 13 | zeruj dyski | – | DMA = `$0080`, katalogi czytane od nowa |
| 14 | wybierz dysk | A = 0-3 | – |
| 15 | otwórz plik | X = FCB | A = 0 jest, `$FF` brak |
| 16 | zamknij plik | X = FCB | A = 0 / `$FF` |
| 17 | szukaj pierwszego | X = FCB (wzorzec; `?` w bajcie 12 = wszystkie części) | A = 0 i wpis katalogu (32 B) w DMA, `$FF` brak |
| 18 | szukaj następnego | – | jak 17 |
| 19 | usuń pliki | X = FCB (wzorzec) | A = 0 / `$FF` brak |
| 20 | czytaj rekord (sekwencyjnie) | X = FCB | A = 0, 1 = koniec pliku; 128 B do DMA |
| 21 | zapisz rekord | X = FCB | A = 0, 1 = katalog pełny, 2 = dysk pełny |
| 22 | utwórz plik | X = FCB | A = 0, `$FF` katalog pełny |
| 23 | zmień nazwę | X = FCB, nowa nazwa w bajtach 17-27 | A = 0 / `$FF` |
| 24 | zalogowane dyski | – | D = maska bitowa |
| 25 | bieżący dysk | – | A = 0-3 |
| 26 | adres DMA | X = adres | – |
| 30 | atrybuty | X = FCB (bit 7 bajtów 9, 10) | A = 0 / `$FF` |
| 33 | czytaj rekord swobodnie | X = FCB, numer w bajtach 33-35 | A = 0, 1 brak danych, 4 brak części pliku, 6 poza zakresem |
| 34 | zapisz rekord swobodnie | jak 33 | A = 0, 2 dysk pełny, 6 |
| 35 | rozmiar pliku | X = FCB | numer rekordu za końcem w bajtach 33-35 |
| 36 | numer rekordu bieżącego | X = FCB | bajty 33-35 |
| 46 | wolne miejsce (jak w CP/M 3) | A = dysk 0-3 | D = wolne KB; w DMA: wolne rekordy (3 B), liczba bloków (2 B) |
| 152 | analiza nazwy pliku (jak w CP/M 3) | X = [adres tekstu][adres FCB] | FCB wypełniony, D = adres za nazwą |

Różnice wobec CP/M: liczby 16-bitowe zapisywane są od starszego bajtu (jak w 6809), także
numer rekordu swobodnego (bajt 33 = najstarszy, 34-35 = numer); funkcje 17/18 kopiują do DMA
jeden wpis (32 B), a nie cały sektor katalogu.

**FCB** (36 B, jak w CP/M): 0 dysk (0 = bieżący, 1-4 = A-D), 1-8 nazwa, 9-11 typ (spacje
na końcu), 12 numer części (EX), 13 S1 (bit 7 – zmieniony; ustawia system), 14 S2, 15 liczba
rekordów w części (RC), 16-31 numery bloków, 32 bieżący rekord (CR), 33-35 rekord swobodny.
Rekord ma 128 B.

**Błędy dysku** system zgłasza sam: `Blad BDOS na B: ZLY SEKTOR` (także `BRAK DYSKU`,
`NIE SFORMATOWANY`, `TYLKO DO ODCZYTU`) i wraca do wiersza poleceń.

## 5. Format dysku

Sektor 512 B, **blok 2 KB** (4 sektory).

| sektory | zawartość |
|---|---|
| 0 | nagłówek startowy (`M9`, adres ładowania i startu `$C000`, liczba sektorów systemu), etykieta `$10-$2F`, parametry PS/M od `$30` |
| 1-31 | system (obecnie 8 sektorów, ok. 3,6 KB; ładowany przez polecenie `B` monitora) |
| 32- | bloki: blok *n* = sektory 32+4*n* .. 35+4*n* |

Parametry w sektorze 0: `$30-$33` = `PSM1`, `$34-$35` = pierwszy sektor bloków (32),
`$36-$37` = liczba bloków, `$38` = liczba bloków katalogu (2).

**Katalog** zajmuje bloki 0-1: 128 wpisów po 32 B:

| bajty | zawartość |
|---|---|
| 0 | `$E5` – wpis wolny; 0 – plik |
| 1-11 | nazwa i typ (wielkie litery, spacje); bit 7 bajtu 9 = tylko do odczytu, bajtu 10 = systemowy (ukryty w `DIR`) |
| 12, 14 | numer części pliku: EX (0-31) + 32·S2 |
| 15 | liczba rekordów 128 B w tej części (0-128) |
| 16-31 | 8 numerów bloków (16 bit, od starszego bajtu); 0 = brak |

Jedna część (wpis) obejmuje 16 KB pliku. Dysk może mieć do 2048 bloków (4 MB).
Mapę zajętości bloków system buduje przy pierwszym dostępie do dysku.

## 6. Sieć: serwer sektorów (etap 3, projekt)

Serwer to Maszyna nr 254 z programem `SERWER.COM`. Udostępnia dyski ze swojej biblioteki
na porcie 128. Klient podłącza cały dysk: `NET E: 254 DANE` – od tej chwili BIOS zamienia
odczyt i zapis sektorów dysku E: na zapytania do serwera. Zasada „wielu czyta, jeden pisze”:
serwer odmawia drugiej stacji podłączenia z zapisem. Szczegóły protokołu powstaną w etapie 3.
