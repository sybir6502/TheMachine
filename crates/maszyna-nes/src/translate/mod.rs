//! Statyczny tłumacz gier NES (kod binarny 6502) na kod binarny 6809 Maszyny.
//!
//! Wejście: plik iNES (mapper 0). Wyjście: obraz dysku startowego Maszyny,
//! który ładuje przetłumaczony program, dane PRG i CHR, włącza kartę NES
//! i uruchamia grę od wektora RESET.
//!
//! Przebieg:
//! 1. [`analysis`] odnajduje kod (od wektorów, po skokach, w tablicach skoków;
//!    opcjonalnie także adresy z przebiegu w emulatorze wzorcowym), dzieli go
//!    na bloki i wylicza żywotność znaczników.
//! 2. [`codegen`] tłumaczy każdy blok na kod 6809 z oknami czasu.
//! 3. Bloki są rozmieszczane w stałych obszarach pamięci i w bankach (strony
//!    przełączane w oknie 3) i asemblowane (maszyna-asm); powstają tablice:
//!    adres NES -> adres 6809 i bank (skoki dynamiczne) oraz adres 6809 ->
//!    adres NES (tryb dokładny).
//!
//! ## Pamięć Maszyny w czasie gry
//!
//! | okno | NROM-128 | NROM-256 |
//! |---|---|---|
//! | 0 `$0000-$3FFF` | RAM NES `$0000-$07FF`, zmienne `$0800`, stos `$0900`, biblioteka, kod stały | to samo |
//! | 1 `$4000-$7FFF` | kod stały | PRG `$8000-$BFFF` |
//! | 2 `$8000-$BFFF` | PRG (16 KB) | PRG `$C000-$FFFF` |
//! | 3 `$C000-$FDFF` | banki kodu | banki kodu |

pub mod analysis;
pub mod codegen;
pub mod interp;
pub mod target;

use crate::ines::Rom;
use analysis::Program;
use codegen::{BlockCode, Gen, GenStats, Line, Variant};
use target::{Banking, Kind, Target};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

pub const RUNTIME: &str = include_str!("runtime.asm");

/// Strony fizyczne (16 KB) Maszyny używane przez grę.
pub const P_LOW: u8 = 8;
pub const P_W1: u8 = 9;
pub const P_W2: u8 = 10;
pub const P_BANK0: u8 = 11;
/// Atari: strona z systemem operacyjnym (obraz `$C000-$FFFF`); banki kodu za nią.
pub const P_OS: u8 = 11;
/// Najwięcej banków kodu (przy 512 KB RAM).
pub const MAX_BANKS: usize = 6;
/// Atari: najwięcej banków kodu (przy 1 MB RAM).
pub const MAX_BANKS_ATARI: usize = 24;

pub const RT_BASE: u16 = 0x0A00;
pub const TRAMP: u16 = 0x3F00;
pub const LOAD_ADDR: u16 = 0x1000;

/// Pierwsza strona banków kodu.
pub fn bank0(t: &Target) -> u8 {
    match t.kind {
        Kind::Nes => P_BANK0,
        Kind::Atari => P_OS + 1,
    }
}

/// NES: strony fizyczne PRG dla $8000-$BFFF i $C000-$FFFF.
pub fn prg_pages(t: &Target) -> [u8; 2] {
    if t.prg_size == 0x4000 {
        [P_W2, P_W2]
    } else {
        [P_W1, P_W2]
    }
}

/// Strony tablic przy `n` bankach kodu.
#[derive(Clone, Copy, Debug)]
pub struct Pages {
    pub banks: usize,
    pub dtab: u8,
    pub ndtab: u8,
    pub dbnk: u8,
    pub ndbnk: u8,
    pub rev: u8,
    pub chr: u8,
    /// Atari, kod w RAM: oczekiwana zawartość stron kodu (64 strony 6502 na stronę
    /// Maszyny), potem mapy bajtów kodu i liczniki niezgodności.
    pub gexp: u8,
    pub gbit: u8,
    /// Atari: plik portu programu.
    pub xpg: u8,
    /// Kartridż z bankami: tablice skoków okna (`wndt` stron na bank z kodem), strony
    /// banku kodu (jedna na bank z kodem), obrazy okna dla banków 1.. (bank 0 – strona
    /// P_W2) i RAM pod wyłączonym kartridżem.
    pub wdt: u8,
    pub wndt: u8,
    pub wdb: u8,
    pub combo: u8,
    pub cram: u8,
    pub total: u8,
    /// Liczba stron bez obcięcia do 255 (sprawdzenie, czy program się mieści).
    pub need: usize,
}

impl Pages {
    /// `atari`: tablice skoków na całe 64 KB (kod także w RAM), `nguard` – strony
    /// kodu w RAM, `nprog` – strony pliku programu.
    pub fn new(bank0: u8, banks: usize, atari: bool, nguard: usize, nprog: usize) -> Pages {
        Self::with_window(bank0, banks, atari, nguard, nprog, Banking::None, 0)
    }

    /// Jak [`Pages::new`], z tablicami okna kartridża z bankami (`wcode` – liczba banków
    /// z kodem; banki bez kodu mają wspólne puste tablice, ostatnie).
    pub fn with_window(bank0: u8, banks: usize, atari: bool, nguard: usize, nprog: usize, w: Banking, wcode: usize) -> Pages {
        let (ndtab, ndbnk) = if atari { (8, 4) } else { (4, 2) };
        let dtab = bank0 + banks as u8;
        let dbnk = dtab + ndtab;
        let rev = dbnk + ndbnk;
        let chr = rev + 1 + banks as u8;
        let gexp = chr + 1;
        let ngexp = nguard.div_ceil(64) as u8;
        let gbit = gexp + ngexp;
        let xpg = gbit + (nguard > 0) as u8;
        let wdt = xpg + nprog as u8;
        let (wb, wn) = match w {
            Banking::None => (0, 0),
            _ => (w.banks(), ((w.window().1 - w.window().0 as u32) / 0x2000) as usize),
        };
        let wt = if wb > 0 { wcode + 1 } else { 0 };
        let wdb = wdt as usize + wt * wn;
        let combo = wdb + wt;
        let cram = combo + wb.saturating_sub(1);
        let need = cram + w.can_disable() as usize;
        let b = |v: usize| v.min(255) as u8;
        Pages { banks, dtab, ndtab, dbnk, ndbnk, rev, chr, gexp, gbit, xpg, wdt, wndt: wn as u8, wdb: b(wdb), combo: b(combo), cram: b(cram), total: b(need), need }
    }
}

