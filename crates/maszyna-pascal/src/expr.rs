//! Wyrażenia: drzewo, analiza składniowa, sprawdzanie typów i obliczanie stałych.

use crate::compiler::*;
use crate::lexer::{Pos, Tok};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
}

impl Op {
    pub fn is_cmp(self) -> bool {
        matches!(self, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge)
    }
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub k: EK,
    pub ty: TypeId,
}

#[derive(Clone, Debug)]
pub enum EK {
    Int(i32),
    Str(Vec<u8>),
    Nil,
    SetLit(Vec<u8>),
    Load(Desig),
    Addr(Desig),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Call(usize, Vec<Arg>),
    Fn(Bi, Vec<Expr>),
    SetCons(Vec<(Expr, Option<Expr>)>),
}

#[derive(Clone, Debug)]
pub enum Arg {
    Val(Expr),
    Ref(Desig),
}

/// Zmienna (z wybranymi elementami, polami, wskazaniami).
#[derive(Clone, Debug)]
pub struct Desig {
    pub base: Base,
    pub sels: Vec<Sel>,
    pub ty: TypeId,
    /// Napis-parametr `var s: string`: (poziom, przesunięcie) długości maksymalnej.
    pub open: Option<(u8, i32)>,
}

#[derive(Clone, Debug)]
pub enum Base {
    Global(String),
    Local { level: u8, off: i32 },
    /// W ramce jest adres zmiennej.
    Ref { level: u8, off: i32 },
    /// Mem[adres], MemW[adres].
    Mem(Box<Expr>),
}

#[derive(Clone, Debug)]
pub enum Sel {
    Off(i32),
    Idx { e: Box<Expr>, lo: i32, size: i32 },
    Deref,
}

impl Desig {
    pub fn of_var(v: &Var) -> Desig {
        let (base, open) = match &v.loc {
            Loc::Global(l) => (Base::Global(l.clone()), None),
            Loc::Local { level, off } => (Base::Local { level: *level, off: *off }, None),
            Loc::Ref { level, off, open } => (Base::Ref { level: *level, off: *off }, open.map(|o| (*level, o))),
        };
        Desig { base, sels: vec![], ty: v.ty, open }
    }

    /// Adres bez obliczeń w czasie działania (tylko stałe przesunięcia).
    pub fn is_static(&self) -> bool {
        !matches!(self.base, Base::Mem(_)) && self.sels.iter().all(|s| matches!(s, Sel::Off(_)))
    }
}

impl Expr {
    pub fn int(v: i32) -> Expr {
        Expr { k: EK::Int(v), ty: T_INT }
    }

    pub fn retype(self, ty: TypeId) -> Expr {
        Expr { k: self.k, ty }
    }
}

/// Wynik 16-bitowy jak na Maszynie.
fn wrap(v: i64) -> i32 {
    (v as u16 as i16) as i32
}

impl Compiler {
    pub fn expression(&mut self) -> R<Expr> {
        let l = self.simple()?;
        let op = match self.tok() {
            Tok::Sym("=") => Op::Eq,
            Tok::Sym("<>") => Op::Ne,
            Tok::Sym("<") => Op::Lt,
            Tok::Sym("<=") => Op::Le,
            Tok::Sym(">") => Op::Gt,
            Tok::Sym(">=") => Op::Ge,
            Tok::Ident(s) if s == "IN" => Op::In,
            _ => return Ok(l),
        };
        let p = self.pos();
        self.advance();
        let r = self.simple()?;
        self.make_bin(op, l, r, p)
    }

    fn simple(&mut self) -> R<Expr> {
        let p = self.pos();
        let neg = if self.accept_sym("-") {
            true
        } else {
            self.accept_sym("+");
            false
        };
        let mut e = if neg && *self.tok() == Tok::Int(32768) {
            self.advance();
            self.term_from(Expr::int(-32768))?
        } else {
            let t = self.term()?;
            if neg {
                self.make_neg(t, p)?
            } else {
                t
            }
        };
        loop {
            let op = match self.tok() {
                Tok::Sym("+") => Op::Add,
                Tok::Sym("-") => Op::Sub,
                Tok::Ident(s) if s == "OR" => Op::Or,
                Tok::Ident(s) if s == "XOR" => Op::Xor,
                _ => return Ok(e),
            };
            let p = self.pos();
            self.advance();
            let r = self.term()?;
            e = self.make_bin(op, e, r, p)?;
        }
    }

