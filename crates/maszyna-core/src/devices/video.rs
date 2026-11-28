//! Karta graficzna Maszyny.
//!
//! Obraz to jedna strona RAM (16 KB) wskazana rejestrem PAGE; program rysuje,
//! zapisując do niej bajty (np. po włączeniu tej strony w okno MMU).
//! Platforma tylko wyświetla: [`System::render_line`](crate::System::render_line)
//! daje jedną linię obrazu jako numery kolorów 0-15, a [`PALETTE_RGB`] zamienia
//! je na RGB. Ten sam kod służy oknu na PC i (w przyszłości) wyjściu HDMI na Pico.
//!
//! Obszar obrazu ma zawsze 320×200 punktów, otoczony ramką w kolorze BORDER.
//!
//! ## Tryby
//!
//! | tryb | opis | układ strony |
//! |---|---|---|
//! | 0 | wyłączony (sama ramka) | – |
//! | 1 | tekst 40×25, 16 kolorów | `$0000` znaki (40 na wiersz), `$0400` atrybuty: b0-3 kolor znaku, b4-7 tło; znak ≥128 = negatyw |
//! | 2 | grafika 320×200, 4 kolory | 80 B na linię, 2 bity na punkt (b7-6 = punkt lewy), kolory przez PAL0-3 |
//! | 3 | grafika 160×200, 16 kolorów | 80 B na linię, 4 bity na punkt (b7-4 = punkt lewy), punkty podwojone w poziomie |
//!
//! ## Rejestry (względem $FF40)
//!
//! | off | R/W | znaczenie |
//! |---|---|---|
//! | 0 | R/W | tryb 0-3 |
//! | 1 | R/W | strona RAM z obrazem (po resecie 4) |
//! | 2 | R/W | kolor ramki 0-15 |
//! | 3 | R/W | b0 = przerwanie IRQ na początku każdej klatki |
//! | 4 | R   | b7 = nowa klatka (odczyt kasuje) |
//! | 5 | R   | licznik klatek (50 na sekundę) |
//! | 6-9 | R/W | PAL0-PAL3: kolory 0-15 dla trybu 2 |
//! | A | R/W | kursor tekstowy: kolumna |
//! | B | R/W | kursor tekstowy: wiersz |
//! | C | R/W | b0 = kursor widoczny (miga) |

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 200;
pub const FRAME_HZ: u32 = 50;
pub const TEXT_COLS: usize = 40;
pub const TEXT_ROWS: usize = 25;
pub const ATTR_OFFSET: usize = 0x400;
pub const DEFAULT_PAGE: u8 = 4;

pub const MODE_OFF: u8 = 0;
pub const MODE_TEXT: u8 = 1;
pub const MODE_GFX4: u8 = 2;
pub const MODE_GFX16: u8 = 3;

/// 16 kolorów (0xRRGGBB): czarny, granatowy, zielony, morski, czerwony, fioletowy,
/// brązowy, jasnoszary, ciemnoszary, niebieski, jasnozielony, błękitny,
/// jasnoczerwony, różowy, żółty, biały.
pub const PALETTE_RGB: [u32; 16] = [
    0x000000, 0x0000AA, 0x00AA00, 0x00AAAA, 0xAA0000, 0xAA00AA, 0xAA5500, 0xAAAAAA,
    0x555555, 0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF,
];

/// Czcionka 8×8 dla znaków 0-127 (bit 0 = lewy punkt), z biblioteki `font8x8`.
pub static FONT: [[u8; 8]; 128] = font8x8::legacy::BASIC_LEGACY;

pub struct Video {
    pub mode: u8,
    pub page: u8,
    pub border: u8,
    pub palette: [u8; 4],
    pub cursor_x: u8,
    pub cursor_y: u8,
    pub cursor_on: bool,
    pub frames: u8,
    irq_enabled: bool,
    frame_flag: bool,
    period: u32,
    acc: u32,
}

impl Video {
    pub fn new(clock_hz: u32) -> Self {
        let mut v = Video {
            mode: MODE_OFF,
            page: DEFAULT_PAGE,
            border: 0,
            palette: [0; 4],
            cursor_x: 0,
            cursor_y: 0,
            cursor_on: false,
            frames: 0,
            irq_enabled: false,
            frame_flag: false,
            period: (clock_hz / FRAME_HZ).max(1),
            acc: 0,
        };
        v.reset();
        v
    }

    pub fn reset(&mut self) {
        self.mode = MODE_OFF;
        self.page = DEFAULT_PAGE;
        self.border = 0;
        self.palette = [0, 11, 13, 15];
        self.cursor_on = false;
        self.irq_enabled = false;
        self.frame_flag = false;
    }

    pub fn tick(&mut self, cycles: u32) {
        self.acc += cycles;
        while self.acc >= self.period {
            self.acc -= self.period;
            self.frame_flag = true;
            self.frames = self.frames.wrapping_add(1);
        }
    }

    pub fn irq(&self) -> bool {
        self.irq_enabled && self.frame_flag
    }

