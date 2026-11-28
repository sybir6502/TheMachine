//! # maszyna-asm
//!
//! Prosty, dwuprzebiegowy assembler 6809 (składnia w stylu Motoroli).
//!
//! * etykiety: od pierwszej kolumny lub zakończone `:`; wielkość liter bez znaczenia
//! * komentarze: `;` w dowolnym miejscu, `*` lub `;` na początku linii
//! * liczby: `$FF`, `0xFF`, `%1010`, `123`, `'A'`; `*` = bieżący adres
//! * operatory: `+ - * / % & | ^ << >> ~` i nawiasy `( )`
//! * dyrektywy: `ORG`, `EQU` (lub `=`), `FCB`/`DB`, `FDB`/`DW`, `FCC`,
//!   `RMB`/`DS`, `FILL wartość,ile`, `SETDP`, `END [start]`
//! * wymuszenie trybu: `<adr` = bezpośredni / 8-bit, `>adr` = rozszerzony / 16-bit

use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone)]
pub struct AsmError {
    /// Plik źródłowy (tylko przy [`assemble_file`]).
    pub file: Option<String>,
    pub line: usize,
    pub msg: String,
}

impl fmt::Display for AsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.file {
            Some(file) => write!(f, "{file}:{}: {}", self.line, self.msg),
            None => write!(f, "linia {}: {}", self.line, self.msg),
        }
    }
}

/// Asembluje plik, rozwijając dyrektywy `INCLUDE "plik"` (ścieżki względem
/// pliku, który je zawiera). Błędy wskazują właściwy plik i linię.
pub fn assemble_file(path: &std::path::Path) -> Result<Assembly, Vec<AsmError>> {
    let mut text = String::new();
    let mut origin = Vec::new();
    expand(path, &mut text, &mut origin, 0).map_err(|msg| vec![AsmError { file: Some(path.display().to_string()), line: 0, msg }])?;
    assemble(&text).map_err(|errs| {
        errs.into_iter()
            .map(|mut e| {
                if let Some((f, l)) = origin.get(e.line.wrapping_sub(1)) {
                    e.file = Some(f.clone());
                    e.line = *l;
                }
                e
            })
            .collect()
    })
}

fn expand(path: &std::path::Path, out: &mut String, origin: &mut Vec<(String, usize)>, depth: u32) -> Result<(), String> {
    if depth > 16 {
        return Err("zbyt głębokie zagnieżdżenie INCLUDE".into());
    }
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path.display().to_string();
    for (i, line) in src.lines().enumerate() {
        let code = strip_comment(line).trim();
        let mut words = code.splitn(2, char::is_whitespace);
        if words.next().is_some_and(|w| w.eq_ignore_ascii_case("INCLUDE")) {
            let arg = words.next().unwrap_or("").trim();
            let file = quoted(arg).ok_or_else(|| format!("{name}:{}: INCLUDE \"plik\"", i + 1))?;
            let inc = path.parent().unwrap_or(std::path::Path::new(".")).join(file);
            expand(&inc, out, origin, depth + 1)?;
            continue;
        }
        out.push_str(line);
        out.push('\n');
        origin.push((name.clone(), i + 1));
    }
    Ok(())
}

/// Wynik asemblacji: zawartość 64 KB (bajty nieustawione = `None`).
pub struct Assembly {
    pub mem: Vec<Option<u8>>,
    pub symbols: HashMap<String, u16>,
    pub entry: Option<u16>,
    pub listing: String,
}

impl Assembly {
    /// Najniższy i najwyższy zapisany adres.
    pub fn range(&self) -> Option<(u16, u16)> {
        let lo = self.mem.iter().position(|b| b.is_some())?;
        let hi = self.mem.iter().rposition(|b| b.is_some())?;
        Some((lo as u16, hi as u16))
    }

    /// Obraz pamięci `start..=end`; luki wypełnione `fill`.
    pub fn image(&self, start: u16, end: u16, fill: u8) -> Vec<u8> {
        (start as usize..=end as usize).map(|a| self.mem[a].unwrap_or(fill)).collect()
    }

    pub fn symbol(&self, name: &str) -> Option<u16> {
        self.symbols.get(&name.to_ascii_uppercase()).copied()
    }
}

pub fn assemble(src: &str) -> Result<Assembly, Vec<AsmError>> {
    let mut asm = Assembler::default();
    asm.pass(src, 1);
    asm.errors.clear();
    asm.pass(src, 2);
    if asm.errors.is_empty() {
        Ok(Assembly { mem: asm.mem, symbols: asm.symbols, entry: asm.entry, listing: asm.listing })
    } else {
        Err(asm.errors)
    }
}