    fn term(&mut self) -> R<Expr> {
        let e = self.factor()?;
        self.term_from(e)
    }

    fn term_from(&mut self, mut e: Expr) -> R<Expr> {
        loop {
            let op = match self.tok() {
                Tok::Sym("*") => Op::Mul,
                Tok::Sym("/") => return self.err("dzielenie '/' daje liczbę rzeczywistą (jeszcze nieobsługiwane); dla liczb całkowitych: div"),
                Tok::Ident(s) if s == "DIV" => Op::Div,
                Tok::Ident(s) if s == "MOD" => Op::Mod,
                Tok::Ident(s) if s == "AND" => Op::And,
                Tok::Ident(s) if s == "SHL" => Op::Shl,
                Tok::Ident(s) if s == "SHR" => Op::Shr,
                _ => return Ok(e),
            };
            let p = self.pos();
            self.advance();
            let r = self.factor()?;
            e = self.make_bin(op, e, r, p)?;
        }
    }

    fn factor(&mut self) -> R<Expr> {
        let p = self.pos();
        match self.tok().clone() {
            Tok::Int(32768) => self.err("liczba za duża (integer: -32768..32767)"),
            Tok::Int(v) => {
                self.advance();
                Ok(Expr::int(v))
            }
            Tok::Str(s) => {
                self.advance();
                Ok(self.str_lit(s))
            }
            Tok::Sym("(") => {
                self.advance();
                let e = self.expression()?;
                self.expect_sym(")")?;
                Ok(e)
            }
            Tok::Sym("[") => {
                self.advance();
                self.set_cons(p)
            }
            Tok::Sym("@") => {
                self.advance();
                let d = self.designator()?;
                Ok(Expr { k: EK::Addr(d), ty: T_PTR })
            }
            Tok::Sym("-") | Tok::Sym("+") => self.simple(),
            Tok::Ident(s) if s == "NOT" => {
                self.advance();
                let e = self.factor()?;
                self.make_not(e, p)
            }
            Tok::Ident(s) if s == "NIL" => {
                self.advance();
                Ok(Expr { k: EK::Nil, ty: T_NIL })
            }
            Tok::Ident(s) if !is_kw(&s) => self.ident_factor(s, p),
            _ => self.err(format!("oczekiwano wyrażenia, a jest {}", self.describe())),
        }
    }

    pub fn str_lit(&self, s: Vec<u8>) -> Expr {
        if s.len() == 1 {
            Expr { k: EK::Int(s[0] as i32), ty: T_CHAR }
        } else {
            Expr { k: EK::Str(s), ty: T_STR }
        }
    }

