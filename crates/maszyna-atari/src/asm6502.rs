//! Prosty asembler 6502 (rozkazy oficjalne) – do systemu operacyjnego Atari
//! i programów testowych.
//!
//! Składnia: `etykieta:` (lokalne `@nazwa` w obrębie ostatniej zwykłej etykiety),
//! `NAZWA = wyrażenie`, dyrektywy `.org`, `.byte` (liczby i "napisy"), `.word`,
//! `.ds n` (n zer), `.align n`; komentarze od `;`. Wyrażenia: `$hex`, `%bin`, liczby
//! dziesiętne, `'z'`, `*` (bieżący adres), `+ - * / & | ^ << >>`, jednoargumentowe
//! `- < > ~`, nawiasy kwadratowe `[ ]`. Tryby: `#n`, `n`, `n,X`, `n,Y`, `(n,X)`,
//! `(n),Y`, `(n)`, `A`. Strona zerowa jest wybierana, gdy wartość jest już znana
//! i mniejsza niż 256.

use maszyna_nes::opcodes::{decode, Mode};
use std::collections::HashMap;

#[derive(Debug)]
pub struct Image {
    pub mem: Vec<u8>,
    pub used: Vec<bool>,
    pub symbols: HashMap<String, u16>,
    /// Ciągłe kawałki kodu i danych w kolejności ze źródła (adres, bajty).
    pub segments: Vec<(u16, Vec<u8>)>,
}

impl Image {
    /// Bajty z zakresu `[from, to)`.
    pub fn range(&self, from: u16, to: u32) -> Vec<u8> {
        self.mem[from as usize..to as usize].to_vec()
    }

    /// Plik `.xex`: segmenty w kolejności ze źródła (np. segment z `INITAD` za
    /// kodem, który ma zostać wywołany).
    pub fn xex(&self) -> Vec<u8> {
        let mut out = vec![0xFF, 0xFF];
        for (start, data) in &self.segments {
            out.extend_from_slice(&start.to_le_bytes());
            out.extend_from_slice(&(start + data.len() as u16 - 1).to_le_bytes());
            out.extend_from_slice(data);
        }
        out
    }

    pub fn sym(&self, name: &str) -> u16 {
        *self.symbols.get(&name.to_ascii_uppercase()).unwrap_or_else(|| panic!("brak symbolu {name}"))
    }
}

fn opcodes() -> HashMap<(&'static str, Mode), u8> {
    let mut m = HashMap::new();
    for i in 0..=255u8 {
        let o = decode(i);
        if o.official {
            m.entry((o.mnem.name(), o.mode)).or_insert(i);
        }
    }
    m
}

struct Asm {
    syms: HashMap<String, u16>,
    known_all: bool,
    final_pass: bool,
    pc: u32,
    global: String,
    changed: bool,
    /// Nazwy zdefiniowane w bieżącym przebiegu (wykrywanie podwójnych definicji).
    defined: std::collections::HashSet<String>,
}

impl Asm {
    fn name(&self, n: &str) -> String {
        let n = n.to_ascii_uppercase();
        if n.starts_with('@') {
            format!("{}{n}", self.global)
        } else {
            n
        }
    }

    fn define(&mut self, n: &str, v: u16) -> Result<(), String> {
        let n = self.name(n);
        if !self.defined.insert(n.clone()) {
            return Err(format!("symbol {n} zdefiniowany dwa razy (wielkość liter nie ma znaczenia)"));
        }
        if self.syms.get(&n) != Some(&v) {
            self.changed = true;
            self.syms.insert(n, v);
        }
        Ok(())
    }
}

/// Wyrażenie: wartość albo `None`, gdy zależy od nieznanego jeszcze symbolu.
struct Expr<'a> {
    s: &'a [u8],
    i: usize,
}