// ----------------------------------------------------------------------
// Tablica rozkazów
// ----------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Ins {
    /// Rozkaz bez argumentów.
    Inh(u16),
    /// Grupa ogólna: kod dla trybu natychmiastowego (bezp. +$10, ind. +$20, rozsz. +$30),
    /// rozmiar argumentu natychmiastowego (0 = tryb niedozwolony).
    Gen(u16, u8),
    /// Operacje na pamięci (NEG...CLR, JMP): kod bezpośredni, indeksowy = +$60, rozszerzony = +$70.
    Mem(u8),
    /// Tylko argument natychmiastowy 8-bit (ORCC, ANDCC, CWAI).
    Imm8(u8),
    /// LEAx – tylko indeksowy.
    Lea(u8),
    /// PSHS/PULS/PSHU/PULU.
    Stack(u8),
    /// TFR/EXG.
    Pair(u8),
    /// Skok względny krótki.
    Br(u8),
    /// Skok względny długi (kod może zawierać prefiks $10).
    LBr(u16),
}

fn lookup(m: &str) -> Option<Ins> {
    use Ins::*;
    let i = match m {
        "NEGA" => Inh(0x40), "COMA" => Inh(0x43), "LSRA" => Inh(0x44), "RORA" => Inh(0x46),
        "ASRA" => Inh(0x47), "ASLA" | "LSLA" => Inh(0x48), "ROLA" => Inh(0x49), "DECA" => Inh(0x4A),
        "INCA" => Inh(0x4C), "TSTA" => Inh(0x4D), "CLRA" => Inh(0x4F),
        "NEGB" => Inh(0x50), "COMB" => Inh(0x53), "LSRB" => Inh(0x54), "RORB" => Inh(0x56),
        "ASRB" => Inh(0x57), "ASLB" | "LSLB" => Inh(0x58), "ROLB" => Inh(0x59), "DECB" => Inh(0x5A),
        "INCB" => Inh(0x5C), "TSTB" => Inh(0x5D), "CLRB" => Inh(0x5F),
        "NOP" => Inh(0x12), "SYNC" => Inh(0x13), "DAA" => Inh(0x19), "SEX" => Inh(0x1D),
        "RTS" => Inh(0x39), "ABX" => Inh(0x3A), "RTI" => Inh(0x3B), "MUL" => Inh(0x3D),
        "SWI" => Inh(0x3F), "SWI2" => Inh(0x103F), "SWI3" => Inh(0x113F),

        "SUBA" => Gen(0x80, 1), "CMPA" => Gen(0x81, 1), "SBCA" => Gen(0x82, 1), "SUBD" => Gen(0x83, 2),
        "ANDA" => Gen(0x84, 1), "BITA" => Gen(0x85, 1), "LDA" => Gen(0x86, 1), "STA" => Gen(0x87, 0),
        "EORA" => Gen(0x88, 1), "ADCA" => Gen(0x89, 1), "ORA" => Gen(0x8A, 1), "ADDA" => Gen(0x8B, 1),
        "CMPX" => Gen(0x8C, 2), "JSR" => Gen(0x8D, 0), "LDX" => Gen(0x8E, 2), "STX" => Gen(0x8F, 0),
        "SUBB" => Gen(0xC0, 1), "CMPB" => Gen(0xC1, 1), "SBCB" => Gen(0xC2, 1), "ADDD" => Gen(0xC3, 2),
        "ANDB" => Gen(0xC4, 1), "BITB" => Gen(0xC5, 1), "LDB" => Gen(0xC6, 1), "STB" => Gen(0xC7, 0),
        "EORB" => Gen(0xC8, 1), "ADCB" => Gen(0xC9, 1), "ORB" => Gen(0xCA, 1), "ADDB" => Gen(0xCB, 1),
        "LDD" => Gen(0xCC, 2), "STD" => Gen(0xCD, 0), "LDU" => Gen(0xCE, 2), "STU" => Gen(0xCF, 0),
        "CMPD" => Gen(0x1083, 2), "CMPY" => Gen(0x108C, 2), "LDY" => Gen(0x108E, 2), "STY" => Gen(0x108F, 0),
        "LDS" => Gen(0x10CE, 2), "STS" => Gen(0x10CF, 0),
        "CMPU" => Gen(0x1183, 2), "CMPS" => Gen(0x118C, 2),

        "NEG" => Mem(0x00), "COM" => Mem(0x03), "LSR" => Mem(0x04), "ROR" => Mem(0x06),
        "ASR" => Mem(0x07), "ASL" | "LSL" => Mem(0x08), "ROL" => Mem(0x09), "DEC" => Mem(0x0A),
        "INC" => Mem(0x0C), "TST" => Mem(0x0D), "JMP" => Mem(0x0E), "CLR" => Mem(0x0F),

        "ORCC" => Imm8(0x1A), "ANDCC" => Imm8(0x1C), "CWAI" => Imm8(0x3C),
        "LEAX" => Lea(0x30), "LEAY" => Lea(0x31), "LEAS" => Lea(0x32), "LEAU" => Lea(0x33),
        "PSHS" => Stack(0x34), "PULS" => Stack(0x35), "PSHU" => Stack(0x36), "PULU" => Stack(0x37),
        "EXG" => Pair(0x1E), "TFR" => Pair(0x1F),

        "BRA" => Br(0x20), "BRN" => Br(0x21), "BHI" => Br(0x22), "BLS" => Br(0x23),
        "BHS" | "BCC" => Br(0x24), "BLO" | "BCS" => Br(0x25), "BNE" => Br(0x26), "BEQ" => Br(0x27),
        "BVC" => Br(0x28), "BVS" => Br(0x29), "BPL" => Br(0x2A), "BMI" => Br(0x2B),
        "BGE" => Br(0x2C), "BLT" => Br(0x2D), "BGT" => Br(0x2E), "BLE" => Br(0x2F), "BSR" => Br(0x8D),

        "LBRA" => LBr(0x16), "LBSR" => LBr(0x17), "LBRN" => LBr(0x1021), "LBHI" => LBr(0x1022),
        "LBLS" => LBr(0x1023), "LBHS" | "LBCC" => LBr(0x1024), "LBLO" | "LBCS" => LBr(0x1025),
        "LBNE" => LBr(0x1026), "LBEQ" => LBr(0x1027), "LBVC" => LBr(0x1028), "LBVS" => LBr(0x1029),
        "LBPL" => LBr(0x102A), "LBMI" => LBr(0x102B), "LBGE" => LBr(0x102C), "LBLT" => LBr(0x102D),
        "LBGT" => LBr(0x102E), "LBLE" => LBr(0x102F),
        _ => return None,
    };
    Some(i)
}

