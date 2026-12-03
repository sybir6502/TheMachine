//! Testy całej Maszyny: ROM monitora + programy z katalogu sw/ startowane z dysku.

use maszyna_core::{Machine, NullDisk, RamDisk, StopReason};
use maszyna_host::disk::boot_image;
use maszyna_host::term::ScriptTerminal;
use maszyna_host::MONITOR_ROM;
use std::path::Path;

const CLOCK: u32 = 2_000_000;

fn sw(name: &str) -> (Vec<u8>, u16, u16) {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw").join(name);
    let a = maszyna_asm::assemble_file(&p).unwrap_or_else(|e| panic!("{e:?}"));
    let (lo, hi) = a.range().unwrap();
    (a.image(lo, hi, 0), lo, a.entry.unwrap_or(lo))
}

/// Uruchamia Maszynę z podanym wejściem; zwraca (wyjście terminala, powód zatrzymania, cykle).
fn session(disk: Option<&mut [u8]>, ram_kb: usize, input: &str, max_cycles: u64) -> (String, StopReason, u64) {
    let mut ram = vec![0u8; ram_kb * 1024];
    let term = ScriptTerminal::new(input);
    macro_rules! go {
        ($m:expr) => {{
            let mut m = $m;
            let r = m.run(max_cycles);
            (m.sys.terminal.host.output_text(), r, m.cpu.cycles)
        }};
    }
    match disk {
        Some(d) => go!(Machine::new(&mut ram, MONITOR_ROM, term, RamDisk { data: d }, CLOCK)),
        None => go!(Machine::new(&mut ram, MONITOR_ROM, term, NullDisk, CLOCK)),
    }
}

fn boot_disk(name: &str) -> Vec<u8> {
    let (prog, load, exec) = sw(name);
    boot_image(&prog, load, exec, 256).unwrap()
}

#[test]
fn monitor_starts_and_quits() {
    let (out, stop, _) = session(None, 512, "I\nQ\n", 10_000_000);
    assert_eq!(stop, StopReason::Exit(0));
    assert!(out.contains("MASZYNA 6809"), "{out}");
    assert!(out.contains("RAM: 512 KB"), "{out}");
    assert!(out.contains("Dysk: brak"), "{out}");
}

#[test]
fn monitor_memory_commands() {
    let (out, _, _) = session(None, 256, "E 2000 48 49 21\nD 2000 10\nF 2100 10 5A\nD 2100 10\nM 2 7\nM\nQ\n", 10_000_000);
    assert!(out.contains("2000: 48 49 21"), "{out}");
    assert!(out.contains("HI!"), "{out}");
    assert!(out.contains("2100: 5A 5A 5A"), "{out}");
    assert!(out.contains("MMU: 00 01 07 03"), "{out}");
}

#[test]
fn boot_hello_from_disk() {
    let mut disk = boot_disk("hello.asm");
    let (out, stop, _) = session(Some(&mut disk), 512, "B\nQ\n", 10_000_000);
    assert_eq!(stop, StopReason::Exit(0));
    assert!(out.contains("Witaj! Tu program z dysku"), "{out}");
}

#[test]
fn bank_switching_256k_and_512k() {
    for kb in [256usize, 512] {
        let mut disk = boot_disk("banktest.asm");
        let (out, stop, _) = session(Some(&mut disk), kb, "B\nQ\n", 50_000_000);
        assert_eq!(stop, StopReason::Exit(0), "{out}");
        assert!(out.contains(&format!("OK, sprawne: {kb} KB RAM")), "{out}");
    }
}

#[test]
fn disk_write_and_read_back() {
    let mut disk = vec![0u8; 64 * 512];
    let (out, _, _) = session(Some(&mut disk), 256, "F 3000 200 C3\nW 7 3000\nQ\n", 10_000_000);
    assert!(!out.contains("Blad"), "{out}");
    assert!(disk[7 * 512..8 * 512].iter().all(|&b| b == 0xC3));
    assert!(disk[6 * 512..7 * 512].iter().all(|&b| b == 0));
    let (out, _, _) = session(Some(&mut disk), 256, "L 7 4000\nD 41F0 10\nL 64 4000\nQ\n", 10_000_000);
    assert!(out.contains("41F0: C3 C3"), "{out}");
    assert!(out.contains("Blad dysku"), "{out}"); // LBA $64 = 100 > 64 sektory
}

#[test]
fn timer_interrupts_count_seconds() {
    let mut disk = boot_disk("timer.asm");
    let (out, stop, cycles) = session(Some(&mut disk), 256, "B\nQ\n", 30_000_000);
    assert_eq!(stop, StopReason::Exit(0), "{out}");
    assert!(out.contains("1 2 3 4 5"), "{out}");
    // 5 s przy 2 MHz = 10 mln cykli
    assert!((10_000_000..11_000_000).contains(&cycles), "cykle: {cycles}");
}

#[test]
fn swi_breakpoint_dumps_registers() {
    let (out, _, _) = session(None, 256, "E 2000 86 42 C6 07 3F\nG 2000\nQ\n", 10_000_000);
    assert!(out.contains("A=42 B=07"), "{out}");
    assert!(out.contains("PC=2005"), "{out}");
}

#[test]
fn rom_api_table_matches_include() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom/monitor.asm");
    let rom = maszyna_asm::assemble_file(&p).unwrap();
    let inc = maszyna_asm::assemble(&std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/rom.inc"),
    ).unwrap()).unwrap();
    // każdy wpis tablicy skoków (JMP xxxx) prowadzi do procedury o tej samej nazwie
    for name in ["WARM", "GETC", "PUTC", "PUTS", "PUTHEX", "CRLF", "CHKC", "DREAD", "DWRITE", "GETLINE", "PUTHEX4"] {
        let slot = inc.symbol(name).unwrap() as usize;
        assert_eq!(rom.mem[slot], Some(0x7E), "{name}");
        let target = u16::from_be_bytes([rom.mem[slot + 1].unwrap(), rom.mem[slot + 2].unwrap()]);
        assert_eq!(Some(target), rom.symbol(name), "{name}");
    }
    let end = rom.symbol("ROMEND").unwrap();
    assert!(end < 0xFF00, "ROM za duży: ${end:04X}");
}

