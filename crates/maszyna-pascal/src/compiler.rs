//! Kompilator: typy, symbole, deklaracje i instrukcje (jeden przebieg, kod generowany
//! od razu podczas analizy; wyrażenia najpierw budowane jako drzewo – expr.rs, gen.rs).

use crate::expr::{Arg, Base, Desig, EK, Expr, Sel};
use crate::lexer::{Pos, Tok, Token, KEYWORDS};
use crate::Error;
use std::collections::HashMap;
use std::fmt::Write;

pub type R<T> = Result<T, Error>;
pub type TypeId = usize;

pub const T_INT: TypeId = 0;
pub const T_BYTE: TypeId = 1;
pub const T_CHAR: TypeId = 2;
pub const T_BOOL: TypeId = 3;
pub const T_STR: TypeId = 4;
pub const T_NIL: TypeId = 5;
pub const T_PTR: TypeId = 6;
pub const T_SETANY: TypeId = 7;
pub const T_TEXT: TypeId = 8;
/// Plik bez typu (`file`).
pub const T_FILE: TypeId = 9;
/// Rozmiar zmiennej plikowej (FileRec w rt/files.asm) i pliku tekstowego (z linią).
pub const FILEREC: i32 = 180;
pub const TEXTREC: i32 = 180 + 259;
/// Cel wskaźnika bez typu (`pointer`).
pub const UNTYPED: TypeId = usize::MAX;

#[derive(Clone, Debug)]
pub enum TK {
    Int,
    Byte,
    Char,
    Bool,
    Enum(Vec<String>),
    Sub { base: TypeId, lo: i32, hi: i32 },
    Str(u8),
    Array { lo: i32, hi: i32, index: TypeId, elem: TypeId },
    Record(Vec<(String, TypeId, i32)>),
    Ptr(TypeId),
    Set(TypeId),
    Nil,
    /// `file` (None) albo `file of T`.
    File(Option<TypeId>),
    Text,
}

/// Rodzaj pliku.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileKind {
    Text,
    Untyped,
    Typed(TypeId),
}

#[derive(Clone, Debug)]
pub struct TypeDef {
    pub k: TK,
    pub size: i32,
}

/// Rodzaj typu przy sprawdzaniu zgodności.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Int,
    Char,
    Bool,
    Enum(TypeId),
    Str,
    Ptr,
    Set,
    Array,
    Record,
    Nil,
    File,
}

#[derive(Clone, Debug)]
pub enum Loc {
    Global(String),
    /// Zmienna w ramce procedury poziomu `level` (przesunięcie względem U).
    Local { level: u8, off: i32 },
    /// Parametr `var`: w ramce jest adres; `open` – przesunięcie długości maks. napisu.
    Ref { level: u8, off: i32, open: Option<i32> },
}

#[derive(Clone, Debug)]
pub struct Var {
    pub ty: TypeId,
    pub loc: Loc,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bi {
    Write,
    Writeln,
    Read,
    Readln,
    Inc,
    Dec,
    New,
    Dispose,
    Halt,
    Exit,
    Break,
    Continue,
    FillChar,
    Move,
    Str,
    Val,
    Delete,
    Insert,
    Randomize,
    ClrScr,
    ClrEol,
    GotoXY,
    Delay,
    // funkcje
    Ord,
    Chr,
    Odd,
    Abs,
    Sqr,
    Succ,
    Pred,
    Length,
    Copy,
    Concat,
    Pos,
    UpCase,
    Random,
    ReadKey,
    KeyPressed,
    Eoln,
    Hi,
    Lo,
    Swap,
    SizeOf,
    MemAvail,
    MaxAvail,
    ParamCount,
    ParamStr,
    High,
    Low,
    Mem,
    MemW,
    Addr,
    Ptr,
    // pliki
    Assign,
    Reset,
    Rewrite,
    Append,
    Close,
    Erase,
    Rename,
    Seek,
    LongSeek,
    BlockRead,
    BlockWrite,
    Flush,
    Eof,
    FileSize,
    FilePos,
    IOResult,
    GetDate,
    GetTime,
    SetDate,
    SetTime,
}

#[derive(Clone, Debug)]
pub enum Sym {
    Const(i32, TypeId),
    StrConst(Vec<u8>),
    SetConst(Vec<u8>, TypeId),
    Type(TypeId),
    Var(Var),
    Proc(usize),
    Builtin(Bi),
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub ty: TypeId,
    pub var: bool,
}

#[derive(Clone, Debug)]
pub struct Proc {
    pub name: String,
    pub label: String,
    /// Poziom treści procedury (1 = zadeklarowana w programie głównym).
    pub level: u8,
    pub params: Vec<Param>,
    pub ret: Option<TypeId>,
    pub defined: bool,
    /// Wynik funkcji: zmienna lokalna (typy proste) albo adres w parametrze (napisy).
    pub res: Option<Loc>,
}

impl Proc {
    pub fn sl(&self) -> bool {
        self.level >= 2
    }
}

pub enum Scope {
    Block(HashMap<String, Sym>),
    With(Desig),
}

/// Procedura w trakcie kompilacji.
pub struct Routine {
    pub code: Vec<String>,
    pub level: u8,
    /// Następne wolne miejsce w ramce (przesunięcia ujemne, w dół od U).
    pub cur: i32,
    pub min: i32,
    pub exit: String,
    /// (continue, break) bieżących pętli.
    pub loops: Vec<(String, String)>,
    pub proc: Option<usize>,
}

pub struct Compiler {
    toks: Vec<Token>,
    pub(crate) p: usize,
    files: Vec<String>,
    pub types: Vec<TypeDef>,
    pub scopes: Vec<Scope>,
    pub procs: Vec<Proc>,
    pub rt: Vec<Routine>,
    out: String,
    data: String,
    bss: String,
    nlabel: u32,
    strpool: HashMap<Vec<u8>, String>,
    setpool: HashMap<Vec<u8>, String>,
    settypes: HashMap<TypeId, TypeId>,
    /// Wskaźniki na typy zdefiniowane dalej w sekcji TYPE.
    pending_ptr: Vec<(TypeId, String, Pos)>,
    /// Program używa plików (dołączana jest część biblioteki rt/files.asm).
    pub uses_files: bool,
}

pub fn is_kw(s: &str) -> bool {
    KEYWORDS.contains(&s)
}

impl Compiler {
    pub fn new(toks: Vec<Token>, files: Vec<String>) -> Self {
        let t = |k, size| TypeDef { k, size };
        let mut c = Compiler {
            toks,
            p: 0,
            files,
            types: vec![
                t(TK::Int, 2),
                t(TK::Byte, 1),
                t(TK::Char, 1),
                t(TK::Bool, 1),
                t(TK::Str(255), 256),
                t(TK::Nil, 2),
                t(TK::Ptr(UNTYPED), 2),
                t(TK::Set(T_INT), 32),
                t(TK::Text, TEXTREC),
                t(TK::File(None), FILEREC),
            ],
            scopes: vec![],
            procs: vec![],
            rt: vec![],
            out: String::new(),
            data: String::new(),
            bss: String::new(),
            nlabel: 0,
            strpool: HashMap::new(),
            setpool: HashMap::new(),
            settypes: HashMap::new(),
            pending_ptr: vec![],
            uses_files: false,
        };
        let mut g = HashMap::new();
        for (n, ty) in [("INTEGER", T_INT), ("BYTE", T_BYTE), ("CHAR", T_CHAR), ("BOOLEAN", T_BOOL), ("POINTER", T_PTR), ("TEXT", T_TEXT)] {
            g.insert(n.to_string(), Sym::Type(ty));
        }
        g.insert("TRUE".into(), Sym::Const(1, T_BOOL));
        g.insert("FALSE".into(), Sym::Const(0, T_BOOL));
        g.insert("MAXINT".into(), Sym::Const(32767, T_INT));
        use Bi::*;
        for (n, b) in [
            ("WRITE", Write),
            ("WRITELN", Writeln),
            ("READ", Read),
            ("READLN", Readln),
            ("INC", Inc),
            ("DEC", Dec),
            ("NEW", New),
            ("DISPOSE", Dispose),
            ("HALT", Halt),
            ("EXIT", Exit),
            ("BREAK", Break),
            ("CONTINUE", Continue),
            ("FILLCHAR", FillChar),
            ("MOVE", Move),
            ("STR", Str),
            ("VAL", Val),
            ("DELETE", Delete),
            ("INSERT", Insert),
            ("RANDOMIZE", Randomize),
            ("CLRSCR", ClrScr),
            ("CLREOL", ClrEol),
            ("GOTOXY", GotoXY),
            ("DELAY", Delay),
            ("ORD", Ord),
            ("CHR", Chr),
            ("ODD", Odd),
            ("ABS", Abs),
            ("SQR", Sqr),
            ("SUCC", Succ),
            ("PRED", Pred),
            ("LENGTH", Length),
            ("COPY", Copy),
            ("CONCAT", Concat),
            ("POS", Pos),
            ("UPCASE", UpCase),
            ("RANDOM", Random),
            ("READKEY", ReadKey),
            ("KEYPRESSED", KeyPressed),
            ("EOLN", Eoln),
            ("HI", Hi),
            ("LO", Lo),
            ("SWAP", Swap),
            ("SIZEOF", SizeOf),
            ("MEMAVAIL", MemAvail),
            ("MAXAVAIL", MaxAvail),
            ("PARAMCOUNT", ParamCount),
            ("PARAMSTR", ParamStr),
            ("HIGH", High),
            ("LOW", Low),
            ("MEM", Mem),
            ("MEMW", MemW),
            ("ADDR", Addr),
            ("PTR", Ptr),
            ("ASSIGN", Assign),
            ("RESET", Reset),
            ("REWRITE", Rewrite),
            ("APPEND", Append),
            ("CLOSE", Close),
            ("ERASE", Erase),
            ("RENAME", Rename),
            ("SEEK", Seek),
            ("LONGSEEK", LongSeek),
            ("BLOCKREAD", BlockRead),
            ("BLOCKWRITE", BlockWrite),
            ("FLUSH", Flush),
            ("EOF", Eof),
            ("FILESIZE", FileSize),
            ("FILEPOS", FilePos),
            ("IORESULT", IOResult),
            ("GETDATE", GetDate),
            ("GETTIME", GetTime),
            ("SETDATE", SetDate),
            ("SETTIME", SetTime),
        ] {
            g.insert(n.to_string(), Sym::Builtin(b));
        }
        c.scopes.push(Scope::Block(g));
        c
    }