// ----------------------------------------------------------------------
// Asembler
// ----------------------------------------------------------------------

type Res<T> = Result<T, String>;

#[derive(Default)]
struct Assembler {
    pass: u8,
    pc: u16,
    dp: u8,
    line_no: usize,
    symbols: HashMap<String, u16>,
    /// Wybór rozmiaru argumentu z 1. przebiegu (numer linii -> wariant).
    sizes: HashMap<usize, u8>,
    /// Etykiety zdefiniowane w bieżącym przebiegu (wykrywanie powtórzeń).
    defined: std::collections::HashSet<String>,
    mem: Vec<Option<u8>>,
    errors: Vec<AsmError>,
    entry: Option<u16>,
    listing: String,
    ended: bool,
}

/// Wartość wyrażenia; `known == false` gdy użyto symbolu jeszcze nieznanego (przebieg 1).
#[derive(Clone, Copy)]
struct Val {
    v: i64,
    known: bool,
}

impl Assembler {
    fn pass(&mut self, src: &str, pass: u8) {
        self.pass = pass;
        self.pc = 0;
        self.dp = 0;
        self.ended = false;
        self.defined.clear();
        self.mem = vec![None; 0x10000];
        self.listing.clear();
        for (i, raw) in src.lines().enumerate() {
            if self.ended {
                break;
            }
            self.line_no = i + 1;
            let start = self.pc;
            match self.line(raw) {
                Ok(bytes) => {
                    if pass == 2 {
                        self.list(start, &bytes, raw);
                    }
                    for b in bytes {
                        self.emit(b);
                    }
                }
                Err(msg) => {
                    if pass == 2 {
                        self.errors.push(AsmError { file: None, line: self.line_no, msg });
                    }
                }
            }
        }
    }

    fn list(&mut self, addr: u16, bytes: &[u8], src: &str) {
        use std::fmt::Write;
        let mut hex = String::new();
        for b in bytes.iter().take(5) {
            let _ = write!(hex, "{b:02X} ");
        }
        if bytes.len() > 5 {
            hex.push_str("..");
        }
        let a = if bytes.is_empty() { "    ".to_string() } else { format!("{addr:04X}") };
        let _ = writeln!(self.listing, "{:5} {a}  {hex:16} {src}", self.line_no);
    }

