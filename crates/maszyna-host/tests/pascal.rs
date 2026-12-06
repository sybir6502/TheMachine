//! Testy kompilatora Pascala: programy kompilowane do .COM, uruchamiane w PS/M
//! na emulatorze Maszyny; sprawdzany jest wypisany tekst.

use maszyna_core::devices::aux::AuxLink;
use maszyna_core::{Machine, RamDisk, StopReason};
use maszyna_host::aux::Ft817Sim;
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
    let (out, _) = run_disk(&[("PROG.COM", com)], &format!("PROG\n{input}"), None);
    program_output(&out, "PROG")
}

/// Uruchamia PS/M z plikami na dysku; `keys` – polecenia po `A>`; `time` – zegar (Unix).
/// Zwraca cały tekst z terminala i obraz dysku.
fn run_disk(files: &[(&str, &[u8])], keys: &str, time: Option<u64>) -> (String, Vec<u8>) {
    run_disk_aux(files, keys, time, None)
}

/// Jak `run_disk`, z czymś podłączonym do portu AUX (np. symulatorem radia).
fn run_disk_aux(files: &[(&str, &[u8])], keys: &str, time: Option<u64>, aux: Option<&mut dyn AuxLink>) -> (String, Vec<u8>) {
    let mut img = vec![0u8; 256 * 1024];
    psm::format(&mut img, Some("Pascal")).unwrap();
    let mut fs = PsmFs::open(&mut img).unwrap();
    for (name, data) in files {
        fs.write(name, data).unwrap();
    }
    let keys = format!("B\n{keys}BYE\nQ\n");
    let mut ram = vec![0u8; 256 * 1024];
    let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(&keys), RamDisk { data: &mut img }, 2_000_000);
    if let Some(t) = time {
        m.sys.timer.set_unix_time(t);
    }
    if let Some(l) = aux {
        m.sys.aux.attach(l);
    }
    let r = m.run(2_000_000_000);
    let out = m.sys.terminal.host.output_text();
    assert_eq!(r, StopReason::Exit(0), "{out}");
    drop(m);
    (out.replace("\r\n", "\n"), img)
}

/// Tekst wypisany przez polecenie `cmd` (od `A>cmd` do następnego `A>`).
fn program_output(out: &str, cmd: &str) -> String {
    let start = format!("A>{cmd}\n");
    let a = out.find(&start).expect(out) + start.len();
    let b = out[a..].find("A>").map_or(out.len(), |b| a + b);
    out[a..b].to_string()
}

fn disk_file(img: &mut [u8], name: &str) -> Vec<u8> {
    PsmFs::open(img).unwrap().read(name).unwrap()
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

fn example_com(name: &str) -> Vec<u8> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/pascal").join(name);
    maszyna_pascal::compile_file(&p).unwrap_or_else(|e| panic!("{e}")).com
}

