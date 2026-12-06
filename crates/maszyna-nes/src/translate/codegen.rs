//! Tłumaczenie rozkazów 6502 na kod 6809 (blok po bloku).
//!
//! Każdy blok zaczyna się „oknem czasu” – rozkazem `JSR >$FE00+n`, który zgłasza
//! karcie NES, ile cykli zajęłyby rozkazy segmentu na procesorze 6502. Dostęp
//! do rejestru urządzenia kończy segment (dokładny czas dostępu). Znaczniki 6502
//! żyją w CC 6809; tłumacz pilnuje, by te, które są dalej potrzebne (żywe), nie
//! zostały zepsute przez pomocnicze rozkazy 6809.

use super::analysis::{Insn, Program, FALL, FC, FN, FV, FZ};
use super::target::Loc;
use crate::opcodes::{Mnem, Mode};
use std::collections::{BTreeMap, BTreeSet};

/// Linia kodu źródłowego 6809 z rozmiarem w bajtach (do rozmieszczania).
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub size: u16,
    /// Skok do innego bloku – postać (bliska lub daleka, przez RT_FAR) zależy
    /// od rozmieszczenia bloków w oknach i bankach pamięci.
    pub xfer: Option<Xfer>,
}

#[derive(Clone, Debug)]
pub struct Xfer {
    /// Warunek (mnemonik krótkiego skoku 6809, np. "BEQ"), `None` = bezwarunkowo.
    pub cond: Option<&'static str>,
    pub label: String,
    /// Blok docelowy (adres NES).
    pub block: u16,
}

/// Wpis tablicy odwrotnej: etykieta za oknem czasu -> adres NES i zaległe cykle.
#[derive(Clone, Debug)]
pub struct RevEntry {
    pub label: String,
    pub pc: u16,
    pub pending: u8,
}

/// Wariant wejścia do bloku (skok warunkowy wykonany).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Variant {
    pub penalty: u8,
    pub idle: Option<(u8, bool)>,
}

pub fn variant_label(addr: u16, sfx: &str, v: &Variant) -> String {
    match v.idle {
        None => format!("L{addr:04X}{sfx}_{}", v.penalty),
        Some((p, st)) => format!("L{addr:04X}{sfx}_{}I{}{}", v.penalty, p, if st { "S" } else { "R" }),
    }
}

/// Etykieta wejścia bloku; `sfx` – przyrostek przestrzeni kodu (bank kartridża:
/// `K<numer>`, kod poza bankami: pusty).
pub fn entry_label(addr: u16, sfx: &str) -> String {
    format!("L{addr:04X}{sfx}")
}

/// Przyrostek etykiet kodu banku `bank` kartridża.
pub fn space_suffix(bank: Option<usize>) -> String {
    bank.map_or(String::new(), |k| format!("K{k}"))
}

/// Kod jednego bloku.
pub struct BlockCode {
    pub addr: u16,
    pub lines: Vec<Line>,
    pub revs: Vec<RevEntry>,
    /// Następny blok, do którego sterowanie przechodzi bez skoku (`None` = brak).
    pub falls_to: Option<u16>,
    /// Liczba końcowych linii skoku „JMP do następnego”, które można pominąć.
    pub fall_jmp: bool,
}

/// Rejestry, z których pochodzą bieżące znaczniki N i Z.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct NzFrom {
    a: bool,
    x: bool,
    y: bool,
}

pub struct Gen<'a> {
    pub prog: &'a Program,
    /// Wymagane warianty wejść dla każdego bloku.
    pub variants: &'a BTreeMap<u16, BTreeSet<Variant>>,
    pub uniq: u32,
    pub revcount: u32,
    lines: Vec<Line>,
    revs: Vec<RevEntry>,
    cinv: bool,
    nz: NzFrom,
    /// Znacznik D znany statycznie w bloku (`None` – nieznany, sprawdzany w czasie działania).
    dflag: Option<bool>,
    /// Program może włączyć tryb dziesiętny (ma rozkaz SED, a platforma go obsługuje).
    may_decimal: bool,
    /// Znaczniki ważności stron kodu w RAM bieżącego bloku.
    guard_pages: Vec<u8>,
    pub stats: GenStats,
    /// Przyrostek etykiet przestrzeni kodu (bank kartridża).
    sfx: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GenStats {
    pub insns: u32,
    pub blocks: u32,
    pub flag_saves: u32,
    pub flips: u32,
    pub fallbacks: u32,
    pub io_segments: u32,
}

/// Rozmiar trybu indeksowego n,R (bez bajtu kodu i postbajtu) – jak w maszyna-asm.
fn idx_extra(off: i64) -> u16 {
    if off == 0 || (-16..=15).contains(&off) {
        0
    } else if (-128..=127).contains(&off) {
        1
    } else {
        2
    }
}

/// Operand rozkazu 6809 przygotowany do użycia.
#[derive(Clone, Debug)]
enum Opnd {
    Imm(u8),
    Dp(u8),
    Ext(u16),
    /// ",X"
    PtrX,
    /// "B,X"
    PtrBX,
    /// "off,X" (offset 16-bit lub krótszy)
    IdxX(u16),
}

impl Opnd {
    fn text(&self) -> String {
        match self {
            Opnd::Imm(v) => format!("#${v:02X}"),
            Opnd::Dp(v) => format!("<${v:02X}"),
            Opnd::Ext(a) => format!(">${a:04X}"),
            Opnd::PtrX => ",X".into(),
            Opnd::PtrBX => "B,X".into(),
            Opnd::IdxX(o) => format!("${o:04X},X"),
        }
    }
    /// Rozmiar rozkazu 6809 ze strony 0 z tym operandem.
    fn size(&self) -> u16 {
        match self {
            Opnd::Imm(_) | Opnd::Dp(_) => 2,
            Opnd::Ext(_) => 3,
            Opnd::PtrX | Opnd::PtrBX => 2,
            Opnd::IdxX(o) => 2 + idx_extra(*o as i64),
        }
    }
}

