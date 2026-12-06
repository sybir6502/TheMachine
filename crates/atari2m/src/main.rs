//! atari2m – kartridże Atari 800 dla Maszyny 6809. Wzorcowy emulator
//! Atari (ta sama karta Atari, którą ma Maszyna), asembler 6502 i tłumacz 6502 -> 6809.

mod side;

use maszyna_atari::asm6502::assemble;
use maszyna_atari::cart::Cart;
use maszyna_atari::compare::{controls, Input};
use maszyna_atari::Software;
use maszyna_core::devices::atari::{HEIGHT, WIDTH};
use maszyna_host::audio::{Player, SAMPLE_RATE};
use maszyna_host::video::save_png;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const USAGE: &str = r#"atari2m – kartridże Atari 800 dla Maszyny 6809

  GRA: kartridż .rom (8 albo 16 KB) lub .car (zwykły, XEGS, XEGS z wyłączaniem,
  MegaCart – do 1 MB), program .xex (tylko z AltirraOS); „basic” = wbudowany
  Altirra BASIC; pominięta (play, compare, side) = sam system bez kartridża.
  --os altirra|maszyna|PLIK.rom: system operacyjny (domyślnie AltirraOS 3.11;
  „maszyna” = mały system z tego repozytorium; PLIK = własny obraz 10 KB od $D800)

  atari2m play [GRA] [--os OS] [--scale N] [--frames N] [--png PLIK] [--input SKRYPT|@PLIK] [--mute]
                     uruchom kartridż we wzorcowym emulatorze Atari (6502 + karta Atari
                     Maszyny + system operacyjny); bez --frames w oknie:
                     strzałki = joystick, Spacja/Ctrl = przycisk, F2 START, F3 SELECT,
                     F4 OPTION, klawiatura PC = klawiatura Atari (z Shift i Ctrl), Esc = koniec;
                     z --frames N bez okna: N klatek, potem --png zapisuje obraz
  atari2m translate GRA [--os OS] [-o PLIK.img | --name NAZWA] [--listing PLIK.asm] [--trace N] [--input ...]
                     przetłumacz kartridż (z systemem operacyjnym) na kod 6809: dysk startowy
                     Maszyny z kartą Atari (maszyna run --disk ... --video, w monitorze B)
  atari2m compare [GRA] [--os OS] [--frames N] [--input SKRYPT|@PLIK] [--trace N]
                     uruchom wzorzec i przetłumaczony program na Maszynie, porównaj klatki,
                     stan przy każdym NMI i dostępy do układów
  atari2m side [GRA] [--os OS] [--scale N] [--frames N --png PLIK] [--input ...] [--mute]
                     okno: wzorzec i Maszyna obok siebie, ten sam joystick i klawiatura,
                     porównanie obrazu (z --frames i --png bez okna)
  atari2m asm PLIK.asm [-o PLIK.rom|PLIK.xex]
                     asembluj program 6502 na kartridż (8 KB od $A000 albo 16 KB od $8000)
                     albo plik .xex (segmenty w kolejności .org; też gdy kod leży poniżej $8000)

  skrypt wejścia: wpisy klatka:wartość rozdzielone przecinkiem, spacją lub nową linią
    100:08           bity joysticka i konsoli szesnastkowo (b0 góra, b1 dół, b2 lewo,
                     b3 prawo, b4 przycisk, b5 START, b6 SELECT, b7 OPTION)
    100:k0C  120:k-  naciśnij klawisz o kodzie Atari $0C (Return) / puść klawisz
    100:"RUN\n"      wpisz tekst od klatki 100 (\n = Return; znak co 6 klatek)
    @PLIK            skrypt z pliku"#;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("play") => play(&args[1..]),
        Some("asm") => asm(&args[1..]),
        Some(c @ ("translate" | "compare" | "side")) => translate(c, &args[1..]),
        _ => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("błąd: {e}");
            ExitCode::from(1)
        }
    }
}

/// Opcje `--nazwa wartość` i argumenty.
/// Argumenty wolne i nazwane (`--opcja wartość`).
type Opts = (Vec<String>, Vec<(String, String)>);

fn opts(args: &[String], flags: &[&str], known: &[&str]) -> Result<Opts, String> {
    let (mut free, mut named) = (vec![], vec![]);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a.starts_with('-') && a.len() > 1 {
            if !known.contains(&a.as_str()) {
                return Err(format!("nieznana opcja {a}"));
            }
            let v = if flags.contains(&a.as_str()) { String::new() } else { it.next().cloned().ok_or(format!("{a} wymaga wartości"))? };
            named.push((a.clone(), v));
        } else {
            free.push(a.clone());
        }
    }
    Ok((free, named))
}

fn get<'a>(named: &'a [(String, String)], n: &str) -> Option<&'a str> {
    named.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str())
}

