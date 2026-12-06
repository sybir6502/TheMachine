//! `maszyna` – uruchamianie Maszyny 6809 i narzędzia (assembler, tworzenie dysku).

use maszyna_core::{Machine, StopReason, Storage, SECTOR_SIZE};
use maszyna_host::disk::{boot_image, error_text, normalize_name, store_label, DiskLibrary, MAX_DISK_KB};
use maszyna_host::audio::{Player, WavWriter, SAMPLE_RATE};
use maszyna_host::net::{UdpLink, DEFAULT_PORT};
use maszyna_host::nvram::{describe, NvramFile};
use maszyna_host::term::ConsoleTerminal;
use maszyna_host::video::{render_frame, save_png, VideoWindow};
use maszyna_host::{DEFAULT_CLOCK_HZ, MONITOR_ROM};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const USAGE: &str = "\
Maszyna 6809 – wirtualny komputer 8-bitowy

UŻYCIE:
  maszyna run [opcje]              uruchom Maszynę (monitor w ROM)
      --disk NAZWA|PLIK            dysk w napędzie 0: nazwa z biblioteki lub ścieżka do obrazu
      --mount N=NAZWA|PLIK         dysk w napędzie N (0-3), można powtarzać
      --lib KATALOG                biblioteka dysków (domyślnie $MASZYNA_DYSKI lub ./dyski)
      --ram KB                     rozmiar RAM, wielokrotność 16 (domyślnie 512)
      --mhz N                      taktowanie, 0 = bez ograniczeń (domyślnie 2)
      --rom PLIK                   własny ROM (do 8 KB, mapowany na koniec $FFFF)
      --trace                      ślad wykonania na stderr
      --video                      okno z obrazem karty graficznej
      --scale N                    powiększenie okna (domyślnie 3)
      --png PLIK                   po zakończeniu zapisz ostatnią klatkę obrazu do PNG
      --sound                      dźwięk (przez pacat, pw-cat lub aplay)
      --wav PLIK                   zapisz dźwięk do pliku WAV
      --nvram PLIK                 pamięć ustawień (domyślnie maszyna.nvram w bibliotece dysków);
                                   każda Maszyna w sieci potrzebuje własnego pliku
      --station N                  zapisz numer stacji 1-254 (0 = sieć wyłączona)
      --net NAZWA                  zapisz nazwę sieci (do 16 znaków)
      --net-port N                 port UDP sieci (domyślnie 6809)
      --net-bcast ADRES            adres rozgłoszeń (domyślnie 255.255.255.255;
                                   kilka Maszyn na jednym komputerze: 127.255.255.255)
      --aux PORT                   port szeregowy AUX Maszyny ($FF54): port komputera
                                   (/dev/ttyUSB0, Bluetooth /dev/rfcomm0, COM5), tcp:HOST:PORT
                                   albo ft817 (symulator radia do prób CAT)
  maszyna asm WE.asm [-o WY.bin] [-l LISTING]
                                   asembluj (wynik: obraz od najniższego adresu)
  maszyna pascal PLIK.pas [-o PLIK.COM] [-l PLIK.asm]
                                   skompiluj program w Pascalu do programu .COM dla PS/M
                                   (-l: zapisz wygenerowany asembler)
  maszyna mkdisk PLIK.img [--size KB] [--label TEKST] [--boot PROGRAM.asm|.bin [--load ADR] [--exec ADR]] [--force]
                                   utwórz obraz dysku w dowolnym miejscu (opcjonalnie startowy)

  maszyna nes translate GRA.nes [-o PLIK.img | --name NAZWA] [--label TEKST] [--listing PLIK.asm]
                                   przetłumacz grę NES (mapper 0) na kod 6809: dysk startowy
                                   (polecenie B w monitorze uruchamia grę; obraz w oknie --video;
                                   pad: strzałki, X = A, Z = B, Enter = Start, Shift/Tab = Select)
  maszyna nes compare GRA.nes [--frames N] [--input SKRYPT|@PLIK] [--png KATALOG]
                                   uruchom grę w emulatorze wzorcowym NES i przetłumaczoną na Maszynie,
                                   porównaj każdą klatkę, stan przy każdym NMI i dostępy do urządzeń
  maszyna nes side GRA.nes [--scale N] [--frames N] [--png PLIK]
                                   okno: wzorzec NES i Maszyna obok siebie, ten sam pad, porównanie na żywo
                                   (--frames: koniec po N klatkach, --png: zapisz ostatni widok)
      --trace N [--input ...]      (translate/compare/side) przed tłumaczeniem przejdź N klatek
                                   w emulatorze wzorcowym i dołącz znalezione punkty wejścia
      skrypt wejścia: klatka:przyciski szesnastkowo, np. 200:08,210:00 (b0 A, b1 B, b2 Select,
                                   b3 Start, b4 góra, b5 dół, b6 lewo, b7 prawo)

  maszyna disk list                lista dysków w bibliotece
  maszyna disk create NAZWA [--size KB] [--label TEKST] [--boot PROGRAM.asm|.bin]
                                   utwórz dysk w bibliotece (domyślnie 1024 KB)
  maszyna disk delete NAZWA        usuń dysk z biblioteki
  maszyna disk label NAZWA TEKST   ustaw etykietę dysku
      (dla poleceń disk także --lib KATALOG)

  maszyna fs format DYSK [--size KB] [--label TEKST]
                                   sformatuj dysk dla systemu PS/M (tworzy go w bibliotece, jeśli
                                   nie istnieje; w monitorze B uruchamia system)
  maszyna fs sys DYSK              odśwież system PS/M na dysku (pliki zostają)
  maszyna fs ls DYSK               pliki na dysku PS/M
  maszyna fs put DYSK PLIK... [--as NAZWA.TYP]
                                   skopiuj pliki na dysk; PLIK.asm jest asemblowany do PLIK.COM,
                                   PLIK.pas kompilowany (Pascal) do PLIK.COM
  maszyna fs get DYSK NAZWA.TYP [-o PLIK]
                                   skopiuj plik z dysku (plik tekstowy bez dopełnienia Ctrl+Z)
  maszyna fs rm DYSK NAZWA.TYP     usuń plik
      (DYSK: nazwa z biblioteki lub ścieżka do obrazu; także --lib KATALOG)