impl GenStats {
    pub fn add(&mut self, o: &GenStats) {
        self.insns += o.insns;
        self.blocks += o.blocks;
        self.flag_saves += o.flag_saves;
        self.flips += o.flips;
        self.fallbacks += o.fallbacks;
        self.io_segments += o.io_segments;
    }
}

impl<'a> Gen<'a> {
    pub fn new(prog: &'a Program, variants: &'a BTreeMap<u16, BTreeSet<Variant>>) -> Self {
        Gen {
            prog,
            variants,
            uniq: 0,
            revcount: 0,
            lines: Vec::new(),
            revs: Vec::new(),
            cinv: false,
            nz: NzFrom::default(),
            dflag: None,
            may_decimal: prog.target.decimal() && prog.insns.values().any(|i| i.op.mnem == crate::opcodes::Mnem::Sed),
            guard_pages: Vec::new(),
            stats: GenStats::default(),
            sfx: space_suffix(prog.target.bank),
        }
    }

    fn i(&mut self, text: impl Into<String>, size: u16) {
        self.lines.push(Line { text: format!("        {}", text.into()), size, xfer: None });
    }

    fn label(&mut self, l: &str) {
        self.lines.push(Line { text: l.to_string(), size: 0, xfer: None });
    }

    fn comment(&mut self, c: &str) {
        self.lines.push(Line { text: format!("; {c}"), size: 0, xfer: None });
    }

    /// Skok do bloku `block` (etykieta wejścia lub wariantu).
    fn xfer(&mut self, cond: Option<&'static str>, label: String, block: u16) {
        let (text, size) = match cond {
            Some(c) => (format!("        L{c} {label}"), if c == "BRA" { 3 } else { 4 }),
            None => (format!("        JMP {label}"), 3),
        };
        self.lines.push(Line { text, size, xfer: Some(Xfer { cond, label, block }) });
    }

    fn local(&mut self) -> String {
        self.uniq += 1;
        format!("Z{}{}", self.sfx, self.uniq)
    }

    fn loc(&self, a: u16) -> Loc {
        self.prog.target.loc(a)
    }

    /// Zakres [b, b+255] odwzorowany liniowo? Zwraca (adres 6809 dla b, czy RAM).
    fn linear(&self, b: u16) -> Option<(u16, bool)> {
        self.prog.target.linear(b)
    }

    /// Adres 6809 zmiennej biblioteki (przesunięcie od R_XH).
    fn r(&self, off: u16) -> u16 {
        self.prog.target.r(off)
    }

    // ------------------------------------------------------------------
    // Znacznik C (biegunowość) i ochrona znaczników
    // ------------------------------------------------------------------

    /// Odwraca C w CC bez zmiany pozostałych znaczników.
    fn flip_c(&mut self) {
        let a = self.local();
        let b = self.local();
        self.i(format!("BCS {a}"), 2);
        self.i("ORCC #$01", 2);
        self.i(format!("BRA {b}"), 2);
        self.lines.push(Line { text: format!("{a}      ANDCC #$FE"), size: 2, xfer: None });
        self.label(&b);
        self.cinv = !self.cinv;
        self.stats.flips += 1;
    }

    fn want_c(&mut self, inverted: bool, live: bool) {
        if self.cinv != inverted {
            if live {
                self.flip_c();
            } else {
                self.cinv = inverted;
            }
        }
    }

    /// Ochrona znaczników: `kills` – znaczniki psute przez kod 6809, `defs` –
    /// ustawiane poprawnie, `live` – żywe po rozkazie. Zwraca funkcję zamykającą.
    fn guard_begin(&mut self, kills: u8, defs: u8, live: u8) -> Option<u8> {
        let bad = kills & !defs & live;
        if bad == 0 {
            return None;
        }
        self.stats.flag_saves += 1;
        self.i("PSHS CC", 2);
        Some(defs)
    }

    fn guard_end(&mut self, g: Option<u8>) {
        match g {
            None => {}
            Some(0) => self.i("PULS CC", 2),
            Some(defs) => {
                // CC = (nowe & defs) | (stare & ~defs)
                self.i("PSHS CC", 2);
                self.i("LDB ,S+", 2);
                self.i("EORB ,S", 2);
                self.i(format!("ANDB #${defs:02X}"), 2);
                self.i("EORB ,S", 2);
                self.i("STB ,S", 2);
                self.i("PULS CC", 2);
            }
        }
    }

    // ------------------------------------------------------------------
    // Operandy
    // ------------------------------------------------------------------

    /// Przygotowuje operand do odczytu. Zwraca (operand, psute znaczniki 6502),
    /// albo `None`, gdy rozkaz trzeba oddać interpreterowi.
    fn read_operand(&mut self, i: &Insn, c_free: bool) -> Option<(Opnd, u8)> {
        Some(match i.op.mode {
            Mode::Imm => (Opnd::Imm(i.b1), 0),
            Mode::Zp | Mode::Abs => {
                let a = i.static_addr().unwrap();
                match self.loc(a) {
                    Loc::Dp(z) => (Opnd::Dp(z), 0),
                    Loc::Mem(m, _) => (Opnd::Ext(m), 0),
                    Loc::Io(r) => (Opnd::Ext(r), 0),
                    Loc::Open(v) => (Opnd::Imm(v), 0),
                    Loc::Far => {
                        self.i(format!("LDX #${a:04X}"), 3);
                        self.i("JSR MAPRD", 3);
                        (Opnd::PtrX, 0)
                    }
                }
            }
            Mode::Zpx | Mode::Zpy => {
                let r = self.r(if i.op.mode == Mode::Zpx { 1 } else { 3 });
                if c_free {
                    self.i(format!("LDB >${r:04X}"), 3);
                    self.i(format!("ADDB #${:02X}", i.b1.wrapping_sub(0x80)), 2);
                    self.i("LDX #$0080", 3);
                    (Opnd::PtrBX, FN | FZ | FV | FC)
                } else {
                    self.zp_ptr(i.b1, r);
                    (Opnd::PtrX, FN | FZ | FV)
                }
            }
            Mode::Abx | Mode::Aby => {
                let b = i.word();
                let rh = self.r(if i.op.mode == Mode::Abx { 0 } else { 2 });
                match self.linear(b) {
                    Some((m, _)) => {
                        self.i(format!("LDX >${rh:04X}"), 3);
                        let lo = (b & 0xFF) as i64;
                        if i.op.page && lo != 0 {
                            self.i(format!("LEAX {lo},X"), 2 + idx_extra(lo));
                            self.i("STX >$FF8C", 3);
                            (Opnd::IdxX(m & 0xFF00), FN | FZ | FV)
                        } else {
                            (Opnd::IdxX(m), FN | FZ | FV)
                        }
                    }
                    None => {
                        let f = match (i.op.mode == Mode::Abx, i.op.page) {
                            (true, true) => "ABX_RDP",
                            (true, false) => "ABX_RD",
                            (false, true) => "ABY_RDP",
                            (false, false) => "ABY_RD",
                        };
                        self.i(format!("LDX #${b:04X}"), 3);
                        self.i(format!("JSR {f}"), 3);
                        (Opnd::PtrX, FN | FZ | FV)
                    }
                }
            }
            Mode::Izy => {
                self.i(format!("LDB #${:02X}", i.b1), 2);
                self.i(if i.op.page { "JSR IZY_RD" } else { "JSR IZY_RDN" }, 3);
                (Opnd::PtrX, 0)
            }
            Mode::Izx => {
                self.i(format!("LDB #${:02X}", i.b1), 2);
                self.i("JSR IZX_RD", 3);
                (Opnd::PtrX, 0)
            }
            _ => return None,
        })
    }

