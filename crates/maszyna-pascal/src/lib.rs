//! # maszyna-pascal
//!
//! Kompilator Pascala dla Maszyny 6809 (dialekt wzorowany na Turbo Pascalu 3/7).
//! Program jest tłumaczony na asembler 6809, składany przez `maszyna-asm` i zapisywany
//! jako program `.COM` dla systemu PS/M (ładowany od `$1000`). Opis języka: docs/PASCAL.md.

mod compiler;
mod expr;
mod gen;
mod lexer;

use std::fmt;
use std::path::Path;

/// Błąd kompilacji (plik, linia, kolumna, komunikat).
#[derive(Debug, Clone)]
pub struct Error {
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub msg: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}: {}", self.file, self.line, self.col, self.msg)
    }
}

/// Wynik kompilacji.
pub struct Output {
    /// Wygenerowany asembler (razem z biblioteką uruchomieniową).
    pub asm: String,
    /// Program `.COM` (od `$1000`).
    pub com: Vec<u8>,
    /// Koniec zmiennych globalnych (początek sterty).
    pub heap_start: u16,
}

/// Biblioteka uruchomieniowa (asembler 6809).
pub const RUNTIME: &str = include_str!("../rt/rt.asm");

/// Część biblioteki dla plików (dołączana, gdy program ich używa).
pub const RUNTIME_FILES: &str = include_str!("../rt/files.asm");

/// Wczytywanie plików `{$I nazwa}`: zwraca (pełna nazwa, tekst) albo opis błędu.
pub type FileLoader<'a> = &'a mut dyn FnMut(&str) -> Result<(String, String), String>;

/// Kompiluje tekst programu; `{$I plik}` jest wczytywany przez `loader`.
pub fn compile(name: &str, src: &str, loader: FileLoader) -> Result<Output, Error> {
    let (toks, files) = lexer::Lexer::new(loader).run(name, src)?;
    let asm = compiler::Compiler::new(toks, files).program()?;
    let a = maszyna_asm::assemble(&asm).map_err(|errs| {
        let mut msg = String::from("błąd asemblacji wygenerowanego kodu (błąd kompilatora):");
        for e in errs.iter().take(5) {
            let line = asm.lines().nth(e.line.wrapping_sub(1)).unwrap_or("");
            msg.push_str(&format!("\n  {e}: {line}"));
        }
        Error { file: name.to_string(), line: 0, col: 0, msg }
    })?;
    let (lo, hi) = a.range().unwrap();
    let end = a.symbol("_GLEND").unwrap_or(hi);
    if end as u32 + 1024 > 0xC000 {
        return Err(Error {
            file: name.to_string(),
            line: 0,
            col: 0,
            msg: format!("program za duży: kod i zmienne kończą się na ${end:04X}, a pamięć programów na $C000 (potrzeba też miejsca na stos)"),
        });
    }
    Ok(Output { com: a.image(lo, hi, 0), asm, heap_start: end })
}

/// Kompiluje plik; `{$I nazwa}` szuka plików względem katalogu programu.
pub fn compile_file(path: &Path) -> Result<Output, Error> {
    let src = std::fs::read_to_string(path)
        .map_err(|e| Error { file: path.display().to_string(), line: 0, col: 0, msg: e.to_string() })?;
    let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let mut loader = |n: &str| -> Result<(String, String), String> {
        let p = dir.join(n);
        let p = if p.exists() || p.extension().is_some() { p } else { p.with_extension("pas") };
        std::fs::read_to_string(&p).map(|t| (p.display().to_string(), t)).map_err(|e| format!("{}: {e}", p.display()))
    };
    compile(&path.display().to_string(), &src, &mut loader)
}
