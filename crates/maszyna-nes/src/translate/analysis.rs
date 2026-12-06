//! Analiza kodu binarnego 6502: odnajdywanie rozkazów, bloki, żywotność
//! znaczników i pętle czekania.

use super::target::Target;
use crate::opcodes::{decode, Mnem, Mode, Op};
use std::collections::{BTreeMap, BTreeSet};

/// Znaczniki 6502 śledzone przez tłumacza (bity jak w CC 6809).
pub const FN: u8 = 0x08;
pub const FZ: u8 = 0x04;
pub const FV: u8 = 0x02;
pub const FC: u8 = 0x01;
pub const FALL: u8 = FN | FZ | FV | FC;

#[derive(Clone, Copy, Debug)]
pub struct Insn {
    pub addr: u16,
    pub op: Op,
    pub opcode: u8,
    pub b1: u8,
    pub b2: u8,
}

impl Insn {
    pub fn len(&self) -> u16 {
        self.op.mode.len()
    }
    pub fn next(&self) -> u16 {
        self.addr.wrapping_add(self.len())
    }
    pub fn word(&self) -> u16 {
        u16::from_le_bytes([self.b1, self.b2])
    }
    pub fn branch_target(&self) -> u16 {
        self.next().wrapping_add(self.b1 as i8 as u16)
    }
    /// Adres operandu (dla trybów z adresem stałym).
    pub fn static_addr(&self) -> Option<u16> {
        match self.op.mode {
            Mode::Zp => Some(self.b1 as u16),
            Mode::Abs => Some(self.word()),
            _ => None,
        }
    }
    /// Rozkaz kończy blok.
    pub fn ends_block(&self) -> bool {
        use Mnem::*;
        self.op.mnem.is_branch() || matches!(self.op.mnem, Jmp | Jsr | Rts | Rti | Brk | Kil)
    }
    /// Znaczniki czytane przez rozkaz.
    pub fn uses(&self) -> u8 {
        use Mnem::*;
        match self.op.mnem {
            Adc | Sbc | Rol | Ror | Rla | Rra | Isc | Arr => FC,
            Bcc | Bcs => FC,
            Beq | Bne => FZ,
            Bmi | Bpl => FN,
            // BVC/BVS biorą V z kopii R_VS (zawsze dokładnej) – V w CC nie musi żyć
            Bvc | Bvs => 0,
            // V zapisany przez PHP/BRK pochodzi z kopii R_VS (zawsze dokładnej)
            Php | Brk => FN | FZ | FC,
            _ => 0,
        }
    }
    /// Znaczniki ustawiane przez rozkaz.
    pub fn defs(&self) -> u8 {
        use Mnem::*;
        match self.op.mnem {
            Adc | Sbc | Plp | Rti | Rra | Isc | Arr => FALL,
            Bit => FN | FZ | FV,
            Cmp | Cpx | Cpy | Asl | Lsr | Rol | Ror | Slo | Rla | Sre | Dcp | Anc | Alr | Axs => FN | FZ | FC,
            Lda | Ldx | Ldy | And | Ora | Eor | Inc | Dec | Inx | Iny | Dex | Dey | Tax | Tay | Txa | Tya | Tsx | Pla
            | Lax | Xaa | Las => FN | FZ,
            Clc | Sec => FC,
            Clv => FV,
            _ => 0,
        }
    }
}

pub struct Program {
    /// Platforma i obraz pamięci stałej.
    pub target: Target,
    pub insns: BTreeMap<u16, Insn>,
    /// Początki bloków.
    pub leaders: BTreeSet<u16>,
    /// Cele skoków dynamicznych (powroty z JSR, wektory, ślady).
    pub dynamic: BTreeSet<u16>,
    /// Żywe znaczniki po każdym rozkazie.
    pub live_out: BTreeMap<u16, u8>,
    /// Żywe znaczniki przed każdym rozkazem (z punktami przerwań).
    pub live_in: BTreeMap<u16, u8>,
    /// Pętle czekania: adres skoku wstecz -> (okres w cyklach, czy czyta $2002).
    pub idle: BTreeMap<u16, (u32, bool)>,
    pub vectors: [u16; 3],
    /// Rozkazy z adresowaniem pośrednim, które sięgały do urządzeń (z przebiegu wzorcowego).
    pub io_hints: BTreeSet<u16>,
    /// Punkty, w których może zostać przyjęte przerwanie (początki segmentów, wejścia
    /// do interpretera) – tam znaczniki N, Z, C muszą mieć dokładne wartości 6502.
    pub window_points: BTreeSet<u16>,
    /// Cele skoków znane statycznie (skoki warunkowe, JMP, JSR).
    pub static_targets: BTreeSet<u16>,
    /// Kod w RAM: strona 6502 -> numer znacznika ważności (`R_GFLAGS`+numer w pamięci
    /// karty; 0 = zawartość strony zgodna z tłumaczeniem).
    pub guard_slots: BTreeMap<u8, u8>,
    /// Znaczniki na starcie (według numeru): 1 = strona niezgodna.
    pub guard_init: Vec<u8>,
}