impl Expr<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i] == b' ' {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }

    fn eat(&mut self, t: &str) -> bool {
        self.ws();
        if self.s[self.i..].starts_with(t.as_bytes()) {
            self.i += t.len();
            true
        } else {
            false
        }
    }

    fn binary(&mut self, a: &Asm, level: u8) -> Result<Option<i64>, String> {
        if level == 4 {
            return self.unary(a);
        }
        let ops: &[&str] = match level {
            0 => &["|", "^"],
            1 => &["&"],
            2 => &["+", "-", "<<", ">>"],
            _ => &["*", "/"],
        };
        let mut l = self.binary(a, level + 1)?;
        'outer: loop {
            for &op in ops {
                // "<<" przed "<" (jednoargumentowe < nie występuje po wartości)
                if (op == "+" || op == "-") && self.s[self.i..].starts_with(b"<<") {
                    continue;
                }
                if self.eat(op) {
                    let r = self.binary(a, level + 1)?;
                    l = match (l, r) {
                        (Some(x), Some(y)) => Some(match op {
                            "|" => x | y,
                            "^" => x ^ y,
                            "&" => x & y,
                            "+" => x + y,
                            "-" => x - y,
                            "<<" => x << y,
                            ">>" => x >> y,
                            "*" => x * y,
                            _ => {
                                if y == 0 {
                                    return Err("dzielenie przez zero".into());
                                }
                                x / y
                            }
                        }),
                        _ => None,
                    };
                    continue 'outer;
                }
            }
            return Ok(l);
        }
    }

    fn unary(&mut self, a: &Asm) -> Result<Option<i64>, String> {
        let c = self.peek().ok_or("brak wyrażenia")?;
        match c {
            b'-' | b'<' | b'>' | b'~' => {
                self.i += 1;
                let v = self.unary(a)?;
                Ok(v.map(|v| match c {
                    b'-' => -v,
                    b'<' => v & 0xFF,
                    b'>' => (v >> 8) & 0xFF,
                    _ => !v,
                }))
            }
            b'[' => {
                self.i += 1;
                let v = self.binary(a, 0)?;
                if !self.eat("]") {
                    return Err("brak ]".into());
                }
                Ok(v)
            }
            b'$' | b'%' | b'0'..=b'9' => {
                let (radix, start) = match c {
                    b'$' => (16, self.i + 1),
                    b'%' => (2, self.i + 1),
                    _ => (10, self.i),
                };
                let mut j = start;
                while j < self.s.len() && (self.s[j] as char).is_digit(radix) {
                    j += 1;
                }
                let t = std::str::from_utf8(&self.s[start..j]).unwrap();
                self.i = j;
                i64::from_str_radix(t, radix).map(Some).map_err(|_| format!("zła liczba '{t}'"))
            }
            b'\'' => {
                let v = *self.s.get(self.i + 1).ok_or("zły znak")?;
                self.i += 2;
                self.eat("'");
                Ok(Some(v as i64))
            }
            b'*' => {
                self.i += 1;
                Ok(Some(a.pc as i64))
            }
            _ if c == b'@' || c == b'_' || c.is_ascii_alphabetic() => {
                let st = self.i;
                self.i += 1;
                while self.i < self.s.len() && (self.s[self.i] == b'_' || self.s[self.i].is_ascii_alphanumeric()) {
                    self.i += 1;
                }
                let n = a.name(std::str::from_utf8(&self.s[st..self.i]).unwrap());
                match a.syms.get(&n) {
                    Some(&v) => Ok(Some(v as i64)),
                    None if a.final_pass => Err(format!("nieznany symbol {n}")),
                    None => Ok(None),
                }
            }
            _ => Err(format!("nieoczekiwany znak '{}'", c as char)),
        }
    }
}

fn eval(a: &Asm, s: &str) -> Result<Option<i64>, String> {
    let mut e = Expr { s: s.as_bytes(), i: 0 };
    let v = e.binary(a, 0)?;
    if e.peek().is_some() {
        return Err(format!("nadmiarowe znaki w wyrażeniu '{s}'"));
    }
    Ok(v)
}

/// Dzieli listę po przecinkach (poza napisami).
fn split_list(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut q = false;
    for ch in s.chars() {
        match ch {
            '"' => {
                q = !q;
                cur.push(ch)
            }
            ',' if !q => out.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(ch),
        }
    }
    out.push(cur.trim().to_string());
    out
}

fn strip_comment(l: &str) -> &str {
    let mut q = false;
    let mut sq = false;
    for (i, ch) in l.char_indices() {
        match ch {
            '"' if !sq => q = !q,
            '\'' if !q => sq = !sq && l[i + 1..].chars().nth(1) == Some('\''),
            ';' if !q && !sq => return &l[..i],
            _ => {}
        }
    }
    l
}