#[test]
fn basic_interpreter() {
    let mut disk = boot_image(&sw("basic.asm").0, 0x1000, 0x1000, 1024).unwrap();
    let input = "B
10 FOR I=1 TO 3
20 GOSUB 100
30 NEXT I
40 PRINT \"S=\";S
50 END
100 S=S+I*I:RETURN
RUN
PRINT 7/2, -7 MOD 3, 2+3*4, (1<2) AND (3>2), $10
SAVE 2
NEW
LOAD 2
LIST 20
BANK 9:POKE $8000,77:BANK 10:POKE $8000,88:BANK 9:PRINT PEEK($8000):BANK 2
PRINT 1/0
BYE
Q
";
    let (out, stop, _) = session(Some(&mut disk), 512, input, 200_000_000);
    assert_eq!(stop, StopReason::Exit(0), "{out}");
    assert!(out.contains("MASZYNA BASIC v0."), "{out}");
    assert!(out.contains("S=14\r\n"), "{out}");
    assert!(out.contains("3       -1      14      1       16"), "{out}");
    assert!(out.contains("20 GOSUB 100\r\nOK"), "{out}");
    assert!(out.contains("77\r\n"), "{out}");
    assert!(out.contains("?DZIELENIE PRZEZ ZERO"), "{out}");
    // program zapisany w slocie 2 (LBA 128 + 2*64)
    assert_eq!(&disk[256 * 512..256 * 512 + 2], b"BP");
}

/// Tymczasowy katalog biblioteki dysków, usuwany po teście.
struct TempLib(std::path::PathBuf);
impl TempLib {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!("maszyna-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        TempLib(p)
    }
}
impl Drop for TempLib {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Biblioteka w katalogu testu z dyskiem BASIC (startowym) w napędzie 0.
fn basic_library(dir: &Path, label: &str) -> maszyna_host::disk::DiskLibrary {
    let mut lib = maszyna_host::disk::DiskLibrary::open(dir).unwrap();
    let (prog, load, exec) = sw("basic.asm");
    let e = lib.create("basic", 256, "").unwrap();
    std::fs::write(&e.path, boot_image(&prog, load, exec, e.sectors).unwrap()).unwrap();
    maszyna_host::disk::store_label(&e.path, label).unwrap();
    lib.mount(0, "basic").unwrap();
    lib
}

/// Uruchamia Maszynę z biblioteką dysków (stan biblioteki zostaje na dysku hosta).
fn library_session(lib: maszyna_host::disk::DiskLibrary, input: &str) -> (String, StopReason) {
    let mut ram = vec![0u8; 512 * 1024];
    let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(input), lib, CLOCK);
    let r = m.run(400_000_000);
    (m.sys.terminal.host.output_text(), r)
}

#[test]
fn disk_library_api() {
    use maszyna_core::DiskError;
    use maszyna_host::disk::DiskLibrary;
    let t = TempLib::new("api");
    let mut lib = DiskLibrary::open(&t.0).unwrap();
    assert!(lib.entries().is_empty());
    lib.create("dane", 64, "Moje dane").unwrap();
    lib.create("A-1_B", 16, "").unwrap();
    assert_eq!(lib.create("DANE", 64, "").err(), Some(DiskError::Exists));
    assert_eq!(lib.create("zla nazwa", 64, "").err(), Some(DiskError::Invalid));
    assert_eq!(lib.create("x", 0, "").err(), Some(DiskError::Invalid));
    let e = lib.entries();
    assert_eq!(e.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["A-1_B", "DANE"]);
    assert_eq!(e[1].sectors, 128);
    assert_eq!(e[1].label, "Moje dane");
    lib.mount(1, "dane").unwrap();
    assert_eq!(lib.mount(2, "dane").err(), Some(DiskError::Busy));
    assert_eq!(lib.delete("dane").err(), Some(DiskError::Busy));
    assert_eq!(maszyna_core::Storage::sectors(&lib, 1), 128);
    lib.unmount(1).unwrap();
    assert_eq!(lib.unmount(1).err(), Some(DiskError::NoMedia));
    lib.set_label("dane", "Nowa").unwrap();
    assert_eq!(lib.find("DaNe").unwrap().label, "Nowa");
    lib.delete("dane").unwrap();
    assert_eq!(lib.find("dane").err(), Some(DiskError::NotFound));
}