    fn emit(&mut self, b: u8) {
        if self.pass == 2 {
            if self.mem[self.pc as usize].is_some() {
                self.errors.push(AsmError { file: None, line: self.line_no, msg: format!("nadpisanie adresu ${:04X}", self.pc) });
            }
            self.mem[self.pc as usize] = Some(b);
        }
        self.pc = self.pc.wrapping_add(1);
    }

    fn define(&mut self, name: &str, value: u16) -> Res<()> {
        let key = name.to_ascii_uppercase();
        if !is_ident(&key) {
            return Err(format!("niepoprawna etykieta '{name}'"));
        }
        if !self.defined.insert(key.clone()) {
            return Err(format!("etykieta '{name}' zdefiniowana ponownie"));
        }
        if self.pass == 1 {
            self.symbols.insert(key, value);
        } else if self.symbols.get(&key) != Some(&value) {
            // EQU z odwołaniem w przód może się ustalić dopiero teraz
            self.symbols.insert(key, value);
        }
        Ok(())
    }

    fn line(&mut self, raw: &str) -> Res<Vec<u8>> {
        let text = strip_comment(raw);
        let trimmed = text.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('*') {
            return Ok(vec![]);
        }
        let mut rest = text;
        let mut label: Option<&str> = None;
        if !text.starts_with(char::is_whitespace) {
            let end = text.find(char::is_whitespace).unwrap_or(text.len());
            label = Some(text[..end].trim_end_matches(':'));
            rest = &text[end..];
        }
        let rest = rest.trim_start();
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let mut op = &rest[..end];
        let mut operand = rest[end..].trim();
        if label.is_none() && op.ends_with(':') {
            label = Some(op.trim_end_matches(':'));
            let r = operand;
            let e = r.find(char::is_whitespace).unwrap_or(r.len());
            op = &r[..e];
            operand = r[e..].trim();
        }
        let opu = op.to_ascii_uppercase();

        if opu == "EQU" || opu == "=" {
            let l = label.ok_or("EQU wymaga etykiety")?;
            let v = self.eval(operand)?;
            if v.known {
                self.define(l, v.v as u16)?;
            }
            return Ok(vec![]);
        }
        if let Some(l) = label {
            if !l.is_empty() {
                self.define(l, self.pc)?;
            }
        }
        if opu.is_empty() {
            return Ok(vec![]);
        }
        self.directive_or_instr(&opu, operand)
    }

    fn require_known(&self, v: Val, what: &str) -> Res<()> {
        if !v.known && self.pass == 2 {
            return Err(format!("nieznany symbol w '{what}'"));
        }
        Ok(())
    }

    /// Wartość wyrażenia; w przebiegu 1 dopuszcza nieznane symbole.
    fn eval(&self, s: &str) -> Res<Val> {
        let mut p = Expr { s: s.as_bytes(), pos: 0, asm: self, known: true };
        let v = p.parse()?;
        p.skip_ws();
        if p.pos != p.s.len() {
            return Err(format!("nieoczekiwany tekst w wyrażeniu '{s}'"));
        }
        let val = Val { v, known: p.known };
        self.require_known(val, s)?;
        Ok(val)
    }

    fn directive_or_instr(&mut self, op: &str, arg: &str) -> Res<Vec<u8>> {
        match op {
            "ORG" => {
                let v = self.eval(arg)?;
                self.require_known_p1(v, "ORG")?;
                self.pc = v.v as u16;
                Ok(vec![])
            }
            "SETDP" => {
                let v = self.eval(arg)?;
                self.dp = v.v as u8;
                Ok(vec![])
            }
            "END" => {
                self.ended = true;
                if !arg.is_empty() {
                    let v = self.eval(arg)?;
                    self.entry = Some(v.v as u16);
                }
                Ok(vec![])
            }
            "RMB" | "DS" => {
                let v = self.eval(arg)?;
                self.require_known_p1(v, op)?;
                self.pc = self.pc.wrapping_add(v.v as u16);
                Ok(vec![])
            }
            "FILL" => {
                let parts = split_top(arg);
                if parts.len() != 2 {
                    return Err("FILL wartość,ile".into());
                }
                let v = self.eval(parts[0])?;
                let n = self.eval(parts[1])?;
                self.require_known_p1(n, op)?;
                Ok(vec![v.v as u8; n.v as usize])
            }
            "FCB" | "DB" | ".BYTE" => {
                let mut out = vec![];
                for p in split_top(arg) {
                    if let Some(s) = quoted(p) {
                        out.extend_from_slice(s.as_bytes());
                    } else {
                        let v = self.eval(p)?;
                        if v.v < -128 || v.v > 255 {
                            return Err(format!("wartość {} nie mieści się w bajcie", v.v));
                        }
                        out.push(v.v as u8);
                    }
                }
                Ok(out)
            }
            "FDB" | "DW" | ".WORD" => {
                let mut out = vec![];
                for p in split_top(arg) {
                    let v = self.eval(p)?.v as u16;
                    out.extend_from_slice(&v.to_be_bytes());
                }
                Ok(out)
            }
            "FCC" => {
                let a = arg.trim();
                let mut ch = a.chars();
                let delim = ch.next().ok_or("FCC wymaga tekstu")?;
                let body = &a[delim.len_utf8()..];
                let end = body.find(delim).ok_or("FCC: brak ogranicznika końca")?;
                Ok(body.as_bytes()[..end].to_vec())
            }
            _ => {
                let ins = lookup(op).ok_or_else(|| format!("nieznany rozkaz '{op}'"))?;
                self.instr(ins, arg)
            }
        }
    }