W trakcie pracy Ctrl+B przerywa program (monitor pokazuje, gdzie stanął; C wznawia),
a Ctrl+] kończy emulator. Polecenie H w monitorze wyświetla pomoc.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = match args.first().map(String::as_str) {
        Some("run") => cmd_run(&args[1..]),
        Some("asm") => cmd_asm(&args[1..]),
        Some("pascal") => cmd_pascal(&args[1..]),
        Some("mkdisk") => cmd_mkdisk(&args[1..]),
        Some("disk") => cmd_disk(&args[1..]),
        Some("fs") => cmd_fs(&args[1..]),
        Some("nes") => cmd_nes(&args[1..]),
        _ => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
    };
    match res {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("błąd: {e}");
            ExitCode::from(1)
        }
    }
}

/// Prosty parser opcji `--nazwa wartość`.
struct Opts {
    free: Vec<String>,
    named: Vec<(String, Option<String>)>,
}

impl Opts {
    fn parse(args: &[String], flags: &[&str]) -> Opts {
        let mut free = vec![];
        let mut named = vec![];
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if a.starts_with('-') && a.len() > 1 {
                if flags.contains(&a.as_str()) {
                    named.push((a.clone(), None));
                } else {
                    named.push((a.clone(), it.next().cloned()));
                }
            } else {
                free.push(a.clone());
            }
        }
        Opts { free, named }
    }
    fn get(&self, names: &[&str]) -> Result<Option<&str>, String> {
        for (n, v) in &self.named {
            if names.contains(&n.as_str()) {
                return v.as_deref().map(Some).ok_or_else(|| format!("{n} wymaga wartości"));
            }
        }
        Ok(None)
    }
    fn get_all(&self, name: &str) -> Result<Vec<&str>, String> {
        self.named
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(n, v)| v.as_deref().ok_or_else(|| format!("{n} wymaga wartości")))
            .collect()
    }
    fn flag(&self, name: &str) -> bool {
        self.named.iter().any(|(n, _)| n == name)
    }
    fn check(&self, known: &[&str]) -> Result<(), String> {
        for (n, _) in &self.named {
            if !known.contains(&n.as_str()) {
                return Err(format!("nieznana opcja {n}"));
            }
        }
        Ok(())
    }
}

fn parse_num(s: &str) -> Result<u32, String> {
    let r = if let Some(h) = s.strip_prefix('$').or_else(|| s.strip_prefix("0x")) {
        u32::from_str_radix(h, 16)
    } else {
        s.parse()
    };
    r.map_err(|_| format!("niepoprawna liczba '{s}'"))
}

