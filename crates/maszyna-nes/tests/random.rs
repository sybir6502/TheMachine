//! Losowe programy 6502 (wszystkie stabilne rozkazy i tryby adresowania) tłumaczone
//! na 6809 i porównywane z emulatorem wzorcowym: stan przy każdym NMI (czas, PC,
//! A, X, Y, S, znaczniki przez P odłożone na stos, cały RAM), dostępy do urządzeń
//! i obraz. Program kręci się w pętli, a NMI przerywa go w przypadkowych miejscach.
//!
//! Co drugi program ma włączone IRQ licznika ramek APU: w pętli są losowe CLI/SEI,
//! a obsługa IRQ potwierdza je tylko co czwarty raz (IRQ wraca zaraz po RTI).
//! Wejścia dynamiczne ze śledzenia pochodzą z krótszego przebiegu (1/4 klatek), więc
//! późniejsze przerwania wracają w miejsca, których śledzenie nie oznaczyło.
//!
//! Liczbę programów zmienia MASZYNA_NES_RANDOM (domyślnie 6), liczbę klatek
//! MASZYNA_NES_RANDOM_FRAMES (domyślnie 40).

use maszyna_nes::compare::{compare, run_machine, run_reference, Input};
use maszyna_nes::ines::Rom;
use maszyna_nes::opcodes::{decode, Mnem, Mode};
use maszyna_nes::refnes::trace_hints;
use maszyna_nes::translate::translate;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }
    fn byte(&mut self) -> u8 {
        self.next() as u8
    }
}

/// Wskaźniki dla (zp),Y i (zp,X) leżą w $F0-$F7.
const PTRS: u8 = 0xF0;

fn rand_insn(r: &mut Rng, ops: &[u8]) -> Vec<u8> {
    let opc = ops[r.below(ops.len() as u32) as usize];
    let op = decode(opc);
    let ram_abs = |r: &mut Rng| -> u16 {
        match r.below(4) {
            0 => 0x0200 + r.below(0x600) as u16,
            1 => 0x0800 + r.below(0x1800) as u16, // odbicia RAM
            2 => 0x8000 + r.below(0x4000) as u16, // ROM (zapis ignorowany)
            _ => r.below(0x100) as u16,           // strona zerowa przez adres 16-bit
        }
    };
    let mut v = vec![opc];
    match op.mode {
        Mode::Imp | Mode::Acc => {}
        Mode::Imm => v.push(r.byte()),
        Mode::Zp | Mode::Zpx | Mode::Zpy => v.push(r.below(0xF0) as u8),
        Mode::Abs => v.extend_from_slice(&ram_abs(r).to_le_bytes()),
        Mode::Abx | Mode::Aby => {
            let b = match r.below(3) {
                0 => 0x0200 + r.below(0x500) as u16,
                1 => 0x0700 + r.below(0x200) as u16, // przez granicę $07FF/$0800
                _ => 0x8000 + r.below(0x7F00) as u16,
            };
            v.extend_from_slice(&b.to_le_bytes());
        }
        Mode::Izx => v.push(PTRS + 2 * r.below(3) as u8),
        Mode::Izy => v.push(PTRS + 2 * r.below(4) as u8),
        Mode::Ind | Mode::Rel => unreachable!(),
    }
    v
}

