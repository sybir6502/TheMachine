# PS/M – system operacyjny Maszyny

*English version: [en/SYSTEM.md](en/SYSTEM.md)*

PS/M („Program Sterujący dla Mikrokomputerów”) to prosty system dyskowy na wzór CP/M 2.2:
wiersz poleceń `A>`, pliki o nazwach 8.3 na dyskach A:-D:, programy `.COM` i wywołania
systemowe o tych samych numerach co w CP/M. Dyski E: i F: mogą pochodzić z serwera
sektorów w sieci (Maszyna nr 254).

Postęp:

| etap | zakres | stan |
|---|---|---|
| 1 | format dysku, BIOS, BDOS, CCP (`DIR`, `TYPE`, `ERA`, `REN`, `SAVE`, `BYE`), programy `.COM`, `maszyna fs` na PC | **gotowe** |
| 2 | programy: `STAT` (wolne miejsce, biblioteka dysków), `PIP` (kopiowanie), `FORMAT`, `BASIC.COM` z zapisem do plików | **gotowe** |
| 3 | sieć: `SERWER.COM` (serwer sektorów), dyski sieciowe E:, F:, polecenie `NET` | **gotowe** |
| 4 | Pico: dysk systemowy `PSM` i dysk `BAZA` w bibliotece we flashu, `B NAZWA` w monitorze | **gotowe** |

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
| `maszyna fs put DYSK PLIK... [--as NAZWA.TYP]` | kopiuje pliki na dysk; plik `.asm` jest asemblowany, a `.pas` kompilowany do `NAZWA.COM` |
| `maszyna fs get DYSK NAZWA.TYP [-o PLIK]` | kopiuje plik z dysku |
| `maszyna fs rm DYSK NAZWA.TYP` | usuwa plik |

`DYSK` to nazwa z biblioteki (`./dyski`) albo ścieżka do obrazu. Opcja `--lib` jak przy
`maszyna disk`.

### Raspberry Pi Pico

Firmware Pico ma w bibliotece dysków we flashu dwa wbudowane dyski PS/M (obok dysku BASIC):

| dysk | rozmiar | pliki |
|---|---|---|
| `PSM` | 384 KB | `STAT.COM`, `PIP.COM`, `FORMAT.COM`, `DUMP.COM`, `HELLO.COM`, `BASIC.COM` |
| `BAZA` | 256 KB | `BAZA.COM`, `STAT.COM`, `PIP.COM`, przykładowa baza `KLIENCI.DBF`, dziennik łączności `LOG.COM` (dysk startowy z PS/M) |

W monitorze `B PSM` albo `B BAZA` podłącza dysk do napędu 0 i uruchamia z niego PS/M
(`SERWER.COM` i `NET` nie są dołączone – Pico nie ma sieci). Inne dyski z biblioteki
podłącza `STAT` (`STAT B:=DANE`), nowe tworzy `FORMAT B: DANE 256`. Po wyłączeniu
zasilania w napędzie 0 jest znowu dysk BASIC.

Obrazy obu dysków powstają przy kompilacji firmware (`pico/build.rs`, moduł
`maszyna_core::devices::psmfs`) i zajmują w programie tylko zapisaną część (ok. 40 KB
każdy). Dysk powstaje przy pierwszym starcie. Po wgraniu **nowej wersji** firmware system
i pliki dołączone do firmware są odświeżane: plik, który się zmienił albo którego brak,
jest zapisywany na nowo; pliki użytkownika i etykieta zostają. Odświeżanie odbywa się tylko
raz po aktualizacji (suma kontrolna obrazu w sektorze 0), więc zmieniony lub usunięty przez
użytkownika plik systemowy wraca dopiero z kolejną wersją firmware.

## 2. Polecenia wbudowane (CCP)

| polecenie | działanie |
|---|---|
| `B:` | zmiana bieżącego dysku (A:-D: = napędy 0-3, E:, F: – dyski sieciowe) |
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

**BAZA** – baza danych wzorowana na dBASE IV, na plikach `.DBF` (`maszyna fs put psm
sw/baza/baza.asm`); opis w [BAZA.md](BAZA.md).

**Pascal** – programy w Pascalu kompilowane na PC do `.COM` (`maszyna pascal prog.pas`
albo od razu `maszyna fs put psm prog.pas`); opis w [PASCAL.md](PASCAL.md).