#[test]
fn basic_strings_and_arrays() {
    let t = TempLib::new("str");
    let lib = basic_library(&t.0, "");
    let input = "B
A$=\"Ala\":B$=A$+\" ma kota\"
PRINT B$;\"|\";LEN(B$);\"|\";LEFT$(B$,3);\"|\";RIGHT$(B$,4);\"|\";MID$(B$,5,2)
PRINT CHR$(72)+CHR$(73);ASC(\"A\");VAL(\"-12\")*2;STR$(7)+\"!\"
IF A$<\"Ola\" AND A$=\"Ala\" THEN PRINT \"TAK\"
DIM T(4),N$(2)
FOR I=0 TO 4:T(I)=I*I:NEXT:PRINT T(0)+T(1)+T(2)+T(3)+T(4)
N$(1)=\"jeden\":N$(2)=N$(1)+\"+\":PRINT N$(2);LEN(N$(0))
PRINT T(5)
X=A$
Z(10)=3:PRINT Z(10)
dim s$, k, m$(2):s$=\"deklaracja\":m$(2)=\"ok\":print s$;\" \";m$(2)
BYE
Q
";
    let (out, stop) = library_session(lib, input);
    assert_eq!(stop, StopReason::Exit(0), "{out}");
    assert!(out.contains("MASZYNA BASIC v0.2"), "{out}");
    assert!(out.contains("Ala ma kota|11|Ala|kota|ma\r\n"), "{out}");
    assert!(out.contains("HI65-247!\r\n"), "{out}");
    assert!(out.contains("TAK\r\n"), "{out}");
    assert!(out.contains("30\r\n"), "{out}");
    assert!(out.contains("jeden+0\r\n"), "{out}");
    assert!(out.contains("?ZLY INDEKS"), "{out}");
    assert!(out.contains("?ZLY TYP"), "{out}");
    assert!(out.contains("3\r\n"), "{out}");
    assert!(out.contains("deklaracja ok\r\n"), "{out}"); // DIM bez nawiasu
}

#[test]
fn basic_disk_commands() {
    let t = TempLib::new("dsk");
    let lib = basic_library(&t.0, "System");
    let input = "B
MKDISK \"gry\",128,\"Moje gry\"
MKDISK \"gry\",128
MOUNT \"gry\",2
DRIVES
10 PRINT \"z dysku\"
DRIVE 2:SAVE 3
DRIVE 2:SAVE 1
NEW
LOAD 1
RUN
LABEL 2,\"Nowa etykieta\"
RMDISK \"gry\"
UNMOUNT 2
DISKS
MKDISK \"tmp\",16:RMDISK \"tmp\"
DISKS
POKE $FF01,0
";
    let (out, stop) = library_session(lib, input);
    assert_eq!(stop, StopReason::Exit(0), "{out}");
    assert!(out.contains("?DYSK JUZ ISTNIEJE"), "{out}");
    assert!(out.contains("0: BASIC"), "{out}");
    assert!(out.contains("System"), "{out}");
    assert!(out.contains("2: GRY"), "{out}");
    assert!(out.contains("Moje gry"), "{out}");
    assert!(out.contains("3: (pusty)"), "{out}");
    assert!(out.contains("?SLOT POZA DYSKIEM"), "{out}"); // slot 3 nie mieści się na 128 KB
    assert!(out.contains("z dysku\r\n"), "{out}");
    assert!(out.contains("?DYSK JEST PODLACZONY"), "{out}");
    assert!(out.contains("Nowa etykieta"), "{out}");
    assert!(!out.contains("TMP"), "{out}");
    let lib = maszyna_host::disk::DiskLibrary::open(&t.0).unwrap();
    let gry = lib.find("gry").unwrap();
    assert_eq!(gry.label, "Nowa etykieta");
    assert_eq!(gry.sectors, 256);
    assert!(lib.find("tmp").is_err());
}

/// Odtwarza ekran terminala: CR, LF i Backspace (jak widzi go użytkownik).
fn screen(out: &str) -> Vec<String> {
    let mut lines: Vec<Vec<char>> = vec![vec![]];
    let mut col: usize = 0;
    for ch in out.chars() {
        match ch {
            '\n' => {
                lines.push(vec![]);
                col = 0;
            }
            '\r' => col = 0,
            '\x08' => col = col.saturating_sub(1),
            c => {
                let l = lines.last_mut().unwrap();
                while l.len() < col {
                    l.push(' ');
                }
                if col < l.len() {
                    l[col] = c;
                } else {
                    l.push(c);
                }
                col += 1;
            }
        }
    }
    lines.into_iter().map(|l| l.into_iter().collect::<String>().trim_end().to_string()).collect()
}

#[test]
fn basic_line_editing_history() {
    let t = TempLib::new("hist");
    let lib = basic_library(&t.0, "");
    let (up, down, left, del) = ("\x1b[A", "\x1b[B", "\x1b[D", "\x1b[3~");
    let input = format!(
        "B\nPRINT 11\nPRINT 22\n{up}\n{up}{up}\nXYZ{down}PRINT 33\n{up}{down}\nPRI{left}NT 44{del}\n\x1bOA\n\
         10 INPUT A$:PRINT \"[\";A$;\"]\"\nRUN\n{up}ok\nPOKE $FF01,0\n"
    );
    let (out, stop) = library_session(lib, &input);
    assert_eq!(stop, StopReason::Exit(0), "{out}");
    let s = screen(&out);
    let i = s.iter().position(|l| l == "PRINT 11").unwrap();
    let expect = [
        "PRINT 11", "11", "OK", "PRINT 22", "22", "OK",
        "PRINT 22", "22", "OK", // ↑: ostatnie polecenie
        "PRINT 11", "11", "OK", // ↑↑: przedostatnie
        "PRINT 33", "33", "OK", // ↓ czyści wpisane XYZ
        "",                     // ↑↓: pusta linia (bez OK)
        "PRINT 44", "44", "OK", // strzałka w bok i Delete pominięte
        "PRINT 44", "44", "OK", // ESC O A (tryb aplikacji kursora)
        "10 INPUT A$:PRINT \"[\";A$;\"]\"", "RUN",
        "? ok", "[ok]", "OK", // w INPUT historia wyłączona
    ];
    assert_eq!(&s[i..i + expect.len()], &expect[..], "{s:#?}");
}

#[test]
fn basic_graphics_modes() {
    use maszyna_core::devices::video::WIDTH;
    let t = TempLib::new("gfx");
    let lib = basic_library(&t.0, "");
    let mut ram = vec![0u8; 512 * 1024];
    let input = "B
SCREEN 2:BORDER 5:PALETTE 1,4
PLOT 0,0,1:PLOT 319,199,3:LINE 10,50,20,50,2:LINE 30,10,30,20,1
PLOT -5,0:PLOT 400,10:LINE -100,-100,-50,-50
POKE $FF01,0
";
    let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(input), lib, CLOCK);
    assert_eq!(m.run(200_000_000), StopReason::Exit(0));
    let out = m.sys.terminal.host.output_text();
    assert!(!out.contains('?'), "{out}"); // punkty poza ekranem bez błędu
    let mut line = [0u8; WIDTH];
    m.sys.render_line(0, &mut line);
    assert_eq!(line[0], 4); // PALETTE 1,4
    m.sys.render_line(199, &mut line);
    assert_eq!(line[319], 15);
    m.sys.render_line(50, &mut line);
    assert!(line[10..=20].iter().all(|&c| c == 13) && line[9] == 0 && line[21] == 0);
    for y in 10..=20 {
        m.sys.render_line(y, &mut line);
        assert_eq!(line[30], 4, "y={y}");
    }
    assert_eq!(m.sys.video.border, 5);

    // tryb 3 i tekstowy
    let t = TempLib::new("gfx2");
    let lib = basic_library(&t.0, "");
    let mut ram = vec![0u8; 512 * 1024];
    let input = "B
SCREEN 3:PLOT 159,0,12:LINE 0,199,159,0,9
PLOT 5,5:SCREEN 0
SCREEN 1:COLOR 14,4:PRINT \"AB\";
LOCATE 5,3:PRINT 1:PLOT 1,1
POKE $FF01,0
";
    let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(input), lib, CLOCK);
    assert_eq!(m.run(200_000_000), StopReason::Exit(0));
    let out = m.sys.terminal.host.output_text();
    assert!(out.contains("?ZLY TRYB EKRANU"), "{out}"); // PLOT w trybie tekstowym
    let page = m.sys.video_page();
    // ekran tekstowy: "AB" na początku wiersza 0 (żółte na czerwonym), "1" w kolumnie 5 wiersza 3
    assert_eq!(&page[..2], b"AB");
    assert_eq!(page[0x400], 0x4E);
    assert_eq!(page[3 * 40 + 5], b'1');
    assert_eq!(m.sys.video.mode, 1);
}