/// Buduje NROM-128: RESET (czekanie na PPU, wypełnienie RAM, włączenie NMI),
/// pętla główna z losowym kodem, NMI zachowujące rejestry.
fn build_rom(seed: u64, irq: bool) -> Vec<u8> {
    let mut r = Rng(seed | 1);
    // rozkazy: stabilne, bez skoków, stosu i JAM (te dodajemy osobno, w parach)
    let ops: Vec<u8> = (0..=255u8)
        .filter(|&o| {
            let op = decode(o);
            op.mnem.is_stable()
                && !op.mnem.is_branch()
                && !matches!(
                    op.mnem,
                    Mnem::Jmp | Mnem::Jsr | Mnem::Rts | Mnem::Rti | Mnem::Brk | Mnem::Pha | Mnem::Pla | Mnem::Php | Mnem::Plp | Mnem::Txs | Mnem::Sei | Mnem::Cli
                )
                && op.mode != Mode::Ind
        })
        .collect();
    let mut prg = vec![0xEAu8; 0x4000];
    let mut code: Vec<u8> = Vec::new();
    let org = 0xC000u16;
    let at = |code: &Vec<u8>| org + code.len() as u16;
    // RESET
    code.extend_from_slice(&[0x78, 0xD8, 0xA2, 0xFF, 0x9A]); // SEI CLD LDX #$FF TXS
    for _ in 0..2 {
        let l = at(&code);
        code.extend_from_slice(&[0x2C, 0x02, 0x20]); // BIT $2002
        let off = (l as i32 - (at(&code) as i32 + 2)) as i8;
        code.extend_from_slice(&[0x10, off as u8]); // BPL l
    }
    // RAM: wypełnij danymi z ROM ($E000+), wskaźniki na RAM $0300-$05FF
    // LDX #0 / l: LDA $E000,X / STA $00,X / STA $0200..$0700,X / INX / BNE l
    code.extend_from_slice(&[0xA2, 0x00]);
    let l = at(&code);
    code.extend_from_slice(&[0xBD, 0x00, 0xE0, 0x95, 0x00]);
    for p in 2..8u8 {
        code.extend_from_slice(&[0xBD, p, 0xE0, 0x9D, 0x00, p]);
    }
    code.extend_from_slice(&[0xE8]);
    let off = (l as i32 - (at(&code) as i32 + 2)) as i8;
    code.extend_from_slice(&[0xD0, off as u8]);
    for k in 0..4u8 {
        let p = 0x0300u16 + r.below(0x2F0) as u16;
        code.extend_from_slice(&[0xA9, p as u8, 0x85, PTRS + 2 * k, 0xA9, (p >> 8) as u8, 0x85, PTRS + 2 * k + 1]);
    }
    code.extend_from_slice(&[0xA9, 0x80, 0x8D, 0x00, 0x20]); // LDA #$80 / STA $2000
    // pętla główna
    let main = at(&code);
    let mut body: Vec<Vec<u8>> = Vec::new();
    for _ in 0..160 {
        match r.below(20) {
            0 => body.push(vec![0x48, 0x8A, 0x48, 0x68, 0xAA, 0x68]), // PHA TXA PHA PLA TAX PLA
            1 => body.push(vec![0x08, 0x28]),                         // PHP PLP
            2 => body.push(vec![0xBA]),                               // TSX
            3 => body.push(vec![0x18 + 0x20 * r.below(2) as u8]),     // CLC / SEC
            4 | 5 if irq => body.push(vec![0x58 + 0x20 * r.below(2) as u8]), // CLI / SEI
            _ => body.push(rand_insn(&mut r, &ops)),
        }
    }
    // skoki warunkowe w przód (do 6 elementów dalej, zawsze na początek elementu)
    let n = body.len();
    let mut branch: Vec<Option<(u8, usize)>> = vec![None; n];
    for (i, b) in branch.iter_mut().enumerate() {
        if r.below(8) == 0 && i + 7 < n {
            let skip = 1 + r.below(6) as usize;
            *b = Some(([0x10u8, 0x30, 0x50, 0x70, 0x90, 0xB0, 0xD0, 0xF0][r.below(8) as usize], i + skip));
        }
    }
    // położenie początku każdego elementu (razem z wstawionym przed nim skokiem)
    let mut pos = vec![0usize; n + 1];
    for i in 0..n {
        pos[i + 1] = pos[i] + branch[i].map_or(0, |_| 2) + body[i].len();
    }
    let mut out: Vec<u8> = Vec::new();
    for i in 0..n {
        if let Some((br, t)) = branch[i] {
            let target = pos[t]; // skok na początek elementu t (przed ewentualnym jego skokiem)
            let dist = target - (pos[i] + 2);
            assert!(dist < 128);
            out.extend_from_slice(&[br, dist as u8]);
        }
        out.extend_from_slice(&body[i]);
    }
    code.extend_from_slice(&out);
    code.push(0x4C);
    code.extend_from_slice(&main.to_le_bytes());
    // NMI: zachowaj rejestry, zwiększ licznik, trochę obliczeń
    let nmi = at(&code);
    code.extend_from_slice(&[0x48, 0x8A, 0x48, 0x98, 0x48, 0xE6, 0xFE, 0xA5, 0xFE, 0x65, 0x10, 0x85, 0xFF]);
    code.extend_from_slice(&[0x68, 0xA8, 0x68, 0xAA, 0x68, 0x40]);
    // IRQ: licznik w $FD; potwierdzenie (odczyt $4015) tylko co czwarty raz
    let irq_at = at(&code);
    code.extend_from_slice(&[0x48, 0xE6, 0xFD, 0xA5, 0xFD, 0x29, 0x03, 0xF0, 0x03, 0xAD, 0x15, 0x40, 0x68, 0x40]);
    assert!(code.len() < 0x2000, "program za długi");
    prg[..code.len()].copy_from_slice(&code);
    for b in prg[0x2000..0x3FFA].iter_mut() {
        *b = r.byte();
    }
    prg[0x3FFA..0x3FFC].copy_from_slice(&nmi.to_le_bytes());
    prg[0x3FFC..0x3FFE].copy_from_slice(&org.to_le_bytes());
    prg[0x3FFE..0x4000].copy_from_slice(&irq_at.to_le_bytes());
    let mut rom = b"NES\x1A\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
    rom.extend_from_slice(&prg);
    rom.extend_from_slice(&vec![0u8; 0x2000]);
    rom
}

