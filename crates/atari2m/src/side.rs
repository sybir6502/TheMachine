//! Okno „obok siebie”: wzorcowy emulator Atari (z lewej) i przetłumaczony program
//! na Maszynie 6809 (z prawej), sterowane tym samym joystickiem, klatka po klatce,
//! z bieżącym porównaniem obrazu.

use maszyna_atari::cart::Cart;
use maszyna_atari::compare::{controls, Input};
use maszyna_atari::refatari::RefAtari;
use maszyna_core::devices::video::FONT;
use maszyna_core::{Machine, RamDisk, Terminal};
use maszyna_host::audio::{Player, SAMPLE_RATE};
use maszyna_host::video::{render_atari, save_png, ATARI_FRAME_H, ATARI_FRAME_W};
use std::time::{Duration, Instant};

const B: usize = 16;
const PW: usize = ATARI_FRAME_W - 2 * B;
const W: usize = PW * 2 + 3 * B;
const STATUS: usize = 28;
const H: usize = ATARI_FRAME_H + STATUS;

struct AutoBoot(std::collections::VecDeque<u8>);
impl Terminal for AutoBoot {
    fn poll(&mut self) -> Option<u8> {
        self.0.pop_front()
    }
    fn put(&mut self, _b: u8) {}
}

fn text(buf: &mut [u32], x: usize, y: usize, s: &str, color: u32) {
    for (i, ch) in s.bytes().enumerate() {
        let g = FONT[(ch & 0x7F) as usize];
        for (row, bits) in g.iter().enumerate() {
            for col in 0..8 {
                if bits >> col & 1 != 0 {
                    let (px, py) = (x + i * 8 + col, y + row);
                    if px < W && py < H {
                        buf[py * W + px] = color;
                    }
                }
            }
        }
    }
}

