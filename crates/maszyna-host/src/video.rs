//! Wyświetlanie obrazu karty graficznej Maszyny na PC: okno (minifb) i zrzuty PNG.

use maszyna_core::devices::video::{HEIGHT, PALETTE_RGB, WIDTH};
use maszyna_core::{Storage, System, Terminal};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

/// Szerokość ramki wokół obrazu (w punktach Maszyny).
pub const BORDER: usize = 16;
pub const FRAME_W: usize = WIDTH + 2 * BORDER;
pub const FRAME_H: usize = HEIGHT + 2 * BORDER;

/// Rysuje całą klatkę (z ramką) jako 0xRRGGBB, `FRAME_W × FRAME_H` punktów.
pub fn render_frame<T: Terminal, S: Storage>(sys: &System<T, S>, out: &mut Vec<u32>) {
    out.clear();
    out.resize(FRAME_W * FRAME_H, PALETTE_RGB[sys.video.border as usize]);
    let mut line = [0u8; WIDTH];
    for y in 0..HEIGHT {
        sys.render_line(y, &mut line);
        let row = &mut out[(y + BORDER) * FRAME_W + BORDER..][..WIDTH];
        for (px, &c) in row.iter_mut().zip(line.iter()) {
            *px = PALETTE_RGB[c as usize & 15];
        }
    }
}

/// Zapisuje klatkę do pliku PNG.
pub fn save_png(path: &Path, frame: &[u32], w: usize, h: usize) -> std::io::Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(std::io::Error::other)?;
    let data: Vec<u8> = frame.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect();
    wr.write_image_data(&data).map_err(std::io::Error::other)
}

/// Przekazuje klawisze naciśnięte w oknie do terminala Maszyny.
struct KeyForwarder {
    tx: Sender<u8>,
    quit: Arc<AtomicBool>,
    brk: Arc<AtomicBool>,
    ctrl: bool,
    /// Stan klawiszy dla rejestru $FF50.
    keys: Arc<AtomicU8>,
}

/// Bit rejestru stanu klawiszy ($FF50).
fn key_bit(k: minifb::Key) -> u8 {
    use minifb::Key::*;
    match k {
        Left => 1,
        Right => 2,
        Up => 4,
        Down => 8,
        Space => 16,
        _ => 0,
    }
}

impl minifb::InputCallback for KeyForwarder {
    fn add_char(&mut self, c: u32) {
        // zwykłe znaki ASCII; sterujące obsługuje set_key_state
        if (0x20..0x7F).contains(&c) && !self.ctrl {
            let _ = self.tx.send(c as u8);
        }
    }

    fn set_key_state(&mut self, key: minifb::Key, down: bool) {
        use minifb::Key;
        if matches!(key, Key::LeftCtrl | Key::RightCtrl) {
            self.ctrl = down;
            return;
        }
        let bit = key_bit(key);
        if bit != 0 {
            if down {
                self.keys.fetch_or(bit, Ordering::SeqCst);
            } else {
                self.keys.fetch_and(!bit, Ordering::SeqCst);
            }
        }
        if !down {
            return;
        }
        let seq: &[u8] = match key {
            Key::Enter | Key::NumPadEnter => b"\r",
            Key::Backspace => b"\x08",
            Key::Escape => b"\x1b",
            Key::Tab => b"\t",
            Key::Up => b"\x1b[A",
            Key::Down => b"\x1b[B",
            Key::Right => b"\x1b[C",
            Key::Left => b"\x1b[D",
            Key::B if self.ctrl => {
                self.brk.store(true, Ordering::SeqCst); // Ctrl+B: przerwanie programu (NMI)
                return;
            }
            Key::Pause => {
                self.brk.store(true, Ordering::SeqCst);
                return;
            }
            Key::RightBracket if self.ctrl => {
                self.quit.store(true, Ordering::SeqCst); // Ctrl+] jak w terminalu
                return;
            }
            k if self.ctrl => match ctrl_letter(k) {
                Some(c) => {
                    let _ = self.tx.send(c);
                    return;
                }
                None => return,
            },
            _ => return,
        };
        for &b in seq {
            let _ = self.tx.send(b);
        }
    }
}

/// Ctrl+litera -> kod sterujący (Ctrl+C = 3).
fn ctrl_letter(k: minifb::Key) -> Option<u8> {
    use minifb::Key::*;
    let letters = [A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z];
    letters.iter().position(|&l| l == k).map(|i| i as u8 + 1)
}