/// Segment bloku: (indeks pierwszego rozkazu, cykle, zaległe cykle).
pub type Segment = (usize, u32, u8);

impl Program {
    pub fn read(&self, addr: u16) -> u8 {
        self.target.read(addr)
    }

    /// Odnajduje kod osiągalny z wektorów i podanych punktów wejścia.
    pub fn discover(
        target: Target,
        extra: &BTreeSet<u16>,
        executed: &BTreeSet<u16>,
        io_hints: &BTreeSet<u16>,
    ) -> Program {
        let tg = &target;
        let rd = |a: u16| tg.read(a);
        let vec = |a: u16| u16::from_le_bytes([rd(a), rd(a + 1)]);
        let vectors = [vec(0xFFFA), vec(0xFFFC), vec(0xFFFE)];
        // procedury „silnika skoków” (zdejmują adres powrotu i skaczą według tablicy
        // umieszczonej za JSR); odkrycie nowej powoduje powtórzenie przeszukiwania
        let mut engines: BTreeSet<u16> = BTreeSet::new();
        let (insns, dynamic, targets) = loop {
        let mut insns = BTreeMap::new();
        let mut dynamic: BTreeSet<u16> = BTreeSet::new();
        let mut work: Vec<u16> = Vec::new();
        for &v in &vectors {
            work.push(v);
            dynamic.insert(v);
        }
        for &e in extra {
            work.push(e);
            dynamic.insert(e);
        }
        work.extend(executed.iter().copied());
        let mut targets: BTreeSet<u16> = BTreeSet::new();
        let mut tables_done: BTreeSet<u16> = BTreeSet::new();
        loop {
        while let Some(a) = work.pop() {
            if !tg.is_code(a) || insns.contains_key(&a) {
                continue;
            }
            let opcode = rd(a);
            let op = decode(opcode);
            if (1..op.mode.len()).any(|k| !tg.is_code(a.wrapping_add(k))) {
                continue;
            }
            let i = Insn {
                addr: a,
                op,
                opcode,
                b1: rd(a.wrapping_add(1)),
                b2: rd(a.wrapping_add(2)),
            };
            if a as u32 + i.len() as u32 > 0x10000 {
                continue;
            }
            insns.insert(a, i);
            use Mnem::*;
            match op.mnem {
                Kil => {}
                Rts | Rti => {}
                Jmp => {
                    if op.mode == Mode::Abs {
                        work.push(i.word());
                        targets.insert(i.word());
                    } else {
                        let p = i.word();
                        let hi = (p & 0xFF00) | (p.wrapping_add(1) & 0x00FF);
                        if tg.is_fixed_rom(p) && tg.is_fixed_rom(hi) {
                            let t = u16::from_le_bytes([rd(p), rd(hi)]);
                            work.push(t);
                            targets.insert(t);
                        }
                    }
                }
                Jsr => {
                    work.push(i.word());
                    targets.insert(i.word());
                    if engines.contains(&i.word()) {
                        // za JSR tablica adresów, nie kod
                        for t in Self::inline_table(tg, i.next()) {
                            work.push(t);
                            dynamic.insert(t);
                        }
                    } else {
                        work.push(i.next());
                        dynamic.insert(i.next());
                    }
                }
                Brk => {
                    work.push(vectors[2]);
                    work.push(a.wrapping_add(2));
                    dynamic.insert(a.wrapping_add(2));
                }
                m if m.is_branch() => {
                    let t = i.branch_target();
                    work.push(t);
                    targets.insert(t);
                    work.push(i.next());
                    targets.insert(i.next());
                }
                _ => work.push(i.next()),
            }
        }
            // tablice skoków (adres-1 na stosie + RTS, albo JMP (wsk)) odczytane z ROM
            let mut found = Self::jump_tables(&insns, tg, &mut tables_done);
            if tg.is_atari() {
                found.extend(Self::vector_stores(&insns, tg).into_iter().filter(|t| !dynamic.contains(t)));
            }
            // cele tablic są wejściami dynamicznymi także wtedy, gdy kod już znaleziono inaczej
            dynamic.extend(found.iter().copied());
            let new: Vec<u16> = found.into_iter().filter(|t| !insns.contains_key(t)).collect();
            if new.is_empty() {
                break;
            }
            work.extend(new);
        }
        let found: BTreeSet<u16> = targets.iter().copied().filter(|&t| Self::is_jump_engine(&insns, t)).collect();
        if found.is_subset(&engines) {
            break (insns, dynamic, targets);
        }
        engines.extend(found);
        };
        // po sekwencji przerwania 6502 wykonuje pierwszy rozkaz obsługi, zanim znów
        // sprawdzi przerwania – ten rozkaz wykonuje interpreter, a adres za nim jest
        // wejściem do tłumaczenia (inaczej interpreter szedłby do końca bloku)
        let mut dynamic = dynamic;
        for &v in [vectors[0], vectors[2]].iter() {
            if let Some(i) = insns.get(&v) {
                if !i.ends_block() && insns.contains_key(&i.next()) {
                    dynamic.insert(i.next());
                }
            }
        }

        // początki bloków
        let mut leaders: BTreeSet<u16> = BTreeSet::new();
        for (&a, i) in &insns {
            if i.ends_block() {
                leaders.insert(i.next());
            }
            // rozkaz, po którym nie ma kolejnego zdekodowanego rozkazu
            if !i.ends_block() && !insns.contains_key(&i.next()) {
                leaders.insert(i.next());
            }
            let _ = a;
        }
        leaders.extend(targets.iter().copied());
        leaders.extend(dynamic.iter().copied());
        // rozkazy nakładające się (skok w środek innego rozkazu) – oba są początkami
        let addrs: Vec<u16> = insns.keys().copied().collect();
        for w in addrs.windows(2) {
            let i = insns[&w[0]];
            if (i.addr as u32 + i.len() as u32) > w[1] as u32 {
                leaders.insert(w[1]);
                leaders.insert(w[0]);
            }
        }
        leaders.retain(|a| insns.contains_key(a));
        // pierwszy rozkaz każdego ciągu jest początkiem bloku
        for (&a, _) in &insns {
            let prev_falls = insns
                .range(..a)
                .next_back()
                .map(|(_, p)| p.next() == a && !p.ends_block())
                .unwrap_or(false);
            if !prev_falls {
                leaders.insert(a);
            }
        }

        let mut p = Program {
            target,
            insns,
            leaders,
            dynamic,
            live_out: BTreeMap::new(),
            live_in: BTreeMap::new(),
            idle: BTreeMap::new(),
            vectors,
            io_hints: io_hints.clone(),
            window_points: BTreeSet::new(),
            static_targets: targets,
            guard_slots: BTreeMap::new(),
            guard_init: Vec::new(),
        };
        // za zapisem przełączającym bank interpreter wraca do kodu tłumaczonego
        let after: Vec<u16> = p.insns.values().filter(|i| p.lib_store(i)).map(|i| i.next()).filter(|a| p.insns.contains_key(a)).collect();
        p.leaders.extend(after);
        p.find_idle_loops();
        let starts: Vec<u16> = p.leaders.iter().copied().collect();
        for l in starts {
            let insns = p.block(l);
            let (segs, stop) = p.segments(l);
            for (k, _, _) in segs {
                if let Some(i) = insns.get(k) {
                    p.window_points.insert(i.addr);
                }
            }
            if let Some(i) = insns.get(stop) {
                p.window_points.insert(i.addr);
            }
        }
        p.liveness();
        p
    }