fn num(s: &str) -> Result<u64, String> {
    s.parse().map_err(|_| format!("niepoprawna liczba '{s}'"))
}

fn asm(args: &[String]) -> Result<(), String> {
    let (free, named) = opts(args, &[], &["-o"])?;
    let path = free.first().ok_or("brak pliku .asm")?;
    let src = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let img = assemble(&src).map_err(|e| format!("{path}: {e}"))?;
    let xex_out = get(&named, "-o").is_some_and(|o| o.to_ascii_lowercase().ends_with(".xex"));
    if xex_out || img.used[..0x8000].iter().any(|&u| u) {
        let x = img.xex();
        maszyna_atari::xex::parse(&x).map_err(|e| format!("{path}: {e}"))?;
        let out = get(&named, "-o").map(PathBuf::from).unwrap_or_else(|| Path::new(path).with_extension("xex"));
        std::fs::write(&out, &x).map_err(|e| format!("{}: {e}", out.display()))?;
        println!("{}: plik .xex, {} segmentów, {} B", out.display(), img.segments.len(), x.len());
        return Ok(());
    }
    let from = if img.used[0x8000..0xA000].iter().any(|&u| u) { 0x8000 } else { 0xA000 };
    if img.used[..0x8000].iter().any(|&u| u) || img.used[0xC000..].iter().any(|&u| u) {
        return Err("kod poza obszarem kartridża ($8000-$BFFF)".into());
    }
    let rom = img.range(from, 0xC000);
    let out = get(&named, "-o").map(PathBuf::from).unwrap_or_else(|| Path::new(path).with_extension("rom"));
    std::fs::write(&out, &rom).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("{}: kartridż {} KB od ${from:04X}", out.display(), rom.len() / 1024);
    Ok(())
}

fn play(args: &[String]) -> Result<(), String> {
    let (free, named) = opts(args, &["--mute"], &["--scale", "--frames", "--png", "--input", "--mute", "--os"])?;
    // bez pliku: sam system operacyjny
    let sw = software(&free, &named)?;
    let input = get(&named, "--input").map(Input::parse).transpose()?.unwrap_or_default();
    if let Some(n) = get(&named, "--frames") {
        let n = num(n)?;
        let mut a = sw.boot(0);
        let t = Instant::now();
        for f in 0..n {
            a.set_controls(input.at(f + 1));
            if !a.run_frame() {
                return Err(format!("procesor zatrzymany: {:?}", a.cpu.halted));
            }
        }
        println!("{n} klatek w {:.1?} ({} rozkazów 6502)", t.elapsed(), a.cpu.instructions);
        if let Some(p) = get(&named, "--png") {
            let mut rgb = vec![];
            a.frame_rgb(&mut rgb);
            save_png(Path::new(p), &rgb, WIDTH, HEIGHT).map_err(|e| format!("{p}: {e}"))?;
            println!("obraz: {p}");
        }
        return Ok(());
    }
    let scale = get(&named, "--scale").map(num).transpose()?.unwrap_or(2).clamp(1, 6) as usize;
    let player = if named.iter().any(|(k, _)| k == "--mute") { None } else { Player::start().ok() };
    let rate = if player.is_some() { SAMPLE_RATE } else { 0 };
    let mut player = player;
    let mut a = sw.boot(rate);
    let (w, h) = (WIDTH * scale / 2, HEIGHT * scale);
    let create = || minifb::Window::new("Atari 800 (wzorzec)", w, h, minifb::WindowOptions::default());
    let mut win = match create() {
        Err(minifb::Error::WindowCreate(d)) if d.contains("XOpenIM") => {
            std::env::set_var("XMODIFIERS", "@im=none");
            create()
        }
        o => o,
    }
    .map_err(|e| format!("okno: {e}"))?;
    let mut rgb = vec![];
    let mut scaled = vec![0u32; w * h];
    let mut samples = vec![0i16; 4096];
    let frame_time = Duration::from_nanos(1_000_000_000 * 262 * 114 / 1_789_773);
    let mut next = Instant::now();
    let mut frame = 0u64;
    while win.is_open() && !win.is_key_down(minifb::Key::Escape) {
        use minifb::Key as K;
        let k = |key| win.is_key_down(key);
        let mut bits = input.bits_at(frame + 1);
        bits |= k(K::Up) as u8 | (k(K::Down) as u8) << 1 | (k(K::Left) as u8) << 2 | (k(K::Right) as u8) << 3;
        bits |= ((k(K::Space) || k(K::LeftCtrl) || k(K::RightCtrl)) as u8) << 4;
        bits |= (k(K::F2) as u8) << 5 | (k(K::F3) as u8) << 6 | (k(K::F4) as u8) << 7;
        let key = window_key(&win).or(input.key_at(frame + 1));
        a.set_controls(controls(bits, key));
        if !a.run_frame() {
            return Err(format!("procesor zatrzymany: {:?}", a.cpu.halted));
        }
        frame += 1;
        a.frame_rgb(&mut rgb);
        // punkt Atari ma szerokość pół taktu koloru: poziomo co drugi
        for y in 0..h {
            let src = &rgb[(y / scale) * WIDTH..];
            for x in 0..w {
                scaled[y * w + x] = src[x * 2 / scale];
            }
        }
        win.update_with_buffer(&scaled, w, h).map_err(|e| format!("okno: {e}"))?;
        if let Some(p) = player.as_mut() {
            let n = a.bus.card.pokey.read_samples(&mut samples);
            p.play(&samples[..n]);
        }
        next += frame_time;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
    }
    Ok(())
}