fn cmd_run(args: &[String]) -> Result<u8, String> {
    let o = Opts::parse(args, &["--trace", "--video", "--sound"]);
    o.check(&[
        "--disk", "--mount", "--lib", "--ram", "--mhz", "--rom", "--trace", "--video", "--scale", "--png", "--sound", "--wav",
        "--nvram", "--station", "--net", "--net-port", "--net-bcast", "--aux",
    ])?;
    let ram_kb = o.get(&["--ram"])?.map(parse_num).transpose()?.unwrap_or(512);
    if ram_kb < 64 || ram_kb % 16 != 0 || ram_kb > 4096 {
        return Err("--ram: od 64 do 4096 KB, wielokrotność 16".into());
    }
    let mhz_explicit = o.get(&["--mhz"])?.is_some();
    let mhz: f64 = o.get(&["--mhz"])?.map(|s| s.parse().map_err(|_| "--mhz: liczba")).transpose()?.unwrap_or(2.0);
    let clock_hz = if mhz > 0.0 { (mhz * 1e6) as u32 } else { DEFAULT_CLOCK_HZ };

    let rom_data: Vec<u8> = match o.get(&["--rom"])? {
        Some(p) => {
            let d = std::fs::read(p).map_err(|e| format!("{p}: {e}"))?;
            if d.len() > 8192 {
                return Err("ROM większy niż 8 KB".into());
            }
            d // Maszyna wyrównuje ROM do końca przestrzeni adresowej
        }
        None => MONITOR_ROM.to_vec(),
    };

    let mut ram = vec![0u8; ram_kb as usize * 1024];
    let mut lib = open_library(&o)?;
    let mut mounts: Vec<(u8, &str)> = vec![];
    if let Some(d) = o.get(&["--disk"])? {
        mounts.push((0, d));
    }
    for m in o.get_all("--mount")? {
        let (d, n) = m.split_once('=').ok_or("--mount: oczekiwano N=NAZWA")?;
        let d: u8 = d.parse().map_err(|_| "--mount: numer napędu 0-3")?;
        mounts.push((d, n));
    }
    for (drive, what) in mounts {
        mount_any(&mut lib, drive, what)?;
    }
    let term = ConsoleTerminal::new();
    let quit = term.quit.clone();
    let brk = term.brk.clone();
    let mut window = if o.flag("--video") {
        let scale = o.get(&["--scale"])?.map(parse_num).transpose()?.unwrap_or(3) as usize;
        Some(VideoWindow::open(scale, term.key_sender(), quit.clone(), brk.clone())?)
    } else {
        None
    };
    let png_out = o.get(&["--png"])?.map(PathBuf::from);
    let mut player = if o.flag("--sound") {
        match Player::start() {
            Ok(p) => Some(p),
            Err(e) => {
                eprint!("uwaga: {e}\r\n");
                None
            }
        }
    } else {
        None
    };
    let mut wav = match o.get(&["--wav"])? {
        Some(p) => Some(WavWriter::create(Path::new(p)).map_err(|e| format!("{p}: {e}"))?),
        None => None,
    };
    let mut samples = vec![0i16; 4096];
    let mut last_frame = Instant::now();
    let interactive = term.is_interactive();
    if interactive {
        let sound = match (&player, o.flag("--sound")) {
            (Some(p), _) => format!("dźwięk: {}", p.name),
            (None, true) => "dźwięk: brak odtwarzacza".into(),
            (None, false) => "bez dźwięku (--sound)".into(),
        };
        eprint!("[Maszyna 6809: {ram_kb} KB RAM, {mhz} MHz, {sound}; Ctrl+] = wyjście]\r\n");
    }

    let net_port = o.get(&["--net-port"])?.map(parse_num).transpose()?.unwrap_or(DEFAULT_PORT as u32);
    let net_port = u16::try_from(net_port).map_err(|_| "--net-port: 1-65535")?;
    let bcast: std::net::Ipv4Addr = match o.get(&["--net-bcast"])? {
        Some(a) => a.parse().map_err(|_| format!("--net-bcast: niepoprawny adres '{a}'"))?,
        None => std::net::Ipv4Addr::BROADCAST,
    };
    let mut udp = match UdpLink::open(net_port, bcast) {
        Ok(u) => Some(u),
        Err(e) => {
            eprint!("uwaga: sieć niedostępna (port UDP {net_port}: {e})\r\n");
            None
        }
    };
    let mut aux_link = o.get(&["--aux"])?.map(maszyna_host::aux::open).transpose()?;
    let mut m = Machine::new(&mut ram, &rom_data, term, lib, clock_hz);
    if let Some(l) = aux_link.as_mut() {
        m.sys.aux.attach(l.as_mut());
    }
    // zegar czasu rzeczywistego: czas UTC z komputera
    if let Ok(d) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        m.sys.timer.set_unix_time(d.as_secs());
    }
    if let Some(u) = udp.as_mut() {
        m.sys.net.attach(u, UdpLink::random_id());
    }
    let nv_path = match o.get(&["--nvram"])? {
        Some(p) => PathBuf::from(p),
        None => library_dir(&o)?.join("maszyna.nvram"),
    };
    let (nv_file, warn) = NvramFile::load(&nv_path, &mut m.sys.nvram);
    if let Some(w) = warn {
        eprint!("uwaga: {w}\r\n");
    }
    if let Some(n) = o.get(&["--station"])? {
        let n = parse_num(n)?;
        if n > 254 {
            return Err("--station: 1-254 (0 = sieć wyłączona)".into());
        }
        m.sys.nvram.set_station(n as u8);
    }
    if let Some(name) = o.get(&["--net"])? {
        if name.is_empty() || name.len() > 16 || !name.bytes().all(|c| c.is_ascii_graphic()) {
            return Err("--net: 1-16 znaków ASCII bez spacji".into());
        }
        m.sys.nvram.set_net_name(name.as_bytes());
    }
    nv_file.sync(&mut m.sys.nvram).map_err(|e| format!("{}: {e}", nv_path.display()))?;
    if interactive {
        eprint!("[{}: {}]\r\n", nv_path.display(), describe(&m.sys.nvram));
    }
    if player.is_some() || wav.is_some() {
        m.sys.sound.set_sample_rate(SAMPLE_RATE);
        m.sys.nes.apu.set_sample_rate(SAMPLE_RATE);
    }
    // gra NES: czas płynie według zegara NES (1 789 773 Hz) karty
    let mut nes_clock: Option<(Instant, u64)> = None;
    let trace = o.flag("--trace");
    // porcja 10 ms czasu emulowanego
    let slice = (clock_hz / 100) as u64;
    // punkt odniesienia tempa 6809: (chwila, cykle); przestawiany, gdy gra NES biegnie
    // bez ograniczenia, żeby po wyłączeniu karty nie odsypiać nadwyżki cykli
    let mut pace = (Instant::now(), 0u64);
    let mut nes_frame = 0u64;
    let mut last_activity = Instant::now();

    let result = loop {
        if let Some(w) = window.as_mut() {
            m.sys.keys = w.keys();
            let p = w.pad();
            if p != m.sys.nes.pads[0] {
                m.sys.nes.pads_next = Some([p, 0]);
            }
        }
        // przerwanie (Ctrl+B) nie w czasie gry NES: ROM wyłączony, kod gry nie używa
        // przerwań 6809, więc NMI skoczyłoby pod przypadkowy wektor w RAM
        if brk.swap(false, std::sync::atomic::Ordering::SeqCst) && !m.sys.nes.enabled {
            m.cpu.nmi();
        }
        let r = if trace { run_traced(&mut m, slice) } else { m.run(slice) };
        if let Err(e) = nv_file.sync(&mut m.sys.nvram) {
            eprint!("uwaga: {}: {e}\r\n", nv_path.display());
        }
        if m.sys.terminal.host.flush() {
            last_activity = Instant::now();
        }
        // przy włączonej karcie NES dźwięk daje APU (czas NES); próbki AY są wtedy pomijane,
        // bo 6809 może pracować szybciej niż w czasie rzeczywistym
        let nes_sound = m.sys.nes.enabled;
        loop {
            let n = m.sys.sound.read_samples(&mut samples);
            if n == 0 {
                break;
            }
            if nes_sound {
                continue;
            }
            if let Some(p) = player.as_mut() {
                p.play(&samples[..n]);
            }
            if let Some(w) = wav.as_mut() {
                w.write(&samples[..n]).map_err(|e| e.to_string())?;
            }
        }
        loop {
            let n = m.sys.nes.apu.read_samples(&mut samples);
            if n == 0 {
                break;
            }
            if let Some(p) = player.as_mut() {
                p.play(&samples[..n]);
            }
            if let Some(w) = wav.as_mut() {
                w.write(&samples[..n]).map_err(|e| e.to_string())?;
            }
        }
        match r {
            StopReason::Budget => {}
            other => break other,
        }
        if let Some(w) = window.as_mut() {
            // obraz NES: każda gotowa klatka (60,1 Hz); inaczej co 20 ms
            let frame_ready = m.sys.nes.enabled && m.sys.nes.ppu.frames_done != nes_frame;
            if frame_ready || (!m.sys.nes.enabled && last_frame.elapsed() >= Duration::from_millis(20)) {
                nes_frame = m.sys.nes.ppu.frames_done;
                w.update(&m.sys);
                last_frame = Instant::now();
            }
            if !w.is_open() {
                break StopReason::Exit(0);
            }
        }
        if quit.load(std::sync::atomic::Ordering::SeqCst) {
            break StopReason::Exit(0);
        }
        // wejście z potoku wyczerpane i brak wyjścia od 1 s – koniec
        if m.sys.terminal.host.eof && last_activity.elapsed() > Duration::from_secs(1) {
            break StopReason::Exit(0);
        }
        let nes_on = m.sys.nes.enabled;
        if nes_on {
            let c = m.sys.nes.cycles;
            let (t0, c0) = match nes_clock {
                Some((t0, c0)) if c >= c0 => (t0, c0),
                _ => *nes_clock.insert((Instant::now(), c)),
            };
            let due = t0 + Duration::from_secs_f64((c - c0) as f64 / 1_789_773.0);
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
        }
        // bez --mhz gra NES dostaje tyle cykli 6809, ile potrzebuje
        if nes_on && !mhz_explicit {
            pace = (Instant::now(), m.cpu.cycles);
        } else if mhz > 0.0 {
            let due = pace.0 + Duration::from_secs_f64(m.cpu.cycles.saturating_sub(pace.1) as f64 / clock_hz as f64);
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
        }
    };
    let regs = m.cpu.r;
    if let Some(p) = &png_out {
        let mut frame = Vec::new();
        let (w, h) = render_frame(&m.sys, &mut frame);
        save_png(p, &frame, w, h).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    drop(window);
    drop(player);
    if let Some(w) = wav {
        w.finish().map_err(|e| e.to_string())?;
    }
    drop(m); // przywraca tryb konsoli
    match result {
        StopReason::Exit(code) => {
            if interactive {
                eprintln!("\n[Maszyna zatrzymana, kod {code}]");
            }
            Ok(code)
        }
        StopReason::IllegalOpcode { pc, opcode } => {
            eprintln!("\n[Nieprawidłowy kod operacji ${opcode:02X} pod adresem ${pc:04X}]");
            eprintln!("{}", fmt_regs(&regs));
            Ok(2)
        }
        StopReason::Budget => unreachable!(),
    }
}