    /// Czy kod pod `t` wygląda na kod: kilka poprawnych rozkazów oficjalnych.
    /// Atari: adresy procedur wpisywane stałymi do wektorów systemu (`LDA #<p / STA VDSLST /
    /// LDA #>p / STA VDSLST+1`, albo `LDY #<p / LDX #>p / JSR SETVBV`). Program skacze
    /// do nich pośrednio, więc są wejściami dynamicznymi.
    fn vector_stores(insns: &BTreeMap<u16, Insn>, tg: &Target) -> Vec<u16> {
        use Mnem::*;
        const SETVBV: u16 = 0xE45C;
        let mut out = Vec::new();
        let (mut a, mut x, mut y): (Option<u8>, Option<u8>, Option<u8>) = (None, None, None);
        let mut stored: BTreeMap<u16, u8> = BTreeMap::new();
        let mut prev_next = None;
        let add = |t: u16, out: &mut Vec<u16>| {
            if Self::looks_like_code(tg, t) {
                out.push(t);
            }
        };
        for (&pc, i) in insns {
            if prev_next != Some(pc) {
                (a, x, y) = (None, None, None);
                stored.clear();
            }
            prev_next = if i.ends_block() && i.op.mnem != Jsr { None } else { Some(i.next()) };
            let imm = (i.op.mode == Mode::Imm).then_some(i.b1);
            let dst = match i.op.mode {
                Mode::Abs => Some(i.word()),
                Mode::Zp => Some(i.b1 as u16),
                _ => None,
            };
            match i.op.mnem {
                Lda => a = imm,
                Ldx => x = imm,
                Ldy => y = imm,
                Tax => x = a,
                Tay => y = a,
                Txa => a = x,
                Tya => a = y,
                Sta | Stx | Sty => {
                    let v = match i.op.mnem {
                        Sta => a,
                        Stx => x,
                        _ => y,
                    };
                    // tylko wektory systemu: $0200-$022F, DOSVEC, DOSINI
                    let vector = |d: u16| (0x0200..0x0230).contains(&d) || (0x0A..0x0E).contains(&d);
                    if let (Some(d), Some(v)) = (dst.filter(|&d| vector(d)), v) {
                        stored.insert(d, v);
                        if let Some(&lo) = stored.get(&d.wrapping_sub(1)) {
                            add(u16::from_le_bytes([lo, v]), &mut out);
                        }
                        if let Some(&hi) = stored.get(&d.wrapping_add(1)) {
                            add(u16::from_le_bytes([v, hi]), &mut out);
                        }
                    } else if let Some(d) = dst {
                        stored.remove(&d);
                    }
                }
                Jsr => {
                    if i.word() == SETVBV {
                        if let (Some(lo), Some(hi)) = (y, x) {
                            add(u16::from_le_bytes([lo, hi]), &mut out);
                        }
                    }
                    (a, x, y) = (None, None, None);
                }
                Ora | And | Eor | Adc | Sbc | Pla => a = None,
                Asl | Lsr | Rol | Ror if i.op.mode == Mode::Acc => a = None,
                Inx | Dex | Tsx => x = None,
                Iny | Dey => y = None,
                m if !i.op.official || m == Kil => (a, x, y) = (None, None, None),
                _ => {}
            }
        }
        out
    }