/// Kartridż (plik albo `basic` – wbudowany Altirra BASIC) i system (`--os`, domyślnie AltirraOS).
fn software(free: &[String], named: &[(String, String)]) -> Result<Software, String> {
    let os = maszyna_atari::os::by_name(get(named, "--os").unwrap_or("altirra"))?;
    match free.first().map(String::as_str) {
        Some("basic") => Ok(Software::cart(Some(maszyna_atari::os::altirra_basic()), os)),
        Some(path) => {
            let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
            if path.to_ascii_lowercase().ends_with(".xex") || (data.len() >= 2 && data[..2] == [0xFF, 0xFF]) {
                Software::xex(&data, os).map_err(|e| format!("{path}: {e}"))
            } else {
                Ok(Software::cart(Some(Cart::parse(&data)?), os))
            }
        }
        None => Ok(Software::cart(None, os)),
    }
}

/// Tłumaczenie i porównanie z wzorcem.
fn translate(cmd: &str, args: &[String]) -> Result<(), String> {
    use maszyna_atari::compare::{compare, run_machine, run_reference};
    let (free, named) = opts(args, &["--mute"], &["-o", "--name", "--lib", "--listing", "--trace", "--frames", "--input", "--scale", "--png", "--mute", "--os"])?;
    let sw = software(&free, &named)?;
    let input = get(&named, "--input").map(Input::parse).transpose()?.unwrap_or_default();
    let topts = match get(&named, "--trace") {
        Some(n) => {
            let h = maszyna_atari::refatari::trace_hints(&sw, num(n)? as usize, &input);
            println!("ślad wzorcowy: {} rozkazów, {} celów skoków dynamicznych", h.executed.len(), h.entries.len());
            h
        }
        None => Default::default(),
    };
    let t = Instant::now();
    let out = sw.translate(&topts)?;
    let st = &out.stats;
    println!(
        "przetłumaczono w {:.0?}: {} bloków, {} rozkazów 6502 -> {} B kodu 6809 (+ biblioteka {} B), {} okien czasu, {} pętli czekania, banków kodu: {}, dalekich skoków: {}",
        t.elapsed(), st.leaders, st.gen.insns, st.code_bytes, st.runtime_bytes, st.windows, st.idle_loops, st.banks, st.far_jumps
    );
    if let Some(l) = get(&named, "--listing") {
        std::fs::write(l, &out.source).map_err(|e| format!("{l}: {e}"))?;
    }
    let stem = free.first().and_then(|p| Path::new(p).file_stem()).and_then(|s| s.to_str()).unwrap_or("system").to_string();
    if cmd == "translate" {
        let label = format!("ATARI: {stem}");
        if let Some(name) = get(&named, "--name") {
            use maszyna_host::disk::{error_text, store_label, DiskLibrary};
            let dir = get(&named, "--lib").map(PathBuf::from).or_else(|| std::env::var_os("MASZYNA_DYSKI").map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("dyski"));
            let mut lib = DiskLibrary::open(&dir).map_err(|e| format!("biblioteka dysków {}: {e}", dir.display()))?;
            let _ = lib.delete(name);
            let kb = (out.disk.len() as u32).div_ceil(1024).max(1024).next_multiple_of(2);
            let e = lib.create(name, kb, "").map_err(|e| error_text(e).to_string())?;
            let mut img = out.disk.clone();
            img.resize(e.sectors as usize * maszyna_core::SECTOR_SIZE, 0);
            std::fs::write(&e.path, img).map_err(|e| e.to_string())?;
            store_label(&e.path, &label).map_err(|e| e.to_string())?;
            println!("dysk {} w bibliotece: {}", e.name, e.path.display());
            println!("uruchomienie: maszyna run --disk {} --video --ram {}   (w monitorze: B)", e.name, out.ram_kb);
        } else {
            let p = get(&named, "-o").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("{stem}.img")));
            std::fs::write(&p, &out.disk).map_err(|e| format!("{}: {e}", p.display()))?;
            maszyna_host::disk::store_label(&p, &label).map_err(|e| e.to_string())?;
            println!("dysk startowy: {} ({} KB; maszyna run --ram {})", p.display(), out.disk.len() / 1024, out.ram_kb);
        }
        return Ok(());
    }
    if cmd == "side" {
        let scale = get(&named, "--scale").map(num).transpose()?.unwrap_or(2) as usize;
        let frames = get(&named, "--frames").map(num).transpose()?.unwrap_or(0);
        let png = get(&named, "--png").map(PathBuf::from);
        let mute = named.iter().any(|(k, _)| k == "--mute");
        let ok = side::side_by_side(&sw, out.disk, scale, frames, png.as_deref(), &input, mute)?;
        return if ok { Ok(()) } else { Err("obraz się różni".into()) };
    }
    let frames = get(&named, "--frames").map(num).transpose()?.unwrap_or(600) as usize;
    let t = Instant::now();
    let r = run_reference(&sw, frames, &input, SAMPLE_RATE);
    println!("wzorzec Atari: {} klatek w {:.1?}", r.frames.len(), t.elapsed());
    let t = Instant::now();
    let m = run_machine(&out.disk, maszyna_host::MONITOR_ROM, frames, &input, SAMPLE_RATE, 1 << 40);
    println!("Maszyna 6809: {} klatek w {:.1?}", m.frames.len(), t.elapsed());
    if let Some(e) = &m.error {
        println!("  błąd: {e}");
        if !m.terminal.is_empty() {
            println!("  terminal: {}", m.terminal.trim());
        }
    }
    let secs = m.atari_cycles as f64 / 1_789_773.0;
    println!(
        "  {} cykli 6809 na {:.1} s pracy Atari = średnio {:.2} MHz; interpreter: {} rozkazów; tryb dokładny: {} razy",
        m.cpu6809_cycles,
        secs,
        m.cpu6809_cycles as f64 / secs.max(1e-9) / 1e6,
        m.interpreted,
        m.card.map_or(0, |c| c.precise)
    );
    let rep = compare(&r, &m);
    print!("{}", rep.text);
    // zatrzymanie Maszyny jest błędem, chyba że wzorzec zatrzymał się w tej samej klatce
    if rep.identical() && (m.error.is_none() || m.frames.len() >= r.frames.len()) {
        println!("WYNIK: przebiegi identyczne");
        Ok(())
    } else {
        Err("przebiegi się różnią".into())
    }
}

