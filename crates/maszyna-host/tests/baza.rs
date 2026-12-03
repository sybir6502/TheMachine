//! Testy programu BAZA.COM (baza danych dla PS/M wzorowana na dBASE IV).
//! Pliki .DBF zapisane przez BAZA są sprawdzane po stronie PC, a pliki
//! przygotowane na PC – czytane przez BAZA.

use maszyna_core::{Machine, RamDisk, StopReason};
use maszyna_host::psm::{self, PsmFs};
use maszyna_host::term::ScriptTerminal;
use maszyna_host::MONITOR_ROM;
use std::path::Path;

fn baza_com() -> Vec<u8> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/baza/baza.asm");
    let a = maszyna_asm::assemble_file(&p).unwrap_or_else(|e| panic!("{e:?}"));
    let (lo, hi) = a.range().unwrap();
    assert_eq!(lo, 0x1000);
    assert!(hi < 0x7000, "kod BAZA za długi: ${hi:04X}");
    a.image(lo, hi, 0)
}

fn disk() -> Vec<u8> {
    let mut img = vec![0u8; 1024 * 1024];
    psm::format(&mut img, Some("Dane")).unwrap();
    let mut fs = PsmFs::open(&mut img).unwrap();
    fs.write("BAZA.COM", &baza_com()).unwrap();
    img
}

/// Uruchamia `BAZA args` z poleceniami `cmds` (po nich QUIT i wyjście z systemu).
/// Zwraca tekst wypisany przez BAZA (od banera do pożegnania).
fn run(img: &mut [u8], args: &str, cmds: &str) -> String {
    let input = format!("B\nbaza {args}\n{cmds}quit\nBYE\nQ\n");
    let mut ram = vec![0u8; 256 * 1024];
    let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(&input), RamDisk { data: img }, 2_000_000);
    let r = m.run(400_000_000);
    let out = m.sys.terminal.host.output_text();
    assert_eq!(r, StopReason::Exit(0), "{out}");
    let a = out.find("BAZA 1.0").expect(&out);
    let b = out.find("Koniec pracy z BAZA").expect(&out);
    out[a..b].replace("\r\n", "\n")
}

/// Pole opisu .DBF: nazwa, typ, długość, miejsca dziesiętne.
#[derive(Debug, PartialEq)]
struct Field(String, char, u8, u8);

/// Plik .DBF: wersja, data RR MM DD, pola, rekordy (z bajtem usunięcia).
struct Dbf {
    version: u8,
    date: [u8; 3],
    fields: Vec<Field>,
    records: Vec<Vec<u8>>,
}

fn parse_dbf(b: &[u8]) -> Dbf {
    let n = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
    let hdr = u16::from_le_bytes([b[8], b[9]]) as usize;
    let rl = u16::from_le_bytes([b[10], b[11]]) as usize;
    let mut fields = Vec::new();
    let mut p = 32;
    while b[p] != 0x0D {
        let d = &b[p..p + 32];
        let name: String = d[..11].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
        fields.push(Field(name, d[11] as char, d[16], d[17]));
        p += 32;
    }
    assert_eq!(hdr, p + 1, "długość nagłówka");
    assert_eq!(rl, 1 + fields.iter().map(|f| f.2 as usize).sum::<usize>(), "długość rekordu");
    let records = (0..n).map(|i| b[hdr + i * rl..hdr + (i + 1) * rl].to_vec()).collect();
    assert_eq!(b[hdr + n * rl], 0x1A, "znak końca pliku");
    Dbf { version: b[0], date: [b[1], b[2], b[3]], fields, records }
}

fn make_dbf(fields: &[Field], records: &[&str]) -> Vec<u8> {
    let rl = 1 + fields.iter().map(|f| f.2 as usize).sum::<usize>();
    let hdr = 32 * (fields.len() + 1) + 1;
    let mut b = vec![0u8; 32];
    b[0] = 3;
    b[1..4].copy_from_slice(&[126, 11, 30]);
    b[4..8].copy_from_slice(&(records.len() as u32).to_le_bytes());
    b[8..10].copy_from_slice(&(hdr as u16).to_le_bytes());
    b[10..12].copy_from_slice(&(rl as u16).to_le_bytes());
    for f in fields {
        let mut d = [0u8; 32];
        d[..f.0.len()].copy_from_slice(f.0.as_bytes());
        d[11] = f.1 as u8;
        d[16] = f.2;
        d[17] = f.3;
        b.extend_from_slice(&d);
    }
    b.push(0x0D);
    for r in records {
        assert_eq!(r.len(), rl);
        b.extend_from_slice(r.as_bytes());
    }
    b.push(0x1A);
    b
}

