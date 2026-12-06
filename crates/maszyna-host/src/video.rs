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
/// Klatka obrazu karty NES (256×240 z ramką).
pub const NES_FRAME_W: usize = 256 + 2 * BORDER;
pub const NES_FRAME_H: usize = 240 + 2 * BORDER;

/// Klatka obrazu karty Atari (192×240 – punkt Atari to dwa półtakty koloru – z ramką).
pub const ATARI_FRAME_W: usize = maszyna_core::devices::atari::WIDTH / 2 + 2 * BORDER;
pub const ATARI_FRAME_H: usize = maszyna_core::devices::atari::HEIGHT + 2 * BORDER;

/// Czy okno pokazuje obraz karty Atari?
pub fn atari_display<T: Terminal, S: Storage>(sys: &System<T, S>) -> bool {
    sys.atari.enabled && sys.atari.display
}

/// Czy okno pokazuje obraz karty NES?
pub fn nes_display<T: Terminal, S: Storage>(sys: &System<T, S>) -> bool {
    sys.nes.enabled && sys.nes.display
}

/// Wymiary klatki dla bieżącego trybu.
pub fn frame_dims<T: Terminal, S: Storage>(sys: &System<T, S>) -> (usize, usize) {
    if nes_display(sys) {
        (NES_FRAME_W, NES_FRAME_H)
    } else if atari_display(sys) {
        (ATARI_FRAME_W, ATARI_FRAME_H)
    } else {
        (FRAME_W, FRAME_H)
    }
}

/// Rysuje obraz NES (256×240, ostatnia ukończona klatka) w ramce.
pub fn render_nes(ppu: &maszyna_core::devices::nes::ppu::Ppu, out: &mut Vec<u32>, w: usize, x0: usize, y0: usize) {
    use maszyna_core::devices::nes::palette::rgb;
    for y in 0..240 {
        let e = ppu.last_emphasis[y];
        let row = &mut out[(y + y0) * w + x0..][..256];
        for (x, px) in row.iter_mut().enumerate() {
            *px = rgb(ppu.last_frame[y * 256 + x], e);
        }
    }
}

/// Rysuje obraz Atari (ostatnia ukończona klatka, co drugi półtakt) w ramce.
pub fn render_atari(frame: &[u8], out: &mut [u32], w: usize, x0: usize, y0: usize) {
    use maszyna_core::devices::atari::{palette::rgb, HEIGHT, WIDTH};
    for y in 0..HEIGHT {
        let row = &mut out[(y + y0) * w + x0..][..WIDTH / 2];
        for (x, px) in row.iter_mut().enumerate() {
            *px = rgb(frame[y * WIDTH + 2 * x]);
        }
    }
}

/// Rysuje całą klatkę (z ramką) jako 0xRRGGBB; zwraca jej wymiary
/// (`FRAME_W × FRAME_H`, przy obrazie karty NES `NES_FRAME_W × NES_FRAME_H`,
/// przy obrazie karty Atari `ATARI_FRAME_W × ATARI_FRAME_H`).
pub fn render_frame<T: Terminal, S: Storage>(sys: &System<T, S>, out: &mut Vec<u32>) -> (usize, usize) {
    if nes_display(sys) {
        out.clear();
        out.resize(NES_FRAME_W * NES_FRAME_H, 0);
        render_nes(&sys.nes.ppu, out, NES_FRAME_W, BORDER, BORDER);
        return (NES_FRAME_W, NES_FRAME_H);
    }
    if atari_display(sys) {
        out.clear();
        out.resize(ATARI_FRAME_W * ATARI_FRAME_H, 0);
        render_atari(&sys.atari.frame, out, ATARI_FRAME_W, BORDER, BORDER);
        return (ATARI_FRAME_W, ATARI_FRAME_H);
    }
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
    (FRAME_W, FRAME_H)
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
    /// Stan pada NES (karta NES; karta Atari: joystick).
    pad: Arc<AtomicU8>,
}

