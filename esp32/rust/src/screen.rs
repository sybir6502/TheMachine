//! Ekran tekstowy 80×25 dla terminala Maszyny (na płytce nie ma osobnego terminala:
//! wyjście monitora, BASIC-a i PS/M trafia tutaj, a obraz VGA pokazuje ten ekran albo
//! grafikę Maszyny).
//!
//! Obsługuje znaki sterujące (CR, LF, BS, TAB, BEL, FF) i podstawowe sekwencje ANSI
//! (VT100), których używają programy Maszyny:
//!
//! | sekwencja | znaczenie |
//! |---|---|
//! | `ESC [ w ; k H`, `ESC [ w ; k f` | kursor w wiersz `w`, kolumnę `k` (od 1) |
//! | `ESC [ n A/B/C/D` | kursor w górę, w dół, w prawo, w lewo |
//! | `ESC [ n J` | czyszczenie ekranu: 0 od kursora, 1 do kursora, 2 cały |
//! | `ESC [ n K` | czyszczenie wiersza: 0 od kursora, 1 do kursora, 2 cały |
//! | `ESC [ ... m` | kolory: 0, 1 (jasny), 7 (negatyw), 22, 27, 30-37, 39, 40-47, 49, 90-97, 100-107 |
//! | `ESC [ s`, `ESC [ u`, `ESC 7`, `ESC 8` | zapamiętanie i przywrócenie kursora |
//! | `ESC [ ? 25 l/h` | ukrycie i pokazanie kursora |
//! | `ESC c` | reset ekranu |
//!
//! Kolory to numery palety Maszyny 0-15 ([`maszyna_core::devices::video::PALETTE_RGB`]).

use maszyna_core::devices::video::FONT;

pub const COLS: usize = 80;
pub const ROWS: usize = 25;
/// Wysokość ekranu w punktach (znaki 8×8).
pub const HEIGHT: usize = ROWS * 8;
pub const WIDTH: usize = COLS * 8;

/// Domyślny atrybut: jasnoszary na czarnym (b0-3 znak, b4-7 tło).
const DEFAULT_ATTR: u8 = 0x07;
/// Kolory ANSI (czarny, czerwony, zielony, żółty, niebieski, fioletowy, błękitny, biały)
/// jako numery palety Maszyny (paleta w stylu CGA).
const ANSI: [u8; 8] = [0, 4, 2, 6, 1, 5, 3, 7];
const MAX_PARAMS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Normal,
    Esc,
    Csi,
}

pub struct Screen {
    chars: [u8; COLS * ROWS],
    attrs: [u8; COLS * ROWS],
    x: usize,
    y: usize,
    attr: u8,
    bold: bool,
    reverse: bool,
    saved: (usize, usize),
    pub cursor_visible: bool,
    state: State,
    params: [u16; MAX_PARAMS],
    nparams: usize,
    private: bool,
    /// Licznik zmian (obraz trzeba przerysować).
    pub version: u32,
}

impl Default for Screen {
    fn default() -> Self {
        Self::new()
    }
}

impl Screen {
    pub const fn new() -> Screen {
        Screen {
            chars: [b' '; COLS * ROWS],
            attrs: [DEFAULT_ATTR; COLS * ROWS],
            x: 0,
            y: 0,
            attr: DEFAULT_ATTR,
            bold: false,
            reverse: false,
            saved: (0, 0),
            cursor_visible: true,
            state: State::Normal,
            params: [0; MAX_PARAMS],
            nparams: 0,
            private: false,
            version: 0,
        }
    }

    pub fn reset(&mut self) {
        let v = self.version;
        *self = Screen::new();
        self.version = v.wrapping_add(1);
    }

    /// Kursor (kolumna, wiersz).
    pub fn cursor(&self) -> (usize, usize) {
        (self.x.min(COLS - 1), self.y)
    }

    /// Znak i atrybut w komórce.
    pub fn cell(&self, x: usize, y: usize) -> (u8, u8) {
        (self.chars[y * COLS + x], self.attrs[y * COLS + x])
    }

    /// Tekst wiersza (bez spacji na końcu) – do testów.
    pub fn row_text(&self, y: usize, out: &mut [u8; COLS]) -> usize {
        out.copy_from_slice(&self.chars[y * COLS..(y + 1) * COLS]);
        out.iter().rposition(|&c| c != b' ').map_or(0, |p| p + 1)
    }

    pub fn write(&mut self, s: &[u8]) {
        for &b in s {
            self.put(b);
        }
    }

