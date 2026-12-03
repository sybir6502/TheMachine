# BAZA – a database for PS/M

`BAZA.COM` ("baza" is Polish for database) is a database for the PS/M operating system
modelled on dBASE IV: commands are typed at the dot prompt (`.`), and data lives in real
**.DBF** files (the dBASE III/IV format), which can be moved to a PC and opened in dBASE,
LibreOffice, Excel or Python – and the other way round. Command and function names are the
dBASE ones (English); messages are in Polish (without diacritics). Numbers are decimal
(BCD), so `0.1 + 0.2` is exactly `0.3`.

Status: **stage 1** – dot-prompt commands, expressions, functions and variables. Next:
indexes and sorting (stage 2), full-screen BROWSE/EDIT (stage 3), `.PRG` programs (stage 4).

## 1. Starting

```bash
maszyna fs put psm sw/baza/baza.asm      # assembles to BAZA.COM on the psm disk
maszyna run --disk psm                   # in the monitor: B, then:
```

```
A>BAZA                 (or BAZA CUSTOMERS – USE CUSTOMERS straight away)
BAZA 1.0 - baza danych dla PS/M (pliki .DBF jak w dBASE IV)
HELP - lista polecen, QUIT - koniec
. 
```

On the Raspberry Pi Pico, BAZA is on the built-in `BAZA` disk together with the sample database
`KLIENCI.DBF`: type `B BAZA` in the monitor, then `BAZA KLIENCI` (see
[pico/README.md](../../pico/README.md)).

Commands may be shortened to their first 4 letters (`DISP STRU`, `REPL`); case does not
matter (except inside quotes). `&&` starts a comment to the end of the line; a line
starting with `*` or `NOTE` is a comment. Esc or Ctrl+C interrupts `LIST` and other commands
that walk many records. Ctrl+C at the start of an empty line returns to `A>` (the database
is saved after every change, nothing is lost).

## 2. Example

```
. CREATE CUSTOMERS
Pola: NAZWA,typ,dlugosc[,miejsca] (typ C N D L); pusta linia konczy
Pole  1: NAME,C,15
Pole  2: AGE,N,3
Pole  3: BALANCE,N,10,2
Pole  4: BORN,D
Pole  5: VIP,L
Pole  6:
Utworzono baze, pol: 5
. APPEND
Rekord 1 (pusta pierwsza wartosc konczy)
NAME       : Smith
AGE        : 45
BALANCE    : 1234.5
BORN       : 12.03.1981
VIP        : T
Rekord 2 (pusta pierwsza wartosc konczy)
NAME       :
. LIST
Rekord#  NAME            AGE BALANCE    BORN       VIP
      1  Smith            45    1234.50 12.03.1981 .T.
. REPLACE BALANCE WITH BALANCE * 1.05 FOR AGE > 40
Zmienione rekordy: 1
. LIST NAME, BALANCE FOR VIP
. ? NAME, YEAR(BORN), DATE() - BORN
```

`CREATE` asks for fields (`Pole` = field, an empty line ends); `APPEND` asks for each field
of a new record (`Rekord` = record), and an empty first value ends.

## 3. Commands

