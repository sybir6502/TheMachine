# Pascal dla Maszyny

Kompilator Pascala w dialekcie wzorowanym na Turbo Pascalu 3/7. Działa na PC
(`maszyna pascal`) i tłumaczy program na asembler 6809. Wynikiem jest program `.COM` dla
systemu PS/M (zob. [SYSTEM.md](SYSTEM.md)). Do każdego programu dołączana jest biblioteka
uruchomieniowa: wypisywanie, czytanie, napisy, zbiory i sterta. Ma około 2,3 KB, więc
najmniejszy program zajmuje około 2,5 KB. Program używający plików dostaje jeszcze około
1,5 KB obsługi plików.

Typ `real` i moduły do grafiki i dźwięku przyjdą później. Docelowo kompilator ma działać
także na samej Maszynie.

## 1. Użycie

```bash
maszyna pascal sw/pascal/hanoi.pas                 # → sw/pascal/hanoi.com
maszyna pascal prog.pas -o PROG.COM -l prog.asm     # -l: wygenerowany asembler
maszyna fs put psm sw/pascal/hanoi.pas              # kompiluje i kopiuje na dysk jako HANOI.COM
maszyna run --disk psm                              # w monitorze: B, potem A>HANOI
```

Kompilator wypisuje rozmiar programu i adres, na którym kończą się zmienne globalne. Za
zmiennymi zaczyna się sterta. Błędy są podawane jako `plik:linia:kolumna: opis`, np.:

```text
błąd: gra.pas:12:9: niezgodne typy: oczekiwano integer, a jest string
```

Przykłady w `sw/pascal/`:

| plik | co pokazuje |
|---|---|
| `zgadnij.pas` | zgadywanka liczby: `random`, `readln`, `repeat` |
| `sito.pas` | sito Eratostenesa: tablica `boolean`, `fillchar`, formatowanie `i:5` |
| `hanoi.pas` | wieże Hanoi: rekurencja, parametry `char` |
| `notes.pas` | notatnik: lista na stercie (`new`/`dispose`), rekordy, `case` na znakach, `val`, `pos` |
| `dbf.inc` | moduł do plików `.DBF` (dBASE, zgodnych z programem BAZA), dołączany przez `{$I dbf.inc}` |
| `ft817.inc` | sterowanie radiem Yaesu FT-817 przez CAT (port AUX): częstotliwość, emisja, PTT, S-metr |
| `log.pas` | LOG – dziennik łączności krótkofalarskich na plikach `.DBF`, eksport ADIF ([LOG.md](LOG.md)) |

## 2. Język

### Typy

| typ | rozmiar | uwagi |
|---|---|---|
| `integer` | 2 | -32768..32767; arytmetyka zawija się bez błędu |
| `byte` | 1 | 0..255 |
| `char` | 1 | |
| `boolean` | 1 | `false`, `true` |
| wyliczeniowy | 1 | `(Pon, Wt, Sr)`; `ord`, `succ`, `pred`, pętle `for` |
| okrojony | 1 lub 2 | `1..10`, `'a'..'z'` |
| `string[n]`, `string` | n+1 | `string` = `string[255]`; bajt 0 to długość |
| `array[a..b, ...] of T` | | indeksy: liczby, znaki, typy wyliczeniowe; `m[i, j]` albo `m[i][j]` |
| `record ... end` | | bez części wariantowych (`case`) |
| `set of T` | 32 | elementy o numerach 0..255 |
| `^T`, `pointer` | 2 | `nil`, `new`, `dispose`, `^` |
| `text` | 439 | plik tekstowy |
| `file`, `file of T` | 180 | plik bez typu (`blockread`/`blockwrite`) i plik typowany |

`packed` jest akceptowane i nie ma znaczenia.

### Deklaracje

- `program Nazwa;` jest nieobowiązkowe. `uses Crt;` (i inne moduły) jest akceptowane i pomijane, bo procedury ekranu są wbudowane.
- `const`:
  - stałe zwykłe: `N = 100; Tytul = 'Gra';`;
  - stałe zbiorowe: `Cyfry = ['0'..'9'];`;
  - stałe typowane, które są zmiennymi z wartością początkową: `Dni: array[1..3] of string[5] = ('pon', 'wt', 'sr');` albo `P: Punkt = (x: 1; y: 2);`.