/// Czytelny opis błędu otwarcia okna, z podpowiedzią, co sprawdzić.
fn window_error(e: minifb::Error) -> String {
    let detail = match &e {
        minifb::Error::WindowCreate(d) => d.clone(),
        other => format!("{other:?}"),
    };
    let var = |n: &str| std::env::var(n).unwrap_or_else(|_| "(nie ustawiona)".into());
    let hint = if detail.contains("XOpenDisplay") {
        format!(
            "brak połączenia z serwerem X (DISPLAY={}, XDG_SESSION_TYPE={}).\n\
             Uruchom Maszynę z terminala otwartego w sesji graficznej; w sesji Wayland\n\
             okno działa przez XWayland (zwykle DISPLAY=:0).",
            var("DISPLAY"),
            var("XDG_SESSION_TYPE")
        )
    } else if detail.contains("XOpenIM") {
        format!(
            "nie działa metoda wprowadzania X (XMODIFIERS={}, LANG={}).\n\
             Sprawdź, czy działa IBus/fcitx, albo uruchom: XMODIFIERS=@im=none maszyna run ...",
            var("XMODIFIERS"),
            var("LANG")
        )
    } else if detail.contains("XCursor") {
        "brak biblioteki libXcursor; zainstaluj ją: sudo apt install libxcursor1".into()
    } else if detail.contains("Xlib") {
        "brak biblioteki libX11; zainstaluj ją: sudo apt install libx11-6".into()
    } else {
        String::new()
    };
    format!("nie można otworzyć okna: {detail}\n{hint}")
}

/// Okno z obrazem Maszyny.
pub struct VideoWindow {
    window: minifb::Window,
    keys: Arc<AtomicU8>,
    was_active: bool,
    frame: Vec<u32>,
    scaled: Vec<u32>,
    scale: usize,
}

impl VideoWindow {
    /// Otwiera okno. Klawisze trafiają do `keys`; Ctrl+] i zamknięcie okna ustawiają `quit`.
    pub fn open(scale: usize, keys: Sender<u8>, quit: Arc<AtomicBool>, brk: Arc<AtomicBool>) -> Result<Self, String> {
        let scale = scale.clamp(1, 8);
        let create = || {
            minifb::Window::new("Maszyna 6809", FRAME_W * scale, FRAME_H * scale, minifb::WindowOptions::default())
        };
        let mut window = match create() {
            // Metoda wprowadzania z XMODIFIERS (np. IBus, fcitx) nie odpowiada – Maszyna
            // jej nie potrzebuje, więc spróbuj ponownie z wbudowaną obsługą klawiatury Xlib.
            Err(minifb::Error::WindowCreate(d)) if d.contains("XOpenIM") => {
                std::env::set_var("XMODIFIERS", "@im=none");
                create()
            }
            other => other,
        }
        .map_err(window_error)?;
        let state = Arc::new(AtomicU8::new(0));
        window.set_input_callback(Box::new(KeyForwarder { tx: keys, quit, brk, ctrl: false, keys: state.clone() }));
        Ok(VideoWindow { window, keys: state, was_active: false, frame: Vec::new(), scaled: Vec::new(), scale })
    }

    pub fn is_open(&self) -> bool {
        self.window.is_open()
    }

    /// Stan klawiszy dla rejestru $FF50, na podstawie zdarzeń naciśnięcia i puszczenia.
    ///
    /// Nie zależy od tego, czy system zgłasza oknu fokus: niektóre środowiska
    /// (np. Wayland przez XWayland) nie wysyłają zdarzenia FocusIn i wtedy okno
    /// wydaje się nieaktywne, choć dostaje klawisze. Stan jest zerowany tylko przy
    /// utracie fokusu, który okno wcześniej miało: puszczenie klawisza w innym oknie
    /// nie dotrze do Maszyny, więc klawisz nie może „utknąć”.
    pub fn keys(&mut self) -> u8 {
        let active = self.window.is_active();
        if self.was_active && !active {
            self.keys.store(0, Ordering::SeqCst);
        }
        self.was_active = active;
        self.keys.load(Ordering::SeqCst)
    }

    /// Rysuje bieżący obraz i obsługuje zdarzenia okna.
    pub fn update<T: Terminal, S: Storage>(&mut self, sys: &System<T, S>) {
        render_frame(sys, &mut self.frame);
        let s = self.scale;
        let (w, h) = (FRAME_W * s, FRAME_H * s);
        self.scaled.resize(w * h, 0);
        for y in 0..h {
            let src = &self.frame[(y / s) * FRAME_W..][..FRAME_W];
            let dst = &mut self.scaled[y * w..][..w];
            for (x, px) in dst.iter_mut().enumerate() {
                *px = src[x / s];
            }
        }
        let _ = self.window.update_with_buffer(&self.scaled, w, h);
    }
}