| command | action |
|---|---|
| `CREATE file` | new database: fields entered one per line (`NAME,type,length[,decimals]`), an empty line ends; for an existing file it asks `Zastapic (T/N)?` (replace, yes/no) |
| `USE file` | opens a database (`.DBF` by default; a drive may be given: `B:FILE`); `USE` alone closes |
| `CLOSE`, `CLOSE DATABASES` | closes the database |
| `APPEND` | adds records: asks for each field, an empty first value ends; a bad value is asked again (`Zla wartosc`) |
| `APPEND BLANK` | adds an empty record (then `REPLACE`) |
| `LIST [scope] [expressions] [FOR c] [WHILE c] [OFF]` | lists records (all by default); `OFF` – without record numbers |
| `DISPLAY [...]` | like `LIST`, but the current record by default |
| `LIST STRUCTURE`, `DISPLAY STRUCTURE` | field descriptions |
| `LIST MEMORY`, `DISPLAY MEMORY` | memory variables |
| `GO TOP`, `GO BOTTOM`, `GO n`, `GOTO n`, `n` | moves to a record |
| `SKIP [n]` | n records forward (negative – backward) |
| `REPLACE [scope] field WITH e [, field WITH e ...] [FOR c] [WHILE c]` | changes fields (in the current record by default) |
| `DELETE [scope] [FOR c]` | marks records for deletion (`*` in `LIST`) |
| `RECALL [scope] [FOR c]` | unmarks them |
| `PACK` | removes marked records from the file |
| `ZAP` | removes all records (asks first) |
| `LOCATE [scope] FOR c` | finds the first record meeting the condition: `Rekord = n` |
| `CONTINUE` | finds the next one (with the last `LOCATE` condition) |
| `? e, ...` | prints values on a new line; `??` – on the current one |
| `STORE e TO v [, v ...]`, `v = e` | assigns a variable (up to 64 variables) |
| `RELEASE v [, ...]`, `RELEASE ALL` | removes variables |
| `SET DECIMALS TO n` | decimals of division results (0-6, default 2) |
| `SET DATE TO {dd.mm.yyyy}` | today's date for `DATE()` and the file header (the Machine has no clock; default 01.01.1980) |
| `SET EXACT ON/OFF` | string comparison (below) |
| `SET DELETED ON/OFF` | `ON` – records marked for deletion are skipped |
| `DIR [mask]` | files on the disk (`*.DBF` by default) |
| `CLEAR` | clears the screen; `CLEAR ALL` – closes the database and removes variables |
| `HELP` | command list |
| `QUIT` | closes the database and returns to `A>` |

**Scope**: `ALL`, `NEXT n` (n records from the current one), `RECORD n` (record n only),
`REST` (from the current record to the end). `FOR c` – only records meeting the condition,
`WHILE c` – while the condition holds (from the current record). Without a scope `LIST`
walks all records, while `DISPLAY`, `REPLACE`, `DELETE`, `RECALL` use the current one; with
just `FOR` – all records.

Messages: `Blad skladni` syntax error, `Niezgodne typy danych` type mismatch, `Nie ma pola
ani zmiennej` no such field or variable, `Brak otwartej bazy` no database open, `Koniec
pliku` end of file, `Zmienione/Usuniete/Przywrocone rekordy: n` records replaced / deleted /
recalled, `Koniec zakresu LOCATE` end of LOCATE scope.

## 4. Data types and expressions

| type | field in the file | constant | printed as |
|---|---|---|---|
| C – character | up to 254 chars | `"text"`, `'text'`, `[text]` | as is |
| N – numeric | up to 19 chars, up to 15 decimals | `12`, `-3.75` | right-aligned |
| D – date | 8 chars `YYYYMMDD` | `{03.12.2026}`, `{}` – empty | `03.12.2026` |
| L – logical | 1 char `T`/`F` | `.T.`, `.F.` (`.Y.`, `.N.`) | `.T.` / `.F.` |

Numbers have 14 digits before the point and 6 after; multiplication and division round to
6 places, and a division result prints with `SET DECIMALS` places. Dates: 01.01.1900 –
31.12.2078 (two-digit year: `yy < 50` means 20yy, otherwise 19yy).

Operators (loosest first): `.OR.`, `.AND.`, `.NOT.` (`!`), comparisons `=` `==` `<>` `#`
`!=` `<` `>` `<=` `>=` `$` (is contained in), `+` `-`, `*` `/` `%` (remainder), unary `-`.
Strings: `+` concatenates, `-` concatenates moving the trailing spaces of the first to the
end. Dates: `date + n`, `date - n`, `date - date` (days).

String `=` with `SET EXACT OFF` (the default) compares only as many characters as the
right-hand string has: `"Smith" = "Sm"` is true. `==` (and `SET EXACT ON`) compares whole
strings (trailing spaces do not matter).