    /// X = adres (zp + rejestr) & $FF bez zmiany C.
    fn zp_ptr(&mut self, zp: u8, reg: u16) {
        self.i(format!("LDB >${reg:04X}"), 3);
        self.i("PSHS CC", 2);
        self.i(format!("ADDB #${zp:02X}"), 2);
        self.i("PULS CC", 2);
        self.i("LDX #$0000", 3);
        self.i("ABX", 1);
    }

    /// Miejsce zapisu/RMW. Zwraca operand lub `None` (zapis ignorowany: ROM, pusta szyna);
    /// `Err` = przekaż interpreterowi.
    fn write_place(&mut self, i: &Insn, c_free: bool, b_value: bool) -> Result<Option<(Opnd, u8, bool)>, ()> {
        Ok(match i.op.mode {
            Mode::Zp | Mode::Abs => {
                let a = i.static_addr().unwrap();
                match self.loc(a) {
                    Loc::Dp(z) => Some((Opnd::Dp(z), 0, true)),
                    Loc::Mem(m, ram) => Some((Opnd::Ext(m), 0, ram)),
                    Loc::Io(r) => Some((Opnd::Ext(r), 0, true)),
                    Loc::Open(_) | Loc::Far => None,
                }
            }
            Mode::Zpx | Mode::Zpy => {
                let r = self.r(if i.op.mode == Mode::Zpx { 1 } else { 3 });
                if c_free && !b_value {
                    self.i(format!("LDB >${r:04X}"), 3);
                    self.i(format!("ADDB #${:02X}", i.b1.wrapping_sub(0x80)), 2);
                    self.i("LDX #$0080", 3);
                    Some((Opnd::PtrBX, FN | FZ | FV | FC, true))
                } else {
                    self.zp_ptr(i.b1, r);
                    Some((Opnd::PtrX, FN | FZ | FV, true))
                }
            }
            Mode::Abx | Mode::Aby => {
                let b = i.word();
                let rh = self.r(if i.op.mode == Mode::Abx { 0 } else { 2 });
                match self.write_linear(b) {
                    Some((m, ram)) => {
                        self.i(format!("LDX >${rh:04X}"), 3);
                        Some((Opnd::IdxX(m), FN | FZ | FV, ram))
                    }
                    None => return Err(()),
                }
            }
            _ => return Err(()),
        })
    }

    // ------------------------------------------------------------------
    // Okna czasu
    // ------------------------------------------------------------------

    /// Kod w RAM: wejście do bloku sprawdza znaczniki ważności jego stron; strona
    /// zmieniona od tłumaczenia – blok wykonuje interpreter. Zachowuje A i CC
    /// (TST nie zmienia C; N i Z chronione, gdy żywe). Zwraca rozmiar kodu.
    fn ram_guard(&mut self, start: u16) -> u32 {
        if self.guard_pages.is_empty() {
            return 0;
        }
        let n0: u32 = self.lines.iter().map(|l| l.size as u32).sum();
        let nz = self.live_in(start) & (FN | FZ) != 0;
        let (bad, ok) = (self.local(), self.local());
        if nz {
            self.i("PSHS CC", 2);
        }
        let flags = self.prog.target.rb + 0x80;
        for s in self.guard_pages.clone() {
            self.i(format!("TST >${:04X}", flags + s as u16), 3);
            self.i(format!("BNE {bad}"), 2);
        }
        if nz {
            self.i("PULS CC", 2);
        }
        self.i(format!("BRA {ok}"), 2);
        self.label(&bad);
        if nz {
            self.i("PULS CC", 2);
        }
        self.i("JSR RT_GOINT", 3);
        self.i(format!("FDB ${start:04X}"), 2);
        self.label(&ok);
        self.lines.iter().map(|l| l.size as u32).sum::<u32>() - n0
    }

    /// Zakres indeksowany `[b, b+255]` do zapisu bez biblioteki (nie dotyka stron
    /// kodu w RAM, pilnowanych przez `MAPWR`).
    fn write_linear(&self, b: u16) -> Option<(u16, bool)> {
        if self.prog.touches_guarded(b) || self.prog.target.lib_store_range(b) {
            return None;
        }
        self.linear(b)
    }

    fn window(&mut self, n: u32, pc: u16, pending: u8) {
        assert!(n <= 0x7F, "segment za długi: {n} cykli");
        self.i(format!("JSR >${:04X}", 0xFE00 + n), 3);
        self.revcount += 1;
        let l = format!("W{}{}", self.sfx, self.revcount);
        self.label(&l);
        self.revs.push(RevEntry { label: l, pc, pending });
    }