/// Gra CEGIELKI z automatycznym graczem: paletka podąża za piłką (rejestr stanu klawiszy).
#[test]
fn cegielki_bot_plays() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/cegielki.asm");
    let a = maszyna_asm::assemble_file(&p).unwrap();
    let (lo, hi) = a.range().unwrap();
    let mut disk = boot_image(&a.image(lo, hi, 0), lo, a.entry.unwrap(), 256).unwrap();
    let sym = |n: &str| a.symbol(n).unwrap();
    let mut ram = vec![0u8; 512 * 1024];
    // "B" w monitorze, spacja na ekranie tytułowym
    let term = ScriptTerminal::new("B\n ");
    let mut m = Machine::new(&mut ram, MONITOR_ROM, term, RamDisk { data: &mut disk }, CLOCK);
    m.sys.sound.set_sample_rate(22_050);
    let mut audio = [0i16; 2048];
    let mut loud = 0usize; // próbki z wyraźnym dźwiękiem
    let frame = (CLOCK / 50) as u64;
    let peek = |m: &mut Machine<ScriptTerminal, RamDisk>, addr: u16| {
        let p = m.sys.phys(addr);
        m.sys.ram()[p]
    };
    let score = |m: &mut Machine<ScriptTerminal, RamDisk>| {
        u16::from_be_bytes([peek(m, sym("SCORE")), peek(m, sym("SCORE") + 1)])
    };
    m.run(frame * 50);
    assert_eq!(m.sys.video.mode, 3, "gra powinna być w trybie graficznym");
    assert_eq!(peek(&mut m, sym("BRLEFT")), 60);
    m.sys.keys = 16; // spacja w oknie: wyrzut piłki
    m.run(frame * 2);
    assert_eq!(peek(&mut m, sym("STUCK")), 0);

    // 90 s gry z automatycznym graczem
    for _ in 0..90 * 50 {
        let (bx, px) = (peek(&mut m, sym("BX")) as i32, peek(&mut m, sym("PADX")) as i32);
        let centre = px + 11;
        let fire = if peek(&mut m, sym("STUCK")) != 0 { 16 } else { 0 }; // nowy poziom: wyrzut
        m.sys.keys = fire | if centre < bx - 2 { 2 } else if centre > bx + 2 { 1 } else { 0 };
        assert_eq!(m.run(frame), StopReason::Budget);
        let n = m.sys.sound.read_samples(&mut audio);
        loud += audio[..n].iter().filter(|s| s.abs() > 2000).count();
    }
    // odbicia i rozbite cegły słychać: efekty trwają 30-100 ms, łącznie ponad 0,5 s
    assert!(loud > 11_000, "próbek z dźwiękiem: {loud}");
    let lives = peek(&mut m, sym("LIVES"));
    let level = peek(&mut m, sym("LEVEL"));
    let left = peek(&mut m, sym("BRLEFT"));
    let pts = score(&mut m);
    assert_eq!(lives, 3, "automatyczny gracz nie powinien tracić piłki");
    assert!(level >= 1 || left < 30, "po 90 s: poziom {level}, zostało {left} cegieł");
    assert!(pts >= 300, "punkty: {pts}");

    // gracz ucieka paletką od piłki: piłka wypada 3 razy -> koniec gry
    for _ in 0..3 * 60 * 50 {
        if peek(&mut m, sym("LIVES")) == 0 {
            break;
        }
        let (bx, px) = (peek(&mut m, sym("BX")) as i32, peek(&mut m, sym("PADX")) as i32);
        let fire = if peek(&mut m, sym("STUCK")) != 0 && m.sys.keys & 16 == 0 { 16 } else { 0 };
        m.sys.keys = fire | if px + 11 < bx { 1 } else { 2 };
        m.run(frame);
    }
    m.sys.keys = 0;
    m.run(frame * 5);
    assert_eq!(peek(&mut m, sym("LIVES")), 0);
    assert_eq!(m.sys.video.mode, 1, "ekran końca gry jest tekstowy");
    let text: String = m.sys.video_page()[..1000].iter().map(|&c| c as char).collect();
    assert!(text.contains("KONIEC GRY"), "{text}");
    assert!(text.contains(&format!("{:05}", score(&mut m))), "wynik na ekranie");
    // Q kończy grę i wraca do monitora
    m.sys.terminal.host.input.extend(b"Q");
    m.run(frame * 10);
    assert_eq!(m.sys.video.mode, 0);
    assert!(m.sys.terminal.host.output_text().ends_with("> "));
}