    fn ident_factor(&mut self, name: String, p: Pos) -> R<Expr> {
        if self.lookup_with(&name).is_some() {
            let d = self.designator()?;
            return Ok(Expr { ty: d.ty, k: EK::Load(d) });
        }
        let Some(sym) = self.lookup(&name) else {
            return self.err(format!("nieznana nazwa {}", name.to_ascii_lowercase()));
        };
        match sym {
            Sym::Const(v, t) => {
                self.advance();
                Ok(if t == T_NIL { Expr { k: EK::Nil, ty: T_NIL } } else { Expr { k: EK::Int(v), ty: t } })
            }
            Sym::StrConst(s) => {
                self.advance();
                Ok(self.str_lit(s))
            }
            Sym::SetConst(s, t) => {
                self.advance();
                Ok(Expr { k: EK::SetLit(s), ty: t })
            }
            Sym::Var(_) => {
                let d = self.designator()?;
                Ok(Expr { ty: d.ty, k: EK::Load(d) })
            }
            Sym::Proc(id) => {
                self.advance();
                let pr = self.procs[id].clone();
                let Some(ret) = pr.ret else {
                    return Err(self.error_at(p, format!("procedura {} nie zwraca wartości", name.to_ascii_lowercase())));
                };
                let args = self.call_args(&pr)?;
                Ok(Expr { k: EK::Call(id, args), ty: ret })
            }
            Sym::Type(t) => {
                // rzutowanie typu: integer(x), char(x), TEnum(x)
                self.advance();
                self.expect_sym("(")?;
                let e = self.expression()?;
                self.expect_sym(")")?;
                let ok = (self.is_ordinal(t) && self.is_ordinal(e.ty))
                    || (self.class(t) == Class::Ptr && (self.class(e.ty) == Class::Ptr || self.class(e.ty) == Class::Int || e.ty == T_NIL))
                    || (self.class(t) == Class::Int && self.class(e.ty) == Class::Ptr);
                if !ok {
                    return Err(self.error_at(p, format!("nie można zamienić {} na {}", self.type_name(e.ty), self.type_name(t))));
                }
                // byte(300) = 44: zmiana na typ 1-bajtowy obcina starszy bajt
                let e = if self.size(t) == 1 && self.size(e.ty) == 2 { self.make_bin(Op::And, e.retype(T_INT), Expr::int(255), p)? } else { e };
                Ok(e.retype(t))
            }
            Sym::Builtin(b) => {
                self.advance();
                self.builtin_fn(b, p)
            }
        }
    }

    /// Zmienna z selektorami `[i]`, `.pole`, `^`.
    pub fn designator(&mut self) -> R<Desig> {
        let p = self.pos();
        let name = self.ident()?;
        let mut d = match self.lookup_with(&name) {
            Some(d) => d,
            None => match self.lookup(&name) {
                Some(Sym::Var(v)) => Desig::of_var(&v),
                Some(Sym::Builtin(b @ (Bi::Mem | Bi::MemW))) => {
                    self.expect_sym("[")?;
                    let a = self.expression()?;
                    if !matches!(self.class(a.ty), Class::Int | Class::Ptr) {
                        return Err(self.error_at(p, "mem[adres]: adres to liczba"));
                    }
                    self.expect_sym("]")?;
                    let ty = if b == Bi::Mem { T_BYTE } else { T_INT };
                    Desig { base: Base::Mem(Box::new(a)), sels: vec![], ty, open: None }
                }
                Some(Sym::Proc(id)) => {
                    return Err(self.error_at(p, format!("{} to procedura, nie zmienna", self.procs[id].name.to_ascii_lowercase())))
                }
                Some(_) => return Err(self.error_at(p, format!("{} nie jest zmienną", name.to_ascii_lowercase()))),
                None => return Err(self.error_at(p, format!("nieznana nazwa {}", name.to_ascii_lowercase()))),
            },
        };
        loop {
            let sp = self.pos();
            if self.accept_sym("[") {
                loop {
                    let ip = self.pos();
                    let e = self.expression()?;
                    match self.ty(d.ty).k.clone() {
                        TK::Array { lo, hi, index, elem } => {
                            if !self.assignable(index, e.ty) {
                                return Err(self.error_at(ip, format!("indeks: oczekiwano {}, a jest {}", self.type_name(index), self.type_name(e.ty))));
                            }
                            let size = self.size(elem);
                            if let EK::Int(v) = e.k {
                                if v < lo || v > hi {
                                    return Err(self.error_at(ip, format!("indeks {v} poza zakresem {lo}..{hi}")));
                                }
                                d.sels.push(Sel::Off((v - lo) * size));
                            } else {
                                d.sels.push(Sel::Idx { e: Box::new(e), lo, size });
                            }
                            d.ty = elem;
                        }
                        TK::Str(max) => {
                            if self.class(e.ty) != Class::Int {
                                return Err(self.error_at(ip, "indeks napisu musi być liczbą"));
                            }
                            if let EK::Int(v) = e.k {
                                if v < 0 || v > max as i32 {
                                    return Err(self.error_at(ip, format!("indeks {v} poza zakresem 0..{max}")));
                                }
                                d.sels.push(Sel::Off(v));
                            } else {
                                d.sels.push(Sel::Idx { e: Box::new(e), lo: 0, size: 1 });
                            }
                            d.ty = T_CHAR;
                        }
                        _ => return Err(self.error_at(sp, "[ ] można użyć tylko dla tablicy albo napisu")),
                    }
                    d.open = None;
                    if !self.accept_sym(",") {
                        break;
                    }
                }
                self.expect_sym("]")?;
            } else if self.accept_sym(".") {
                let fp = self.pos();
                let f = self.ident()?;
                let TK::Record(fields) = &self.ty(d.ty).k else {
                    return Err(self.error_at(sp, "'.' można użyć tylko dla rekordu"));
                };
                let Some((_, ft, off)) = fields.iter().find(|x| x.0 == f).cloned() else {
                    return Err(self.error_at(fp, format!("rekord nie ma pola {}", f.to_ascii_lowercase())));
                };
                d.sels.push(Sel::Off(off));
                d.ty = ft;
                d.open = None;
            } else if self.accept_sym("^") {
                let TK::Ptr(t) = self.ty(self.base(d.ty)).k else {
                    return Err(self.error_at(sp, "'^' można użyć tylko dla wskaźnika"));
                };
                if t == UNTYPED {
                    return Err(self.error_at(sp, "wskaźnik bez typu (pointer) nie wskazuje na zmienną"));
                }
                d.sels.push(Sel::Deref);
                d.ty = t;
                d.open = None;
            } else {
                return Ok(d);
            }
        }
    }