    /// Jeden bajt z terminala Maszyny.
    pub fn put(&mut self, b: u8) {
        self.version = self.version.wrapping_add(1);
        match self.state {
            State::Normal => self.normal(b),
            State::Esc => {
                self.state = State::Normal;
                match b {
                    b'[' => {
                        self.state = State::Csi;
                        self.params = [0; MAX_PARAMS];
                        self.nparams = 0;
                        self.private = false;
                    }
                    b'c' => self.reset(),
                    b'7' => self.saved = (self.x, self.y),
                    b'8' => (self.x, self.y) = self.saved,
                    b'D' => self.line_feed(),
                    b'E' => {
                        self.x = 0;
                        self.line_feed();
                    }
                    b'M' => {
                        if self.y == 0 {
                            self.scroll_down();
                        } else {
                            self.y -= 1;
                        }
                    }
                    _ => {}
                }
            }
            State::Csi => match b {
                b'0'..=b'9' => {
                    let i = self.nparams.min(MAX_PARAMS - 1);
                    self.params[i] = self.params[i].saturating_mul(10).saturating_add((b - b'0') as u16);
                }
                b';' => {
                    if self.nparams < MAX_PARAMS - 1 {
                        self.nparams += 1;
                    }
                }
                b'?' => self.private = true,
                0x40..=0x7E => {
                    self.nparams += 1;
                    self.state = State::Normal;
                    self.csi(b);
                }
                0x18 | 0x1A => self.state = State::Normal,
                _ => {}
            },
        }
    }

    fn normal(&mut self, b: u8) {
        match b {
            0x1B => self.state = State::Esc,
            b'\r' => self.x = 0,
            b'\n' | 0x0B => self.line_feed(),
            0x0C => self.clear(0, COLS * ROWS, true),
            0x08 => self.x = self.x.min(COLS - 1).saturating_sub(1),
            b'\t' => self.x = ((self.x / 8 + 1) * 8).min(COLS - 1),
            0x00..=0x1F | 0x7F => {}
            _ => {
                if self.x >= COLS {
                    self.x = 0;
                    self.line_feed();
                }
                let i = self.y * COLS + self.x;
                self.chars[i] = b;
                self.attrs[i] = self.cur_attr();
                self.x += 1;
            }
        }
    }

    fn cur_attr(&self) -> u8 {
        let mut fg = self.attr & 15;
        let bg = self.attr >> 4;
        if self.bold {
            fg |= 8;
        }
        if self.reverse {
            (fg << 4) | bg
        } else {
            (bg << 4) | fg
        }
    }

    fn param(&self, i: usize, default: u16) -> u16 {
        let v = if i < self.nparams { self.params[i] } else { 0 };
        if v == 0 {
            default
        } else {
            v
        }
    }

    fn csi(&mut self, cmd: u8) {
        let n = self.param(0, 1) as usize;
        match cmd {
            b'H' | b'f' => {
                self.y = (self.param(0, 1) as usize - 1).min(ROWS - 1);
                self.x = (self.param(1, 1) as usize - 1).min(COLS - 1);
            }
            b'A' => self.y = self.y.saturating_sub(n),
            b'B' => self.y = (self.y + n).min(ROWS - 1),
            b'C' => self.x = (self.x + n).min(COLS - 1),
            b'D' => self.x = self.x.min(COLS - 1).saturating_sub(n),
            b'G' => self.x = (n - 1).min(COLS - 1),
            b'd' => self.y = (n - 1).min(ROWS - 1),
            b'J' => {
                let cur = self.y * COLS + self.x.min(COLS - 1);
                match self.params[0] {
                    0 => self.clear(cur, COLS * ROWS, false),
                    1 => self.clear(0, cur + 1, false),
                    _ => self.clear(0, COLS * ROWS, false),
                }
            }
            b'K' => {
                let row = self.y * COLS;
                let cur = row + self.x.min(COLS - 1);
                match self.params[0] {
                    0 => self.clear(cur, row + COLS, false),
                    1 => self.clear(row, cur + 1, false),
                    _ => self.clear(row, row + COLS, false),
                }
            }
            b'm' => self.sgr(),
            b's' => self.saved = (self.x, self.y),
            b'u' => (self.x, self.y) = self.saved,
            b'h' | b'l' if self.private && self.params[0] == 25 => self.cursor_visible = cmd == b'h',
            _ => {}
        }
    }