## 3. Pamięć

| adresy | zawartość |
|---|---|
| `$0000-$00FF` | strona bazowa: `$005C` FCB 1, `$006C` FCB 2, `$0080` argumenty i domyślny bufor DMA |
| `$0100-$07FF` | jak w monitorze (wektory, zmienne, stos od `$0800` w dół) |
| `$1000-$BFFF` | **programy (TPA), 44 KB** – plik `.COM` ładowany od `$1000` |
| `$C000-$D3FF` | kod systemu: CCP, BDOS, BIOS (zajęte ok. 4,3 KB z 5 KB) |
| `$D400-$DFFF` | dane systemu: mapy zajętości dysków A:-F:, bufor sektora, bufor sieci, zmienne |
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
| 14 | wybierz dysk | A = 0-5 | – |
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
| 25 | bieżący dysk | – | A = 0-5 |
| 26 | adres DMA | X = adres | – |
| 30 | atrybuty | X = FCB (bit 7 bajtów 9, 10) | A = 0 / `$FF` |
| 33 | czytaj rekord swobodnie | X = FCB, numer w bajtach 33-35 | A = 0, 1 brak danych, 4 brak części pliku, 6 poza zakresem |
| 34 | zapisz rekord swobodnie | jak 33 | A = 0, 2 dysk pełny, 6 |
| 35 | rozmiar pliku | X = FCB | numer rekordu za końcem w bajtach 33-35 |
| 36 | numer rekordu bieżącego | X = FCB | bajty 33-35 |
| 46 | wolne miejsce (jak w CP/M 3) | A = dysk 0-5 | D = wolne KB; w DMA: wolne rekordy (3 B), liczba bloków (2 B) |
| 152 | analiza nazwy pliku (jak w CP/M 3) | X = [adres tekstu][adres FCB] | FCB wypełniony, D = adres za nazwą |
| 200 | dysk sieciowy (PS/M) | X = [dysk 4-5][stacja serwera, 0 = odłącz][b0 = zapis][nazwa 16 B][4 B na odpowiedź] | A = stan serwera (0 dobrze), `$FE` sieć nie odpowiada, `$FF` zły dysk; odpowiedź serwera w ostatnich 4 B |
| 201 | tablica dysków sieciowych (PS/M) | – | D = adres: 2 wpisy po 20 B: [stacja][dysk][zapis][nazwa 16 B][zapas] |
| 202 | przerwanie (PS/M) | – | A = `$FF`, gdy czeka Esc lub Ctrl+C (znak zostaje zabrany); inne wpisane znaki zostają dla funkcji 1/10 |

Różnice wobec CP/M: liczby 16-bitowe zapisywane są od starszego bajtu (jak w 6809), także
numer rekordu swobodnego (bajt 33 = najstarszy, 34-35 = numer); funkcje 17/18 kopiują do DMA
jeden wpis (32 B), a nie cały sektor katalogu.

**FCB** (36 B, jak w CP/M): 0 dysk (0 = bieżący, 1-6 = A-F), 1-8 nazwa, 9-11 typ (spacje
na końcu), 12 numer części (EX), 13 S1 (bit 7 – zmieniony; ustawia system), 14 S2, 15 liczba
rekordów w części (RC), 16-31 numery bloków, 32 bieżący rekord (CR), 33-35 rekord swobodny.
Rekord ma 128 B.

**Błędy dysku** system zgłasza sam: `Blad BDOS na B: ZLY SEKTOR` (także `BRAK DYSKU`,
`NIE SFORMATOWANY`, `TYLKO DO ODCZYTU`, `SIEC NIE ODPOWIADA`) i wraca do wiersza poleceń.

## 5. Format dysku

Sektor 512 B, **blok 2 KB** (4 sektory).

| sektory | zawartość |
|---|---|
| 0 | nagłówek startowy (`M9`, adres ładowania i startu `$C000`, liczba sektorów systemu), etykieta `$10-$2F`, parametry PS/M od `$30` |
| 1-31 | system (obecnie 9 sektorów, ok. 4,3 KB; ładowany przez polecenie `B` monitora) |
| 32- | bloki: blok *n* = sektory 32+4*n* .. 35+4*n* |

