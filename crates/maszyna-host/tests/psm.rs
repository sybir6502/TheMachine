//! Testy systemu PS/M: start z dysku, polecenia CCP, programy .COM, pliki zapisane
//! przez system sprawdzane modułem `maszyna_host::psm`.

use maszyna_core::{Machine, RamDisk, StopReason};
use maszyna_host::psm::{self, PsmFs};
use maszyna_host::term::ScriptTerminal;
use maszyna_host::MONITOR_ROM;
use std::path::Path;

fn com(name: &str) -> Vec<u8> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/psm").join(name);
    let a = maszyna_asm::assemble_file(&p).unwrap_or_else(|e| panic!("{e:?}"));
    let (lo, hi) = a.range().unwrap();
    assert_eq!(lo, 0x1000);
    a.image(lo, hi, 0)
}

/// Dysk PS/M z programami HELLO i DUMP.
fn system_disk(kb: usize) -> Vec<u8> {
    let mut img = vec![0u8; kb * 1024];
    psm::format(&mut img, Some("System")).unwrap();
    let mut fs = PsmFs::open(&mut img).unwrap();
    fs.write("HELLO.COM", &com("hello.asm")).unwrap();
    fs.write("DUMP.COM", &com("dump.asm")).unwrap();
    img
}

/// Uruchamia Maszynę (monitor: B) z dyskiem w napędzie 0; zwraca wyjście i RAM.
fn run(img: &mut [u8], input: &str, prefill: impl FnOnce(&mut [u8])) -> (String, Vec<u8>) {
    run_until(img, input, prefill, StopReason::Exit(0))
}

fn run_until(img: &mut [u8], input: &str, prefill: impl FnOnce(&mut [u8]), stop: StopReason) -> (String, Vec<u8>) {
    let mut ram = vec![0u8; 256 * 1024];
    prefill(&mut ram);
    let out = {
        let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(input), RamDisk { data: img }, 2_000_000);
        let r = m.run(if stop == StopReason::Budget { 60_000_000 } else { 300_000_000 });
        let out = m.sys.terminal.host.output_text();
        assert_eq!(r, stop, "{out}");
        out
    };
    (out, ram)
}

#[test]
fn ccp_commands_and_programs() {
    let mut img = system_disk(1024);
    {
        let mut fs = PsmFs::open(&mut img).unwrap();
        fs.write("TEKST.TXT", b"Pierwsza linia\nDruga linia\n").unwrap();
    }
    let input = "B
dir
hello
type tekst.txt
dump tekst.txt
foo
save 80 duzy.bin
dir *.bin
ren maly.bin=duzy.bin
ren hello.com=dump.com
era hello.com
dir
b:
BYE
Q
";
    let (out, ram) = run(&mut img, input, |ram| {
        for (i, b) in ram[0x1100..0x6000].iter_mut().enumerate() {
            *b = (i * 7 % 256) as u8;
        }
    });
    assert!(out.contains("PS/M 1.0 dla Maszyny 6809"), "{out}");
    assert!(out.contains("A: HELLO    COM : DUMP     COM : TEKST    TXT"), "{out}");
    assert!(out.contains("Witaj w PS/M!"), "{out}");
    assert!(out.contains("Pierwsza linia\r\nDruga linia\r\n"), "{out}");
    assert!(out.contains("0000  50 69 65 72 77 73 7A 61 20 6C 69 6E 69 61 0A 44  Pierwsza linia.D"), "{out}");
    assert!(out.contains("FOO?"), "{out}");
    assert!(out.contains("A: DUZY     BIN\r\n"), "{out}");
    assert!(out.contains("Plik juz istnieje"), "{out}");
    assert!(out.contains("A: DUMP     COM : TEKST    TXT : MALY     BIN\r\n"), "{out}");
    assert!(out.contains("Blad BDOS na B: BRAK DYSKU"), "{out}");

    let fs = PsmFs::open(&mut img).unwrap();
    let names: Vec<_> = fs.list().into_iter().map(|f| (f.name, f.records)).collect();
    assert_eq!(names, [("DUMP.COM".to_string(), 2), ("MALY.BIN".to_string(), 160), ("TEKST.TXT".to_string(), 1)]);
    // SAVE 80 zapisał 20 KB od $1000 (dwie części pliku)
    assert_eq!(fs.read("MALY.BIN").unwrap(), &ram[0x1000..0x6000]);
}

