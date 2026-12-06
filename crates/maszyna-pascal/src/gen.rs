//! Generowanie kodu 6809 dla wyrażeń.
//!
//! Wartości typów prostych liczone są w D (bajty rozszerzone zerami do 16 bitów,
//! boolean = 0/1). Adresy zmiennych w X. U = ramka bieżącej procedury: zmienne lokalne
//! pod ujemnymi przesunięciami, parametry od 4,U (albo 6,U, gdy jest łącze statyczne
//! w 4,U – procedury zagnieżdżone w procedurach).

use crate::compiler::*;
use crate::expr::{Arg, Base, Desig, Op, Sel, EK, Expr};

/// Argument rozkazu bez obliczeń: stała albo zmienna pod stałym adresem.
#[derive(Clone)]
pub enum Opd {
    Imm(i32),
    /// Etykieta + przesunięcie.
    Abs(String, i32),
    /// Przesunięcie względem U.
    Frame(i32),
}

impl Opd {
    /// Tekst argumentu; `byte` – starszy (0) albo młodszy (1) bajt słowa.
    pub fn fmt(&self, byte: Option<i32>) -> String {
        match self {
            Opd::Imm(v) => match byte {
                None => format!("#{}", v & 0xFFFF),
                Some(0) => format!("#{}", (v >> 8) & 0xFF),
                Some(_) => format!("#{}", v & 0xFF),
            },
            Opd::Abs(l, o) => {
                let o = o + byte.unwrap_or(0);
                if o == 0 {
                    l.clone()
                } else {
                    format!("{l}+{o}")
                }
            }
            Opd::Frame(o) => format!("{},U", o + byte.unwrap_or(0)),
        }
    }
}

fn branch(op: Op) -> &'static str {
    match op {
        Op::Eq => "LBEQ",
        Op::Ne => "LBNE",
        Op::Lt => "LBLT",
        Op::Le => "LBLE",
        Op::Gt => "LBGT",
        Op::Ge => "LBGE",
        _ => unreachable!(),
    }
}

fn negate(op: Op) -> Op {
    match op {
        Op::Eq => Op::Ne,
        Op::Ne => Op::Eq,
        Op::Lt => Op::Ge,
        Op::Ge => Op::Lt,
        Op::Gt => Op::Le,
        Op::Le => Op::Gt,
        o => o,
    }
}

/// Relacja po zamianie stron (a < b  ⇔  b > a).
fn swap(op: Op) -> Op {
    match op {
        Op::Lt => Op::Gt,
        Op::Gt => Op::Lt,
        Op::Le => Op::Ge,
        Op::Ge => Op::Le,
        o => o,
    }
}

impl Compiler {
    // ------------------------------------------------------------------
    // zmienne
    // ------------------------------------------------------------------

    /// Stały adres zmiennej (globalna albo w ramce bieżącej procedury).
    pub fn direct(&self, d: &Desig) -> Option<Opd> {
        let mut k = 0;
        for s in &d.sels {
            match s {
                Sel::Off(o) => k += o,
                _ => return None,
            }
        }
        match &d.base {
            Base::Global(l) => Some(Opd::Abs(l.clone(), k)),
            Base::Local { level, off } if *level == self.level() => Some(Opd::Frame(off + k)),
            _ => None,
        }
    }

    pub fn is_direct(&self, d: &Desig) -> bool {
        self.direct(d).is_some()
    }

    pub fn static_operand(&self, d: &Desig, byte: i32) -> String {
        self.direct(d).unwrap().fmt(Some(byte))
    }

    /// Argument dla rozkazu 16-bitowego (stała albo słowo pod stałym adresem).
    fn operand(&self, e: &Expr) -> Option<Opd> {
        match &e.k {
            EK::Int(v) => Some(Opd::Imm(*v)),
            EK::Nil => Some(Opd::Imm(0)),
            EK::Load(d) if self.size(d.ty) == 2 => self.direct(d),
            _ => None,
        }
    }

    /// Czy obliczenie wyrażenia zmienia X.
    pub fn clobbers_x(&self, e: &Expr) -> bool {
        match &e.k {
            EK::Int(_) | EK::Nil => false,
            EK::Load(d) => !self.is_direct(d),
            EK::Neg(x) | EK::Not(x) => self.clobbers_x(x),
            EK::Bin(Op::Add | Op::Sub | Op::And | Op::Or | Op::Xor, l, r) if self.is_ordinal(l.ty) => {
                self.clobbers_x(l) || self.clobbers_x(r)
            }
            EK::Bin(op, l, r) if op.is_cmp() && self.is_ordinal(l.ty) => self.clobbers_x(l) || self.clobbers_x(r),
            _ => true,
        }
    }