    fn require_known_p1(&self, v: Val, what: &str) -> Res<()> {
        if !v.known {
            return Err(format!("{what}: wartość musi być znana w pierwszym przebiegu"));
        }
        Ok(())
    }

    /// Zapamiętuje/odczytuje wybór rozmiaru dla bieżącej linii.
    fn size_choice(&mut self, compute: impl FnOnce() -> u8) -> u8 {
        if self.pass == 1 {
            let c = compute();
            self.sizes.insert(self.line_no, c);
            c
        } else {
            *self.sizes.get(&self.line_no).unwrap_or(&0)
        }
    }

    fn instr(&mut self, ins: Ins, arg: &str) -> Res<Vec<u8>> {
        let mut out = vec![];
        let opcode = |out: &mut Vec<u8>, op: u16| {
            if op > 0xFF {
                out.push((op >> 8) as u8);
            }
            out.push(op as u8);
        };
        match ins {
            Ins::Inh(op) => {
                if !arg.is_empty() {
                    return Err("rozkaz nie przyjmuje argumentu".into());
                }
                opcode(&mut out, op);
            }
            Ins::Imm8(op) => {
                let e = arg.strip_prefix('#').ok_or("wymagany argument natychmiastowy '#'")?;
                let v = self.eval(e)?;
                opcode(&mut out, op as u16);
                out.push(v.v as u8);
            }
            Ins::Gen(op, imm) => {
                if let Some(e) = arg.strip_prefix('#') {
                    if imm == 0 {
                        return Err("tryb natychmiastowy niedozwolony".into());
                    }
                    let v = self.eval(e)?;
                    opcode(&mut out, op);
                    if imm == 1 {
                        check8(v.v)?;
                        out.push(v.v as u8);
                    } else {
                        out.extend_from_slice(&(v.v as u16).to_be_bytes());
                    }
                } else {
                    self.memory_operand(&mut out, arg, op + 0x10, op + 0x20, op + 0x30)?;
                }
            }
            Ins::Mem(op) => {
                let op = op as u16;
                self.memory_operand(&mut out, arg, op, op + 0x60, op + 0x70)?;
            }
            Ins::Lea(op) => {
                out.push(op);
                let inner = arg.trim();
                let (ind, inner) = match inner.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                    Some(i) => (true, i),
                    None => (false, inner),
                };
                if !inner.contains(',') {
                    return Err("LEA wymaga trybu indeksowego".into());
                }
                let pc_after = self.pc.wrapping_add(1);
                self.indexed(&mut out, inner, ind, pc_after)?;
            }
            Ins::Stack(op) => {
                let user = op & 2 != 0;
                let mut mask = 0u8;
                for r in split_top(arg) {
                    mask |= match r.trim().to_ascii_uppercase().as_str() {
                        "PC" => 0x80,
                        "U" if !user => 0x40,
                        "S" if user => 0x40,
                        "Y" => 0x20,
                        "X" => 0x10,
                        "DP" => 0x08,
                        "B" => 0x04,
                        "A" => 0x02,
                        "D" => 0x06,
                        "CC" => 0x01,
                        "" => 0,
                        o => return Err(format!("niepoprawny rejestr '{o}' na liście")),
                    };
                }
                out.push(op);
                out.push(mask);
            }
            Ins::Pair(op) => {
                let parts = split_top(arg);
                if parts.len() != 2 {
                    return Err("wymagane dwa rejestry".into());
                }
                let code = |r: &str| -> Res<u8> {
                    Ok(match r.trim().to_ascii_uppercase().as_str() {
                        "D" => 0, "X" => 1, "Y" => 2, "U" => 3, "S" => 4, "PC" => 5,
                        "A" => 8, "B" => 9, "CC" => 10, "DP" => 11,
                        o => return Err(format!("niepoprawny rejestr '{o}'")),
                    })
                };
                let (a, b) = (code(parts[0])?, code(parts[1])?);
                if (a < 8) != (b < 8) {
                    return Err("rejestry różnej wielkości".into());
                }
                out.push(op);
                out.push(a << 4 | b);
            }
            Ins::Br(op) => {
                let t = self.eval(arg)?;
                let off = t.v - (self.pc as i64 + 2);
                if t.known && !(-128..=127).contains(&off) {
                    return Err(format!("skok poza zasięgiem ({off}), użyj L{}", "B..."));
                }
                out.push(op);
                out.push(off as u8);
            }
            Ins::LBr(op) => {
                let len = if op > 0xFF { 4 } else { 3 };
                let t = self.eval(arg)?;
                let off = t.v - (self.pc as i64 + len);
                opcode(&mut out, op);
                out.extend_from_slice(&(off as u16).to_be_bytes());
            }
        }
        Ok(out)
    }

    /// Argument pamięciowy: bezpośredni, rozszerzony, indeksowy lub pośredni.
    fn memory_operand(&mut self, out: &mut Vec<u8>, arg: &str, dir: u16, idx: u16, ext: u16) -> Res<()> {
        let arg = arg.trim();
        if arg.is_empty() {
            return Err("brak argumentu".into());
        }
        let push_op = |out: &mut Vec<u8>, op: u16| {
            if op > 0xFF {
                out.push((op >> 8) as u8);
            }
            out.push(op as u8);
        };
        let oplen = if dir > 0xFF { 2u16 } else { 1 };

        if let Some(inner) = arg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            push_op(out, idx);
            let pc_after = self.pc.wrapping_add(oplen);
            if inner.contains(',') {
                return self.indexed(out, inner, true, pc_after);
            }
            // [adres] – rozszerzony pośredni
            let v = self.eval(inner)?;
            out.push(0x9F);
            out.extend_from_slice(&(v.v as u16).to_be_bytes());
            return Ok(());
        }
        if has_top_comma(arg) {
            push_op(out, idx);
            let pc_after = self.pc.wrapping_add(oplen);
            return self.indexed(out, arg, false, pc_after);
        }
        let (force, e) = if let Some(e) = arg.strip_prefix('<') {
            (Some(0), e)
        } else if let Some(e) = arg.strip_prefix('>') {
            (Some(1), e)
        } else {
            (None, arg)
        };
        let v = self.eval(e)?;
        let dp = self.dp;
        let choice = self.size_choice(|| {
            force.unwrap_or(if v.known && (v.v as u16 >> 8) as u8 == dp && (0..=0xFFFF).contains(&v.v) {
                0
            } else {
                1
            })
        });
        if choice == 0 {
            push_op(out, dir);
            out.push(v.v as u8);
        } else {
            push_op(out, ext);
            out.extend_from_slice(&(v.v as u16).to_be_bytes());
        }
        Ok(())
    }

    /// Bajt(y) trybu indeksowego. `pc_after_op` = adres bajtu postbyte.
    fn indexed(&mut self, out: &mut Vec<u8>, arg: &str, ind: bool, pc_after_op: u16) -> Res<()> {
        let parts = split_top(arg);
        if parts.len() != 2 {
            return Err(format!("niepoprawny tryb indeksowy '{arg}'"));
        }
        let off = parts[0].trim();
        let regs = parts[1].trim().to_ascii_uppercase();
        let ib: u8 = if ind { 0x10 } else { 0 };
        let rbits = |r: &str| -> Res<u8> {
            Ok(match r {
                "X" => 0x00,
                "Y" => 0x20,
                "U" => 0x40,
                "S" => 0x60,
                o => return Err(format!("niepoprawny rejestr indeksowy '{o}'")),
            })
        };

        // auto-inkrementacja / dekrementacja
        if off.is_empty() {
            if let Some(r) = regs.strip_suffix("++") {
                out.push(0x81 | rbits(r)? | ib);
                return Ok(());
            }
            if let Some(r) = regs.strip_suffix('+') {
                if ind {
                    return Err("tryb ,R+ nie może być pośredni".into());
                }
                out.push(0x80 | rbits(r)?);
                return Ok(());
            }
            if let Some(r) = regs.strip_prefix("--") {
                out.push(0x83 | rbits(r)? | ib);
                return Ok(());
            }
            if let Some(r) = regs.strip_prefix('-') {
                if ind {
                    return Err("tryb ,-R nie może być pośredni".into());
                }
                out.push(0x82 | rbits(r)?);
                return Ok(());
            }
            out.push(0x84 | rbits(&regs)? | ib);
            return Ok(());
        }

        if regs == "PCR" || regs == "PC" {
            let (force, e) = force_prefix(off);
            let t = self.eval(e)?;
            let rel = regs == "PCR";
            let known = t.known;
            let choice = self.size_choice(|| {
                if let Some(f) = force {
                    return f + 1;
                }
                if !known {
                    return 2;
                }
                let o8 = if rel { t.v - (pc_after_op as i64 + 2) } else { t.v };
                if (-128..=127).contains(&o8) { 1 } else { 2 }
            });
            if choice == 1 {
                let o = if rel { t.v - (pc_after_op as i64 + 2) } else { t.v };
                if t.known && !(-128..=127).contains(&o) {
                    return Err("przesunięcie PCR poza zakresem 8 bitów".into());
                }
                out.push(0x8C | ib);
                out.push(o as u8);
            } else {
                let o = if rel { t.v - (pc_after_op as i64 + 3) } else { t.v };
                out.push(0x8D | ib);
                out.extend_from_slice(&(o as u16).to_be_bytes());
            }
            return Ok(());
        }

        let r = rbits(&regs)?;
        match off.to_ascii_uppercase().as_str() {
            "A" => {
                out.push(0x86 | r | ib);
                return Ok(());
            }
            "B" => {
                out.push(0x85 | r | ib);
                return Ok(());
            }
            "D" => {
                out.push(0x8B | r | ib);
                return Ok(());
            }
            _ => {}
        }
        let (force, e) = force_prefix(off);
        let v = self.eval(e)?;
        // 0 = bez przesunięcia lub 5-bit, 1 = 8-bit, 2 = 16-bit
        let choice = self.size_choice(|| {
            if let Some(f) = force {
                return f + 1;
            }
            if !v.known {
                return 2;
            }
            if v.v == 0 || ((-16..=15).contains(&v.v) && !ind) {
                0
            } else if (-128..=127).contains(&v.v) {
                1
            } else {
                2
            }
        });
        match choice {
            0 if v.v == 0 => out.push(0x84 | r | ib),
            0 => {
                if !(-16..=15).contains(&v.v) {
                    return Err("przesunięcie poza zakresem 5 bitów".into());
                }
                out.push(r | (v.v as u8 & 0x1F));
            }
            1 => {
                if !(-128..=127).contains(&v.v) {
                    return Err("przesunięcie poza zakresem 8 bitów".into());
                }
                out.push(0x88 | r | ib);
                out.push(v.v as u8);
            }
            _ => {
                out.push(0x89 | r | ib);
                out.extend_from_slice(&(v.v as u16).to_be_bytes());
            }
        }
        Ok(())
    }
}