    fn set_cons(&mut self, p: Pos) -> R<Expr> {
        let mut items: Vec<(Expr, Option<Expr>)> = vec![];
        let mut elem: Option<TypeId> = None;
        if !self.accept_sym("]") {
            loop {
                let ep = self.pos();
                let a = self.expression()?;
                let b = if self.accept_sym("..") { Some(self.expression()?) } else { None };
                for e in std::iter::once(&a).chain(b.iter()) {
                    if !self.is_ordinal(e.ty) {
                        return Err(self.error_at(ep, "element zbioru musi być typu porządkowego"));
                    }
                    match elem {
                        None => elem = Some(e.ty),
                        Some(t) if self.class(t) != self.class(e.ty) => return Err(self.error_at(ep, "elementy zbioru różnych typów")),
                        _ => {}
                    }
                    if let EK::Int(v) = e.k {
                        if !(0..=255).contains(&v) {
                            return Err(self.error_at(ep, "element zbioru poza zakresem 0..255"));
                        }
                    }
                }
                items.push((a, b));
                if !self.accept_sym(",") {
                    break;
                }
            }
            self.expect_sym("]")?;
        }
        let ty = match elem {
            Some(t) => self.set_of(t),
            None => T_SETANY,
        };
        let _ = p;
        // wszystkie elementy stałe → stała
        if items.iter().all(|(a, b)| matches!(a.k, EK::Int(_)) && b.as_ref().is_none_or(|b| matches!(b.k, EK::Int(_)))) {
            let mut bits = vec![0u8; 32];
            for (a, b) in &items {
                let EK::Int(lo) = a.k else { unreachable!() };
                let hi = match b {
                    Some(Expr { k: EK::Int(h), .. }) => *h,
                    _ => lo,
                };
                for v in lo..=hi {
                    bits[v as usize / 8] |= 1 << (v % 8);
                }
            }
            return Ok(Expr { k: EK::SetLit(bits), ty });
        }
        Ok(Expr { k: EK::SetCons(items), ty })
    }