    /// X = ramka procedury poziomu `level` (z łańcucha łączy statycznych).
    pub fn frame_of(&mut self, level: u8) {
        let cur = self.level();
        if level == cur {
            self.emit("LEAX ,U");
            return;
        }
        self.emit("LDX 4,U");
        for _ in 0..(cur - level - 1) {
            self.emit("LDX 4,X");
        }
    }

    /// X = adres zmiennej.
    pub fn gen_addr(&mut self, d: &Desig) {
        let mut k: i32 = 0;
        let mut sels = d.sels.iter().peekable();
        match &d.base {
            Base::Global(l) => {
                while let Some(Sel::Off(o)) = sels.peek() {
                    k += o;
                    sels.next();
                }
                self.emit(format!("LDX #{}", Opd::Abs(l.clone(), k).fmt(None)));
                k = 0;
            }
            Base::Local { level, off } => {
                if *level == self.level() {
                    while let Some(Sel::Off(o)) = sels.peek() {
                        k += o;
                        sels.next();
                    }
                    self.emit(format!("LEAX {},U", off + k));
                } else {
                    self.frame_of(*level);
                    self.emit(format!("LEAX {off},X"));
                }
                k = 0;
            }
            Base::Ref { level, off } => {
                if *level == self.level() {
                    self.emit(format!("LDX {off},U"));
                } else {
                    self.frame_of(*level);
                    self.emit(format!("LDX {off},X"));
                }
            }
            Base::Mem(e) => {
                self.gen(e);
                self.emit("TFR D,X");
            }
        }
        for s in sels {
            match s {
                Sel::Off(o) => k += o,
                Sel::Deref => {
                    self.emit(format!("LDX {k},X"));
                    k = 0;
                }
                Sel::Idx { e, lo, size } => {
                    if k != 0 {
                        self.emit(format!("LEAX {k},X"));
                        k = 0;
                    }
                    if self.clobbers_x(e) {
                        self.emit("PSHS X");
                        self.gen(e);
                        self.emit("PULS X");
                    } else {
                        self.gen(e);
                    }
                    self.scale(*size);
                    self.emit("LEAX D,X");
                    k -= lo * size;
                }
            }
        }
        if k != 0 {
            self.emit(format!("LEAX {k},X"));
        }
    }

    /// D = D * n (X zachowany).
    fn scale(&mut self, n: i32) {
        if n == 1 {
            return;
        }
        if n > 0 && n & (n - 1) == 0 {
            if n >= 256 {
                self.emit("TFR B,A");
                self.emit("CLRB");
            }
            let mut m = if n >= 256 { n >> 8 } else { n };
            while m > 1 {
                self.emit("ASLB");
                self.emit("ROLA");
                m >>= 1;
            }
            return;
        }
        self.emit("PSHS X");
        self.emit(format!("LDX #{n}"));
        self.emit("JSR RIMUL");
        self.emit("PULS X");
    }

    /// Zapis D do zmiennej typu prostego.
    pub fn gen_store(&mut self, d: &Desig) {
        let st = if self.size(d.ty) == 1 { "STB" } else { "STD" };
        if let Some(o) = self.direct(d) {
            self.emit(format!("{st} {}", o.fmt(None)));
            return;
        }
        let uses_d = matches!(d.base, Base::Mem(_)) || d.sels.iter().any(|s| matches!(s, Sel::Idx { .. }));
        if uses_d {
            self.emit("PSHS D");
            self.gen_addr(d);
            self.emit("PULS D");
        } else {
            self.gen_addr(d);
        }
        self.emit(format!("{st} ,X"));
    }

    // ------------------------------------------------------------------
    // wartości typów prostych
    // ------------------------------------------------------------------