fn check8(v: i64) -> Res<()> {
    if !(-128..=255).contains(&v) {
        return Err(format!("wartość {v} nie mieści się w 8 bitach"));
    }
    Ok(())
}

fn force_prefix(s: &str) -> (Option<u8>, &str) {
    if let Some(e) = s.strip_prefix('<') {
        (Some(0), e)
    } else if let Some(e) = s.strip_prefix('>') {
        (Some(1), e)
    } else {
        (None, s)
    }
}

fn is_ident(s: &str) -> bool {
    let mut c = s.chars();
    matches!(c.next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_' || ch == '.' || ch == '@')
        && c.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == '@' || ch == '$')
}

/// Usuwa komentarz `;` (z pominięciem napisów i znaków w apostrofach).
fn strip_comment(s: &str) -> &str {
    let b = s.as_bytes();
    let mut i = 0;
    let mut in_str = false;
    while i < b.len() {
        match b[i] {
            b'"' => in_str = !in_str,
            b'\'' if !in_str => {
                i += 2; // znak po apostrofie
                if i < b.len() && b[i] == b'\'' {
                    i += 1;
                }
                continue;
            }
            b';' if !in_str => return &s[..i],
            _ => {}
        }
        i += 1;
    }
    s
}

/// Dzieli po przecinkach najwyższego poziomu (poza nawiasami i napisami).
fn split_top(s: &str) -> Vec<&str> {
    let b = s.as_bytes();
    let mut parts = vec![];
    let mut depth = 0i32;
    let mut in_str = false;
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => in_str = !in_str,
            b'\'' if !in_str => {
                i += 2;
                if i < b.len() && b[i] == b'\'' {
                    i += 1;
                }
                continue;
            }
            b'(' | b'[' if !in_str => depth += 1,
            b')' | b']' if !in_str => depth -= 1,
            b',' if !in_str && depth == 0 => {
                parts.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    parts.push(s[start..].trim());
    parts
}

fn has_top_comma(s: &str) -> bool {
    split_top(s).len() > 1
}

fn quoted(s: &str) -> Option<&str> {
    let s = s.trim();
    s.strip_prefix('"')?.strip_suffix('"')
}

// ----------------------------------------------------------------------
// Wyrażenia
// ----------------------------------------------------------------------

struct Expr<'a> {
    s: &'a [u8],
    pos: usize,
    asm: &'a Assembler,
    known: bool,
}