    // ------------------------------------------------------------------
    // symbole wejściowe
    // ------------------------------------------------------------------

    pub fn tok(&self) -> &Tok {
        &self.toks[self.p].tok
    }

    pub fn pos(&self) -> Pos {
        self.toks[self.p].pos
    }

    pub fn advance(&mut self) {
        if self.p + 1 < self.toks.len() {
            self.p += 1;
        }
    }

    pub fn err<T>(&self, msg: impl Into<String>) -> R<T> {
        Err(self.error_at(self.pos(), msg))
    }

    pub fn error_at(&self, pos: Pos, msg: impl Into<String>) -> Error {
        Error { file: self.files.get(pos.file as usize).cloned().unwrap_or_default(), line: pos.line, col: pos.col, msg: msg.into() }
    }

    pub fn is_kw(&self, kw: &str) -> bool {
        matches!(self.tok(), Tok::Ident(s) if s == kw)
    }

    pub fn accept_kw(&mut self, kw: &str) -> bool {
        if self.is_kw(kw) {
            self.advance();
            true
        } else {
            false
        }
    }

    pub fn expect_kw(&mut self, kw: &str) -> R<()> {
        if self.accept_kw(kw) {
            Ok(())
        } else {
            self.err(format!("oczekiwano {kw}, a jest {}", self.describe()))
        }
    }

    pub fn is_sym(&self, s: &str) -> bool {
        matches!(self.tok(), Tok::Sym(x) if *x == s)
    }

    pub fn accept_sym(&mut self, s: &str) -> bool {
        if self.is_sym(s) {
            self.advance();
            true
        } else {
            false
        }
    }

    pub fn expect_sym(&mut self, s: &str) -> R<()> {
        if self.accept_sym(s) {
            Ok(())
        } else {
            self.err(format!("oczekiwano '{s}', a jest {}", self.describe()))
        }
    }

    pub fn describe(&self) -> String {
        match self.tok() {
            Tok::Ident(s) if is_kw(s) => s.clone(),
            Tok::Ident(s) => format!("'{}'", s.to_ascii_lowercase()),
            Tok::Int(v) => v.to_string(),
            Tok::Str(_) => "napis".into(),
            Tok::Sym(s) => format!("'{s}'"),
            Tok::Eof => "koniec pliku".into(),
        }
    }

    pub fn ident(&mut self) -> R<String> {
        match self.tok().clone() {
            Tok::Ident(s) if !is_kw(&s) => {
                self.advance();
                Ok(s)
            }
            _ => self.err(format!("oczekiwano nazwy, a jest {}", self.describe())),
        }
    }

    // ------------------------------------------------------------------
    // typy
    // ------------------------------------------------------------------

    pub fn ty(&self, t: TypeId) -> &TypeDef {
        &self.types[t]
    }

    pub fn size(&self, t: TypeId) -> i32 {
        self.types[t].size
    }

    pub fn add_type(&mut self, k: TK, size: i32) -> TypeId {
        self.types.push(TypeDef { k, size });
        self.types.len() - 1
    }

    /// Typ bazowy (dla przedziałów – typ, z którego pochodzą).
    pub fn base(&self, t: TypeId) -> TypeId {
        match self.types[t].k {
            TK::Sub { base, .. } => self.base(base),
            TK::Byte => T_INT,
            _ => t,
        }
    }

    pub fn class(&self, t: TypeId) -> Class {
        match &self.types[self.base(t)].k {
            TK::Int | TK::Byte => Class::Int,
            TK::Char => Class::Char,
            TK::Bool => Class::Bool,
            TK::Enum(_) => Class::Enum(self.base(t)),
            TK::Str(_) => Class::Str,
            TK::Ptr(_) => Class::Ptr,
            TK::Set(_) => Class::Set,
            TK::Array { .. } => Class::Array,
            TK::Record(_) => Class::Record,
            TK::Nil => Class::Nil,
            TK::File(_) | TK::Text => Class::File,
            TK::Sub { .. } => unreachable!(),
        }
    }

    pub fn file_kind(&self, t: TypeId) -> Option<FileKind> {
        match self.types[t].k {
            TK::Text => Some(FileKind::Text),
            TK::File(None) => Some(FileKind::Untyped),
            TK::File(Some(e)) => Some(FileKind::Typed(e)),
            _ => None,
        }
    }

    /// Czy typ zawiera plik (takich wartości nie wolno kopiować).
    pub fn has_file(&self, t: TypeId) -> bool {
        match &self.types[t].k {
            TK::File(_) | TK::Text => true,
            TK::Array { elem, .. } => self.has_file(*elem),
            TK::Record(f) => f.iter().any(|(_, ft, _)| self.has_file(*ft)),
            _ => false,
        }
    }

    pub fn is_ordinal(&self, t: TypeId) -> bool {
        matches!(self.class(t), Class::Int | Class::Char | Class::Bool | Class::Enum(_))
    }

    pub fn is_str(&self, t: TypeId) -> bool {
        self.class(t) == Class::Str
    }

    /// Typ prosty (wartość mieści się w D).
    pub fn is_scalar(&self, t: TypeId) -> bool {
        self.is_ordinal(t) || matches!(self.class(t), Class::Ptr | Class::Nil)
    }

    pub fn bounds(&self, t: TypeId) -> (i32, i32) {
        match &self.types[t].k {
            TK::Int => (-32768, 32767),
            TK::Byte | TK::Char => (0, 255),
            TK::Bool => (0, 1),
            TK::Enum(n) => (0, n.len() as i32 - 1),
            TK::Sub { lo, hi, .. } => (*lo, *hi),
            _ => (0, 0),
        }
    }

    pub fn str_max(&self, t: TypeId) -> u8 {
        match self.types[t].k {
            TK::Str(n) => n,
            _ => 255,
        }
    }

    /// Typ zbioru o elementach typu `elem`.
    pub fn set_of(&mut self, elem: TypeId) -> TypeId {
        let b = self.base(elem);
        if let Some(&t) = self.settypes.get(&b) {
            return t;
        }
        let t = self.add_type(TK::Set(b), 32);
        self.settypes.insert(b, t);
        t
    }

    pub fn type_name(&self, t: TypeId) -> String {
        match &self.types[t].k {
            TK::Int => "integer".into(),
            TK::Byte => "byte".into(),
            TK::Char => "char".into(),
            TK::Bool => "boolean".into(),
            TK::Enum(n) => format!("({}...)", n.first().map(|s| s.to_ascii_lowercase()).unwrap_or_default()),
            TK::Sub { lo, hi, .. } => format!("{lo}..{hi}"),
            TK::Str(255) => "string".into(),
            TK::Str(n) => format!("string[{n}]"),
            TK::Array { elem, .. } => format!("array of {}", self.type_name(*elem)),
            TK::Record(_) => "record".into(),
            TK::Ptr(UNTYPED) => "pointer".into(),
            TK::Ptr(x) => format!("^{}", self.type_name(*x)),
            TK::Set(_) => "set".into(),
            TK::Nil => "nil".into(),
            TK::Text => "text".into(),
            TK::File(None) => "file".into(),
            TK::File(Some(e)) => format!("file of {}", self.type_name(*e)),
        }
    }

    /// Czy wartość typu `src` można przypisać zmiennej typu `dst`.
    pub fn assignable(&self, dst: TypeId, src: TypeId) -> bool {
        if dst == src {
            return true;
        }
        let (cd, cs) = (self.class(dst), self.class(src));
        match cd {
            Class::Int | Class::Char | Class::Bool | Class::Enum(_) => cd == cs,
            Class::Str => cs == Class::Str || cs == Class::Char,
            Class::Ptr => match cs {
                Class::Nil => true,
                Class::Ptr => {
                    let (TK::Ptr(a), TK::Ptr(b)) = (&self.types[self.base(dst)].k, &self.types[self.base(src)].k) else {
                        return false;
                    };
                    a == b || *a == UNTYPED || *b == UNTYPED
                }
                _ => false,
            },
            Class::Set => {
                cs == Class::Set && {
                    let (TK::Set(a), TK::Set(b)) = (&self.types[dst].k, &self.types[src].k) else { return false };
                    src == T_SETANY || dst == T_SETANY || self.class(*a) == self.class(*b)
                }
            }
            _ => false,
        }
    }