Parametry w sektorze 0: `$30-$33` = `PSM1`, `$34-$35` = pierwszy sektor bloków (32),
`$36-$37` = liczba bloków, `$38` = liczba bloków katalogu (2), `$3C-$3F` = suma
kontrolna obrazu dysku wbudowanego w firmware (0 na zwykłych dyskach).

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

## 6. Sieć: serwer sektorów

Dyski można udostępniać innym Maszynom. **Serwer** to Maszyna (umownie nr 254) z programem
`SERWER.COM`; **klient** podłącza cały dysk z biblioteki serwera jako swój napęd **E:** lub
**F:** i używa go jak lokalnego (`DIR`, `TYPE`, `PIP`, uruchamianie programów, BASIC).
BIOS klienta zamienia odczyt i zapis sektorów na zapytania do serwera.

Zasada **„wielu czyta, jeden pisze”**: pierwsza stacja, która podłączy dysk z zapisem, może
na nim pisać; pozostałe dostają go tylko do odczytu, dopóki ona go nie odłączy. Dysk A:
serwera (systemowy) jest zawsze tylko do odczytu.

Przygotowanie (każda Maszyna ma numer stacji i tę samą nazwę sieci, zob. [SIEC.md](SIEC.md)):

```bash
maszyna fs put psm sw/psm/serwer.asm sw/psm/net.asm
maszyna run --disk psm --nvram serwer.nvram --station 254 --net DOM   # serwer
maszyna run --disk psm2 --nvram st1.nvram --station 1 --net DOM       # klient
```

```text
A>SERWER                                    (na serwerze)
Serwer dyskow PS/M: stacja 254, port 128. Esc konczy.
Stacja 1: DANE w B: zapis

A>NET E: 254 DANE                           (na kliencie)
E: DANE na stacji 254, zapis
A>E:
E>DIR
```

**SERWER** udostępnia dyski ze swojej biblioteki: dysk, który już jest w którymś napędzie
serwera, udostępnia z tego napędu, a inny podłącza do wolnego napędu B:-D: (więc naraz
najwyżej 3 dyski plus A:). Każde podłączenie i odłączenie wypisuje na ekranie. Esc albo
Ctrl+C kończy pracę serwera.

**NET** na kliencie:

| polecenie | działanie |
|---|---|
| `NET` | lista dysków sieciowych |
| `NET E: 254 DANE` | podłącza dysk `DANE` ze stacji 254 jako E: – z zapisem, jeśli nikt inny nie pisze, inaczej tylko do odczytu (z informacją, która stacja pisze) |
| `NET E: 254 DANE R` | tylko do odczytu |
| `NET E:` | odłącza dysk (serwer zwalnia prawo zapisu) |

Gdy serwer przestanie odpowiadać, operacja na dysku sieciowym kończy się komunikatem
`Blad BDOS na E: SIEC NIE ODPOWIADA` (sieć nie odpowiada) i powrotem do `A>`. Zapis na dysk
podłączony tylko do odczytu daje `TYLKO DO ODCZYTU`.

### Protokół

Zapytania idą na port 128 serwera, odpowiedzi na port 130 klienta (pakiety z potwierdzeniem,
do 512 B danych – zob. [SIEC.md](SIEC.md#2-pakiet-w-sieci-udp-port-6809--gotowe)). Klient
czeka na odpowiedź kilka sekund.

| zapytanie | dane | odpowiedź |
|---|---|---|
| podłącz | `'M'`, b0 = zapis, nazwa (16 B, zera na końcu) | stan, numer dysku u serwera, zapis 0/1, stacja pisząca |
| odłącz | `'U'`, numer dysku | stan |
| czytaj | `'R'`, numer dysku, sektor (2 B) | 512 B danych sektora albo 1 B stanu |
| zapisz | `'W'`, numer dysku, sektor (2 B), połowa 0/1, 256 B danych | stan |

Sektor 512 B zapisuje się dwoma zapytaniami (pakiet mieści najwyżej 512 B danych), serwer
za każdym razem czyta sektor, wymienia połowę i zapisuje. Stan: 0 dobrze, 1 nie ma dysku,
2 brak wolnego napędu, 3 dysk zajęty, 4 złe zapytanie, 5 błąd dysku, 6 tylko do odczytu.
Numer dysku to numer napędu serwera (0-3).

Klient może też sam wywołać system: funkcja 200 (podłącz/odłącz) i 201 (tablica dysków
sieciowych) – zob. tabela BDOS.
