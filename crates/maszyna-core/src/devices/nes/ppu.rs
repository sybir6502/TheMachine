//! Układ graficzny zgodny z PPU 2C02 (NES, NTSC).
//!
//! Emulacja punkt po punkcie (341 punktów × 262 linie na klatkę): rejestry
//! `$2000-$2007`, przewijanie według modelu „loopy” (rejestry v, t, x, w),
//! potok pobierania kafelków tła, wybór do 8 duszków na linię, trafienie
//! duszka 0, przepełnienie duszków, maskowanie lewych 8 punktów, odbicia
//! (mirroring) tablic nazw i palety. Obraz 256×240 zapisywany jest jako numery
//! kolorów NES (0-63); bity podkreślenia kolorów (PPUMASK b5-7) są pamiętane
//! osobno dla każdej linii.
//!
//! Ten sam kod napędza wbudowaną w Maszynę kartę NES i wzorcowy emulator NES
//! (`maszyna-nes`), więc oba widzą dokładnie te same piksele.

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 240;
pub const DOTS: u16 = 341;
pub const LINES: u16 = 262;
/// Linia i punkt, w których zaczyna się wygaszanie pionowe (VBlank) i NMI.
pub const VBLANK_LINE: u16 = 241;
pub const PRE_LINE: u16 = 261;

/// Odbicia tablic nazw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirroring {
    Horizontal,
    Vertical,
    Single0,
    Single1,
    FourScreen,
}

impl Mirroring {
    fn table(self, n: usize) -> usize {
        match self {
            Mirroring::Horizontal => [0, 0, 1, 1][n],
            Mirroring::Vertical => [0, 1, 0, 1][n],
            Mirroring::Single0 => 0,
            Mirroring::Single1 => 1,
            Mirroring::FourScreen => n,
        }
    }
}

pub struct Ppu {
    /// Wzory kafelków (CHR, 8 KB).
    pub chr: [u8; 0x2000],
    /// CHR jako RAM (zapis przez $2007 dozwolony).
    pub chr_writable: bool,
    /// Pamięć tablic nazw (4 × 1 KB; zwykle używane są 2 KB).
    pub vram: [u8; 0x1000],
    pub palette: [u8; 32],
    pub oam: [u8; 256],
    pub mirroring: Mirroring,

    pub ctrl: u8,
    pub mask: u8,
    vblank: bool,
    sprite0_hit: bool,
    overflow: bool,
    /// Rejestr stanu zmienił się od ostatniego odczytu $2002.
    pub status_dirty: bool,
    /// Ostatni odczyt $2002 zwrócił ustawioną flagę VBlank (i ją skasował).
    pub last_read_vblank: bool,
    pub oam_addr: u8,
    pub v: u16,
    pub t: u16,
    pub x: u8,
    pub w: bool,
    read_buf: u8,
    latch: u8,

    pub scanline: u16,
    pub dot: u16,
    pub frame: u64,
    odd: bool,
    nmi_prev: bool,
    /// Zbocze NMI wykryte w ostatnim kroku (odbiera karta).
    pub nmi_edge: bool,
    /// Zapisy do $2000/$2001/$2005/$2006 są ignorowane przez ok. 29 658 cykli
    /// procesora po włączeniu zasilania (rozgrzewanie PPU). Licznik w punktach.
    warmup: u32,

    // potok tła
    nt: u8,
    at: u8,
    pt_lo: u8,
    pt_hi: u8,
    tile_data: u64,
    // duszki bieżącej linii
    spr_count: usize,
    spr_pat: [u32; 8],
    spr_x: [u8; 8],
    spr_pri: [u8; 8],
    spr_idx: [u8; 8],

    /// Obraz: numer koloru NES (0-63) dla każdego punktu.
    pub frame_buf: [u8; WIDTH * HEIGHT],
    /// Podkreślenie kolorów (b0-2 = PPUMASK b5-7) dla każdej linii.
    pub line_emphasis: [u8; HEIGHT],
    /// Ostatnia ukończona klatka (kopia z początku VBlank) – do wyświetlania bez rozdarć.
    pub last_frame: [u8; WIDTH * HEIGHT],
    pub last_emphasis: [u8; HEIGHT],
    /// Liczba ukończonych klatek (rośnie na początku VBlank).
    pub frames_done: u64,
}