    /// D = wartość wyrażenia typu prostego.
    pub fn gen(&mut self, e: &Expr) {
        match &e.k {
            EK::Int(v) => self.emit(format!("LDD #{}", v & 0xFFFF)),
            EK::Nil => self.emit("LDD #0"),
            EK::Load(d) => {
                let byte = self.size(d.ty) == 1;
                if let Some(o) = self.direct(d) {
                    if byte {
                        self.emit(format!("LDB {}", o.fmt(None)));
                        self.emit("CLRA");
                    } else {
                        self.emit(format!("LDD {}", o.fmt(None)));
                    }
                } else {
                    self.gen_addr(d);
                    if byte {
                        self.emit("LDB ,X");
                        self.emit("CLRA");
                    } else {
                        self.emit("LDD ,X");
                    }
                }
            }
            EK::Addr(d) => {
                self.gen_addr(d);
                self.emit("TFR X,D");
            }
            EK::Neg(x) => {
                self.gen(x);
                self.emit("COMA");
                self.emit("COMB");
                self.emit("ADDD #1");
            }
            EK::Not(x) => {
                self.gen(x);
                if self.class(e.ty) == Class::Bool {
                    self.emit("EORB #1");
                } else {
                    self.emit("COMA");
                    self.emit("COMB");
                }
            }
            EK::Bin(op, l, r) => self.gen_bin(*op, l, r, e),
            EK::Call(id, args) => self.gen_call(*id, args, None),
            EK::Fn(b, args) => self.gen_fn(*b, args),
            EK::Str(_) | EK::SetLit(_) | EK::SetCons(_) => unreachable!("napis/zbiór jako wartość prosta"),
        }
    }

    fn gen_bin(&mut self, op: Op, l: &Expr, r: &Expr, e: &Expr) {
        if self.class(e.ty) == Class::Bool && (op.is_cmp() || matches!(op, Op::In | Op::And | Op::Or)) {
            // wartość logiczna przez skoki (z obliczaniem skróconym)
            let (f, end) = (self.new_label(), self.new_label());
            self.gen_cond(e, false, &f);
            self.emit("LDD #1");
            self.emit(format!("BRA {end}"));
            self.label(&f);
            self.emit("LDD #0");
            self.label(&end);
            return;
        }
        match op {
            Op::Add | Op::Sub => {
                let ins = if op == Op::Add { "ADDD" } else { "SUBD" };
                if let Some(o) = self.operand(r) {
                    self.gen(l);
                    if !matches!(o, Opd::Imm(0)) {
                        self.emit(format!("{ins} {}", o.fmt(None)));
                    }
                } else if let (Op::Add, Some(o)) = (op, self.operand(l)) {
                    self.gen(r);
                    self.emit(format!("ADDD {}", o.fmt(None)));
                } else {
                    self.gen(r);
                    self.emit("PSHS D");
                    self.gen(l);
                    self.emit(format!("{ins} ,S++"));
                }
            }
            Op::And | Op::Or | Op::Xor => {
                let (a, b) = match op {
                    Op::And => ("ANDA", "ANDB"),
                    Op::Or => ("ORA", "ORB"),
                    _ => ("EORA", "EORB"),
                };
                let o = self.operand(r).map(|o| (o, l)).or_else(|| self.operand(l).map(|o| (o, r)));
                if let Some((o, other)) = o {
                    self.gen(other);
                    self.emit(format!("{a} {}", o.fmt(Some(0))));
                    self.emit(format!("{b} {}", o.fmt(Some(1))));
                } else {
                    self.gen(r);
                    self.emit("PSHS D");
                    self.gen(l);
                    self.emit(format!("{a} ,S+"));
                    self.emit(format!("{b} ,S+"));
                }
            }
            Op::Mul => {
                let pow2 = |e: &Expr| match e.k {
                    EK::Int(v) if v > 0 && v & (v - 1) == 0 => Some(v),
                    _ => None,
                };
                if let Some(n) = pow2(r) {
                    self.gen(l);
                    self.scale(n);
                } else if let Some(n) = pow2(l) {
                    self.gen(r);
                    self.scale(n);
                } else {
                    self.load_x_operand(l, r);
                    self.emit("JSR RIMUL");
                }
            }
            Op::Div | Op::Mod => {
                self.load_x_operand(l, r);
                self.emit("JSR RIDIV");
                if op == Op::Mod {
                    self.emit("TFR X,D");
                }
            }
            Op::Shl | Op::Shr => {
                if let EK::Int(n) = r.k {
                    self.gen(l);
                    let n = n.clamp(0, 16);
                    if n >= 16 {
                        self.emit("LDD #0");
                        return;
                    }
                    let mut n = n;
                    if n >= 8 {
                        if op == Op::Shl {
                            self.emit("TFR B,A");
                            self.emit("CLRB");
                        } else {
                            self.emit("TFR A,B");
                            self.emit("CLRA");
                        }
                        n -= 8;
                    }
                    for _ in 0..n {
                        if op == Op::Shl {
                            self.emit("ASLB");
                            self.emit("ROLA");
                        } else {
                            self.emit("LSRA");
                            self.emit("RORB");
                        }
                    }
                } else {
                    self.load_x_operand(l, r);
                    self.emit(if op == Op::Shl { "JSR RSHL" } else { "JSR RSHR" });
                }
            }
            Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::In => unreachable!(),
        }
    }