/// Bit pada NES: X = A, Z = B, Shift/Tab = Select, Enter = Start, strzałki.
pub fn pad_bit(k: minifb::Key) -> u8 {
    use minifb::Key::*;
    match k {
        X => 0x01,
        Z => 0x02,
        LeftShift | RightShift | Tab => 0x04,
        Enter | NumPadEnter => 0x08,
        Up => 0x10,
        Down => 0x20,
        Left => 0x40,
        Right => 0x80,
        _ => 0,
    }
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
        let pb = pad_bit(key);
        if pb != 0 {
            if down {
                self.pad.fetch_or(pb, Ordering::SeqCst);
            } else {
                self.pad.fetch_and(!pb, Ordering::SeqCst);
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
    pad: Arc<AtomicU8>,
    tx: Sender<u8>,
    quit: Arc<AtomicBool>,
    brk: Arc<AtomicBool>,
    dims: (usize, usize),
    was_active: bool,
    frame: Vec<u32>,
    scaled: Vec<u32>,
    scale: usize,
}

/// Okno minifb z przekazywaniem klawiszy.
#[allow(clippy::too_many_arguments)]
pub fn make_window(
    title: &str,
    w: usize,
    h: usize,
    tx: Sender<u8>,
    quit: Arc<AtomicBool>,
    brk: Arc<AtomicBool>,
    keys: Arc<AtomicU8>,
    pad: Arc<AtomicU8>,
) -> Result<minifb::Window, String> {
    let create = || minifb::Window::new(title, w, h, minifb::WindowOptions::default());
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
    window.set_input_callback(Box::new(KeyForwarder { tx, quit, brk, ctrl: false, keys, pad }));
    Ok(window)
}

impl VideoWindow {
    /// Otwiera okno. Klawisze trafiają do `keys`; Ctrl+] i zamknięcie okna ustawiają `quit`.
    pub fn open(scale: usize, keys: Sender<u8>, quit: Arc<AtomicBool>, brk: Arc<AtomicBool>) -> Result<Self, String> {
        let scale = scale.clamp(1, 8);
        let state = Arc::new(AtomicU8::new(0));
        let pad = Arc::new(AtomicU8::new(0));
        let window = make_window("Maszyna 6809", FRAME_W * scale, FRAME_H * scale, keys.clone(), quit.clone(), brk.clone(), state.clone(), pad.clone())?;
        Ok(VideoWindow {
            window,
            keys: state,
            pad,
            tx: keys,
            quit,
            brk,
            dims: (FRAME_W, FRAME_H),
            was_active: false,
            frame: Vec::new(),
            scaled: Vec::new(),
            scale,
        })
    }

    /// Stan pada NES z klawiatury okna.
    pub fn pad(&self) -> u8 {
        self.pad.load(Ordering::SeqCst)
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
            self.pad.store(0, Ordering::SeqCst);
        }
        self.was_active = active;
        self.keys.load(Ordering::SeqCst)
    }

    /// Rysuje bieżący obraz i obsługuje zdarzenia okna.
    pub fn update<T: Terminal, S: Storage>(&mut self, sys: &System<T, S>) {
        let (fw, fh) = render_frame(sys, &mut self.frame);
        let s = self.scale;
        if (fw, fh) != self.dims {
            // inny tryb (obraz NES) – nowe okno o właściwych wymiarach
            // puszczenia klawiszy trafiłyby do starego okna – zaczynamy bez wciśniętych
            self.keys.store(0, Ordering::SeqCst);
            self.pad.store(0, Ordering::SeqCst);
            self.dims = (fw, fh); // także przy błędzie: bez ponawiania co klatkę
            if let Ok(w) = make_window("Maszyna 6809", fw * s, fh * s, self.tx.clone(), self.quit.clone(), self.brk.clone(), self.keys.clone(), self.pad.clone()) {
                self.window = w;
            }
        }
        let (w, h) = (fw * s, fh * s);
        self.scaled.resize(w * h, 0);
        for y in 0..h {
            let src = &self.frame[(y / s) * fw..][..fw];
            let dst = &mut self.scaled[y * w..][..w];
            for (x, px) in dst.iter_mut().enumerate() {
                *px = src[x / s];
            }
        }
        let _ = self.window.update_with_buffer(&self.scaled, w, h);
    }
}