    pub fn looks_like_code(tg: &Target, t: u16) -> bool {
        let rd = |a: u16| tg.read(a);
        if !tg.is_code(t) {
            return false;
        }
        // wypełnienie ROM ($EA = NOP, $FF, $00) to nie kod
        if (0..3).all(|k| rd(t.wrapping_add(k)) == 0xEA) {
            return false;
        }
        let mut pc = t;
        for _ in 0..3 {
            let op = decode(rd(pc));
            if !op.official || op.mnem == Mnem::Kil || op.mnem == Mnem::Brk {
                return false;
            }
            // za JSR nie musi być kod (np. tablica dla silnika skoków)
            if op.mnem.is_branch() || matches!(op.mnem, Mnem::Rts | Mnem::Rti | Mnem::Jmp | Mnem::Jsr) {
                return true;
            }
            if pc as u32 + op.mode.len() as u32 > 0xFFFF {
                return false;
            }
            pc += op.mode.len();
        }
        true
    }

    /// Procedura „silnika skoków” (np. JumpEngine w grach Nintendo): na początku
    /// zdejmuje ze stosu adres powrotu (`PLA / STA p / PLA / STA p+1`) i dalej skacze
    /// pośrednio – czyta adres celu z tablicy położonej tuż za wywołującym JSR.
    fn is_jump_engine(insns: &BTreeMap<u16, Insn>, t: u16) -> bool {
        let mut v = Vec::new();
        let mut pc = t;
        for _ in 0..32 {
            let Some(i) = insns.get(&pc) else { break };
            v.push(*i);
            if matches!(i.op.mnem, Mnem::Jmp | Mnem::Rts | Mnem::Rti) || i.op.mnem.is_branch() {
                break;
            }
            pc = i.next();
        }
        let Some(k) = (0..v.len().min(8)).find(|&k| v[k].op.mnem == Mnem::Pla) else {
            return false;
        };
        if v[..k].iter().any(|i| matches!(i.op.mnem, Mnem::Pha | Mnem::Php | Mnem::Plp | Mnem::Jsr | Mnem::Txs)) || v.len() < k + 4 {
            return false;
        }
        let st = |i: &Insn| i.op.mnem == Mnem::Sta && matches!(i.op.mode, Mode::Zp | Mode::Abs);
        let (a, b, c, d) = (&v[k], &v[k + 1], &v[k + 2], &v[k + 3]);
        let pattern = a.op.mnem == Mnem::Pla
            && st(b)
            && c.op.mnem == Mnem::Pla
            && st(d)
            && d.static_addr() == b.static_addr().map(|x| x.wrapping_add(1));
        let jumps = v[k + 4..].iter().any(|i| i.op.mnem == Mnem::Jmp && i.op.mode == Mode::Ind);
        pattern && jumps
    }

