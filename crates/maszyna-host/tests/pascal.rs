//! Testy kompilatora Pascala: programy kompilowane do .COM, uruchamiane w PS/M
//! na emulatorze Maszyny; sprawdzany jest wypisany tekst.

use maszyna_core::{Machine, RamDisk, StopReason};
use maszyna_host::psm::{self, PsmFs};
use maszyna_host::term::ScriptTerminal;
use maszyna_host::MONITOR_ROM;
use std::path::Path;

fn compile(src: &str) -> Result<Vec<u8>, String> {
    let mut no_files = |n: &str| -> Result<(String, String), String> { Err(format!("brak pliku {n}")) };
    maszyna_pascal::compile("test.pas", src, &mut no_files).map(|o| o.com).map_err(|e| e.to_string())
}

/// Kompiluje i uruchamia program; `input` – linie wpisane z klawiatury.
/// Zwraca tekst wypisany przez program (końce linii jako `\n`).
fn run(src: &str, input: &str) -> String {
    run_com(&compile(src).unwrap_or_else(|e| panic!("{e}")), input)
}

fn run_com(com: &[u8], input: &str) -> String {
    let mut img = vec![0u8; 256 * 1024];
    psm::format(&mut img, Some("Pascal")).unwrap();
    PsmFs::open(&mut img).unwrap().write("PROG.COM", com).unwrap();
    let keys = format!("B\nPROG\n{input}BYE\nQ\n");
    let mut ram = vec![0u8; 256 * 1024];
    let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(&keys), RamDisk { data: &mut img }, 2_000_000);
    let r = m.run(400_000_000);
    let out = m.sys.terminal.host.output_text();
    assert_eq!(r, StopReason::Exit(0), "{out}");
    let a = out.find("A>PROG\r\n").expect(&out) + 8;
    let b = out[a..].find("A>").map_or(out.len(), |b| a + b);
    out[a..b].replace("\r\n", "\n")
}

fn compile_err(src: &str) -> String {
    match compile(src) {
        Ok(_) => panic!("program powinien mieć błąd:\n{src}"),
        Err(e) => e,
    }
}

#[test]
fn arithmetic_and_output() {
    let out = run(
        "program P;
var i, n: integer; b: byte; c: char; ok: boolean;
begin
  writeln('Witaj z Pascala!');
  for i := 1 to 5 do write(i * i, ' ');
  writeln;
  writeln(-32768, ' ', 32767, ' ', 1000 div 7, ' ', 1000 mod 7, ' ', -7 div 2, ' ', -7 mod 2);
  writeln(3 + 4 * 5, ' ', (3 + 4) * 5, ' ', 100 - 2 - 3, ' ', -(5 - 8), ' ', 300 * 300);
  n := 12;
  writeln(n * 3, ' ', n * 10, ' ', n div 5, ' ', n shl 3, ' ', n shr 2, ' ', $FF and n, ' ', n or $100, ' ', n xor 5);
  b := 250; b := b + 10; c := 'x';
  writeln(b, ' ', ord(c), ' ', chr(ord(c) - 1), ' ', succ(c), ' ', pred(100), ' ', abs(-17), ' ', sqr(-9));
  ok := (n > 10) and not (n = 13) or false;
  writeln(ok, ' ', odd(n), ' ', n in [1..12], ' ', hi($1234), ' ', lo($1234), ' ', swap($1234) = $3412);
  writeln('[', 42:5, '][', -3:4, '][', 'ab':4, '][', 'z':3, '][', true:6, '][', 7:0, ']');
  writeln(maxint, ' ', sizeof(integer), sizeof(char), sizeof(string));
  writeln(byte(300), ' ', byte(n * 100), ' ', integer('A'), char(66), ' ', ord(high(boolean)));
end.",
        "",
    );
    assert_eq!(
        out,
        "Witaj z Pascala!\n1 4 9 16 25 \n\
         -32768 32767 142 6 -3 -1\n\
         23 35 95 3 24464\n\
         36 120 2 96 3 12 268 9\n\
         4 120 w y 99 17 81\n\
         TRUE FALSE TRUE 18 52 TRUE\n\
         [   42][  -3][  ab][  z][  TRUE][7]\n\
         32767 21256\n\
         44 176 65B 1\n"
    );
}

