//! atari2m – kartridże Atari 800 dla Maszyny 6809. Etap 1: wzorcowy emulator
//! Atari (ta sama karta Atari, którą ma Maszyna) i asembler 6502.

use maszyna_atari::asm6502::assemble;
use maszyna_atari::cart::Cart;
use maszyna_atari::refatari::RefAtari;
use maszyna_core::devices::atari::{Controls, HEIGHT, WIDTH};
use maszyna_host::audio::{Player, SAMPLE_RATE};
use maszyna_host::video::save_png;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const USAGE: &str = "atari2m – kartridże Atari 800 dla Maszyny 6809

  atari2m play [GRA.rom|GRA.car] [--scale N] [--frames N] [--png PLIK] [--input SKRYPT|@PLIK] [--mute]
                     uruchom kartridż we wzorcowym emulatorze Atari (6502 + karta Atari
                     Maszyny + system operacyjny Maszyny); bez --frames w oknie:
                     strzałki = joystick, Spacja/Ctrl = przycisk, F2 START, F3 SELECT,
                     F4 OPTION, litery i cyfry = klawiatura Atari, Esc = koniec;
                     z --frames N bez okna: N klatek, potem --png zapisuje obraz
  atari2m asm PLIK.asm [-o PLIK.rom]
                     asembluj program 6502 na kartridż (8 KB od $A000 albo 16 KB od $8000)

  skrypt wejścia: klatka:bity szesnastkowo, np. 100:08,120:00 (b0 góra, b1 dół, b2 lewo,
                     b3 prawo, b4 przycisk, b5 START, b6 SELECT, b7 OPTION)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("play") => play(&args[1..]),
        Some("asm") => asm(&args[1..]),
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

/// Skrypt wejścia: (klatka, bity).
fn parse_input(s: &str) -> Result<Vec<(u64, u8)>, String> {
    let text = match s.strip_prefix('@') {
        Some(f) => std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?,
        None => s.to_string(),
    };
    let mut v = vec![];
    for it in text.split([',', '\n', ' ']).filter(|t| !t.trim().is_empty()) {
        let (f, b) = it.trim().split_once(':').ok_or(format!("skrypt wejścia: '{it}'"))?;
        v.push((num(f)?, u8::from_str_radix(b, 16).map_err(|_| format!("skrypt wejścia: '{it}'"))?));
    }
    Ok(v)
}

fn controls(bits: u8, key: Option<u8>) -> Controls {
    Controls { sticks: bits & 15, trig: (bits >> 4) & 1, consol: (bits >> 5) & 7, key }
}

fn play(args: &[String]) -> Result<(), String> {
    let (free, named) = opts(args, &["--mute"], &["--scale", "--frames", "--png", "--input", "--mute"])?;
    // bez pliku: sam system operacyjny (ekran „brak kartridża”)
    let cart = match free.first() {
        Some(path) => Some(Cart::parse(&std::fs::read(path).map_err(|e| format!("{path}: {e}"))?)?),
        None => None,
    };
    let input = get(&named, "--input").map(parse_input).transpose()?.unwrap_or_default();
    let at = |frame: u64| input.iter().rev().find(|(f, _)| *f <= frame).map_or(0, |&(_, b)| b);
    if let Some(n) = get(&named, "--frames") {
        let n = num(n)?;
        let mut a = RefAtari::new(cart);
        let t = Instant::now();
        for f in 0..n {
            a.set_controls(controls(at(f + 1), None));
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
    let mut a = RefAtari::with_sample_rate(cart, rate);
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
        let mut bits = at(frame + 1);
        bits |= k(K::Up) as u8 | (k(K::Down) as u8) << 1 | (k(K::Left) as u8) << 2 | (k(K::Right) as u8) << 3;
        bits |= ((k(K::Space) || k(K::LeftCtrl) || k(K::RightCtrl)) as u8) << 4;
        bits |= (k(K::F2) as u8) << 5 | (k(K::F3) as u8) << 6 | (k(K::F4) as u8) << 7;
        let key = win.get_keys().iter().find_map(|&k| atari_key(k));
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

/// Kod klawiatury Atari dla klawisza PC.
fn atari_key(k: minifb::Key) -> Option<u8> {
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
        _ => return None,
    })
}