    // ------------------------------------------------------------------
    // Bloki
    // ------------------------------------------------------------------

    fn live_out(&self, i: &Insn) -> u8 {
        self.prog.live_out.get(&i.addr).copied().unwrap_or(FALL)
    }

    fn live_in(&self, addr: u16) -> u8 {
        self.prog.live_in.get(&addr).copied().unwrap_or(FALL)
    }

    /// Kopia znacznika V (R_VS, układ CC 6809) po rozkazie, który ustawia V.
    fn save_v(&mut self) {
        self.i("TFR CC,B", 2);
        self.i(format!("STB >${:04X}", self.r(0x30)), 3);
        self.i("TFR B,CC", 2);
    }

    fn static_io(&self, i: &Insn) -> bool {
        self.prog.static_io(i)
    }

    /// Generuje kod bloku zaczynającego się w `start`.
    pub fn block(&mut self, start: u16) -> BlockCode {
        self.lines.clear();
        self.revs.clear();
        self.cinv = false;
        self.dflag = None;
        self.nz = NzFrom::default();
        self.stats.blocks += 1;
        let insns = self.prog.block(start);

        // segmenty: (indeks pierwszego rozkazu, cykle, zaległe cykle)
        let (segs, stop) = self.prog.segments(start);

        let lab = entry_label(start, &self.sfx);
        self.label(&lab);
        let body = format!("{lab}B");
        let first_n = segs[0].1;
        // kod w RAM: znaczniki ważności stron bloku
        let mut gp: Vec<u8> = Vec::new();
        for i in &insns {
            for s in self.prog.guard_pages(i) {
                if !gp.contains(&s) {
                    gp.push(s);
                }
            }
        }
        self.guard_pages = gp;
        self.ram_guard(start);
        self.window(first_n, start, 0);
        self.label(&body);

        let mut falls_to = None;
        let mut seg_idx = 0;
        for k in 0..insns.len() {
            let i = insns[k];
            // początek kolejnego segmentu (po dostępie do urządzenia lub podziale)
            if seg_idx + 1 < segs.len() && segs[seg_idx + 1].0 == k && k > 0 {
                seg_idx += 1;
                let (_, n, pend) = segs[seg_idx];
                let live = self.live_in(i.addr);
                self.want_c(false, live & FC != 0);
                self.window(n, i.addr, pend);
                if pend > 0 {
                    self.stats.io_segments += 1;
                }
            }
            if k == stop {
                // oddaj interpreterowi od tego rozkazu
                self.stats.fallbacks += 1;
                self.want_c(false, true);
                self.comment(&format!("{:04X}: interpreter", i.addr));
                self.i("JSR RT_GOINT", 3);
                self.i(format!("FDB ${:04X}", i.addr), 2);
                return self.finish(start, None, &body);
            }
            self.stats.insns += 1;
            let bytes = [i.opcode, i.b1, i.b2];
            self.comment(&format!("{:04X}  {}", i.addr, crate::opcodes::disasm(i.addr, &bytes[..i.len() as usize])));
            let last = k + 1 == insns.len();
            if i.ends_block() {
                falls_to = self.terminator(&i);
                break;
            }
            self.insn(&i);
            if last {
                // blok kończy się, bo następny rozkaz jest początkiem innego bloku
                let next = i.next();
                // zaległy cykl po dostępie do urządzenia na końcu bloku
                if seg_idx + 1 < segs.len() && segs[seg_idx + 1].0 == k + 1 {
                    let (_, n, pend) = segs[seg_idx + 1];
                    self.want_c(false, self.live_in(next) & FC != 0);
                    self.window(n, next, pend);
                }
                self.want_c(false, self.live_in(next) & FC != 0);
                if self.prog.insns.contains_key(&next) {
                    falls_to = Some(next);
                } else {
                    self.i("JSR RT_GOINT", 3);
                    self.i(format!("FDB ${next:04X}"), 2);
                }
            }
        }
        self.finish(start, falls_to, &body)
    }

    fn finish(&mut self, start: u16, falls_to: Option<u16>, body: &str) -> BlockCode {
        let mut fall_jmp = false;
        if let Some(t) = falls_to {
            self.xfer(None, entry_label(t, &self.sfx), t);
            fall_jmp = true;
        }
        // warianty wejść (skok warunkowy wykonany: +1 lub +2 cykle; pętle czekania)
        if let Some(vs) = self.variants.get(&start) {
            let n = {
                // okno pierwszego segmentu = pierwsza linia JSR
                let t = &self.lines.iter().find(|l| l.text.contains("JSR >$FE")).unwrap().text;
                u32::from_str_radix(t.trim().trim_start_matches("JSR >$"), 16).unwrap() - 0xFE00
            };
            let body_start = self.lines.iter().position(|l| l.text == body).unwrap();
            for v in vs.clone() {
                let l = variant_label(start, &self.sfx, &v);
                // odległość do początku ciała bloku
                let dist: u32 = self.lines[body_start..].iter().map(|l| l.size as u32).sum();
                self.label(&l);
                let gsize = self.ram_guard(start);
                if let Some((p, st)) = v.idle {
                    let base = if st { 0xFEA0 } else { 0xFE80 };
                    self.i(format!("JSR >${:04X}", base + p as u16), 3);
                }
                self.window(n + v.penalty as u32, start, v.penalty);
                let back = dist + gsize + 3 + if v.idle.is_some() { 3 } else { 0 } + 2;
                if back <= 120 {
                    self.i(format!("BRA {body}"), 2);
                } else {
                    self.i(format!("LBRA {body}"), 3);
                }
            }
        }
        BlockCode {
            addr: start,
            lines: std::mem::take(&mut self.lines),
            revs: std::mem::take(&mut self.revs),
            falls_to,
            fall_jmp,
        }
    }

    // ------------------------------------------------------------------
    // Rozkazy kończące blok
    // ------------------------------------------------------------------