#[test]
fn basic_sound_commands() {
    let t = TempLib::new("snd");
    let run = |input: &str| {
        let lib = maszyna_host::disk::DiskLibrary::open(&t.0).unwrap();
        let mut lib = lib;
        lib.mount(0, "basic").unwrap();
        let mut ram = vec![0u8; 512 * 1024];
        let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(input), lib, CLOCK);
        assert_eq!(m.run(200_000_000), StopReason::Exit(0));
        (m.sys.terminal.host.output_text(), (0..16).map(|n| m.sys.sound.reg(n)).collect::<Vec<u8>>())
    };
    drop(basic_library(&t.0, ""));

    // polecenia wpisane bezpośrednio: rejestry zostają ustawione
    let (out, r) = run("B
SOUND 0,284,15:SOUND 2,1000,16:ENVELOPE 10,300:PSG 6,17
SOUND 1,0,7
SOUND 3,1,1
POKE $FF01,0
");
    assert!(out.contains("?ZLY INDEKS"), "{out}"); // kanał 3 nie istnieje
    assert_eq!((r[0], r[1], r[8]), (28, 1, 15)); // kanał A: okres 284 = $11C, głośność 15
    assert_eq!((r[2], r[3], r[9]), (0, 0, 7)); // kanał B: okres 0
    assert_eq!((r[4], r[5], r[10]), (232, 3, 16)); // kanał C: okres 1000 = $3E8, z obwiedni
    assert_eq!((r[11], r[12], r[13], r[6]), (44, 1, 10, 17)); // okres obwiedni 300 = $12C
    assert_eq!(r[7], 0b111010); // ton A i C włączone, ton B i szum wyłączone

    // program kończący się przez END: BASIC wycisza układ
    let (_, r) = run("B
10 SOUND 1,100,12
20 END
RUN
POKE $FF01,0
");
    assert_eq!((r[2], r[7]), (100, 0x3F));
    assert_eq!((r[8], r[9], r[10]), (0, 0, 0));
}

/// Deasembler monitora (polecenie U): tekst każdej linii, złożony z powrotem
/// assemblerem Maszyny, daje dokładnie te same bajty.
#[test]
fn monitor_disassembler_round_trip() {
    // każdy kod (strona 0, 2, 3) w osobnym 8-bajtowym polu; argumenty = $12 (NOP),
    // więc resztę pola deasembler czyta jako NOP-y i pola się nie rozjeżdżają
    let mut code = vec![];
    for prefix in [None, Some(0x10u8), Some(0x11)] {
        for op in 0..=255u8 {
            if prefix.is_none() && (op == 0x10 || op == 0x11) {
                continue;
            }
            let mut slot = vec![0x12u8; 8];
            match prefix {
                Some(p) => {
                    slot[0] = p;
                    slot[1] = op;
                }
                None => slot[0] = op,
            }
            code.extend(slot);
        }
    }
    // wszystkie bajty trybu indeksowego dla LDA ,  potem dwa bajty $12
    for pb in 0..=255u8 {
        code.extend([0xA6, pb, 0x12, 0x12, 0x12, 0x12]);
    }
    let base = 0x2000u16;
    assert!(code.len() < 0x6000);

    let mut ram = vec![0u8; 512 * 1024];
    let n_instr = 0x4000;
    let input = format!("U {base:04X} {n_instr:X}\nQ\n");
    let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(&input), NullDisk, CLOCK);
    for (i, b) in code.iter().enumerate() {
        let p = m.sys.phys(base + i as u16);
        m.sys.ram()[p] = *b;
    }
    assert_eq!(m.run(2_000_000_000), StopReason::Exit(0));
    let out = m.sys.terminal.host.output_text();

    let (mut checked, mut unknown) = (0, 0);
    let mut mnemonics = std::collections::BTreeSet::new();
    for line in out.lines().filter(|l| l.len() > 24 && l.as_bytes()[4] == b' ' && !l.starts_with('>')) {
        let addr = u16::from_str_radix(&line[..4], 16).unwrap();
        if (addr as usize) >= base as usize + code.len() {
            break;
        }
        let bytes: Vec<u8> = line[6..22].split_whitespace().map(|h| u8::from_str_radix(h, 16).unwrap()).collect();
        let text = line[24..].trim();
        assert_eq!(&code[(addr - base) as usize..][..bytes.len()], &bytes[..], "{line}");
        let mn = text.split_whitespace().next().unwrap();
        if mn == "???" {
            unknown += 1;
            continue;
        }
        // niekanoniczne bajty trybu indeksowego (nieudokumentowane) nie mają zapisu w assemblerze
        if line.contains("???") {
            continue;
        }
        let src = format!(" ORG ${addr:04X}\n {text}\n");
        let a = maszyna_asm::assemble(&src).unwrap_or_else(|e| panic!("{line}\n{e:?}"));
        let (lo, hi) = a.range().unwrap();
        let again = a.image(lo, hi, 0);
        if again != bytes {
            // wyjątki: równoważne, ale niekanoniczne bajty trybu indeksowego, których assembler
            // nie wytworzy: ,PCR i [adres] z dowolnymi bitami rejestru (np. $AC zamiast $8C)
            // oraz przesunięcie 5-bitowe równe 0 (np. $00 = "0,X"), które assembler zapisze krócej jako ",X"
            let pb_noncanonical = bytes.len() >= 2
                && bytes[0] == 0xA6
                && ((bytes[1] & 0x80 != 0 && matches!(bytes[1] & 0x0F, 0xC | 0xD | 0xF) && bytes[1] & 0x60 != 0)
                    || bytes[1] & 0x9F == 0x00);
            assert!(pb_noncanonical, "{line}\n  złożone z powrotem: {again:02X?}");
        }
        mnemonics.insert(mn.to_string());
        checked += 1;
    }
    // 221 + 38 + 9 kodów + 256 bajtów trybu indeksowego, plus NOP-y wypełnienia
    assert!(checked > 1500, "sprawdzono {checked}");
    assert_eq!(mnemonics.len(), 132, "{mnemonics:?}"); // wszystkie mnemoniki poza "???"
    // nieznane kody: 256-221-2 na stronie 0, 256-38 i 256-9 na stronach 2 i 3, i 1 x pola
    assert!(unknown > 400, "nieznanych: {unknown}");

    // kilka linii wzorcowych
    for want in [
        "LDA   [$1212]", "LDA   ,X++", "LDA   [,--S]", "LDA   D,U", "LDA   -$0E,X", ",PCR",
        "PSHS  A,X", "PULU  A,X", "TFR   X,Y", "ANDCC #$12", "LBRA  $", "CMPS  #$1212", "SWI3",
    ] {
        assert!(out.contains(want), "brak: {want}");
    }
}