    /// Tablica adresów za JSR do silnika skoków: kolejne słowa, póki wskazują kod.
    fn inline_table(tg: &Target, start: u16) -> Vec<u16> {
        let rd = |a: u16| tg.read(a);
        let mut out = Vec::new();
        for k in 0..64u16 {
            let a = start.wrapping_add(2 * k);
            if a == 0xFFFF || !tg.is_rom(a) || !tg.is_rom(a + 1) {
                break;
            }
            let t = u16::from_le_bytes([rd(a), rd(a + 1)]);
            if !Self::looks_like_code(tg, t) {
                break;
            }
            out.push(t);
        }
        out
    }

    /// Rozpoznaje tablice skoków:
    /// `LDA hi,X / PHA / LDA lo,X / PHA / RTS` (cel = słowo + 1) oraz
    /// `LDA lo,X / STA p / LDA hi,X / STA p+1 / JMP (p)`. Zwraca adresy celów,
    /// które wyglądają na kod (kolejne wpisy aż do pierwszego niepasującego).
    fn jump_tables(insns: &BTreeMap<u16, Insn>, tg: &Target, done: &mut BTreeSet<u16>) -> Vec<u16> {
        let rd = |a: u16| tg.read(a);
        let seq = |start: u16, n: usize| -> Option<Vec<Insn>> {
            let mut v = Vec::new();
            let mut pc = start;
            for _ in 0..n {
                let i = *insns.get(&pc)?;
                v.push(i);
                pc = i.next();
            }
            Some(v)
        };
        let looks_like_code = |t: u16| -> bool {
            if !tg.is_code(t) {
                return false;
            }
            let mut pc = t;
            for _ in 0..3 {
                let op = decode(rd(pc));
                if !op.official || op.mnem == Mnem::Kil || op.mnem == Mnem::Brk {
                    return false;
                }
                if op.mnem.is_branch() || matches!(op.mnem, Mnem::Rts | Mnem::Rti | Mnem::Jmp) {
                    return true;
                }
                if pc as u32 + op.mode.len() as u32 > 0xFFFF {
                    return false;
                }
                pc += op.mode.len();
            }
            true
        };
        let indexed_lda = |i: &Insn| i.op.mnem == Mnem::Lda && matches!(i.op.mode, Mode::Abx | Mode::Aby) && tg.is_rom(i.word());
        let mut out = Vec::new();
        let add_table = |hi: u16, lo: u16, plus: u16, out: &mut Vec<u16>| {
            let step = if hi == lo.wrapping_add(1) || lo == hi.wrapping_add(1) { 2 } else { 1 };
            for k in 0..128u16 {
                let (h, l) = (hi.wrapping_add(k * step), lo.wrapping_add(k * step));
                if !tg.is_rom(h) || !tg.is_rom(l) {
                    break;
                }
                let t = u16::from_le_bytes([rd(l), rd(h)]).wrapping_add(plus);
                if !looks_like_code(t) {
                    break;
                }
                out.push(t);
            }
        };
        for (&a, i) in insns {
            if done.contains(&a) {
                continue;
            }
            // RTS z adresem z tablicy
            if indexed_lda(i) {
                if let Some(v) = seq(a, 4) {
                    // dalej (zwykle wprost, czasem po kilku rozkazach) następuje RTS
                    if v[1].op.mnem == Mnem::Pha && indexed_lda(&v[2]) && v[3].op.mnem == Mnem::Pha {
                        done.insert(a);
                        add_table(v[0].word(), v[2].word(), 1, &mut out);
                    }
                }
                if let Some(v) = seq(a, 5) {
                    let st = |j: &Insn| j.op.mnem == Mnem::Sta && matches!(j.op.mode, Mode::Zp | Mode::Abs);
                    if st(&v[1]) && indexed_lda(&v[2]) && st(&v[3]) {
                        let (p0, p1) = (v[1].static_addr().unwrap(), v[3].static_addr().unwrap());
                        // szukaj JMP (p0) w pobliżu
                        let jmp = insns.range(v[4].addr..v[4].addr.saturating_add(24)).map(|(_, j)| j).find(|j| {
                            j.op.mnem == Mnem::Jmp && j.op.mode == Mode::Ind && (j.word() == p0 || j.word() == p1)
                        });
                        if let Some(j) = jmp {
                            done.insert(a);
                            let (lo, hi) = if j.word() == p0 { (v[0].word(), v[2].word()) } else { (v[2].word(), v[0].word()) };
                            add_table(hi, lo, 0, &mut out);
                        }
                    }
                }
            }
        }
        out
    }

