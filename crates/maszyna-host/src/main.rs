//! `maszyna` – uruchamianie Maszyny 6809 i narzędzia (assembler, tworzenie dysku).

use maszyna_core::devices::BlockDevice;
use maszyna_core::{Machine, NullDisk, StopReason, SECTOR_SIZE};
use maszyna_host::disk::{boot_image, FileDisk};
use maszyna_host::term::ConsoleTerminal;
use maszyna_host::{DEFAULT_CLOCK_HZ, MONITOR_ROM};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const USAGE: &str = "\
Maszyna 6809 – wirtualny komputer 8-bitowy

UŻYCIE:
  maszyna run [opcje]              uruchom Maszynę (monitor w ROM)
      --disk PLIK                  obraz dysku (sektory 512 B)
      --ram KB                     rozmiar RAM, wielokrotność 16 (domyślnie 512)
      --mhz N                      taktowanie, 0 = bez ograniczeń (domyślnie 2)
      --rom PLIK                   własny ROM (do 4 KB, mapowany na koniec $FFFF)
      --trace                      ślad wykonania na stderr
  maszyna asm WE.asm [-o WY.bin] [-l LISTING]
                                   asembluj (wynik: obraz od najniższego adresu)
  maszyna mkdisk PLIK.img [--size KB] [--boot PROGRAM.asm|.bin [--load ADR] [--exec ADR]] [--force]
                                   utwórz obraz dysku (opcjonalnie startowy)

W trakcie pracy Ctrl+] kończy emulator. Polecenie H w monitorze wyświetla pomoc.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = match args.first().map(String::as_str) {
        Some("run") => cmd_run(&args[1..]),
        Some("asm") => cmd_asm(&args[1..]),
        Some("mkdisk") => cmd_mkdisk(&args[1..]),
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
    let o = Opts::parse(args, &["--trace"]);
    o.check(&["--disk", "--ram", "--mhz", "--rom", "--trace"])?;
    let ram_kb = o.get(&["--ram"])?.map(parse_num).transpose()?.unwrap_or(512);
    if ram_kb < 64 || ram_kb % 16 != 0 || ram_kb > 4096 {
        return Err("--ram: od 64 do 4096 KB, wielokrotność 16".into());
    }
    let mhz: f64 = o.get(&["--mhz"])?.map(|s| s.parse().map_err(|_| "--mhz: liczba")).transpose()?.unwrap_or(2.0);
    let clock_hz = if mhz > 0.0 { (mhz * 1e6) as u32 } else { DEFAULT_CLOCK_HZ };

    let rom_data: Vec<u8> = match o.get(&["--rom"])? {
        Some(p) => {
            let d = std::fs::read(p).map_err(|e| format!("{p}: {e}"))?;
            if d.len() > 4096 {
                return Err("ROM większy niż 4 KB".into());
            }
            // wyrównanie do końca przestrzeni adresowej
            let mut full = vec![0xFF; 4096 - d.len()];
            full.extend_from_slice(&d);
            full
        }
        None => MONITOR_ROM.to_vec(),
    };

    let mut ram = vec![0u8; ram_kb as usize * 1024];
    let disk: Box<dyn BlockDevice> = match o.get(&["--disk"])? {
        Some(p) => {
            let d = FileDisk::open(Path::new(p)).map_err(|e| format!("{p}: {e}"))?;
            if d.is_read_only() {
                eprintln!("uwaga: obraz {p} otwarty tylko do odczytu");
            }
            Box::new(d)
        }
        None => Box::new(NullDisk),
    };
    let term = ConsoleTerminal::new();
    let quit = term.quit.clone();
    let interactive = term.is_interactive();
    if interactive {
        eprint!("[Maszyna 6809: {ram_kb} KB RAM, {mhz} MHz; Ctrl+] = wyjście]\r\n");
    }

    let mut m = Machine::new(&mut ram, &rom_data, term, DynDisk(disk), clock_hz);
    let trace = o.flag("--trace");
    // porcja 10 ms czasu emulowanego
    let slice = (clock_hz / 100) as u64;
    let start = Instant::now();
    let mut last_activity = Instant::now();

    let result = loop {
        let r = if trace { run_traced(&mut m, slice) } else { m.run(slice) };
        if m.sys.terminal.host.flush() {
            last_activity = Instant::now();
        }
        match r {
            StopReason::Budget => {}
            other => break other,
        }
        if quit.load(std::sync::atomic::Ordering::SeqCst) {
            break StopReason::Exit(0);
        }
        // wejście z potoku wyczerpane i brak wyjścia od 1 s – koniec
        if m.sys.terminal.host.eof && last_activity.elapsed() > Duration::from_secs(1) {
            break StopReason::Exit(0);
        }
        if mhz > 0.0 {
            let due = start + Duration::from_secs_f64(m.cpu.cycles as f64 / clock_hz as f64);
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
        }
    };
    let regs = m.cpu.r;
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

fn run_traced<T: maszyna_core::Terminal, D: BlockDevice>(m: &mut Machine<T, D>, cycles: u64) -> StopReason {
    use maszyna_core::Bus;
    let target = m.cpu.cycles + cycles;
    while m.cpu.cycles < target {
        let pc = m.cpu.r.pc;
        let bytes: Vec<String> = (0..4).map(|i| format!("{:02X}", m.sys.read(pc.wrapping_add(i)))).collect();
        eprint!("{}  [{}]\r\n", fmt_regs(&m.cpu.r), bytes.join(" "));
        let r = m.run(1);
        if r != StopReason::Budget {
            return r;
        }
    }
    StopReason::Budget
}

/// Opakowanie pozwalające użyć `Box<dyn BlockDevice>` jako parametru generycznego.
struct DynDisk(Box<dyn BlockDevice>);
impl BlockDevice for DynDisk {
    fn sectors(&self) -> u32 {
        self.0.sectors()
    }
    fn read_sector(&mut self, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool {
        self.0.read_sector(lba, buf)
    }
    fn write_sector(&mut self, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool {
        self.0.write_sector(lba, buf)
    }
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

fn cmd_mkdisk(args: &[String]) -> Result<u8, String> {
    let o = Opts::parse(args, &["--force"]);
    o.check(&["--size", "--boot", "--load", "--exec", "--force"])?;
    let out = PathBuf::from(o.free.first().ok_or("brak nazwy pliku obrazu")?);
    if out.exists() && !o.flag("--force") {
        return Err(format!("{} już istnieje (użyj --force, aby nadpisać)", out.display()));
    }
    let size_kb = o.get(&["--size"])?.map(parse_num).transpose()?.unwrap_or(1024);
    let sectors = size_kb * 1024 / SECTOR_SIZE as u32;
    let img = match o.get(&["--boot"])? {
        None => vec![0u8; sectors as usize * SECTOR_SIZE],
        Some(p) => {
            let p = Path::new(p);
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
            let img = boot_image(&prog, load, exec, sectors)?;
            println!("program: {} B, ładowany od ${load:04X}, start ${exec:04X}", prog.len());
            img
        }
    };
    std::fs::write(&out, img).map_err(|e| e.to_string())?;
    println!("{}: {size_kb} KB ({sectors} sektorów)", out.display());
    Ok(0)
}