/// Demo: 50 klatek na sekundę, muzyka w przerwaniu, sprzątanie po Q.
#[test]
fn demo_runs_at_full_frame_rate() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/demo.asm");
    let a = maszyna_asm::assemble_file(&p).unwrap();
    let (lo, hi) = a.range().unwrap();
    let mut disk = boot_image(&a.image(lo, hi, 0), lo, a.entry.unwrap(), 64).unwrap();
    let sym = |n: &str| a.symbol(n).unwrap();
    let mut ram = vec![0u8; 512 * 1024];
    let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new("B\n"), RamDisk { data: &mut disk }, CLOCK);
    m.sys.sound.set_sample_rate(22_050);
    let peek = |m: &mut Machine<ScriptTerminal, RamDisk>, addr: u16| {
        let p = m.sys.phys(addr);
        m.sys.ram()[p]
    };
    // po wyjściu z dema wektor IRQ w RAM ma znowu wskazywać obsługę z monitora
    let rom = maszyna_asm::assemble_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom/monitor.asm")).unwrap();
    let irq_before = rom.symbol("NOINT").unwrap();
    m.run(CLOCK as u64); // start dema
    assert_eq!(m.sys.video.mode, 3);
    let t0 = peek(&mut m, sym("TIME"));
    let mut audio = [0i16; 4096];
    let mut loud = 0;
    for _ in 0..100 {
        m.run(CLOCK as u64 / 50);
        let n = m.sys.sound.read_samples(&mut audio);
        loud += audio[..n].iter().filter(|s| s.abs() > 2000).count();
    }
    let frames = peek(&mut m, sym("TIME")).wrapping_sub(t0);
    assert!((98..=101).contains(&frames), "klatek w 2 s: {frames} (oczekiwane 100)");
    assert!(loud > 3_000, "muzyka gra: {loud} głośnych próbek w 2 s"); // nuty szybko gasną, są pauzy
    // napis się przesuwa: w obszarze napisu są zapalone punkty
    let page = m.sys.video_page();
    assert!(page[sym("SCRY") as usize * 80..][..16 * 80].iter().any(|&b| b != 0));

    m.sys.terminal.host.input.extend(b"q");
    m.run(CLOCK as u64 / 5);
    assert_eq!(m.sys.video.mode, 0);
    assert_eq!(u16::from_be_bytes([peek(&mut m, 0x0106), peek(&mut m, 0x0107)]), irq_before);
    assert_eq!((m.sys.sound.reg(8), m.sys.sound.reg(9), m.sys.sound.reg(10)), (0, 0, 0));
    assert!(m.sys.terminal.host.output_text().ends_with("> "));
}

/// ARKUSZ 6809: maszyna z arkuszem w pamięci, sterowana klawiszami.
struct Arkusz {
    a: maszyna_asm::Assembly,
}

impl Arkusz {
    fn new() -> Self {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sw/arkusz.asm");
        Arkusz { a: maszyna_asm::assemble_file(&p).unwrap() }
    }
    fn disk(&self) -> Vec<u8> {
        let (lo, hi) = self.a.range().unwrap();
        boot_image(&self.a.image(lo, hi, 0), lo, self.a.entry.unwrap(), 2048).unwrap()
    }
}

fn peek(m: &mut Machine<ScriptTerminal, RamDisk>, addr: u16) -> u8 {
    let p = m.sys.phys(addr);
    m.sys.ram()[p]
}

/// Typ i wartość (x100) komórki, np. ("B", 5); None = pusta.
fn cell(m: &mut Machine<ScriptTerminal, RamDisk>, col: char, row: u16) -> Option<(u8, i32, bool, String)> {
    let i = (row - 1) * 26 + (col as u16 - 'A' as u16);
    let ip = 0x7300 + i * 2;
    let rec = u16::from_be_bytes([peek(m, ip), peek(m, ip + 1)]);
    if rec == 0 {
        return None;
    }
    let v = i32::from_be_bytes([peek(m, rec + 1), peek(m, rec + 2), peek(m, rec + 3), peek(m, rec + 4)]);
    let err = peek(m, rec + 5) != 0;
    let mut txt = String::new();
    for k in 0..24 {
        let c = peek(m, rec + 7 + k);
        if c == 0 {
            break;
        }
        txt.push(c as char);
    }
    Some((peek(m, rec), v, err, txt))
}

fn screen_rows(m: &Machine<ScriptTerminal, RamDisk>) -> Vec<String> {
    let page = m.sys.video_page();
    (0..25).map(|r| page[r * 40..r * 40 + 40].iter().map(|&c| (c & 0x7F) as char).collect::<String>().trim_end().to_string()).collect()
}

fn keys(m: &mut Machine<ScriptTerminal, RamDisk>, s: &str) {
    m.sys.terminal.host.input.extend(s.bytes());
    // obsłuż wszystkie znaki (i przeliczenie), z zapasem czasu
    for _ in 0..400 {
        m.run(CLOCK as u64 / 50);
        if m.sys.terminal.host.input.is_empty() {
            m.run(CLOCK as u64 / 5);
            return;
        }
    }
    panic!("arkusz nie przyjął wszystkich klawiszy");
}

