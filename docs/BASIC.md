# MASZYNA BASIC

Interpreter BASIC-a dla Maszyny 6809, napisany w assemblerze (`sw/basic.asm`, ok. 3 KB).
Liczby są całkowite, 16-bitowe ze znakiem (od -32768 do 32767).

## Uruchomienie

```bash
./target/release/maszyna mkdisk basic.img --boot sw/basic.asm
```
```bash
./target/release/maszyna run --disk basic.img
```

W monitorze wpisz `B`. BASIC zgłasza się komunikatem `OK`.
`BYE` wraca do monitora, `Ctrl+C` przerywa działający program lub listing,
a `Ctrl+]` zamyka cały emulator.

## Praca z programem

Linia zaczynająca się od numeru (1-32767) trafia do programu. Linia o tym samym numerze
zastępuje starą, a sam numer usuwa linię. Linia bez numeru wykonuje się od razu.
W jednej linii można umieścić kilka instrukcji, oddzielając je `:`.
Małe litery poza cudzysłowem są zamieniane na wielkie.

| polecenie | działanie |
|---|---|
| `RUN` | uruchom program (zeruje zmienne) |
| `LIST` / `LIST n` / `LIST n,` / `LIST n,m` | całość / linia n / od n / od n do m |
| `NEW` | usuń program |
| `SAVE n` / `LOAD n` | zapisz lub wczytaj program w slocie n (0-9) na dysku |
| `BYE` | powrót do monitora |

## Instrukcje

| instrukcja | przykład |
|---|---|
| `PRINT` lub `?` | `PRINT "X=";X, Y` (`;` bez odstępu, `,` do kolumny co 8 znaków, `;` na końcu bez nowej linii) |
| `LET` (opcjonalne) | `LET A=5` lub `A=5` |
| `IF … THEN` | `IF A>B THEN PRINT "wiecej"` lub `IF A=0 THEN 100` |
| `GOTO n` / `GOSUB n` / `RETURN` | numer linii może być wyrażeniem |
| `FOR … TO … [STEP …]` / `NEXT [v]` | `FOR I=10 TO 1 STEP -1` |
| `INPUT` | `INPUT "Ile";N` lub `INPUT A,B` |
| `REM` | komentarz do końca linii |
| `END` / `STOP` | zakończenie programu |
| `POKE adr,wartość` | zapis bajtu do pamięci |
| `BANK n` | włącza stronę RAM n (16 KB) w okno `$8000-$BFFF` |
| `CLS` | czyszczenie ekranu (sekwencja ANSI) |

## Wyrażenia

* **Liczby:** dziesiętne `123` lub szesnastkowe `$FF00`.
* **Zmienne:** jednoliterowe `A`-`Z`.
* **Operatory**, od najsilniej wiążących:
  1. `-` jednoargumentowy, `( )`
  2. `*`, `/`, `MOD`
  3. `+`, `-`
  4. `=`, `<>`, `<`, `>`, `<=`, `>=` (prawda = 1, fałsz = 0)
  5. `AND`, `OR` (bitowe)
* **Funkcje:**
  * `RND(n)`: losowa liczba od 1 do n (`RND(0)`: od 0 do 32767)
  * `ABS(n)`
  * `PEEK(adr)`
  * `USR(adr)`: wywołuje procedurę maszynową spod adresu adr (`JSR`), wynik zwraca w rejestrze D

## Pamięć i banki

| obszar | przeznaczenie |
|---|---|
| `$1000-…` | interpreter |
| za interpreterem, do `$7FFF` | tekst programu (ok. 24 KB) |
| `$8000-$BFFF` | okno wolne dla programu: `BANK n` włącza w nie dowolną z 32 stron RAM (przy 512 KB) |

Dzięki temu program BASIC ma dostęp do całej pamięci Maszyny przez `BANK` i `PEEK`/`POKE`:

```basic
10 FOR B=4 TO 31: BANK B: POKE $8000,B: NEXT B
20 FOR B=4 TO 31: BANK B: PRINT PEEK($8000);" ";: NEXT B
30 BANK 2
```

Strony 0 i 1 zajmuje sam BASIC i jego program. Strona 2 to standardowa zawartość okna,
a strona 3 leży pod ROM i I/O. Bezpiecznie można więc używać stron od 4 wzwyż.

## Dysk

`SAVE n` zapisuje program w slocie n: sektory 128+64·n do 191+64·n.
Sektor nagłówka zawiera `"BP"` i długość programu. Sloty nie kolidują z samym BASIC-iem
zapisanym od sektora 1. Domyślny dysk (1 MB) mieści wszystkie 10 slotów.

## Komunikaty błędów

`?BLAD SKLADNI`, `?BRAK LINII`, `?DZIELENIE PRZEZ ZERO`, `?BRAK PAMIECI`,
`?RETURN BEZ GOSUB`, `?NEXT BEZ FOR`, `?ZBYT GLEBOKIE ZAGNIEZDZENIE` (16 GOSUB, 8 FOR),
`?BLAD DYSKU`, `?BRAK PROGRAMU`, `?SLOT 0-9`. W programie dochodzi do nich `W LINII n`.

## Ograniczenia

Brak zmiennych tekstowych, tablic i liczb zmiennoprzecinkowych. Linia ma maksymalnie
78 znaków. Program jest przechowywany jako tekst (bez tokenizacji), co upraszcza
interpreter kosztem prędkości.

## Przykład

`sw/zgadnij.bas` to gra „zgadnij liczbę”. Najprościej wkleić jej treść do działającego
BASIC-a i wpisać `RUN`, a potem zapisać ją na dysk poleceniem `SAVE 0`.
