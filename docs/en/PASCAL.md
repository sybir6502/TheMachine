# Pascal for the Machine

This is a Pascal compiler for a dialect modelled on Turbo Pascal 3/7. It runs on the PC
(`maszyna pascal`), translates a program to 6809 assembly and produces a `.COM` program
for the PS/M system (see [SYSTEM.md](SYSTEM.md)). Every program includes a runtime
library for output, input, strings, sets and the heap. The library takes about 2.3 KB, so
the smallest program is about 2.5 KB. A program that uses files also gets about 1.5 KB of
file support.

Later stages will add the `real` type and graphics and sound modules. The long-term goal is
a compiler that also runs on the Machine itself.

## 1. Usage

```bash
maszyna pascal sw/pascal/hanoi.pas                 # → sw/pascal/hanoi.com
maszyna pascal prog.pas -o PROG.COM -l prog.asm     # -l: the generated assembly
maszyna fs put psm sw/pascal/hanoi.pas              # compiles and copies to the disk as HANOI.COM
maszyna run --disk psm                              # in the monitor: B, then A>HANOI
```

The compiler prints the program size and the address where the global variables end.
The heap starts there. Errors are reported as `file:line:column: message` (in Polish),
for example:

```text
błąd: gra.pas:12:9: niezgodne typy: oczekiwano integer, a jest string
```

The example programs are in `sw/pascal/`:

| file | what it shows |
|---|---|
| `zgadnij.pas` | number guessing: `random`, `readln`, `repeat` |
| `sito.pas` | sieve of Eratosthenes: a `boolean` array, `fillchar`, field width `i:5` |
| `hanoi.pas` | towers of Hanoi: recursion, `char` parameters |
| `notes.pas` | notebook: a linked list on the heap (`new`/`dispose`), records, `case` on characters, `val`, `pos` |
| `dbf.inc` | a module for `.DBF` files (dBASE, compatible with the BAZA program), included with `{$I dbf.inc}` |
| `ft817.inc` | Yaesu FT-817 radio control over CAT (the AUX port): frequency, mode, PTT, S-meter |
| `log.pas` | LOG – an amateur radio logbook on `.DBF` files with ADIF export ([LOG.md](LOG.md)) |

## 2. The language

### Types

| type | size | notes |
|---|---|---|
| `integer` | 2 | -32768..32767; arithmetic wraps around silently |
| `byte` | 1 | 0..255 |
| `char` | 1 | |
| `boolean` | 1 | `false`, `true` |
| enumerated | 1 | `(Mon, Tue, Wed)`; `ord`, `succ`, `pred`, `for` loops |
| subrange | 1 or 2 | `1..10`, `'a'..'z'` |
| `string[n]`, `string` | n+1 | `string` = `string[255]`; byte 0 holds the length |
| `array[a..b, ...] of T` | | indexed by numbers, characters or enumerations; `m[i, j]` or `m[i][j]` |
| `record ... end` | | no variant parts (`case`) |
| `set of T` | 32 | element numbers 0..255 |
| `^T`, `pointer` | 2 | `nil`, `new`, `dispose`, `^` |
| `text` | 439 | text file |
| `file`, `file of T` | 180 | untyped file (`blockread`/`blockwrite`) and typed file |

The compiler accepts `packed` but ignores it.

### Declarations

- `program Name;` is optional. `uses Crt;` (or any other unit) is accepted and ignored, because the screen procedures are built in.
- `const`:
  - plain constants: `N = 100; Title = 'Game';`;
  - set constants: `Digits = ['0'..'9'];`;
  - typed constants, which are initialised variables: `Days: array[1..3] of string[5] = ('mon', 'tue', 'wed');` or `P: Point = (x: 1; y: 2);`.
- `type`: a pointer may point to a type declared later (`PNode = ^Node;`).
- `var`: global variables are zeroed when the program starts. Local variables are not.
- Procedures and functions:
  - can be nested and can see the variables of enclosing procedures;
  - can be recursive and declared `forward`;
  - take parameters by value, by `var` or by `const` (which behaves like by value);
  - a `var s: string` parameter accepts a string of any maximum length;
  - functions can return ordinal types, pointers or `string`;
  - the result is assigned to the function name;
  - a function can be called like a procedure (the result is discarded, as in Turbo Pascal 7);
  - a file can only be passed as a `var` parameter.
