//! Analizator leksykalny: tekst źródłowy → ciąg symboli z położeniem.

use crate::Error;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    /// Identyfikator lub słowo kluczowe (wielkimi literami).
    Ident(String),
    Int(i32),
    /// Napis w apostrofach (z `#kod`); jeden znak to stała znakowa.
    Str(Vec<u8>),
    /// Symbol: `:= .. <= >= <> ( ) [ ] , ; : . = < > + - * / ^ @`
    Sym(&'static str),
    Eof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pos {
    pub file: u16,
    pub line: u32,
    pub col: u32,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub pos: Pos,
    /// Stan `{$I+}` / `{$I-}` w tym miejscu (sprawdzanie błędów plików).
    pub iochk: bool,
}

pub const KEYWORDS: &[&str] = &[
    "AND", "ARRAY", "BEGIN", "CASE", "CONST", "DIV", "DO", "DOWNTO", "ELSE", "END", "FILE", "FOR", "FUNCTION", "GOTO",
    "IF", "IN", "LABEL", "MOD", "NIL", "NOT", "OF", "OR", "PACKED", "PROCEDURE", "PROGRAM", "RECORD", "REPEAT", "SET",
    "SHL", "SHR", "STRING", "THEN", "TO", "TYPE", "UNTIL", "USES", "VAR", "WHILE", "WITH", "XOR",
];

const SYMS: &[&str] = &[":=", "..", "<=", ">=", "<>", "(", ")", "[", "]", ",", ";", ":", ".", "=", "<", ">", "+", "-", "*", "/", "^", "@"];

/// Wczytuje plik dołączany dyrektywą `{$I nazwa}`; zwraca (nazwa do komunikatów, treść).
pub type Loader<'a> = &'a mut dyn FnMut(&str) -> Result<(String, String), String>;

pub struct Lexer<'a> {
    pub files: Vec<String>,
    loader: Loader<'a>,
    out: Vec<Token>,
    depth: u32,
    iochk: bool,
}

impl<'a> Lexer<'a> {
    pub fn new(loader: Loader<'a>) -> Self {
        Lexer { files: vec![], loader, out: vec![], depth: 0, iochk: true }
    }

    pub fn run(mut self, name: &str, src: &str) -> Result<(Vec<Token>, Vec<String>), Error> {
        self.file(name, src)?;
        let pos = self.out.last().map(|t| t.pos).unwrap_or_default();
        self.out.push(Token { tok: Tok::Eof, pos, iochk: self.iochk });
        Ok((self.out, self.files))
    }

