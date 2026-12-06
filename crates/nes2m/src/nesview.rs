//! Okno „obok siebie”: wzorcowy emulator NES (z lewej) i przetłumaczona gra na
//! Maszynie 6809 (z prawej), sterowane tym samym padem, klatka po klatce,
//! z bieżącym porównaniem obrazu.

use maszyna_host::video::{make_window, pad_bit, render_nes};
use maszyna_core::devices::video::FONT;
use maszyna_core::{Machine, RamDisk, Terminal};
use maszyna_nes::ines::Rom;
use maszyna_nes::refnes::RefNes;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const B: usize = 16;
const W: usize = 256 * 2 + 3 * B;
const STATUS: usize = 28;
const H: usize = 240 + 2 * B + STATUS;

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

/// Uruchamia okno porównania. `disk` = obraz z `nes2m translate`.
///
/// `max_frames` kończy pracę po tylu klatkach (0 = do zamknięcia okna); `png` zapisuje
/// ostatni widok do pliku; `input` to opcjonalny skrypt przycisków (zamiast klawiatury).
pub fn side_by_side(
    rom: &Rom,
    disk: Vec<u8>,
    monitor: &'static [u8],
    scale: usize,
    max_frames: u64,
    png: Option<&std::path::Path>,
    input: &maszyna_nes::compare::Input,
) -> Result<u8, String> {
    let scale = scale.clamp(1, 4);
    let mut nes = RefNes::new(rom);
    let ram: &'static mut [u8] = Box::leak(vec![0u8; 512 * 1024].into_boxed_slice());
    let data: &'static mut [u8] = Box::leak(disk.into_boxed_slice());
    let mut m = Machine::new(ram, monitor, AutoBoot(b"B\r".iter().copied().collect()), RamDisk { data }, 2_000_000);

    let quit = Arc::new(AtomicBool::new(false));
    let keys = Arc::new(AtomicU8::new(0));
    let pad = Arc::new(AtomicU8::new(0));
    let (tx, _rx) = std::sync::mpsc::channel();
    let mut win = make_window("NES (wzorzec) | Maszyna 6809 (tłumaczenie)", W * scale, H * scale, tx, quit.clone(), Arc::new(AtomicBool::new(false)), keys, pad.clone())?;
    let _ = pad_bit;

    let mut frame = vec![0u32; W * H];
    let mut scaled = vec![0u32; W * H * scale * scale];
    let (mut equal, mut total) = (0u64, 0u64);
    let mut first_diff: Option<u64> = None;
    let start = Instant::now();
    let mut cyc6809_last = 0u64;
    let mut mhz = 0.0f64;
    let mut was_active = false;
    while win.is_open() && !quit.load(Ordering::SeqCst) && !win.is_key_down(minifb::Key::Escape) {
        if max_frames > 0 && total >= max_frames {
            break;
        }
        // puszczenie klawisza w innym oknie nie dotrze tutaj; zerujemy tylko przy
        // utracie fokusu, który okno miało (niektóre środowiska go nie zgłaszają)
        let active = win.is_active();
        if was_active && !active {
            pad.store(0, Ordering::SeqCst);
        }
        was_active = active;
        let mut p = pad.load(Ordering::SeqCst);
        if let Some(&(_, s)) = input.0.iter().rev().find(|(f, _)| *f <= total + 1) {
            p |= s;
        }
        if p != nes.bus.card.pads[0] {
            nes.bus.card.pads_next = Some([p, 0]);
        }
        if p != m.sys.nes.pads[0] {
            m.sys.nes.pads_next = Some([p, 0]);
        }
        if !nes.run_frame() {
            return Err("procesor 6502 wzorca zatrzymał się".into());
        }
        let target = nes.bus.card.ppu.frames_done;
        let c0 = m.cpu.cycles;
        while m.sys.nes.ppu.frames_done < target {
            m.run(2000);
            if let Some(code) = m.sys.exit_code {
                return Err(format!("Maszyna zatrzymana (kod ${code:02X})"));
            }
            if m.cpu.cycles - c0 > 200_000_000 {
                return Err("Maszyna nie odpowiada (brak klatek)".into());
            }
        }
        total += 1;
        let same = nes.bus.card.ppu.last_frame == m.sys.nes.ppu.last_frame
            && nes.bus.card.ppu.last_emphasis == m.sys.nes.ppu.last_emphasis;
        if same {
            equal += 1;
        } else if first_diff.is_none() {
            first_diff = Some(total);
        }
        // co sekundę: ile MHz 6809 zużyła klatka (przy 60 klatkach na sekundę)
        if total % 60 == 0 {
            mhz = (m.cpu.cycles - cyc6809_last) as f64 / 1e6;
            cyc6809_last = m.cpu.cycles;
        }

        frame.fill(0x101018);
        render_nes(&nes.bus.card.ppu, &mut frame, W, B, B);
        render_nes(&m.sys.nes.ppu, &mut frame, W, 256 + 2 * B, B);
        let y = 240 + 2 * B - 12;
        text(&mut frame, B, 4, "NES (wzorzec 6502)", 0xA0A0A0);
        text(&mut frame, 256 + 2 * B, 4, "Maszyna 6809 (tlumaczenie)", 0xA0A0A0);
        let ok = equal == total;
        let status = format!("klatka {total}  identyczne {equal}/{total}  6809: {mhz:.1} MHz");
        text(&mut frame, B, y + 6, &status, if ok { 0x60FF60 } else { 0xFF6060 });
        if let Some(d) = first_diff {
            text(&mut frame, B, y + 18, &format!("pierwsza roznica: klatka {d}"), 0xFF6060);
        } else {
            text(&mut frame, B, y + 18, "obraz identyczny w kazdej klatce", 0x60FF60);
        }
        for yy in 0..H * scale {
            let src = &frame[(yy / scale) * W..][..W];
            let dst = &mut scaled[yy * W * scale..][..W * scale];
            for (x, px) in dst.iter_mut().enumerate() {
                *px = src[x / scale];
            }
        }
        let _ = win.update_with_buffer(&scaled, W * scale, H * scale);
        // tempo NES: 60,1 klatki na sekundę
        let due = start + Duration::from_secs_f64(total as f64 * 29780.5 / 1_789_773.0);
        let now = Instant::now();
        if due > now {
            std::thread::sleep(due - now);
        }
    }
    if let Some(path) = png {
        maszyna_host::video::save_png(path, &frame, W, H).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!("klatek: {total}, identycznych: {equal}");
    Ok(if equal == total { 0 } else { 3 })
}