fn example(name: &str, input: &str) -> String {
    run_com(&example_com(name), input)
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

#[test]
fn text_typed_and_untyped_files() {
    let out = run(
        "program Pliki;
type Osoba = record imie: string[10]; wiek: integer end;
var
  t: text; s: string; i, n, a, b, suma, ile: integer;
  fo: file of Osoba; o: Osoba;
  fb: file; buf: array[1..300] of byte;
begin
  assign(t, 'test.txt');
  rewrite(t);
  writeln(t, 'Pierwsza linia');
  for i := 1 to 3 do writeln(t, i, ' ', i * 10);
  write(t, 'bez konca');
  close(t);
  append(t);
  writeln(t, ' linii');
  for i := 1 to 200 do writeln(t, 'linia numer ', i:3, ' ', copy('abcdefghijklmnopqrstuvwxyz', 1, i mod 27));
  close(t);
  reset(t);
  readln(t, s); writeln('[', s, ']');
  suma := 0;
  for i := 1 to 3 do begin read(t, a, b); readln(t); suma := suma + a + b end;
  writeln('suma ', suma);
  readln(t, s); writeln('[', s, ']');
  n := 0;
  while not eof(t) do begin readln(t, s); inc(n) end;
  writeln('linii ', n, ' ostatnia [', s, '] ', eoln(t));
  close(t);
  assign(fo, 'osoby.dat');
  rewrite(fo);
  for i := 1 to 50 do begin str(i, o.imie); o.imie := 'Osoba' + o.imie; o.wiek := 20 + i; write(fo, o) end;
  close(fo);
  reset(fo);
  writeln('osob ', filesize(fo));
  seek(fo, 41); read(fo, o); writeln(o.imie, ' ', o.wiek, ' poz ', filepos(fo));
  seek(fo, 2); o.wiek := 99; write(fo, o);
  seek(fo, filesize(fo)); o.imie := 'Ostatni'; write(fo, o);
  close(fo);
  reset(fo);
  writeln('osob ', filesize(fo));
  seek(fo, 2); read(fo, o); writeln(o.imie, ' ', o.wiek);
  seek(fo, 50); read(fo, o); writeln(o.imie, ' ', eof(fo));
  close(fo);
  assign(fb, 'test.txt');
  reset(fb, 1);
  longseek(fb, 0, 0, 16);
  blockread(fb, buf, 4);
  for i := 1 to 4 do write(chr(buf[i]));
  writeln(' rozmiar ', filesize(fb));
  reset(fb, 100);
  blockread(fb, buf, 3, ile);
  writeln('rekordow ', ile, ' ', chr(buf[1]), chr(buf[201]));
  close(fb);
  assign(t, 'brak.txt');
  {$I-} reset(t); {$I+}
  writeln('ioresult ', ioresult, ' ', ioresult);
  assign(t, 'test.txt'); rename(t, 'nowy.txt');
  assign(t, 'nowy.txt'); reset(t); readln(t, s); writeln(s); close(t);
  erase(t);
  {$I-} reset(t); {$I+} writeln('po erase ', ioresult);
  reset(t);
  writeln('tu nie dojdzie');
end.",
        "",
    );
    assert_eq!(
        out,
        "[Pierwsza linia]\nsuma 66\n[bez konca linii]\nlinii 200 ostatnia [linia numer 200 abcdefghijk] TRUE\n\
         osob 50\nOsoba42 62 poz 42\nosob 51\nOsoba42 99\nOstatni TRUE\n1 10 rozmiar 6272\nrekordow 3 Pe\n\
         ioresult 2 0\nPierwsza linia\npo erase 2\n\nBlad wykonania 2 (brak pliku)\n"
    );
}

#[test]
fn text_file_on_disk_and_write_errors() {
    let com = compile(
        "var t: text; i: integer;
begin
  {$I-} close(t); {$I+}
  writeln('zamkniety: ', ioresult);
  assign(t, 'lista.txt');
  rewrite(t);
  for i := 1 to 3 do writeln(t, 'wiersz ', i);
  close(t);
  reset(t);
  writeln(t, 'x');
end.",
    )
    .unwrap();
    let (out, mut img) = run_disk(&[("PROG.COM", &com)], "PROG\nTYPE LISTA.TXT\n", None);
    let out = program_output(&out, "PROG") + &program_output(&out, "TYPE LISTA.TXT");
    assert!(out.starts_with("zamkniety: 103\n"), "{out}");
    assert!(out.ends_with("\nBlad wykonania 105 (plik nie jest otwarty do zapisu)\nwiersz 1\nwiersz 2\nwiersz 3\n"), "{out}");
    // na dysku: CR LF i znak konca ^Z, reszta rekordu tez ^Z
    let data = disk_file(&mut img, "LISTA.TXT");
    assert_eq!(data.len(), 128);
    assert!(data.starts_with(b"wiersz 1\r\nwiersz 2\r\nwiersz 3\r\n\x1a"));
    assert!(data[30..].iter().all(|&b| b == 0x1a));
}

#[test]
fn clock_get_and_set() {
    let com = compile(
        "var r, m, d, dt, g, mi, s, s1: integer;
begin
  getdate(r, m, d, dt); gettime(g, mi, s, s1);
  writeln(r, '-', m, '-', d, ' ', dt, ' ', g, ':', mi, ':', s, ' ', mem[$FF32] and 1);
  setdate(2024, 2, 29); settime(23, 59, 58, 0);
  delay(2500);
  getdate(r, m, d, dt); gettime(g, mi, s, s1);
  writeln(r, '-', m, '-', d, ' ', dt, ' ', g, ':', mi, ':', s);
end.",
    )
    .unwrap();
    // 2026-12-06 14:30:15 UTC (niedziela)
    let (out, _) = run_disk(&[("PROG.COM", &com)], "PROG\n", Some(1_796_567_415));
    assert_eq!(program_output(&out, "PROG"), "2026-12-6 0 14:30:15 1\n2024-3-1 5 0:0:0\n");
}

#[test]
fn dbf_module_and_baza() {
    let com = example_com_src(
        "program DbTest;
{$I dbf.inc}
var db: TDbf; i: integer; s: string;
begin
  DbNowa(db);
  DbPole(db, 'znak', 'C', 12, 0);
  DbPole(db, 'data', 'D', 8, 0);
  DbPole(db, 'mhz', 'N', 10, 5);
  DbPole(db, 'ile', 'N', 5, 0);
  DbPole(db, 'qsl', 'L', 1, 0);
  if not DbUtworz(db, 'test.dbf') then writeln(DbBlad);
  for i := 1 to 40 do begin
    DbDopisz(db);
    str(i, s);
    DbUstaw(db, 'ZNAK', 'SP' + s + 'ABC');
    DbUstaw(db, 'data', '20261206');
    DbUstaw(db, 'mhz', '14.07400');
    DbUstawLiczbe(db, 'ile', i * 100);
    if odd(i) then DbUstaw(db, 'qsl', 'T') else DbUstaw(db, 'qsl', 'F');
  end;
  DbIdz(db, 3); DbUsun(db, true);
  DbZamknij(db);
  if not DbOtworz(db, 'BRAK.DBF') then writeln(DbBlad);
  if not DbOtworz(db, 'TEST.DBF') then writeln(DbBlad);
  writeln('rekordow ', db.liczba, ' pol ', db.ilePol, ' dlugosc ', db.dlRek);
  for i := 1 to db.ilePol do write(db.pola[i].nazwa, ':', db.pola[i].typ, db.pola[i].dl, ' ');
  writeln;
  DbIdz(db, 40); writeln('[', DbCzytaj(db, 'znak'), '] ', DbCzytajLiczbe(db, 'ile'), ' ', DbCzytaj(db, 'mhz'));
  DbIdz(db, 3); writeln(DbCzytaj(db, 'znak'), ' ', DbUsuniety(db));
  DbZamknij(db);
end.",
    );
    let baza = maszyna_asm::assemble_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/baza/baza.asm")).unwrap();
    let (lo, hi) = baza.range().unwrap();
    let baza = baza.image(lo, hi, 0);
    let (out, mut img) = run_disk(
        &[("PROG.COM", &com), ("BAZA.COM", &baza)],
        "PROG\nBAZA TEST\nLIST NEXT 4\nGO 40\n? ZNAK, ILE * 2, MHZ\nQUIT\n",
        Some(1_796_567_415),
    );
    assert_eq!(
        program_output(&out, "PROG"),
        "brak pliku BRAK.DBF\nrekordow 40 pol 5 dlugosc 37\nZNAK:C12 DATA:D8 MHZ:N10 ILE:N5 QSL:L1 \n[SP40ABC] 4000 14.07400\nSP3ABC TRUE\n"
    );
    let b = program_output(&out, "BAZA TEST");
    assert!(b.contains("      3 *SP3ABC       06.12.2026   14.07400   300 .T.\n"), "{b}");
    assert!(b.contains("SP40ABC"), "{b}");
    assert!(b.contains("8000"), "{b}");
    // nagłówek: dBASE III, data 2026-12-06, 40 rekordów, nagłówek 193 B, rekord 37 B
    let d = disk_file(&mut img, "TEST.DBF");
    assert_eq!(&d[..12], &[3, 126, 12, 6, 40, 0, 0, 0, 193, 0, 37, 0]);
    assert_eq!(d[193 + 40 * 37], 0x1a);
}

/// Program z `{$I}` szukającym plików w sw/pascal.
fn example_com_src(src: &str) -> Vec<u8> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/pascal");
    let mut loader = |n: &str| -> Result<(String, String), String> {
        let p = dir.join(n);
        std::fs::read_to_string(&p).map(|t| (n.to_string(), t)).map_err(|e| e.to_string())
    };
    maszyna_pascal::compile("test.pas", src, &mut loader).unwrap_or_else(|e| panic!("{e}")).com
}