    pub fn make_neg(&mut self, e: Expr, p: Pos) -> R<Expr> {
        if self.class(e.ty) != Class::Int {
            return Err(self.error_at(p, format!("minus przed wartością typu {}", self.type_name(e.ty))));
        }
        Ok(match e.k {
            EK::Int(v) => Expr::int(wrap(-(v as i64))),
            _ => Expr { k: EK::Neg(Box::new(e)), ty: T_INT },
        })
    }

    pub fn make_not(&mut self, e: Expr, p: Pos) -> R<Expr> {
        match self.class(e.ty) {
            Class::Bool => Ok(match e.k {
                EK::Int(v) => Expr { k: EK::Int(1 - v), ty: T_BOOL },
                _ => Expr { k: EK::Not(Box::new(e)), ty: T_BOOL },
            }),
            Class::Int => Ok(match e.k {
                EK::Int(v) => Expr::int(wrap(!(v as i64))),
                _ => Expr { k: EK::Not(Box::new(e)), ty: T_INT },
            }),
            _ => Err(self.error_at(p, format!("NOT przed wartością typu {}", self.type_name(e.ty)))),
        }
    }

    pub fn make_bin(&mut self, op: Op, l: Expr, r: Expr, p: Pos) -> R<Expr> {
        let (cl, cr) = (self.class(l.ty), self.class(r.ty));
        let bad = |c: &Compiler| {
            Err(c.error_at(p, format!("niezgodne typy: {} i {} (operator {})", c.type_name(l.ty), c.type_name(r.ty), op_name(op))))
        };
        let strlike = |c: Class| c == Class::Str || c == Class::Char;
        use Op::*;
        // liczby całkowite
        if cl == Class::Int && cr == Class::Int && op != In {
            if let (EK::Int(a), EK::Int(b)) = (&l.k, &r.k) {
                let (a, b) = (*a as i64, *b as i64);
                let v = match op {
                    Add => wrap(a + b),
                    Sub => wrap(a - b),
                    Mul => wrap(a * b),
                    Div | Mod if b == 0 => return Err(self.error_at(p, "dzielenie przez zero")),
                    Div => wrap(a / b),
                    Mod => wrap(a % b),
                    And => wrap(a & b),
                    Or => wrap(a | b),
                    Xor => wrap(a ^ b),
                    Shl => wrap(((a as u16 as u32) << (b.clamp(0, 16) as u32)) as i64),
                    Shr => wrap(((a as u16 as u32) >> (b.clamp(0, 16) as u32)) as i64),
                    Eq => (a == b) as i32,
                    Ne => (a != b) as i32,
                    Lt => (a < b) as i32,
                    Le => (a <= b) as i32,
                    Gt => (a > b) as i32,
                    Ge => (a >= b) as i32,
                    In => unreachable!(),
                };
                return Ok(Expr { k: EK::Int(v), ty: if op.is_cmp() { T_BOOL } else { T_INT } });
            }
            let ty = if op.is_cmp() { T_BOOL } else { T_INT };
            return Ok(Expr { k: EK::Bin(op, Box::new(l), Box::new(r)), ty });
        }
        match op {
            Add if strlike(cl) && strlike(cr) => {
                let lit = |e: &Expr| match &e.k {
                    EK::Str(s) => Some(s.clone()),
                    EK::Int(c) if e.ty != T_STR => Some(vec![*c as u8]),
                    _ => None,
                };
                if let (Some(a), Some(b)) = (lit(&l), lit(&r)) {
                    let mut s = a;
                    s.extend(b);
                    s.truncate(255);
                    return Ok(Expr { k: EK::Str(s), ty: T_STR });
                }
                Ok(Expr { k: EK::Bin(op, Box::new(l), Box::new(r)), ty: T_STR })
            }
            Add | Sub | Mul if cl == Class::Set && cr == Class::Set => {
                if !self.assignable(l.ty, r.ty) {
                    return bad(self);
                }
                let ty = if l.ty == T_SETANY { r.ty } else { l.ty };
                if let (EK::SetLit(a), EK::SetLit(b)) = (&l.k, &r.k) {
                    let s = a
                        .iter()
                        .zip(b)
                        .map(|(x, y)| match op {
                            Add => x | y,
                            Sub => x & !y,
                            _ => x & y,
                        })
                        .collect();
                    return Ok(Expr { k: EK::SetLit(s), ty });
                }
                Ok(Expr { k: EK::Bin(op, Box::new(l), Box::new(r)), ty })
            }
            And | Or | Xor if cl == Class::Bool && cr == Class::Bool => {
                if let (EK::Int(a), EK::Int(b)) = (&l.k, &r.k) {
                    let v = match op {
                        And => a & b,
                        Or => a | b,
                        _ => a ^ b,
                    };
                    return Ok(Expr { k: EK::Int(v), ty: T_BOOL });
                }
                Ok(Expr { k: EK::Bin(op, Box::new(l), Box::new(r)), ty: T_BOOL })
            }
            In => {
                let TK::Set(elem) = self.ty(r.ty).k else { return bad(self) };
                if !self.is_ordinal(l.ty) || (r.ty != T_SETANY && self.class(elem) != cl) {
                    return bad(self);
                }
                if let (EK::Int(v), EK::SetLit(s)) = (&l.k, &r.k) {
                    let inside = (0..=255).contains(v) && s[*v as usize / 8] & (1 << (v % 8)) != 0;
                    return Ok(Expr { k: EK::Int(inside as i32), ty: T_BOOL });
                }
                Ok(Expr { k: EK::Bin(op, Box::new(l), Box::new(r)), ty: T_BOOL })
            }
            _ if op.is_cmp() => {
                let ok = if self.is_ordinal(l.ty) && self.is_ordinal(r.ty) {
                    cl == cr
                } else if strlike(cl) && strlike(cr) {
                    true
                } else if matches!(cl, Class::Ptr | Class::Nil) && matches!(cr, Class::Ptr | Class::Nil) {
                    matches!(op, Eq | Ne)
                } else if cl == Class::Set && cr == Class::Set {
                    matches!(op, Eq | Ne | Le | Ge) && (self.assignable(l.ty, r.ty))
                } else {
                    false
                };
                if !ok {
                    return bad(self);
                }
                if let (EK::Int(a), EK::Int(b)) = (&l.k, &r.k) {
                    let v = match op {
                        Eq => a == b,
                        Ne => a != b,
                        Lt => a < b,
                        Le => a <= b,
                        Gt => a > b,
                        _ => a >= b,
                    };
                    return Ok(Expr { k: EK::Int(v as i32), ty: T_BOOL });
                }
                Ok(Expr { k: EK::Bin(op, Box::new(l), Box::new(r)), ty: T_BOOL })
            }
            _ => bad(self),
        }
    }

