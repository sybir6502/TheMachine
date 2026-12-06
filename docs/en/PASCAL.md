# Pascal for the Machine

This is a Pascal compiler for a dialect modelled on Turbo Pascal 3/7. It runs on the PC
(`maszyna pascal`), translates a program to 6809 assembly and produces a `.COM` program
for the PS/M system (see [SYSTEM.md](SYSTEM.md)). Every program includes a runtime
library for output, input, strings, sets and the heap. The library takes about 2.3 KB, so
the smallest program is about 2.5 KB.

This is stage one. Later stages will add the `real` type, files (`text`, `file of`) and
graphics and sound modules. The long-term goal is a compiler that also runs on the Machine
itself.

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
  - the result is assigned to the function name.
- `{$I file}` includes a source file (the default extension is `.pas`). Other directives are ignored.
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
| other | `high`, `low`, `paramcount`, `paramstr(n)`, `halt[(code)]` |

`readln` reads a whole line with editing (Backspace). `read` of numbers and characters
takes the next items from the current line. `paramcount` and `paramstr` return the
command-line arguments (`A>PROG some args`).

`write` prints its items one by one. In `writeln('Result: ', f(x))` the text "Result: " is
printed before anything that `f` prints itself. Turbo Pascal behaves the same way.

### Runtime errors

The program prints a message and returns to `A>`:

| code | meaning |
|---|---|
| 106 | invalid number in `read`/`readln` |
| 200 | division by zero |
| 203 | heap full (`new`) |
| 204 | invalid pointer in `dispose` |

Array indexes and ranges are not checked at run time. A constant index out of range is
reported at compile time.

### Not supported yet

- `real` and `/`;
- files (`text`, `file of`, `assign`, `reset`);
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
| `$1000` | runtime library, procedures, main program, constants |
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