fn fmt_regs(r: &maszyna_core::Registers) -> String {
    format!(
        "PC={:04X} A={:02X} B={:02X} X={:04X} Y={:04X} U={:04X} S={:04X} DP={:02X} CC={:02X}",
        r.pc, r.a, r.b, r.x, r.y, r.u, r.s, r.dp, r.cc
    )
}

fn run_traced<T: maszyna_core::Terminal, D: Storage>(m: &mut Machine<T, D>, cycles: u64) -> StopReason {
    use maszyna_core::Bus;
    let target = m.cpu.cycles + cycles;
    while m.cpu.cycles < target {
        let pc = m.cpu.r.pc;
        // odczyt portów karty NES przesuwa czas gry – tych bajtów nie czytamy
        let card = m.sys.nes.enabled;
        let bytes: Vec<String> = (0..4)
            .map(|i| pc.wrapping_add(i))
            .map(|a| if card && a >= 0xFE00 { "--".into() } else { format!("{:02X}", m.sys.read(a)) })
            .collect();
        eprint!("{}  [{}]\r\n", fmt_regs(&m.cpu.r), bytes.join(" "));
        let r = m.run(1);
        if r != StopReason::Budget {
            return r;
        }
    }
    StopReason::Budget
}

fn library_dir(o: &Opts) -> Result<PathBuf, String> {
    Ok(match o.get(&["--lib"])? {
        Some(d) => PathBuf::from(d),
        None => std::env::var_os("MASZYNA_DYSKI").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("dyski")),
    })
}