    pub fn type_decl(&mut self) -> R<TypeId> {
        if self.accept_kw("PACKED") {
            return self.type_decl();
        }
        if self.accept_kw("STRING") {
            if self.accept_sym("[") {
                let n = self.const_int()?;
                self.expect_sym("]")?;
                if !(1..=255).contains(&n) {
                    return self.err("długość napisu: 1..255");
                }
                return Ok(self.add_type(TK::Str(n as u8), n + 1));
            }
            return Ok(T_STR);
        }
        if self.accept_sym("^") {
            let pos = self.pos();
            let name = self.ident()?;
            return match self.lookup(&name) {
                Some(Sym::Type(t)) => Ok(self.add_type(TK::Ptr(t), 2)),
                None => {
                    // typ zdefiniowany dalej w tej samej sekcji TYPE
                    let t = self.add_type(TK::Ptr(UNTYPED), 2);
                    self.pending_ptr.push((t, name, pos));
                    Ok(t)
                }
                _ => Err(self.error_at(pos, format!("{} nie jest typem", name.to_ascii_lowercase()))),
            };
        }
        if self.accept_sym("(") {
            let mut names = vec![];
            loop {
                names.push(self.ident()?);
                if !self.accept_sym(",") {
                    break;
                }
            }
            self.expect_sym(")")?;
            if names.len() > 256 {
                return self.err("najwyżej 256 wartości typu wyliczeniowego");
            }
            let t = self.add_type(TK::Enum(names.clone()), 1);
            for (i, n) in names.into_iter().enumerate() {
                self.declare(n, Sym::Const(i as i32, t))?;
            }
            return Ok(t);
        }
        if self.accept_kw("ARRAY") {
            self.expect_sym("[")?;
            let mut idx = vec![];
            loop {
                idx.push(self.ordinal_type()?);
                if !self.accept_sym(",") {
                    break;
                }
            }
            self.expect_sym("]")?;
            self.expect_kw("OF")?;
            let mut elem = self.type_decl()?;
            for &it in idx.iter().rev() {
                let (lo, hi) = self.bounds(it);
                let n = (hi - lo + 1) as i64 * self.size(elem) as i64;
                if n > 0xB000 {
                    return self.err("tablica za duża");
                }
                elem = self.add_type(TK::Array { lo, hi, index: it, elem }, n as i32);
            }
            return Ok(elem);
        }
        if self.accept_kw("RECORD") {
            let mut fields: Vec<(String, TypeId, i32)> = vec![];
            let mut off = 0;
            while !self.is_kw("END") {
                if self.is_kw("CASE") {
                    return self.err("rekordy z wariantami (CASE) nie są obsługiwane");
                }
                let mut names = vec![];
                loop {
                    let p = self.pos();
                    let n = self.ident()?;
                    if fields.iter().any(|f| f.0 == n) || names.iter().any(|(x, _)| *x == n) {
                        return Err(self.error_at(p, format!("pole {} powtórzone", n.to_ascii_lowercase())));
                    }
                    names.push((n, p));
                    if !self.accept_sym(",") {
                        break;
                    }
                }
                self.expect_sym(":")?;
                let ft = self.type_decl()?;
                for (n, _) in names {
                    fields.push((n, ft, off));
                    off += self.size(ft);
                }
                if !self.accept_sym(";") {
                    break;
                }
            }
            self.expect_kw("END")?;
            return Ok(self.add_type(TK::Record(fields), off));
        }
        if self.accept_kw("SET") {
            self.expect_kw("OF")?;
            let et = self.ordinal_type()?;
            let (lo, hi) = self.bounds(et);
            if lo < 0 || hi > 255 {
                return self.err("elementy zbioru: wartości 0..255");
            }
            return Ok(self.set_of(et));
        }
        if self.accept_kw("FILE") {
            if !self.accept_kw("OF") {
                return Ok(T_FILE);
            }
            let p = self.pos();
            let et = self.type_decl()?;
            if self.has_file(et) {
                return Err(self.error_at(p, "plik plików nie jest dozwolony"));
            }
            return Ok(self.add_type(TK::File(Some(et)), FILEREC));
        }
        // nazwa typu albo przedział
        if let Tok::Ident(n) = self.tok().clone() {
            if let Some(Sym::Type(t)) = self.lookup(&n) {
                self.advance();
                return Ok(t);
            }
        }
        self.subrange()
    }

    /// Przedział `stała..stała`.
    fn subrange(&mut self) -> R<TypeId> {
        let p = self.pos();
        let (lo, t1) = self.const_ordinal()?;
        self.expect_sym("..")?;
        let (hi, t2) = self.const_ordinal()?;
        if self.class(t1) != self.class(t2) {
            return Err(self.error_at(p, "granice przedziału różnych typów"));
        }
        if lo > hi {
            return Err(self.error_at(p, "dolna granica większa od górnej"));
        }
        let base = self.base(t1);
        let size = if base == T_INT && (lo < 0 || hi > 255) { 2 } else { self.size(base).min(if hi <= 255 && lo >= 0 { 1 } else { 2 }) };
        Ok(self.add_type(TK::Sub { base, lo, hi }, size))
    }

    fn ordinal_type(&mut self) -> R<TypeId> {
        let p = self.pos();
        let t = self.type_decl()?;
        if !self.is_ordinal(t) {
            return Err(self.error_at(p, "oczekiwano typu porządkowego (integer, char, przedział, wyliczeniowy)"));
        }
        if self.base(t) == T_INT && self.bounds(t) == (-32768, 32767) {
            return Err(self.error_at(p, "indeks tablicy: podaj przedział, np. 1..10"));
        }
        Ok(t)
    }

    /// Parametr: nazwa typu albo `string`.
    fn param_type(&mut self) -> R<TypeId> {
        if self.accept_kw("STRING") {
            return Ok(T_STR);
        }
        if self.accept_kw("FILE") {
            return Ok(T_FILE);
        }
        let p = self.pos();
        let n = self.ident()?;
        match self.lookup(&n) {
            Some(Sym::Type(t)) => Ok(t),
            _ => Err(self.error_at(p, format!("{} nie jest typem", n.to_ascii_lowercase()))),
        }
    }

    // ------------------------------------------------------------------
    // symbole
    // ------------------------------------------------------------------

    pub fn lookup(&self, name: &str) -> Option<Sym> {
        for s in self.scopes.iter().rev() {
            match s {
                Scope::Block(m) => {
                    if let Some(x) = m.get(name) {
                        return Some(x.clone());
                    }
                }
                Scope::With(_) => {}
            }
        }
        None
    }

    /// Pole rekordu z instrukcji WITH (przesłania inne nazwy z zewnątrz WITH).
    pub fn lookup_with(&self, name: &str) -> Option<Desig> {
        for s in self.scopes.iter().rev() {
            match s {
                Scope::With(d) => {
                    if let TK::Record(fs) = &self.types[d.ty].k {
                        if let Some((_, ft, off)) = fs.iter().find(|f| f.0 == name) {
                            let mut d = d.clone();
                            d.sels.push(Sel::Off(*off));
                            d.ty = *ft;
                            return Some(d);
                        }
                    }
                }
                Scope::Block(m) => {
                    if m.contains_key(name) {
                        return None;
                    }
                }
            }
        }
        None
    }

    pub fn declare(&mut self, name: String, sym: Sym) -> R<()> {
        let Some(Scope::Block(m)) = self.scopes.last_mut() else { unreachable!() };
        if m.contains_key(&name) {
            let n = name.to_ascii_lowercase();
            return self.err(format!("{n} zadeklarowane ponownie"));
        }
        m.insert(name, sym);
        Ok(())
    }

    // ------------------------------------------------------------------
    // kod
    // ------------------------------------------------------------------

    pub fn new_label(&mut self) -> String {
        self.nlabel += 1;
        format!("_L{}", self.nlabel)
    }

    pub fn routine(&mut self) -> &mut Routine {
        self.rt.last_mut().unwrap()
    }

    pub fn level(&self) -> u8 {
        self.rt.last().unwrap().level
    }

    pub fn emit(&mut self, s: impl AsRef<str>) {
        let line = format!("        {}", s.as_ref());
        self.routine().code.push(line);
    }

    pub fn label(&mut self, l: &str) {
        let l = l.to_string();
        self.routine().code.push(l);
    }

    /// Miejsce w ramce bieżącej procedury.
    pub fn alloc(&mut self, size: i32) -> i32 {
        let r = self.routine();
        r.cur -= size;
        r.min = r.min.min(r.cur);
        r.cur
    }

    /// Stała napisowa w obszarze danych.
    pub fn str_label(&mut self, s: &[u8]) -> String {
        if let Some(l) = self.strpool.get(s) {
            return l.clone();
        }
        let l = format!("_S{}", self.strpool.len());
        let mut bytes = vec![s.len() as u8];
        bytes.extend_from_slice(s);
        self.data_bytes(&l, &bytes);
        self.strpool.insert(s.to_vec(), l.clone());
        l
    }

    pub fn set_label(&mut self, s: &[u8]) -> String {
        if let Some(l) = self.setpool.get(s) {
            return l.clone();
        }
        let l = format!("_E{}", self.setpool.len());
        self.data_bytes(&l, s);
        self.setpool.insert(s.to_vec(), l.clone());
        l
    }

    fn data_bytes(&mut self, label: &str, bytes: &[u8]) {
        let _ = writeln!(self.data, "{label}");
        for chunk in bytes.chunks(16) {
            let list: Vec<String> = chunk.iter().map(|b| b.to_string()).collect();
            let _ = writeln!(self.data, "        FCB {}", list.join(","));
        }
        if bytes.is_empty() {
            let _ = writeln!(self.data, "        RMB 0");
        }
    }

    // ------------------------------------------------------------------
    // program i bloki
    // ------------------------------------------------------------------

    pub fn program(mut self) -> R<String> {
        if self.accept_kw("PROGRAM") {
            self.ident()?;
            if self.accept_sym("(") {
                while !self.accept_sym(")") {
                    self.advance();
                    if *self.tok() == Tok::Eof {
                        return self.err("oczekiwano ')'");
                    }
                }
            }
            self.expect_sym(";")?;
        }
        if self.accept_kw("USES") {
            loop {
                self.ident()?; // Crt, Dos... – procedury ekranu są wbudowane
                if !self.accept_sym(",") {
                    break;
                }
            }
            self.expect_sym(";")?;
        }
        self.scopes.push(Scope::Block(HashMap::new()));
        self.rt.push(Routine { code: vec![], level: 0, cur: 0, min: 0, exit: "_XMAIN".into(), loops: vec![], proc: None });
        self.block()?;
        if !self.accept_sym(".") {
            return self.err("oczekiwano '.' na końcu programu");
        }
        let main = self.rt.pop().unwrap();
        self.finish_routine("_MAIN", main, &[]);

        let mut asm = String::from("        ORG $1000\n");
        asm.push_str(crate::RUNTIME);
        if self.uses_files {
            asm.push_str(crate::RUNTIME_FILES);
        } else {
            // bez plików: ROUTF i RINF zawsze 0, te etykiety nie są używane
            asm.push_str("RWRF    EQU RHALT\nRFETF   EQU RHALT\nFFEOF   EQU 48\n");
        }
        asm.push_str("\n; ===== program =====\n");
        asm.push_str(&self.out);
        asm.push_str("\n; ===== stale =====\n");
        asm.push_str(&self.data);
        asm.push_str(RT_VARS);
        asm.push_str("_GLOBS\n");
        asm.push_str(&self.bss);
        asm.push_str("_GLEND   EQU *\n");
        Ok(asm)
    }