#[test]
fn procedures_functions_and_nesting() {
    let out = run(
        "program P;
var i, n: integer;

function Silnia(n: integer): integer;
begin
  if n <= 1 then Silnia := 1 else Silnia := n * Silnia(n - 1)
end;

function Fib(n: integer): integer;
begin
  if n < 2 then Fib := n else Fib := Fib(n - 1) + Fib(n - 2)
end;

procedure Zamien(var a, b: integer);
var t: integer;
begin
  t := a; a := b; b := t
end;

function Parzysta(n: integer): boolean; forward;
function Nieparzysta(n: integer): boolean;
begin
  if n = 0 then Nieparzysta := false else Nieparzysta := Parzysta(n - 1)
end;
function Parzysta(n: integer): boolean;
begin
  if n = 0 then Parzysta := true else Parzysta := Nieparzysta(n - 1)
end;

procedure Zewn(start: integer);
var licznik: integer;
  procedure Srodek(ile: integer);
    procedure Wewn;
    begin
      licznik := licznik + ile + start
    end;
  begin
    Wewn; Wewn
  end;
begin
  licznik := 0;
  Srodek(1); Srodek(10);
  writeln('zagniezdzone: ', licznik)
end;

function Szukaj(n: integer): integer;
var i: integer;
begin
  Szukaj := -1;
  for i := 1 to 100 do
    if i * i >= n then begin Szukaj := i; exit end
end;

function Max3(a, b, c: integer): integer;
  function Max2(x, y: integer): integer;
  begin
    if x > y then Max2 := x else Max2 := y
  end;
begin
  Max3 := Max2(Max2(a, b), c)
end;

function Wielka(c: char): char;
begin
  Wielka := upcase(c)
end;

begin
  writeln(Silnia(7), ' ', Fib(18));
  i := 3; n := 8; Zamien(i, n); writeln(i, ' ', n);
  writeln(Parzysta(10), ' ', Parzysta(7));
  Zewn(100);
  writeln(Szukaj(50), ' ', Szukaj(30000), ' ', Max3(4, 9, 2), ' ', Wielka('q'));
end.",
        "",
    );
    assert_eq!(out, "5040 2584\n8 3\nTRUE FALSE\nzagniezdzone: 422\n8 -1 9 Q\n");
}

#[test]
fn records_arrays_pointers_sets() {
    let out = run(
        "program P;
type
  Kolor = (Czerwony, Zielony, Niebieski);
  PWezel = ^Wezel;
  Wezel = record wart: integer; nast: PWezel end;
  Punkt = record x, y: integer; nazwa: string[10] end;
const
  Dni: array[1..3] of string[5] = ('pon', 'wt', 'sr');
  Kwadraty: array[0..4] of integer = (0, 1, 4, 9, 16);
  Start: Punkt = (x: 1; y: 2; nazwa: 'start');
  Samogloski = ['a', 'e', 'i', 'o', 'u', 'y'];
var
  i, n: integer;
  k: Kolor;
  lista, p: PWezel;
  pt, kopia: Punkt;
  tab: array[1..10] of integer;
  m: array[1..3, 1..3] of byte;
  ile: array['a'..'z'] of integer;
  s: string;
  c: char;
  zb: set of char;
  pk: array[1..5] of Punkt;
  avail: integer;
begin
  lista := nil;
  avail := memavail;
  for i := 1 to 5 do begin new(p); p^.wart := i * 10; p^.nast := lista; lista := p end;
  p := lista;
  while p <> nil do begin write(p^.wart, ' '); p := p^.nast end;
  writeln;
  while lista <> nil do begin p := lista^.nast; dispose(lista); lista := p end;
  writeln(memavail = avail);
  pt.x := 3; pt.y := 4; pt.nazwa := 'punkt A';
  with pt do writeln(nazwa, ': ', x * x + y * y);
  kopia := pt; kopia.x := 0; writeln(kopia.nazwa, kopia.x, kopia.y, pt.x);
  writeln(Start.nazwa, Start.x, Start.y, ' ', Dni[2], ' ', Kwadraty[4]);
  for i := 1 to 5 do begin pk[i].x := i; pk[i].nazwa := Dni[(i - 1) mod 3 + 1] end;
  i := 4; with pk[i] do writeln(x, nazwa);
  for i := 1 to 10 do tab[i] := i * i;
  n := 0; for i := 1 to 10 do n := n + tab[i]; writeln(n);
  for i := 1 to 3 do for n := 1 to 3 do m[i, n] := i * n;
  writeln(m[2, 3], ' ', m[3][3]);
  for k := Czerwony to Niebieski do
    case k of
      Czerwony: write('czerwony ');
      Zielony: write('zielony ');
    else write('inny(', ord(k), ') ')
    end;
  writeln;
  s := 'programowanie w pascalu'; n := 0;
  fillchar(ile, sizeof(ile), 0);
  for i := 1 to length(s) do begin
    if s[i] in Samogloski then inc(n);
    if s[i] in ['a'..'z'] then inc(ile[s[i]])
  end;
  writeln(n, ' ', ile['a'], ile['p'], ile['z']);
  zb := ['a'..'f'] + ['x'] - ['b'];
  c := 'c';
  writeln(c in zb, ' ', 'b' in zb, ' ', ['a', 'x'] <= zb, ' ', zb = ['a', 'c'..'f', 'x'], ' ', zb * ['e'..'z'] = ['e', 'f', 'x']);
end.",
        "",
    );
    assert_eq!(
        out,
        "50 40 30 20 10 \nTRUE\npunkt A: 25\npunkt A043\nstart12 wt 16\n4pon\n385\n6 9\n\
         czerwony zielony inny(2) \n9 420\nTRUE FALSE TRUE TRUE TRUE\n"
    );
}