/// Czas rozgrzewania PPU: 29 658 cykli procesora = 88 974 punkty.
const WARMUP_DOTS: u32 = 29_658 * 3;

impl Default for Ppu {
    fn default() -> Self {
        Self::new()
    }
}

impl Ppu {
    pub const fn new() -> Self {
        Ppu {
            chr: [0; 0x2000],
            chr_writable: false,
            vram: [0; 0x1000],
            palette: [0; 32],
            oam: [0; 256],
            mirroring: Mirroring::Horizontal,
            ctrl: 0,
            mask: 0,
            vblank: false,
            sprite0_hit: false,
            overflow: false,
            status_dirty: false,
            last_read_vblank: false,
            oam_addr: 0,
            v: 0,
            t: 0,
            x: 0,
            w: false,
            read_buf: 0,
            latch: 0,
            scanline: 0,
            dot: 0,
            frame: 0,
            odd: false,
            nmi_prev: false,
            nmi_edge: false,
            warmup: WARMUP_DOTS,
            nt: 0,
            at: 0,
            pt_lo: 0,
            pt_hi: 0,
            tile_data: 0,
            spr_count: 0,
            spr_pat: [0; 8],
            spr_x: [0; 8],
            spr_pri: [0; 8],
            spr_idx: [0; 8],
            frame_buf: [0; WIDTH * HEIGHT],
            line_emphasis: [0; HEIGHT],
            last_frame: [0; WIDTH * HEIGHT],
            last_emphasis: [0; HEIGHT],
            frames_done: 0,
        }
    }

    /// Stan po włączeniu zasilania (zawartość CHR i odbicia zostają).
    pub fn power_on(&mut self) {
        self.vram = [0; 0x1000];
        self.palette = [0; 32];
        self.oam = [0; 256];
        self.ctrl = 0;
        self.mask = 0;
        self.vblank = false;
        self.sprite0_hit = false;
        self.overflow = false;
        self.status_dirty = false;
        self.oam_addr = 0;
        self.v = 0;
        self.t = 0;
        self.x = 0;
        self.w = false;
        self.read_buf = 0;
        self.latch = 0;
        self.scanline = 0;
        self.dot = 0;
        self.frame = 0;
        self.odd = false;
        self.nmi_prev = false;
        self.nmi_edge = false;
        self.warmup = WARMUP_DOTS;
        self.tile_data = 0;
        self.spr_count = 0;
        self.frame_buf = [0; WIDTH * HEIGHT];
        self.line_emphasis = [0; HEIGHT];
        self.frames_done = 0;
    }

    pub fn rendering(&self) -> bool {
        self.mask & 0x18 != 0
    }

    pub fn nmi_enabled(&self) -> bool {
        self.ctrl & 0x80 != 0
    }

    pub fn vblank_flag(&self) -> bool {
        self.vblank
    }

    pub fn sprite0_flag(&self) -> bool {
        self.sprite0_hit
    }

    pub fn overflow_flag(&self) -> bool {
        self.overflow
    }

    // ------------------------------------------------------------------
    // Szyna PPU
    // ------------------------------------------------------------------

    fn nt_index(&self, addr: u16) -> usize {
        let a = (addr as usize - 0x2000) & 0x0FFF;
        self.mirroring.table(a / 0x400) * 0x400 + (a & 0x3FF)
    }

    fn pal_index(addr: u16) -> usize {
        let mut i = addr as usize & 0x1F;
        if i >= 16 && i & 3 == 0 {
            i -= 16;
        }
        i
    }

    pub fn peek(&self, addr: u16) -> u8 {
        let addr = addr & 0x3FFF;
        match addr {
            0x0000..=0x1FFF => self.chr[addr as usize],
            0x2000..=0x3EFF => self.vram[self.nt_index(addr)],
            _ => self.palette[Self::pal_index(addr)],
        }
    }

    pub fn poke(&mut self, addr: u16, val: u8) {
        let addr = addr & 0x3FFF;
        match addr {
            0x0000..=0x1FFF => {
                if self.chr_writable {
                    self.chr[addr as usize] = val;
                }
            }
            0x2000..=0x3EFF => {
                let i = self.nt_index(addr);
                self.vram[i] = val;
            }
            _ => self.palette[Self::pal_index(addr)] = val & 0x3F,
        }
    }