/// Najwięcej stron 6502 z kodem w RAM (znaczniki ważności w pamięci karty).
pub const MAX_GUARD: usize = 128;

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Dodatkowe punkty wejścia (cele skoków dynamicznych z przebiegu wzorcowego).
    pub entries: BTreeSet<u16>,
    /// Adresy rozkazów wykonanych w przebiegu wzorcowym.
    pub executed: BTreeSet<u16>,
    /// Rozkazy z adresowaniem pośrednim, które w przebiegu wzorcowym sięgały do urządzeń.
    pub io_sites: BTreeSet<u16>,
    /// Atari: kod ładowany do RAM (adres, bajty – w kolejności ładowania).
    pub ram_code: Vec<(u16, Vec<u8>)>,
    /// Kartridż z bankami: wskazówki przebiegu wzorcowego dla kodu w oknie, według banku.
    pub bank_hints: BTreeMap<usize, BankHints>,
}

/// Wskazówki dla kodu jednego banku kartridża (adresy w oknie przełączanym).
#[derive(Clone, Debug, Default)]
pub struct BankHints {
    pub entries: BTreeSet<u16>,
    pub executed: BTreeSet<u16>,
    pub io_sites: BTreeSet<u16>,
}

pub struct Output {
    /// Obraz dysku startowego.
    pub disk: Vec<u8>,
    /// Źródło 6809 (do wglądu): część stała i banki.
    pub source: String,
    pub stats: Stats,
    /// Wejścia bloków: adres NES -> adres 6809.
    pub entries: BTreeMap<u16, u16>,
    /// Wejścia bloków: adres NES -> strona banku (0 = kod stały).
    pub entry_banks: BTreeMap<u16, u8>,
    /// Symbole części stałej (biblioteka, interpreter) – do diagnostyki.
    pub symbols: BTreeMap<String, u16>,
    /// Najmniejszy RAM Maszyny (KB) potrzebny programowi (`maszyna run --ram`).
    pub ram_kb: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub gen: GenStats,
    pub code_bytes: usize,
    pub runtime_bytes: usize,
    pub windows: usize,
    pub leaders: usize,
    pub idle_loops: usize,
    pub banks: usize,
    pub far_jumps: usize,
    pub pages: usize,
}

/// Obszar kodu: stały (indeks w `fixed`) albo bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Region {
    Fixed(usize),
    Bank(usize),
}

impl Region {
    fn bank(self) -> Option<usize> {
        match self {
            Region::Bank(k) => Some(k),
            _ => None,
        }
    }
}

fn negate(cond: &str) -> &'static str {
    match cond {
        "BPL" => "BMI",
        "BMI" => "BPL",
        "BVC" => "BVS",
        "BVS" => "BVC",
        "BNE" => "BEQ",
        "BEQ" => "BNE",
        "BCC" => "BCS",
        "BCS" => "BCC",
        _ => "BRN",
    }
}

/// Rozmiar linii przy danej decyzji „daleki skok”.
fn line_size(l: &Line, far: bool) -> u16 {
    match (&l.xfer, far) {
        (Some(x), true) => {
            if x.cond.is_some() {
                8
            } else {
                6
            }
        }
        _ => l.size,
    }
}

/// Tłumaczy grę NES. Zwraca obraz dysku i statystyki.
pub fn translate(rom: &Rom, opts: &Options) -> Result<Output, String> {
    rom.check_supported()?;
    let t = Target::nes(rom.prg_image(), rom.prg.len());
    translate_target(&t, Some(rom), opts)
}

/// Tłumaczy program Atari 800: kartridż (`cart` od `base`, może być pusty) i system
/// operacyjny `os` (koniec pod `$FFFF`).
/// Kartridż z bankami (`banking` różne od `None`): `cart` – cały obraz.
pub fn translate_atari(cart: &[u8], base: u16, banking: Banking, os: &[u8], program: &[u8], opts: &Options) -> Result<Output, String> {
    let mut t = if banking == Banking::None { Target::atari(cart, base, os) } else { Target::atari_banked(cart, banking, os) };
    t.program = program.to_vec();
    t.add_ram_code(&opts.ram_code);
    translate_target(&t, None, opts)
}