#[test]
fn ham_radio_log() {
    let com = example_com("log.pas");
    let keys = "LOG\nsp9abc\njo90\n\
        sp5xyz\n\n\n\n\nJan\nWarszawa\nko02\n\n\
        N\nDL1ABC\n7.074\nft8\n-10\n-12\n\n\n\nfajne\n\
        SP5XYZ\n123\n3.7\n\n57\n\n\n\n\n\n\
        L\nS 5XY\nW\nU 2\nT\nDL1ABC\n\n\n\n\n\n\n\n\nE\nK\n\
        LOG\nL 4\nK\n";
    // 2026-12-06 14:30:15 UTC
    let (out, mut img) = run_disk(&[("LOG.COM", &com)], keys, Some(1_796_567_415));
    let log = program_output(&out, "LOG");
    for s in [
        "Nowy dziennik LOG.DBF\nSP9ABC, w dzienniku 0 QSO\nSP9ABC 14:30z> sp5xyz\n",
        "Zapisano QSO nr 1: SP5XYZ 20m 14.200 SSB 59/59\n",
        "Zapisano QSO nr 2: DL1ABC 40m 7.074 FT8 -10/-12 fajne\n",
        "Juz bylo 1 QSO z SP5XYZ, ostatnie:\n   1 06.12 14:30 SP5XYZ       20m      14.200 SSB    59/59   Jan\n",
        "Czestotliwosc MHz [7.074]: 123\nPoza pasmami amatorskimi\n",
        "Imie [Jan]: \nQTH [Warszawa]: \nLokator [KO02]: \n",
        "   2 06.12 14:30 DL1ABC       40m       7.074 FT8    -10/-12 \n",
        "Znaleziono: 2\n",
        "Lacznosci: 3\n   80m     1\n   40m     1\n   20m     1\n",
        "Usunac (T/N) [N]: T\n",
        "Zapisano QSO nr 4: DL1ABC 80m 3.7 FT8 59/59\n",
        "Zapisano 3 QSO do LOG.ADI\n",
    ] {
        assert!(log.contains(s), "brak: {s}\n{log}");
    }
    // po usunięciu QSO nr 2 znak DL1ABC nie jest powtórzeniem
    assert!(!log.contains("Juz bylo 1 QSO z DL1ABC"), "{log}");
    let again = &out[out.rfind("A>LOG\n").unwrap()..];
    assert!(again.contains("SP9ABC, w dzienniku 4 QSO\n"), "{again}");
    assert!(again.contains("   4 06.12 14:3"), "{again}");
    let adi = String::from_utf8(psm::trim_text(disk_file(&mut img, "LOG.ADI"))).unwrap();
    assert!(adi.contains("<ADIF_VER:5>3.1.4 <PROGRAMID:3>LOG <EOH>\r\n"), "{adi}");
    assert!(adi.contains("<CALL:6>SP5XYZ <QSO_DATE:8>20261206 <TIME_ON:4>1430 <BAND:3>20m <FREQ:6>14.200 <MODE:3>SSB <RST_SENT:2>59 <RST_RCVD:2>59 <NAME:3>Jan <QTH:8>Warszawa <GRIDSQUARE:4>KO02 <STATION_CALLSIGN:6>SP9ABC <MY_GRIDSQUARE:4>JO90 <EOR>\r\n"), "{adi}");
    assert!(!adi.contains("<COMMENT:5>fajne"), "{adi}");
    assert_eq!(adi.matches("<EOR>").count(), 3);
    assert_eq!(psm::trim_text(disk_file(&mut img, "LOG.CFG")), b"SP9ABC\r\nJO90\r\n4800\r\n");
}