    // ------------------------------------------------------------------
    // Rejestry procesora ($2000-$2007)
    // ------------------------------------------------------------------

    pub fn read_reg(&mut self, reg: u8) -> u8 {
        match reg & 7 {
            2 => {
                let mut r = self.latch & 0x1F;
                if self.vblank {
                    r |= 0x80;
                }
                if self.sprite0_hit {
                    r |= 0x40;
                }
                if self.overflow {
                    r |= 0x20;
                }
                self.last_read_vblank = self.vblank;
                self.vblank = false;
                self.status_dirty = false;
                self.update_nmi();
                self.w = false;
                self.latch = r;
                r
            }
            4 => {
                let r = self.oam[self.oam_addr as usize];
                self.latch = r;
                r
            }
            7 => {
                let addr = self.v & 0x3FFF;
                let val = self.peek(addr);
                let r = if addr < 0x3F00 {
                    let b = self.read_buf;
                    self.read_buf = val;
                    b
                } else {
                    self.read_buf = self.peek(addr - 0x1000);
                    (self.latch & 0xC0) | val
                };
                self.increment_v();
                self.latch = r;
                r
            }
            _ => self.latch,
        }
    }

    pub fn write_reg(&mut self, reg: u8, val: u8) {
        self.latch = val;
        let reg = reg & 7;
        if self.warmup > 0 && matches!(reg, 0 | 1 | 5 | 6) {
            return;
        }
        match reg {
            0 => {
                self.ctrl = val;
                self.t = (self.t & 0xF3FF) | ((val as u16 & 3) << 10);
                self.update_nmi();
            }
            1 => self.mask = val,
            3 => self.oam_addr = val,
            4 => {
                self.oam[self.oam_addr as usize] = val;
                self.oam_addr = self.oam_addr.wrapping_add(1);
            }
            5 => {
                if !self.w {
                    self.t = (self.t & 0xFFE0) | (val as u16 >> 3);
                    self.x = val & 7;
                } else {
                    self.t = (self.t & 0x8FFF) | ((val as u16 & 7) << 12);
                    self.t = (self.t & 0xFC1F) | ((val as u16 & 0xF8) << 2);
                }
                self.w = !self.w;
            }
            6 => {
                if !self.w {
                    self.t = (self.t & 0x80FF) | ((val as u16 & 0x3F) << 8);
                } else {
                    self.t = (self.t & 0xFF00) | val as u16;
                    self.v = self.t;
                }
                self.w = !self.w;
            }
            7 => {
                self.poke(self.v, val);
                self.increment_v();
            }
            _ => {}
        }
    }

    /// Zapis jednego bajtu przez DMA do OAM ($4014).
    pub fn oam_dma_byte(&mut self, val: u8) {
        self.oam[self.oam_addr as usize] = val;
        self.oam_addr = self.oam_addr.wrapping_add(1);
    }

    fn increment_v(&mut self) {
        let inc = if self.ctrl & 4 != 0 { 32 } else { 1 };
        self.v = self.v.wrapping_add(inc) & 0x7FFF;
    }

    fn update_nmi(&mut self) {
        let nmi = self.vblank && self.ctrl & 0x80 != 0;
        if nmi && !self.nmi_prev {
            self.nmi_edge = true;
        }
        self.nmi_prev = nmi;
    }

    // ------------------------------------------------------------------
    // Przewijanie (loopy)
    // ------------------------------------------------------------------

    fn increment_x(&mut self) {
        if self.v & 0x001F == 31 {
            self.v &= !0x001F;
            self.v ^= 0x0400;
        } else {
            self.v += 1;
        }
    }

    fn increment_y(&mut self) {
        if self.v & 0x7000 != 0x7000 {
            self.v += 0x1000;
        } else {
            self.v &= !0x7000;
            let mut y = (self.v & 0x03E0) >> 5;
            if y == 29 {
                y = 0;
                self.v ^= 0x0800;
            } else if y == 31 {
                y = 0;
            } else {
                y += 1;
            }
            self.v = (self.v & !0x03E0) | (y << 5);
        }
    }

    fn copy_x(&mut self) {
        self.v = (self.v & 0xFBE0) | (self.t & 0x041F);
    }