#[test]
fn arkusz_formulas_copy_and_disk() {
    let ark = Arkusz::new();
    let mut disk = ark.disk();
    let mut ram = vec![0u8; 512 * 1024];
    let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new("B\n"), RamDisk { data: &mut disk }, CLOCK);
    m.run(CLOCK as u64);
    assert_eq!(m.sys.video.mode, 1, "arkusz działa w trybie tekstowym");
    let (up, dn, rt) = ("\x1b[A", "\x1b[B", "\x1b[C");
    let _ = dn;

    // liczby, teksty, formuły; A3 odwołuje się do komórki niżej (A4)
    keys(&mut m, "1500\r230,5\r=A4*2\r-12.345\r\"77\rabc\r");
    assert_eq!(cell(&mut m, 'A', 1).unwrap().1, 150000);
    assert_eq!(cell(&mut m, 'A', 2).unwrap().1, 23050);
    assert_eq!(cell(&mut m, 'A', 4).unwrap().1, -1234); // dwa miejsca po przecinku (obcięte)
    assert_eq!(cell(&mut m, 'A', 3).unwrap().1, -2468); // przeliczone "w przód"
    let a5 = cell(&mut m, 'A', 5).unwrap();
    assert_eq!((a5.0, a5.3.as_str()), (2, "77")); // tekst wymuszony cudzysłowem
    assert_eq!(cell(&mut m, 'A', 6).unwrap().3, "abc");

    // funkcje i zaokrąglanie
    keys(&mut m, &format!("{up}{up}{up}{up}{up}{up}{rt}=SUMA(A1:A4)\r=A1/7\r=SREDNIA(A1:A2)\r=ILE(A1:A6)\r=MIN(A1:A4)\r=MAX(A1:A4)\r=2,5*-3\r=(1+2)*3-4/8\r"));
    let v = |m: &mut Machine<ScriptTerminal, RamDisk>, c, r| cell(m, c, r).unwrap().1;
    assert_eq!(v(&mut m, 'B', 1), 150000 + 23050 - 2468 - 1234);
    assert_eq!(v(&mut m, 'B', 2), 21429); // 1500/7 = 214,2857 -> 214,29
    assert_eq!(v(&mut m, 'B', 3), 86525); // (1500 + 230,5) / 2
    assert_eq!(v(&mut m, 'B', 4), 400); // 4 komórki z liczbami (teksty się nie liczą)
    assert_eq!(v(&mut m, 'B', 5), -2468);
    assert_eq!(v(&mut m, 'B', 6), 150000);
    assert_eq!(v(&mut m, 'B', 7), -750);
    assert_eq!(v(&mut m, 'B', 8), 850);

    // błędy: dzielenie przez 0, składnia, przepełnienie, odwołanie do błędu
    keys(&mut m, "=1/0\r=2+*3\r=10000000*10000000\r=B9+1\r");
    for r in 9..=12 {
        assert!(cell(&mut m, 'B', r).unwrap().2, "B{r} powinno mieć błąd");
    }
    assert!(screen_rows(&m).iter().any(|l| l.contains("#BLAD")));

    // kopiowanie z przesuwaniem odwołań: C1 = A1+$A$2 -> C1:E3
    keys(&mut m, "/IC1\r=A1+$A$2\r");
    keys(&mut m, &format!("{up}/KC1:E3\r"));
    assert_eq!(cell(&mut m, 'D', 2).unwrap().3, "=B2+$A$2");
    assert_eq!(cell(&mut m, 'E', 3).unwrap().3, "=C3+$A$2");
    assert_eq!(v(&mut m, 'C', 3), -2468 + 23050);
    assert_eq!(v(&mut m, 'D', 1), v(&mut m, 'B', 1) + 23050);

    // szerokość kolumny, usuwanie, skok
    keys(&mut m, "/S12\r/IA6\r/U");
    assert!(cell(&mut m, 'A', 6).is_none());
    assert_eq!(peek(&mut m, ark.a.symbol("COLW").unwrap() + 2), 12); // kursor był w kolumnie C

    // zapis do slotu 3, nowy arkusz, wczytanie
    keys(&mut m, "/Z3\r");
    assert!(screen_rows(&m)[1].contains("Zapisano"), "{:?}", screen_rows(&m));
    keys(&mut m, "/NT\r");
    assert!(cell(&mut m, 'A', 1).is_none());
    keys(&mut m, "/W3\r");
    assert!(screen_rows(&m)[1].contains("Wczytano"));
    assert_eq!(v(&mut m, 'A', 1), 150000);
    assert_eq!(cell(&mut m, 'E', 3).unwrap().3, "=C3+$A$2");
    keys(&mut m, "/W7\r");
    assert!(screen_rows(&m)[1].contains("nie ma arkusza"));

    // ekran: komórka B1 jako tekst w siatce, wiersz 0 pokazuje adres i formułę
    keys(&mut m, "/IB1\r");
    let s = screen_rows(&m);
    assert!(s[0].starts_with("B1: =SUMA(A1:A4)"), "{:?}", s[0]);
    assert!(s[3].contains("1500") && s[3].contains("1693.48"), "{:?}", s[3]);

    // /X: powrót do monitora
    keys(&mut m, "/X");
    assert_eq!(m.sys.video.mode, 0);
    assert!(m.sys.terminal.host.output_text().ends_with("> "));
}