A name in an expression is first a field of the open database, then a variable;
`M->name` is always a variable.

## 5. Functions

| function | result |
|---|---|
| `UPPER(c)`, `LOWER(c)` | upper / lower case |
| `TRIM(c)` (`RTRIM`), `LTRIM(c)`, `ALLTRIM(c)` | without trailing / leading / both spaces |
| `SUBSTR(c, from [, count])`, `LEFT(c, n)`, `RIGHT(c, n)` | part of a string |
| `LEN(c)`, `AT(sought, c)` | length; position (0 – not found) |
| `SPACE(n)`, `REPLICATE(c, n)` | n spaces; a string repeated n times |
| `STR(n [, len [, dec]])`, `VAL(c)` | number as string (10 chars, 0 decimals by default); string as number |
| `INT(n)`, `ABS(n)`, `ROUND(n, dec)`, `MOD(a, b)` | integer part, absolute value, rounding, remainder (sign of the divisor) |
| `MAX(a, b)`, `MIN(a, b)` | numbers, dates and strings |
| `CHR(n)`, `ASC(c)` | character with code n; code of the first character |
| `IIF(cond, a, b)` | a or b |
| `RECNO()`, `RECCOUNT()` | current record number; number of records |
| `EOF()`, `BOF()`, `DELETED()`, `FOUND()` | end / beginning of file, record marked for deletion, `LOCATE` result |
| `DATE()` | today's date (`SET DATE TO`) |
| `DTOC(d)`, `CTOD(c)`, `DTOS(d)` | date → `dd.mm.yyyy`; string → date; date → `YYYYMMDD` |
| `DAY(d)`, `MONTH(d)`, `YEAR(d)` | day, month, year |

## 6. The .DBF file

A 32-byte header: version `$03`, date of the last change (year-1900, month, day), record
count (4 B), header length (2 B), record length (2 B); then 32 B per field (name 11 B,
type, length at byte 16, decimals at byte 17), a `$0D` byte, the records (first byte: a
space, or `*` when marked for deletion) and the `$1A` end marker. Multi-byte numbers are
little-endian (as on a PC). BAZA also reads dBASE IV files with memo fields (version `$83`;
M fields show as `Memo`) and F fields (treated as N). At most 64 fields, records up to
1024 bytes.

Every command that changes the database writes the record, the header and the directory
entry at once, so the file is always valid. `PACK` and `ZAP` do not shorten the file on the
disk (PS/M, like CP/M, cannot truncate files) – records past the end are ignored thanks to
the record count in the header.

Exchanging files with a PC:

```bash
maszyna fs get psm KLIENCI.DBF           # from the Machine's disk to the PC
maszyna fs put psm DATA.DBF              # from the PC to the Machine's disk
```

## 7. Program memory

| addresses | contents |
|---|---|
| `$1000-$4FFF` | program code and variables (about 14 KB of code) |
| `$7C00-$7FFF` | CPU stack (downwards) and the expression value stack (64 cells of 16 B) |
| `$8000-$8FFF` | temporary strings (function results within one expression) |
| `$9000-$AFFF` | variable strings (a heap, compacted when it runs out) |
| `$B000-$B7FF` | variable table (64 × 32 B) |
| `$B800-$BBFF` | current record buffer |
| `$BC00-$BFFF` | field descriptions (64 × 16 B) |

The file is read byte by byte through a one-record CP/M buffer (128 B) with the random
access BDOS calls 33/34. Interrupting `LIST` uses PS/M function 202 (`C_BRK`), which checks
only for Esc and Ctrl+C and leaves other typed-ahead characters alone.

Sources: `sw/baza/baza.asm` (commands), `tekst.inc` (input, output, parsing), `liczby.inc`
(BCD and dates), `dbf.inc` (.DBF files), `wyraz.inc` (expressions, functions, variables).
Tests: `crates/maszyna-host/tests/baza.rs`.