fn open_library(o: &Opts) -> Result<DiskLibrary, String> {
    let dir = library_dir(o)?;
    DiskLibrary::open(&dir).map_err(|e| format!("biblioteka dysków {}: {e}", dir.display()))
}

/// Podłącza dysk z biblioteki (po nazwie) albo plik (po ścieżce).
fn mount_any(lib: &mut DiskLibrary, drive: u8, what: &str) -> Result<(), String> {
    let path = Path::new(what);
    let r = if path.is_file() {
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("DYSK");
        lib.mount_path(drive, path, name)
    } else {
        lib.mount(drive, what)
    };
    r.map_err(|e| format!("napęd {drive} ({what}): {}", error_text(e)))
}

/// Program startowy z pliku .asm lub .bin: (kod, adres ładowania, adres startu).
fn boot_program(o: &Opts, p: &Path) -> Result<(Vec<u8>, u16, u16), String> {
    let (prog, mut load, mut exec) = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("asm")) {
        let a = assemble(p)?;
        let (lo, hi) = a.range().ok_or("program nie zawiera kodu")?;
        (a.image(lo, hi, 0), lo, a.entry.unwrap_or(lo))
    } else {
        let d = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
        (d, 0x1000, 0x1000)
    };
    if let Some(l) = o.get(&["--load"])? {
        load = parse_num(l)? as u16;
        exec = load;
    }
    if let Some(e) = o.get(&["--exec"])? {
        exec = parse_num(e)? as u16;
    }
    Ok((prog, load, exec))
}

fn assemble(path: &Path) -> Result<maszyna_asm::Assembly, String> {
    maszyna_asm::assemble_file(path).map_err(|errs| {
        let mut s = String::new();
        for e in &errs {
            s.push_str(&format!("\n  {e}"));
        }
        format!("asemblacja nie powiodła się:{s}")
    })
}

fn cmd_asm(args: &[String]) -> Result<u8, String> {
    let o = Opts::parse(args, &[]);
    o.check(&["-o", "-l"])?;
    let input = PathBuf::from(o.free.first().ok_or("brak pliku wejściowego")?);
    let asm = assemble(&input)?;
    let (lo, hi) = asm.range().ok_or("program nie zawiera kodu")?;
    let out = o.get(&["-o"])?.map(PathBuf::from).unwrap_or_else(|| input.with_extension("bin"));
    std::fs::write(&out, asm.image(lo, hi, 0xFF)).map_err(|e| e.to_string())?;
    if let Some(l) = o.get(&["-l"])? {
        std::fs::write(l, &asm.listing).map_err(|e| e.to_string())?;
    }
    println!(
        "{}: ${lo:04X}-${hi:04X} ({} B), start ${:04X}",
        out.display(),
        hi as usize - lo as usize + 1,
        asm.entry.unwrap_or(lo)
    );
    Ok(0)
}

fn pascal(path: &Path) -> Result<maszyna_pascal::Output, String> {
    maszyna_pascal::compile_file(path).map_err(|e| e.to_string())
}

fn cmd_pascal(args: &[String]) -> Result<u8, String> {
    let o = Opts::parse(args, &[]);
    o.check(&["-o", "-l"])?;
    let input = PathBuf::from(o.free.first().ok_or("brak pliku wejściowego (.pas)")?);
    let out = pascal(&input)?;
    if let Some(l) = o.get(&["-l"])? {
        std::fs::write(l, &out.asm).map_err(|e| e.to_string())?;
    }
    let path = o.get(&["-o"])?.map(PathBuf::from).unwrap_or_else(|| input.with_extension("com"));
    std::fs::write(&path, &out.com).map_err(|e| e.to_string())?;
    println!(
        "{}: {} B (${:04X}-${:04X}), zmienne do ${:04X}",
        path.display(),
        out.com.len(),
        0x1000,
        0x1000 + out.com.len() - 1,
        out.heap_start
    );
    Ok(0)
}