#[test]
fn monitor_station_number_survives_reset() {
    use maszyna_host::nvram::NvramFile;
    let dir = std::env::temp_dir().join(format!("maszyna-nvram-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("stacja.nvram");

    let mut ram = vec![0u8; 256 * 1024];
    let term = ScriptTerminal::new("N\nN 300\nN 255\nN 5 dom\nN 7\nI\nQ\n");
    let mut m = Machine::new(&mut ram, MONITOR_ROM, term, NullDisk, CLOCK);
    let (f, warn) = NvramFile::load(&path, &mut m.sys.nvram);
    assert!(warn.is_none());
    assert_eq!(m.run(20_000_000), StopReason::Exit(0));
    let out = m.sys.terminal.host.output_text();
    assert!(out.contains("Stacja: brak"), "{out}");
    assert_eq!(out.matches("?\r\n").count(), 2, "{out}");
    assert!(out.contains("Stacja: 5, siec DOM"), "{out}");
    assert!(out.contains("Stacja: 7, siec DOM"), "{out}");
    f.sync(&mut m.sys.nvram).unwrap();

    // reset: pamięć ustawień zostaje, banner pokazuje stację
    m.sys.terminal.host = ScriptTerminal::new("Q\n");
    m.reset();
    m.run(10_000_000);
    assert!(m.sys.terminal.host.output_text().contains("Stacja: 7, siec DOM"));

    // „wyłączenie”: nowa Maszyna czyta plik
    let mut ram2 = vec![0u8; 256 * 1024];
    let mut m2 = Machine::new(&mut ram2, MONITOR_ROM, ScriptTerminal::new("N 0\nQ\n"), NullDisk, CLOCK);
    NvramFile::load(&path, &mut m2.sys.nvram);
    assert_eq!((m2.sys.nvram.station(), m2.sys.nvram.net_name()), (7, &b"DOM"[..]));
    m2.run(10_000_000);
    let out2 = m2.sys.terminal.host.output_text();
    assert!(out2.contains("N 0\r\nStacja: brak"), "{out2}");
    assert_eq!(m2.sys.nvram.station(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Program w pętli: odkłada $1234 na stos i w kółko sprawdza, czy tam jest
/// (inaczej kończy emulator kodem 7), zwiększając licznik pod $3000.
const LOOP_PROG: &str = "E 2000 8E 12 34 34 10 7C 30 00 AE E4 8C 12 34 27 F6 86 07 B7 FF 01\n";

#[test]
fn ctrl_b_breaks_and_c_continues() {
    let mut ram = vec![0u8; 256 * 1024];
    let input = format!("C\n{LOOP_PROG}G 2000\n");
    let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(&input), NullDisk, CLOCK);
    assert_eq!(m.run(2_000_000), StopReason::Budget);
    let count = |m: &mut Machine<ScriptTerminal, NullDisk>| m.sys.ram()[0x3000];
    assert!(count(&mut m) > 0, "program działa");
    // Ctrl+B
    m.cpu.nmi();
    m.run(1_000_000);
    let out = m.sys.terminal.host.output_text();
    assert!(out.starts_with("\r\nMASZYNA") && out.contains("> C\r\n?\r\n"), "C bez przerwania: {out}");
    let stop = out.rsplit("STOP").next().unwrap().to_string();
    assert!(out.contains("STOP CC="), "{out}");
    let pc = u16::from_str_radix(&stop[stop.find("PC=").unwrap() + 3..][..4], 16).unwrap();
    assert!((0x2005..0x200F).contains(&pc), "PC={pc:04X}: {stop}");
    assert!(stop.contains(" X=1234"), "{stop}");
    // praca w monitorze nie może zniszczyć stosu programu
    let c0 = count(&mut m);
    m.sys.terminal.host.input.extend(b"D 0700 100\nU F000 20\nM\nI\nX\nE 3000 00\nC\n");
    m.run(5_000_000);
    assert_eq!(m.sys.exit_code, None, "stos programu zniszczony");
    let c1 = count(&mut m);
    assert_ne!(c1, c0, "program wznowiony");
    // ponowne przerwanie i wyjście z emulatora
    m.cpu.nmi();
    m.sys.terminal.host.input.extend(b"Q\n");
    assert_eq!(m.run(5_000_000), StopReason::Exit(0));
    assert_eq!(m.sys.terminal.host.output_text().matches("STOP CC=").count(), 2);
}

#[test]
fn monitor_arrows_scroll_listing() {
    let input = format!(
        "{LOOP_PROG}U 2000 2\n\x1b[B\x1b[B\x1b[A\x1b[A\x1b[A\nD 3000 20\n\x1b[B\x1b[A\x1b[A\nE 2100 \x1b[A\n\x1b[A\nQ\n"
    );
    let (out, stop, _) = session(None, 256, &input, 20_000_000);
    assert_eq!(stop, StopReason::Exit(0));
    let addrs: Vec<&str> = out
        .split(['\r', '\n'])
        .filter_map(|l| l.get(..4).filter(|a| a.chars().all(|c| c.is_ascii_hexdigit())))
        .collect();
    assert_eq!(
        addrs,
        ["2000", "2003", "2005", "2008", "2005", "2003", "2000", "3000", "3010", "3020", "3010", "3000"],
        "{out}"
    );
    assert!(out.contains("2005  7C 30 00          INC   $3000"), "{out}");
    // strzałka w niepustej linii jest pomijana, a po innym poleceniu nic nie przewija
    assert!(out.contains("> E 2100 \r\n> \r\n> Q"), "{out}");
}

/// Flash w pamięci (jak na Pico: skasowany = $FF).
struct TestFlash<'a>(&'a mut Vec<u8>);

impl maszyna_core::Flash for TestFlash<'_> {
    fn size(&self) -> u32 {
        self.0.len() as u32
    }
    fn read(&mut self, offset: u32, buf: &mut [u8]) {
        let o = offset as usize;
        buf.copy_from_slice(&self.0[o..o + buf.len()]);
    }
    fn write_block(&mut self, offset: u32, data: &[u8; maszyna_core::devices::flashlib::BLOCK]) -> bool {
        let o = offset as usize;
        self.0[o..o + data.len()].copy_from_slice(data);
        true
    }
}

/// BASIC na bibliotece dysków we flashu (jak na Pico): dysk utworzony w BASIC-u i zapisany
/// program przetrwają „wyłączenie zasilania”.
#[test]
fn basic_on_flash_library() {
    use maszyna_core::{Builtin, FlashLibrary};
    let (prog, load, exec) = sw("basic.asm");
    let mut img = boot_image(&prog, load, exec, 768).unwrap();
    img.truncate((1 + prog.len().div_ceil(512)) * 512);
    let basic = Builtin { name: b"BASIC", image: Box::leak(img.into_boxed_slice()), kb: 384 };
    let mut flash = vec![0xFFu8; 1536 * 1024];
    let run = |flash: &mut Vec<u8>, input: &str| {
        let mut lib = FlashLibrary::open(TestFlash(flash), std::slice::from_ref(&basic));
        lib.mount(0, b"BASIC").unwrap();
        let mut ram = vec![0u8; 128 * 1024];
        let mut m = Machine::new(&mut ram, MONITOR_ROM, ScriptTerminal::new(input), lib, CLOCK);
        let r = m.run(400_000_000);
        m.sys.disk.dev.flush();
        (m.sys.terminal.host.output_text(), r)
    };
    let (out, stop) = run(
        &mut flash,
        "B
MKDISK \"dane\",96,\"Moje dane\"
MOUNT \"dane\",1
10 PRINT \"z flasha\"
DRIVE 1:SAVE 0
SAVE 4
POKE $FF01,0
",
    );
    assert_eq!(stop, StopReason::Exit(0), "{out}");
    assert!(out.contains("MASZYNA BASIC v0.2"), "{out}");
    assert!(out.contains("?SLOT POZA DYSKIEM"), "{out}"); // 96 KB: mieści się tylko slot 0
    let (out, stop) = run(
        &mut flash,
        "B
DISKS
MOUNT \"dane\",1
DRIVE 1:LOAD 0
RUN
POKE $FF01,0
",
    );
    assert_eq!(stop, StopReason::Exit(0), "{out}");
    assert!(out.contains("DANE"), "{out}");
    assert!(out.contains("Moje dane"), "{out}");
    assert!(out.contains("z flasha\r\n"), "{out}");
}