    /// Stała całkowita (np. długość napisu, granica).
    pub fn const_int(&mut self) -> R<i32> {
        let (v, t) = self.const_ordinal()?;
        if self.class(t) != Class::Int {
            return self.err("oczekiwano stałej liczbowej");
        }
        Ok(v)
    }

    pub fn const_ordinal(&mut self) -> R<(i32, TypeId)> {
        let p = self.pos();
        let e = self.simple()?;
        match e.k {
            EK::Int(v) if self.is_ordinal(e.ty) => Ok((v, e.ty)),
            _ => Err(self.error_at(p, "oczekiwano stałej")),
        }
    }

    fn one_arg(&mut self) -> R<Expr> {
        self.expect_sym("(")?;
        let e = self.expression()?;
        self.expect_sym(")")?;
        Ok(e)
    }

    /// Typ albo zmienna jako argument SizeOf/High/Low.
    fn type_or_var(&mut self) -> R<TypeId> {
        self.expect_sym("(")?;
        let t = match self.tok().clone() {
            Tok::Ident(n) if n == "STRING" => {
                self.advance();
                T_STR
            }
            Tok::Ident(n) => match self.lookup(&n) {
                Some(Sym::Type(t)) if self.lookup_with(&n).is_none() => {
                    self.advance();
                    t
                }
                _ => self.designator()?.ty,
            },
            _ => return self.err("oczekiwano typu albo zmiennej"),
        };
        self.expect_sym(")")?;
        Ok(t)
    }