- `type`: wskaźnik może wskazywać typ zadeklarowany dalej (`PWezel = ^Wezel;`).
- `var`: zmienne globalne są zerowane na starcie programu. Zmienne lokalne nie są zerowane.
- Procedury i funkcje:
  - mogą być zagnieżdżone, z dostępem do zmiennych procedur zewnętrznych;
  - mogą być rekurencyjne i deklarowane z wyprzedzeniem (`forward`);
  - parametry przekazuje się przez wartość, `var` albo `const` (ten działa jak przez wartość);
  - `var s: string` przyjmuje napis o dowolnej długości maksymalnej (tzw. otwarty napis);
  - funkcja może zwracać typ porządkowy, wskaźnik albo `string`;
  - wynik przypisuje się do nazwy funkcji;
  - funkcję można wywołać jak procedurę (wynik jest pomijany, jak w Turbo Pascalu 7);
  - plik przekazuje się tylko jako parametr `var`.
- `{$I plik}` dołącza plik źródłowy (domyślne rozszerzenie `.pas`). `{$I-}` i `{$I+}`
  wyłączają i włączają kończenie programu przy błędach plików (zob. [Pliki](#pliki)).
  Pozostałe dyrektywy są pomijane.
- Komentarze: `{ }`, `(* *)`, `//`.

### Instrukcje

`:=`, `begin ... end`, `if ... then ... else`, `case ... of ... else ... end` (z zakresami
`'a'..'z':`), `while`, `repeat ... until`, `for ... to/downto ... do`, `with`, `break`,
`continue`, `exit`, `halt`. Wyrażenia logiczne są liczone skrótowo: `(p <> nil) and (p^.x > 0)`
jest bezpieczne.

### Wyrażenia

- Operatory:
  - arytmetyczne: `+ - * div mod`;
  - bitowe i logiczne: `and or xor not shl shr`;
  - porównania: `= <> < <= > >=` (dla liczb, znaków, napisów, wskaźników i zbiorów);
  - `in`.
- Liczby szesnastkowe: `$FF`. Znaki: `#13`, `'it''s'`.
- Rzutowania typów: `char(65)`, `byte(x)` (obcina do 0..255), `integer(c)`, `Kolor(2)`, `PWezel(q)`.
- Napisy łączy się przez `+`. Wynik jest obcinany do 255 znaków, a przy przypisaniu do
  długości maksymalnej zmiennej. Pojedynczy znak to `s[i]`, a `s[0]` to długość.
- Operacje na zbiorach: `+` (suma), `*` (iloczyn), `-` (różnica), `=`, `<>`, `<=`, `>=`
  (zawieranie). Zbiory można budować z elementów i zakresów: `['a'..'f', 'x']`.

### Procedury i funkcje wbudowane

| | |
|---|---|
| wejście/wyjście | `write`, `writeln` (z szerokością `x:5`), `read`, `readln` (liczby, znaki, napisy), `eoln`, `readkey`, `keypressed` |
| ekran (jak `Crt`) | `clrscr`, `clreol`, `gotoxy(x, y)` (sekwencje ANSI), `delay(ms)` |
| liczby | `abs`, `sqr`, `odd`, `succ`, `pred`, `ord`, `chr`, `hi`, `lo`, `swap`, `inc(x[, n])`, `dec(x[, n])`, `random(n)`, `randomize` |
| napisy | `length`, `copy`, `concat`, `pos`, `delete`, `insert`, `upcase`, `str(x[:w], s)`, `val(s, x, kod)` |
| pamięć | `new`, `dispose`, `memavail`, `maxavail`, `sizeof`, `fillchar`, `move`, `addr`, `ptr`, `mem[a]`, `memw[a]` |
| pliki | `assign`, `reset`, `rewrite`, `append`, `close`, `erase`, `rename`, `flush`, `eof`, `eoln(f)`, `seek`, `filepos`, `filesize`, `blockread`, `blockwrite`, `longseek`, `ioresult` |
| zegar (jak `Dos`) | `getdate(r, m, d, dzien_tyg)`, `gettime(g, m, s, s100)`, `setdate(r, m, d)`, `settime(g, m, s, s100)` |
| inne | `high`, `low`, `paramcount`, `paramstr(n)`, `halt[(kod)]` |

`readln` czyta całą linię z edycją (Backspace). `read` liczb i znaków bierze kolejne
elementy z bieżącej linii. Argumenty z wiersza poleceń (`A>PROG ala ma kota`) zwracają
`paramcount` i `paramstr`.

`write` wypisuje elementy po kolei. W `writeln('Wynik: ', f(x))` napis „Wynik: ” pojawi
się przed tym, co wypisze sama `f`. Tak samo działa Turbo Pascal.

Zegar (`getdate`, `gettime`) to zegar czasu rzeczywistego Maszyny, czyli data i godzina UTC
([MAPA_PAMIECI.md](MAPA_PAMIECI.md#zegar-czasu-rzeczywistego)). Na PC emulator ustawia go
z zegara komputera. Na Pico po włączeniu trzeba go ustawić (`setdate`, `settime`). Czy jest
ustawiony, pokazuje `mem[$FF32] and 1`. `s100` jest zawsze 0.

### Pliki

Pliki leżą na dyskach PS/M. Nazwa może zawierać dysk (`'B:DANE.TXT'`), a wielkość liter nie
ma znaczenia.

```pascal
var t: text; s: string; n: integer;
begin
  assign(t, 'notatki.txt');
  rewrite(t);                      { nowy plik (stary jest usuwany) }
  writeln(t, 'Pierwsza linia');
  writeln(t, 12, ' ', 34);
  close(t);
  append(t);                       { dopisywanie na końcu }
  writeln(t, 'Dopisane');
  close(t);
  reset(t);                        { czytanie od początku }
  while not eof(t) do begin
    readln(t, s);
    writeln(s)
  end;
  close(t)
end.
```

- **Pliki tekstowe** (`text`): `write`/`writeln`/`read`/`readln` z plikiem jako pierwszym
  argumentem, `eof(f)`, `eoln(f)`, `append`. Linie kończą się CR LF, a koniec tekstu
  oznacza `^Z` (jak w CP/M). Linia może mieć do 255 znaków.
- **Pliki typowane** (`file of T`): `read(f, zmienna)`, `write(f, zmienna)`, `seek(f, n)`
  (od 0), `filepos`, `filesize`, `eof`. Plik zaczyna się 4-bajtowym nagłówkiem z liczbą
  i rozmiarem składowych, jak w Turbo Pascalu 3 pod CP/M, więc `filesize` jest dokładne.
- **Pliki bez typu** (`file`): `reset(f, rozmiar)` i `rewrite(f, rozmiar)` ustalają rozmiar
  rekordu (domyślnie 128), `blockread(f, bufor, ile[, wynik])`, `blockwrite(...)`, `seek`.
  Rozszerzenie: `longseek(f, n, rozmiar, przesunięcie)` ustawia pozycję na bajt
  `n * rozmiar + przesunięcie` (liczone na 24 bitach, więc działa też w plikach większych
  niż 32 KB).
- `erase(f)` usuwa plik, `rename(f, 'NOWA.TXT')` zmienia nazwę, `flush(f)` zapisuje bufor.
  Zawsze trzeba wywołać `close`, inaczej ostatnie zmiany mogą nie trafić na dysk.

Błąd pliku domyślnie kończy program (jak w Turbo Pascalu). Po `{$I-}` program działa dalej,
a kod błędu zwraca `ioresult` (0 = bez błędu). Do czasu odczytania `ioresult` kolejne
operacje na plikach są pomijane:

```pascal
assign(t, 'ustaw.cfg');
{$I-} reset(t); {$I+}
if ioresult <> 0 then writeln('Brak pliku - ustawienia domyślne');
```

### Moduł dbf.inc

`sw/pascal/dbf.inc` czyta i zapisuje pliki `.DBF` w formacie dBASE III. To ten sam format,
którego używa BAZA, więc plik zapisany w Pascalu można przeglądać i zmieniać w BAZA,
i odwrotnie. Pola: `C` (napis), `N` (liczba zapisana tekstem), `D` (data `RRRRMMDD`),
`L` (logiczna `T`/`F`).

```pascal
{$I dbf.inc}
var db: TDbf; i: integer;
begin
  if not DbOtworz(db, 'KLIENCI.DBF') then begin
    DbNowa(db);                              { nowy plik: pola, potem DbUtworz }
    DbPole(db, 'NAZWISKO', 'C', 20, 0);
    DbPole(db, 'WIEK', 'N', 3, 0);
    DbUtworz(db, 'KLIENCI.DBF')
  end;
  DbDopisz(db);                              { nowy rekord na końcu }
  DbUstaw(db, 'NAZWISKO', 'Kowalski');
  DbUstawLiczbe(db, 'WIEK', 42);
  for i := 1 to db.liczba do begin
    DbIdz(db, i);
    if not DbUsuniety(db) then
      writeln(DbCzytaj(db, 'NAZWISKO'), ' ', DbCzytajLiczbe(db, 'WIEK'))
  end;
  DbZamknij(db)
end.
```

| | |
|---|---|
| `DbOtworz(db, nazwa)`, `DbZamknij(db)` | otwarcie (`false`, gdy się nie da – opis w `DbBlad`) i zamknięcie |
| `DbNowa(db)`, `DbPole(db, nazwa, typ, dł, miejsca)`, `DbUtworz(db, nazwa)` | nowy plik |
| `db.liczba`, `db.nr` | liczba rekordów, bieżący rekord |
| `DbIdz(db, n)`, `DbDopisz(db)`, `DbZapisz(db)` | przejście do rekordu, nowy pusty rekord, zapis zmian |
| `DbCzytaj(db, pole)`, `DbCzytajLiczbe(db, pole)` | wartość pola (bez spacji na brzegach) |
| `DbUstaw(db, pole, napis)`, `DbUstawLiczbe(db, pole, n)` | zmiana pola (`N` wyrównane do prawej) |
| `DbUsuniety(db)`, `DbUsun(db, tak)` | znacznik usunięcia (`*`); rekordy usuwa z pliku `PACK` w BAZA |

Zmieniony rekord jest zapisywany przy `DbIdz`, `DbDopisz`, `DbZapisz` i `DbZamknij`, a liczba
rekordów w nagłówku od razu przy `DbDopisz`. Plik do 32767 rekordów, rekord do 1024 bajtów.

### Błędy wykonania

Program kończy się komunikatem i wraca do `A>`:

| kod | znaczenie |
|---|---|
| 2 | brak pliku (`reset`, `append`, `erase`, `rename`) |
| 100 | odczyt za końcem pliku (`read` pliku typowanego, `blockread` bez wyniku) |
| 101 | błąd zapisu (dysk albo katalog pełny) |
| 103 | plik nie jest otwarty |
| 104 | plik nie jest otwarty do odczytu |
| 105 | plik nie jest otwarty do zapisu |
| 106 | zła liczba przy `read`/`readln` |
| 200 | dzielenie przez zero |
| 203 | brak pamięci na stercie (`new`) |
| 204 | zły wskaźnik przy `dispose` |

Indeksy tablic i zakresy nie są sprawdzane w czasie wykonania. Stałe indeksy poza
zakresem są wykrywane przy kompilacji.

### Czego nie ma (w tym etapie)

- `real` i `/`;
- `goto`/`label`;
- rekordy wariantowe;
- `longint`/`word`;
- procedury jako parametry;
- moduły (`unit`).

## 3. Jak to działa

Kompilator czyta program w jednym przebiegu.
- Instrukcje są od razu zamieniane na kod.
- Wyrażenia najpierw tworzą drzewo z typami. Stałe są w nim liczone przy kompilacji.
- Wynik trafia do pliku asemblera, który składa `maszyna-asm`.

Pamięć programu w PS/M:

| adresy | zawartość |
|---|---|
| `$1000` | biblioteka uruchomieniowa (z obsługą plików, jeśli są używane), procedury, program główny, stałe |
| za kodem | zmienne globalne (zerowane przy starcie) |
| za zmiennymi | sterta (`new`) rosnąca w górę, do 512 bajtów od stosu |
| `$BFFF` w dół | stos: ramki procedur, zmienne lokalne, napisy tymczasowe |

Kod:
- Wartości 16-bitowe są liczone w rejestrze D, adresy w X.
- U wskazuje ramkę bieżącej procedury: `PSHS U; LEAU ,S; LEAS -n,S`.
- Parametry leżą od `4,U`. Procedury zagnieżdżone dostają dodatkowo wskaźnik ramki procedury otaczającej.
- Struktury przekazywane przez wartość są kopiowane przez wywoływaną procedurę.
- Napisy tymczasowe (256 bajtów) i zbiory (32 bajty) dostają miejsce w ramce tylko na czas jednej instrukcji.

Wygenerowany asembler (`-l`) można czytać: każda procedura ma etykietę `_Pn`, a zmienne
globalne `_Vn`.
