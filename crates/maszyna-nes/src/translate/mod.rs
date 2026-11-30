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

use crate::ines::Rom;
use analysis::Program;
use codegen::{BlockCode, Gen, GenStats, Line, Variant};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

pub const RUNTIME: &str = include_str!("runtime.asm");

/// Strony fizyczne (16 KB) Maszyny używane przez grę.
pub const P_LOW: u8 = 8;
pub const P_W1: u8 = 9;
pub const P_W2: u8 = 10;
pub const P_BANK0: u8 = 11;
/// Najwięcej banków kodu (przy 512 KB RAM).
pub const MAX_BANKS: usize = 6;

pub const RT_BASE: u16 = 0x0A00;
pub const TRAMP: u16 = 0x3F00;
pub const LOAD_ADDR: u16 = 0x1000;
const BANK: (u16, u16) = (0xC000, 0xFE00);

pub struct Layout {
    pub prg_size: usize,
}

impl Layout {
    /// Adres 6809 bajtu PRG-ROM spod adresu NES `a` (>= $8000).
    pub fn prg6809(&self, a: u16) -> u16 {
        if self.prg_size == 0x4000 {
            0x8000 | (a & 0x3FFF)
        } else {
            a - 0x4000
        }
    }
    /// Strony fizyczne PRG dla $8000-$BFFF i $C000-$FFFF.
    pub fn prg_pages(&self) -> [u8; 2] {
        if self.prg_size == 0x4000 {
            [P_W2, P_W2]
        } else {
            [P_W1, P_W2]
        }
    }
}

/// Strony tablic przy `n` bankach kodu.
#[derive(Clone, Copy, Debug)]
pub struct Pages {
    pub banks: usize,
    pub dtab: u8,
    pub dbnk: u8,
    pub rev: u8,
    pub chr: u8,
    pub total: u8,
}