    fn builtin_fn(&mut self, b: Bi, p: Pos) -> R<Expr> {
        use Bi::*;
        let need = |c: &Compiler, e: &Expr, cls: &[Class], what: &str| -> R<()> {
            if cls.contains(&c.class(e.ty)) {
                Ok(())
            } else {
                Err(c.error_at(p, format!("{what}: zły typ argumentu ({})", c.type_name(e.ty))))
            }
        };
        let f = |b: Bi, args: Vec<Expr>, ty: TypeId| Expr { k: EK::Fn(b, args), ty };
        Ok(match b {
            Ord => {
                let e = self.one_arg()?;
                if !self.is_ordinal(e.ty) && self.class(e.ty) != Class::Ptr {
                    return Err(self.error_at(p, "ord: argument typu porządkowego"));
                }
                e.retype(T_INT)
            }
            Chr => {
                let e = self.one_arg()?;
                need(self, &e, &[Class::Int], "chr")?;
                e.retype(T_CHAR)
            }
            Ptr => {
                let e = self.one_arg()?;
                need(self, &e, &[Class::Int], "ptr")?;
                e.retype(T_PTR)
            }
            Odd => {
                let e = self.one_arg()?;
                need(self, &e, &[Class::Int], "odd")?;
                match e.k {
                    EK::Int(v) => Expr { k: EK::Int(v & 1), ty: T_BOOL },
                    _ => f(Odd, vec![e], T_BOOL),
                }
            }
            Abs | Sqr => {
                let e = self.one_arg()?;
                need(self, &e, &[Class::Int], "abs/sqr")?;
                match e.k {
                    EK::Int(v) => Expr::int(if b == Abs { wrap((v as i64).abs()) } else { wrap(v as i64 * v as i64) }),
                    _ => f(b, vec![e], T_INT),
                }
            }
            Succ | Pred => {
                let e = self.one_arg()?;
                if !self.is_ordinal(e.ty) {
                    return Err(self.error_at(p, "succ/pred: argument typu porządkowego"));
                }
                let t = e.ty;
                let r = self.make_bin(if b == Succ { Op::Add } else { Op::Sub }, e.retype(T_INT), Expr::int(1), p)?;
                r.retype(self.base(t))
            }
            Length => {
                let e = self.one_arg()?;
                need(self, &e, &[Class::Str, Class::Char], "length")?;
                match &e.k {
                    EK::Str(s) => Expr::int(s.len() as i32),
                    _ if self.class(e.ty) == Class::Char => Expr::int(1),
                    _ => f(Length, vec![e], T_INT),
                }
            }
            Copy => {
                self.expect_sym("(")?;
                let s = self.str_expr()?;
                self.expect_sym(",")?;
                let i = self.expr_of(T_INT)?;
                self.expect_sym(",")?;
                let n = self.expr_of(T_INT)?;
                self.expect_sym(")")?;
                f(Copy, vec![s, i, n], T_STR)
            }
            Concat => {
                self.expect_sym("(")?;
                let mut e = self.str_expr()?;
                while self.accept_sym(",") {
                    let q = self.pos();
                    let r = self.str_expr()?;
                    e = self.make_bin(Op::Add, e, r, q)?;
                }
                self.expect_sym(")")?;
                e.retype(T_STR)
            }
            Bi::Pos => {
                self.expect_sym("(")?;
                let a = self.str_expr()?;
                self.expect_sym(",")?;
                let s = self.str_expr()?;
                self.expect_sym(")")?;
                f(Bi::Pos, vec![a, s], T_INT)
            }
            UpCase => {
                let e = self.one_arg()?;
                need(self, &e, &[Class::Char], "upcase")?;
                match e.k {
                    EK::Int(c) => Expr { k: EK::Int((c as u8).to_ascii_uppercase() as i32), ty: T_CHAR },
                    _ => f(UpCase, vec![e], T_CHAR),
                }
            }
            Random => {
                if !self.is_sym("(") {
                    return Err(self.error_at(p, "random bez argumentu daje liczbę rzeczywistą (jeszcze nieobsługiwane); użyj random(n)"));
                }
                let e = self.one_arg()?;
                need(self, &e, &[Class::Int], "random")?;
                f(Random, vec![e], T_INT)
            }
            ReadKey => f(ReadKey, vec![], T_CHAR),
            KeyPressed => f(KeyPressed, vec![], T_BOOL),
            Eoln | Eof | FileSize | FilePos => {
                if b == Eoln && !self.is_sym("(") {
                    return Ok(f(Eoln, vec![], T_BOOL));
                }
                if b == Eof && !self.is_sym("(") {
                    return Err(self.error_at(p, "eof: podaj plik, np. eof(f)"));
                }
                self.expect_sym("(")?;
                let d = self.file_var(match b {
                    Eoln => Some(true),
                    FileSize | FilePos => Some(false),
                    _ => None,
                })?;
                self.expect_sym(")")?;
                let ft = d.ty;
                f(b, vec![Expr { k: EK::Addr(d), ty: ft }], if matches!(b, Eoln | Eof) { T_BOOL } else { T_INT })
            }
            IOResult => {
                self.uses_files = true;
                f(IOResult, vec![], T_INT)
            }
            MemAvail | MaxAvail | ParamCount => f(b, vec![], T_INT),
            Hi | Lo | Swap => {
                let e = self.one_arg()?;
                need(self, &e, &[Class::Int], "hi/lo/swap")?;
                match e.k {
                    EK::Int(v) => {
                        let v = v as u16;
                        match b {
                            Hi => Expr { k: EK::Int((v >> 8) as i32), ty: T_BYTE },
                            Lo => Expr { k: EK::Int((v & 0xFF) as i32), ty: T_BYTE },
                            _ => Expr::int(v.swap_bytes() as i16 as i32),
                        }
                    }
                    _ => f(b, vec![e], if b == Swap { T_INT } else { T_BYTE }),
                }
            }
            SizeOf => {
                let t = self.type_or_var()?;
                Expr::int(self.size(t))
            }
            High | Low => {
                let t = self.type_or_var()?;
                let (v, ty) = match self.ty(t).k.clone() {
                    TK::Array { lo, hi, index, .. } => (if b == High { hi } else { lo }, self.base(index)),
                    TK::Str(n) => (if b == High { n as i32 } else { 0 }, T_INT),
                    _ if self.is_ordinal(t) => {
                        let (lo, hi) = self.bounds(t);
                        (if b == High { hi } else { lo }, self.base(t))
                    }
                    _ => return Err(self.error_at(p, "high/low: typ porządkowy, tablica albo napis")),
                };
                Expr { k: EK::Int(v), ty }
            }
            ParamStr => {
                let e = self.one_arg()?;
                need(self, &e, &[Class::Int], "paramstr")?;
                f(ParamStr, vec![e], T_STR)
            }
            Mem | MemW => {
                self.p -= 1;
                let d = self.designator()?;
                Expr { ty: d.ty, k: EK::Load(d) }
            }
            Addr => {
                self.expect_sym("(")?;
                let d = self.designator()?;
                self.expect_sym(")")?;
                Expr { k: EK::Addr(d), ty: T_PTR }
            }
            _ => return Err(self.error_at(p, "to jest procedura, nie zwraca wartości")),
        })
    }
}

fn op_name(op: Op) -> &'static str {
    use Op::*;
    match op {
        Add => "+",
        Sub => "-",
        Mul => "*",
        Div => "div",
        Mod => "mod",
        And => "and",
        Or => "or",
        Xor => "xor",
        Shl => "shl",
        Shr => "shr",
        Eq => "=",
        Ne => "<>",
        Lt => "<",
        Le => "<=",
        Gt => ">",
        Ge => ">=",
        In => "in",
    }
}