    /// Następniki statyczne rozkazu; `None` = skok dynamiczny (do dowolnego
    /// punktu wejścia dynamicznego: powrotu z JSR, celu z tablicy skoków...).
    fn successors(&self, i: &Insn) -> Option<Vec<u16>> {
        use Mnem::*;
        match i.op.mnem {
            Rts | Rti | Brk | Kil => None,
            Jmp => {
                if i.op.mode == Mode::Abs {
                    Some(vec![i.word()])
                } else {
                    let p = i.word();
                    let hi = (p & 0xFF00) | (p.wrapping_add(1) & 0x00FF);
                    if self.target.is_fixed_rom(p) && self.target.is_fixed_rom(hi) {
                        Some(vec![u16::from_le_bytes([self.read(p), self.read(hi)])])
                    } else {
                        None
                    }
                }
            }
            Jsr => Some(vec![i.word()]),
            m if m.is_branch() => Some(vec![i.branch_target(), i.next()]),
            _ => Some(vec![i.next()]),
        }
    }

    fn liveness(&mut self) {
        let addrs: Vec<u16> = self.insns.keys().copied().collect();
        let mut live_in: BTreeMap<u16, u8> = addrs.iter().map(|&a| (a, 0u8)).collect();
        let mut live_out: BTreeMap<u16, u8> = addrs.iter().map(|&a| (a, 0u8)).collect();
        loop {
            let mut changed = false;
            // znaczniki potrzebne w którymkolwiek punkcie wejścia dynamicznego
            // (adres spoza zdekodowanego kodu = wszystkie)
            let dyn_live = self
                .dynamic
                .iter()
                .fold(0u8, |acc, t| acc | live_in.get(t).copied().unwrap_or(FALL));
            for &a in addrs.iter().rev() {
                let i = self.insns[&a];
                let out = match self.successors(&i) {
                    None => dyn_live,
                    Some(s) => s.iter().fold(0, |acc, t| acc | live_in.get(t).copied().unwrap_or(FALL)),
                };
                // powrót z podprogramu może nastąpić w każdym punkcie wejścia dynamicznego,
                // a przerwanie – wszędzie; oba przypadki obsługuje tryb zachowawczy (FALL)
                // V w CC nie jest nigdy czytane (BVC/BVS, PHP, BRK i interpreter biorą je
                // z kopii R_VS), więc nie bywa żywe
                let out = out & !FV;
                let mut inn = (i.uses() | (out & !i.defs())) & !FV;
                if self.window_points.contains(&a) {
                    inn |= FN | FZ | FC;
                }
                if live_out[&a] != out || live_in[&a] != inn {
                    live_out.insert(a, out);
                    live_in.insert(a, inn);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        self.live_out = live_out;
        self.live_in = live_in;
    }

    /// Pętle czekania: ciąg rozkazów bez skutków ubocznych zakończony skokiem
    /// wstecz na swój początek (np. `lda nmis : cmp nmis : beq :-`).
    fn find_idle_loops(&mut self) {
        for (&a, i) in &self.insns {
            // pętlę zamyka skok warunkowy albo JMP wstecz (np. `JMP *` – gra w całości w NMI)
            let jmp = i.op.mnem == Mnem::Jmp && i.op.mode == Mode::Abs;
            if !i.op.mnem.is_branch() && !jmp {
                continue;
            }
            let t = if jmp { i.word() } else { i.branch_target() };
            if t > a || !self.leaders.contains(&t) {
                continue;
            }
            let mut ok = true;
            let mut period = 0u32;
            let mut status = false;
            let mut pc = t;
            while pc <= a {
                let Some(j) = self.insns.get(&pc) else {
                    ok = false;
                    break;
                };
                use Mnem::*;
                let pure_mode = matches!(j.op.mode, Mode::Imm | Mode::Zp | Mode::Abs | Mode::Rel | Mode::Imp);
                let pure_op = matches!(j.op.mnem, Lda | Ldx | Ldy | Cmp | Cpx | Cpy | Bit | And | Ora | Nop)
                    || j.op.mnem.is_branch()
                    || (j.addr == a && jmp);
                if !pure_mode || !pure_op || (j.op.mnem == Nop && j.op.mode != Mode::Imp) {
                    ok = false;
                    break;
                }
                if let Some(addr) = j.static_addr().filter(|_| j.op.mnem != Jmp) {
                    let tg = &self.target;
                    let bad = if tg.is_atari() { addr >= 0xC000 } else { addr >= 0x2000 };
                    if tg.idle_status(addr) {
                        status = true;
                    } else if bad || tg.is_io(addr) {
                        ok = false;
                        break;
                    }
                }
                if j.op.mnem.is_branch() && j.addr != a {
                    let bt = j.branch_target();
                    if bt >= t && bt <= a {
                        ok = false;
                        break;
                    }
                }
                period += j.op.cycles as u32;
                pc = j.next();
            }
            if !ok || pc != i.next() {
                continue;
            }
            // (przerwanie przyjęte w środku pętli blokuje przewijanie: karta liczy
            // przerwania między kolejnymi wywołaniami pętli czekania)
            if !jmp {
                // skok warunkowy wykonany: +1 cykl, +1 przy zmianie strony
                period += 1;
                if i.next() & 0xFF00 != t & 0xFF00 {
                    period += 1;
                }
            }
            if period < 32 {
                self.idle.insert(a, (period, status));
            }
        }
    }

    /// Czy zakres [b, b+255] odwzorowuje się w pamięci Maszyny liniowo?
    pub fn linear(&self, b: u16) -> bool {
        self.target.linear(b).is_some()
    }

    /// Rozkazy, których tłumacz nie przekłada (oddaje interpreterowi).
    pub fn is_fallback(&self, i: &Insn) -> bool {
        if !i.op.mnem.is_stable() {
            return true;
        }
        let dyn_rmw = i.op.mnem.is_rmw()
            && match i.op.mode {
                Mode::Abx | Mode::Aby => !self.linear(i.word()) || self.target.lib_store_range(i.word()),
                Mode::Izx | Mode::Izy => true,
                _ => false,
            };
        let dyn_store = matches!(i.op.mnem, Mnem::Sax) && matches!(i.op.mode, Mode::Izx);
        dyn_rmw || dyn_store || self.lib_store(i)
    }

    /// Zapis pod stały adres sterujący kartridżem z bankami (albo do RAM pod
    /// kartridżem, który można wyłączyć): wykonuje go interpreter (biblioteka
    /// przełącza bank), następny rozkaz jest początkiem bloku.
    pub fn lib_store(&self, i: &Insn) -> bool {
        i.op.mnem.writes_mem() && matches!(i.op.mode, Mode::Zp | Mode::Abs) && self.target.lib_store(i.static_addr().unwrap())
    }

    /// Rozkaz sięga do rejestru urządzenia pod stałym adresem?
    pub fn static_io(&self, i: &Insn) -> bool {
        matches!(i.op.mode, Mode::Zp | Mode::Abs)
            && self.target.is_io(i.static_addr().unwrap())
            && (i.op.mnem.reads_mem() || i.op.mnem.writes_mem())
    }

    /// Rozkaz, który może sięgnąć do urządzenia: adres stały w obszarze urządzeń,
    /// zakres indeksowania nachodzący na ten obszar albo adres pośredni, który
    /// w przebiegu wzorcowym wskazał urządzenie. Taki rozkaz kończy segment,
    /// więc dostęp następuje w dokładnym cyklu.
    pub fn io_site(&self, i: &Insn) -> bool {
        if !(i.op.mnem.reads_mem() || i.op.mnem.writes_mem()) {
            return false;
        }
        match i.op.mode {
            Mode::Zp | Mode::Abs => self.static_io(i),
            Mode::Abx | Mode::Aby => {
                let b = i.word() as u32;
                let (lo, hi) = self.target.io_range();
                b + 255 >= lo as u32 && b <= hi as u32
            }
            Mode::Izx | Mode::Izy => self.io_hints.contains(&i.addr),
            _ => false,
        }
    }

    /// Znaczniki ważności stron kodu w RAM, które obejmuje rozkaz `i`.
    pub fn guard_pages(&self, i: &Insn) -> Vec<u8> {
        let mut v: Vec<u8> = Vec::new();
        for k in 0..i.len() {
            let a = i.addr.wrapping_add(k);
            if self.target.ram_code[a as usize] {
                if let Some(&s) = self.guard_slots.get(&((a >> 8) as u8)) {
                    if !v.contains(&s) {
                        v.push(s);
                    }
                }
            }
        }
        v
    }

    /// Zakres `[b, b+255]` zawiera stronę kodu w RAM (zapis musi iść przez bibliotekę).
    pub fn touches_guarded(&self, b: u16) -> bool {
        let (p0, p1) = ((b >> 8) as u32, ((b as u32 + 255) >> 8).min(0xFF));
        (p0..=p1).any(|p| self.guard_slots.contains_key(&(p as u8)))
    }

    /// Atari: zapis do RAM, który może czytać DMA obrazu (ANTIC czyta pamięć
    /// sam, w chwili rysowania linii). Wzorzec zapisuje na początku rozkazu, więc
    /// taki rozkaz zamyka segment: czas sprzed niego mija przed zapisem, a jego
    /// cykle dochodzą w następnym oknie. Pomijane: strona zerowa, stos, zmienne
    /// systemu (`$0000-$03FF`) i zapisy pod stały adres w ROM.
    pub fn display_store(&self, i: &Insn) -> bool {
        if !self.target.is_atari() || !i.op.mnem.writes_mem() {
            return false;
        }
        match i.op.mode {
            Mode::Abs => i.word() >= 0x0400 && i.word() < 0xC000 && !self.target.is_rom(i.word()),
            Mode::Abx | Mode::Aby => {
                let b = i.word() as u32;
                b + 255 >= 0x0400 && b < 0xC000 && !(self.target.is_rom(i.word()) && self.target.is_rom((b + 255).min(0xFFFF) as u16))
            }
            Mode::Izx | Mode::Izy => true,
            _ => false,
        }
    }

    /// Podział bloku na segmenty czasu; drugi wynik = indeks rozkazu oddawanego
    /// interpreterowi (lub długość bloku).
    pub fn segments(&self, start: u16) -> (Vec<Segment>, usize) {
        let insns = self.block(start);
        let mut segs: Vec<Segment> = Vec::new();
        let mut cur = (0usize, 0u32, 0u8);
        let mut stop = insns.len();
        for (k, i) in insns.iter().enumerate() {
            if self.is_fallback(i) {
                stop = k;
                break;
            }
            let c = i.op.cycles as u32;
            if cur.1 + c > 100 && k > cur.0 {
                segs.push(cur);
                cur = (k, 0, 0);
            }
            if self.io_site(i) {
                cur.1 += c - 1;
                segs.push(cur);
                cur = (k + 1, 1, 1);
            } else if self.display_store(i) {
                segs.push(cur);
                cur = (k + 1, c, c as u8);
            } else if matches!(i.op.mnem, Mnem::Cli | Mnem::Plp) {
                // znacznik I może zostać skasowany: następne okno sprawdzi IRQ od nowa
                // (6502 przyjmuje zgłoszone IRQ zaraz po CLI/PLP)
                cur.1 += c;
                segs.push(cur);
                cur = (k + 1, 0, 0);
            } else {
                cur.1 += c;
            }
        }
        segs.push(cur);
        (segs, stop)
    }

    /// Kolejne rozkazy bloku zaczynającego się w `start`.
    pub fn block(&self, start: u16) -> Vec<Insn> {
        let mut v = Vec::new();
        let mut pc = start;
        loop {
            let Some(i) = self.insns.get(&pc) else { break };
            v.push(*i);
            if i.ends_block() {
                break;
            }
            pc = i.next();
            if self.leaders.contains(&pc) {
                break;
            }
        }
        v
    }
}