fn f(name: &str, t: char, len: u8, dec: u8) -> Field {
    Field(name.into(), t, len, dec)
}

#[test]
fn expressions_and_variables() {
    let mut img = disk();
    let out = run(
        &mut img,
        "",
        r#"? 1+2, 7/2, 2*3.5, -5+2, 10-12.25, 3*-4
? 1/3*3, 2/3, 100/7, 10%3, MOD(-7,3), 2+3*4, (2+3)*4
? 123456789*1000, 99999999999999+1
? 1/0
? ROUND(2.345,2), INT(-3.7), ABS(-2.5), STR(3.14159,8,3), VAL("12.5")+1
? "ab   "-"cd", TRIM("ab  ")+"|", LTRIM("  x"), SUBSTR("abcdef",2,3), LEFT("abc",2), RIGHT("abc",2)
? AT("cd","abcdef"), "cd" $ "abcdef", SPACE(3)+"|", REPLICATE("ab",3), CHR(65), ASC("a")
? IIF(1>2,"tak","nie"), MAX(3,7), MIN("b","a"), UPPER("Ala ma kota"), LOWER("ABC")
? {03.12.2026}-{01.01.2026}, DTOC({29.02.2024}), DTOS({05.06.2026}), DAY({05.06.2026}), MONTH({05.06.2026}), YEAR({05.06.2026})
? CTOD("31.12.1999")+1, DATE()
? {31.02.2026}
? "abc"="ab", "ab"="abc", "abc"=="abc ", "a"<"b", .NOT. .T., !.F., 1<>2 .AND. 2#2
set exact on
? "abc"="ab"
set decimals to 4
? 2/3
x = 5
y = "napis"
STORE 2.5 TO a, b
? x*2, y, a+b, M->x, len(y + "!")
display memory
release x
? x
? 1 +
? "a" + 1
? foo(1)
? len(1, 2)
foo
"#,
    );
    let expect = "\
. ? 1+2, 7/2, 2*3.5, -5+2, 10-12.25, 3*-4
         3          3.50          7.0         -3         -2.25        -12
. ? 1/3*3, 2/3, 100/7, 10%3, MOD(-7,3), 2+3*4, (2+3)*4
         1.00          0.67         14.29          1          2         14         20
. ? 123456789*1000, 99999999999999+1
123456789000
Przepelnienie liczby
. ? 1/0
Dzielenie przez zero
. ? ROUND(2.345,2), INT(-3.7), ABS(-2.5), STR(3.14159,8,3), VAL(\"12.5\")+1
         2.35         -3          2.5    3.142         13.5
. ? \"ab   \"-\"cd\", TRIM(\"ab  \")+\"|\", LTRIM(\"  x\"), SUBSTR(\"abcdef\",2,3), LEFT(\"abc\",2), RIGHT(\"abc\",2)
abcd    ab| x bcd ab bc
. ? AT(\"cd\",\"abcdef\"), \"cd\" $ \"abcdef\", SPACE(3)+\"|\", REPLICATE(\"ab\",3), CHR(65), ASC(\"a\")
         3 .T.    | ababab A         97
. ? IIF(1>2,\"tak\",\"nie\"), MAX(3,7), MIN(\"b\",\"a\"), UPPER(\"Ala ma kota\"), LOWER(\"ABC\")
nie          7 a ALA MA KOTA abc
. ? {03.12.2026}-{01.01.2026}, DTOC({29.02.2024}), DTOS({05.06.2026}), DAY({05.06.2026}), MONTH({05.06.2026}), YEAR({05.06.2026})
       336 29.02.2024 20260605          5          6       2026
. ? CTOD(\"31.12.1999\")+1, DATE()
01.01.2000 01.01.1980
. ? {31.02.2026}
Zla data
. ? \"abc\"=\"ab\", \"ab\"=\"abc\", \"abc\"==\"abc \", \"a\"<\"b\", .NOT. .T., !.F., 1<>2 .AND. 2#2
.T. .F. .T. .T. .F. .T. .F.
. set exact on
. ? \"abc\"=\"ab\"
.F.
. set decimals to 4
. ? 2/3
         0.6667
. x = 5
. y = \"napis\"
. STORE 2.5 TO a, b
. ? x*2, y, a+b, M->x, len(y + \"!\")
        10 napis          5.0          5          6
. display memory
X          N           5
Y          C  \"napis\"
A          N           2.5
B          N           2.5
Zmiennych: 4, wolnych: 60
. release x
. ? x
Nie ma pola ani zmiennej: X
. ? 1 +
Blad skladni
. ? \"a\" + 1
Niezgodne typy danych
. ? foo(1)
Nieznana funkcja: FOO
. ? len(1, 2)
Zla liczba argumentow funkcji
. foo
Nieznane polecenie: FOO
. quit
";
    let got = &out[out.find(". ? 1+2").unwrap()..];
    assert_eq!(got, expect.trim_end_matches("quit\n").to_string() + "quit\n", "\n{out}");
}

#[test]
fn create_append_list_and_dbf_file() {
    let mut img = disk();
    let out = run(
        &mut img,
        "",
        "set date to {03.12.2026}
create klienci
nazwisko,c,15
imie,C,10
wiek,n,3
saldo,N,10,2
urodz,d
vip,l
zle pole

list structure
append
Kowalski
Jan
45
1234.5
12.03.1981
t
Nowak
Anna
abc
31
-50.25
01.01.1995
n
Zielinski
Piotr
62
99999.99
xx.yy
05.05.1964
5
T

list
go top
display
skip 2
? recno(), nazwisko, saldo*2, eof()
list nazwisko, saldo, wiek+1 for saldo > 0
list for vip off
replace saldo with saldo + 100, imie with upper(imie) for wiek > 40
list nazwisko, imie, saldo
delete record 2
list
locate for imie = \"PI\"
continue
locate for wiek < 50
continue
continue
go 1
list while saldo > 1000
pack
list
go bottom
? recno(), reccount()
skip
? eof()
skip
append blank
replace nazwisko with \"Wisniewska\", wiek with 28, urodz with ctod(\"15.08.1998\")
use
dir
",
    );
    for s in [
        "Pole  7: zle pole\nZly opis pola\nPole  7: \nUtworzono baze, pol: 6\n",
        "\
Struktura bazy: KLIENCI.DBF
Liczba rekordow: 0
Ostatnia zmiana: 03.12.2026
Pole  Nazwa       Typ        Dlug  Dzies
   1  NAZWISKO    Znakowe      15
   2  IMIE        Znakowe      10
   3  WIEK        Numeryczne    3      0
   4  SALDO       Numeryczne   10      2
   5  URODZ       Data          8
   6  VIP         Logiczne      1
** Razem **                    48
",
        "WIEK       : abc\nZla wartosc\nWIEK       : 31\n",
        "URODZ      : xx.yy\nZla wartosc\nURODZ      : 05.05.1964\nVIP        : 5\nZla wartosc\n",
        "\
. list
Rekord#  NAZWISKO        IMIE       WIEK SALDO      URODZ      VIP
      1  Kowalski        Jan         45     1234.50 12.03.1981 .T.
      2  Nowak           Anna        31      -50.25 01.01.1995 .F.
      3  Zielinski       Piotr       62    99999.99 05.05.1964 .T.
. go top
. display
Rekord#  NAZWISKO        IMIE       WIEK SALDO      URODZ      VIP
      1  Kowalski        Jan         45     1234.50 12.03.1981 .T.
. skip 2
. ? recno(), nazwisko, saldo*2, eof()
         3 Zielinski           199999.98 .F.
. list nazwisko, saldo, wiek+1 for saldo > 0
Rekord#  NAZWISKO        SALDO      WIEK+1
      1  Kowalski           1234.50         46
      3  Zielinski         99999.99         63
. list for vip off
Kowalski        Jan         45     1234.50 12.03.1981 .T.
Zielinski       Piotr       62    99999.99 05.05.1964 .T.
. replace saldo with saldo + 100, imie with upper(imie) for wiek > 40
Zmienione rekordy: 2
. list nazwisko, imie, saldo
Rekord#  NAZWISKO        IMIE       SALDO
      1  Kowalski        JAN           1334.50
      2  Nowak           Anna           -50.25
      3  Zielinski       PIOTR       100099.99
. delete record 2
Usuniete rekordy: 1
. list
Rekord#  NAZWISKO        IMIE       WIEK SALDO      URODZ      VIP
      1  Kowalski        JAN         45     1334.50 12.03.1981 .T.
      2 *Nowak           Anna        31      -50.25 01.01.1995 .F.
      3  Zielinski       PIOTR       62   100099.99 05.05.1964 .T.
. locate for imie = \"PI\"
Rekord = 3
. continue
Koniec zakresu LOCATE
. locate for wiek < 50
Rekord = 1
. continue
Rekord = 2
. continue
Koniec zakresu LOCATE
. go 1
. list while saldo > 1000
Rekord#  NAZWISKO        IMIE       WIEK SALDO      URODZ      VIP
      1  Kowalski        JAN         45     1334.50 12.03.1981 .T.
. pack
Rekordow po PACK: 2
. list
Rekord#  NAZWISKO        IMIE       WIEK SALDO      URODZ      VIP
      1  Kowalski        JAN         45     1334.50 12.03.1981 .T.
      2  Zielinski       PIOTR       62   100099.99 05.05.1964 .T.
. go bottom
. ? recno(), reccount()
         2          2
. skip
. ? eof()
.T.
. skip
Koniec pliku
",
        ". dir\nKLIENCI.DBF\nPlikow: 1\n",
    ] {
        assert!(out.contains(s), "brak:\n{s}\nw:\n{out}");
    }

    let fs = PsmFs::open(&mut img).unwrap();
    let d = parse_dbf(&fs.read("KLIENCI.DBF").unwrap());
    assert_eq!(d.version, 3);
    assert_eq!(d.date, [126, 12, 3]);
    assert_eq!(
        d.fields,
        [f("NAZWISKO", 'C', 15, 0), f("IMIE", 'C', 10, 0), f("WIEK", 'N', 3, 0), f("SALDO", 'N', 10, 2), f("URODZ", 'D', 8, 0), f("VIP", 'L', 1, 0)]
    );
    let recs: Vec<String> = d.records.iter().map(|r| String::from_utf8_lossy(r).into_owned()).collect();
    assert_eq!(
        recs,
        [
            " Kowalski       JAN        45   1334.5019810312T",
            " Zielinski      PIOTR      62 100099.9919640505T",
            " Wisniewska                28          19980815 ",
        ]
    );
}

#[test]
fn reads_dbf_from_pc() {
    let mut img = disk();
    {
        let fields = [f("TOWAR", 'C', 12, 0), f("ILOSC", 'N', 5, 0), f("CENA", 'N', 8, 2), f("DATA", 'D', 8, 0), f("JEST", 'L', 1, 0)];
        let r = |del: char, t: &str, n: &str, c: &str, d: &str, l: char| format!("{del}{t:<12}{n:>5}{c:>8}{d:<8}{l}");
        let recs = [
            r(' ', "Mleko", "24", "3.49", "20261130", 'T'),
            r(' ', "Chleb", "0", "5.20", "20261201", 'F'),
            r('*', "Maslo", "10", "8.99", "20261115", 'T'),
            r(' ', "Ser", "3", "29.90", "", '?'),
        ];
        let dbf = make_dbf(&fields, &recs.iter().map(|s| s.as_str()).collect::<Vec<_>>());
        let mut fs = PsmFs::open(&mut img).unwrap();
        fs.write("SKLEP.DBF", &dbf).unwrap();
    }
    let out = run(
        &mut img,
        "sklep",
        "list
? reccount(), towar, ilosc * cena
list towar, ilosc * cena for jest .and. data >= {20.11.2026}
set deleted on
list towar
go top
skip
? recno(), towar
skip -1
? recno(), bof()
skip -1
? recno(), bof()
set deleted off
count
replace all ilosc with ilosc + 1 for .not. deleted()
list towar, ilosc
zap
T
list
? reccount(), eof(), bof()
use nic
use
? recno()
list
",
    );
    for s in [
        "\
. list
Rekord#  TOWAR        ILOSC CENA     DATA       JEST
      1  Mleko           24     3.49 30.11.2026 .T.
      2  Chleb            0     5.20 01.12.2026 .F.
      3 *Maslo           10     8.99 15.11.2026 .T.
      4  Ser              3    29.90   .  .     .F.
. ? reccount(), towar, ilosc * cena
         4                       0.00
",
        "\
. list towar, ilosc * cena for jest .and. data >= {20.11.2026}
Rekord#  TOWAR        ILOSC * CENA
      1  Mleko                83.76
",
        "\
. list towar
Rekord#  TOWAR
      1  Mleko
      2  Chleb
      4  Ser
. go top
. skip
. ? recno(), towar
         2 Chleb
. skip -1
. ? recno(), bof()
         1 .F.
. skip -1
. ? recno(), bof()
         1 .T.
",
        ". count\nNieznane polecenie: COUNT\n",
        ". replace all ilosc with ilosc + 1 for .not. deleted()\nZmienione rekordy: 3\n",
        "\
Rekord#  TOWAR        ILOSC
      1  Mleko           25
      2  Chleb            1
      3 *Maslo           10
      4  Ser              4
",
        ". zap\nUsunac wszystkie rekordy (T/N)? T\n. list\nRekord#  TOWAR        ILOSC CENA     DATA       JEST\n",
        "         0 .T. .T.\n",
        ". use nic\nNie ma takiego pliku\n. use\n. ? recno()\n         0\n. list\nBrak otwartej bazy (USE)\n",
    ] {
        assert!(out.contains(s), "brak:\n{s}\nw:\n{out}");
    }
    let fs = PsmFs::open(&mut img).unwrap();
    let d = parse_dbf(&fs.read("SKLEP.DBF").unwrap());
    assert_eq!(d.records.len(), 0);
    assert_eq!(d.fields.len(), 5);
}

#[test]
fn large_file_and_break() {
    let mut img = disk();
    {
        let fields = [f("NR", 'N', 5, 0), f("OPIS", 'C', 40, 0)];
        let recs: Vec<String> = (1..=600).map(|i| format!(" {i:>5}{:<40}", format!("pozycja {i}"))).collect();
        let dbf = make_dbf(&fields, &recs.iter().map(|s| s.as_str()).collect::<Vec<_>>());
        assert!(dbf.len() > 16384);
        let mut fs = PsmFs::open(&mut img).unwrap();
        fs.write("DUZA.DBF", &dbf).unwrap();
    }
    let out = run(
        &mut img,
        "duza",
        "go 555
? nr, opis
replace opis with \"zmieniona\"
locate for nr = 590
? recno()
append blank
replace nr with 601, opis with \"nowa\"
list rest
go bottom
? recno(), nr
list
\x1b",
    );
    for s in [
        ". go 555\n. ? nr, opis\n  555 pozycja 555\n",
        ". locate for nr = 590\nRekord = 590\n. ? recno()\n       590\n",
        ". list rest\nRekord#  NR    OPIS\n    601    601 nowa\n",
        ". ? recno(), nr\n       601   601\n",
        "*** Przerwano\n",
    ] {
        assert!(out.contains(s), "brak:\n{s}\nw:\n{out}");
    }
    assert!(!out.contains("pozycja 300"), "{out}");
    let fs = PsmFs::open(&mut img).unwrap();
    let d = parse_dbf(&fs.read("DUZA.DBF").unwrap());
    assert_eq!(d.records.len(), 601);
    assert_eq!(String::from_utf8_lossy(&d.records[554]), format!("   555{:<40}", "zmieniona"));
    assert_eq!(String::from_utf8_lossy(&d.records[600]), format!("   601{:<40}", "nowa"));
    assert_eq!(String::from_utf8_lossy(&d.records[599]), format!("   600{:<40}", "pozycja 600"));
}

/// Wiele przypisań coraz dłuższych napisów: sterta zmiennych się zapełnia
/// i musi zostać upakowana.
#[test]
fn string_heap_compaction() {
    let mut img = disk();
    let mut cmds = String::new();
    for i in 0..90 {
        cmds += &format!("a{} = replicate(\"{}\", {})\n", i % 3, (b'a' + (i % 26) as u8) as char, 100 + i);
    }
    cmds += "? len(a0), len(a1), len(a2), left(a0, 2), left(a1, 2), left(a2, 2)\n";
    let out = run(&mut img, "", &cmds);
    assert!(!out.contains("Brak pamieci"), "{out}");
    assert!(out.contains("       187        188        189 jj kk ll\n"), "{out}");
}