impl Pages {
    pub fn new(banks: usize) -> Pages {
        let dtab = P_BANK0 + banks as u8;
        let dbnk = dtab + 4;
        let rev = dbnk + 2;
        let chr = rev + 1 + banks as u8;
        Pages { banks, dtab, dbnk, rev, chr, total: chr + 1 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Dodatkowe punkty wejścia (cele skoków dynamicznych z przebiegu wzorcowego).
    pub entries: BTreeSet<u16>,
    /// Adresy rozkazów wykonanych w przebiegu wzorcowym.
    pub executed: BTreeSet<u16>,
    /// Rozkazy z adresowaniem pośrednim, które w przebiegu wzorcowym sięgały do urządzeń.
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

/// Tłumaczy grę. Zwraca obraz dysku i statystyki.
pub fn translate(rom: &Rom, opts: &Options) -> Result<Output, String> {
    rom.check_supported()?;
    let layout = Layout { prg_size: rom.prg.len() };
    let prog = Program::discover(rom.prg_image(), rom.prg.len(), &opts.entries, &opts.executed, &opts.io_sites);

    // warianty wejść dla skoków warunkowych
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

    let mut gen = Gen::new(&prog, &layout, &variants);
    let mut blocks: Vec<BlockCode> = Vec::new();
    for &l in &prog.leaders {
        blocks.push(gen.block(l));
    }
    let gstats = gen.stats;
    if let Ok(path) = std::env::var("MASZYNA_NES_DUMP") {
        let mut d = String::new();
        for b in &blocks {
            for l in &b.lines {
                let _ = writeln!(d, "{:3} {}", l.size, l.text);
            }
        }
        let _ = std::fs::write(path, d);
    }
    let block_idx: HashMap<u16, usize> = blocks.iter().enumerate().map(|(i, b)| (b.addr, i)).collect();

    // biblioteka: rozmiar (asemblacja próbna)
    let rt_probe = runtime_source(&layout, rom, &prog, Pages::new(1), &[0; 16]);
    let rt = maszyna_asm::assemble(&rt_probe).map_err(asm_err)?;
    let rt_end = rt.symbol("RT_END").ok_or("brak RT_END")?;
    if rt_end as u32 + 0x40 > TRAMP as u32 {
        return Err(format!("biblioteka za duża (koniec ${rt_end:04X})"));
    }
    let mut fixed: Vec<(u16, u16)> = vec![(rt_end, TRAMP)];
    if layout.prg_size == 0x4000 {
        fixed.push((0x4000, 0x8000));
    }
    let range = |r: Region| match r {
        Region::Fixed(i) => fixed[i],
        Region::Bank(_) => BANK,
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
        let mut region = Region::Fixed(0);
        let mut pc = range(region).0;
        for bi in 0..blocks.len() {
            // czy poprzedni blok przechodzi wprost do tego (jego końcowy JMP do pominięcia)?
            let mut can_drop = false;
            if allow_drop && bi > 0 {
                let p = &blocks[bi - 1];
                let n = p.lines.len();
                if p.fall_jmp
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
            if region.bank().is_some_and(|k| k >= MAX_BANKS) {
                let total: u32 = (0..blocks.len()).map(|bi| size_of(bi, &new_dropped)).sum();
                return Err(format!(
                    "kod nie mieści się w {MAX_BANKS} bankach pamięci Maszyny ({} rozkazów 6502, {} bloków, {total} B kodu 6809)",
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
                    let dst = new_place[block_idx[&x.block]].0;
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
    let pages = Pages::new(nbanks);
    if pages.total > 32 {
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
                    let page = P_BANK0 as usize + placement[block_idx[&x.block]].0.bank().unwrap();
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
    let mut revn = [0u16; 16];
    for (bi, b) in blocks.iter().enumerate() {
        let set = placement[bi].0.bank().map_or(0, |k| k + 1);
        revn[set] += b.revs.len() as u16;
    }
    let mut main_src = runtime_source(&layout, rom, &prog, pages, &revn);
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
    main_src.push_str(&trampoline_source());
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
        sources.push(format!("; ===== bank {k} (strona {}) =====\n{src}", P_BANK0 as usize + k));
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
    let mut dtab = vec![0u8; 0x10000];
    let mut dbnk = vec![0u8; 0x8000];
    let mut entries = BTreeMap::new();
    let mut entry_banks = BTreeMap::new();
    for (bi, b) in blocks.iter().enumerate() {
        let l = b.addr;
        let (reg, _) = placement[bi];
        let a = sym(&codegen::entry_label(l), reg).unwrap();
        let i = (l as usize - 0x8000) * 2;
        dtab[i..i + 2].copy_from_slice(&a.to_be_bytes());
        let page = reg.bank().map_or(0, |k| P_BANK0 + k as u8);
        dbnk[l as usize - 0x8000] = page;
        entries.insert(l, a);
        entry_banks.insert(l, page);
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
    let mut pages_out: Vec<(u8, Vec<u8>)> = vec![(P_LOW, page_of(&main, 0x0000))];
    if layout.prg_size == 0x4000 {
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
        pages_out.push((P_BANK0 + k as u8, page_of(a, 0xC000)));
    }
    for k in 0..4 {
        pages_out.push((pages.dtab + k, dtab[k as usize * 0x4000..(k as usize + 1) * 0x4000].to_vec()));
    }
    for k in 0..2 {
        pages_out.push((pages.dbnk + k, dbnk[k as usize * 0x4000..(k as usize + 1) * 0x4000].to_vec()));
    }
    for (k, p) in rev_pages.into_iter().enumerate() {
        pages_out.push((pages.rev + k as u8, p));
    }
    if !rom.chr.is_empty() {
        let mut c = rom.chr.clone();
        c.resize(0x4000, 0);
        pages_out.push((pages.chr, c));
    }
    let disk = build_disk(&pages_out, pages.total)?;

    let stats = Stats {
        gen: gstats,
        code_bytes,
        runtime_bytes: (rt_end - RT_BASE) as usize,
        windows,
        leaders: prog.leaders.len(),
        idle_loops: prog.idle.len(),
        banks: nbanks,
        far_jumps,
        pages: pages_out.len(),
    };
    let symbols = main.symbols.iter().map(|(k, v)| (k.clone(), *v)).collect();
    Ok(Output { disk, source: sources.join("\n"), stats, entries, entry_banks, symbols })
}

fn asm_err(e: Vec<maszyna_asm::AsmError>) -> String {
    let mut s = String::from("błąd asemblacji:\n");
    for x in e.iter().take(10) {
        let _ = writeln!(s, "  {x}");
    }
    s
}

/// Źródło biblioteki z parametrami, interpreterem i tablicami odwzorowań.
fn runtime_source(layout: &Layout, rom: &Rom, prog: &Program, pages: Pages, revn: &[u16; 16]) -> String {
    let mut s = RUNTIME
        .replace("{DTABPG}", &pages.dtab.to_string())
        .replace("{DBNKPG}", &pages.dbnk.to_string())
        .replace("{REVPG}", &pages.rev.to_string())
        .replace("{BANK0PG}", &P_BANK0.to_string())
        .replace("{PRGW2}", &P_W2.to_string())
        .replace("{RTBASE}", &format!("${RT_BASE:04X}"))
        .replace("{RESET}", &format!("${:04X}", prog.vectors[1]))
        .replace("{IRQ}", &format!("${:04X}", prog.vectors[2]));
    let rn: Vec<String> = revn.iter().map(|n| format!("${n:04X}")).collect();
    let _ = writeln!(s, "REVNT   FDB {}", rn.join(","));
    s.push_str(&card_setup(layout, rom, pages));
    s.push_str(&interp::generate());
    // odwzorowania stron NES -> 6809 (odczyt, zapis); $FF = urządzenie/ROM
    s.push_str("RDMAP\n");
    for row in 0..16u16 {
        let v: Vec<String> = (0..16u16)
            .map(|c| {
                let h = row * 16 + c;
                match h {
                    0x00..=0x1F => format!("${:02X}", h & 7),
                    0x20..=0x7F => "$FF".into(),
                    _ => format!("${:02X}", layout.prg6809(h << 8) >> 8),
                }
            })
            .collect();
        let _ = writeln!(s, "        FCB {}", v.join(","));
    }
    s.push_str("WRMAP\n");
    for row in 0..16u16 {
        let v: Vec<String> = (0..16u16)
            .map(|c| {
                let h = row * 16 + c;
                if h < 0x20 {
                    format!("${:02X}", h & 7)
                } else {
                    "$FF".into()
                }
            })
            .collect();
        let _ = writeln!(s, "        FCB {}", v.join(","));
    }
    s.push_str("RT_END\n");
    s
}

/// Ustawienie karty NES (wywoływane z trampoliny przed startem gry).
fn card_setup(layout: &Layout, rom: &Rom, pages: Pages) -> String {
    let p = layout.prg_pages();
    let cfg = 1 | ((rom.chr_ram() as u8) << 1) | (rom.mirroring << 2);
    let chr = if rom.chr_ram() { String::new() } else { format!("        LDA #{}\n        STA $FF8F\n", pages.chr) };
    format!(
        "CARDSET LDA #{P_LOW}\n        STA $FF90\n        LDA #{}\n        STA $FF91\n        LDA #{}\n        STA $FF92\n\
         \x20       LDA #{cfg}\n        STA $FF88\n{chr}\
         \x20       LDD #PRECISE\n        STA $FF8A\n        STB $FF8B\n        LDA #$A5\n        STA $FF8E\n        RTS\n",
        p[0], p[1]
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

/// Dysk startowy: sektor 0 = nagłówek, potem program ładujący, potem strony.
/// Program ładujący sprawdza, czy Maszyna ma dość pamięci (`need` stron).
fn build_disk(pages: &[(u8, Vec<u8>)], need: u8) -> Result<Vec<u8>, String> {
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
             LDDONE  LDA #2\n        STA $FF0A\n        LDX #TRSRC\n        LDY #$3F00\nLD3     LDA ,X+\n        STA ,Y+\n        CMPX #TRSRC+64\n        BNE LD3\n\
             \x20       ORCC #$50\n        JMP $3F00\nLDERR   LDX #ERRM\n        JSR $F009\n        RTS\nERRM    FCC \"BLAD ODCZYTU DYSKU\"\n        FCB 13,10,0\n\
             RAMM    FCC \"ZA MALO PAMIECI (maszyna run --ram 1024)\"\n        FCB 13,10,0\nLBA     FDB 0\n",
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
    let low = &pages.iter().find(|(p, _)| *p == P_LOW).unwrap().1;
    let tramp = low[TRAMP as usize..TRAMP as usize + tramp_len].to_vec();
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
    let label = b"NES 6809";
    img[0x10..0x10 + label.len()].copy_from_slice(label);
    img[SEC..SEC + loader.len()].copy_from_slice(&loader);
    for (k, (_, data)) in pages.iter().enumerate() {
        let off = (first as usize + k * 32) * SEC;
        img[off..off + data.len()].copy_from_slice(data);
    }
    Ok(img)
}