/// Kod klawiatury Atari dla klawisza PC.
/// Klawisz Atari wciśnięty w oknie (Shift jak Shift Atari, Ctrl jak Control).
pub(crate) fn window_key(w: &minifb::Window) -> Option<u8> {
    use minifb::Key as K;
    let mods = if w.is_key_down(K::LeftShift) || w.is_key_down(K::RightShift) { 0x40 } else { 0 }
        | if w.is_key_down(K::LeftCtrl) || w.is_key_down(K::RightCtrl) { 0x80 } else { 0 };
    w.get_keys().iter().find_map(|&k| atari_key(k)).map(|k| k | mods)
}

pub(crate) fn atari_key(k: minifb::Key) -> Option<u8> {
    use minifb::Key as K;
    Some(match k {
        K::A => 0x3F,
        K::B => 0x15,
        K::C => 0x12,
        K::D => 0x3A,
        K::E => 0x2A,
        K::F => 0x38,
        K::G => 0x3D,
        K::H => 0x39,
        K::I => 0x0D,
        K::J => 0x01,
        K::K => 0x05,
        K::L => 0x00,
        K::M => 0x25,
        K::N => 0x23,
        K::O => 0x08,
        K::P => 0x0A,
        K::Q => 0x2F,
        K::R => 0x28,
        K::S => 0x3E,
        K::T => 0x2D,
        K::U => 0x0B,
        K::V => 0x10,
        K::W => 0x2E,
        K::X => 0x16,
        K::Y => 0x2B,
        K::Z => 0x17,
        K::Key0 => 0x32,
        K::Key1 => 0x1F,
        K::Key2 => 0x1E,
        K::Key3 => 0x1A,
        K::Key4 => 0x18,
        K::Key5 => 0x1D,
        K::Key6 => 0x1B,
        K::Key7 => 0x33,
        K::Key8 => 0x35,
        K::Key9 => 0x30,
        K::Enter => 0x0C,
        K::Escape => return None,
        K::Tab => 0x2C,
        K::Backspace => 0x34,
        K::Space => 0x21,
        K::Comma => 0x20,
        K::Period => 0x22,
        K::Semicolon => 0x02,
        K::Minus => 0x0E,
        K::Equal => 0x0F,
        K::Slash => 0x26,
        K::Apostrophe => 0x06,
        K::Backslash => 0x07,
        K::LeftBracket => 0x36,
        K::RightBracket => 0x37,
        K::CapsLock => 0x3C,
        _ => return None,
    })
}
