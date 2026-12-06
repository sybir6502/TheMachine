//! nes2m – tłumaczy gry NES (procesor 6502, mapper 0) na kod 6809 i zapisuje je jako
//! dyski startowe Maszyny; porównuje przetłumaczoną grę z wzorcowym emulatorem NES.
//! Gry uruchamia emulator Maszyny: `maszyna run --disk NAZWA --video` (w monitorze B).

mod nesview;

use maszyna_core::SECTOR_SIZE;
use maszyna_host::audio::SAMPLE_RATE;
use maszyna_host::disk::{error_text, store_label, DiskLibrary};
use maszyna_host::video::save_png;
use maszyna_host::MONITOR_ROM;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "nes2m – gry NES (mapper 0) na Maszynę 6809

  nes2m [translate] GRA.nes [-o PLIK.img | --name NAZWA] [--label TEKST] [--listing PLIK.asm] [--lib KATALOG]
                                   przetłumacz grę NES (mapper 0) na kod 6809: dysk startowy
                                   (polecenie B w monitorze uruchamia grę; obraz w oknie --video;
                                   pad: strzałki, X = A, Z = B, Enter = Start, Shift/Tab = Select)
  nes2m compare GRA.nes [--frames N] [--input SKRYPT|@PLIK] [--png KATALOG]
                                   uruchom grę w emulatorze wzorcowym NES i przetłumaczoną na Maszynie,
                                   porównaj każdą klatkę, stan przy każdym NMI i dostępy do urządzeń
  nes2m side GRA.nes [--scale N] [--frames N] [--png PLIK]
                                   okno: wzorzec NES i Maszyna obok siebie, ten sam pad, porównanie na żywo
                                   (--frames: koniec po N klatkach, --png: zapisz ostatni widok)
      --trace N [--input ...]      (translate/compare/side) przed tłumaczeniem przejdź N klatek
                                   w emulatorze wzorcowym i dołącz znalezione punkty wejścia
      skrypt wejścia: klatka:przyciski szesnastkowo, np. 200:08,210:00 (b0 A, b1 B, b2 Select,
                                   b3 Start, b4 góra, b5 dół, b6 lewo, b7 prawo)

Dysk z grą: z --name trafia do biblioteki dysków (--lib KATALOG, domyślnie $MASZYNA_DYSKI
lub ./dyski), bez niej do pliku GRA.img (albo -o). Uruchomienie gry:
  maszyna run --disk NAZWA|PLIK.img --video      (w monitorze: B)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match run(&args) {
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

fn open_library(o: &Opts) -> Result<DiskLibrary, String> {
    let dir = match o.get(&["--lib"])? {
        Some(d) => PathBuf::from(d),
        None => std::env::var_os("MASZYNA_DYSKI").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("dyski")),
    };
    DiskLibrary::open(&dir).map_err(|e| format!("biblioteka dysków {}: {e}", dir.display()))
}

fn run(args: &[String]) -> Result<u8, String> {
    use maszyna_nes::compare::{compare, run_machine, run_reference, Input};
    use maszyna_nes::ines::Rom;
    use maszyna_nes::translate::{translate, Options};
    let o = Opts::parse(args, &[]);
    o.check(&["-o", "--name", "--label", "--lib", "--trace", "--input", "--listing", "--frames", "--png", "--scale"])?;
    // nes2m GRA.nes = nes2m translate GRA.nes
    let (sub, path) = match o.free.as_slice() {
        [p] => ("translate", p),
        [s, p, ..] => (s.as_str(), p),
        [] => return Err("brak pliku .nes".into()),
    };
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
            nesview::side_by_side(&rom, out.disk, MONITOR_ROM, scale, frames, png.as_deref(), &input)
        }
        other => Err(format!("nieznane polecenie {other} (translate, compare, side)")),
    }
}