    fn copy_y(&mut self) {
        self.v = (self.v & 0x841F) | (self.t & 0x7BE0);
    }

    // ------------------------------------------------------------------
    // Pobieranie tła
    // ------------------------------------------------------------------

    fn fetch_nt(&mut self) {
        self.nt = self.peek(0x2000 | (self.v & 0x0FFF));
    }

    fn fetch_at(&mut self) {
        let v = self.v;
        let addr = 0x23C0 | (v & 0x0C00) | ((v >> 4) & 0x38) | ((v >> 2) & 0x07);
        let shift = ((v >> 4) & 4) | (v & 2);
        self.at = ((self.peek(addr) >> shift) & 3) << 2;
    }

    fn bg_addr(&self) -> u16 {
        let fine_y = (self.v >> 12) & 7;
        let table = if self.ctrl & 0x10 != 0 { 0x1000 } else { 0 };
        table + self.nt as u16 * 16 + fine_y
    }

    fn fetch_lo(&mut self) {
        self.pt_lo = self.peek(self.bg_addr());
    }

    fn fetch_hi(&mut self) {
        self.pt_hi = self.peek(self.bg_addr() + 8);
    }

    fn store_tile(&mut self) {
        let mut data: u32 = 0;
        let (mut lo, mut hi) = (self.pt_lo, self.pt_hi);
        for _ in 0..8 {
            let p = ((hi & 0x80) >> 6) | ((lo & 0x80) >> 7);
            lo <<= 1;
            hi <<= 1;
            data = (data << 4) | (self.at | p) as u32;
        }
        self.tile_data |= data as u64;
    }

    fn bg_pixel(&self) -> u8 {
        if self.mask & 0x08 == 0 {
            return 0;
        }
        let data = (self.tile_data >> 32) as u32 >> ((7 - self.x as u32) * 4);
        (data & 0x0F) as u8
    }

    // ------------------------------------------------------------------
    // Duszki
    // ------------------------------------------------------------------

    fn sprite_height(&self) -> u16 {
        if self.ctrl & 0x20 != 0 {
            16
        } else {
            8
        }
    }

    fn evaluate_sprites(&mut self) {
        let h = self.sprite_height() as i32;
        let mut count = 0;
        for i in 0..64 {
            let y = self.oam[i * 4] as i32;
            let tile = self.oam[i * 4 + 1];
            let attr = self.oam[i * 4 + 2];
            let x = self.oam[i * 4 + 3];
            let row = self.scanline as i32 - y;
            if row < 0 || row >= h {
                continue;
            }
            if count < 8 {
                self.spr_pat[count] = self.sprite_pattern(tile, attr, row as u16);
                self.spr_x[count] = x;
                self.spr_pri[count] = (attr >> 5) & 1;
                self.spr_idx[count] = i as u8;
            }
            count += 1;
        }
        if count > 8 {
            count = 8;
            if !self.overflow {
                self.status_dirty = true;
            }
            self.overflow = true;
        }
        self.spr_count = count;
    }

    fn sprite_pattern(&self, tile: u8, attr: u8, mut row: u16) -> u32 {
        let addr = if self.ctrl & 0x20 == 0 {
            if attr & 0x80 != 0 {
                row = 7 - row;
            }
            let table = if self.ctrl & 0x08 != 0 { 0x1000 } else { 0 };
            table + tile as u16 * 16 + row
        } else {
            if attr & 0x80 != 0 {
                row = 15 - row;
            }
            let table = (tile as u16 & 1) * 0x1000;
            let mut t = tile as u16 & 0xFE;
            if row > 7 {
                t += 1;
                row -= 8;
            }
            table + t * 16 + row
        };
        let a = (attr & 3) << 2;
        let (mut lo, mut hi) = (self.peek(addr), self.peek(addr + 8));
        let mut data: u32 = 0;
        for _ in 0..8 {
            let (p1, p2);
            if attr & 0x40 != 0 {
                p1 = lo & 1;
                p2 = (hi & 1) << 1;
                lo >>= 1;
                hi >>= 1;
            } else {
                p1 = (lo & 0x80) >> 7;
                p2 = (hi & 0x80) >> 6;
                lo <<= 1;
                hi <<= 1;
            }
            data = (data << 4) | (a | p1 | p2) as u32;
        }
        data
    }