fn cmd_mkdisk(args: &[String]) -> Result<u8, String> {
    let o = Opts::parse(args, &["--force"]);
    o.check(&["--size", "--label", "--boot", "--load", "--exec", "--force"])?;
    let out = PathBuf::from(o.free.first().ok_or("brak nazwy pliku obrazu")?);
    if out.exists() && !o.flag("--force") {
        return Err(format!("{} już istnieje (użyj --force, aby nadpisać)", out.display()));
    }
    let size_kb = o.get(&["--size"])?.map(parse_num).transpose()?.unwrap_or(1024);
    let sectors = size_kb * 1024 / SECTOR_SIZE as u32;
    let img = match o.get(&["--boot"])? {
        None => vec![0u8; sectors as usize * SECTOR_SIZE],
        Some(p) => {
            let (prog, load, exec) = boot_program(&o, Path::new(p))?;
            let img = boot_image(&prog, load, exec, sectors)?;
            println!("program: {} B, ładowany od ${load:04X}, start ${exec:04X}", prog.len());
            img
        }
    };
    std::fs::write(&out, img).map_err(|e| e.to_string())?;
    if let Some(l) = o.get(&["--label"])? {
        store_label(&out, l).map_err(|e| e.to_string())?;
    }
    println!("{}: {size_kb} KB ({sectors} sektorów)", out.display());
    Ok(0)
}

fn cmd_disk(args: &[String]) -> Result<u8, String> {
    let o = Opts::parse(args, &[]);
    o.check(&["--lib", "--size", "--label", "--boot", "--load", "--exec"])?;
    let mut lib = open_library(&o)?;
    let err = |e| error_text(e).to_string();
    let arg = |i: usize, what: &str| o.free.get(i).map(String::as_str).ok_or(format!("brak argumentu: {what}"));
    match arg(0, "list|create|delete|label")? {
        "list" | "ls" => {
            let entries = lib.entries();
            println!("Biblioteka: {}", lib.dir().display());
            if entries.is_empty() {
                println!("(brak dysków)");
            }
            for e in entries {
                println!("{:<15} {:>6} KB  {}", e.name, e.sectors / 2, e.label);
            }
        }
        "create" | "new" => {
            let name = arg(1, "NAZWA")?;
            let size_kb = o.get(&["--size"])?.map(parse_num).transpose()?.unwrap_or(1024);
            if size_kb == 0 || size_kb > MAX_DISK_KB {
                return Err(format!("rozmiar: 1-{MAX_DISK_KB} KB"));
            }
            let label = o.get(&["--label"])?.unwrap_or("");
            let e = lib.create(name, size_kb, "").map_err(err)?;
            if let Some(p) = o.get(&["--boot"])? {
                let (prog, load, exec) = boot_program(&o, Path::new(p))?;
                let img = boot_image(&prog, load, exec, e.sectors).inspect_err(|_| {
                    let _ = lib.delete(&e.name);
                })?;
                std::fs::write(&e.path, img).map_err(|e| e.to_string())?;
                println!("program startowy: {} B, ładowany od ${load:04X}, start ${exec:04X}", prog.len());
            }
            if !label.is_empty() {
                store_label(&e.path, label).map_err(|e| e.to_string())?;
            }
            println!("utworzono {} ({size_kb} KB): {}", e.name, e.path.display());
        }
        "delete" | "rm" => {
            let name = arg(1, "NAZWA")?;
            lib.delete(name).map_err(err)?;
            println!("usunięto {}", normalize_name(name).map_err(err)?);
        }
        "label" => {
            let name = arg(1, "NAZWA")?;
            let text = o.free[2..].join(" ");
            lib.set_label(name, &text).map_err(err)?;
        }
        other => return Err(format!("nieznane polecenie disk {other}")),
    }
    Ok(0)
}

/// Obraz dysku dla `maszyna fs`: ścieżka do pliku albo nazwa z biblioteki.
fn fs_disk_path(o: &Opts, what: &str, create_kb: Option<u32>) -> Result<PathBuf, String> {
    let p = Path::new(what);
    if p.is_file() {
        return Ok(p.to_path_buf());
    }
    let mut lib = open_library(o)?;
    match (lib.find(what), create_kb) {
        (Ok(e), _) => Ok(e.path),
        (Err(_), Some(kb)) => {
            if kb == 0 || kb > MAX_DISK_KB {
                return Err(format!("rozmiar: 1-{MAX_DISK_KB} KB"));
            }
            let e = lib.create(what, kb, "").map_err(|e| format!("{what}: {}", error_text(e)))?;
            println!("utworzono dysk {} ({kb} KB): {}", e.name, e.path.display());
            Ok(e.path)
        }
        (Err(e), None) => Err(format!("{what}: {}", error_text(e))),
    }
}