    pub fn read(&mut self, reg: u8) -> u8 {
        match reg {
            0 => self.mode,
            1 => self.page,
            2 => self.border,
            3 => self.irq_enabled as u8,
            4 => {
                let v = (self.frame_flag as u8) << 7;
                self.frame_flag = false;
                v
            }
            5 => self.frames,
            6..=9 => self.palette[(reg - 6) as usize],
            0xA => self.cursor_x,
            0xB => self.cursor_y,
            0xC => self.cursor_on as u8,
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, reg: u8, val: u8) {
        match reg {
            0 => self.mode = val & 3,
            1 => self.page = val,
            2 => self.border = val & 15,
            3 => self.irq_enabled = val & 1 != 0,
            6..=9 => self.palette[(reg - 6) as usize] = val & 15,
            0xA => self.cursor_x = val,
            0xB => self.cursor_y = val,
            0xC => self.cursor_on = val & 1 != 0,
            _ => {}
        }
    }

    /// Rysuje linię `y` (0-199) obrazu na podstawie strony `mem` (16 KB).
    /// Wynik: numery kolorów 0-15 dla 320 punktów.
    pub fn render_line(&self, mem: &[u8], y: usize, out: &mut [u8; WIDTH]) {
        match self.mode {
            MODE_TEXT => self.text_line(mem, y, out),
            MODE_GFX4 => {
                let row = &mem[y * 80..y * 80 + 80];
                for (x, px) in out.iter_mut().enumerate() {
                    let b = row[x >> 2];
                    let c = (b >> (6 - 2 * (x & 3))) & 3;
                    *px = self.palette[c as usize];
                }
            }
            MODE_GFX16 => {
                let row = &mem[y * 80..y * 80 + 80];
                for (x, px) in out.iter_mut().enumerate() {
                    let p = x >> 1; // 160 punktów, każdy podwojony
                    let b = row[p >> 1];
                    *px = if p & 1 == 0 { b >> 4 } else { b & 15 };
                }
            }
            _ => out.fill(self.border),
        }
    }

    fn text_line(&self, mem: &[u8], y: usize, out: &mut [u8; WIDTH]) {
        let row = y / 8;
        let line = y % 8;
        // kursor miga ok. 3 razy na sekundę, rysowany w dwóch dolnych liniach znaku
        let cursor_visible = self.cursor_on && self.frames & 16 != 0 && line >= 6;
        for col in 0..TEXT_COLS {
            let i = row * TEXT_COLS + col;
            let ch = mem[i];
            let attr = mem[ATTR_OFFSET + i];
            let (mut fg, mut bg) = (attr & 15, attr >> 4);
            if ch & 0x80 != 0 {
                core::mem::swap(&mut fg, &mut bg);
            }
            let mut bits = FONT[(ch & 0x7F) as usize][line];
            if cursor_visible && col == self.cursor_x as usize && row == self.cursor_y as usize {
                bits = 0xFF;
            }
            for (bit, px) in out[col * 8..col * 8 + 8].iter_mut().enumerate() {
                *px = if bits >> bit & 1 != 0 { fg } else { bg };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(mode: u8) -> Video {
        let mut v = Video::new(2_000_000);
        v.mode = mode;
        v
    }

    #[test]
    fn gfx4_uses_palette() {
        let v = video(MODE_GFX4);
        let mut mem = [0u8; 16384];
        mem[0] = 0b11_10_01_00; // punkty 0-3: kolory 3, 2, 1, 0
        mem[80] = 0b01_000000; // linia 1, punkt 0: kolor 1
        let mut line = [0u8; WIDTH];
        v.render_line(&mem, 0, &mut line);
        assert_eq!(&line[..4], &[15, 13, 11, 0]); // PAL po resecie: 0, 11, 13, 15
        v.render_line(&mem, 1, &mut line);
        assert_eq!(line[0], 11);
    }

    #[test]
    fn gfx16_doubles_pixels() {
        let v = video(MODE_GFX16);
        let mut mem = [0u8; 16384];
        mem[199 * 80 + 79] = 0x5A; // ostatnie dwa punkty ostatniej linii
        let mut line = [0u8; WIDTH];
        v.render_line(&mem, 199, &mut line);
        assert_eq!(&line[316..], &[5, 5, 10, 10]);
    }

    #[test]
    fn text_glyph_colors_and_inverse() {
        let v = video(MODE_TEXT);
        let mut mem = [0u8; 16384];
        mem[0] = b'A';
        mem[ATTR_OFFSET] = 0x1E; // żółty na granatowym
        mem[1] = b'A' | 0x80; // negatyw
        mem[ATTR_OFFSET + 1] = 0x1E;
        let mut line = [0u8; WIDTH];
        v.render_line(&mem, 0, &mut line); // górna linia 'A': ..##....
        assert_eq!(&line[..8], &[1, 1, 14, 14, 1, 1, 1, 1]);
        assert_eq!(&line[8..16], &[14, 14, 1, 1, 14, 14, 14, 14]);
    }
}