    /// Prolog i epilog procedury; treść trafia do kodu wynikowego.
    fn finish_routine(&mut self, label: &str, r: Routine, prologue: &[String]) {
        let frame = -r.min;
        let mut s = String::new();
        let _ = writeln!(s, "{label}  PSHS U");
        s.push_str("        LEAU ,S\n");
        if frame > 0 {
            let _ = writeln!(s, "        LEAS -{frame},S");
        }
        for l in prologue {
            s.push_str(l);
            s.push('\n');
        }
        for l in &r.code {
            s.push_str(l);
            s.push('\n');
        }
        let _ = writeln!(s, "{}", r.exit);
        if let Some(p) = r.proc {
            if let (Some(t), Some(Loc::Local { off, .. })) = (self.procs[p].ret, self.procs[p].res.clone()) {
                if self.size(t) == 1 {
                    let _ = writeln!(s, "        LDB {off},U\n        CLRA");
                } else {
                    let _ = writeln!(s, "        LDD {off},U");
                }
            }
        }
        s.push_str("        LEAS ,U\n        PULS U,PC\n");
        self.out.push_str(&s);
    }

    fn block(&mut self) -> R<()> {
        loop {
            if self.accept_kw("CONST") {
                self.const_section()?;
            } else if self.accept_kw("TYPE") {
                self.type_section()?;
            } else if self.accept_kw("VAR") {
                self.var_section()?;
            } else if self.is_kw("PROCEDURE") || self.is_kw("FUNCTION") {
                self.proc_decl()?;
            } else if self.is_kw("LABEL") {
                return self.err("etykiety i GOTO nie są obsługiwane");
            } else {
                break;
            }
        }
        // procedury FORWARD bez treści
        if let Some(Scope::Block(m)) = self.scopes.last() {
            for s in m.values() {
                if let Sym::Proc(p) = s {
                    if !self.procs[*p].defined {
                        let n = self.procs[*p].name.to_ascii_lowercase();
                        return self.err(format!("brak treści procedury {n} (FORWARD)"));
                    }
                }
            }
        }
        self.expect_kw("BEGIN")?;
        self.stmt_list("END")?;
        self.expect_kw("END")
    }

    fn const_section(&mut self) -> R<()> {
        while let Tok::Ident(n) = self.tok().clone() {
            if is_kw(&n) {
                break;
            }
            self.advance();
            if self.accept_sym(":") {
                // stała z typem = zmienna z wartością początkową
                let t = self.type_decl()?;
                self.expect_sym("=")?;
                let mut bytes = vec![];
                self.typed_const(t, &mut bytes)?;
                let l = format!("_T{}", self.nlabel);
                self.nlabel += 1;
                self.data_bytes(&l, &bytes);
                self.declare(n, Sym::Var(Var { ty: t, loc: Loc::Global(l) }))?;
            } else {
                self.expect_sym("=")?;
                let p = self.pos();
                let e = self.expression()?;
                let sym = match e.k {
                    EK::Int(v) => Sym::Const(v, e.ty),
                    EK::Str(s) => Sym::StrConst(s),
                    EK::SetLit(s) => Sym::SetConst(s, e.ty),
                    EK::Nil => Sym::Const(0, T_NIL),
                    _ => return Err(self.error_at(p, "oczekiwano wartości stałej")),
                };
                self.declare(n, sym)?;
            }
            self.expect_sym(";")?;
        }
        Ok(())
    }

    /// Wartość stałej z typem (dane w kolejności bajtów 6809).
    fn typed_const(&mut self, t: TypeId, out: &mut Vec<u8>) -> R<()> {
        let p = self.pos();
        match self.ty(t).k.clone() {
            TK::Array { lo, hi, elem, .. } => {
                if self.is_str(elem) || matches!(self.ty(elem).k, TK::Char) && matches!(self.tok(), Tok::Str(_)) {
                    // array of char = 'napis'
                    if let (TK::Char, Tok::Str(s)) = (&self.ty(elem).k, self.tok().clone()) {
                        self.advance();
                        let n = (hi - lo + 1) as usize;
                        if s.len() > n {
                            return Err(self.error_at(p, "napis dłuższy niż tablica"));
                        }
                        out.extend_from_slice(&s);
                        out.resize(out.len() + n - s.len(), b' ');
                        return Ok(());
                    }
                }
                self.expect_sym("(")?;
                for i in lo..=hi {
                    self.typed_const(elem, out)?;
                    if i < hi {
                        self.expect_sym(",")?;
                    }
                }
                self.expect_sym(")")
            }
            TK::Record(fields) => {
                self.expect_sym("(")?;
                let start = out.len();
                out.resize(start + self.size(t) as usize, 0);
                loop {
                    if self.is_sym(")") {
                        break;
                    }
                    let fp = self.pos();
                    let n = self.ident()?;
                    let Some((_, ft, off)) = fields.iter().find(|f| f.0 == n).cloned() else {
                        return Err(self.error_at(fp, format!("nie ma pola {}", n.to_ascii_lowercase())));
                    };
                    self.expect_sym(":")?;
                    let mut v = vec![];
                    self.typed_const(ft, &mut v)?;
                    out[start + off as usize..start + off as usize + v.len()].copy_from_slice(&v);
                    if !self.accept_sym(";") {
                        break;
                    }
                }
                self.expect_sym(")")
            }
            _ => {
                let e = self.expression()?;
                if !self.assignable(t, e.ty) {
                    return Err(self.error_at(p, format!("stała typu {} nie pasuje do {}", self.type_name(e.ty), self.type_name(t))));
                }
                match e.k {
                    EK::Int(v) if self.size(t) == 1 => out.push(v as u8),
                    EK::Int(v) => out.extend_from_slice(&(v as u16).to_be_bytes()),
                    EK::Nil => out.extend_from_slice(&[0, 0]),
                    EK::Str(s) if self.is_str(t) => {
                        let max = self.str_max(t) as usize;
                        let s = &s[..s.len().min(max)];
                        out.push(s.len() as u8);
                        out.extend_from_slice(s);
                        out.resize(out.len() + max - s.len(), 0);
                    }
                    EK::SetLit(s) => out.extend_from_slice(&s),
                    _ => return Err(self.error_at(p, "oczekiwano wartości stałej")),
                }
                // char przypisany do napisu
                if self.is_str(t) && self.class(e.ty) == Class::Char {
                    let c = out.pop().unwrap();
                    let max = self.str_max(t) as usize;
                    out.extend_from_slice(&[1, c]);
                    out.resize(out.len() + max - 1, 0);
                }
                Ok(())
            }
        }
    }

    fn type_section(&mut self) -> R<()> {
        while let Tok::Ident(n) = self.tok().clone() {
            if is_kw(&n) {
                break;
            }
            self.advance();
            self.expect_sym("=")?;
            let t = self.type_decl()?;
            self.declare(n, Sym::Type(t))?;
            self.expect_sym(";")?;
        }
        for (t, name, pos) in std::mem::take(&mut self.pending_ptr) {
            match self.lookup(&name) {
                Some(Sym::Type(target)) => self.types[t].k = TK::Ptr(target),
                _ => return Err(self.error_at(pos, format!("nieznany typ {}", name.to_ascii_lowercase()))),
            }
        }
        Ok(())
    }

    fn var_section(&mut self) -> R<()> {
        while let Tok::Ident(n) = self.tok().clone() {
            if is_kw(&n) {
                break;
            }
            let mut names = vec![];
            loop {
                names.push(self.ident()?);
                if !self.accept_sym(",") {
                    break;
                }
            }
            self.expect_sym(":")?;
            let t = self.type_decl()?;
            for n in names {
                let v = self.new_var(t);
                self.declare(n, Sym::Var(v))?;
            }
            self.expect_sym(";")?;
        }
        Ok(())
    }

    /// Zmienna w bieżącym bloku: globalna albo w ramce procedury.
    pub fn new_var(&mut self, t: TypeId) -> Var {
        let size = self.size(t);
        if self.level() == 0 {
            let l = format!("_V{}", self.nlabel);
            self.nlabel += 1;
            let _ = writeln!(self.bss, "{l}  RMB {size}");
            Var { ty: t, loc: Loc::Global(l) }
        } else {
            let off = self.alloc(size);
            Var { ty: t, loc: Loc::Local { level: self.level(), off } }
        }
    }

