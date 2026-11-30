//! Niezależne sprawdzenie emulatora wzorcowego NES Maszyny: ten sam ROM i te same
//! przyciski w TetaNES (tetanes-core, osobna implementacja 6502/PPU) i w `maszyna-nes`;
//! porównanie numerów kolorów NES każdej klatki.
//!
//! cargo run --release -- GRA.nes KLATKI [skrypt wejścia] [katalog na obrazy różnic]

use maszyna_nes::compare::Input;
use maszyna_nes::ines::Rom;
use maszyna_nes::refnes::RefNes;
use tetanes_core::control_deck::{Config, ControlDeck};
use tetanes_core::input::{JoypadBtnState, Player};
use tetanes_core::prelude::RamState;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 {
        eprintln!("użycie: nes-crosscheck GRA.nes KLATKI [skrypt] [katalog]");
        std::process::exit(2);
    }
    let data = std::fs::read(&a[1]).expect("ROM");
    let frames: usize = a[2].parse().unwrap();
    let input = Input::parse(a.get(3).map(|s| s.as_str()).unwrap_or("")).unwrap();
    let rom = Rom::parse(&data).unwrap();

    let mut ours = RefNes::new(&rom);
    let mut deck = ControlDeck::with_config(Config::default().with_ram_state(RamState::AllZeros));
    deck.load_rom("gra", &mut std::io::Cursor::new(data.clone())).expect("tetanes: ROM");

    let pad_at = |f: usize| -> u8 { input.0.iter().rev().find(|(ff, _)| *ff as usize <= f).map_or(0, |e| e.1) };
    let mut mine: Vec<Vec<u16>> = Vec::new();
    let mut teta: Vec<Vec<u16>> = Vec::new();
    for f in 0..frames {
        let p = pad_at(f);
        ours.bus.card.pads = [p, 0];
        let pad = deck.joypad_mut(Player::One);
        for bit in 0..8 {
            pad.set_button(JoypadBtnState::from_bits_truncate(1 << bit), p & (1 << bit) != 0);
        }
        ours.run_frame();
        let ppu = &ours.bus.card.ppu;
        // porównujemy 6-bitowy numer koloru: pamięć palety NES ma 6 bitów, a TetaNES
        // przechowuje w surowym buforze także górne bity zapisane do palety
        mine.push((0..256 * 240).map(|i| ppu.last_frame[i] as u16).collect());
        let _ = deck.clock_frame().expect("tetanes");
        teta.push(deck.frame_buffer_raw().iter().map(|&v| v & 0x3F).collect());
    }
    // dopasowanie numeracji klatek (emulatory mogą liczyć klatki od innej chwili)
    let mut best = (0i32, 0usize);
    for d in -3i32..=3 {
        let eq = (0..frames)
            .filter(|&k| {
                let j = k as i32 + d;
                j >= 0 && (j as usize) < frames && mine[k] == teta[j as usize]
            })
            .count();
        if eq > best.1 {
            best = (d, eq);
        }
    }
    let (d, eq) = best;
    let comparable = (0..frames).filter(|&k| (k as i32 + d) >= 0 && ((k as i32 + d) as usize) < frames).count();
    println!("przesunięcie klatek: {d}; identyczne: {eq}/{comparable}");
    let mut shown = 0;
    for k in 0..frames {
        let j = k as i32 + d;
        if j < 0 || j as usize >= frames {
            continue;
        }
        let (x, y) = (&mine[k], &teta[j as usize]);
        if x != y {
            let diff = x.iter().zip(y).filter(|(a, b)| a != b).count();
            if shown < 10 {
                let first = x.iter().zip(y).position(|(a, b)| a != b).unwrap();
                println!("  klatka {k}: {diff} różnych punktów (pierwszy: x={} y={}, {:03X}/{:03X})", first % 256, first / 256, x[first], y[first]);
            }
            shown += 1;
            if let Some(dir) = a.get(4) {
                if shown <= 2 || k + 1 == frames {
                    for (tag, f) in [("maszyna", x), ("tetanes", y)] {
                        let mut out = format!("P3 256 240 255\n");
                        for v in f.iter() {
                            let c = maszyna_core::devices::nes::palette::rgb((v & 0x3F) as u8, (v >> 6) as u8);
                            out.push_str(&format!("{} {} {}\n", c >> 16, (c >> 8) & 255, c & 255));
                        }
                        std::fs::write(format!("{dir}/{tag}_{k:05}.ppm"), out).unwrap();
                    }
                }
            }
        }
    }
    if shown > 10 {
        println!("  ... i {} innych klatek", shown - 10);
    }
}