/// Program testowy: zapis i odczyt swobodny, rozmiar pliku, zmiana nazwy.
/// Wyniki kolejnych wywołań BDOS zapisuje od $3000.
const RND_ASM: &str = r#"
BDOS    EQU $C006
RES     EQU $3000
        ORG $1000
        LDX #FCB
        LDB #19         ; usun stary
        JSR BDOS
        LDX #FCB
        LDB #22         ; utworz
        JSR BDOS
        STA RES
        LDX #0
        LDB #'A'
        JSR WREC
        STA RES+1
        LDX #300        ; czesc 2
        LDB #'C'
        JSR WREC
        STA RES+2
        LDX #5
        LDB #'B'
        JSR WREC
        STA RES+3
        LDX #FCB
        LDB #16         ; zamknij
        JSR BDOS
        STA RES+4
        LDX #FCB
        LDB #35         ; rozmiar
        JSR BDOS
        LDD FCB+34
        STD RES+5
        LDX #FCB+12     ; otworz od nowa
        LDB #24
CL      CLR ,X+
        DECB
        BNE CL
        LDX #FCB
        LDB #15
        JSR BDOS
        STA RES+7
        LDX #BUF2
        LDB #26
        JSR BDOS
        LDX #300
        JSR RREC
        STA RES+8
        LDA BUF2
        STA RES+9
        LDX #FCB
        LDB #20         ; sekwencyjnie: ten sam rekord 300
        JSR BDOS
        STA RES+10
        LDA BUF2
        STA RES+11
        LDX #200        ; czesc 1 nie istnieje
        JSR RREC
        STA RES+12
        LDX #7          ; za koncem czesci 0
        JSR RREC
        STA RES+13
        LDX #RFCB
        LDB #23         ; zmien nazwe
        JSR BDOS
        STA RES+14
        RTS

WREC    STX FCB+34
        CLR FCB+33
        LDX #BUF1
        LDA #128
W1      STB ,X+
        DECA
        BNE W1
        LDX #BUF1
        LDB #26
        JSR BDOS
        LDX #FCB
        LDB #34
        JMP BDOS

RREC    STX FCB+34
        CLR FCB+33
        LDX #FCB
        LDB #33
        JMP BDOS

FCB     FCB 0
        FCC "RND     DAT"
        FILL 0,24
RFCB    FCB 0
        FCC "RND     DAT"
        FILL 0,4
        FCB 0
        FCC "NOWY    DAT"
        FILL 0,8
BUF1    RMB 128
BUF2    RMB 128
"#;