/// Tłumaczy kod opisany przez `t` (`rom` – dane gry NES: CHR, odbicia).
pub fn translate_target(t0: &Target, rom: Option<&Rom>, opts: &Options) -> Result<Output, String> {
    let atari = t0.is_atari();
    let b0 = bank0(t0);
    let max_banks = if atari { MAX_BANKS_ATARI } else { MAX_BANKS };
    // kod w RAM zmieniany zapisem pod stały adres (np. `STA rozkaz+1`): ten rozkaz
    // wykonuje interpreter, następny staje się wejściem bloku
    let mut tt = t0.clone();
    let mut extra = opts.entries.clone();
    let mut prog = loop {
        let prog = Program::discover(tt.clone(), &extra, &opts.executed, &opts.io_sites);
        let mut owner: HashMap<u16, u16> = HashMap::new();
        for i in prog.insns.values() {
            for k in 0..i.len() {
                let a = i.addr.wrapping_add(k);
                if tt.ram_code[a as usize] {
                    owner.insert(a, i.addr);
                }
            }
        }
        let vol: BTreeSet<u16> = prog
            .insns
            .values()
            .filter(|i| i.op.mnem.writes_mem() && i.op.mode == crate::opcodes::Mode::Abs)
            .filter_map(|i| owner.get(&i.word()).copied())
            .collect();
        if vol.is_empty() {
            break prog;
        }
        for a in vol {
            let i = prog.insns[&a];
            for k in 0..i.len() {
                tt.ram_code[a.wrapping_add(k) as usize] = false;
            }
            extra.insert(i.next());
        }
    };
    // kartridż z bankami: osobny program dla każdego banku (kod w oknie), wejścia –
    // skoki z kodu poza oknem i wskazówki; skoki z banków poza okno – wejścia
    // programu głównego (powtarzane, aż się ustali)
    let mut bank_progs: Vec<Program> = Vec::new();
    if tt.banking != Banking::None {
        let mut main_extra = extra.clone();
        for round in 0.. {
            let into: Vec<u16> = prog.static_targets.iter().copied().filter(|&a| tt.in_window(a)).collect();
            bank_progs = (0..tt.banking.banks())
                .map(|k| {
                    let tk = tt.with_bank(k);
                    let h = opts.bank_hints.get(&k).cloned().unwrap_or_default();
                    let vecs = [0xBFFAu16, 0xBFFE].map(|v| u16::from_le_bytes([tk.read(v), tk.read(v + 1)]));
                    let mut e: BTreeSet<u16> =
                        into.iter().chain(vecs.iter()).copied().filter(|&a| Program::looks_like_code(&tk, a)).collect();
                    e.extend(h.entries.iter().copied());
                    Program::discover(tk, &e, &h.executed, &h.io_sites)
                })
                .collect();
            let n0 = main_extra.len();
            for p in &bank_progs {
                main_extra.extend(p.static_targets.iter().copied().filter(|&a| !tt.in_window(a) && tt.is_code(a)));
            }
            if main_extra.len() == n0 || round == 8 {
                break;
            }
            prog = Program::discover(tt.clone(), &main_extra, &opts.executed, &opts.io_sites);
        }
    }
    // banki z kodem: numer kompletu tablic okna (bez kodu – wspólny pusty komplet)
    let wcode = bank_progs.iter().filter(|p| !p.insns.is_empty()).count();
    let mut wslot: Vec<usize> = Vec::new();
    for p in &bank_progs {
        let n = wslot.iter().filter(|&&s| s < wcode).count();
        wslot.push(if p.insns.is_empty() { wcode } else { n });
    }
    let t = &tt;
    // strony kodu w RAM: znaczniki ważności i oczekiwana zawartość
    let mut code_byte = vec![false; 0x10000];
    for i in prog.insns.values() {
        for k in 0..i.len() {
            let a = i.addr.wrapping_add(k) as usize;
            if t.ram_code[a] {
                code_byte[a] = true;
            }
        }
    }
    let guard_pages: BTreeSet<u8> = (0..0x10000).filter(|&a| code_byte[a]).map(|a| (a >> 8) as u8).collect();
    if guard_pages.len() > MAX_GUARD {
        return Err(format!("kod w RAM zajmuje {} stron po 256 B (najwięcej {MAX_GUARD})", guard_pages.len()));
    }
    prog.guard_slots = guard_pages.iter().enumerate().map(|(k, &p)| (p, k as u8)).collect();
    // strona ważna na starcie, gdy jej bajty kodu są zerami (RAM po włączeniu)
    prog.guard_init = guard_pages.iter().map(|&p| (0..256usize).any(|lo| code_byte[(p as usize) << 8 | lo] && t.image[(p as usize) << 8 | lo] != 0) as u8).collect();
    let nguard = guard_pages.len();
    let nprog = t.program.len().div_ceil(0x4000);

    // warianty wejść dla skoków warunkowych; kod każdej przestrzeni (program główny,
    // banki kartridża)
    let mut blocks: Vec<BlockCode> = Vec::new();
    let mut bspace: Vec<usize> = Vec::new();
    let mut gstats = GenStats::default();
    for (sp, p) in std::iter::once(&prog).chain(bank_progs.iter()).enumerate() {
        let variants = entry_variants(p);
        let mut gen = Gen::new(p, &variants);
        for &l in &p.leaders {
            blocks.push(gen.block(l));
            bspace.push(sp);
        }
        gstats.add(&gen.stats);
    }
    if let Ok(path) = std::env::var("MASZYNA_NES_DUMP") {
        let mut d = String::new();
        for b in &blocks {
            for l in &b.lines {
                let _ = writeln!(d, "{:3} {}", l.size, l.text);
            }
        }
        let _ = std::fs::write(path, d);
    }
    let block_idx: HashMap<(usize, u16), usize> = blocks.iter().enumerate().map(|(i, b)| ((bspace[i], b.addr), i)).collect();

    // biblioteka: rozmiar (asemblacja próbna)
    let rt_probe = runtime_source(t, rom, &prog, Pages::with_window(b0, 1, atari, nguard, nprog, t.banking, wcode), &[0; 64], &wslot);
    let rt = maszyna_asm::assemble(&rt_probe).map_err(asm_err)?;
    let rt_end = rt.symbol("RT_END").ok_or("brak RT_END")?;
    let lib_limit = if atari { 0xF400u32 } else { TRAMP as u32 - 0x40 };
    if rt_end as u32 > lib_limit {
        return Err(format!("biblioteka za duża (koniec ${rt_end:04X})"));
    }
    // obszary kodu: stałe (NES) i banki w oknie 3 (Atari: za biblioteką, która
    // leży w każdym banku pod tym samym adresem)
    let mut fixed: Vec<(u16, u16)> = Vec::new();
    if !atari {
        fixed.push((rt_end, TRAMP));
        if t.prg_size == 0x4000 {
            fixed.push((0x4000, 0x8000));
        }
    }
    let bank_range = if atari { (rt_end, 0xFC00) } else { (0xC000, 0xFE00) };
    let first_region = if fixed.is_empty() { Region::Bank(0) } else { Region::Fixed(0) };
    let range = |r: Region| match r {
        Region::Fixed(i) => fixed[i],
        Region::Bank(_) => bank_range,
    };

    // rozmieszczenie: powtarzane, aż decyzje o dalekich skokach się ustalą
    let mut far: HashSet<(usize, usize)> = HashSet::new();
    let mut placement: Vec<(Region, u16)> = Vec::new();
    let mut dropped: HashSet<usize> = HashSet::new();
    let mut allow_drop = true;
    for iter in 0..40 {
        let size_of = |bi: usize, dropped: &HashSet<usize>| -> u32 {
            let b = &blocks[bi];
            let n = b.lines.len();
            b.lines
                .iter()
                .enumerate()
                .map(|(li, l)| if dropped.contains(&bi) && li + 1 == n { 0 } else { line_size(l, far.contains(&(bi, li))) as u32 })
                .sum()
        };
        let mut new_place: Vec<(Region, u16)> = Vec::with_capacity(blocks.len());
        let mut new_dropped: HashSet<usize> = HashSet::new();
        let mut region = first_region;
        let mut pc = range(region).0;
        for bi in 0..blocks.len() {
            // czy poprzedni blok przechodzi wprost do tego (jego końcowy JMP do pominięcia)?
            let mut can_drop = false;
            if allow_drop && bi > 0 {
                let p = &blocks[bi - 1];
                let n = p.lines.len();
                if p.fall_jmp
                    && bspace[bi - 1] == bspace[bi]
                    && p.falls_to == Some(blocks[bi].addr)
                    && p.lines.last().is_some_and(|l| l.xfer.is_some())
                    && !far.contains(&(bi - 1, n - 1))
                {
                    can_drop = true;
                }
            }
            let mut d2 = new_dropped.clone();
            if can_drop {
                d2.insert(bi - 1);
            }
            let size = size_of(bi, &d2);
            let start = if can_drop { pc - 3 } else { pc };
            if start as u32 + size <= range(region).1 as u32 {
                if can_drop {
                    new_dropped.insert(bi - 1);
                }
                new_place.push((region, start));
                pc = start + size as u16;
                continue;
            }
            // następny obszar
            region = match region {
                Region::Fixed(i) if i + 1 < fixed.len() => Region::Fixed(i + 1),
                Region::Fixed(_) => Region::Bank(0),
                Region::Bank(k) => Region::Bank(k + 1),
            };
            if region.bank().is_some_and(|k| k >= max_banks) {
                let total: u32 = (0..blocks.len()).map(|bi| size_of(bi, &new_dropped)).sum();
                return Err(format!(
                    "kod nie mieści się w {max_banks} bankach pamięci Maszyny ({} rozkazów 6502, {} bloków, {total} B kodu 6809)",
                    gstats.insns,
                    blocks.len()
                ));
            }
            pc = range(region).0;
            let size = size_of(bi, &new_dropped);
            if pc as u32 + size > range(region).1 as u32 {
                return Err(format!("blok {:04X} większy niż obszar pamięci", blocks[bi].addr));
            }
            new_place.push((region, pc));
            pc += size as u16;
        }
        // dalekie skoki: cel w banku, źródło w innym obszarze
        let mut changed = new_place != placement || new_dropped != dropped;
        for (bi, b) in blocks.iter().enumerate() {
            let src = new_place[bi].0;
            for (li, l) in b.lines.iter().enumerate() {
                if let Some(x) = &l.xfer {
                    let dst = new_place[block_idx[&(bspace[bi], x.block)]].0;
                    if dst.bank().is_some() && dst != src && far.insert((bi, li)) {
                        changed = true;
                    }
                }
            }
        }
        placement = new_place;
        dropped = new_dropped;
        if !changed {
            break;
        }
        if iter == 30 {
            allow_drop = false;
        }
        if iter == 39 {
            return Err("rozmieszczenie kodu nie ustala się".into());
        }
    }
    let nbanks = placement.iter().filter_map(|p| p.0.bank()).max().map_or(0, |k| k + 1);
    let pages = Pages::with_window(b0, nbanks, atari, nguard, nprog, t.banking, wcode);
    if !atari && pages.total > 32 {
        return Err(format!("za dużo banków kodu ({nbanks})"));
    }

    // adresy etykiet (z rozmiarów linii) – do odwołań między asemblacjami
    let mut labels: HashMap<String, (Region, u16)> = HashMap::new();
    let mut rendered: Vec<Vec<String>> = Vec::with_capacity(blocks.len());
    let mut far_jumps = 0;
    let mut uniq = 0;
    let mut code_bytes = 0usize;
    for (bi, b) in blocks.iter().enumerate() {
        let (region, start) = placement[bi];
        let mut pc = start;
        let n = b.lines.len();
        let mut out = Vec::with_capacity(n + 4);
        for (li, l) in b.lines.iter().enumerate() {
            if dropped.contains(&bi) && li + 1 == n {
                continue;
            }
            if !l.text.starts_with(' ') && !l.text.starts_with(';') {
                let name = l.text.split_whitespace().next().unwrap().to_string();
                labels.insert(name, (region, pc));
            }
            let is_far = far.contains(&(bi, li));
            match (&l.xfer, is_far) {
                (Some(x), true) => {
                    far_jumps += 1;
                    let page = b0 as usize + placement[block_idx[&(bspace[bi], x.block)]].0.bank().unwrap();
                    if let Some(c) = x.cond {
                        uniq += 1;
                        let skip = format!("F{uniq}");
                        out.push(format!("        {} {skip}", negate(c)));
                        out.push("        JSR RT_FAR".into());
                        out.push(format!("        FCB {page}"));
                        out.push(format!("        FDB {}", x.label));
                        out.push(skip);
                    } else {
                        out.push("        JSR RT_FAR".into());
                        out.push(format!("        FCB {page}"));
                        out.push(format!("        FDB {}", x.label));
                    }
                }
                _ => out.push(l.text.clone()),
            }
            pc += line_size(l, is_far);
        }
        code_bytes += (pc - start) as usize;
        rendered.push(out);
    }

    // część stała: biblioteka, kod stały, trampolina
    let mut revn = [0u16; 64];
    for (bi, b) in blocks.iter().enumerate() {
        let set = placement[bi].0.bank().map_or(0, |k| k + 1);
        revn[set] += b.revs.len() as u16;
    }
    let mut main_src = runtime_source(t, rom, &prog, pages, &revn, &wslot);
    main_src.push('\n');
    for bi in 0..blocks.len() {
        if let (Region::Fixed(_), a) = placement[bi] {
            let _ = writeln!(main_src, "        ORG ${a:04X}");
            for l in &rendered[bi] {
                main_src.push_str(l);
                main_src.push('\n');
            }
        }
    }
    if !atari {
        main_src.push_str(&trampoline_source());
    }
    // etykiety w bankach widziane z części stałej
    let mut extern_defs = String::new();
    for (name, (reg, a)) in &labels {
        if reg.bank().is_some() && name.starts_with('L') {
            let _ = writeln!(extern_defs, "{name} EQU ${a:04X}");
        }
    }
    let main = maszyna_asm::assemble(&format!("{main_src}\n{extern_defs}")).map_err(asm_err)?;

    // banki: każdy osobno, z symbolami części stałej
    let mut common = String::new();
    for (name, a) in &main.symbols {
        let in_bank = labels.get(name).is_some_and(|(r, _)| r.bank().is_some());
        let local = name.starts_with('W') || name.starts_with('Z') || name.starts_with('F');
        if !in_bank && !(local && labels.contains_key(name)) {
            let _ = writeln!(common, "{name} EQU ${a:04X}");
        }
    }
    let mut bank_asm = Vec::new();
    let mut sources = vec![main_src];
    for k in 0..nbanks {
        let mut src = String::new();
        for bi in 0..blocks.len() {
            if placement[bi].0 == Region::Bank(k) {
                let _ = writeln!(src, "        ORG ${:04X}", placement[bi].1);
                for l in &rendered[bi] {
                    src.push_str(l);
                    src.push('\n');
                }
            }
        }
        let mut ext = String::new();
        for (name, (reg, a)) in &labels {
            if reg.bank().is_some_and(|j| j != k) && name.starts_with('L') {
                let _ = writeln!(ext, "{name} EQU ${a:04X}");
            }
        }
        let full = format!("{src}\n{common}\n{ext}");
        let a = maszyna_asm::assemble(&full).map_err(|e| format!("bank {k}: {}", asm_err(e)))?;
        sources.push(format!("; ===== bank {k} (strona {}) =====\n{src}", b0 as usize + k));
        bank_asm.push(a);
    }
    let sym = |name: &str, reg: Region| -> Option<u16> {
        match reg {
            Region::Fixed(_) => main.symbol(name),
            Region::Bank(k) => bank_asm[k].symbol(name),
        }
    };

    // kontrola: adresy etykiet zgodne z wyliczonymi z rozmiarów
    for (name, (reg, a)) in &labels {
        if name.starts_with('L') || name.starts_with('W') {
            let s = sym(name, *reg).ok_or_else(|| format!("brak etykiety {name}"))?;
            if s != *a {
                return Err(format!("rozmiar kodu źle oszacowany przy {name} (${s:04X} zamiast ${a:04X})"));
            }
        }
    }

    // tablice skoków dynamicznych: adres 6809 i bank dla każdego adresu NES $8000-$FFFF
    let tbase = if atari { 0 } else { 0x8000 };
    let mut dtab = vec![0u8; pages.ndtab as usize * 0x4000];
    let mut dbnk = vec![0u8; pages.ndbnk as usize * 0x4000];
    let wn = pages.wndt as usize;
    let wt = if t.banking != Banking::None { wcode + 1 } else { 0 };
    let mut wdt = vec![0u8; wt * wn * 0x4000];
    let mut wdb = vec![0u8; wt * 0x4000];
    let mut entries = BTreeMap::new();
    let mut entry_banks = BTreeMap::new();
    for (bi, b) in blocks.iter().enumerate() {
        let l = b.addr;
        let (reg, _) = placement[bi];
        let sp = bspace[bi];
        let a = sym(&codegen::entry_label(l, &codegen::space_suffix(sp.checked_sub(1))), reg).unwrap();
        let page = reg.bank().map_or(0, |k| b0 + k as u8);
        if sp == 0 {
            let i = (l as usize - tbase) * 2;
            dtab[i..i + 2].copy_from_slice(&a.to_be_bytes());
            dbnk[l as usize - tbase] = page;
            entries.insert(l, a);
            entry_banks.insert(l, page);
        } else {
            let o = l as usize - 0x8000;
            let slot = wslot[sp - 1];
            let i = slot * wn * 0x4000 + 2 * o;
            wdt[i..i + 2].copy_from_slice(&a.to_be_bytes());
            wdb[slot * 0x4000 + o] = page;
        }
    }
    // tablice odwrotne (adres za oknem czasu -> adres NES, zaległe cykle), osobno dla
    // części stałej i każdego banku
    let mut sets: Vec<Vec<(u16, u16, u8)>> = vec![Vec::new(); nbanks + 1];
    let mut windows = 0;
    for (bi, b) in blocks.iter().enumerate() {
        let (reg, _) = placement[bi];
        let set = reg.bank().map_or(0, |k| k + 1);
        for r in &b.revs {
            let a = sym(&r.label, reg).ok_or_else(|| format!("brak etykiety {}", r.label))?;
            sets[set].push((a, r.pc, r.pending));
            windows += 1;
        }
    }
    let mut rev_pages = Vec::new();
    for s in sets.iter_mut() {
        s.sort();
        let n = s.len();
        if 5 * n > 0x4000 {
            return Err(format!("za dużo okien czasu w jednym obszarze ({n})"));
        }
        let mut p = vec![0u8; 0x4000];
        for (i, (a, pc, pend)) in s.iter().enumerate() {
            p[2 * i..2 * i + 2].copy_from_slice(&a.to_be_bytes());
            p[2 * n + 2 * i..2 * n + 2 * i + 2].copy_from_slice(&pc.to_be_bytes());
            p[4 * n + i] = *pend;
        }
        rev_pages.push(p);
    }

    // strony
    let page_of = |asm: &maszyna_asm::Assembly, from: u16| -> Vec<u8> {
        (from as usize..from as usize + 0x4000).map(|a| asm.mem[a].unwrap_or(0)).collect()
    };
    let check_empty = |asm: &maszyna_asm::Assembly, from: usize, to: usize, what: &str| -> Result<(), String> {
        if let Some(a) = (from..to).find(|&a| asm.mem[a].is_some()) {
            return Err(format!("kod w obszarze {what} (${a:04X})"));
        }
        Ok(())
    };
    let mut pages_out: Vec<(u8, Vec<u8>)> = Vec::new();
    if atari {
        // pamięć Atari: RAM (zera), kartridż pod swoimi adresami, system w osobnej stronie
        check_empty(&main, 0x0000, 0xC000, "pamięci Atari")?;
        check_empty(&main, rt_end as usize, 0x10000, "banków")?;
        let img = |a: usize| if t.rom[a] { t.image[a] } else { 0 };
        for (k, p) in [P_LOW, P_W1, P_W2].iter().enumerate() {
            pages_out.push((*p, (k * 0x4000..(k + 1) * 0x4000).map(img).collect()));
        }
        // system: surowy obraz ($FF poza ROM, jak pusta szyna)
        pages_out.push((P_OS, t.image[0xC000..].to_vec()));
        let lib = page_of(&main, 0xC000);
        for (k, a) in bank_asm.iter().enumerate() {
            check_empty(a, 0xFC00, 0x10000, "karty Atari")?;
            check_empty(a, 0x0000, rt_end as usize, "poza bankiem")?;
            let mut p = page_of(a, 0xC000);
            p[..(rt_end - 0xC000) as usize].copy_from_slice(&lib[..(rt_end - 0xC000) as usize]);
            pages_out.push((b0 + k as u8, p));
        }
    } else {
        let rom = rom.ok_or("brak danych gry NES")?;
        pages_out.push((P_LOW, page_of(&main, 0x0000)));
        if t.prg_size == 0x4000 {
            check_empty(&main, 0x8000, 0x10000, "PRG i banków")?;
            pages_out.push((P_W1, page_of(&main, 0x4000)));
            pages_out.push((P_W2, rom.prg.clone()));
        } else {
            check_empty(&main, 0x4000, 0x10000, "PRG i banków")?;
            pages_out.push((P_W1, rom.prg[..0x4000].to_vec()));
            pages_out.push((P_W2, rom.prg[0x4000..].to_vec()));
        }
        for (k, a) in bank_asm.iter().enumerate() {
            check_empty(a, 0xFE00, 0x10000, "urządzeń")?;
            check_empty(a, 0x0000, 0xC000, "poza bankiem")?;
            pages_out.push((b0 + k as u8, page_of(a, 0xC000)));
        }
    }
    for (k, c) in dtab.chunks(0x4000).enumerate() {
        pages_out.push((pages.dtab + k as u8, c.to_vec()));
    }
    for (k, c) in dbnk.chunks(0x4000).enumerate() {
        pages_out.push((pages.dbnk + k as u8, c.to_vec()));
    }
    // kartridż z bankami: tablice skoków okna, obrazy okna dla banków 1.., RAM pod kartridżem
    if t.banking != Banking::None {
        for (k, c) in wdt.chunks(0x4000).enumerate() {
            pages_out.push((pages.wdt + k as u8, c.to_vec()));
        }
        for (k, c) in wdb.chunks(0x4000).enumerate() {
            pages_out.push((pages.wdb + k as u8, c.to_vec()));
        }
        for k in 1..t.banking.banks() {
            pages_out.push((pages.combo + k as u8 - 1, t.banking.view(&t.cart_data, k)));
        }
        if t.banking.can_disable() {
            pages_out.push((pages.cram, vec![0; 0x4000]));
        }
    }
    // kod w RAM: oczekiwane strony (slot k: strona gexp + k/64, od (k%64)*256),
    // mapy bajtów kodu (od 32*k) i liczniki niezgodności (od $1000+2k; RAM na
    // starcie jest wyzerowany)
    if nguard > 0 {
        let mut exp = vec![0u8; nguard.div_ceil(64) * 0x4000];
        let mut bit = vec![0u8; 0x4000];
        for (&p, &k) in &prog.guard_slots {
            let k = k as usize;
            for lo in 0..256usize {
                let a = (p as usize) << 8 | lo;
                exp[k * 256 + lo] = t.image[a];
                if code_byte[a] {
                    bit[k * 32 + lo / 8] |= 1 << (lo % 8);
                }
            }
            let bad = (0..256usize).filter(|&lo| code_byte[(p as usize) << 8 | lo] && t.image[(p as usize) << 8 | lo] != 0).count() as u16;
            bit[0x1000 + 2 * k..0x1000 + 2 * k + 2].copy_from_slice(&bad.to_be_bytes());
        }
        for (k, c) in exp.chunks(0x4000).enumerate() {
            pages_out.push((pages.gexp + k as u8, c.to_vec()));
        }
        pages_out.push((pages.gbit, bit));
    }
    for (k, p) in rev_pages.into_iter().enumerate() {
        pages_out.push((pages.rev + k as u8, p));
    }
    // Atari: plik programu (port karty) za wszystkimi tablicami
    for (k, c) in t.program.chunks(0x4000).enumerate() {
        let mut p = c.to_vec();
        p.resize(0x4000, 0);
        pages_out.push((pages.xpg + k as u8, p));
    }
    if let Some(rom) = rom.filter(|r| !r.chr.is_empty()) {
        let mut c = rom.chr.clone();
        c.resize(0x4000, 0);
        pages_out.push((pages.chr, c));
    }
    let start = if atari { Start::Atari { bank0: b0, tramp: main.symbol("TRAMP").ok_or("brak TRAMP")? } } else { Start::Nes };
    let need = pages.total;
    if atari && pages.need > 255 {
        return Err(format!("program nie mieści się w pamięci Maszyny (4 MB; potrzeba {} stron po 16 KB)", pages.need));
    }
    let disk = build_disk(&pages_out, need, start)?;
    let ram_kb = (need as usize * 16).max(if atari { 1024 } else { 512 });

    let stats = Stats {
        gen: gstats,
        code_bytes,
        runtime_bytes: (rt_end - t.rt_base) as usize,
        windows,
        leaders: blocks.len(),
        idle_loops: prog.idle.len(),
        banks: nbanks,
        far_jumps,
        pages: pages_out.len(),
    };
    let symbols = main.symbols.iter().map(|(k, v)| (k.clone(), *v)).collect();
    Ok(Output { disk, source: sources.join("\n"), stats, entries, entry_banks, symbols, ram_kb })
}

