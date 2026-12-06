//! Losowe programy 6502 w kartridżu Atari (wszystkie stabilne rozkazy i tryby
//! adresowania, losowe SED/CLD – tryb dziesiętny), tłumaczone na 6809 i porównywane
//! z emulatorem wzorcowym: stan przy każdym NMI systemu (czas, PC, rejestry, RAM),
//! dostępy do układów i obraz. Obraz GR.0 systemu zabiera cykle procesora (DMA),
//! więc NMI wypada w przypadkowych miejscach pętli.
//!
//! Liczbę programów zmienia MASZYNA_ATARI_RANDOM (domyślnie 6), liczbę klatek
//! MASZYNA_ATARI_RANDOM_FRAMES (domyślnie 40).

use maszyna_atari::cart::Cart;
use maszyna_atari::compare::{compare, run_machine, run_reference, Input};
use maszyna_atari::refatari::trace_hints;
use maszyna_nes::opcodes::{decode, Mnem, Mode};
use maszyna_nes::translate::translate_atari;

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
/// Dane do wypełnienia RAM.
const DATA: u16 = 0xB000;

fn rand_insn(r: &mut Rng, ops: &[u8]) -> Vec<u8> {
    let opc = ops[r.below(ops.len() as u32) as usize];
    let op = decode(opc);
    let mut v = vec![opc];
    match op.mode {
        Mode::Imp | Mode::Acc => {}
        Mode::Imm => v.push(r.byte()),
        // strona zerowa programu: $80-$EF (niżej zmienne systemu)
        Mode::Zp | Mode::Zpx | Mode::Zpy => v.push(0x80 + r.below(0x70) as u8),
        Mode::Abs => {
            let a = match r.below(3) {
                0 => 0x0400 + r.below(0x1000) as u16,
                1 => 0xA000 + r.below(0x2000) as u16, // ROM (zapis ignorowany)
                _ => 0x80 + r.below(0x70) as u16,     // strona zerowa przez adres 16-bit
            };
            v.extend_from_slice(&a.to_le_bytes());
        }
        Mode::Abx | Mode::Aby => {
            let b = match r.below(2) {
                0 => 0x0400 + r.below(0x0F00) as u16,
                _ => 0xA000 + r.below(0x1E00) as u16,
            };
            v.extend_from_slice(&b.to_le_bytes());
        }
        Mode::Izx => v.push(PTRS + 2 * r.below(3) as u8),
        Mode::Izy => v.push(PTRS + 2 * r.below(4) as u8),
        Mode::Ind | Mode::Rel => unreachable!(),
    }
    v
}