    fn proc_decl(&mut self) -> R<()> {
        let is_fn = self.is_kw("FUNCTION");
        self.advance();
        let npos = self.pos();
        let name = self.ident()?;
        // wcześniejsza deklaracja FORWARD
        let existing = match self.scopes.last() {
            Some(Scope::Block(m)) => match m.get(&name) {
                Some(Sym::Proc(p)) if !self.procs[*p].defined => Some(*p),
                Some(_) => return Err(self.error_at(npos, format!("{} zadeklarowane ponownie", name.to_ascii_lowercase()))),
                None => None,
            },
            _ => None,
        };
        let mut params = vec![];
        if self.accept_sym("(") {
            loop {
                let var = self.accept_kw("VAR");
                if !var {
                    self.accept_kw("CONST"); // parametr const: jak wartościowy
                }
                let mut names = vec![];
                loop {
                    names.push(self.ident()?);
                    if !self.accept_sym(",") {
                        break;
                    }
                }
                self.expect_sym(":")?;
                let tp = self.pos();
                let t = self.param_type()?;
                if !var && self.has_file(t) {
                    return Err(self.error_at(tp, "plik można przekazać tylko jako parametr var"));
                }
                for n in names {
                    params.push(Param { name: n, ty: t, var });
                }
                if !self.accept_sym(";") {
                    break;
                }
            }
            self.expect_sym(")")?;
        }
        let mut ret = None;
        if is_fn
            && (existing.is_none() || self.is_sym(":")) {
                self.expect_sym(":")?;
                let rp = self.pos();
                let t = self.param_type()?;
                if !(self.is_scalar(t) || self.is_str(t)) {
                    return Err(self.error_at(rp, "funkcja może zwracać typ prosty, wskaźnik albo napis"));
                }
                ret = Some(t);
            }
        self.expect_sym(";")?;
        let level = self.level() + 1;
        let id = match existing {
            Some(p) => p,
            None => {
                self.procs.push(Proc { name: name.clone(), label: format!("_P{}", self.procs.len()), level, params, ret, defined: false, res: None });
                let id = self.procs.len() - 1;
                self.declare(name.clone(), Sym::Proc(id))?;
                id
            }
        };
        if self.accept_kw("FORWARD") {
            if existing.is_some() {
                return Err(self.error_at(npos, "procedura już zadeklarowana jako FORWARD"));
            }
            return self.expect_sym(";");
        }
        self.procs[id].defined = true;
        let p = self.procs[id].clone();

        self.scopes.push(Scope::Block(HashMap::new()));
        let exit = format!("_X{}", &p.label[2..]);
        self.rt.push(Routine { code: vec![], level, cur: 0, min: 0, exit, loops: vec![], proc: Some(id) });
        // parametry: ostatni najbliżej ramki
        let mut off = 4 + if p.sl() { 2 } else { 0 };
        let mut locs = vec![None; p.params.len()];
        for (i, prm) in p.params.iter().enumerate().rev() {
            if prm.var {
                if self.is_str(prm.ty) && prm.ty == T_STR {
                    locs[i] = Some(Loc::Ref { level, off: off + 2, open: Some(off) });
                    off += 4;
                } else {
                    locs[i] = Some(Loc::Ref { level, off, open: None });
                    off += 2;
                }
            } else {
                locs[i] = Some(Loc::Local { level, off: if self.size(prm.ty) == 1 { off + 1 } else { off } });
                off += 2;
            }
        }
        let mut prologue = vec![];
        if let Some(t) = p.ret {
            let res = if self.is_str(t) {
                Loc::Ref { level, off, open: None }
            } else {
                Loc::Local { level, off: self.alloc(self.size(t)) }
            };
            self.procs[id].res = Some(res);
        }
        for (i, prm) in p.params.iter().enumerate() {
            let mut loc = locs[i].clone().unwrap();
            if !prm.var && !self.is_scalar(prm.ty) {
                // kopia wartości (napis, tablica, rekord, zbiór) w ramce
                let Loc::Local { off: aoff, .. } = loc else { unreachable!() };
                let size = self.size(prm.ty);
                let local = self.alloc(size);
                prologue.push(format!("        LDX {aoff},U\n        LEAY {local},U"));
                if self.is_str(prm.ty) {
                    prologue.push(format!("        LDB #{}\n        JSR RSTRASG", self.str_max(prm.ty)));
                } else {
                    prologue.push(format!("        LDD #{size}\n        JSR RMOVE"));
                }
                loc = Loc::Local { level, off: local };
            }
            self.declare(prm.name.clone(), Sym::Var(Var { ty: prm.ty, loc }))?;
        }
        self.block()?;
        self.expect_sym(";")?;
        self.scopes.pop();
        let r = self.rt.pop().unwrap();
        self.finish_routine(&p.label, r, &prologue);
        Ok(())
    }

    // ------------------------------------------------------------------
    // instrukcje
    // ------------------------------------------------------------------

    fn stmt_list(&mut self, end: &str) -> R<()> {
        loop {
            self.statement()?;
            if self.accept_sym(";") {
                continue;
            }
            if self.is_kw(end) {
                return Ok(());
            }
            return self.err(format!("oczekiwano ';' albo {end}, a jest {}", self.describe()));
        }
    }

    fn statement(&mut self) -> R<()> {
        let mark = self.routine().cur;
        let r = self.statement_inner();
        self.routine().cur = mark;
        r
    }

    fn statement_inner(&mut self) -> R<()> {
        if let Tok::Int(_) = self.tok() {
            return self.err("etykiety i GOTO nie są obsługiwane");
        }
        let Tok::Ident(w) = self.tok().clone() else {
            return Ok(()); // instrukcja pusta
        };
        match w.as_str() {
            "BEGIN" => {
                self.advance();
                self.stmt_list("END")?;
                self.expect_kw("END")
            }
            "IF" => {
                self.advance();
                let c = self.bool_expr()?;
                self.expect_kw("THEN")?;
                let l_else = self.new_label();
                self.gen_cond(&c, false, &l_else);
                self.statement()?;
                if self.accept_kw("ELSE") {
                    let l_end = self.new_label();
                    self.emit(format!("LBRA {l_end}"));
                    self.label(&l_else);
                    self.statement()?;
                    self.label(&l_end);
                } else {
                    self.label(&l_else);
                }
                Ok(())
            }
            "WHILE" => {
                self.advance();
                let (top, end) = (self.new_label(), self.new_label());
                self.label(&top);
                let c = self.bool_expr()?;
                self.expect_kw("DO")?;
                self.gen_cond(&c, false, &end);
                self.routine().loops.push((top.clone(), end.clone()));
                self.statement()?;
                self.routine().loops.pop();
                self.emit(format!("LBRA {top}"));
                self.label(&end);
                Ok(())
            }
            "REPEAT" => {
                self.advance();
                let (top, cont, end) = (self.new_label(), self.new_label(), self.new_label());
                self.label(&top);
                self.routine().loops.push((cont.clone(), end.clone()));
                self.stmt_list("UNTIL")?;
                self.routine().loops.pop();
                self.expect_kw("UNTIL")?;
                self.label(&cont);
                let c = self.bool_expr()?;
                self.gen_cond(&c, false, &top);
                self.label(&end);
                Ok(())
            }
            "FOR" => self.for_stmt(),
            "CASE" => self.case_stmt(),
            "WITH" => self.with_stmt(),
            "GOTO" => self.err("GOTO nie jest obsługiwane"),
            "END" | "UNTIL" | "ELSE" => Ok(()),
            _ if is_kw(&w) => self.err(format!("nieoczekiwane {w}")),
            _ => self.simple_stmt(),
        }
    }

    fn bool_expr(&mut self) -> R<Expr> {
        let p = self.pos();
        let e = self.expression()?;
        if self.class(e.ty) != Class::Bool {
            return Err(self.error_at(p, format!("oczekiwano warunku (boolean), a jest {}", self.type_name(e.ty))));
        }
        Ok(e)
    }

    fn for_stmt(&mut self) -> R<()> {
        self.advance();
        let p = self.pos();
        let name = self.ident()?;
        let d = match (self.lookup_with(&name), self.lookup(&name)) {
            (Some(d), _) => d,
            (None, Some(Sym::Var(v))) => Desig::of_var(&v),
            _ => return Err(self.error_at(p, format!("{} nie jest zmienną", name.to_ascii_lowercase()))),
        };
        if !self.is_ordinal(d.ty) || !d.sels.is_empty() || matches!(d.base, Base::Ref { .. }) {
            return Err(self.error_at(p, "zmienna pętli FOR: prosta zmienna typu porządkowego"));
        }
        self.expect_sym(":=")?;
        let a = self.expr_of(d.ty)?;
        let down = if self.accept_kw("DOWNTO") {
            true
        } else {
            self.expect_kw("TO")?;
            false
        };
        let b = self.expr_of(d.ty)?;
        self.expect_kw("DO")?;
        self.gen(&a);
        self.gen_store(&d);
        let limit = match b.k {
            EK::Int(v) => format!("#{}", v & 0xFFFF),
            _ => {
                self.gen(&b);
                let off = self.alloc(2);
                self.emit(format!("STD {off},U"));
                format!("{off},U")
            }
        };
        let (top, next, end) = (self.new_label(), self.new_label(), self.new_label());
        let load = Expr { k: EK::Load(d.clone()), ty: d.ty };
        self.gen(&load);
        self.emit(format!("CMPD {limit}"));
        self.emit(format!("{} {end}", if down { "LBLT" } else { "LBGT" }));
        self.label(&top);
        self.routine().loops.push((next.clone(), end.clone()));
        self.statement()?;
        self.routine().loops.pop();
        self.label(&next);
        self.gen(&load);
        self.emit(format!("CMPD {limit}"));
        self.emit(format!("LBEQ {end}"));
        self.emit(if down { "SUBD #1" } else { "ADDD #1" });
        self.gen_store(&d);
        self.emit(format!("LBRA {top}"));
        self.label(&end);
        Ok(())
    }