#[test]
fn strings() {
    let out = run(
        "program P;
var s, t: string; krotki: string[5]; n, kod: integer;

function Odwroc(s: string): string;
var i: integer; w: string;
begin
  w := '';
  for i := length(s) downto 1 do w := w + s[i];
  Odwroc := w
end;

function Ramka(s: string): string;
begin
  Ramka := '[' + s + ']'
end;

procedure Dopisz(var s: string; c: char);
begin
  s := s + c + c
end;

begin
  s := 'Turbo Pascal';
  writeln(copy(s, 7, 6), '|', copy(s, 10, 50), '|', copy(s, 20, 2), '|', pos('Pas', s), '|', pos('x', s), '|', length(s));
  t := s; delete(t, 1, 6); writeln(t);
  insert('!!', t, 4); writeln(t);
  insert('<', t, 1); insert('>', t, 100); writeln(t);
  str(-1234:7, t); writeln('[', t, ']');
  str(99, t); writeln('[', t, ']');
  val('567', n, kod); writeln(n, ' ', kod);
  val('12x', n, kod); writeln(n, ' ', kod);
  val('$FF', n, kod); writeln(n, ' ', kod);
  writeln(Odwroc('Maszyna'), ' ', Ramka(Ramka('x') + Ramka(Odwroc('ab'))));
  krotki := 'abc'; Dopisz(krotki, 'd'); writeln(krotki, ' ', length(krotki));
  Dopisz(krotki, 'e'); writeln(krotki);
  krotki := 'dlugi napis'; writeln(krotki);
  s := 'abc';
  writeln(s < 'abd', s = 'abc', s > 'ab', 'a' < s, s <> 'ABC', concat(s, '-', 'x', s));
  s := ''; for n := 1 to 300 do s := s + chr(ord('a') + n mod 26);
  writeln(length(s), ' ', s[255]);
  s[1] := 'Z'; writeln(s[1], s[0] = chr(255));
end.",
        "",
    );
    assert_eq!(
        out,
        "Pascal|cal||7|0|12\nPascal\nPas!!cal\n<Pas!!cal>\n[  -1234]\n[99]\n567 0\n0 3\n255 0\n\
         anyzsaM [[x][ba]]\nabcdd 5\nabcdd\ndlugi\nTRUETRUETRUETRUETRUEabc-xabc\n255 v\nZTRUE\n"
    );
}