    fn sgr(&mut self) {
        for i in 0..self.nparams.max(1) {
            let p = self.params[i];
            match p {
                0 => {
                    self.attr = DEFAULT_ATTR;
                    self.bold = false;
                    self.reverse = false;
                }
                1 => self.bold = true,
                22 => self.bold = false,
                7 => self.reverse = true,
                27 => self.reverse = false,
                30..=37 => self.attr = (self.attr & 0xF0) | ANSI[(p - 30) as usize],
                39 => self.attr = (self.attr & 0xF0) | (DEFAULT_ATTR & 15),
                40..=47 => self.attr = (self.attr & 0x0F) | (ANSI[(p - 40) as usize] << 4),
                49 => self.attr &= 0x0F,
                90..=97 => self.attr = (self.attr & 0xF0) | ANSI[(p - 90) as usize] | 8,
                100..=107 => self.attr = (self.attr & 0x0F) | ((ANSI[(p - 100) as usize] | 8) << 4),
                _ => {}
            }
        }
    }

    /// Czyści komórki `[from, to)` bieżącym tłem; `home` – kursor na początek.
    fn clear(&mut self, from: usize, to: usize, home: bool) {
        let a = self.cur_attr();
        self.chars[from..to].fill(b' ');
        self.attrs[from..to].fill(a);
        if home {
            self.x = 0;
            self.y = 0;
        }
    }

    fn line_feed(&mut self) {
        if self.y + 1 < ROWS {
            self.y += 1;
        } else {
            self.chars.copy_within(COLS.., 0);
            self.attrs.copy_within(COLS.., 0);
            let a = self.cur_attr();
            self.chars[(ROWS - 1) * COLS..].fill(b' ');
            self.attrs[(ROWS - 1) * COLS..].fill(a);
        }
    }

    fn scroll_down(&mut self) {
        self.chars.copy_within(..(ROWS - 1) * COLS, COLS);
        self.attrs.copy_within(..(ROWS - 1) * COLS, COLS);
        let a = self.cur_attr();
        self.chars[..COLS].fill(b' ');
        self.attrs[..COLS].fill(a);
    }

    /// Linia obrazu `y` (0-199) jako numery kolorów 0-15; `blink` – faza migania kursora.
    pub fn render_line(&self, y: usize, blink: bool, out: &mut [u8; WIDTH]) {
        let row = y / 8;
        let line = y % 8;
        let (cx, cy) = self.cursor();
        for col in 0..COLS {
            let (ch, at) = self.cell(col, row);
            let glyph = if ch < 128 { FONT[ch as usize][line] } else { 0x7E >> (line & 1) };
            let cursor = self.cursor_visible && blink && row == cy && col == cx && line >= 6;
            let (fg, bg) = (at & 15, at >> 4);
            let px = &mut out[col * 8..col * 8 + 8];
            for (k, p) in px.iter_mut().enumerate() {
                let on = glyph & (1 << k) != 0;
                *p = if on != cursor { fg } else { bg };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &Screen, y: usize) -> std::string::String {
        let mut b = [0u8; COLS];
        let n = s.row_text(y, &mut b);
        std::string::String::from_utf8_lossy(&b[..n]).into_owned()
    }

    #[test]
    fn print_and_scroll() {
        let mut s = Screen::new();
        s.write(b"AB\r\nCD\x08E");
        assert_eq!(text(&s, 0), "AB");
        assert_eq!(text(&s, 1), "CE");
        for i in 0..30u8 {
            s.write(&[b'0' + i % 10, b'\r', b'\n']);
        }
        assert_eq!(text(&s, 23), "9");
        assert_eq!(s.cursor(), (0, 24));
    }

    #[test]
    fn ansi() {
        let mut s = Screen::new();
        s.write(b"hello\x1b[2J\x1b[H");
        assert_eq!(text(&s, 0), "");
        assert_eq!(s.cursor(), (0, 0));
        s.write(b"\x1b[3;5Hx\x1b[1;31my\x1b[0m");
        assert_eq!(s.cell(4, 2), (b'x', 0x07));
        assert_eq!(s.cell(5, 2), (b'y', 0x0C));
        s.write(b"\x1b[3;1H\x1b[K");
        assert_eq!(text(&s, 2), "");
        s.write(b"\x1b[7mR\x1b[27m");
        assert_eq!(s.cell(0, 2).1, 0x70);
        s.write(b"\x1b[?25l");
        assert!(!s.cursor_visible);
    }

    #[test]
    fn wrap_at_80() {
        let mut s = Screen::new();
        for _ in 0..81 {
            s.put(b'*');
        }
        assert_eq!(text(&s, 0).len(), 80);
        assert_eq!(text(&s, 1), "*");
    }
}