fn monitor() -> Vec<u8> {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom/monitor.asm");
    let a = maszyna_asm::assemble_file(&p).unwrap_or_else(|e| panic!("{e:?}"));
    a.image(0xE000, 0xFFFF, 0xFF)
}

#[test]
fn random_programs_match_reference() {
    let n: u64 = std::env::var("MASZYNA_NES_RANDOM").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    let frames: usize = std::env::var("MASZYNA_NES_RANDOM_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(40);
    let mon = monitor();
    for seed in 1..=n {
        let data = build_rom(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15), seed % 2 == 0);
        if let Ok(dir) = std::env::var("MASZYNA_NES_RANDOM_DUMP") {
            std::fs::write(format!("{dir}/random{seed}.nes"), &data).unwrap();
        }
        let rom = Rom::parse(&data).unwrap();
        let input = Input::default();
        // wejścia dynamiczne z krótszego przebiegu wzorcowego (śledzenie nie musi pokryć
        // każdego miejsca, w które wraca przerwanie); rozkazy pośrednie sięgające do
        // urządzeń z pełnego (losowy kod zmienia wskaźniki – bez wskazówki taki dostęp
        // jest poprawny, ale nie co do cyklu, co opisuje dokumentacja)
        let mut hints = trace_hints(&rom, frames / 4, &input);
        hints.io_sites = trace_hints(&rom, frames, &input).io_sites;
        let out = translate(&rom, &hints).unwrap_or_else(|e| panic!("ziarno {seed}: {e}"));
        let r = run_reference(&rom, frames, &input, 44100);
        let m = run_machine(&out.disk, &mon, frames, &input, 44100, 4_000_000_000);
        assert!(m.error.is_none(), "ziarno {seed}: {:?}", m.error);
        let rep = compare(&r, &m);
        // przebiegi kończą się na początku VBlank; NMI ostatniej klatki mogło trafić tylko do jednego
        assert!(r.nmis.len().abs_diff(m.nmis.len()) <= 1, "ziarno {seed}: liczba NMI\n{}", rep.text);
        assert!(rep.identical(), "ziarno {seed}:\n{}", rep.text);
        if rep.nmis_compared < frames / 4 {
            eprintln!("ziarno {seed}: program wyłączył NMI ({} NMI)", rep.nmis_compared);
        }
    }
}
