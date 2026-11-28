//! Wyświetlanie obrazu karty graficznej Maszyny na PC: okno (minifb) i zrzuty PNG.

use maszyna_core::devices::video::{HEIGHT, PALETTE_RGB, WIDTH};
use maszyna_core::{Storage, System, Terminal};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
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
    ctrl: bool,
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

/// Okno z obrazem Maszyny.
pub struct VideoWindow {
    window: minifb::Window,
    frame: Vec<u32>,
    scaled: Vec<u32>,
    scale: usize,
}

impl VideoWindow {
    /// Otwiera okno. Klawisze trafiają do `keys`; Ctrl+] i zamknięcie okna ustawiają `quit`.
    pub fn open(scale: usize, keys: Sender<u8>, quit: Arc<AtomicBool>) -> Result<Self, String> {
        let scale = scale.clamp(1, 8);
        let mut window = minifb::Window::new(
            "Maszyna 6809",
            FRAME_W * scale,
            FRAME_H * scale,
            minifb::WindowOptions::default(),
        )
        .map_err(|e| format!("nie można otworzyć okna: {e}"))?;
        window.set_input_callback(Box::new(KeyForwarder { tx: keys, quit, ctrl: false }));
        Ok(VideoWindow { window, frame: Vec::new(), scaled: Vec::new(), scale })
    }

    pub fn is_open(&self) -> bool {
        self.window.is_open()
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