    /// D = l, X = r.
    fn load_x_operand(&mut self, l: &Expr, r: &Expr) {
        if let Some(o) = self.operand(r) {
            self.gen(l);
            self.emit(format!("LDX {}", o.fmt(None)));
        } else {
            self.gen(r);
            self.emit("PSHS D");
            self.gen(l);
            self.emit("PULS X");
        }
    }

    /// Skok do `target`, gdy warunek ma wartość `jump_if`.
    pub fn gen_cond(&mut self, e: &Expr, jump_if: bool, target: &str) {
        match &e.k {
            EK::Int(v) => {
                if (*v != 0) == jump_if {
                    self.emit(format!("LBRA {target}"));
                }
            }
            EK::Not(x) if self.class(e.ty) == Class::Bool => self.gen_cond(x, !jump_if, target),
            EK::Bin(Op::And, l, r) if self.class(e.ty) == Class::Bool => {
                if jump_if {
                    let skip = self.new_label();
                    self.gen_cond(l, false, &skip);
                    self.gen_cond(r, true, target);
                    self.label(&skip);
                } else {
                    self.gen_cond(l, false, target);
                    self.gen_cond(r, false, target);
                }
            }
            EK::Bin(Op::Or, l, r) if self.class(e.ty) == Class::Bool => {
                if jump_if {
                    self.gen_cond(l, true, target);
                    self.gen_cond(r, true, target);
                } else {
                    let skip = self.new_label();
                    self.gen_cond(l, true, &skip);
                    self.gen_cond(r, false, target);
                    self.label(&skip);
                }
            }
            EK::Bin(Op::In, l, r) => {
                if self.clobbers_x(l) {
                    self.gen(l);
                    self.emit("PSHS D");
                    self.gen_set(r);
                    self.emit("PULS D");
                } else {
                    self.gen_set(r);
                    self.gen(l);
                }
                self.emit("JSR RSETIN");
                self.emit(format!("{} {target}", if jump_if { "LBNE" } else { "LBEQ" }));
            }
            EK::Bin(op, l, r) if op.is_cmp() => {
                let rel = if jump_if { *op } else { negate(*op) };
                let (cl, cr) = (self.class(l.ty), self.class(r.ty));
                if cl == Class::Set {
                    // = <> <= >=
                    let (a, b) = if *op == Op::Ge { (r, l) } else { (l, r) };
                    self.gen_set(a);
                    self.emit("PSHS X");
                    self.gen_set(b);
                    self.emit("TFR X,Y");
                    self.emit("PULS X");
                    self.emit(if matches!(op, Op::Eq | Op::Ne) { "JSR RSETEQ" } else { "JSR RSETLE" });
                    let yes = matches!(op, Op::Eq | Op::Le | Op::Ge) == jump_if;
                    self.emit(format!("{} {target}", if yes { "LBNE" } else { "LBEQ" }));
                } else if cl == Class::Str || cr == Class::Str {
                    self.gen_str(l);
                    self.emit("PSHS X");
                    self.gen_str(r);
                    self.emit("TFR X,Y");
                    self.emit("PULS X");
                    self.emit("JSR RSTRCMP");
                    self.emit(format!("{} {target}", branch(rel)));
                } else {
                    let rel = if let Some(o) = self.operand(r) {
                        self.gen(l);
                        self.emit(format!("CMPD {}", o.fmt(None)));
                        rel
                    } else if let Some(o) = self.operand(l) {
                        self.gen(r);
                        self.emit(format!("CMPD {}", o.fmt(None)));
                        swap(rel)
                    } else {
                        self.gen(r);
                        self.emit("PSHS D");
                        self.gen(l);
                        self.emit("CMPD ,S++");
                        rel
                    };
                    self.emit(format!("{} {target}", branch(rel)));
                }
            }
            _ => {
                self.gen(e);
                self.emit("TSTB");
                self.emit(format!("{} {target}", if jump_if { "LBNE" } else { "LBEQ" }));
            }
        }
    }