#[test]
fn input_and_runtime_errors() {
    let src = "program P;
var imie: string[12]; wiek, x, y: integer; c: char;
begin
  write('Imie? '); readln(imie);
  write('Wiek? '); readln(wiek);
  writeln('Czesc ', imie, ', za rok: ', wiek + 1);
  write('Dwie liczby: '); readln(x, y);
  writeln('suma = ', x + y);
  write('Znak: '); read(c); readln;
  writeln('[', c, ']');
  writeln(100 div (x - 12));
  writeln('tu nie dojdzie');
end.";
    let out = run(src, "Zbigniew Bardzo Dlugi\n41\n 12   30\nQwerty\n");
    assert_eq!(
        out,
        "Imie? Zbigniew Bardzo Dlugi\nWiek? 41\nCzesc Zbigniew Bar, za rok: 42\nDwie liczby:  12   30\nsuma = 42\n\
         Znak: Qwerty\n[Q]\n\nBlad wykonania 200 (dzielenie przez zero)\n"
    );
    let out = run(src, "Ala\n12x\n");
    assert!(out.ends_with("Wiek? 12x\n\nBlad wykonania 106 (zla liczba)\n"), "{out}");
}

#[test]
fn compile_errors() {
    let e = compile_err("program P;\nvar i: integer;\nbegin\n  i := 'abc'\nend.");
    assert!(e.contains("test.pas:4:8: niezgodne typy: oczekiwano integer, a jest string"), "{e}");
    let e = compile_err("begin\n  writeln(x)\nend.");
    assert!(e.contains("2:11: nieznana nazwa x"), "{e}");
    let e = compile_err("var i: integer;\nbegin\n  i := 1\n  i := 2\nend.");
    assert!(e.contains("4:3: oczekiwano ';' albo END"), "{e}");
    let e = compile_err("var r: integer;\nbegin r := 1.5 end.");
    assert!(e.contains("liczby rzeczywiste"), "{e}");
    let e = compile_err("var a: array[1..3] of integer;\nbegin a[4] := 0 end.");
    assert!(e.contains("indeks 4 poza zakresem 1..3"), "{e}");
    let e = compile_err("procedure X(var a: integer); begin end;\nbegin X(5) end.");
    assert!(e.contains("2:9: oczekiwano nazwy"), "{e}");
    let e = compile_err("begin if 1 then end.");
    assert!(e.contains("oczekiwano warunku"), "{e}");
}

fn example(name: &str, input: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/pascal").join(name);
    let o = maszyna_pascal::compile_file(&p).unwrap_or_else(|e| panic!("{e}"));
    run_com(&o.com, input)
}

#[test]
fn example_programs() {
    let out = example("sito.pas", "");
    assert!(out.starts_with("    2    3    5    7   11"), "{out}");
    assert!(out.ends_with(" 1997 1999\nLiczb pierwszych: 303\n"), "{out}");
    let out = example("hanoi.pas", "3\n");
    assert!(out.contains("   1: krazek 1 z A na C\n   2: krazek 2 z A na B\n"), "{out}");
    assert!(out.ends_with("   7: krazek 1 z A na C\nGotowe, ruchow: 7\n"), "{out}");
    let out = example("notes.pas", "D kupic mleko\nD zadzwonic do Ani\nD mleko dla kota\nS mleko\nU 1\nL\nX\nK\n");
    assert!(out.contains("> S mleko\n  1. kupic mleko\n  3. mleko dla kota\nZnaleziono: 2\n"), "{out}");
    assert!(out.contains("> L\n  2. zadzwonic do Ani\n  3. mleko dla kota\n> X\nNieznane polecenie\n"), "{out}");
    // Liczba jest losowa: kolejne próby 1, 2, 3...; po trafieniu następna linia to odpowiedź „nie”.
    let input: String = (1..=100).map(|i| format!("{i}\n")).collect();
    let out = example("zgadnij.pas", &format!("{input}N\n"));
    let n = out.matches("Za malo!").count();
    assert!(out.contains(&format!("Twoja proba: {}\nBrawo! Zgadles w {} ruchach.\nJeszcze raz (T/N)? ", n + 1, n + 1)), "{out}");
    assert_eq!(out.matches("Za duzo!").count(), 0, "{out}");
}

#[test]
fn example_programs_compile() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/pascal");
    let mut n = 0;
    for f in std::fs::read_dir(&dir).unwrap() {
        let p = f.unwrap().path();
        if p.extension().is_some_and(|e| e == "pas") {
            maszyna_pascal::compile_file(&p).unwrap_or_else(|e| panic!("{e}"));
            n += 1;
        }
    }
    assert!(n >= 3);
}