#[test]
fn drives_and_random_access() {
    use maszyna_host::disk::DiskLibrary;
    let dir = std::env::temp_dir().join(format!("maszyna-test-psm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut lib = DiskLibrary::open(&dir).unwrap();
    let sys = lib.create("sys", 512, "").unwrap();
    std::fs::write(&sys.path, system_disk(512)).unwrap();
    let dane = lib.create("dane", 256, "").unwrap();
    let mut img = std::fs::read(&dane.path).unwrap();
    psm::format(&mut img, Some("Dane")).unwrap();
    let rnd = maszyna_asm::assemble(RND_ASM).unwrap_or_else(|e| panic!("{e:?}"));
    let (lo, hi) = rnd.range().unwrap();
    PsmFs::open(&mut img).unwrap().write("RND.COM", &rnd.image(lo, hi, 0)).unwrap();
    std::fs::write(&dane.path, &img).unwrap();
    lib.mount(0, "sys").unwrap();
    lib.mount(1, "dane").unwrap();

    let input = "B\nB:\nDIR A:\nHELLO\nRND\nDIR\nC:\nA:\nBYE\nQ\n";
    let mut ram = vec![0u8; 256 * 1024];
    let out = {
        let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(input), lib, 2_000_000);
        let r = m.run(300_000_000);
        let out = m.sys.terminal.host.output_text();
        assert_eq!(r, StopReason::Exit(0), "{out}");
        out
    };
    assert!(out.contains("B>DIR A:\r\nA: HELLO    COM : DUMP     COM\r\n"), "{out}");
    assert!(out.contains("B>HELLO\r\nWitaj w PS/M!"), "{out}"); // program z A:
    assert!(out.contains("B: RND      COM : NOWY     DAT"), "{out}");
    assert!(out.contains("Blad BDOS na C: BRAK DYSKU"), "{out}");
    // utworz, 3 zapisy, zamknij; rozmiar 301; otworz; czytaj 300 ('C'), sekwencyjnie ten sam,
    // brak czesci (4), za koncem (1), zmiana nazwy
    assert_eq!(&ram[0x3000..0x300F], &[0, 0, 0, 0, 0, 0x01, 0x2D, 0, 0, b'C', 0, b'C', 4, 1, 0]);

    let mut img = std::fs::read(&dane.path).unwrap();
    let fs = PsmFs::open(&mut img).unwrap();
    let f = fs.list().into_iter().find(|f| f.name == "NOWY.DAT").expect("NOWY.DAT");
    assert_eq!(f.records, 301);
    let data = fs.read("NOWY.DAT").unwrap();
    assert!(data[..128].iter().all(|&b| b == b'A'));
    assert!(data[5 * 128..6 * 128].iter().all(|&b| b == b'B'));
    assert!(data[300 * 128..301 * 128].iter().all(|&b| b == b'C'));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn basic_com_files() {
    let mut img = system_disk(1024);
    PsmFs::open(&mut img).unwrap().write("BASIC.COM", &com("../basic.asm")).unwrap();
    let input = "B
BASIC
10 PRINT \"ALA MA KOTA\"
20 PRINT 6*7
SAVE \"PROG\"
NEW
FILES
LOAD \"PROG\"
RUN
SAVE \"DRUGI\"
KILL \"DRUGI\"
FILES
LOAD \"BRAK\"
BYE
";
    // BASIC przejmuje czekające klawisze (Ctrl+C), więc BYE kończy skrypt; system czeka na A>
    let (out, _) = run_until(&mut img, input, |_| {}, StopReason::Budget);
    assert!(out.contains("RUN\r\nALA MA KOTA\r\n42\r\n"), "{out}");
    assert!(out.contains("FILES\r\nHELLO.COM     DUMP.COM      BASIC.COM     PROG.BAS"), "{out}");
    assert!(out.contains("LOAD \"BRAK\"\r\n?BRAK PLIKU"), "{out}");
    assert!(out.ends_with("BYE\r\n\r\nA>"), "{out}");
    let fs = PsmFs::open(&mut img).unwrap();
    assert!(fs.exists("PROG.BAS"));
    assert!(!fs.exists("DRUGI.BAS"));
}


/// STAT, PIP i FORMAT na bibliotece dysków: nowy dysk, kopiowanie (także pliku większego
/// niż bufor PIP), atrybuty, podłączanie i usuwanie dysków.
#[test]
fn stat_pip_format() {
    use maszyna_host::disk::DiskLibrary;
    let dir = std::env::temp_dir().join(format!("maszyna-test-psm2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut lib = DiskLibrary::open(&dir).unwrap();
    let sys = lib.create("sys", 512, "").unwrap();
    let mut img = system_disk(512);
    let big: Vec<u8> = (0..60 * 1024).map(|i| (i * 13 % 251) as u8).collect();
    {
        let mut fs = PsmFs::open(&mut img).unwrap();
        for p in ["stat", "pip", "format"] {
            fs.write(&format!("{}.COM", p.to_uppercase()), &com(&format!("{p}.asm"))).unwrap();
        }
        fs.write("TEKST.TXT", b"Ala ma kota\n").unwrap();
        fs.write("DUZY.BIN", &big).unwrap();
    }
    std::fs::write(&sys.path, &img).unwrap();
    lib.mount(0, "sys").unwrap();

    let input = "B
STAT
FORMAT B: DANE 256
T
STAT DSK:
PIP B:=*.COM
PIP B:KOPIA.TXT=TEKST.TXT
PIP B:=DUZY.BIN
PIP HELLO.COM=A:HELLO.COM
PIP X.COM=BRAK.COM
PIP B:X.COM=*.COM
STAT B:HELLO.COM $R/O
STAT B:DUMP.COM $SYS
DIR B:
STAT B:*.*
ERA B:HELLO.COM
STAT C:=DANE
STAT B:=
STAT C:=DANE
STAT A:=DANE
FORMAT D: TMP 64
T
PIP D:=C:KOPIA.TXT
DIR D:
FORMAT D:
N
FORMAT D:
T
DIR D:
STAT DEL:TMP
T
STAT D:=
STAT DEL:TMP
T
STAT DSK:
STAT
BYE
Q
";
    let mut ram = vec![0u8; 256 * 1024];
    let out = {
        let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(input), lib, 2_000_000);
        let r = m.run(600_000_000);
        let out = m.sys.terminal.host.output_text();
        assert_eq!(r, StopReason::Exit(0), "{out}");
        out
    };
    for s in [
        "A>STAT\r\nA: wolne 418 KB z 496 KB\r\n",
        "(T/N)? T\r\nDysk B: sformatowany, na pliki: 236 KB\r\nA>STAT DSK:\r\nDyski w bibliotece:\r\nDANE              256 KB B:  DANE\r\nSYS               512 KB A:  System\r\n",
        "A:FORMAT.COM -> B:FORMAT.COM\r\nA>",
        "Nie mozna kopiowac pliku na niego samego",
        "A>PIP X.COM=BRAK.COM\r\nBrak pliku",
        "Wiele plikow",
        "B:HELLO.COM -> $R/O",
        "B: HELLO    COM : STAT     COM : PIP      COM : FORMAT   COM\r\nB: KOPIA    TXT : DUZY     BIN\r\n",
        "     1     2  R/O  B:HELLO.COM",
        "     2     2  R/W  B:DUMP.COM  (SYS)",
        "   480    60  R/W  B:DUZY.BIN\r\nB: wolne 162 KB z 240 KB",
        "Blad BDOS na B: TYLKO DO ODCZYTU",
        "A>STAT C:=DANE\r\nDysk jest podlaczony",
        "C: = DANE",
        "Dysku A: nie mozna zmienic",
        "A>DIR D:\r\nD: KOPIA    TXT\r\n",
        "Formatowac dysk D: (TMP)? Wszystkie pliki zostana usuniete (T/N) N\r\nA>FORMAT D:",
        "(T/N) T\r\nDysk D: sformatowany, na pliki: 44 KB\r\nA>DIR D:\r\nBrak pliku",
        "A>STAT DEL:TMP\r\nUsunac dysk TMP z biblioteki (T/N)? T\r\nDysk jest podlaczony",
        "Usuniety\r\nA>STAT DSK:\r\nDyski w bibliotece:\r\nDANE              256 KB C:  DANE\r\nSYS ",
        "D: (pusty)\r\nA>STAT\r\nA: wolne 418 KB z 496 KB\r\nA>BYE",
    ] {
        assert!(out.contains(s), "brak {s:?} w:\n{out}");
    }

    // dysk utworzony przez FORMAT: startowy, z plikami skopiowanymi przez PIP
    let mut dane = std::fs::read(dir.join("DANE.img")).unwrap();
    assert_eq!(&dane[0..8], &[b'M', b'9', 0xC0, 0, 0xC0, 0, 0, 10]);
    assert_eq!(&dane[512..512 + psm::PSM_SYSTEM.len()], psm::PSM_SYSTEM);
    let (boot, _) = run(&mut dane, "B\nDIR *.TXT\nBYE\nQ\n", |_| {});
    assert!(boot.contains("PS/M 1.0 dla Maszyny 6809") && boot.contains("A: KOPIA    TXT"), "{boot}");
    let fs = PsmFs::open(&mut dane).unwrap();
    assert_eq!(fs.label(), "DANE");
    assert_eq!(fs.read("DUZY.BIN").unwrap(), big);
    assert_eq!(psm::trim_text(fs.read("KOPIA.TXT").unwrap()), b"Ala ma kota\n");
    let pip = com("pip.asm");
    assert_eq!(fs.read("PIP.COM").unwrap()[..pip.len()], pip[..]);
    let files = fs.list();
    let f = |n: &str| files.iter().find(|f| f.name == n).unwrap().clone();
    assert!(f("HELLO.COM").read_only && !f("HELLO.COM").system);
    assert!(f("DUMP.COM").system && !f("DUMP.COM").read_only);
    assert!(!dir.join("TMP.img").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Dyski sieciowe: serwer sektorów (stacja 254) i dwie stacje-klienci przez prawdziwe UDP.
/// Wielu czyta, jeden pisze.
#[test]
fn network_disk_server() {
    use maszyna_host::disk::DiskLibrary;
    use maszyna_host::net::UdpLink;
    use std::net::Ipv4Addr;

    let dir = std::env::temp_dir().join(format!("maszyna-test-psmnet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut lib = DiskLibrary::open(&dir).unwrap();
    let sys = lib.create("sys", 512, "").unwrap();
    let mut img = system_disk(512);
    PsmFs::open(&mut img).unwrap().write("SERWER.COM", &com("serwer.asm")).unwrap();
    std::fs::write(&sys.path, &img).unwrap();
    let dane = lib.create("dane", 256, "").unwrap();
    let mut img = std::fs::read(&dane.path).unwrap();
    psm::format(&mut img, Some("Dane")).unwrap();
    PsmFs::open(&mut img).unwrap().write("TEKST.TXT", b"Tekst z serwera\n").unwrap();
    std::fs::write(&dane.path, &img).unwrap();
    lib.mount(0, "sys").unwrap();

    let client_disk = || {
        let mut img = system_disk(256);
        let mut fs = PsmFs::open(&mut img).unwrap();
        fs.write("NET.COM", &com("net.asm")).unwrap();
        fs.write("PIP.COM", &com("pip.asm")).unwrap();
        fs.write("STAT.COM", &com("stat.asm")).unwrap();
        img
    };
    let (mut d1, mut d2) = (client_disk(), client_disk());
    let local = Ipv4Addr::new(127, 255, 255, 255);
    let port = 46830;
    let (mut l0, mut l1, mut l2) =
        (UdpLink::open(port, local).unwrap(), UdpLink::open(port, local).unwrap(), UdpLink::open(port, local).unwrap());
    let (mut r0, mut r1, mut r2) = (vec![0u8; 256 * 1024], vec![0u8; 256 * 1024], vec![0u8; 256 * 1024]);
    let mut srv = Machine::new(&mut r0, MONITOR_ROM, ScriptTerminal::new("N 254 TEST\rB\rSERWER\r"), lib, 2_000_000);
    let mut c1 = Machine::new(&mut r1, MONITOR_ROM, ScriptTerminal::new("N 1 TEST\rB\r"), RamDisk { data: &mut d1 }, 2_000_000);
    let mut c2 = Machine::new(&mut r2, MONITOR_ROM, ScriptTerminal::new("N 2 TEST\rB\r"), RamDisk { data: &mut d2 }, 2_000_000);
    srv.sys.net.attach(&mut l0, 100);
    c1.sys.net.attach(&mut l1, 101);
    c2.sys.net.attach(&mut l2, 102);

    macro_rules! out {
        ($m:expr) => {
            $m.sys.terminal.host.output_text()
        };
    }
    macro_rules! step {
        ($what:expr, $cond:expr) => {{
            let t = std::time::Instant::now();
            loop {
                srv.run(40_000);
                c1.run(40_000);
                c2.run(40_000);
                if $cond(&out!(srv), &out!(c1), &out!(c2)) {
                    break;
                }
                assert!(
                    t.elapsed().as_secs() < 20,
                    "{}\n--- serwer:\n{}\n--- 1:\n{}\n--- 2:\n{}",
                    $what,
                    out!(srv),
                    out!(c1),
                    out!(c2)
                );
            }
        }};
    }
    step!("start", |s: &str, a: &str, b: &str| s.contains("Esc konczy.") && a.ends_with("A>") && b.ends_with("A>"));
    let t = std::time::Instant::now();
    while t.elapsed().as_millis() < 300 {
        srv.run(20_000);
        c1.run(20_000);
        c2.run(20_000);
    }

    c1.sys.terminal.host.input.extend(b"NET E: 254 DANE\rE:\rDIR\rTYPE TEKST.TXT\rPIP E:=A:HELLO.COM\rHELLO\rSTAT E:\rNET\r");
    step!("klient 1", |_: &str, a: &str, _: &str| a.ends_with("F: (brak)\r\nE>"));
    c2.sys.terminal.host.input.extend(b"NET E: 254 DANE\rDIR E:\rERA E:HELLO.COM\rNET F: 254 BRAK\rNET F: 77 DANE\r");
    step!("klient 2", |_: &str, _: &str, b: &str| b.ends_with("Serwer nie odpowiada\r\nA>"));
    c1.sys.terminal.host.input.extend(b"A:\rNET E:\r");
    step!("klient 1 odlacza", |s: &str, _: &str, _: &str| s.contains("koniec pracy z B:"));
    c2.sys.terminal.host.input.extend(b"NET E: 254 DANE\rERA E:HELLO.COM\rDIR E:\r");
    step!("klient 2 pisze", |_: &str, _: &str, b: &str| b.ends_with("A>DIR E:\r\nE: TEKST    TXT\r\nA>"));
    srv.sys.terminal.host.input.extend(b"\x1b");
    step!("koniec serwera", |s: &str, _: &str, _: &str| s.contains("Serwer zatrzymany"));

    let (s, a, b) = (out!(srv), out!(c1), out!(c2));
    let all = format!("--- serwer:\n{s}\n--- 1:\n{a}\n--- 2:\n{b}");
    println!("{all}");
    for (o, t) in [
        (&a, "E: DANE na stacji 254, zapis"),
        (&a, "E>DIR\r\nE: TEKST    TXT\r\n"),
        (&a, "Tekst z serwera\r\n"),
        (&a, "A:HELLO.COM -> E:HELLO.COM"),
        (&a, "E>HELLO\r\nWitaj w PS/M!"),
        (&a, "E>STAT E:\r\nE: wolne 232 KB z 240 KB"),
        (&b, "E: DANE na stacji 254, tylko odczyt (pisze stacja 1)"),
        (&b, "E: TEKST    TXT : HELLO    COM"),
        (&b, "Blad BDOS na E: TYLKO DO ODCZYTU"),
        (&b, "Serwer nie ma takiego dysku"),
        (&b, "A>NET F: 77 DANE\r\nSerwer nie odpowiada"),
        (&b, "A>DIR E:\r\nE: TEKST    TXT\r\n"),
        (&s, "Stacja 1: DANE w B: zapis"),
        (&s, "Stacja 2: DANE w B: odczyt"),
        (&s, "Stacja 1: koniec pracy z B:"),
        (&s, "Stacja 2: DANE w B: zapis"),
    ] {
        assert!(o.contains(t), "brak {t:?}\n{all}");
    }
    drop(srv);
    let mut img = std::fs::read(&dane.path).unwrap();
    let fs = PsmFs::open(&mut img).unwrap();
    assert!(!fs.exists("HELLO.COM"));
    assert!(fs.exists("TEKST.TXT"));
    let _ = std::fs::remove_dir_all(&dir);
}