    // ------------------------------------------------------------------
    // napisy
    // ------------------------------------------------------------------

    /// X = adres napisu (stała, zmienna albo wynik w miejscu tymczasowym).
    pub fn gen_str(&mut self, e: &Expr) {
        match &e.k {
            EK::Str(s) => {
                let l = self.str_label(s);
                self.emit(format!("LDX #{l}"));
            }
            EK::Load(d) if self.is_str(d.ty) => self.gen_addr(d),
            _ => {
                let t = self.alloc(256);
                self.gen_str_into(e, t);
                self.emit(format!("LEAX {t},U"));
            }
        }
    }

    /// Napis do miejsca tymczasowego `t` w ramce.
    fn gen_str_into(&mut self, e: &Expr, t: i32) {
        if self.class(e.ty) == Class::Char {
            self.gen(e);
            self.emit(format!("LEAX {t},U"));
            self.emit("JSR RCHSTR");
            return;
        }
        match &e.k {
            EK::Bin(Op::Add, l, r) => {
                self.gen_str_into(l, t);
                self.gen_str(r);
                self.emit(format!("LEAY {t},U"));
                self.emit("JSR RSTRCAT");
            }
            EK::Call(id, args) => {
                self.gen_call(*id, args, Some(t));
            }
            EK::Fn(Bi::Copy, args) => {
                self.emit(format!("LEAX {t},U"));
                self.emit("PSHS X");
                self.gen_str(&args[0]);
                self.emit("PSHS X");
                self.push_args(&args[1..]);
                self.emit("JSR RCOPY");
                self.emit("LEAS 8,S");
            }
            EK::Fn(Bi::ParamStr, args) => {
                self.emit(format!("LEAX {t},U"));
                self.emit("PSHS X");
                self.push_args(&args[0..1]);
                self.emit("JSR RPSTR");
                self.emit("LEAS 4,S");
            }
            _ => {
                self.gen_str(e);
                self.emit(format!("LEAY {t},U"));
                self.emit("LDB #255");
                self.emit("JSR RSTRASG");
            }
        }
    }

    // ------------------------------------------------------------------
    // zbiory
    // ------------------------------------------------------------------

    /// X = adres zbioru (32 bajty).
    pub fn gen_set(&mut self, e: &Expr) {
        match &e.k {
            EK::SetLit(s) => {
                let l = self.set_label(s);
                self.emit(format!("LDX #{l}"));
            }
            EK::Load(d) => self.gen_addr(d),
            _ => {
                let t = self.alloc(32);
                self.gen_set_into(e, t);
                self.emit(format!("LEAX {t},U"));
            }
        }
    }

    fn gen_set_into(&mut self, e: &Expr, t: i32) {
        match &e.k {
            EK::SetCons(items) => {
                self.emit(format!("LEAX {t},U"));
                self.emit("JSR RSETCLR");
                for (a, b) in items {
                    match b {
                        None => {
                            self.gen(a);
                            self.emit(format!("LEAX {t},U"));
                            self.emit("JSR RSETINC");
                        }
                        Some(b) => {
                            self.gen(b);
                            self.emit("PSHS D");
                            self.gen(a);
                            self.emit("PULS Y");
                            self.emit(format!("LEAX {t},U"));
                            self.emit("JSR RSETRNG");
                        }
                    }
                }
            }
            EK::Bin(op @ (Op::Add | Op::Sub | Op::Mul), l, r) => {
                self.gen_set_into(l, t);
                self.gen_set(r);
                self.emit("TFR X,Y");
                self.emit(format!("LEAX {t},U"));
                self.emit(match op {
                    Op::Add => "JSR RSETOR",
                    Op::Sub => "JSR RSETSUB",
                    _ => "JSR RSETAND",
                });
            }
            _ => {
                self.gen_set(e);
                self.emit(format!("LEAY {t},U"));
                self.emit("LDD #32");
                self.emit("JSR RMOVE");
            }
        }
    }

    // ------------------------------------------------------------------
    // wywołania
    // ------------------------------------------------------------------