    fn file(&mut self, name: &str, src: &str) -> Result<(), Error> {
        let fi = self.files.len() as u16;
        self.files.push(name.to_string());
        let b = src.as_bytes();
        let (mut i, mut line, mut ls) = (0usize, 1u32, 0usize);
        let err = |line: u32, col: usize, msg: String| Error { file: name.to_string(), line, col: col as u32, msg };
        while i < b.len() {
            let c = b[i];
            let pos = Pos { file: fi, line, col: (i - ls + 1) as u32 };
            if c == b'\n' {
                i += 1;
                line += 1;
                ls = i;
                continue;
            }
            if c.is_ascii_whitespace() {
                i += 1;
                continue;
            }
            // komentarze i dyrektywy
            if c == b'{' || (c == b'(' && b.get(i + 1) == Some(&b'*')) {
                let star = c == b'(';
                let start = i + if star { 2 } else { 1 };
                let mut j = start;
                let end;
                loop {
                    if j >= b.len() {
                        return Err(err(pos.line, pos.col as usize, "niezakończony komentarz".into()));
                    }
                    if !star && b[j] == b'}' {
                        end = j;
                        j += 1;
                        break;
                    }
                    if star && b[j] == b'*' && b.get(j + 1) == Some(&b')') {
                        end = j;
                        j += 2;
                        break;
                    }
                    if b[j] == b'\n' {
                        line += 1;
                        ls = j + 1;
                    }
                    j += 1;
                }
                let body = &src[start..end];
                if let Some(d) = body.strip_prefix('$') {
                    self.directive(d, name, pos)?;
                }
                i = j;
                continue;
            }
            if c == b'/' && b.get(i + 1) == Some(&b'/') {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            if c.is_ascii_alphabetic() || c == b'_' {
                let s = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                self.push(Tok::Ident(src[s..i].to_ascii_uppercase()), pos);
                continue;
            }
            if c.is_ascii_digit() || (c == b'$' && b.get(i + 1).is_some_and(|d| d.is_ascii_hexdigit())) {
                let (v, n) = number(&b[i..]).map_err(|m| err(pos.line, pos.col as usize, m))?;
                i += n;
                if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(|d| d.is_ascii_digit()) || matches!(b.get(i), Some(b'e' | b'E')) && c != b'$' {
                    return Err(err(pos.line, pos.col as usize, "liczby rzeczywiste (real) nie są jeszcze obsługiwane".into()));
                }
                self.push(Tok::Int(v), pos);
                continue;
            }
            if c == b'\'' || c == b'#' {
                let mut s = vec![];
                loop {
                    match b.get(i) {
                        Some(b'\'') => {
                            i += 1;
                            loop {
                                match b.get(i) {
                                    None | Some(b'\n') => return Err(err(pos.line, pos.col as usize, "niezakończony napis".into())),
                                    Some(b'\'') if b.get(i + 1) == Some(&b'\'') => {
                                        s.push(b'\'');
                                        i += 2;
                                    }
                                    Some(b'\'') => {
                                        i += 1;
                                        break;
                                    }
                                    Some(&ch) => {
                                        s.push(ch);
                                        i += 1;
                                    }
                                }
                            }
                        }
                        Some(b'#') => {
                            i += 1;
                            let (v, n) = number(&b[i..]).map_err(|m| err(pos.line, pos.col as usize, m))?;
                            if !(0..=255).contains(&v) {
                                return Err(err(pos.line, pos.col as usize, "kod znaku poza zakresem 0-255".into()));
                            }
                            s.push(v as u8);
                            i += n;
                        }
                        _ => break,
                    }
                }
                if s.len() > 255 {
                    return Err(err(pos.line, pos.col as usize, "napis dłuższy niż 255 znaków".into()));
                }
                self.push(Tok::Str(s), pos);
                continue;
            }
            if let Some(sym) = SYMS.iter().find(|s| b[i..].starts_with(s.as_bytes())) {
                // "1..5" – liczba już wczytana; "(." i ".)" nie są obsługiwane
                i += sym.len();
                self.push(Tok::Sym(sym), pos);
                continue;
            }
            return Err(err(pos.line, pos.col as usize, format!("niedozwolony znak '{}'", c as char)));
        }
        Ok(())
    }

    fn push(&mut self, tok: Tok, pos: Pos) {
        self.out.push(Token { tok, pos, iochk: self.iochk });
    }

    fn directive(&mut self, d: &str, name: &str, pos: Pos) -> Result<(), Error> {
        let mut it = d.splitn(2, |c: char| c.is_whitespace());
        let cmd = it.next().unwrap_or("").to_ascii_uppercase();
        // przełączniki: {$I-}, {$I+,R-}...
        for sw in cmd.split(',') {
            match sw {
                "I+" => self.iochk = true,
                "I-" => self.iochk = false,
                _ => {}
            }
        }
        if cmd == "I" {
            let arg = it.next().unwrap_or("").trim();
            if arg.is_empty() {
                return Err(Error { file: name.into(), line: pos.line, col: pos.col, msg: "{$I plik}: brak nazwy pliku".into() });
            }
            if self.depth >= 8 {
                return Err(Error { file: name.into(), line: pos.line, col: pos.col, msg: "zbyt głębokie zagnieżdżenie {$I}".into() });
            }
            let (fname, text) =
                (self.loader)(arg).map_err(|m| Error { file: name.into(), line: pos.line, col: pos.col, msg: m })?;
            self.depth += 1;
            self.file(&fname, &text)?;
            self.depth -= 1;
        }
        // inne dyrektywy ({$R+} itp.) są na razie pomijane
        Ok(())
    }
}

/// Liczba dziesiętna albo `$` szesnastkowa; zwraca (wartość, długość).
fn number(b: &[u8]) -> Result<(i32, usize), String> {
    let (radix, start) = if b.first() == Some(&b'$') { (16, 1) } else { (10, 0) };
    let mut i = start;
    let mut v: i64 = 0;
    while i < b.len() && (b[i] as char).is_digit(radix) {
        v = v * radix as i64 + (b[i] as char).to_digit(radix).unwrap() as i64;
        if v > 65535 {
            return Err("liczba za duża (najwyżej 32767 albo $FFFF)".into());
        }
        i += 1;
    }
    if i == start {
        return Err("oczekiwano liczby".into());
    }
    if radix == 10 && v > 32768 {
        return Err("liczba za duża (integer: -32768..32767)".into());
    }
    if radix == 10 && v == 32768 {
        return Ok((32768, i)); // tylko jako -32768 (sprawdza analizator wyrażeń)
    }
    // $8000..$FFFF to liczby ujemne (jak w Turbo Pascalu)
    Ok((if v > 32767 { (v - 65536) as i32 } else { v as i32 }, i))
}
