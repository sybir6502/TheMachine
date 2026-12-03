# BAZA – baza danych dla PS/M

`BAZA.COM` to baza danych dla systemu PS/M wzorowana na dBASE IV: polecenia wpisuje się
po kropce (`.`), dane trzyma w prawdziwych plikach **.DBF** (format dBASE III/IV), które
można przenieść na PC i otworzyć w dBASE, LibreOffice, Excelu czy Pythonie – i odwrotnie.
Nazwy poleceń i funkcji są takie jak w dBASE (po angielsku), komunikaty po polsku (bez
polskich znaków). Liczby są dziesiętne (BCD), więc `0.1 + 0.2` to dokładnie `0.3`.

Stan: **etap 1** – polecenia z kropki, wyrażenia, funkcje i zmienne. Dalej: indeksy
i sortowanie (etap 2), pełnoekranowe BROWSE/EDIT (etap 3), programy `.PRG` (etap 4).

## 1. Uruchomienie

```bash
maszyna fs put psm sw/baza/baza.asm      # asembluje do BAZA.COM na dysku psm
maszyna run --disk psm                   # w monitorze: B, potem:
```

```
A>BAZA                 (albo BAZA KLIENCI – od razu USE KLIENCI)
BAZA 1.0 - baza danych dla PS/M (pliki .DBF jak w dBASE IV)
HELP - lista polecen, QUIT - koniec
. 
```

Na Raspberry Pi Pico BAZA jest na wbudowanym dysku `BAZA` razem z przykładową bazą
`KLIENCI.DBF`: w monitorze `B BAZA`, potem `BAZA KLIENCI` (opis: [pico/README.md](../pico/README.md)).

Polecenia można skracać do 4 pierwszych liter (`DISP STRU`, `REPL`), wielkość liter nie ma
znaczenia (poza tekstem w cudzysłowach). `&&` zaczyna komentarz do końca linii, linia
zaczynająca się od `*` lub `NOTE` jest komentarzem. Esc albo Ctrl+C przerywa `LIST`
i inne polecenia przechodzące przez wiele rekordów. Ctrl+C na początku pustej linii wraca
do `A>` (baza jest zapisana po każdej zmianie, nic nie ginie).

## 2. Przykład

```
. CREATE KLIENCI
Pola: NAZWA,typ,dlugosc[,miejsca] (typ C N D L); pusta linia konczy
Pole  1: NAZWISKO,C,15
Pole  2: WIEK,N,3
Pole  3: SALDO,N,10,2
Pole  4: URODZ,D
Pole  5: VIP,L
Pole  6:
Utworzono baze, pol: 5
. APPEND
Rekord 1 (pusta pierwsza wartosc konczy)
NAZWISKO   : Kowalski
WIEK       : 45
SALDO      : 1234.5
URODZ      : 12.03.1981
VIP        : T
Rekord 2 (pusta pierwsza wartosc konczy)
NAZWISKO   :
. LIST
Rekord#  NAZWISKO        WIEK SALDO      URODZ      VIP
      1  Kowalski         45     1234.50 12.03.1981 .T.
. REPLACE SALDO WITH SALDO * 1.05 FOR WIEK > 40
Zmienione rekordy: 1
. LIST NAZWISKO, SALDO FOR VIP
. ? NAZWISKO, YEAR(URODZ), DATE() - URODZ
```

## 3. Polecenia