    /// (kolor 0-15, indeks na liście duszków)
    fn sprite_pixel(&self, x: u16) -> (u8, usize) {
        if self.mask & 0x10 == 0 {
            return (0, 0);
        }
        for i in 0..self.spr_count {
            let off = x as i32 - self.spr_x[i] as i32;
            if !(0..8).contains(&off) {
                continue;
            }
            let c = ((self.spr_pat[i] >> ((7 - off) * 4)) & 0x0F) as u8;
            if c & 3 == 0 {
                continue;
            }
            return (c, i);
        }
        (0, 0)
    }

    fn render_pixel(&mut self) {
        let x = self.dot - 1;
        let y = self.scanline as usize;
        let mut bg = self.bg_pixel();
        let (mut sp, i) = self.sprite_pixel(x);
        if x < 8 && self.mask & 0x02 == 0 {
            bg = 0;
        }
        if x < 8 && self.mask & 0x04 == 0 {
            sp = 0;
        }
        let b = bg & 3 != 0;
        let s = sp & 3 != 0;
        let color = match (b, s) {
            (false, false) => 0,
            (false, true) => sp | 0x10,
            (true, false) => bg,
            (true, true) => {
                if self.spr_idx[i] == 0 && x < 255 && !self.sprite0_hit {
                    self.sprite0_hit = true;
                    self.status_dirty = true;
                }
                if self.spr_pri[i] == 0 {
                    sp | 0x10
                } else {
                    bg
                }
            }
        };
        let mut c = self.palette[Self::pal_index(0x3F00 + color as u16)] & 0x3F;
        if self.mask & 1 != 0 {
            c &= 0x30;
        }
        self.frame_buf[y * WIDTH + x as usize] = c;
        if x == 0 {
            self.line_emphasis[y] = self.mask >> 5;
        }
    }

    /// Kolor tła poza renderowaniem (gdy tło i duszki są wyłączone).
    fn backdrop_pixel(&mut self) {
        let x = self.dot as usize - 1;
        let y = self.scanline as usize;
        // przy wyłączonym renderowaniu i v w obszarze palety widać kolor spod v
        let idx = if self.v & 0x3F00 == 0x3F00 { Self::pal_index(self.v) } else { 0 };
        let mut c = self.palette[idx] & 0x3F;
        if self.mask & 1 != 0 {
            c &= 0x30;
        }
        self.frame_buf[y * WIDTH + x] = c;
        if x == 0 {
            self.line_emphasis[y] = self.mask >> 5;
        }
    }

    // ------------------------------------------------------------------
    // Krok o jeden punkt
    // ------------------------------------------------------------------

    /// Przesuwa licznik punktów i linii (z pominięciem punktu w nieparzystej klatce).
    fn advance_position(&mut self) {
        if self.rendering() && self.odd && self.scanline == PRE_LINE && self.dot == 339 {
            self.dot = 0;
            self.scanline = 0;
            self.frame += 1;
            self.odd = !self.odd;
            return;
        }
        self.dot += 1;
        if self.dot > 340 {
            self.dot = 0;
            self.scanline += 1;
            if self.scanline > PRE_LINE {
                self.scanline = 0;
                self.frame += 1;
                self.odd = !self.odd;
            }
        }
    }

