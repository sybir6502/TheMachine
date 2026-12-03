# MASZYNA BASIC

*English version: [en/BASIC.md](en/BASIC.md)*

Interpreter BASIC-a dla Maszyny 6809, napisany w assemblerze (`sw/basic.asm`, ok. 5 KB kodu).
Liczby są całkowite, 16-bitowe ze znakiem (od -32768 do 32767). Są też zmienne tekstowe,
tablice i polecenia do zarządzania dyskami.

## Uruchomienie

Najprościej z biblioteki dysków (katalog `dyski/`, patrz [ARCHITEKTURA.md](ARCHITEKTURA.md#biblioteka-dysków)):

```bash
./target/release/maszyna disk create basic --boot sw/basic.asm --label "MASZYNA BASIC"
```
```bash
./target/release/maszyna run --disk basic
```

W monitorze wpisz `B`. BASIC zgłasza się komunikatem `OK`.
`BYE` wraca do monitora, `Ctrl+C` przerywa działający program lub listing,
a `Ctrl+]` zamyka cały emulator.

## Praca z programem

Linia zaczynająca się od numeru (1-32767) trafia do programu. Linia o tym samym numerze
zastępuje starą, a sam numer usuwa linię. Linia bez numeru wykonuje się od razu.
W jednej linii można umieścić kilka instrukcji, oddzielając je `:`.
Małe litery poza cudzysłowem są zamieniane na wielkie.

Edycja linii:

| klawisz | działanie |
|---|---|
| Backspace | usuwa ostatni znak |
| strzałka w górę | wstawia poprzednie polecenie; kolejne naciśnięcia sięgają dalej wstecz (8 ostatnich poleceń) |
| strzałka w dół | czyści linię |

Historia obejmuje polecenia i linie programu wpisane po znaku zachęty, ale nie odpowiedzi
na `INPUT` (tam strzałka w górę nic nie robi). Kolejne identyczne polecenia są zapamiętywane raz.
Zmiana programu kasuje zmienne i tablice, bo tablice leżą w pamięci zaraz za programem.

| polecenie | działanie |
|---|---|
| `RUN` | uruchom program (zeruje zmienne) |
| `LIST` / `LIST n` / `LIST n,` / `LIST n,m` | całość / linia n / od n / od n do m |
| `NEW` | usuń program |
| `SAVE n` / `LOAD n` | zapisz lub wczytaj program w slocie n (0-9) na dysku w napędzie wybranym przez `DRIVE` (`LOAD` kończy linię); pod PS/M: `SAVE "nazwa"` / `LOAD "nazwa"` – plik (zob. [Pod systemem PS/M](#pod-systemem-psm)) |
| `BYE` | powrót do monitora (pod PS/M – do `A>`) |

## Instrukcje

| instrukcja | przykład |
|---|---|
| `PRINT` lub `?` | `PRINT "X=";X, A$` (`;` bez odstępu, `,` do kolumny co 8 znaków, `;` na końcu bez nowej linii) |
| `LET` (opcjonalne) | `LET A=5`, `B$="tekst"`, `T(3)=7`, `N$(I)=A$` |
| `IF … THEN` | `IF A>B THEN PRINT "wiecej"`, `IF A$="T" THEN 100` |
| `GOTO n` / `GOSUB n` / `RETURN` | numer linii może być wyrażeniem |
| `FOR … TO … [STEP …]` / `NEXT [v]` | `FOR I=10 TO 1 STEP -1` |
| `INPUT` | `INPUT "Ile";N`, `INPUT "Imie";N$`, `INPUT A,B` |
| `DIM` | `DIM T(100), N$(20)` tworzy tablice (indeksy od 0 do podanej liczby); `DIM A$` lub `DIM X` bez nawiasu tylko deklaruje zwykłą zmienną |
| `REM` | komentarz do końca linii |
| `END` / `STOP` | zakończenie programu |
| `POKE adr,wartość` | zapis bajtu do pamięci |
| `BANK n` | włącza stronę RAM n (16 KB) w okno `$8000-$BFFF` |
| `CLS` | czyszczenie ekranu terminala (ANSI) i obrazu w bieżącym trybie |

## Zmienne

| rodzaj | nazwy | uwagi |
|---|---|---|
| liczby | `A`-`Z` | 16 bitów ze znakiem |
| teksty | `A$`-`Z$` | do 80 znaków, dłuższe są obcinane |
| tablice liczb | `A()`-`Z()` | `DIM A(n)`: n+1 elementów, do 16000 |
| tablice tekstów | `A$()`-`Z$()` | `DIM A$(n)`: każdy element do 80 znaków, do 400 elementów |

`A`, `A$`, `A()` i `A$()` to cztery różne zmienne. Tablica użyta bez `DIM`
dostaje automatycznie indeksy 0-10. `DIM` istniejącej tablicy to błąd.
`INPUT` do zmiennej tekstowej zapisuje całą wpisaną linię, z zachowaniem wielkości liter.

## Wyrażenia

* **Liczby:** dziesiętne `123` lub szesnastkowe `$FF00`.
* **Operatory liczbowe**, od najsilniej wiążących:
  1. `-` jednoargumentowy, `( )`
  2. `*`, `/`, `MOD`
  3. `+`, `-`
  4. `=`, `<>`, `<`, `>`, `<=`, `>=` (prawda = 1, fałsz = 0)
  5. `AND`, `OR` (bitowe)
* **Teksty:** `"stałe"`, `+` łączy teksty, a porównania (`=`, `<>`, `<`, `>`, `<=`, `>=`)
  działają alfabetycznie według kodów ASCII, np. `IF A$<"M" AND B$<>"" THEN …`.

### Funkcje

| funkcja | wynik |
|---|---|
| `RND(n)` | losowa liczba od 1 do n (`RND(0)`: od 0 do 32767) |
| `ABS(n)` | wartość bezwzględna |
| `PEEK(adr)` | bajt z pamięci |
| `USR(adr)` | wywołuje procedurę maszynową (`JSR`), zwraca rejestr D |
| `FRE(0)` | wolna pamięć na tablice (bajty) |
| `LEN(s$)` | długość tekstu |
| `ASC(s$)` | kod pierwszego znaku (0 dla pustego) |
| `VAL(s$)` | liczba zapisana w tekście (0, jeśli to nie liczba) |
| `CHR$(n)` | znak o kodzie n |
| `STR$(n)` | liczba jako tekst |
| `LEFT$(s$,n)` / `RIGHT$(s$,n)` | n pierwszych / ostatnich znaków |
| `MID$(s$,p[,n])` | n znaków od pozycji p (licząc od 1); bez n – do końca |
| `INKEY$` | wciśnięty klawisz albo `""`, gdy nic nie wciśnięto (nie czeka) |
| `NET$` | najstarsza wiadomość z sieci albo `""` (nie czeka); patrz [Sieć](#sieć) |
| `NET(n)` | stan sieci, patrz [Sieć](#sieć) |

## Dyski

Maszyna ma 4 napędy (0-3). Dyski leżą w bibliotece, czyli katalogu na komputerze-hoście,
a BASIC może nimi zarządzać. Nazwy dysków mają 1-15 znaków `A-Z 0-9 _ -`
(wielkość liter bez znaczenia). Etykieta to dowolny opis do 31 znaków, zapisany na samym dysku.

| polecenie | działanie |
|---|---|
| `DISKS` | lista dysków w bibliotece: nazwa, rozmiar, `[n]` = podłączony do napędu n, etykieta |
| `DRIVES` | zawartość napędów 0-3 |
| `MKDISK nazwa$, kb [, etykieta$]` | utwórz dysk (1-32767 KB) |
| `RMDISK nazwa$` | usuń dysk (nie może być podłączony) |
| `MOUNT nazwa$, n` | podłącz dysk do napędu n |
| `UNMOUNT n` | odłącz dysk od napędu n |
| `LABEL n, etykieta$` | zmień etykietę dysku w napędzie n |
| `DRIVE n` | napęd używany przez `SAVE` i `LOAD` (po starcie: 0) |

Przykład:

```basic
MKDISK "gry", 512, "Moje gry"
MOUNT "gry", 1
DRIVE 1
SAVE 0
DRIVES
0: BASIC          1024 KB        MASZYNA BASIC
1: GRY            512 KB         Moje gry
2: (pusty)
3: (pusty)
```

Nazwy i etykiety mogą być wyrażeniami tekstowymi, np. `MOUNT N$, D`.

`SAVE n` zapisuje program w slocie n: sektory 128+64·n do 191+64·n wybranego napędu.
Sektor nagłówka zawiera `"BP"` i długość programu. Na dysku 1 MB mieszczą się wszystkie
10 slotów, na mniejszym tylko te, które nie wychodzą za jego koniec.

### Pod systemem PS/M

BASIC zapisany na dysku PS/M jako `BASIC.COM` (`maszyna fs put DYSK sw/basic.asm`) i uruchomiony
z wiersza poleceń `A>` rozpoznaje system i zapisuje programy do plików:

| polecenie | działanie |
|---|---|
| `SAVE "nazwa"` | zapisuje program do pliku `NAZWA.BAS` na bieżącym dysku (stary plik jest zastępowany) |
| `LOAD "nazwa"` | wczytuje program z pliku |
| `FILES` / `FILES "wzorzec"` | lista plików, np. `FILES "*.BAS"`, `FILES "B:*.*"` (bez plików systemowych) |
| `KILL "nazwa"` | usuwa plik (dozwolone `*` i `?`) |
| `BYE` | powrót do `A>` |

Nazwa może zawierać dysk i typ: `SAVE "B:GRA"`, `LOAD "DEMO.TXT"`; bez typu – `.BAS`.
Plik ma rekord nagłówka (`"BP"` i długość programu), a za nim tekst programu. Po `MOUNT`,
`UNMOUNT` i `LABEL` system czyta katalogi od nowa. Poza PS/M `FILES` i `KILL` zgłaszają
`?TYLKO POD PS/M`. Inne błędy: `?ZLA NAZWA PLIKU`, `?BRAK PLIKU`, `?DYSK PELNY`.

## Grafika

Maszyna ma kartę graficzną. Obraz pokazuje okno uruchomione z opcją `--video`
(`maszyna run --disk basic --video`); można też wpisywać w nim polecenia jak w terminalu.

| instrukcja | działanie |
|---|---|
| `SCREEN n` | tryb obrazu (czyści ekran): 0 wyłączony, 1 tekst 40×25 w 16 kolorach, 2 grafika 320×200 w 4 kolorach, 3 grafika 160×200 w 16 kolorach |
| `COLOR k [, t]` | kolor rysowania i tekstu (0-15), opcjonalnie kolor tła tekstu |
| `BORDER k` | kolor ramki wokół obrazu |
| `PALETTE i, k` | w trybie 2: kolor numer i (0-3) wyświetlany jako kolor k (0-15); po starcie 0, 11, 13, 15 |
| `PLOT x, y [, k]` | punkt (tryby 2 i 3); bez k – kolorem z `COLOR` |
| `LINE x1, y1, x2, y2 [, k]` | odcinek (tryby 2 i 3) |
| `LOCATE kolumna, wiersz` | pozycja tekstu na ekranie (tryb 1) |
| `VSYNC` | czeka na następną klatkę obrazu (50 na sekundę), do płynnych animacji |

W trybie 2 kolor z `PLOT`/`LINE` to numer 0-3 z palety, w trybie 3 jeden z 16 kolorów.
Punkty poza ekranem są pomijane, więc odcinki mogą wychodzić poza obraz.

W trybie tekstowym (`SCREEN 1`) na ekranie pojawia się wszystko, co BASIC wypisuje
i co wpisujesz, z migającym kursorem i przewijaniem. W trybach graficznych tekst
trafia tylko do terminala.

| kolory 0-15 | |
|---|---|
| 0 czarny, 1 granatowy, 2 zielony, 3 morski | 4 czerwony, 5 fioletowy, 6 brązowy, 7 jasnoszary |
| 8 ciemnoszary, 9 niebieski, 10 jasnozielony, 11 błękitny | 12 jasnoczerwony, 13 różowy, 14 żółty, 15 biały |

Przykład (`sw/grafika.bas`):

```basic
20 SCREEN 3:BORDER 1
30 FOR I=0 TO 159 STEP 2:LINE 80,100,I,0,1+I/2 MOD 15:NEXT
```

![Tryb 3: 160×200, 16 kolorów](img/tryb3.png)

## Dźwięk

Maszyna ma generator dźwięku zgodny z AY-3-8912: 3 kanały tonowe (0 = A, 1 = B, 2 = C),
szum i obwiednię głośności. Dźwięk słychać po uruchomieniu z opcją `--sound`
(`maszyna run --disk basic --video --sound`); `--wav PLIK` nagrywa go do pliku.

| instrukcja | działanie |
|---|---|
| `SOUND kanał, okres, głośność` | ton na kanale 0-2; częstotliwość = 125000 / okres Hz (okres 1-4095, 0 wyłącza ton); głośność 0-15 albo 16 = według obwiedni |
| `ENVELOPE kształt, okres` | obwiednia głośności dla kanałów z głośnością 16; kształt 0-15 jak w AY, jeden przebieg trwa okres × 256 / 2 000 000 s |
| `PSG rejestr, wartość` | bezpośredni zapis rejestru układu (0-15), np. szum: `PSG 6,okres` i mikser `PSG 7,…` |

Po zakończeniu programu (`END`, błąd, Ctrl+C) BASIC wycisza wszystkie kanały.

| nuta | okres | | nuta | okres |
|---|---|---|---|---|
| c1 (262 Hz) | 478 | | g1 (392 Hz) | 319 |
| d1 (294 Hz) | 426 | | a1 (440 Hz) | 284 |
| e1 (330 Hz) | 379 | | h1 (494 Hz) | 253 |
| f1 (349 Hz) | 358 | | c2 (523 Hz) | 239 |

Najczęstsze kształty obwiedni: 0 – jednorazowe wygasanie, 13 – narastanie i utrzymanie
pełnej głośności, 8 – powtarzane wygasanie (piła), 14 – powtarzane narastanie i wygasanie
(trójkąt), 12 – powtarzane narastanie.

Przykład – gama c-dur z wygasającymi dźwiękami (`sw/gama.bas`):

```basic
10 DIM P(7):P(0)=478:P(1)=426:P(2)=379:P(3)=358
20 P(4)=319:P(5)=284:P(6)=253:P(7)=239
30 FOR N=0 TO 7:ENVELOPE 0,1500:SOUND 0,P(N),16
40 FOR T=1 TO 12:VSYNC:NEXT T:NEXT N
```

## Sieć

Maszyny w jednej sieci domowej rozmawiają ze sobą przez UDP (opis i protokół:
[SIEC.md](SIEC.md)). Każda Maszyna potrzebuje numeru stacji i wspólnej nazwy sieci.

| instrukcja | działanie |
|---|---|
| `STATION n[,siec$]` | zapisuje numer stacji (1-254; 0 wyłącza sieć) i nazwę sieci w pamięci ustawień; zostają po wyłączeniu |
| `STATIONS` | wypisuje numery stacji obecnych w sieci; własna z gwiazdką, np. `1 2* 254` |
| `NETOPEN p` | otwiera port p (1-255) do odbioru wiadomości |
| `NETCLOSE p` | zamyka port p |
| `NETSEND s,p,t$` | wysyła tekst do portu p stacji s (255 = do wszystkich) i czeka na potwierdzenie (do ok. 1 s) |

| funkcja | wynik |
|---|---|
| `NET(0)` | numer własnej stacji; 0 = sieć wyłączona |
| `NET(1)` | wynik ostatniej operacji: 0 udało się, 1 stacja nie odpowiada, 2 port zamknięty, 3 nie ma takiej stacji w sieci, 4 sieć wyłączona, 5 złe argumenty, 6 brak wiadomości |
| `NET(2)` / `NET(3)` | nadawca / port ostatniej wiadomości odebranej przez `NET$` |
| `NET(4)` | ile wiadomości czeka |
| `NET$` | najstarsza wiadomość z otwartych portów (do 80 znaków) albo `""` |

`NETSEND` nie przerywa programu przy błędzie: wynik sprawdza się w `NET(1)`.
Wiadomość wysłana do wszystkich (stacja 255) nie jest potwierdzana.
Po `STATION` sieć przełącza się w ciągu milisekund, więc `NET(0)` w tej samej linii
może jeszcze pokazać poprzedni numer.

Przykład: odbiór wiadomości na porcie 5.

```basic
10 NETOPEN 5
20 M$=NET$:IF M$="" THEN 20
30 PRINT "Stacja";NET(2);"pisze: ";M$:GOTO 20
```

Program `sw/czat.bas` to czat między Maszynami: wiadomości od innych stacji pojawiają się
w trakcie pisania własnej (dzięki `INKEY$`). Uruchomienie na dwóch Maszynach:

```text
STATION 1,"DOM"         (na drugiej Maszynie: STATION 2,"DOM")
(wpisz lub wczytaj program czat.bas)
RUN
CZAT - jestes stacja 1. W sieci: 1* 2
Do kogo (255 = do wszystkich)? 2
Pisz i naciskaj Enter. Pusta linia konczy czat.
Czesc!
[2] Witaj, tu dwojka
```

## Pamięć i banki

| obszar | przeznaczenie |
|---|---|
| `$1000-…` | interpreter i jego dane (m.in. zmienne tekstowe) |
| za interpreterem, do `$7FFF` | program, a za nim tablice (razem ok. 17 KB) |
| `$8000-$BFFF` | okno wolne dla programu: `BANK n` włącza w nie dowolną stronę RAM (BASIC na chwilę włącza tu też stronę obrazu, przy rysowaniu) |

Przez `BANK` i `PEEK`/`POKE` program BASIC ma dostęp do całej pamięci Maszyny:

```basic
10 FOR B=5 TO 31: BANK B: POKE $8000,B: NEXT B
20 FOR B=5 TO 31: BANK B: PRINT PEEK($8000);" ";: NEXT B
30 BANK 2
```

Strony 0 i 1 zajmuje sam BASIC, program i tablice. Strona 2 to standardowa zawartość okna,
strona 3 leży pod ROM i I/O, a strona 4 to pamięć obrazu. Bezpiecznie można więc używać stron od 5 wzwyż.

## Komunikaty błędów

| komunikat | znaczenie |
|---|---|
| `?BLAD SKLADNI` | niezrozumiała instrukcja |
| `?ZLY TRYB EKRANU` | `PLOT`/`LINE` poza trybem graficznym albo `SCREEN` spoza 0-3 |
| `?ZLY TYP` | tekst tam, gdzie oczekiwano liczby, lub odwrotnie |
| `?ZLY INDEKS` | indeks tablicy poza zakresem |
| `?TABLICA JUZ ISTNIEJE` | powtórny `DIM` |
| `?ZA DLUGI TEKST` | wynik tekstowy dłuższy niż 255 znaków lub brak miejsca na teksty tymczasowe |
| `?BRAK LINII`, `?RETURN BEZ GOSUB`, `?NEXT BEZ FOR` | błędy przebiegu programu |
| `?ZBYT GLEBOKIE ZAGNIEZDZENIE` | ponad 16 `GOSUB` lub 8 `FOR` |
| `?DZIELENIE PRZEZ ZERO`, `?BRAK PAMIECI` | błędy obliczeń i pamięci |
| `?NIE MA TAKIEGO DYSKU`, `?DYSK JUZ ISTNIEJE`, `?DYSK JEST PODLACZONY` | operacje na bibliotece |
| `?ZLA NAZWA LUB ROZMIAR`, `?NAPED PUSTY`, `?NAPED 0-3` | niepoprawne argumenty |
| `?BRAK BIBLIOTEKI DYSKOW` | platforma nie ma biblioteki (np. sam obraz w pamięci) |
| `?BLAD DYSKU`, `?BRAK PROGRAMU`, `?SLOT 0-9`, `?SLOT POZA DYSKIEM` | `SAVE`/`LOAD` |
| `?SIEC WYLACZONA`, `?STACJA 0-254` | `STATIONS` bez numeru stacji, zły numer w `STATION` |

W programie do komunikatu dochodzi `W LINII n`.

## Ograniczenia

* Brak liczb zmiennoprzecinkowych.
* Tablice są jednowymiarowe.
* Linia ma maksymalnie 78 znaków; strzałki w bok nie przesuwają kursora (edytuje się od końca linii).
* Program jest przechowywany jako tekst (bez tokenizacji), co upraszcza interpreter kosztem prędkości.
* Znaki wpisane z wyprzedzeniem w chwili `BYE` (już przejęte przez BASIC) nie trafiają do monitora.

## Przykład

`sw/zgadnij.bas` to gra „zgadnij liczbę”. Najprościej wkleić jej treść do działającego
BASIC-a i wpisać `RUN`, a potem zapisać ją na dysk poleceniem `SAVE 0`.