fn asm_err(e: Vec<maszyna_asm::AsmError>) -> String {
    let mut s = String::from("błąd asemblacji:\n");
    for x in e.iter().take(10) {
        let _ = writeln!(s, "  {x}");
    }
    s
}

/// Źródło biblioteki z parametrami, interpreterem i tablicami odwzorowań.
fn runtime_source(t: &Target, rom: Option<&Rom>, prog: &Program, pages: Pages, revn: &[u16], wslot: &[usize]) -> String {
    let atari = t.is_atari();
    // Atari: zmienne i stos w pamięci karty $FC00-$FDFF (wspólnej dla banków)
    let stack = if atari { 0xFE00 } else { 0x0A00 };
    let io = if atari { IO_ATARI } else { IO_NES };
    let mut s = RUNTIME
        .replace("{IO}", io)
        .replace("{LOOKUP}", if atari { "" } else { LOOKUP_NES })
        .replace("{MWGUARD}", if atari { "        LDX #CODEPG\n        LDB R_EA\n        ABX\n        LDB ,X\n        LBNE MWR_G\n" } else { "" })
        .replace("{WLOOKUP}", &window_lookup(t))
        .replace("{WIOWR}", &window_iowr(t))
        .replace("{WROUT}", &window_routines(t, pages, wslot))
        .replace("{RB}", &format!("${:04X}", t.rb))
        .replace("{STACK}", &format!("${stack:04X}"))
        .replace("{DTABPG}", &pages.dtab.to_string())
        .replace("{DBNKPG}", &pages.dbnk.to_string())
        .replace("{REVPG}", &pages.rev.to_string())
        .replace("{BANK0PG}", &bank0(t).to_string())
        .replace("{PRGW2}", &P_W2.to_string())
        .replace("{RTBASE}", &format!("${:04X}", t.rt_base))
        .replace("{RESET}", &format!("${:04X}", prog.vectors[1]))
        .replace("{IRQ}", &format!("${:04X}", prog.vectors[2]));
    // zestawy tablic odwrotnych: kod stały + każdy możliwy bank (stały rozmiar biblioteki)
    let sets = if atari { MAX_BANKS_ATARI + 1 } else { 16 };
    let rn: Vec<String> = (0..sets).map(|k| format!("${:04X}", revn.get(k).copied().unwrap_or(0))).collect();
    for c in rn.chunks(16) {
        if c.as_ptr() == rn.as_ptr() {
            let _ = writeln!(s, "REVNT   FDB {}", c.join(","));
        } else {
            let _ = writeln!(s, "        FDB {}", c.join(","));
        }
    }
    if atari {
        let n = t.program.len().div_ceil(0x4000);
        let last = if n == 0 { 1 } else { t.program.len() - (n - 1) * 0x4000 };
        s.push_str(&atari_setup(pages.xpg, n, last));
        // kod w RAM: strona -> numer znacznika + 1 (0 = bez kodu), znaczniki na starcie
        let _ = writeln!(s, "GEXPPG  EQU {}\nGBITPG  EQU {}\nGFLAGS  EQU ${:04X}", pages.gexp, pages.gbit, t.rb + 0x80);
        s.push_str("CODEPG\n");
        for row in 0..16u16 {
            let v: Vec<String> = (0..16u16).map(|c| format!("${:02X}", prog.guard_slots.get(&((row * 16 + c) as u8)).map_or(0, |&k| k + 1))).collect();
            let _ = writeln!(s, "        FCB {}", v.join(","));
        }
        s.push_str("GINIT\n");
        let init: Vec<String> = (0..MAX_GUARD).map(|k| format!("${:02X}", prog.guard_init.get(k).copied().unwrap_or(0))).collect();
        for c in init.chunks(16) {
            let _ = writeln!(s, "        FCB {}", c.join(","));
        }
    } else {
        s.push_str(&card_setup(t, rom.expect("dane gry NES"), pages));
    }
    s.push_str(&interp::generate(t.decimal()));
    // odwzorowania stron 6502 -> 6809 (odczyt, zapis); $FF = urządzenie/ROM
    for (name, f) in [("RDMAP", 0), ("WRMAP", 1)] {
        s.push_str(name);
        s.push('\n');
        for row in 0..16u16 {
            let v: Vec<String> = (0..16u16)
                .map(|c| {
                    let h = row * 16 + c;
                    format!("${:02X}", if f == 0 { t.rdmap(h) } else { t.wrmap(h) })
                })
                .collect();
            let _ = writeln!(s, "        FCB {}", v.join(","));
        }
    }
    s.push_str("RT_END\n");
    s
}