fn cmd_fs(args: &[String]) -> Result<u8, String> {
    use maszyna_host::psm::{self, PsmFs};
    let o = Opts::parse(args, &[]);
    o.check(&["--lib", "--size", "--label", "--as", "-o"])?;
    let arg = |i: usize, what: &str| o.free.get(i).map(String::as_str).ok_or(format!("brak argumentu: {what}"));
    let cmd = arg(0, "format|sys|ls|put|get|rm")?;
    let disk = arg(1, "DYSK")?;
    let create = if cmd == "format" { Some(o.get(&["--size"])?.map(parse_num).transpose()?.unwrap_or(1024)) } else { None };
    let path = fs_disk_path(&o, disk, create)?;
    let mut img = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let save = |img: &[u8]| std::fs::write(&path, img).map_err(|e| format!("{}: {e}", path.display()));
    match cmd {
        "format" => {
            psm::format(&mut img, o.get(&["--label"])?)?;
            save(&img)?;
            let fs = PsmFs::open(&mut img)?;
            println!("{}: PS/M, {} KB wolne, system {} B", path.display(), fs.free_kb(), psm::PSM_SYSTEM.len());
        }
        "sys" => {
            PsmFs::open(&mut img)?;
            psm::install_system(&mut img)?;
            save(&img)?;
            println!("{}: system PS/M odświeżony ({} B)", path.display(), psm::PSM_SYSTEM.len());
        }
        "ls" | "dir" => {
            let fs = PsmFs::open(&mut img)?;
            let files = fs.list();
            println!("{} ({})", path.display(), fs.label());
            for f in &files {
                let attr = format!("{}{}", if f.read_only { " [R/O]" } else { "" }, if f.system { " [SYS]" } else { "" });
                println!("{:<12} {:>8} B{attr}", f.name, f.records * psm::RECORD);
            }
            println!("plików: {}, wolne: {} KB", files.len(), fs.free_kb());
        }
        "put" => {
            let files = &o.free[2..];
            if files.is_empty() {
                return Err("brak plików do skopiowania".into());
            }
            let rename = o.get(&["--as"])?;
            if rename.is_some() && files.len() > 1 {
                return Err("--as tylko przy jednym pliku".into());
            }
            let mut fs = PsmFs::open(&mut img)?;
            for f in files {
                let p = Path::new(f);
                let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("PLIK");
                let (data, name) = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("asm")) {
                    let a = assemble(p)?;
                    let (lo, hi) = a.range().ok_or("program nie zawiera kodu")?;
                    if lo != 0x1000 {
                        return Err(format!("{f}: program .COM musi zaczynać się od $1000 (ORG $1000), a zaczyna się od ${lo:04X}"));
                    }
                    (a.image(lo, hi, 0), format!("{stem}.COM"))
                } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pas")) {
                    (pascal(p)?.com, format!("{stem}.COM"))
                } else {
                    let d = std::fs::read(p).map_err(|e| format!("{f}: {e}"))?;
                    (d, p.file_name().and_then(|s| s.to_str()).unwrap_or("PLIK").to_string())
                };
                let name = rename.map(str::to_string).unwrap_or(name);
                fs.write(&name, &data).map_err(|e| format!("{f}: {e}"))?;
                println!("{f} -> {} ({} B)", name.to_ascii_uppercase(), data.len());
            }
            save(&img)?;
        }
        "get" => {
            let name = arg(2, "NAZWA.TYP")?;
            let fs = PsmFs::open(&mut img)?;
            let data = psm::trim_text(fs.read(name)?);
            let out = o.get(&["-o"])?.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(name.to_ascii_lowercase()));
            std::fs::write(&out, &data).map_err(|e| format!("{}: {e}", out.display()))?;
            println!("{} -> {} ({} B)", name.to_ascii_uppercase(), out.display(), data.len());
        }
        "rm" | "era" => {
            let name = arg(2, "NAZWA.TYP")?;
            PsmFs::open(&mut img)?.delete(name)?;
            save(&img)?;
            println!("usunięto {}", name.to_ascii_uppercase());
        }
        other => return Err(format!("nieznane polecenie fs {other}")),
    }
    Ok(0)
}