/// Kartridż 8 KB: wypełnienie RAM, wskaźniki, pętla z losowym kodem.
fn build_cart(seed: u64) -> Vec<u8> {
    let mut r = Rng(seed | 1);
    // rozkazy: stabilne, bez skoków, stosu, przerwań i (zp,X) – ten sięga przez
    // przypadkowe wskaźniki, także do wektorów systemu
    let ops: Vec<u8> = (0..=255u8)
        .filter(|&o| {
            let op = decode(o);
            op.mnem.is_stable()
                && !op.mnem.is_branch()
                && !matches!(
                    op.mnem,
                    Mnem::Jmp | Mnem::Jsr | Mnem::Rts | Mnem::Rti | Mnem::Brk | Mnem::Pha | Mnem::Pla | Mnem::Php | Mnem::Plp | Mnem::Txs | Mnem::Sei | Mnem::Cli
                )
                && !matches!(op.mode, Mode::Ind | Mode::Izx)
        })
        .collect();
    let mut cart = vec![0xEAu8; 0x2000];
    let mut code: Vec<u8> = Vec::new();
    let org = 0xA000u16;
    let at = |code: &Vec<u8>| org + code.len() as u16;
    code.push(0xD8); // CLD
    // RAM $0400-$13FF i strona zerowa $80-$FF z danych kartridża
    code.extend_from_slice(&[0xA2, 0x00]);
    let l = at(&code);
    for p in 4..0x14u16 {
        let src = DATA + (p % 15) * 0x100;
        code.extend_from_slice(&[0xBD, src as u8, (src >> 8) as u8, 0x9D, 0x00, p as u8]);
    }
    code.extend_from_slice(&[0xE8]);
    let off = i8::try_from(l as i32 - (at(&code) as i32 + 2)).unwrap();
    code.extend_from_slice(&[0xD0, off as u8]);
    code.extend_from_slice(&[0xA2, 0x7F]);
    let l = at(&code);
    code.extend_from_slice(&[0xBD, 0x00, (DATA >> 8) as u8 + 15, 0x95, 0x80, 0xCA]);
    let off = i8::try_from(l as i32 - (at(&code) as i32 + 2)).unwrap();
    code.extend_from_slice(&[0x10, off as u8]);
    // pętla główna; na jej początku wskaźniki od nowa (losowy kod może je zmienić,
    // a skażony wskaźnik pisałby po wektorach systemu)
    let main = at(&code);
    for k in 0..4u8 {
        let p = 0x0400u16 + r.below(0x0E00) as u16;
        code.extend_from_slice(&[0xA9, p as u8, 0x85, PTRS + 2 * k, 0xA9, (p >> 8) as u8, 0x85, PTRS + 2 * k + 1]);
    }
    let mut body: Vec<Vec<u8>> = Vec::new();
    for _ in 0..160 {
        match r.below(20) {
            0 => body.push(vec![0x48, 0x8A, 0x48, 0x68, 0xAA, 0x68]), // PHA TXA PHA PLA TAX PLA
            1 => body.push(vec![0x08, 0x28]),                         // PHP PLP
            2 => body.push(vec![0x08, 0x68, 0x48, 0x28]),             // PHP PLA PHA PLP
            3 => body.push(vec![0x18 + 0x20 * r.below(2) as u8]),     // CLC / SEC
            4 | 5 => body.push(vec![[0xF8, 0xD8][r.below(2) as usize]]), // SED / CLD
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
    let mut pos = vec![0usize; n + 1];
    for i in 0..n {
        pos[i + 1] = pos[i] + branch[i].map_or(0, |_| 2) + body[i].len();
    }
    for i in 0..n {
        if let Some((br, t)) = branch[i] {
            let dist = pos[t] - (pos[i] + 2);
            assert!(dist < 128);
            code.extend_from_slice(&[br, dist as u8]);
        }
        code.extend_from_slice(&body[i]);
    }
    code.push(0x4C);
    code.extend_from_slice(&main.to_le_bytes());
    let init = at(&code);
    code.push(0x60); // RTS
    assert!(code.len() < (DATA - org) as usize, "program za długi");
    cart[..code.len()].copy_from_slice(&code);
    for b in cart[(DATA - org) as usize..0x1FFA].iter_mut() {
        *b = r.byte();
    }
    cart[0x1FFA..0x1FFC].copy_from_slice(&org.to_le_bytes());
    cart[0x1FFC] = 0;
    cart[0x1FFD] = 4;
    cart[0x1FFE..].copy_from_slice(&init.to_le_bytes());
    cart
}

fn monitor() -> Vec<u8> {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom/monitor.asm");
    let a = maszyna_asm::assemble_file(&p).unwrap_or_else(|e| panic!("{e:?}"));
    a.image(0xE000, 0xFFFF, 0xFF)
}

#[test]
fn random_programs_match_reference() {
    let n: u64 = std::env::var("MASZYNA_ATARI_RANDOM").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    let frames: usize = std::env::var("MASZYNA_ATARI_RANDOM_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(40);
    let mon = monitor();
    for seed in 1..=n {
        let data = build_cart(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        if let Ok(dir) = std::env::var("MASZYNA_ATARI_RANDOM_DUMP") {
            std::fs::write(format!("{dir}/random{seed}.rom"), &data).unwrap();
        }
        let cart = Cart::parse(&data).unwrap();
        let input = Input::default();
        // wejścia dynamiczne z krótszego przebiegu (NMI wraca też w miejsca nieoznaczone);
        // rozkazy pośrednie sięgające do układów z pełnego (losowy kod zmienia wskaźniki –
        // bez wskazówki taki dostęp jest poprawny, ale nie co do cyklu)
        let mut hints = trace_hints(Some(cart.clone()), maszyna_atari::os::rom(), frames / 4, &input);
        hints.io_sites = trace_hints(Some(cart.clone()), maszyna_atari::os::rom(), frames, &input).io_sites;
        hints.entries.extend(maszyna_atari::os::entries(maszyna_atari::os::rom()));
        let out = translate_atari(&cart.data, cart.base, maszyna_atari::os::rom(), &hints).unwrap_or_else(|e| panic!("ziarno {seed}: {e}"));
        let r = run_reference(Some(cart), maszyna_atari::os::rom(), frames, &input, 44100);
        let m = run_machine(&out.disk, &mon, frames, &input, 44100, 4_000_000_000);
        assert!(m.error.is_none(), "ziarno {seed}: {:?}", m.error);
        let rep = compare(&r, &m);
        assert!(rep.identical(), "ziarno {seed}:\n{}", rep.text);
        assert!(rep.nmis_compared > frames / 2, "ziarno {seed}: za mało NMI ({})", rep.nmis_compared);
    }
}