/// Uruchamia okno porównania. `disk` = obraz z `atari2m translate`; `max_frames`
/// kończy pracę po tylu klatkach (0 = do zamknięcia okna), `png` zapisuje ostatni widok.
#[allow(clippy::too_many_arguments)]
pub fn side_by_side(cart: Option<Cart>, os: &'static [u8], disk: Vec<u8>, scale: usize, max_frames: u64, png: Option<&std::path::Path>, input: &Input, mute: bool) -> Result<bool, String> {
    let scale = scale.clamp(1, 4);
    let player = if mute { None } else { Player::start().ok() };
    let rate = if player.is_some() { SAMPLE_RATE } else { 0 };
    let mut player = player;
    let mut at = RefAtari::with_os(cart, os, rate);
    let mut ram = vec![0u8; 1024 * 1024];
    let mut data = disk;
    let mut m = Machine::new(&mut ram, maszyna_host::MONITOR_ROM, AutoBoot(b"B\r".iter().copied().collect()), RamDisk { data: &mut data }, 2_000_000);
    let headless = max_frames > 0 && png.is_some();
    let mut win = if headless {
        None
    } else {
        let create = || minifb::Window::new("Atari 800 (wzorzec) | Maszyna 6809 (tłumaczenie)", W * scale, H * scale, minifb::WindowOptions::default());
        Some(
            match create() {
                Err(minifb::Error::WindowCreate(d)) if d.contains("XOpenIM") => {
                    std::env::set_var("XMODIFIERS", "@im=none");
                    create()
                }
                o => o,
            }
            .map_err(|e| format!("okno: {e}"))?,
        )
    };
    let mut frame = vec![0u32; W * H];
    let mut scaled = vec![0u32; W * H * scale * scale];
    let mut samples = vec![0i16; 4096];
    let (mut equal, mut total) = (0u64, 0u64);
    let mut first_diff: Option<u64> = None;
    let start = Instant::now();
    let (mut cyc_last, mut mhz) = (0u64, 0.0f64);
    loop {
        if max_frames > 0 && total >= max_frames {
            break;
        }
        let mut bits = input.bits_at(total + 1);
        let mut key = None;
        if let Some(w) = win.as_ref() {
            use minifb::Key as K;
            if !w.is_open() || w.is_key_down(K::Escape) {
                break;
            }
            let k = |key| w.is_key_down(key);
            bits |= k(K::Up) as u8 | (k(K::Down) as u8) << 1 | (k(K::Left) as u8) << 2 | (k(K::Right) as u8) << 3;
            bits |= ((k(K::Space) || k(K::LeftCtrl) || k(K::RightCtrl)) as u8) << 4;
            bits |= (k(K::F2) as u8) << 5 | (k(K::F3) as u8) << 6 | (k(K::F4) as u8) << 7;
            key = crate::window_key(w);
        }
        let c = controls(bits, key.or(input.key_at(total + 1)));
        at.set_controls(c);
        if c != m.sys.atari.controls {
            m.sys.atari.controls_next = Some(c);
        }
        if !at.run_frame() {
            return Err(format!("procesor 6502 wzorca zatrzymał się: {:?}", at.cpu.halted));
        }
        let target = at.bus.card.frames_done;
        let c0 = m.cpu.cycles;
        while m.sys.atari.frames_done < target {
            m.run(2000);
            if let Some(code) = m.sys.exit_code {
                return Err(format!("Maszyna zatrzymana (kod ${code:02X})"));
            }
            if let maszyna_core::CpuState::Halted { pc, opcode } = m.cpu.state {
                return Err(format!("6809: nieprawidłowy rozkaz ${opcode:04X} pod ${pc:04X}"));
            }
            if m.cpu.cycles - c0 > 200_000_000 {
                return Err("Maszyna nie odpowiada (brak klatek)".into());
            }
        }
        total += 1;
        if at.bus.card.frame == m.sys.atari.frame {
            equal += 1;
        } else if first_diff.is_none() {
            first_diff = Some(total);
        }
        // co sekundę: ile MHz 6809 zużyło 60 klatek
        if total % 60 == 0 {
            mhz = (m.cpu.cycles - cyc_last) as f64 / 1e6;
            cyc_last = m.cpu.cycles;
        }
        // dźwięk z wzorca (próbki Maszyny pomijane)
        if let Some(p) = player.as_mut() {
            let n = at.bus.card.pokey.read_samples(&mut samples);
            p.play(&samples[..n]);
        }
        frame.fill(0x101018);
        render_atari(&at.bus.card.frame, &mut frame, W, B, B);
        render_atari(&m.sys.atari.frame, &mut frame, W, PW + 2 * B, B);
        text(&mut frame, B, 4, "Atari (wzorzec 6502)", 0xA0A0A0);
        text(&mut frame, PW + 2 * B, 4, "Maszyna 6809", 0xA0A0A0);
        let y = ATARI_FRAME_H - 6;
        let ok = equal == total;
        text(&mut frame, B, y, &format!("klatka {total}  identyczne {equal}/{total}  6809: {mhz:.1} MHz"), if ok { 0x60FF60 } else { 0xFF6060 });
        match first_diff {
            Some(d) => text(&mut frame, B, y + 12, &format!("pierwsza roznica: klatka {d}"), 0xFF6060),
            None => text(&mut frame, B, y + 12, "obraz identyczny w kazdej klatce", 0x60FF60),
        }
        if let Some(w) = win.as_mut() {
            for yy in 0..H * scale {
                let src = &frame[(yy / scale) * W..][..W];
                let dst = &mut scaled[yy * W * scale..][..W * scale];
                for (x, px) in dst.iter_mut().enumerate() {
                    *px = src[x / scale];
                }
            }
            let _ = w.update_with_buffer(&scaled, W * scale, H * scale);
            // tempo Atari: 59,9 klatki na sekundę
            let due = start + Duration::from_secs_f64(total as f64 * 262.0 * 114.0 / 1_789_773.0);
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
        }
    }
    if let Some(path) = png {
        save_png(path, &frame, W, H).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!("klatek: {total}, identycznych: {equal}");
    Ok(equal == total)
}