#[test]
fn function_called_as_procedure() {
    let out = run(
        "var n: integer;
function Licz(k: integer): integer; begin n := n + k; Licz := n end;
function Napis(s: string): string; begin n := n + length(s); Napis := s + s end;
begin
  n := 0;
  Licz(5); Licz(10); Napis('abc');
  writeln(n)
end.",
        "",
    );
    assert_eq!(out, "18\n");
}

#[test]
fn ft817_cat() {
    let com = example_com_src(
        "{$I ft817.inc}
var m, e: string;
begin
  writeln('jest ', CatJest);
  if CatCzytaj(m, e) then writeln(m, ' ', e) else writeln('brak');
  writeln(CatUstawMHz('7.074'), CatUstawEmisje('CW'), CatUstawMHz('7,07a'), CatUstawEmisje('XX'));
  if CatCzytaj(m, e) then writeln(m, ' ', e);
  CatUstawMHz('145,5');
  CatPredkosc(Cat38400);
  if CatCzytaj(m, e) then writeln(m, ' ', e);
  writeln('S', CatSMetr);
  CatPTT(true);
  writeln('PTT ', CatOdp[0], ' S', CatSMetr);
  CatPTT(false)
end.",
    );
    let mut sim = Ft817Sim::new();
    let (out, _) = run_disk_aux(&[("PROG.COM", &com)], "PROG\n", None, Some(&mut sim));
    assert_eq!(program_output(&out, "PROG"), "jest TRUE\n14.20000 USB\nTRUETRUEFALSEFALSE\n7.07400 CW\n145.50000 CW\nS9\nPTT 0 S0\n");
    assert_eq!(sim.log[1], [0x00, 0x70, 0x74, 0x00, 0x01]);
    assert_eq!(sim.log[2], [0x02, 0, 0, 0, 0x07]);
    assert!(!sim.ptt);
    assert_eq!((sim.freq, sim.mode), (14_550_000, 2));
    // bez radia: port niepodłączony, odczyt się nie udaje
    let (out, _) = run_disk(&[("PROG.COM", &com)], "PROG\n", None);
    assert!(program_output(&out, "PROG").starts_with("jest FALSE\nbrak\n"));
}