| polecenie | działanie |
|---|---|
| `CREATE plik` | nowa baza: pola wpisuje się po jednym (`NAZWA,typ,długość[,miejsca]`), pusta linia kończy; istniejący plik – pytanie `Zastapic (T/N)?` |
| `USE plik` | otwiera bazę (`.DBF` domyślnie; można podać dysk `B:PLIK`); samo `USE` zamyka |
| `CLOSE`, `CLOSE DATABASES` | zamyka bazę |
| `APPEND` | dopisuje rekordy: pyta o kolejne pola, pusta pierwsza wartość kończy; zła wartość – pytanie jeszcze raz |
| `APPEND BLANK` | dopisuje pusty rekord (potem `REPLACE`) |
| `LIST [zakres] [wyrażenia] [FOR w] [WHILE w] [OFF]` | wypisuje rekordy (domyślnie wszystkie); `OFF` – bez numerów rekordów |
| `DISPLAY [...]` | jak `LIST`, ale domyślnie tylko bieżący rekord |
| `LIST STRUCTURE`, `DISPLAY STRUCTURE` | opis pól bazy |
| `LIST MEMORY`, `DISPLAY MEMORY` | zmienne pamięciowe |
| `GO TOP`, `GO BOTTOM`, `GO n`, `GOTO n`, `n` | przejście do rekordu |
| `SKIP [n]` | o n rekordów naprzód (ujemne – wstecz) |
| `REPLACE [zakres] pole WITH w [, pole WITH w ...] [FOR w] [WHILE w]` | zmienia pola (domyślnie w bieżącym rekordzie) |
| `DELETE [zakres] [FOR w]` | zaznacza rekordy do usunięcia (`*` w `LIST`) |
| `RECALL [zakres] [FOR w]` | zdejmuje zaznaczenie |
| `PACK` | usuwa zaznaczone rekordy z pliku |
| `ZAP` | usuwa wszystkie rekordy (pyta o zgodę) |
| `LOCATE [zakres] FOR w` | szuka pierwszego rekordu spełniającego warunek: `Rekord = n` |
| `CONTINUE` | szuka następnego (z warunkiem ostatniego `LOCATE`) |
| `? w, ...` | wypisuje wartości w nowej linii; `??` – w bieżącej |
| `STORE w TO zm [, zm ...]`, `zm = w` | nadaje wartość zmiennej (do 64 zmiennych) |
| `RELEASE zm [, ...]`, `RELEASE ALL` | usuwa zmienne |
| `SET DECIMALS TO n` | miejsca po przecinku przy dzieleniu (0-6, domyślnie 2) |
| `SET DATE TO {dd.mm.rrrr}` | dzisiejsza data dla `DATE()` i nagłówka pliku (Maszyna nie ma zegara; domyślnie 01.01.1980) |
| `SET EXACT ON/OFF` | porównywanie napisów (niżej) |
| `SET DELETED ON/OFF` | `ON` – rekordy zaznaczone do usunięcia są pomijane |
| `DIR [maska]` | pliki na dysku (domyślnie `*.DBF`) |
| `CLEAR` | czyści ekran; `CLEAR ALL` – zamyka bazę i usuwa zmienne |
| `HELP` | lista poleceń |
| `QUIT` | zamyka bazę i wraca do `A>` |

**Zakres**: `ALL` (wszystkie), `NEXT n` (n rekordów od bieżącego), `RECORD n` (tylko rekord
n), `REST` (od bieżącego do końca). `FOR w` – tylko rekordy spełniające warunek, `WHILE w` –
dopóki warunek jest prawdziwy (od bieżącego rekordu). Bez zakresu `LIST` przechodzi
wszystkie rekordy, a `DISPLAY`, `REPLACE`, `DELETE`, `RECALL` – tylko bieżący; z samym
`FOR` – wszystkie.

## 4. Typy danych i wyrażenia

| typ | pole w pliku | stała w wyrażeniu | wypisanie |
|---|---|---|---|
| C – napis | do 254 znaków | `"tekst"`, `'tekst'`, `[tekst]` | jak jest |
| N – liczba | do 19 znaków, do 15 miejsc po przecinku | `12`, `-3.75` | wyrównana do prawej |
| D – data | 8 znaków `RRRRMMDD` | `{03.12.2026}`, `{}` – pusta | `03.12.2026` |
| L – logiczna | 1 znak `T`/`F` | `.T.`, `.F.` (`.Y.`, `.N.`) | `.T.` / `.F.` |

Liczby mają 14 cyfr przed przecinkiem i 6 po; mnożenie i dzielenie zaokrąglają do 6 miejsc,
wynik dzielenia wypisuje się z `SET DECIMALS` miejscami. Daty: 01.01.1900 – 31.12.2078
(rok dwucyfrowy: `rr < 50` to 20rr, inaczej 19rr).

Działania (od najsłabiej wiążących): `.OR.`, `.AND.`, `.NOT.` (`!`), porównania
`=` `==` `<>` `#` `!=` `<` `>` `<=` `>=` `$` (zawiera się w), `+` `-`, `*` `/` `%` (reszta),
znak `-`. Napisy: `+` skleja, `-` skleja przenosząc spacje z końca pierwszego na koniec
wyniku. Daty: `data + n`, `data - n`, `data - data` (liczba dni).

Porównanie napisów `=` przy `SET EXACT OFF` (domyślnie) sprawdza tylko tyle znaków, ile ma
prawy napis: `"Kowalski" = "Kow"` jest prawdą. `==` (i `SET EXACT ON`) porównuje całe napisy
(spacje na końcu nie mają znaczenia).

Nazwa w wyrażeniu to najpierw pole otwartej bazy, potem zmienna; `M->nazwa` to zawsze
zmienna.

## 5. Funkcje

