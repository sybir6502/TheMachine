//! Terminal Maszyny na konsoli hosta.

use maszyna_core::Terminal;
use std::collections::VecDeque;
use std::io::{IsTerminal, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;

/// Ctrl+] – zakończenie emulatora (jak w telnet).
pub const QUIT_KEY: u8 = 0x1D;
/// Ctrl+B – przerwanie programu (NMI); monitor pokazuje, gdzie program stanął.
pub const BREAK_KEY: u8 = 0x02;

/// Terminal na stdin/stdout. W trybie interaktywnym przełącza konsolę w tryb surowy.
pub struct ConsoleTerminal {
    rx: Receiver<u8>,
    tx: Sender<u8>,
    out: Vec<u8>,
    pub quit: Arc<AtomicBool>,
    /// Ustawiane przez Ctrl+B; pętla emulatora zgłasza wtedy NMI.
    pub brk: Arc<AtomicBool>,
    pub eof: bool,
    stdin_closed: Arc<AtomicBool>,
    raw: bool,
}

impl ConsoleTerminal {
    pub fn new() -> Self {
        let raw = std::io::stdin().is_terminal() && crossterm::terminal::enable_raw_mode().is_ok();
        let quit = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let stdin_closed = Arc::new(AtomicBool::new(false));
        let brk = Arc::new(AtomicBool::new(false));
        let (q, closed, tx_in, br) = (quit.clone(), stdin_closed.clone(), tx.clone(), brk.clone());
        std::thread::spawn(move || {
            let tx = tx_in;
            let mut stdin = std::io::stdin().lock();
            let mut b = [0u8; 1];
            while let Ok(1) = stdin.read(&mut b) {
                if raw && b[0] == QUIT_KEY {
                    q.store(true, Ordering::SeqCst);
                    break;
                }
                if b[0] == BREAK_KEY {
                    br.store(true, Ordering::SeqCst);
                    continue;
                }
                if tx.send(b[0]).is_err() {
                    break;
                }
            }
            closed.store(true, Ordering::SeqCst);
        });
        ConsoleTerminal { rx, tx, out: Vec::new(), quit, brk, eof: false, stdin_closed, raw }
    }

    /// Dodatkowe źródło znaków (np. klawiatura okna graficznego).
    pub fn key_sender(&self) -> Sender<u8> {
        self.tx.clone()
    }

    pub fn is_interactive(&self) -> bool {
        self.raw
    }

    /// Wypisuje zbuforowane znaki.
    pub fn flush(&mut self) -> bool {
        if self.out.is_empty() {
            return false;
        }
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(&self.out);
        let _ = o.flush();
        self.out.clear();
        true
    }
}

impl Default for ConsoleTerminal {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ConsoleTerminal {
    fn drop(&mut self) {
        self.flush();
        if self.raw {
            let _ = crossterm::terminal::disable_raw_mode();
        }
    }
}

impl Terminal for ConsoleTerminal {
    fn poll(&mut self) -> Option<u8> {
        match self.rx.try_recv() {
            Ok(b) => Some(b),
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => {
                if self.stdin_closed.load(Ordering::SeqCst) {
                    self.eof = true;
                }
                None
            }
        }
    }

    fn put(&mut self, byte: u8) {
        self.out.push(byte);
    }
}

/// Terminal sterowany skryptem – do testów i pracy wsadowej.
#[derive(Default)]
pub struct ScriptTerminal {
    pub input: VecDeque<u8>,
    pub output: Vec<u8>,
}

impl ScriptTerminal {
    pub fn new(input: &str) -> Self {
        ScriptTerminal { input: input.bytes().collect(), output: Vec::new() }
    }
    pub fn output_text(&self) -> String {
        String::from_utf8_lossy(&self.output).into_owned()
    }
}

impl Terminal for ScriptTerminal {
    fn poll(&mut self) -> Option<u8> {
        self.input.pop_front()
    }
    fn put(&mut self, byte: u8) {
        self.output.push(byte);
    }
}