pub fn assemble(src: &str) -> Result<Image, String> {
    let ops = opcodes();
    let mut a = Asm { syms: HashMap::new(), known_all: false, final_pass: false, pc: 0, global: String::new(), changed: true, defined: Default::default() };
    let mut mem = vec![0u8; 0x10000];
    let mut used = vec![false; 0x10000];
    let mut segments: Vec<(u16, Vec<u8>)> = Vec::new();
    for pass in 0..12 {
        // ostatni przebieg wymusza zgłoszenie nieznanych symboli
        a.final_pass = (pass > 0 && !a.changed && a.known_all) || pass == 11;
        a.changed = false;
        a.defined.clear();
        a.known_all = true;
        a.pc = 0;
        a.global.clear();
        if a.final_pass {
            mem.iter_mut().for_each(|b| *b = 0);
            used.iter_mut().for_each(|b| *b = false);
        }
        for (ln, raw) in src.lines().enumerate() {
            let err = |e: String| format!("wiersz {}: {e}\n  {}", ln + 1, raw.trim());
            let mut l = strip_comment(raw).trim().to_string();
            // etykieta
            if let Some(p) = l.find(':') {
                let lab = &l[..p];
                if !lab.is_empty() && lab.chars().all(|c| c == '_' || c == '@' || c.is_ascii_alphanumeric()) {
                    if !lab.starts_with('@') {
                        a.global = lab.to_ascii_uppercase();
                    }
                    let pc = a.pc as u16;
                    a.define(lab, pc).map_err(err)?;
                    l = l[p + 1..].trim().to_string();
                }
            }
            if l.is_empty() {
                continue;
            }
            // NAZWA = wyrażenie
            if let Some(p) = l.find('=') {
                let n = l[..p].trim();
                if !n.is_empty() && n.chars().all(|c| c == '_' || c.is_ascii_alphanumeric()) {
                    match eval(&a, l[p + 1..].trim()).map_err(err)? {
                        Some(v) => a.define(n, v as u16).map_err(err)?,
                        None => a.known_all = false,
                    }
                    continue;
                }
            }
            let (word, rest) = match l.find(' ') {
                Some(p) => (l[..p].to_ascii_uppercase(), l[p + 1..].trim().to_string()),
                None => (l.to_ascii_uppercase(), String::new()),
            };
            let mut emit = |a: &mut Asm, b: u8| {
                if a.final_pass {
                    let p = a.pc as usize & 0xFFFF;
                    mem[p] = b;
                    used[p] = true;
                    match segments.last_mut() {
                        Some((s, d)) if *s as usize + d.len() == p => d.push(b),
                        _ => segments.push((p as u16, vec![b])),
                    }
                }
                a.pc += 1;
            };
            let value = |a: &mut Asm, s: &str| -> Result<i64, String> {
                match eval(a, s)? {
                    Some(v) => Ok(v),
                    None => {
                        a.known_all = false;
                        Ok(0)
                    }
                }
            };
            match word.as_str() {
                ".ORG" => a.pc = value(&mut a, &rest).map_err(err)? as u32,
                ".BYTE" | ".DB" => {
                    for it in split_list(&rest) {
                        if let Some(t) = it.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
                            for b in t.bytes() {
                                emit(&mut a, b);
                            }
                        } else {
                            let v = value(&mut a, &it).map_err(err)?;
                            if a.final_pass && !(-128..=255).contains(&v) {
                                return Err(err(format!("wartość {v} nie mieści się w bajcie")));
                            }
                            emit(&mut a, v as u8);
                        }
                    }
                }
                ".WORD" | ".DW" => {
                    for it in split_list(&rest) {
                        let v = value(&mut a, &it).map_err(err)? as u16;
                        emit(&mut a, v as u8);
                        emit(&mut a, (v >> 8) as u8);
                    }
                }
                ".DS" => {
                    let n = value(&mut a, &rest).map_err(err)?;
                    for _ in 0..n {
                        emit(&mut a, 0);
                    }
                }
                ".ALIGN" => {
                    let n = value(&mut a, &rest).map_err(err)? as u32;
                    while n > 0 && !a.pc.is_multiple_of(n) {
                        emit(&mut a, 0);
                    }
                }
                m => {
                    let m3: &'static str = ops.keys().map(|k| k.0).find(|n| *n == m).ok_or_else(|| err(format!("nieznany rozkaz {m}")))?;
                    let has = |md: Mode| ops.contains_key(&(m3, md));
                    let r = rest.replace(' ', "");
                    let ru = r.to_ascii_uppercase();
                    let (mode, expr): (Mode, &str) = if r.is_empty() {
                        (if has(Mode::Acc) { Mode::Acc } else { Mode::Imp }, "")
                    } else if ru == "A" && has(Mode::Acc) {
                        (Mode::Acc, "")
                    } else if let Some(e) = r.strip_prefix('#') {
                        (Mode::Imm, e)
                    } else if r.starts_with('(') && ru.ends_with(",X)") {
                        (Mode::Izx, &r[1..r.len() - 3])
                    } else if r.starts_with('(') && ru.ends_with("),Y") {
                        (Mode::Izy, &r[1..r.len() - 3])
                    } else if r.starts_with('(') && r.ends_with(')') {
                        (Mode::Ind, &r[1..r.len() - 1])
                    } else if ru.ends_with(",X") {
                        (Mode::Abx, &r[..r.len() - 2])
                    } else if ru.ends_with(",Y") {
                        (Mode::Aby, &r[..r.len() - 2])
                    } else if has(Mode::Rel) {
                        (Mode::Rel, r.as_str())
                    } else {
                        (Mode::Abs, r.as_str())
                    };
                    let v = if expr.is_empty() { None } else { eval(&a, expr).map_err(err)? };
                    if !expr.is_empty() && v.is_none() {
                        a.known_all = false;
                    }
                    let small = v.is_some_and(|v| (0..256).contains(&v));
                    let zp = |m: Mode| match m {
                        Mode::Abs => Mode::Zp,
                        Mode::Abx => Mode::Zpx,
                        Mode::Aby => Mode::Zpy,
                        o => o,
                    };
                    let mut mode = mode;
                    if (small && has(zp(mode))) || (!has(mode) && has(zp(mode))) {
                        mode = zp(mode);
                    }
                    let code = *ops.get(&(m3, mode)).ok_or_else(|| err(format!("{m3}: niedozwolony tryb adresowania")))?;
                    let v = v.unwrap_or(0);
                    emit(&mut a, code);
                    match mode {
                        Mode::Imp | Mode::Acc => {}
                        Mode::Rel => {
                            let off = v - (a.pc as i64 + 1);
                            if a.final_pass && !(-128..=127).contains(&off) {
                                return Err(err(format!("skok za daleko ({off})")));
                            }
                            emit(&mut a, off as u8);
                        }
                        Mode::Imm | Mode::Zp | Mode::Zpx | Mode::Zpy | Mode::Izx | Mode::Izy => {
                            if a.final_pass && !(-128..=255).contains(&v) {
                                return Err(err(format!("wartość {v} nie mieści się w bajcie")));
                            }
                            emit(&mut a, v as u8)
                        }
                        _ => {
                            emit(&mut a, v as u8);
                            emit(&mut a, (v >> 8) as u8);
                        }
                    }
                }
            }
        }
        if a.final_pass {
            return Ok(Image { mem, used, symbols: a.syms, segments });
        }
    }
    Err("asembler: wartości symboli się nie ustalają".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_and_labels() {
        let img = assemble(
            "        .org $A000
ZP = $80
start:  lda #<tab
        sta ZP
        lda tab,x
        lda (ZP),y
        jmp (vec)
@l:     dex
        bne @l
        asl
        stx ZP,y
        lda later
        rts
tab:    .byte 1, 'A', \"hi\", >tab
vec:    .word start, * ; koniec
later = $1234",
        )
        .unwrap();
        let b = img.range(0xA000, 0xA000 + 30);
        let tab = img.sym("tab");
        assert_eq!(&b[..4], &[0xA9, tab as u8, 0x85, 0x80]);
        assert_eq!(&b[4..7], &[0xBD, tab as u8, (tab >> 8) as u8]);
        assert_eq!(&b[7..9], &[0xB1, 0x80]);
        assert_eq!(b[9], 0x6C);
        assert_eq!(&b[12..15], &[0xCA, 0xD0, 0xFD]);
        assert_eq!(b[15], 0x0A);
        assert_eq!(&b[16..18], &[0x96, 0x80]);
        assert_eq!(&b[18..21], &[0xAD, 0x34, 0x12]);
        let t = (tab - 0xA000) as usize;
        assert_eq!(&b[t..t + 5], &[1, b'A', b'h', b'i', 0xA0]);
        assert!(assemble("lda nic").unwrap_err().contains("nieznany symbol NIC"));
        assert!(assemble(" .org 0\nx: beq y\n .ds 200\ny: rts").is_err());
    }
}