fn cmd_nes(args: &[String]) -> Result<u8, String> {
    use maszyna_nes::compare::{compare, run_machine, run_reference, Input};
    use maszyna_nes::ines::Rom;
    use maszyna_nes::translate::{translate, Options};
    let o = Opts::parse(args, &[]);
    o.check(&["-o", "--name", "--label", "--lib", "--trace", "--input", "--listing", "--frames", "--png", "--scale"])?;
    let sub = o.free.first().map(String::as_str).ok_or("brak polecenia: translate, compare lub side")?;
    let path = o.free.get(1).ok_or("brak pliku .nes")?;
    let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let rom = Rom::parse(&data)?;
    let input = match o.get(&["--input"])? {
        None => Input::default(),
        Some(s) => {
            let text = match s.strip_prefix('@') {
                Some(f) => std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?,
                None => s.to_string(),
            };
            Input::parse(&text)?
        }
    };
    let opts = match o.get(&["--trace"])? {
        Some(n) => {
            let n = parse_num(n)? as usize;
            let h = maszyna_nes::refnes::trace_hints(&rom, n, &input);
            println!(
                "ślad wzorcowy: {n} klatek, {} rozkazów, {} celów skoków dynamicznych, {} dostępów pośrednich do urządzeń",
                h.executed.len(),
                h.entries.len(),
                h.io_sites.len()
            );
            h
        }
        None => Options::default(),
    };
    let t = Instant::now();
    let out = translate(&rom, &opts)?;
    let st = &out.stats;
    println!(
        "przetłumaczono w {:.0?}: {} bloków, {} rozkazów 6502 -> {} B kodu 6809 (+ biblioteka {} B), {} okien czasu, {} pętli czekania, banków kodu: {}, dalekich skoków: {}",
        t.elapsed(),
        st.leaders,
        st.gen.insns,
        st.code_bytes,
        st.runtime_bytes,
        st.windows,
        st.idle_loops,
        st.banks,
        st.far_jumps
    );
    match sub {
        "translate" => {
            if let Some(l) = o.get(&["--listing"])? {
                std::fs::write(l, &out.source).map_err(|e| format!("{l}: {e}"))?;
            }
            let label = o.get(&["--label"])?.map(str::to_string).unwrap_or_else(|| {
                let stem = Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("NES");
                format!("NES: {stem}")
            });
            if let Some(name) = o.get(&["--name"])? {
                let mut lib = open_library(&o)?;
                let _ = lib.delete(name);
                let kb = (out.disk.len() as u32).div_ceil(1024).max(1024).next_multiple_of(2);
                let e = lib.create(name, kb, "").map_err(|e| error_text(e).to_string())?;
                let mut img = out.disk.clone();
                img.resize(e.sectors as usize * SECTOR_SIZE, 0);
                std::fs::write(&e.path, img).map_err(|e| e.to_string())?;
                store_label(&e.path, &label).map_err(|e| e.to_string())?;
                println!("dysk {} w bibliotece: {}", e.name, e.path.display());
                println!("uruchomienie: maszyna run --disk {} --video   (w monitorze: B)", e.name);
            } else {
                let p = o.get(&["-o"])?.map(PathBuf::from).unwrap_or_else(|| Path::new(path).with_extension("img"));
                std::fs::write(&p, &out.disk).map_err(|e| format!("{}: {e}", p.display()))?;
                store_label(&p, &label).map_err(|e| e.to_string())?;
                println!("dysk startowy: {} ({} KB)", p.display(), out.disk.len() / 1024);
            }
            Ok(0)
        }
        "compare" => {
            let frames = o.get(&["--frames"])?.map(parse_num).transpose()?.unwrap_or(1800) as usize;
            let t = Instant::now();
            let r = run_reference(&rom, frames, &input, SAMPLE_RATE);
            println!("wzorzec NES: {} klatek w {:.1?}", r.frames.len(), t.elapsed());
            let t = Instant::now();
            let m = run_machine(&out.disk, MONITOR_ROM, frames, &input, SAMPLE_RATE, 1 << 40);
            println!("Maszyna 6809: {} klatek w {:.1?}", m.frames.len(), t.elapsed());
            if let Some(e) = &m.error {
                println!("  błąd: {e}");
            }
            let secs = m.nes_cycles as f64 / 1_789_773.0;
            println!(
                "  {} cykli 6809 na {:.1} s gry NES = średnio {:.2} MHz; interpreter: {} rozkazów; tryb dokładny: {} razy",
                m.cpu6809_cycles,
                secs,
                m.cpu6809_cycles as f64 / secs.max(1e-9) / 1e6,
                m.interpreted,
                m.card.map_or(0, |c| c.precise)
            );
            let rep = compare(&r, &m);
            print!("{}", rep.text);
            if let Some(dir) = o.get(&["--png"])? {
                let dir = PathBuf::from(dir);
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let n = r.frames.len().min(m.frames.len());
                for k in (0..n).filter(|&k| r.frames[k] != m.frames[k]).take(10).chain(std::iter::once(n.saturating_sub(1))) {
                    for (tag, f) in [("wzorzec", &r.frames[k]), ("maszyna", &m.frames[k])] {
                        let mut buf = vec![0u32; 256 * 240];
                        for y in 0..240 {
                            for x in 0..256 {
                                buf[y * 256 + x] = maszyna_core::devices::nes::palette::rgb(f.pixels[y * 256 + x], f.emphasis[y]);
                            }
                        }
                        let p = dir.join(format!("{tag}_{k:05}.png"));
                        save_png(&p, &buf, 256, 240).map_err(|e| e.to_string())?;
                    }
                }
                println!("klatki zapisane w {}", dir.display());
            }
            if rep.identical() && m.error.is_none() {
                println!("WYNIK: przebiegi identyczne");
                Ok(0)
            } else {
                println!("WYNIK: przebiegi różne");
                Ok(3)
            }
        }
        "side" => {
            let scale = o.get(&["--scale"])?.map(parse_num).transpose()?.unwrap_or(2) as usize;
            let frames = o.get(&["--frames"])?.map(parse_num).transpose()?.unwrap_or(0) as u64;
            let png = o.get(&["--png"])?.map(PathBuf::from);
            maszyna_host::nesview::side_by_side(&rom, out.disk, MONITOR_ROM, scale, frames, png.as_deref(), &input)
        }
        other => Err(format!("nieznane polecenie nes {other}")),
    }
}