- `{$I file}` includes a source file (the default extension is `.pas`). `{$I-}` and `{$I+}`
  turn off and on stopping the program on file errors (see [Files](#files)). Other
  directives are ignored.
- Comments: `{ }`, `(* *)`, `//`.

### Statements

`:=`, `begin ... end`, `if ... then ... else`, `case ... of ... else ... end` (with ranges
like `'a'..'z':`), `while`, `repeat ... until`, `for ... to/downto ... do`, `with`, `break`,
`continue`, `exit`, `halt`.

Boolean expressions use short-circuit evaluation, so `(p <> nil) and (p^.x > 0)` is safe.

### Expressions

- Operators:
  - arithmetic: `+ - * div mod`;
  - bitwise and logical: `and or xor not shl shr`;
  - comparisons: `= <> < <= > >=` on numbers, characters, strings, pointers and sets;
  - `in`.
- Hex numbers: `$FF`. Characters: `#13`, `'it''s'`.
- Type casts: `char(65)`, `byte(x)` (truncated to 0..255), `integer(c)`, `Colour(2)`, `PNode(q)`.
- Strings are joined with `+`. The result is cut to 255 characters, and on assignment to the
  variable's maximum length. `s[i]` is one character and `s[0]` is the length.
- Sets support `+` (union), `*` (intersection), `-` (difference), `=`, `<>` and `<=`/`>=`
  (inclusion). A set can be built from elements and ranges: `['a'..'f', 'x']`.

### Built-in procedures and functions

| | |
|---|---|
| input/output | `write`, `writeln` (with width `x:5`), `read`, `readln` (numbers, characters, strings), `eoln`, `readkey`, `keypressed` |
| screen (as in `Crt`) | `clrscr`, `clreol`, `gotoxy(x, y)` (ANSI sequences), `delay(ms)` |
| numbers | `abs`, `sqr`, `odd`, `succ`, `pred`, `ord`, `chr`, `hi`, `lo`, `swap`, `inc(x[, n])`, `dec(x[, n])`, `random(n)`, `randomize` |
| strings | `length`, `copy`, `concat`, `pos`, `delete`, `insert`, `upcase`, `str(x[:w], s)`, `val(s, x, code)` |
| memory | `new`, `dispose`, `memavail`, `maxavail`, `sizeof`, `fillchar`, `move`, `addr`, `ptr`, `mem[a]`, `memw[a]` |
| files | `assign`, `reset`, `rewrite`, `append`, `close`, `erase`, `rename`, `flush`, `eof`, `eoln(f)`, `seek`, `filepos`, `filesize`, `blockread`, `blockwrite`, `longseek`, `ioresult` |
| clock (as in `Dos`) | `getdate(y, m, d, weekday)`, `gettime(h, m, s, s100)`, `setdate(y, m, d)`, `settime(h, m, s, s100)` |
| other | `high`, `low`, `paramcount`, `paramstr(n)`, `halt[(code)]` |

`readln` reads a whole line with editing (Backspace). `read` of numbers and characters
takes the next items from the current line. `paramcount` and `paramstr` return the
command-line arguments (`A>PROG some args`).

`write` prints its items one by one. In `writeln('Result: ', f(x))` the text "Result: " is
printed before anything that `f` prints itself. Turbo Pascal behaves the same way.

The clock (`getdate`, `gettime`) is the Machine's real-time clock, which keeps UTC date and
time ([MEMORY_MAP.md](MEMORY_MAP.md#real-time-clock)). On the PC the emulator sets it from
the computer's clock. On the Pico it must be set after power-on (`setdate`, `settime`).
`mem[$FF32] and 1` tells whether it is set. `s100` is always 0.

### Files

Files live on PS/M disks. A name may include a drive (`'B:DATA.TXT'`); case does not matter.

```pascal
var t: text; s: string; n: integer;
begin
  assign(t, 'notes.txt');
  rewrite(t);                      { a new file (an old one is deleted) }
  writeln(t, 'First line');
  writeln(t, 12, ' ', 34);
  close(t);
  append(t);                       { add at the end }
  writeln(t, 'Appended');
  close(t);
  reset(t);                        { read from the start }
  while not eof(t) do begin
    readln(t, s);
    writeln(s)
  end;
  close(t)
end.
```

- **Text files** (`text`): `write`/`writeln`/`read`/`readln` with the file as the first
  argument, `eof(f)`, `eoln(f)`, `append`. Lines end with CR LF and `^Z` marks the end of
  the text (as in CP/M). A line can be up to 255 characters long.
- **Typed files** (`file of T`): `read(f, variable)`, `write(f, variable)`, `seek(f, n)`
  (from 0), `filepos`, `filesize`, `eof`. The file starts with a 4-byte header holding the
  number and size of components, as in Turbo Pascal 3 under CP/M, so `filesize` is exact.
- **Untyped files** (`file`): `reset(f, size)` and `rewrite(f, size)` set the record size
  (128 by default), `blockread(f, buffer, count[, result])`, `blockwrite(...)`, `seek`.
  Extension: `longseek(f, n, size, offset)` moves to byte `n * size + offset` (computed in
  24 bits, so it also works in files larger than 32 KB).
- `erase(f)` deletes a file, `rename(f, 'NEW.TXT')` renames it, `flush(f)` writes the
  buffer. Always call `close`, or the last changes may not reach the disk.

By default a file error stops the program (as in Turbo Pascal). After `{$I-}` the program
continues and `ioresult` returns the error code (0 = no error). Until `ioresult` is read,
further file operations are skipped:

```pascal
assign(t, 'setup.cfg');
{$I-} reset(t); {$I+}
if ioresult <> 0 then writeln('No file - using defaults');
```

### The dbf.inc module

`sw/pascal/dbf.inc` reads and writes `.DBF` files in dBASE III format. BAZA uses the same
format, so a file written in Pascal can be browsed and edited in BAZA, and the other way
round. Field types: `C` (string), `N` (number stored as text), `D` (date `YYYYMMDD`),
`L` (logical `T`/`F`). The names are Polish.

```pascal
{$I dbf.inc}
var db: TDbf; i: integer;
begin
  if not DbOtworz(db, 'CLIENTS.DBF') then begin
    DbNowa(db);                              { new file: fields, then DbUtworz }
    DbPole(db, 'NAME', 'C', 20, 0);
    DbPole(db, 'AGE', 'N', 3, 0);
    DbUtworz(db, 'CLIENTS.DBF')
  end;
  DbDopisz(db);                              { a new record at the end }
  DbUstaw(db, 'NAME', 'Smith');
  DbUstawLiczbe(db, 'AGE', 42);
  for i := 1 to db.liczba do begin
    DbIdz(db, i);
    if not DbUsuniety(db) then
      writeln(DbCzytaj(db, 'NAME'), ' ', DbCzytajLiczbe(db, 'AGE'))
  end;
  DbZamknij(db)
end.
```

| | |
|---|---|
| `DbOtworz(db, name)`, `DbZamknij(db)` | open (`false` if it fails – the reason is in `DbBlad`) and close |
| `DbNowa(db)`, `DbPole(db, name, type, len, decimals)`, `DbUtworz(db, name)` | a new file |
| `db.liczba`, `db.nr` | number of records, current record |
| `DbIdz(db, n)`, `DbDopisz(db)`, `DbZapisz(db)` | go to a record, append an empty record, save changes |
| `DbCzytaj(db, field)`, `DbCzytajLiczbe(db, field)` | field value (without surrounding spaces) |
| `DbUstaw(db, field, text)`, `DbUstawLiczbe(db, field, n)` | set a field (`N` aligned right) |
| `DbUsuniety(db)`, `DbUsun(db, yes)` | the deletion mark (`*`); BAZA's `PACK` removes the records from the file |

A changed record is written by `DbIdz`, `DbDopisz`, `DbZapisz` and `DbZamknij`. The record
count in the header is updated right away by `DbDopisz`. Up to 32767 records, records up to
1024 bytes.

### Runtime errors

The program prints a message and returns to `A>`:

| code | meaning |
|---|---|
| 2 | file not found (`reset`, `append`, `erase`, `rename`) |
| 100 | read past the end of file (`read` of a typed file, `blockread` without a result) |
| 101 | write error (disk or directory full) |
| 103 | file not open |
| 104 | file not open for input |
| 105 | file not open for output |
| 106 | invalid number in `read`/`readln` |
| 200 | division by zero |
| 203 | heap full (`new`) |
| 204 | invalid pointer in `dispose` |

Array indexes and ranges are not checked at run time. A constant index out of range is
reported at compile time.

### Not supported yet

- `real` and `/`;
- `goto`/`label`;
- variant records;
- `longint`/`word`;
- procedural parameters;
- units.

## 3. How it works

The compiler reads the program in a single pass.
- Statements are turned into code straight away.
- Expressions are first built into a typed tree, and constant parts are computed at compile time.
- The output is an assembly file that `maszyna-asm` assembles.

Program memory under PS/M:

| addresses | contents |
|---|---|
| `$1000` | runtime library (with file support when used), procedures, main program, constants |
| after the code | global variables (zeroed at start) |
| after the variables | the heap (`new`), growing up to 512 bytes below the stack |
| `$BFFF` down | the stack: procedure frames, locals, temporary strings |

Code generation:
- 16-bit values are computed in register D, addresses in X.
- U points to the current procedure's frame: `PSHS U; LEAU ,S; LEAS -n,S`.
- Parameters start at `4,U`. Nested procedures also get a link to the enclosing procedure's frame.
- Structured value parameters are copied by the called procedure.
- Temporary strings (256 bytes) and sets (32 bytes) get frame space only for the length of one statement.

The generated assembly (`-l`) is readable: each procedure has a label `_Pn` and each
global variable a label `_Vn`.