| funkcja | wynik |
|---|---|
| `UPPER(c)`, `LOWER(c)` | wielkie / małe litery |
| `TRIM(c)` (`RTRIM`), `LTRIM(c)`, `ALLTRIM(c)` | bez spacji na końcu / początku / z obu stron |
| `SUBSTR(c, od [, ile])`, `LEFT(c, n)`, `RIGHT(c, n)` | fragment napisu |
| `LEN(c)`, `AT(szukany, c)` | długość; pozycja (0 – brak) |
| `SPACE(n)`, `REPLICATE(c, n)` | n spacji; napis powtórzony n razy |
| `STR(n [, dług [, miejsca]])`, `VAL(c)` | liczba jako napis (domyślnie 10 znaków, 0 miejsc); napis jako liczba |
| `INT(n)`, `ABS(n)`, `ROUND(n, miejsca)`, `MOD(a, b)` | część całkowita, wartość bezwzględna, zaokrąglenie, reszta (znak dzielnika) |
| `MAX(a, b)`, `MIN(a, b)` | dla liczb, dat i napisów |
| `CHR(n)`, `ASC(c)` | znak o kodzie n; kod pierwszego znaku |
| `IIF(warunek, a, b)` | a albo b |
| `RECNO()`, `RECCOUNT()` | numer bieżącego rekordu; liczba rekordów |
| `EOF()`, `BOF()`, `DELETED()`, `FOUND()` | koniec / początek pliku, rekord zaznaczony do usunięcia, wynik `LOCATE` |
| `DATE()` | dzisiejsza data (`SET DATE TO`) |
| `DTOC(d)`, `CTOD(c)`, `DTOS(d)` | data → `dd.mm.rrrr`; napis → data; data → `RRRRMMDD` |
| `DAY(d)`, `MONTH(d)`, `YEAR(d)` | dzień, miesiąc, rok |

## 6. Plik .DBF

Nagłówek 32 B: wersja `$03`, data ostatniej zmiany (rok-1900, miesiąc, dzień), liczba
rekordów (4 B), długość nagłówka (2 B), długość rekordu (2 B); dalej po 32 B na pole (nazwa
11 B, typ, długość w bajcie 16, miejsca w bajcie 17), znak `$0D`, rekordy (pierwszy bajt:
spacja albo `*` – zaznaczony do usunięcia) i znak końca `$1A`. Liczby w bajtach – od
młodszego (jak na PC). BAZA czyta też pliki dBASE IV z polem memo (wersja `$83`, pola M
widać jako `Memo`) i pola F (jak N). Najwięcej 64 pola, rekord do 1024 B.

Każde polecenie zmieniające bazę od razu zapisuje rekord, nagłówek i wpis katalogu, więc
plik jest zawsze poprawny. `PACK` i `ZAP` nie skracają pliku na dysku (PS/M, jak CP/M,
nie umie skracać plików) – rekordy za końcem są pomijane dzięki liczbie rekordów
w nagłówku.

Wymiana z PC:

```bash
maszyna fs get psm KLIENCI.DBF           # z dysku Maszyny na PC
maszyna fs put psm DANE.DBF              # z PC na dysk Maszyny
```

## 7. Pamięć programu

| adresy | zawartość |
|---|---|
| `$1000-$4FFF` | kod i zmienne programu (ok. 14 KB kodu) |
| `$7C00-$7FFF` | stos procesora (w dół) i stos wartości wyrażeń (64 komórki po 16 B) |
| `$8000-$8FFF` | napisy tymczasowe (wyniki funkcji w jednym wyrażeniu) |
| `$9000-$AFFF` | napisy zmiennych (sterta, upakowywana, gdy brakuje miejsca) |
| `$B000-$B7FF` | tablica zmiennych (64 × 32 B) |
| `$B800-$BBFF` | bufor bieżącego rekordu |
| `$BC00-$BFFF` | opis pól (64 × 16 B) |

Plik czytany jest bajtami przez bufor jednego rekordu CP/M (128 B) wywołaniami
swobodnymi BDOS 33/34. Do przerywania `LIST` służy funkcja PS/M 202 (`C_BRK`), która
sprawdza tylko Esc i Ctrl+C, a inne wpisane z wyprzedzeniem znaki zostawia.

Źródła: `sw/baza/baza.asm` (polecenia), `tekst.inc` (wejście, wyjście, analiza tekstu),
`liczby.inc` (BCD i daty), `dbf.inc` (pliki .DBF), `wyraz.inc` (wyrażenia, funkcje,
zmienne). Testy: `crates/maszyna-host/tests/baza.rs`.