    fn case_stmt(&mut self) -> R<()> {
        self.advance();
        let p = self.pos();
        let sel = self.expression()?;
        if !self.is_ordinal(sel.ty) {
            return Err(self.error_at(p, "wyrażenie CASE musi być typu porządkowego"));
        }
        self.expect_kw("OF")?;
        let (test, end) = (self.new_label(), self.new_label());
        self.gen(&sel);
        self.emit(format!("LBRA {test}"));
        let mut tests: Vec<String> = vec![];
        let mut seen: Vec<(i32, i32)> = vec![];
        let mut has_else = false;
        loop {
            if self.is_kw("END") {
                break;
            }
            if self.accept_kw("ELSE") || self.accept_kw("OTHERWISE") {
                let l = self.new_label();
                self.label(&l);
                self.stmt_list("END")?;
                self.emit(format!("LBRA {end}"));
                tests.push(format!("        LBRA {l}"));
                has_else = true;
                break;
            }
            let arm = self.new_label();
            loop {
                let lp = self.pos();
                let lo = self.expr_of(sel.ty)?;
                let EK::Int(lo) = lo.k else { return Err(self.error_at(lp, "etykieta CASE musi być stałą")) };
                let hi = if self.accept_sym("..") {
                    let e = self.expr_of(sel.ty)?;
                    let EK::Int(h) = e.k else { return Err(self.error_at(lp, "etykieta CASE musi być stałą")) };
                    h
                } else {
                    lo
                };
                if seen.iter().any(|&(a, b)| lo <= b && a <= hi) {
                    return Err(self.error_at(lp, "etykieta CASE powtórzona"));
                }
                seen.push((lo, hi));
                if lo == hi {
                    tests.push(format!("        CMPD #{}\n        LBEQ {arm}", lo & 0xFFFF));
                } else {
                    let skip = self.new_label();
                    tests.push(format!(
                        "        CMPD #{}\n        BLT {skip}\n        CMPD #{}\n        LBLE {arm}\n{skip}",
                        lo & 0xFFFF,
                        hi & 0xFFFF
                    ));
                }
                if !self.accept_sym(",") {
                    break;
                }
            }
            self.expect_sym(":")?;
            self.label(&arm);
            self.statement()?;
            self.emit(format!("LBRA {end}"));
            if !self.accept_sym(";") {
                break;
            }
        }
        self.expect_kw("END")?;
        self.label(&test);
        for t in tests {
            self.routine().code.push(t);
        }
        if !has_else {
            self.emit(format!("LBRA {end}"));
        }
        self.label(&end);
        Ok(())
    }

    fn with_stmt(&mut self) -> R<()> {
        self.advance();
        let mut n = 0;
        loop {
            let p = self.pos();
            let d = self.designator()?;
            if !matches!(self.ty(d.ty).k, TK::Record(_)) {
                return Err(self.error_at(p, "WITH wymaga rekordu"));
            }
            let d = if d.is_static() {
                d
            } else {
                // adres rekordu liczony raz, trzymany w ramce
                self.gen_addr(&d);
                let off = self.alloc(2);
                self.emit(format!("STX {off},U"));
                Desig { base: Base::Ref { level: self.level(), off }, sels: vec![], ty: d.ty, open: None }
            };
            self.scopes.push(Scope::With(d));
            n += 1;
            if !self.accept_sym(",") {
                break;
            }
        }
        self.expect_kw("DO")?;
        let r = self.statement();
        for _ in 0..n {
            self.scopes.pop();
        }
        r
    }

    /// Przypisanie albo wywołanie procedury.
    fn simple_stmt(&mut self) -> R<()> {
        let p = self.pos();
        let Tok::Ident(name) = self.tok().clone() else { unreachable!() };
        if self.lookup_with(&name).is_none() {
            match self.lookup(&name) {
                Some(Sym::Proc(id)) => {
                    self.advance();
                    let pr = self.procs[id].clone();
                    if self.is_sym(":=") {
                        // wynik funkcji
                        let Some(res) = self.result_loc(id) else {
                            return Err(self.error_at(p, format!("{} nie jest funkcją, w której jesteśmy", name.to_ascii_lowercase())));
                        };
                        self.advance();
                        let t = pr.ret.unwrap();
                        let d = Desig::of_var(&Var { ty: t, loc: res });
                        let e = self.expr_of(t)?;
                        return self.gen_assign(&d, &e);
                    }
                    // funkcja wywołana jak procedura (jak w TP7): wynik jest pomijany
                    let args = self.call_args(&pr)?;
                    let tmp = pr.ret.filter(|&t| self.is_str(t)).map(|_| self.alloc(256));
                    self.gen_call(id, &args, tmp);
                    return Ok(());
                }
                Some(Sym::Builtin(Bi::Mem | Bi::MemW)) => {}
                Some(Sym::Builtin(b)) => {
                    self.advance();
                    return self.builtin_proc(b, p);
                }
                Some(Sym::Var(_)) | None => {}
                Some(_) => return Err(self.error_at(p, format!("{} nie jest zmienną ani procedurą", name.to_ascii_lowercase()))),
            }
        }
        let d = self.designator()?;
        self.expect_sym(":=")?;
        let e = self.expr_of(d.ty)?;
        self.gen_assign(&d, &e)
    }

    /// Miejsce wyniku funkcji `id`, jeśli kompilujemy jej treść (albo procedurę w niej zagnieżdżoną).
    fn result_loc(&self, id: usize) -> Option<Loc> {
        self.rt.iter().any(|r| r.proc == Some(id)).then(|| self.procs[id].res.clone()).flatten()
    }

    /// Argumenty wywołania procedury lub funkcji użytkownika.
    pub fn call_args(&mut self, pr: &Proc) -> R<Vec<Arg>> {
        let mut args = vec![];
        if pr.params.is_empty() {
            if self.is_sym("(") {
                return self.err(format!("{} nie ma parametrów", pr.name.to_ascii_lowercase()));
            }
            return Ok(args);
        }
        self.expect_sym("(")?;
        for (i, prm) in pr.params.iter().enumerate() {
            if i > 0 {
                self.expect_sym(",")?;
            }
            let p = self.pos();
            if prm.var {
                let d = self.designator()?;
                let ok = d.ty == prm.ty || (prm.ty == T_STR && self.is_str(d.ty)) || (self.base(d.ty) == self.base(prm.ty) && self.size(d.ty) == self.size(prm.ty) && self.is_ordinal(d.ty));
                if !ok {
                    return Err(self.error_at(p, format!("parametr var {}: oczekiwano zmiennej typu {}", prm.name.to_ascii_lowercase(), self.type_name(prm.ty))));
                }
                args.push(Arg::Ref(d));
            } else {
                let e = self.expression()?;
                if !self.assignable(prm.ty, e.ty) {
                    return Err(self.error_at(p, format!("parametr {}: oczekiwano {}, a jest {}", prm.name.to_ascii_lowercase(), self.type_name(prm.ty), self.type_name(e.ty))));
                }
                args.push(Arg::Val(e));
            }
        }
        if self.is_sym(",") {
            return self.err("za dużo argumentów");
        }
        self.expect_sym(")")?;
        Ok(args)
    }

    /// Przypisanie `d := e` (typy już sprawdzone).
    pub fn gen_assign(&mut self, d: &Desig, e: &Expr) -> R<()> {
        let t = d.ty;
        if self.is_scalar(t) {
            if let (EK::Int(0), true) = (&e.k, self.size(t) == 1 && self.is_direct(d)) {
                let o = self.static_operand(d, 0);
                self.emit(format!("CLR {o}"));
                return Ok(());
            }
            self.gen(e);
            self.gen_store(d);
        } else if self.is_str(t) {
            self.gen_str(e);
            self.emit("PSHS X");
            self.gen_addr(d);
            self.emit("TFR X,Y");
            self.emit("PULS X");
            self.load_maxlen(d);
            self.emit("JSR RSTRASG");
        } else {
            match self.class(t) {
                Class::Set => self.gen_set(e),
                _ => match &e.k {
                    EK::Load(src) => self.gen_addr(src),
                    _ => unreachable!(),
                },
            }
            self.emit("PSHS X");
            self.gen_addr(d);
            self.emit("TFR X,Y");
            self.emit("PULS X");
            self.emit(format!("LDD #{}", self.size(t)));
            self.emit("JSR RMOVE");
        }
        Ok(())
    }

    /// B = długość maksymalna napisu `d` (Y nie jest zmieniany).
    pub fn load_maxlen(&mut self, d: &Desig) {
        match d.open {
            Some((level, off)) => {
                if level == self.level() {
                    self.emit(format!("LDB {},U", off + 1));
                } else {
                    self.emit("PSHS Y");
                    self.frame_of(level);
                    self.emit(format!("LDB {},X", off + 1));
                    self.emit("PULS Y");
                }
            }
            None => self.emit(format!("LDB #{}", self.str_max(d.ty))),
        }
    }

    // ------------------------------------------------------------------
    // procedury wbudowane
    // ------------------------------------------------------------------