impl Expr<'_> {
    fn skip_ws(&mut self) {
        while self.pos < self.s.len() && self.s[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.s.get(self.pos).copied()
    }
    fn eat(&mut self, tok: &str) -> bool {
        self.skip_ws();
        if self.s[self.pos..].starts_with(tok.as_bytes()) {
            self.pos += tok.len();
            true
        } else {
            false
        }
    }

    fn parse(&mut self) -> Res<i64> {
        self.binary(0)
    }

    fn binary(&mut self, level: usize) -> Res<i64> {
        const LEVELS: [&[&str]; 6] = [&["|"], &["^"], &["&"], &["<<", ">>"], &["+", "-"], &["*", "/", "%"]];
        if level == LEVELS.len() {
            return self.unary();
        }
        let mut v = self.binary(level + 1)?;
        'outer: loop {
            for &op in LEVELS[level] {
                if self.eat(op) {
                    let r = self.binary(level + 1)?;
                    v = match op {
                        "|" => v | r,
                        "^" => v ^ r,
                        "&" => v & r,
                        "<<" => v << (r & 63),
                        ">>" => v >> (r & 63),
                        "+" => v + r,
                        "-" => v - r,
                        "*" => v * r,
                        "/" | "%" => {
                            if r == 0 {
                                if self.known {
                                    return Err("dzielenie przez zero".into());
                                }
                                0
                            } else if op == "/" {
                                v / r
                            } else {
                                v % r
                            }
                        }
                        _ => unreachable!(),
                    };
                    continue 'outer;
                }
            }
            return Ok(v);
        }
    }

    fn unary(&mut self) -> Res<i64> {
        if self.eat("-") {
            return Ok(-self.unary()?);
        }
        if self.eat("+") {
            return self.unary();
        }
        if self.eat("~") {
            return Ok(!self.unary()? & 0xFFFF);
        }
        self.primary()
    }

    fn primary(&mut self) -> Res<i64> {
        let c = self.peek().ok_or("brak wartości w wyrażeniu")?;
        if c == b'(' {
            self.pos += 1;
            let v = self.parse()?;
            if !self.eat(")") {
                return Err("brak ')'".into());
            }
            return Ok(v);
        }
        if c == b'*' {
            self.pos += 1;
            return Ok(self.asm.pc as i64);
        }
        if c == b'\'' {
            let ch = *self.s.get(self.pos + 1).ok_or("pusty znak")?;
            self.pos += 2;
            if self.s.get(self.pos) == Some(&b'\'') {
                self.pos += 1;
            }
            return Ok(ch as i64);
        }
        let (radix, skip) = if c == b'$' {
            (16, 1)
        } else if c == b'%' {
            (2, 1)
        } else if self.s[self.pos..].starts_with(b"0x") || self.s[self.pos..].starts_with(b"0X") {
            (16, 2)
        } else if c.is_ascii_digit() {
            (10, 0)
        } else {
            (0, 0)
        };
        if radix != 0 {
            self.pos += skip;
            let st = self.pos;
            while self.pos < self.s.len() && (self.s[self.pos] as char).is_digit(radix) {
                self.pos += 1;
            }
            let t = std::str::from_utf8(&self.s[st..self.pos]).unwrap();
            return i64::from_str_radix(t, radix).map_err(|_| "niepoprawna liczba".to_string());
        }
        let st = self.pos;
        while self.pos < self.s.len() {
            let ch = self.s[self.pos];
            if ch.is_ascii_alphanumeric() || matches!(ch, b'_' | b'.' | b'@' | b'$') {
                self.pos += 1;
            } else {
                break;
            }
        }
        if st == self.pos {
            return Err(format!("nieoczekiwany znak '{}'", c as char));
        }
        let name = std::str::from_utf8(&self.s[st..self.pos]).unwrap().to_ascii_uppercase();
        match self.asm.symbols.get(&name) {
            Some(&v) => Ok(v as i64),
            None => {
                if self.asm.pass == 2 {
                    Err(format!("nieznany symbol '{name}'"))
                } else {
                    self.known = false;
                    Ok(0)
                }
            }
        }
    }
}
