//! Prawdziwe gry: tłumaczenie i porównanie z emulatorem wzorcowym klatka po klatce.
//! Gry pobiera `tools/pobierz-gry-nes.sh` do katalogu `gry-nes/` (lub wskazanego
//! przez MASZYNA_NES_GAMES); bez nich test jest pomijany. Liczba klatek:
//! MASZYNA_NES_GAMES_FRAMES (domyślnie 600).

use maszyna_nes::compare::{compare, run_machine, run_reference, Input};
use maszyna_nes::ines::Rom;
use maszyna_nes::translate::{translate, Options};
use std::path::PathBuf;

/// Start, wybór w menu, ruchy i przyciski – jak gracz w pierwszych sekundach gry.
const INPUT: &str = "100:08,110:00,200:08,210:00,300:01,310:00,400:80,420:00,450:10,470:00,500:01,510:00,600:08,610:00,\
                     700:41,720:00,800:82,830:00,900:21,920:00";

#[test]
fn games_match_reference() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::var("MASZYNA_NES_GAMES").map(PathBuf::from).unwrap_or_else(|_| root.join("gry-nes"));
    let Ok(rd) = std::fs::read_dir(&dir) else {
        eprintln!("pominięto: brak katalogu {} (tools/pobierz-gry-nes.sh)", dir.display());
        return;
    };
    let frames: usize = std::env::var("MASZYNA_NES_GAMES_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(600);
    let mon = maszyna_asm::assemble_file(&root.join("rom/monitor.asm")).unwrap_or_else(|e| panic!("{e:?}"));
    let monitor = mon.image(0xE000, 0xFFFF, 0xFF);
    let input = Input::parse(INPUT).unwrap();
    let mut games: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "nes")).collect();
    games.sort();
    for g in games {
        let rom = Rom::parse(&std::fs::read(&g).unwrap()).unwrap();
        let out = translate(&rom, &Options::default()).unwrap_or_else(|e| panic!("{}: {e}", g.display()));
        let r = run_reference(&rom, frames, &input, 44100);
        let m = run_machine(&out.disk, &monitor, frames, &input, 44100, 1 << 40);
        assert!(m.error.is_none(), "{}: {:?}", g.display(), m.error);
        let rep = compare(&r, &m);
        assert!(rep.identical(), "{}:\n{}", g.display(), rep.text);
        eprintln!("{}: {} klatek, {} NMI – identyczne", g.display(), rep.frames_compared, rep.nmis_compared);
    }
}
