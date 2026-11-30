//! Dźwięk z emulatora wzorcowego (APU) do pliku WAV – do odsłuchu i sprawdzenia.
use maszyna_nes::compare::Input;
use maszyna_nes::ines::Rom;
use maszyna_nes::refnes::RefNes;
use std::io::Write;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let rom = Rom::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    let frames: usize = a[2].parse().unwrap();
    let input = Input::parse(a.get(4).map(|s| s.as_str()).unwrap_or("")).unwrap();
    let mut n = RefNes::with_sample_rate(&rom, 44100);
    let mut all = Vec::new();
    let mut buf = vec![0i16; 4096];
    input.apply_pub(&mut n.bus.card);
    for _ in 0..frames {
        n.run_frame();
        input.apply_pub(&mut n.bus.card);
        loop { let k = n.bus.card.apu.read_samples(&mut buf); if k == 0 { break; } all.extend_from_slice(&buf[..k]); }
    }
    let mut f = std::fs::File::create(&a[3]).unwrap();
    let len = (all.len() * 2) as u32;
    f.write_all(b"RIFF").unwrap(); f.write_all(&(36 + len).to_le_bytes()).unwrap(); f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap(); f.write_all(&1u16.to_le_bytes()).unwrap(); f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&44100u32.to_le_bytes()).unwrap(); f.write_all(&88200u32.to_le_bytes()).unwrap(); f.write_all(&2u16.to_le_bytes()).unwrap(); f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap(); f.write_all(&len.to_le_bytes()).unwrap();
    for s in &all { f.write_all(&s.to_le_bytes()).unwrap(); }
    let loud = all.iter().filter(|s| s.abs() > 500).count();
    println!("{} próbek ({:.1} s), głośnych {} ({:.0}%)", all.len(), all.len() as f64 / 44100.0, loud, loud as f64 * 100.0 / all.len() as f64);
}