    fn target_label(&self, t: u16, penalty: u8, idle: Option<(u8, bool)>) -> Option<String> {
        if !self.prog.insns.contains_key(&t) || !self.prog.leaders.contains(&t) {
            return None;
        }
        if penalty == 0 {
            Some(entry_label(t, &self.sfx))
        } else {
            Some(variant_label(t, &self.sfx, &Variant { penalty, idle }))
        }
    }

    /// Tłumaczy rozkaz kończący blok; zwraca blok, do którego sterowanie przechodzi dalej
    /// (dla skoku warunkowego niewykonanego).
    fn terminator(&mut self, i: &Insn) -> Option<u16> {
        use Mnem::*;
        let live = self.live_out(i);
        match i.op.mnem {
            m if m.is_branch() => {
                let t = i.branch_target();
                let pen = 1 + ((i.next() & 0xFF00) != (t & 0xFF00)) as u8;
                let idle = self.prog.idle.get(&i.addr).map(|&(p, st)| (p as u8, st));
                // C potrzebne w następnikach -> przywróć normalną biegunowość
                let need_c = (self.live_in(t) | self.live_in(i.next())) & FC != 0;
                if need_c {
                    self.want_c(false, true);
                }
                if matches!(m, Bvc | Bvs) {
                    // V w CC := V z kopii R_VS (pozostałe znaczniki bez zmian)
                    self.i("PSHS CC", 2);
                    self.i(format!("LDB >${:04X}", self.r(0x30)), 3);
                    self.i("ANDB #$02", 2);
                    self.i("PSHS B", 2);
                    self.i("LDB 1,S", 2);
                    self.i("ANDB #$FD", 2);
                    self.i("ORB ,S+", 2);
                    self.i("STB ,S", 2);
                    self.i("PULS CC", 2);
                }
                let cond: &'static str = match m {
                    Bpl => "BPL",
                    Bmi => "BMI",
                    Bvc => "BVC",
                    Bvs => "BVS",
                    Bne => "BNE",
                    Beq => "BEQ",
                    Bcc => {
                        if self.cinv {
                            "BCS"
                        } else {
                            "BCC"
                        }
                    }
                    _ => {
                        if self.cinv {
                            "BCC"
                        } else {
                            "BCS"
                        }
                    }
                };
                match self.target_label(t, pen, idle) {
                    Some(l) => self.xfer(Some(cond), l, t),
                    None => {
                        // cel nieprzetłumaczony: dolicz karę i oddaj interpreterowi
                        let skip = self.local();
                        let neg = negate(cond);
                        self.i(format!("{neg} {skip}"), 2);
                        self.i(format!("JSR >${:04X}", 0xFEC0 + pen as u16), 3);
                        self.i("JSR RT_GOINT", 3);
                        self.i(format!("FDB ${t:04X}"), 2);
                        self.label(&skip);
                    }
                }
                // fall-through: blok następny
                let next = i.next();
                if self.prog.insns.contains_key(&next) {
                    return Some(next);
                }
                self.i("JSR RT_GOINT", 3);
                self.i(format!("FDB ${next:04X}"), 2);
            }
            Jmp => {
                if i.op.mode == Mode::Abs {
                    self.want_c(false, live & FC != 0);
                    let t = i.word();
                    if let (Some(&(p, st)), true) = (self.prog.idle.get(&i.addr), self.prog.leaders.contains(&t)) {
                        let l = variant_label(t, &self.sfx, &Variant { penalty: 0, idle: Some((p as u8, st)) });
                        self.xfer(None, l, t);
                        return None;
                    }
                    self.jump_to(t);
                } else {
                    let p = i.word();
                    self.want_c(false, true);
                    let hi = (p & 0xFF00) | (p.wrapping_add(1) & 0x00FF);
                    if self.prog.target.is_fixed_rom(p) && self.prog.target.is_fixed_rom(hi) {
                        let t = u16::from_le_bytes([self.prog.read(p), self.prog.read(hi)]);
                        self.jump_to(t);
                    } else {
                        self.i("JSR RT_JMPI", 3);
                        self.i(format!("FDB ${p:04X}"), 2);
                    }
                }
            }
            Jsr => {
                let ret = i.addr.wrapping_add(2);
                let sw = ret.swap_bytes();
                self.want_c(false, live & FC != 0);
                let g = self.guard_begin(FN | FZ | FV, 0, live);
                self.i(format!("LDX #${sw:04X}"), 3);
                self.i("STX ,--U", 2);
                self.guard_end(g);
                self.jump_to(i.word());
            }
            Rts => {
                self.want_c(false, true);
                self.i("JMP RT_RTS", 3);
            }
            Rti => self.i("JMP RT_RTI", 3),
            Brk => {
                self.want_c(false, true);
                self.i("JSR RT_BRK", 3);
                self.i(format!("FDB ${:04X}", i.addr.wrapping_add(2)), 2);
            }
            Kil => {
                self.i("JSR RT_HALT", 3);
                self.i(format!("FDB ${:04X}", i.addr), 2);
            }
            _ => unreachable!(),
        }
        None
    }

    fn jump_to(&mut self, t: u16) {
        if self.prog.insns.contains_key(&t) && self.prog.leaders.contains(&t) {
            self.xfer(None, entry_label(t, &self.sfx), t);
        } else if self.prog.target.banking != crate::translate::target::Banking::None && !self.prog.target.is_code(t) && (self.prog.target.is_rom(t) || self.prog.target.ram_code[t as usize]) {
            // kod w innej przestrzeni (bank kartridża albo kod poza bankami)
            self.i("JSR RT_GOTO", 3);
            self.i(format!("FDB ${t:04X}"), 2);
        } else {
            self.i("JSR RT_GOINT", 3);
            self.i(format!("FDB ${t:04X}"), 2);
        }
    }

    // ------------------------------------------------------------------
    // Zwykłe rozkazy
    // ------------------------------------------------------------------

    fn insn(&mut self, i: &Insn) {
        use Mnem::*;
        let live = self.live_out(i);
        let m = i.op.mnem;
        // C może zostać zepsute przez przygotowanie operandu?
        let c_free = i.uses() & FC == 0 && (i.defs() & FC != 0 || live & FC == 0);
        match m {
            Lda | And | Ora | Eor | Adc | Sbc | Cmp => {
                if matches!(m, Adc) {
                    self.want_c(false, true);
                }
                if matches!(m, Sbc) {
                    self.want_c(true, true);
                }
                let defs = i.defs();
                let c_free = c_free && !matches!(m, Adc | Sbc);
                // przygotowanie operandu przed ochroną znaczników (psuje tylko martwe lub ustawiane)
                let g0 = self.guard_begin(FN | FZ | FV | if c_free { FC } else { 0 }, defs, live);
                let (op, _k) = self.read_operand(i, c_free).unwrap();
                let mn = match m {
                    Lda => "LDA",
                    And => "ANDA",
                    Ora => "ORA",
                    Eor => "EORA",
                    Adc => "ADCA",
                    Sbc => "SBCA",
                    _ => "CMPA",
                };
                let decimal = matches!(m, Adc | Sbc) && self.may_decimal && self.dflag != Some(false);
                if decimal {
                    // tryb dziesiętny (NMOS): biblioteka RT_ADCD/RT_SBCD, A + operand w B
                    let f = if m == Adc { "RT_ADCD" } else { "RT_SBCD" };
                    let ldb = format!("LDB {}", op.text());
                    if self.dflag == Some(true) {
                        self.i(ldb, op.size());
                        self.i(format!("JSR {f}"), 3);
                    } else {
                        let (dl, el) = (self.local(), self.local());
                        self.i(format!("TST >${:04X}", self.r(9)), 3);
                        self.i(format!("BNE {dl}"), 2);
                        self.i(format!("{mn} {}", op.text()), op.size());
                        self.i(format!("BRA {el}"), 2);
                        self.lines.push(Line { text: format!("{dl}      {ldb}"), size: op.size(), xfer: None });
                        self.i(format!("JSR {f}"), 3);
                        self.label(&el);
                    }
                } else {
                    self.i(format!("{mn} {}", op.text()), op.size());
                }
                // 6809: LD/AND/OR/EOR/CMP zmieniają V (6502 – nie)
                self.guard_end(g0);
                if matches!(m, Adc | Sbc) {
                    self.save_v();
                }
                match m {
                    Cmp => {
                        self.cinv = true;
                        self.nz = NzFrom::default();
                    }
                    // w trybie dziesiętnym N i Z nie wynikają z A (NMOS: z sumy binarnej)
                    Sbc => {
                        self.cinv = true;
                        self.nz = NzFrom { a: !decimal, ..Default::default() };
                    }
                    Adc => {
                        self.cinv = false;
                        self.nz = NzFrom { a: !decimal, ..Default::default() };
                    }
                    _ => self.nz = NzFrom { a: true, ..Default::default() },
                }
            }
            Ldx | Ldy | Lax => {
                let g = self.guard_begin(FN | FZ | FV | if c_free { FC } else { 0 }, FN | FZ, live);
                let (op, _) = self.read_operand(i, c_free).unwrap();
                let dst = self.r(if m == Ldy { 3 } else { 1 });
                if m == Lax {
                    self.i(format!("LDA {}", op.text()), op.size());
                    self.i(format!("STA >${dst:04X}"), 3);
                } else {
                    self.i(format!("LDB {}", op.text()), op.size());
                    self.i(format!("STB >${dst:04X}"), 3);
                }
                self.guard_end(g);
                self.nz = match m {
                    Ldx => NzFrom { x: true, ..Default::default() },
                    Ldy => NzFrom { y: true, ..Default::default() },
                    _ => NzFrom { a: true, x: true, y: false },
                };
            }
            Cpx | Cpy => {
                let g = self.guard_begin(FN | FZ | FV, FN | FZ | FC, live);
                let (op, _) = self.read_operand(i, false).unwrap();
                let r = self.r(if m == Cpx { 1 } else { 3 });
                self.i(format!("LDB >${r:04X}"), 3);
                self.i(format!("CMPB {}", op.text()), op.size());
                self.guard_end(g);
                self.cinv = true;
                self.nz = NzFrom::default();
            }
            Bit => {
                // RT_BIT ustawia N, Z, V jak 6502 (i kopię V w R_VS)
                let (op, _) = self.read_operand(i, false).unwrap();
                self.i(format!("LDB {}", op.text()), op.size());
                self.i("JSR RT_BIT", 3);
                self.nz = NzFrom::default();
            }
            Sta | Stx | Sty | Sax => {
                let b_value = m != Sta;
                let c_free = live & FC == 0;
                if matches!(i.op.mode, Mode::Izy | Mode::Izx) || (matches!(i.op.mode, Mode::Abx | Mode::Aby) && self.write_linear(i.word()).is_none()) {
                    // zapis przez procedurę (zachowuje A i CC); wartość w A
                    let f = match i.op.mode {
                        Mode::Izy => "IZY_STA",
                        Mode::Izx => "IZX_STA",
                        Mode::Abx => "ABX_STA",
                        _ => "ABY_STA",
                    };
                    if matches!(i.op.mode, Mode::Izy | Mode::Izx) {
                        self.i(format!("LDB #${:02X}", i.b1), 2);
                    } else {
                        self.i(format!("LDX #${:04X}", i.word()), 3);
                    }
                    // LDB/LDX psują N, Z, V
                    let _ = c_free;
                    self.fix_last_setup(live);
                    self.i(format!("JSR {f}"), 3);
                    return;
                }
                // zapis do ROM/pustej szyny (znany statycznie) nic nie robi – bez kodu
                let ignored = match i.op.mode {
                    Mode::Zp | Mode::Abs => matches!(self.loc(i.static_addr().unwrap()), Loc::Mem(_, false) | Loc::Open(_) | Loc::Far),
                    Mode::Abx | Mode::Aby => matches!(self.linear(i.word()), Some((_, false))),
                    _ => false,
                };
                if ignored {
                    return;
                }
                // znaczniki po zapisie: N, Z = wartość zapisywanego rejestru
                let nz_ok = match m {
                    Sta => self.nz.a,
                    Stx => self.nz.x,
                    Sty => self.nz.y,
                    _ => false,
                };
                let kills = FV | if nz_ok { 0 } else { FN | FZ } | if c_free { FC } else { 0 };
                let g = self.guard_begin(kills, 0, live);
                let place = self.write_place(i, c_free, b_value).unwrap();
                if let Some((op, _, ram)) = place {
                    if ram {
                        match m {
                            Sta => self.i(format!("STA {}", op.text()), op.size()),
                            _ => {
                                let src = match m {
                                    Stx => format!(">${:04X}", self.r(1)),
                                    Sty => format!(">${:04X}", self.r(3)),
                                    _ => String::new(),
                                };
                                if m == Sax {
                                    self.i("PSHS A", 2);
                                    self.i(format!("ANDA >${:04X}", self.r(1)), 3);
                                    self.i(format!("STA {}", op.text()), op.size());
                                    self.i("PULS A", 2);
                                } else {
                                    self.i(format!("LDB {src}"), 3);
                                    self.i(format!("STB {}", op.text()), op.size());
                                }
                            }
                        }
                    }
                }
                self.guard_end(g);
                if g.is_none() && !nz_ok {
                    self.nz = NzFrom::default();
                }
            }
            Asl | Lsr | Rol | Ror | Inc | Dec | Slo | Rla | Sre | Rra | Dcp | Isc => {
                if i.op.mode == Mode::Acc {
                    let mn = match m {
                        Asl => "ASLA",
                        Lsr => "LSRA",
                        Rol => "ROLA",
                        _ => "RORA",
                    };
                    if matches!(m, Rol | Ror) {
                        self.want_c(false, true);
                    }
                    // ASL/ROL zmieniają V; LSR/ROR – nie
                    let kills = if matches!(m, Asl | Rol) { FV } else { 0 };
                    let g = self.guard_begin(kills, FN | FZ | FC, live);
                    self.i(mn, 1);
                    self.guard_end(g);
                    self.cinv = false;
                    self.nz = NzFrom { a: true, ..Default::default() };
                    return;
                }
                if matches!(m, Rol | Ror | Rla | Rra) {
                    self.want_c(false, true);
                }
                if m == Isc {
                    self.want_c(true, true);
                }
                let defs = i.defs();
                let c_free = c_free && !matches!(m, Rol | Ror | Rla | Rra | Isc);
                let g = self.guard_begin(FN | FZ | FV | if c_free { FC } else { 0 }, defs, live);
                let place = self.write_place(i, c_free, false).expect("RMW dynamiczny");
                let (op, writable) = match place {
                    Some((op, _, ram)) => (op, ram),
                    None => {
                        // pusta szyna (stała wartość) albo ROM poza oknami; zapis ignorowany
                        let a = i.static_addr().unwrap();
                        match self.loc(a) {
                            Loc::Open(v) => self.i(format!("LDB #${v:02X}"), 2),
                            _ => {
                                self.i(format!("LDX #${a:04X}"), 3);
                                self.i("JSR MAPRD", 3);
                                self.i("LDB ,X", 2);
                            }
                        }
                        self.i(format!("STB >${:04X}", self.r(0x11)), 3);
                        (Opnd::Ext(self.r(0x11)), false)
                    }
                };
                let io = self.static_io(i);
                let (op, copy_back) = if !writable || io {
                    // ROM/urządzenie: działaj na kopii w R_IOB
                    self.i(format!("LDB {}", op.text()), op.size());
                    self.i(format!("STB >${:04X}", self.r(0x11)), 3);
                    (Opnd::Ext(self.r(0x11)), if io { Some(op) } else { None })
                } else {
                    (op, None)
                };
                let shift = match m {
                    Asl | Slo => "ASL",
                    Lsr | Sre => "LSR",
                    Rol | Rla => "ROL",
                    Ror | Rra => "ROR",
                    Inc | Isc => "INC",
                    _ => "DEC",
                };
                let ot = op.text();
                let osz = op.size();
                self.i(format!("{shift} {ot}"), osz);
                if let Some(io_op) = copy_back {
                    self.i("PSHS CC", 2);
                    self.i(format!("LDB >${:04X}", self.r(0x11)), 3);
                    self.i(format!("STB {}", io_op.text()), io_op.size());
                    self.i("PULS CC", 2);
                }
                match m {
                    Slo => self.i(format!("ORA {ot}"), osz),
                    Rla => self.i(format!("ANDA {ot}"), osz),
                    Sre => self.i(format!("EORA {ot}"), osz),
                    Rra => self.i(format!("ADCA {ot}"), osz),
                    Dcp => self.i(format!("CMPA {ot}"), osz),
                    Isc => self.i(format!("SBCA {ot}"), osz),
                    _ => {}
                }
                self.guard_end(g);
                if matches!(m, Rra | Isc) {
                    self.save_v();
                }
                // INC/DEC nie zmieniają C (biegunowość zostaje); przesunięcia dają C
                // normalne, DCP/ISC – odwrócone (jak CMP/SBC)
                match m {
                    Inc | Dec => {}
                    Dcp | Isc => self.cinv = true,
                    _ => self.cinv = false,
                }
                self.nz = if matches!(m, Slo | Rla | Sre | Rra | Isc) { NzFrom { a: true, ..Default::default() } } else { NzFrom::default() };
            }
            Inx | Iny | Dex | Dey => {
                let (mn, r) = match m {
                    Inx => ("INC", self.r(1)),
                    Iny => ("INC", self.r(3)),
                    Dex => ("DEC", self.r(1)),
                    _ => ("DEC", self.r(3)),
                };
                let g = self.guard_begin(FV, FN | FZ, live);
                self.i(format!("{mn} >${r:04X}"), 3);
                self.guard_end(g);
                self.nz = if r == self.r(1) { NzFrom { x: true, ..Default::default() } } else { NzFrom { y: true, ..Default::default() } };
            }
            Tax | Tay | Txa | Tya => {
                let g = self.guard_begin(FV, FN | FZ, live);
                match m {
                    Tax => self.i(format!("STA >${:04X}", self.r(1)), 3),
                    Tay => self.i(format!("STA >${:04X}", self.r(3)), 3),
                    Txa => self.i(format!("LDA >${:04X}", self.r(1)), 3),
                    _ => self.i(format!("LDA >${:04X}", self.r(3)), 3),
                }
                self.guard_end(g);
                self.nz = match m {
                    Tax | Txa => NzFrom { a: true, x: true, y: false },
                    _ => NzFrom { a: true, x: false, y: true },
                };
            }
            Tsx => {
                self.i("JSR RT_TSX", 3);
                self.nz = NzFrom { x: true, ..Default::default() };
            }
            Txs => self.i("JSR RT_TXS", 3),
            Pha => {
                let kills = FV | if self.nz.a { 0 } else { FN | FZ };
                let g = self.guard_begin(kills, 0, live);
                self.i("STA ,-U", 2);
                self.guard_end(g);
                if g.is_none() && !self.nz.a {
                    self.nz = NzFrom::default();
                }
            }
            Pla => {
                let g = self.guard_begin(FV, FN | FZ, live);
                self.i("LDA ,U+", 2);
                self.guard_end(g);
                self.nz = NzFrom { a: true, ..Default::default() };
            }
            Php => {
                self.want_c(false, true);
                self.i("JSR RT_PHP", 3);
            }
            Plp => {
                self.i("JSR RT_PLP", 3);
                self.dflag = None;
                self.cinv = false;
                self.nz = NzFrom::default();
            }
            Clc | Sec => {
                // biegunowość według następnego odczytu C w bloku
                let inv = self.next_c_reader_wants_inverted(i);
                let set = m == Sec;
                // C (6809) = C (6502) xor inv
                if set ^ inv {
                    self.i("ORCC #$01", 2);
                } else {
                    self.i("ANDCC #$FE", 2);
                }
                self.cinv = inv;
            }
            Clv => {
                self.i("ANDCC #$FD", 2);
                self.save_v();
            }
            Sei => self.i("JSR RT_SEI", 3),
            Cli => self.i("JSR RT_CLI", 3),
            Sed => {
                self.i("JSR RT_SED", 3);
                self.dflag = Some(true);
            }
            Cld => {
                self.i("JSR RT_CLD", 3);
                self.dflag = Some(false);
            }
            Nop => {
                // nieudokumentowane NOP z operandem czytają pamięć (kara za stronę,
                // odczyt rejestru urządzenia ze skutkami ubocznymi)
                if !matches!(i.op.mode, Mode::Imp | Mode::Imm) {
                    let static_io = self.static_io(i);
                    let needs_code = static_io || matches!(i.op.mode, Mode::Abx | Mode::Aby | Mode::Izx | Mode::Izy);
                    if needs_code {
                        let g = self.guard_begin(FN | FZ | FV, 0, live);
                        let (op, _) = self.read_operand(i, false).unwrap();
                        if static_io {
                            self.i(format!("TST {}", op.text()), op.size());
                        }
                        self.guard_end(g);
                        self.nz = NzFrom::default();
                    }
                }
            }
            Anc => {
                let g = self.guard_begin(FV, FN | FZ | FC, live);
                self.i(format!("ANDA #${:02X}", i.b1), 2);
                let l = self.local();
                self.i("ANDCC #$FE", 2);
                self.i(format!("BPL {l}"), 2);
                self.i("ORCC #$01", 2);
                self.label(&l);
                self.guard_end(g);
                self.cinv = false;
                self.nz = NzFrom { a: true, ..Default::default() };
            }
            Alr => {
                let g = self.guard_begin(FV, FN | FZ | FC, live);
                self.i(format!("ANDA #${:02X}", i.b1), 2);
                self.i("LSRA", 1);
                self.guard_end(g);
                self.cinv = false;
                self.nz = NzFrom { a: true, ..Default::default() };
            }
            Axs => {
                let g = self.guard_begin(FV, FN | FZ | FC, live);
                self.i("PSHS A", 2);
                self.i(format!("ANDA >${:04X}", self.r(1)), 3);
                self.i(format!("SUBA #${:02X}", i.b1), 2);
                self.i(format!("STA >${:04X}", self.r(1)), 3);
                self.i("PULS A", 2);
                self.guard_end(g);
                self.cinv = true;
                self.nz = NzFrom { x: true, ..Default::default() };
            }
            Arr => {
                // rzadki – przez interpreter byłoby prościej, ale wymaga końca segmentu;
                // wylicz jak w 6502 przez procedurę pomocniczą w pamięci
                self.want_c(false, true);
                self.i(format!("LDB #${:02X}", i.b1), 2);
                self.i("JSR RT_ARR", 3);
                self.cinv = false;
                self.nz = NzFrom { a: true, ..Default::default() };
            }
            _ => panic!("rozkaz {:?} nie powinien trafić do tłumacza", m),
        }
    }

    /// Po przygotowaniu argumentu procedury (LDB/LDX psują N, Z, V): jeśli były żywe,
    /// otocz ostatnią linię zapisem CC.
    fn fix_last_setup(&mut self, live: u8) {
        if live & (FN | FZ | FV) != 0 {
            let last = self.lines.pop().unwrap();
            self.stats.flag_saves += 1;
            self.i("PSHS CC", 2);
            self.lines.push(last);
            self.i("PULS CC", 2);
        }
    }

    fn next_c_reader_wants_inverted(&self, i: &Insn) -> bool {
        let mut pc = i.next();
        while let Some(j) = self.prog.insns.get(&pc) {
            if self.prog.leaders.contains(&pc) && pc != i.next() {
                break;
            }
            if j.uses() & FC != 0 {
                return matches!(j.op.mnem, Mnem::Sbc | Mnem::Isc);
            }
            if j.defs() & FC != 0 || j.ends_block() {
                break;
            }
            pc = j.next();
        }
        false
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
        _ => "BCC",
    }
}