    /// Jeden punkt PPU (1/3 cyklu procesora).
    pub fn tick(&mut self) {
        if self.warmup > 0 {
            self.warmup -= 1;
        }
        self.advance_position();

        let rendering = self.rendering();
        let pre = self.scanline == PRE_LINE;
        let visible = self.scanline < 240;
        let line = pre || visible;
        let dot = self.dot;
        let prefetch = (321..=336).contains(&dot);
        let visible_dot = (1..=256).contains(&dot);
        let fetch = prefetch || visible_dot;

        if rendering {
            if visible && visible_dot {
                self.render_pixel();
            }
            if line && fetch {
                self.tile_data <<= 4;
                match dot % 8 {
                    1 => self.fetch_nt(),
                    3 => self.fetch_at(),
                    5 => self.fetch_lo(),
                    7 => self.fetch_hi(),
                    0 => self.store_tile(),
                    _ => {}
                }
            }
            if pre && (280..=304).contains(&dot) {
                self.copy_y();
            }
            if line {
                if fetch && dot % 8 == 0 {
                    self.increment_x();
                }
                if dot == 256 {
                    self.increment_y();
                }
                if dot == 257 {
                    self.copy_x();
                }
            }
            if dot == 257 {
                if visible {
                    self.evaluate_sprites();
                } else {
                    self.spr_count = 0;
                }
            }
        } else if visible && visible_dot {
            self.backdrop_pixel();
        }

        if self.scanline == VBLANK_LINE && dot == 1 {
            self.vblank = true;
            self.status_dirty = true;
            self.frames_done += 1;
            self.last_frame = self.frame_buf;
            self.last_emphasis = self.line_emphasis;
            self.update_nmi();
        }
        if pre && dot == 1 {
            if self.vblank || self.sprite0_hit || self.overflow {
                self.status_dirty = true;
            }
            self.vblank = false;
            self.sprite0_hit = false;
            self.overflow = false;
            self.update_nmi();
        }
    }

    /// Liczba punktów do najbliższego ustawienia flagi VBlank (linia 241, punkt 1).
    /// Wynik może być o 1 za mały (pominięty punkt nieparzystej klatki) – to bezpieczne
    /// przybliżenie dla przewidywania przerwań.
    pub fn dots_to_vblank(&self) -> u32 {
        let pos = self.scanline as u32 * DOTS as u32 + self.dot as u32;
        let target = VBLANK_LINE as u32 * DOTS as u32 + 1;
        let frame = LINES as u32 * DOTS as u32;
        let d = if pos < target { target - pos } else { frame - pos + target };
        // pominięty punkt nieparzystej klatki i zaokrąglenie do cykli procesora:
        // wynik ma być raczej za mały niż za duży
        d.saturating_sub(4).max(1)
    }

    /// Liczba punktów do najbliższej chwili, w której może zmienić się rejestr
    /// stanu ($2002): ustawienie lub skasowanie VBlank, możliwe trafienie duszka 0
    /// albo przepełnienie duszków. Przybliżenie od dołu (bezpieczne).
    pub fn dots_to_status_change(&self) -> u32 {
        let frame = LINES as u32 * DOTS as u32;
        let pos = self.scanline as u32 * DOTS as u32 + self.dot as u32;
        let until = |line: u32, dot: u32| -> u32 {
            let target = line * DOTS as u32 + dot;
            if pos < target {
                target - pos
            } else {
                frame - pos + target
            }
        };
        let mut best = self.dots_to_vblank().min(until(PRE_LINE as u32, 1).saturating_sub(1).max(1));
        if self.rendering() {
            let h = self.sprite_height() as u32;
            let sl = self.scanline as u32;
            // duszek 0: trafienie możliwe na liniach y0+1 .. y0+h
            if !self.sprite0_hit && self.mask & 0x18 == 0x18 {
                let first = self.oam[0] as u32 + 1;
                let last = (first + h - 1).min(239);
                if first <= 239 {
                    if sl >= first && sl <= last {
                        return 1; // jesteśmy na linii duszka 0 – trafienie w każdej chwili
                    }
                    best = best.min(until(first, 0).saturating_sub(2).max(1));
                }
            }
            // przepełnienie: ocena duszków linii l w punkcie 257 tej linii; najbliższa
            // linia z ponad 8 duszkami – od bieżącej (jeśli jej ocena jeszcze przed
            // nami), potem linie następnej klatki
            if !self.overflow {
                let crowded = |l: u32| {
                    (0..64).filter(|&i| {
                        let y = self.oam[i * 4] as u32;
                        l >= y && l < y + h
                    })
                    .count()
                        > 8
                };
                let eval = |l: u32| l * DOTS as u32 + 257;
                let next = (0..240u32)
                    .map(eval)
                    .filter(|&t| t > pos)
                    .chain((0..240u32).map(|l| frame + eval(l)))
                    .find(|&t| crowded((t % frame) / DOTS as u32));
                if let Some(t) = next {
                    // zapas: pominięty punkt nieparzystej klatki i zaokrąglenia
                    best = best.min((t - pos).saturating_sub(8).max(1));
                }
            }
        }
        best
    }
}