    /// Wywołanie procedury/funkcji użytkownika; `str_res` – miejsce na wynik-napis.
    pub fn gen_call(&mut self, id: usize, args: &[Arg], str_res: Option<i32>) {
        let p = self.procs[id].clone();
        let mut pushed = 0;
        if let Some(t) = str_res {
            self.emit(format!("LEAX {t},U"));
            self.emit("PSHS X");
            pushed += 2;
        } else if p.ret.is_some_and(|t| self.is_str(t)) {
            // wynik-napis użyty jako wartość prosta – nie powinno się zdarzyć
            unreachable!();
        }
        for (prm, a) in p.params.iter().zip(args) {
            match a {
                Arg::Val(e) => {
                    if self.is_scalar(prm.ty) {
                        self.gen(e);
                        self.emit("PSHS D");
                    } else if self.is_str(prm.ty) {
                        self.gen_str(e);
                        self.emit("PSHS X");
                    } else if self.class(prm.ty) == Class::Set {
                        self.gen_set(e);
                        self.emit("PSHS X");
                    } else {
                        let EK::Load(d) = &e.k else { unreachable!() };
                        self.gen_addr(d);
                        self.emit("PSHS X");
                    }
                    pushed += 2;
                }
                Arg::Ref(d) => {
                    self.gen_addr(d);
                    self.emit("PSHS X");
                    pushed += 2;
                    if prm.ty == T_STR {
                        // napis otwarty: także długość maksymalna
                        self.load_maxlen(d);
                        self.emit("CLRA");
                        self.emit("PSHS D");
                        pushed += 2;
                    }
                }
            }
        }
        if p.sl() {
            self.frame_of(p.level - 1);
            self.emit("PSHS X");
            pushed += 2;
        }
        self.emit(format!("JSR {}", p.label));
        if pushed > 0 {
            self.emit(format!("LEAS {pushed},S"));
        }
    }

    fn gen_fn(&mut self, b: Bi, args: &[Expr]) {
        match b {
            Bi::Odd => {
                self.gen(&args[0]);
                self.emit("ANDB #1");
                self.emit("CLRA");
            }
            Bi::Abs => {
                self.gen(&args[0]);
                let l = self.new_label();
                self.emit("TSTA");
                self.emit(format!("BPL {l}"));
                self.emit("JSR RNEGD");
                self.label(&l);
            }
            Bi::Sqr => {
                self.gen(&args[0]);
                self.emit("TFR D,X");
                self.emit("JSR RIMUL");
            }
            Bi::Length => {
                self.gen_str(&args[0]);
                self.emit("LDB ,X");
                self.emit("CLRA");
            }
            Bi::Pos => {
                self.gen_str(&args[0]);
                self.emit("PSHS X");
                self.gen_str(&args[1]);
                self.emit("PSHS X");
                self.emit("JSR RPOS");
                self.emit("LEAS 4,S");
            }
            Bi::UpCase => {
                self.gen(&args[0]);
                self.emit("JSR RUPCASE");
            }
            Bi::Random => {
                self.gen(&args[0]);
                self.emit("JSR RRANDOM");
            }
            Bi::ReadKey => self.emit("JSR RREADK"),
            Bi::KeyPressed => self.emit("JSR RKEYPR"),
            Bi::Eoln if args.is_empty() => self.emit("JSR REOLN"),
            Bi::Eoln => {
                // linia pliku na chwilę w buforze klawiatury
                self.gen(&args[0]);
                self.emit("TFR D,X");
                self.emit("PSHS X");
                self.emit("JSR RINSW");
                self.emit("JSR REOLN");
                self.emit("PULS X");
                self.emit("PSHS D");
                self.emit("JSR RINSW");
                self.emit("PULS D");
            }
            Bi::Eof | Bi::FileSize | Bi::FilePos => {
                self.gen(&args[0]);
                self.emit("TFR D,X");
                let text = self.file_kind(args[0].ty) == Some(crate::compiler::FileKind::Text);
                self.emit(match b {
                    Bi::Eof if text => "JSR REOFT",
                    Bi::Eof => "JSR REOFB",
                    Bi::FileSize => "JSR RFSIZE",
                    _ => "JSR RFPOS",
                });
            }
            Bi::IOResult => self.emit("JSR RIORS"),
            Bi::MemAvail => self.emit("JSR RMEMAV"),
            Bi::MaxAvail => self.emit("JSR RMAXAV"),
            Bi::ParamCount => self.emit("JSR RPCOUNT"),
            Bi::Hi => {
                self.gen(&args[0]);
                self.emit("TFR A,B");
                self.emit("CLRA");
            }
            Bi::Lo => {
                self.gen(&args[0]);
                self.emit("CLRA");
            }
            Bi::Swap => {
                self.gen(&args[0]);
                self.emit("EXG A,B");
            }
            _ => unreachable!("funkcja {b:?} jako wartość prosta"),
        }
    }
}