/// Warianty wejść bloków: skok warunkowy wykonany (+1 lub +2 cykle), pętle czekania.
fn entry_variants(prog: &Program) -> BTreeMap<u16, BTreeSet<Variant>> {
    let mut variants: BTreeMap<u16, BTreeSet<Variant>> = BTreeMap::new();
    for i in prog.insns.values() {
        // JMP zamykający pętlę czekania wchodzi wariantem bez kary, z przewijaniem czasu
        if i.op.mnem == crate::opcodes::Mnem::Jmp {
            if let Some(&(p, st)) = prog.idle.get(&i.addr) {
                variants.entry(i.word()).or_default().insert(Variant { penalty: 0, idle: Some((p as u8, st)) });
            }
        }
        if i.op.mnem.is_branch() {
            let t = i.branch_target();
            if prog.leaders.contains(&t) {
                let pen = 1 + ((i.next() & 0xFF00) != (t & 0xFF00)) as u8;
                let idle = prog.idle.get(&i.addr).map(|&(p, st)| (p as u8, st));
                variants.entry(t).or_default().insert(Variant { penalty: pen, idle });
            }
        }
    }
    variants
}

/// LOOKUP: adres w oknie kartridża z bankami – tablice bieżącego banku.
fn window_lookup(t: &Target) -> String {
    if t.banking == Banking::None {
        return String::new();
    }
    let hi = (t.banking.window().1 >> 8) as u8;
    format!("        CMPA #$80
        BLO LKW0
        CMPA #${hi:02X}
        LBLO LKW
LKW0
")
}

/// IOWR: `$D5xx` przełącza bank, zapis pod `$8000-$BFFF` (ROM kartridża) trafia
/// do RAM, gdy kartridż jest wyłączony.
fn window_iowr(t: &Target) -> String {
    if t.banking == Banking::None {
        return String::new();
    }
    "        CMPA #$D5
        LBEQ IOWR_C
        CMPA #$C0
        LBLO IOWR_R
".into()
}

/// Procedury i tablice kartridża z bankami: RT_CCTL (B = wartość zapisana pod
/// `$D5xx`) włącza w oknie 2 obraz banku (i stronę DMA karty), LOOKUP w oknie.
fn window_routines(t: &Target, pages: Pages, wslot: &[usize]) -> String {
    let w = t.banking;
    if w == Banking::None {
        return String::new();
    }
    let nb = w.banks();
    let mut s = String::new();
    let _ = writeln!(s, "IOWR_C  LDB 1,S
        JSR RT_CCTL
        PULS D,X,PC");
    let _ = writeln!(s, "IOWR_R  TST R_CBANK
        BPL IOWR_RX
        LDB 1,S
        STB ,X
IOWR_RX PULS D,X,PC");
    s.push_str("RT_CCTL PSHS D,X
");
    if w.can_disable() {
        s.push_str("        TSTB
        BMI CCT_OFF
");
    }
    let _ = writeln!(s, "        ANDB #${:02X}
        STB R_CBANK
        LDX #CBPG
        ABX
        LDA ,X", nb - 1);
    s.push_str("CCT_S   STA R_W2
        STA MMU2
        STA $FF92
        PULS D,X,PC
");
    if w.can_disable() {
        let _ = writeln!(s, "CCT_OFF LDA #$FF
        STA R_CBANK
        LDA #{}
        BRA CCT_S", pages.cram);
    }
    s.push_str(
        "LKW     LDB R_CBANK
        LBMI LK_NONE
        LDX #WDT
        ABX
        LDA R_LKO
        ANDA #$7F
                 LSRA
        LSRA
        LSRA
        LSRA
        LSRA
        ADDA ,X
        STA MMU2
                 LDD R_LKO
        ASLB
        ROLA
        ANDA #$3F
        ORA #$80
        TFR D,X
        LDX ,X
                 LBEQ LK_FIX
        PSHS X
        LDX #WDB
        LDB R_CBANK
        ABX
        LDA ,X
        STA MMU2
                 LDD R_LKO
        ANDA #$3F
        ORA #$80
        TFR D,X
        LDB ,X
        STB MMU3
        PULS X
        JMP LK_FIX
",
    );
    let table = |s: &mut String, name: &str, f: &dyn Fn(usize) -> usize| {
        s.push_str(name);
        s.push('\n');
        let v: Vec<String> = (0..nb).map(|k| format!("${:02X}", f(k))).collect();
        for c in v.chunks(16) {
            let _ = writeln!(s, "        FCB {}", c.join(","));
        }
    };
    table(&mut s, "WDT", &|k| pages.wdt as usize + wslot[k] * pages.wndt as usize);
    table(&mut s, "WDB", &|k| pages.wdb as usize + wslot[k]);
    table(&mut s, "CBPG", &|k| if k == 0 { P_W2 as usize } else { pages.combo as usize + k - 1 });
    s
}

const IO_NES: &str = include_str!("io_nes.asm");
const IO_ATARI: &str = include_str!("io_atari.asm");
const LOOKUP_NES: &str = include_str!("lookup_nes.asm");

/// Ustawienie karty NES (wywoływane z trampoliny przed startem gry).
fn card_setup(t: &Target, rom: &Rom, pages: Pages) -> String {
    let p = prg_pages(t);
    let cfg = 1 | ((rom.chr_ram() as u8) << 1) | (rom.mirroring << 2);
    let chr = if rom.chr_ram() { String::new() } else { format!("        LDA #{}\n        STA $FF8F\n", pages.chr) };
    format!(
        "CARDSET LDA #{P_LOW}\n        STA $FF90\n        LDA #{}\n        STA $FF91\n        LDA #{}\n        STA $FF92\n\
         \x20       LDA #{cfg}\n        STA $FF88\n{chr}\
         \x20       LDD #PRECISE\n        STA $FF8A\n        STB $FF8B\n        LDA #$A5\n        STA $FF8E\n        RTS\n",
        p[0], p[1]
    )
}

/// Atari: rejestry układów w przestrzeni Maszyny, ustawienie karty Atari i trampolina
/// (w bibliotece, czyli w każdym banku pod tym samym adresem). Program ładujący włącza
/// bank 0 w oknie 3 i skacze do TRAMP, która przełącza okna 0-2 na pamięć Atari.
fn atari_setup(xpg0: u8, xpgn: usize, xlast: usize) -> String {
    use target::{ATARI_ANTIC, ATARI_GTIA, ATARI_PIA, ATARI_POKEY, ATARI_XPORT};
    format!(
        "AGTIA   EQU ${ATARI_GTIA:04X}\nAPOKEY  EQU ${ATARI_POKEY:04X}\nAANTIC  EQU ${ATARI_ANTIC:04X}\nAPIA    EQU ${ATARI_PIA:04X}\nAXPORT  EQU ${ATARI_XPORT:04X}\nOSPG    EQU {P_OS}\n\
         XPG0    EQU {xpg0}\nXPGN    EQU {xpgn}\nXLAST   EQU {xlast}\n\
         CARDSET CLR R_CBANK\n        LDA #$A5\n        STA $FF8D\n        LDB #XPG0\n\
         XLD1    CMPB #XPG0+XPGN\n        BEQ XLD9\n        STB $FF0A\n        LDX #$8000\n        LDY #$4000\n\
         \x20       CMPB #XPG0+XPGN-1\n        BNE XLD2\n        LDY #XLAST\n\
         XLD2    LDA ,X+\n        STA $FF8F\n        LEAY -1,Y\n        BNE XLD2\n        INCB\n        BRA XLD1\n\
         XLD9    LDA #{P_W2}\n        STA $FF0A\n\
         \x20       LDA #{P_LOW}\n        STA $FF90\n        LDA #{P_W1}\n        STA $FF91\n        LDA #{P_W2}\n        STA $FF92\n\
         \x20       LDA #{P_OS}\n        STA $FF93\n        LDA #1\n        STA $FF88\n\
         \x20       LDD #PRECISE\n        STA $FF8A\n        STB $FF8B\n        LDA #$A5\n        STA $FF8E\n\
         \x20       LDX #GINIT\n        LDY #GFLAGS\nGI1     LDA ,X+\n        STA ,Y+\n        CMPX #GINIT+{MAX_GUARD}\n        BNE GI1\n        RTS\n\
         TRAMP   LDA #{P_LOW}\n        STA $FF08\n        LDA #{P_W1}\n        STA $FF09\n        LDA #{P_W2}\n        STA $FF0A\n\
         \x20       LDA #4\n        STA $FF00\n        LDS #STACK\n        JSR CARDSET\n        JMP RT_START\n"
    )
}

/// Trampolina pod $3F00: przełącza okna MMU na strony gry (ten sam kod leży
/// pod $3F00 w stronie 0 – kopiuje go tam program ładujący – i w stronie gry).
fn trampoline_source() -> String {
    format!(
        "        ORG ${TRAMP:04X}\nTRAMP   LDA #{P_LOW}\n        STA $FF08\n        LDA #{P_W1}\n        STA $FF09\n        LDA #{P_W2}\n        STA $FF0A\n\
         \x20       LDA #{P_BANK0}\n        STA $FF0B\n        LDA #2\n        STA $FF00\n        LDS #$0A00\n        JSR CARDSET\n        JMP RT_START\nTREND\n",
    )
}

/// Jak program ładujący uruchamia grę.
#[derive(Clone, Copy)]
enum Start {
    /// NES: kopiuje trampolinę pod $3F00 (strona 0) i skacze do niej.
    Nes,
    /// Atari: włącza bank 0 w oknie 3 i skacze do trampoliny w bibliotece.
    Atari { bank0: u8, tramp: u16 },
}

/// Dysk startowy: sektor 0 = nagłówek, potem program ładujący, potem strony.
/// Program ładujący sprawdza, czy Maszyna ma dość pamięci (`need` stron).
fn build_disk(pages: &[(u8, Vec<u8>)], need: u8, start: Start) -> Result<Vec<u8>, String> {
    const SEC: usize = 512;
    let tramp_len = 0x40;
    let loader_src = |first_lba: u16, tramp: &[u8]| -> String {
        let mut s = String::new();
        let _ = writeln!(s, "        ORG ${LOAD_ADDR:04X}");
        let _ = writeln!(s, "        LDA $FF03\n        BEQ LDOK\n        CMPA #{need}\n        BHS LDOK\n        LDX #RAMM\n        JSR $F009\n        RTS");
        s.push_str(
            "LDOK    LDY #PGTAB\n        LDD #FIRST\n        STD LBA\nLD1     LDA ,Y+\n        CMPA #$FF\n        BEQ LDDONE\n        STA $FF0A\n\
             \x20       LDX #$8000\nLD2     LDD LBA\n        JSR $F015\n        BCS LDERR\n        LDD LBA\n        ADDD #1\n        STD LBA\n\
             \x20       LEAX 512,X\n        CMPX #$C000\n        BNE LD2\n        BRA LD1\n\
             LDDONE  LDA #2\n        STA $FF0A\n        ORCC #$50\n",
        );
        match start {
            Start::Nes => s.push_str(
                "        LDX #TRSRC\n        LDY #$3F00\nLD3     LDA ,X+\n        STA ,Y+\n        CMPX #TRSRC+64\n        BNE LD3\n        JMP $3F00\n",
            ),
            Start::Atari { bank0, tramp } => {
                let _ = writeln!(s, "        LDA #{bank0}\n        STA $FF0B\n        JMP ${tramp:04X}");
            }
        }
        s.push_str(
            "LDERR   LDX #ERRM\n        JSR $F009\n        RTS\nERRM    FCC \"BLAD ODCZYTU DYSKU\"\n        FCB 13,10,0\n\
             RAMM    FCC \"ZA MALO PAMIECI (maszyna run --ram {RAMKB})\"\n        FCB 13,10,0\nLBA     FDB 0\n"
                .replace("{RAMKB}", &(need as usize * 16).max(1024).to_string())
                .as_str(),
        );
        let _ = writeln!(s, "FIRST   EQU {first_lba}");
        s.push_str("PGTAB\n");
        for (p, _) in pages {
            let _ = writeln!(s, "        FCB {p}");
        }
        s.push_str("        FCB $FF\nTRSRC\n");
        for c in tramp.chunks(16) {
            let v: Vec<String> = c.iter().map(|b| format!("${b:02X}")).collect();
            let _ = writeln!(s, "        FCB {}", v.join(","));
        }
        s
    };
    let tramp = match start {
        Start::Nes => {
            let low = &pages.iter().find(|(p, _)| *p == P_LOW).unwrap().1;
            low[TRAMP as usize..TRAMP as usize + tramp_len].to_vec()
        }
        Start::Atari { .. } => Vec::new(),
    };
    let mut first = 1u16;
    let mut loader = Vec::new();
    for _ in 0..4 {
        let a = maszyna_asm::assemble(&loader_src(first, &tramp)).map_err(asm_err)?;
        let (s, e) = a.range().unwrap();
        loader = a.image(s, e, 0);
        let n = loader.len().div_ceil(SEC) as u16;
        if 1 + n == first {
            break;
        }
        first = 1 + n;
    }
    let total = first as usize + pages.len() * 32;
    let total = total.div_ceil(128) * 128;
    let mut img = vec![0u8; total * SEC];
    img[0..2].copy_from_slice(b"M9");
    img[2..4].copy_from_slice(&LOAD_ADDR.to_be_bytes());
    img[4..6].copy_from_slice(&LOAD_ADDR.to_be_bytes());
    img[6..8].copy_from_slice(&(first - 1).to_be_bytes());
    let label: &[u8] = if matches!(start, Start::Atari { .. }) { b"ATARI 6809" } else { b"NES 6809" };
    img[0x10..0x10 + label.len()].copy_from_slice(label);
    img[SEC..SEC + loader.len()].copy_from_slice(&loader);
    for (k, (_, data)) in pages.iter().enumerate() {
        let off = (first as usize + k * 32) * SEC;
        img[off..off + data.len()].copy_from_slice(data);
    }
    Ok(img)
}