    fn builtin_proc(&mut self, b: Bi, p: Pos) -> R<()> {
        use Bi::*;
        match b {
            Write | Writeln => {
                let mut file = None;
                if self.accept_sym("(") {
                    file = self.try_file_arg()?;
                    match file.as_ref().map(|d| (d, self.file_kind(d.ty).unwrap())) {
                        Some((f, FileKind::Text)) => {
                            let f = f.clone();
                            self.io_begin(p);
                            self.gen_addr(&f);
                            self.emit("JSR RSETOUT");
                        }
                        Some((f, FileKind::Typed(et))) => {
                            let f = f.clone();
                            if b == Writeln {
                                return Err(self.error_at(p, "writeln tylko dla plików tekstowych"));
                            }
                            return self.typed_io(&f, et, "RFWRIT", p);
                        }
                        Some(_) => return Err(self.error_at(p, "write: plik bez typu – użyj blockwrite")),
                        None => {}
                    }
                    if file.is_none() || self.accept_sym(",") {
                        loop {
                            self.write_item()?;
                            if !self.accept_sym(",") {
                                break;
                            }
                        }
                    }
                    self.expect_sym(")")?;
                }
                if b == Writeln {
                    self.emit("JSR RWRLN");
                }
                if file.is_some() {
                    self.emit("JSR ROUTEND");
                    self.io_end(p);
                }
            }
            Read | Readln => {
                let mut file = None;
                if self.accept_sym("(") {
                    file = self.try_file_arg()?;
                    match file.as_ref().map(|d| (d, self.file_kind(d.ty).unwrap())) {
                        Some((f, FileKind::Text)) => {
                            let f = f.clone();
                            self.io_begin(p);
                            self.gen_addr(&f);
                            self.emit("JSR RINSW");
                        }
                        Some((f, FileKind::Typed(et))) => {
                            let f = f.clone();
                            if b == Readln {
                                return Err(self.error_at(p, "readln tylko dla plików tekstowych"));
                            }
                            return self.typed_io(&f, et, "RFREAD", p);
                        }
                        Some(_) => return Err(self.error_at(p, "read: plik bez typu – użyj blockread")),
                        None => {}
                    }
                }
                if file.is_some() && !self.accept_sym(",") {
                    self.expect_sym(")")?;
                } else if file.is_some() || self.toks[self.p - 1].tok == Tok::Sym("(") {
                    loop {
                        let ip = self.pos();
                        let d = self.designator()?;
                        match self.class(d.ty) {
                            Class::Int => {
                                self.emit("JSR RRDINT");
                                self.gen_store(&d);
                            }
                            Class::Char => {
                                self.emit("JSR RRDCH");
                                self.gen_store(&d);
                            }
                            Class::Str => {
                                self.gen_addr(&d);
                                self.emit("PSHS X");
                                self.load_maxlen(&d);
                                self.emit("PULS X");
                                self.emit("JSR RRDSTR");
                            }
                            _ => return Err(self.error_at(ip, "read: można czytać liczby, znaki i napisy")),
                        }
                        if !self.accept_sym(",") {
                            break;
                        }
                    }
                    self.expect_sym(")")?;
                }
                if b == Readln {
                    self.emit("JSR RRDLN");
                }
                if let Some(f) = file {
                    self.gen_addr(&f);
                    self.emit("JSR RINSW");
                    self.io_end(p);
                }
            }
            Assign | Rename => {
                self.expect_sym("(")?;
                let f = self.file_var(None)?;
                self.expect_sym(",")?;
                let n = self.str_expr()?;
                self.expect_sym(")")?;
                self.io_begin(p);
                self.gen_str(&n);
                self.emit("PSHS X");
                self.gen_addr(&f);
                self.emit("PULS Y");
                self.emit(if b == Assign { "JSR RASSIGN" } else { "JSR RRENAM" });
                self.io_end(p);
            }
            Reset | Rewrite => {
                self.expect_sym("(")?;
                let f = self.file_var(None)?;
                let kind = self.file_kind(f.ty).unwrap();
                let size = if self.accept_sym(",") {
                    if kind != FileKind::Untyped {
                        return self.err("rozmiar rekordu można podać tylko dla pliku bez typu (file)");
                    }
                    Some(self.expr_of(T_INT)?)
                } else {
                    None
                };
                self.expect_sym(")")?;
                self.io_begin(p);
                match kind {
                    FileKind::Text => {
                        self.gen_addr(&f);
                        self.emit(if b == Reset { "JSR RRESETT" } else { "JSR RREWRTT" });
                    }
                    FileKind::Untyped | FileKind::Typed(_) => {
                        let (size, hdr) = match kind {
                            FileKind::Typed(et) => (Expr::int(self.size(et)), 1),
                            _ => (size.unwrap_or(Expr::int(128)), 0),
                        };
                        self.push_args(&[size]);
                        self.gen_addr(&f);
                        self.emit("PULS D");
                        self.emit(format!("LDY #{hdr}"));
                        self.emit(if b == Reset { "JSR RRESETB" } else { "JSR RREWRTB" });
                    }
                }
                self.io_end(p);
            }
            Append | Close | Erase | Flush => {
                self.expect_sym("(")?;
                let f = self.file_var(if b == Append { Some(true) } else { None })?;
                self.expect_sym(")")?;
                self.io_begin(p);
                self.gen_addr(&f);
                self.emit(match b {
                    Append => "JSR RAPPEND",
                    Close => "JSR RCLOSE",
                    Erase => "JSR RERASE",
                    _ => "JSR RFLUSH",
                });
                self.io_end(p);
            }
            GetDate | GetTime => {
                self.expect_sym("(")?;
                for i in 0..4 {
                    if i > 0 {
                        self.expect_sym(",")?;
                    }
                    let d = self.int_var()?;
                    self.gen_addr(&d);
                    self.emit("PSHS X");
                }
                self.expect_sym(")")?;
                self.emit(if b == GetDate { "JSR RGETD" } else { "JSR RGETT" });
                self.emit("LEAS 8,S");
            }
            SetDate | SetTime => {
                self.expect_sym("(")?;
                let mut args = vec![];
                for i in 0..if b == SetDate { 3 } else { 4 } {
                    if i > 0 {
                        self.expect_sym(",")?;
                    }
                    args.push(self.expr_of(T_INT)?);
                }
                self.expect_sym(")")?;
                let n = args.len() * 2;
                self.push_args(&args);
                self.emit(if b == SetDate { "JSR RSETD" } else { "JSR RSETT" });
                self.emit(format!("LEAS {n},S"));
            }
            Seek | LongSeek => {
                self.expect_sym("(")?;
                let f = self.file_var(Some(false))?;
                let mut args = vec![];
                for _ in 0..if b == Seek { 1 } else { 3 } {
                    self.expect_sym(",")?;
                    args.push(self.expr_of(T_INT)?);
                }
                self.expect_sym(")")?;
                self.io_begin(p);
                self.push_args(&args);
                self.gen_addr(&f);
                if b == Seek {
                    self.emit("PULS D");
                    self.emit("JSR RSEEK");
                } else {
                    self.emit("JSR RLSEEK");
                    self.emit("LEAS 6,S");
                }
                self.io_end(p);
            }
            BlockRead | BlockWrite => {
                self.expect_sym("(")?;
                let fp = self.pos();
                let f = self.file_var(Some(false))?;
                if self.file_kind(f.ty) != Some(FileKind::Untyped) {
                    return Err(self.error_at(fp, "blockread/blockwrite: plik bez typu (file)"));
                }
                self.expect_sym(",")?;
                let buf = self.designator()?;
                self.expect_sym(",")?;
                let n = self.expr_of(T_INT)?;
                let res = if self.accept_sym(",") { Some(self.int_var()?) } else { None };
                self.expect_sym(")")?;
                self.io_begin(p);
                self.push_args(&[n]);
                self.gen_addr(&buf);
                self.emit("PSHS X");
                self.gen_addr(&f);
                self.emit("PULS Y");
                self.emit("PULS D");
                self.emit(match (b, res.is_some()) {
                    (BlockRead, false) => "JSR RBLKRD0",
                    (BlockRead, true) => "JSR RBLKRD",
                    _ => "JSR RBLKWR",
                });
                if let Some(r) = res {
                    self.gen_store(&r);
                }
                self.io_end(p);
            }
            Inc | Dec => {
                self.expect_sym("(")?;
                let dp = self.pos();
                let d = self.designator()?;
                if !self.is_ordinal(d.ty) {
                    return Err(self.error_at(dp, "inc/dec: zmienna typu porządkowego"));
                }
                let n = if self.accept_sym(",") { self.expr_of(T_INT)? } else { Expr::int(1) };
                self.expect_sym(")")?;
                if let (EK::Int(1), true) = (&n.k, self.is_direct(&d) && self.size(d.ty) == 1) {
                    let o = self.static_operand(&d, 0);
                    self.emit(format!("{} {o}", if b == Inc { "INC" } else { "DEC" }));
                } else {
                    let load = Expr { k: EK::Load(d.clone()), ty: T_INT };
                    let e = self.make_bin(if b == Inc { crate::expr::Op::Add } else { crate::expr::Op::Sub }, load, n, dp)?;
                    self.gen(&e);
                    self.gen_store(&d);
                }
            }
            New | Dispose => {
                self.expect_sym("(")?;
                let dp = self.pos();
                let d = self.designator()?;
                self.expect_sym(")")?;
                let TK::Ptr(target) = self.ty(self.base(d.ty)).k else {
                    return Err(self.error_at(dp, "new/dispose: zmienna wskaźnikowa"));
                };
                if target == UNTYPED {
                    return Err(self.error_at(dp, "new/dispose: wskaźnik z typem (^typ)"));
                }
                let size = self.size(target);
                if b == New {
                    self.emit(format!("LDD #{size}"));
                    self.emit("JSR RNEW");
                    self.gen_store(&d);
                } else {
                    self.gen(&Expr { k: EK::Load(d.clone()), ty: d.ty });
                    self.emit("TFR D,X");
                    self.emit(format!("LDD #{size}"));
                    self.emit("JSR RDISPOS");
                }
            }
            Halt => {
                if self.accept_sym("(") {
                    self.expr_of(T_INT)?;
                    self.expect_sym(")")?;
                }
                self.emit("JMP RHALT");
            }
            Exit => {
                let l = self.routine().exit.clone();
                self.emit(format!("LBRA {l}"));
            }
            Break | Continue => {
                let Some((c, e)) = self.routine().loops.last().cloned() else {
                    return Err(self.error_at(p, "break/continue poza pętlą"));
                };
                self.emit(format!("LBRA {}", if b == Break { e } else { c }));
            }
            FillChar => {
                self.expect_sym("(")?;
                let d = self.designator()?;
                self.expect_sym(",")?;
                let n = self.expr_of(T_INT)?;
                self.expect_sym(",")?;
                let vp = self.pos();
                let v = self.expression()?;
                if !self.is_ordinal(v.ty) {
                    return Err(self.error_at(vp, "fillchar: wartość bajtu (liczba albo znak)"));
                }
                self.expect_sym(")")?;
                self.gen_addr(&d);
                self.emit("PSHS X");
                self.push_args(&[n, v]);
                self.emit("JSR RFILL");
                self.emit("LEAS 6,S");
            }
            Move => {
                self.expect_sym("(")?;
                let s = self.designator()?;
                self.expect_sym(",")?;
                let d = self.designator()?;
                self.expect_sym(",")?;
                let n = self.expr_of(T_INT)?;
                self.expect_sym(")")?;
                self.gen_addr(&s);
                self.emit("PSHS X");
                self.gen_addr(&d);
                self.emit("PSHS X");
                self.push_args(&[n]);
                self.emit("JSR RMOVEP");
                self.emit("LEAS 6,S");
            }
            Str => {
                self.expect_sym("(")?;
                let v = self.expr_of(T_INT)?;
                let w = if self.accept_sym(":") { self.expr_of(T_INT)? } else { Expr::int(0) };
                self.expect_sym(",")?;
                let d = self.str_var()?;
                self.expect_sym(")")?;
                self.push_args(&[v, w]);
                self.gen_addr(&d);
                self.emit("PSHS X");
                self.load_maxlen(&d);
                self.emit("CLRA");
                self.emit("PSHS D");
                self.emit("JSR RSTR");
                self.emit("LEAS 8,S");
            }
            Val => {
                self.expect_sym("(")?;
                let s = self.str_expr()?;
                self.expect_sym(",")?;
                let i = self.int_var()?;
                self.expect_sym(",")?;
                let c = self.int_var()?;
                self.expect_sym(")")?;
                self.gen_str(&s);
                self.emit("PSHS X");
                self.gen_addr(&i);
                self.emit("PSHS X");
                self.gen_addr(&c);
                self.emit("PSHS X");
                self.emit("JSR RVAL");
                self.emit("LEAS 6,S");
            }
            Delete => {
                self.expect_sym("(")?;
                let d = self.str_var()?;
                self.expect_sym(",")?;
                let i = self.expr_of(T_INT)?;
                self.expect_sym(",")?;
                let n = self.expr_of(T_INT)?;
                self.expect_sym(")")?;
                self.gen_addr(&d);
                self.emit("PSHS X");
                self.push_args(&[i, n]);
                self.emit("JSR RDELETE");
                self.emit("LEAS 6,S");
            }
            Insert => {
                self.expect_sym("(")?;
                let s = self.str_expr()?;
                self.expect_sym(",")?;
                let d = self.str_var()?;
                self.expect_sym(",")?;
                let i = self.expr_of(T_INT)?;
                self.expect_sym(")")?;
                self.gen_str(&s);
                self.emit("PSHS X");
                self.gen_addr(&d);
                self.emit("PSHS X");
                self.load_maxlen(&d);
                self.emit("CLRA");
                self.emit("PSHS D");
                self.push_args(&[i]);
                self.emit("JSR RINSERT");
                self.emit("LEAS 8,S");
            }
            Randomize => self.emit("JSR RRANDZ"),
            ClrScr => self.emit("JSR RCLRSCR"),
            ClrEol => self.emit("JSR RCLREOL"),
            GotoXY => {
                self.expect_sym("(")?;
                let x = self.expr_of(T_INT)?;
                self.expect_sym(",")?;
                let y = self.expr_of(T_INT)?;
                self.expect_sym(")")?;
                self.push_args(&[x, y]);
                self.emit("JSR RGOTOXY");
                self.emit("LEAS 4,S");
            }
            Delay => {
                self.expect_sym("(")?;
                let ms = self.expr_of(T_INT)?;
                self.expect_sym(")")?;
                self.gen(&ms);
                self.emit("JSR RDELAY");
            }
            _ => return Err(self.error_at(p, "to jest funkcja – jej wynik trzeba gdzieś użyć")),
        }
        Ok(())
    }