#[test]
fn ham_radio_log_with_cat() {
    let com = example_com("log.pas");
    let keys = "LOG\nsp9abc\njo90\n9600\nR\nR 7.074\nR cw\nR 123\n\
        sp5xyz\n\n\n\n\n\n\n\n\nR ssb\n\
        sp5gdx cw 144,050 599 579  dobry odbior\ndl2xx -05 ft8\nsp9zz 999.5\nN SP5XYZ  559\nK\n";
    let mut sim = Ft817Sim::new();
    sim.mode = 0x0A; // DIG
    let (out, mut img) = run_disk_aux(&[("LOG.COM", &com)], keys, Some(1_796_567_415), Some(&mut sim));
    let log = program_output(&out, "LOG");
    for s in [
        "CAT: predkosc jak w menu radia (4800, 9600, 38400; 0 - bez CAT) [4800]: 9600\n",
        "Radio: 14.200 MHz DIG\n",
        "SP9ABC 14:30z 14.200 DIG> R\n14.200 MHz 20m DIG  S9\n",
        "SP9ABC 14:30z 14.200 DIG> R 7.074\n7.074 MHz 40m DIG  S9\n",
        "> R cw\n7.074 MHz 40m CW  S9\n",
        "> R 123\nPoza pasmami amatorskimi\n",
        "SP9ABC 14:30z 7.074 CW> sp5xyz\nCzestotliwosc MHz [7.074]: \nEmisja (SSB, CW, FM, FT8...) [CW]: \nRST nadany [599]: ",
        "Zapisano QSO nr 1: SP5XYZ 40m 7.074 CW 599/599\n",
        "> R ssb\n7.074 MHz 40m SSB  S9\n",
        "Zapisano QSO nr 2: SP5GDX 2m 144.050 CW 599/579 dobry odbior\n",
        "Zapisano QSO nr 3: DL2XX 40m 7.074 FT8 -05/59\n",
        "> sp9zz 999.5\nPoza pasmami amatorskimi: 999.5\n",
        "> N SP5XYZ  559\nJuz bylo 1 QSO z SP5XYZ, ostatnie:\n",
        "Zapisano QSO nr 4: SP5XYZ 40m 7.074 SSB 559/59\n",
    ] {
        assert!(log.contains(s), "brak: {s}\n{log}");
    }
    assert_eq!(psm::trim_text(disk_file(&mut img, "LOG.CFG")), b"SP9ABC\r\nJO90\r\n9600\r\n");
    drop(img);
    assert_eq!((sim.freq, sim.mode), (707_400, 0)); // SSB poniżej 10 MHz: LSB
}