    /// Pierwszy argument write/read, jeśli to zmienna plikowa.
    fn try_file_arg(&mut self) -> R<Option<Desig>> {
        let Tok::Ident(n) = self.tok().clone() else { return Ok(None) };
        if self.lookup_with(&n).is_none() && !matches!(self.lookup(&n), Some(Sym::Var(_))) {
            return Ok(None);
        }
        let save = self.p;
        match self.designator() {
            Ok(d) if self.file_kind(d.ty).is_some() && (self.is_sym(",") || self.is_sym(")")) => {
                self.uses_files = true;
                Ok(Some(d))
            }
            _ => {
                self.p = save;
                Ok(None)
            }
        }
    }

    /// Zmienna plikowa; `text`: Some(true) – tylko tekstowy, Some(false) – nie tekstowy.
    pub fn file_var(&mut self, text: Option<bool>) -> R<Desig> {
        let p = self.pos();
        let d = self.designator()?;
        let Some(k) = self.file_kind(d.ty) else {
            return Err(self.error_at(p, format!("oczekiwano zmiennej plikowej, a jest {}", self.type_name(d.ty))));
        };
        match text {
            Some(true) if k != FileKind::Text => return Err(self.error_at(p, "oczekiwano pliku tekstowego (text)")),
            Some(false) if k == FileKind::Text => return Err(self.error_at(p, "to działa tylko dla plików binarnych (file, file of)")),
            _ => {}
        }
        self.uses_files = true;
        Ok(d)
    }

    /// Początek operacji na pliku: przy {$I-} błędy nie kończą programu.
    fn io_begin(&mut self, p: Pos) {
        self.uses_files = true;
        if !self.iochk_at(p) {
            self.emit("CLR RIOCHK");
        }
    }

    fn io_end(&mut self, p: Pos) {
        if !self.iochk_at(p) {
            self.emit("INC RIOCHK");
        }
    }

    fn iochk_at(&self, p: Pos) -> bool {
        self.toks.iter().find(|t| t.pos == p).is_none_or(|t| t.iochk)
    }

    /// read/write na pliku typowanym: zmienne typu składowej (już po nazwie pliku).
    fn typed_io(&mut self, f: &Desig, et: TypeId, rt: &str, p: Pos) -> R<()> {
        self.io_begin(p);
        while self.accept_sym(",") {
            let vp = self.pos();
            let v = self.designator()?;
            if !(v.ty == et || self.assignable(et, v.ty) && self.size(v.ty) == self.size(et)) {
                return Err(self.error_at(vp, format!("oczekiwano zmiennej typu {}", self.type_name(et))));
            }
            self.gen_addr(&v);
            self.emit("PSHS X");
            self.gen_addr(f);
            self.emit("PULS Y");
            self.emit(format!("LDD #{}", self.size(et)));
            self.emit(format!("JSR {rt}"));
        }
        self.expect_sym(")")?;
        self.io_end(p);
        Ok(())
    }

    fn write_item(&mut self) -> R<()> {
        let p = self.pos();
        let e = self.expression()?;
        let w = if self.accept_sym(":") { Some(self.expr_of(T_INT)?) } else { None };
        if self.is_sym(":") {
            return self.err("format x:w:d tylko dla liczb rzeczywistych (jeszcze nieobsługiwanych)");
        }
        // szerokość pola do rejestru `reg`, z zachowaniem `keep`
        let width_x = |c: &mut Compiler, keep: &str, reg: &str| match &w {
            None => c.emit(format!("LD{reg} #0")),
            Some(Expr { k: EK::Int(v), .. }) => c.emit(format!("LD{reg} #{}", v & 0xFFFF)),
            Some(we) => {
                c.emit(format!("PSHS {keep}"));
                c.gen(we);
                c.emit(format!("TFR D,{reg}"));
                c.emit(format!("PULS {keep}"));
            }
        };
        match self.class(e.ty) {
            Class::Int => {
                self.gen(&e);
                width_x(self, "D", "X");
                self.emit("JSR RWRINT");
            }
            Class::Char => {
                self.gen(&e);
                width_x(self, "D", "X");
                self.emit("JSR RWRCHW");
            }
            Class::Bool => {
                self.gen(&e);
                width_x(self, "D", "X");
                self.emit("JSR RWRBOOL");
            }
            Class::Str => {
                self.gen_str(&e);
                width_x(self, "X", "Y");
                self.emit("JSR RWRSTR");
            }
            _ => return Err(self.error_at(p, format!("write: nie można wypisać wartości typu {}", self.type_name(e.ty)))),
        }
        Ok(())
    }

    fn str_var(&mut self) -> R<Desig> {
        let p = self.pos();
        let d = self.designator()?;
        if !self.is_str(d.ty) {
            return Err(self.error_at(p, "oczekiwano zmiennej napisowej"));
        }
        Ok(d)
    }

    fn int_var(&mut self) -> R<Desig> {
        let p = self.pos();
        let d = self.designator()?;
        if self.class(d.ty) != Class::Int || self.size(d.ty) != 2 {
            return Err(self.error_at(p, "oczekiwano zmiennej typu integer"));
        }
        Ok(d)
    }

    pub fn str_expr(&mut self) -> R<Expr> {
        let p = self.pos();
        let e = self.expression()?;
        if !self.is_str(e.ty) && self.class(e.ty) != Class::Char {
            return Err(self.error_at(p, format!("oczekiwano napisu, a jest {}", self.type_name(e.ty))));
        }
        Ok(e)
    }

    /// Wyrażenie, które można przypisać do typu `t`.
    pub fn expr_of(&mut self, t: TypeId) -> R<Expr> {
        let p = self.pos();
        let e = self.expression()?;
        if !self.assignable(t, e.ty) {
            return Err(self.error_at(p, format!("niezgodne typy: oczekiwano {}, a jest {}", self.type_name(t), self.type_name(e.ty))));
        }
        Ok(e)
    }

    /// Wartości 16-bit na stos (w kolejności).
    pub fn push_args(&mut self, es: &[Expr]) {
        for e in es {
            match e.k {
                EK::Int(v) => {
                    self.emit(format!("LDD #{}", v & 0xFFFF));
                }
                _ => self.gen(e),
            }
            self.emit("PSHS D");
        }
    }
}

/// Zmienne biblioteki uruchomieniowej (za stałymi, nie zajmują miejsca w pliku .COM).
const RT_VARS: &str = "
RSAVES  RMB 2
RHEAP   RMB 2
RFREE   RMB 2
RSEED   RMB 2
RTMPW   RMB 2
RLST    RMB 1
RLPOS   RMB 1
RLBUF   RMB 257
ROUTF   RMB 2
RINF    RMB 2
RIOCHK  RMB 1
RIORES  RMB 1
RM32    RMB 4
RFCB2   RMB 36
RNEG    RMB 1
RNUMS   RMB 8
RAPTR   RMB 2
RACNT   RMB 1
RAVAL   RMB 2
RADIG   RMB 2
RSTMP   RMB 256
";
