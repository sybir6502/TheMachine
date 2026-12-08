//! Maszyna 6809 na ESP32 (płytka FabGL / TTGO VGA32): rdzeń `maszyna-core` jako
//! biblioteka statyczna z interfejsem C. Obraz VGA, klawiaturę PS/2, dźwięk i pamięć
//! flash obsługuje firmware w C++ (FabGL, `esp32/firmware`); tutaj jest Maszyna,
//! ekran terminala 80×25 ([`screen`]) i składanie obrazu.
//!
//! ## Obraz
//!
//! 640×240 punktów, 16 kolorów (paleta Maszyny). Wiersze 20-219 to:
//! * ekran terminala 80×25 (znaki 8×8) – wyjście monitora, BASIC-a i PS/M, albo
//! * obraz karty graficznej Maszyny 320×200 (punkty podwojone w poziomie), gdy program
//!   włączy tryb graficzny (tryb ≠ 0); ramka w kolorze BORDER.
//!
//! [`mz_toggle_view`] przełącza ręcznie (np. F12) na terminal i z powrotem.
//!
//! ## Funkcje dostarczane przez firmware (C)
//!
//! * `mz_host_flash_size()`, `mz_host_flash_read(off, buf, len)`,
//!   `mz_host_flash_write(off, data)` – obszar flasha na bibliotekę dysków (bloki 4 KB);
//! * `mz_host_serial_put(b)` – kopia wyjścia terminala na port szeregowy USB;
//! * `mz_host_panic(msg, len)` – błąd krytyczny (komunikat i restart).

#![cfg_attr(target_os = "none", no_std)]

pub mod screen;

use core::mem::MaybeUninit;
use maszyna_core::devices::flashlib::BLOCK;
use maszyna_core::devices::video::{MODE_OFF, PALETTE_RGB, WIDTH as VWIDTH};
use maszyna_core::{Builtin, Flash, FlashLibrary, Machine, StopReason, Terminal};
use screen::Screen;

static ROM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/monitor.bin"));
static BASIC_DISK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/basic_disk.bin"));
static PSM_DISK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/psm_disk.bin"));
static BAZA_DISK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/baza_disk.bin"));

/// Rozmiary dysków wbudowanych (jak na Pico; PS/M jak w `tools/firmware_disks.rs`).
const BASIC_KB: u32 = 384;
const PSM_KB: u32 = 384;
const BAZA_KB: u32 = 256;

/// Obraz VGA.
pub const FRAME_W: usize = 640;
pub const FRAME_H: usize = 240;
/// Pierwszy wiersz obrazu Maszyny / terminala.
pub const TOP: usize = 20;
/// Bajty jednego wiersza w formacie VGA16 FabGL (2 punkty na bajt, lewy w b7-4).
pub const ROW_BYTES: usize = FRAME_W / 2;

extern "C" {
    fn mz_host_flash_size() -> u32;
    fn mz_host_flash_read(off: u32, buf: *mut u8, len: u32);
    fn mz_host_flash_write(off: u32, data: *const u8) -> bool;
    fn mz_host_serial_put(b: u8);
    #[cfg(target_os = "none")]
    fn mz_host_panic(msg: *const u8, len: usize) -> !;
}

/// Kolejka znaków z klawiatury.
struct Queue {
    buf: [u8; 256],
    head: u8,
    len: u16,
}

impl Queue {
    const fn new() -> Self {
        Queue { buf: [0; 256], head: 0, len: 0 }
    }
    fn push(&mut self, b: u8) {
        if self.len < 256 {
            self.buf[(self.head as usize + self.len as usize) & 255] = b;
            self.len += 1;
        }
    }
    fn pop(&mut self) -> Option<u8> {
        if self.len == 0 {
            return None;
        }
        let b = self.buf[self.head as usize];
        self.head = self.head.wrapping_add(1);
        self.len -= 1;
        Some(b)
    }
}

/// Terminal Maszyny: klawiatura PS/2 na wejściu, ekran (i port USB) na wyjściu.
pub struct EspTerminal {
    input: Queue,
    pub screen: Screen,
    /// Kopia wyjścia na port szeregowy.
    pub serial: bool,
}

impl Terminal for EspTerminal {
    fn poll(&mut self) -> Option<u8> {
        self.input.pop()
    }
    fn put(&mut self, b: u8) {
        self.screen.put(b);
        if self.serial {
            unsafe { mz_host_serial_put(b) };
        }
    }
}

/// Flash ESP32 (partycja danych) przez funkcje firmware.
pub struct EspFlash;

impl Flash for EspFlash {
    fn size(&self) -> u32 {
        unsafe { mz_host_flash_size() }
    }
    fn read(&mut self, offset: u32, buf: &mut [u8]) {
        unsafe { mz_host_flash_read(offset, buf.as_mut_ptr(), buf.len() as u32) }
    }
    fn write_block(&mut self, offset: u32, data: &[u8; BLOCK]) -> bool {
        unsafe { mz_host_flash_write(offset, data.as_ptr()) }
    }
}

type EspMachine = Machine<'static, EspTerminal, FlashLibrary<EspFlash>>;

struct State {
    m: EspMachine,
    /// Terminal zamiast grafiki (przełączane ręcznie).
    force_text: bool,
    frames: u32,
}

static mut STATE: MaybeUninit<State> = MaybeUninit::uninit();
static mut READY: bool = false;

fn st() -> Option<&'static mut State> {
    // SAFETY: firmware woła funkcje Maszyny z jednego zadania (pętla główna);
    // STATE jest zainicjowany, gdy READY.
    unsafe {
        if READY {
            Some((*core::ptr::addr_of_mut!(STATE)).assume_init_mut())
        } else {
            None
        }
    }
}

/// Uruchamia Maszynę: `ram` – pamięć (wielokrotność 16 KB, co najmniej 64 KB; na ESP32
/// zwykle w PSRAM), `clock_hz` – zegar 6809 (2 000 000), `sample_rate` – próbki dźwięku
/// na sekundę (0 = bez dźwięku). Dysk BASIC w napędzie 0. Zwraca liczbę stron 16 KB.
///
/// # Safety
/// `ram` musi wskazywać `ram_len` bajtów, które żyją do końca programu i nie są
/// używane gdzie indziej.
#[no_mangle]
pub unsafe extern "C" fn mz_init(ram: *mut u8, ram_len: usize, clock_hz: u32, sample_rate: u32) -> u32 {
    let ram: &'static mut [u8] = core::slice::from_raw_parts_mut(ram, ram_len & !0x3FFF);
    ram.fill(0);
    let mut disks = FlashLibrary::open(
        EspFlash,
        &[
            Builtin { name: b"BASIC", image: BASIC_DISK, kb: BASIC_KB },
            Builtin { name: b"PSM", image: PSM_DISK, kb: PSM_KB },
            Builtin { name: b"BAZA", image: BAZA_DISK, kb: BAZA_KB },
        ],
    );
    let _ = disks.mount(0, b"BASIC");
    let term = EspTerminal { input: Queue::new(), screen: Screen::new(), serial: true };
    let mut m = Machine::new(ram, ROM, term, disks, clock_hz);
    if sample_rate > 0 {
        m.sys.sound.set_sample_rate(sample_rate);
    }
    let pages = m.sys.pages() as u32;
    (*core::ptr::addr_of_mut!(STATE)).write(State { m, force_text: false, frames: 0 });
    READY = true;
    pages
}

/// Wykonuje około `cycles` cykli 6809; zwraca wykonane cykle. `Q` w monitorze
/// (wyjście) i nieprawidłowy rozkaz uruchamiają Maszynę od nowa.
#[no_mangle]
pub extern "C" fn mz_run(cycles: u32) -> u32 {
    let Some(s) = st() else { return 0 };
    let c0 = s.m.cpu.cycles;
    match s.m.run(cycles as u64) {
        StopReason::Budget => {}
        StopReason::Exit(_) => s.m.reset(),
        StopReason::IllegalOpcode { pc, opcode } => {
            let mut msg = [0u8; 40];
            let n = fmt_hex(&mut msg, b"\r\n[nieprawidlowy rozkaz ", opcode, b" pod ", pc);
            s.m.sys.terminal.host.screen.write(&msg[..n]);
            s.m.sys.terminal.host.screen.write(b" - restart]\r\n");
            s.m.reset();
        }
    }
    (s.m.cpu.cycles - c0) as u32
}

fn fmt_hex(out: &mut [u8], a: &[u8], x: u16, b: &[u8], y: u16) -> usize {
    let hex = |v: u16, o: &mut [u8]| {
        o[0] = b'$';
        for k in 0..4 {
            o[1 + k] = b"0123456789ABCDEF"[((v >> (12 - 4 * k)) & 15) as usize];
        }
    };
    let mut n = 0;
    out[n..n + a.len()].copy_from_slice(a);
    n += a.len();
    hex(x, &mut out[n..]);
    n += 5;
    out[n..n + b.len()].copy_from_slice(b);
    n += b.len();
    hex(y, &mut out[n..]);
    n + 5
}

/// Znak z klawiatury do terminala Maszyny.
#[no_mangle]
pub extern "C" fn mz_key(b: u8) {
    if let Some(s) = st() {
        s.m.sys.terminal.host.input.push(b);
    }
}

/// Przerwanie programu (Ctrl+B na PC): NMI.
#[no_mangle]
pub extern "C" fn mz_break() {
    if let Some(s) = st() {
        s.m.cpu.nmi();
    }
}

/// Stan klawiszy do gier (rejestr `$FF50`): b0 ←, b1 →, b2 ↑, b3 ↓, b4 spacja.
#[no_mangle]
pub extern "C" fn mz_set_keys(bits: u8) {
    if let Some(s) = st() {
        s.m.sys.keys = bits;
    }
}

/// Wywoływane regularnie z czasem w ms: zmienione bloki biblioteki dysków trafiają do
/// flasha po chwili bez zapisów.
#[no_mangle]
pub extern "C" fn mz_idle(now_ms: u32) {
    if let Some(s) = st() {
        s.m.sys.disk.dev.idle(now_ms);
    }
}

/// Kopia wyjścia terminala na port szeregowy (domyślnie włączona).
#[no_mangle]
pub extern "C" fn mz_serial_echo(on: bool) {
    if let Some(s) = st() {
        s.m.sys.terminal.host.serial = on;
    }
}

/// Tekst wprost na ekran terminala (komunikaty firmware).
///
/// # Safety
/// `text` wskazuje `len` bajtów.
#[no_mangle]
pub unsafe extern "C" fn mz_print(text: *const u8, len: usize) {
    if let Some(s) = st() {
        s.m.sys.terminal.host.screen.write(core::slice::from_raw_parts(text, len));
    }
}

/// Przełącza widok: terminal / grafika Maszyny (gdy program ją włączył).
#[no_mangle]
pub extern "C" fn mz_toggle_view() {
    if let Some(s) = st() {
        s.force_text = !s.force_text;
    }
}

/// Paleta: 16 kolorów 0xRRGGBB.
///
/// # Safety
/// `out` wskazuje 16 wartości.
#[no_mangle]
pub unsafe extern "C" fn mz_palette(out: *mut u32) {
    core::slice::from_raw_parts_mut(out, 16).copy_from_slice(&PALETTE_RGB);
}

/// Początek klatki obrazu (miganie kursora). Zwraca licznik zmian obrazu: gdy się nie
/// zmienił od poprzedniej klatki, nie trzeba przerysowywać wierszy.
#[no_mangle]
pub extern "C" fn mz_frame() -> u32 {
    let Some(s) = st() else { return 0 };
    s.frames = s.frames.wrapping_add(1);
    let blink = (s.frames / 16) & 1;
    if graphics(s) {
        // grafika: zawsze (programy piszą do pamięci obrazu bez wiedzy terminala)
        s.frames
    } else {
        s.m.sys.terminal.host.screen.version.wrapping_mul(2) | blink
    }
}

fn graphics(s: &State) -> bool {
    s.m.sys.video.mode != MODE_OFF && !s.force_text
}

/// Wiersz `y` (0-239) obrazu VGA w formacie VGA16 FabGL: 320 bajtów, dwa punkty na
/// bajt (lewy w b7-4), numery kolorów 0-15.
///
/// # Safety
/// `out` wskazuje [`ROW_BYTES`] bajtów.
#[no_mangle]
pub unsafe extern "C" fn mz_render_row(y: u32, out: *mut u8) {
    let out = &mut *(out as *mut [u8; ROW_BYTES]);
    let Some(s) = st() else {
        out.fill(0);
        return;
    };
    render_row(s, y as usize, out);
}

fn render_row(s: &State, y: usize, out: &mut [u8; ROW_BYTES]) {
    let gfx = graphics(s);
    let border = if gfx { s.m.sys.video.border & 15 } else { 0 };
    if !(TOP..TOP + 200).contains(&y) {
        out.fill(border * 0x11);
        return;
    }
    if gfx {
        let mut line = [0u8; VWIDTH];
        s.m.sys.render_line(y - TOP, &mut line);
        for (o, &c) in out.iter_mut().zip(line.iter()) {
            *o = (c & 15) * 0x11;
        }
    } else {
        let mut line = [0u8; screen::WIDTH];
        let blink = (s.frames / 16) & 1 == 1;
        s.m.sys.terminal.host.screen.render_line(y - TOP, blink, &mut line);
        for (o, p) in out.iter_mut().zip(line.chunks_exact(2)) {
            *o = (p[0] << 4) | (p[1] & 15);
        }
    }
}

/// Próbki dźwięku (16 bitów ze znakiem, mono) z generatora AY; zwraca ich liczbę.
///
/// # Safety
/// `buf` wskazuje `n` próbek.
#[no_mangle]
pub unsafe extern "C" fn mz_sound(buf: *mut i16, n: usize) -> usize {
    let Some(s) = st() else { return 0 };
    s.m.sys.sound.read_samples(core::slice::from_raw_parts_mut(buf, n))
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    let msg = b"maszyna: panic";
    unsafe { mz_host_panic(msg.as_ptr(), msg.len()) }
}

/// Na PC (testy): flash w pamięci, wyjście szeregowe pomijane.
#[cfg(test)]
mod host {
    use std::sync::Mutex;
    pub static FLASH: Mutex<Vec<u8>> = Mutex::new(Vec::new());
    const SIZE: usize = 2 * 1024 * 1024;

    fn with<R>(f: impl FnOnce(&mut Vec<u8>) -> R) -> R {
        let mut g = FLASH.lock().unwrap();
        if g.is_empty() {
            g.resize(SIZE, 0xFF);
        }
        f(&mut g)
    }

    #[no_mangle]
    extern "C" fn mz_host_flash_size() -> u32 {
        SIZE as u32
    }
    #[no_mangle]
    unsafe extern "C" fn mz_host_flash_read(off: u32, buf: *mut u8, len: u32) {
        with(|f| std::ptr::copy_nonoverlapping(f[off as usize..].as_ptr(), buf, len as usize));
    }
    #[no_mangle]
    unsafe extern "C" fn mz_host_flash_write(off: u32, data: *const u8) -> bool {
        with(|f| std::ptr::copy_nonoverlapping(data, f[off as usize..].as_mut_ptr(), super::BLOCK));
        true
    }
    #[no_mangle]
    extern "C" fn mz_host_serial_put(_b: u8) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_text(s: &str) {
        for b in s.bytes() {
            mz_key(b);
        }
    }

    fn screen_text() -> String {
        let s = st().unwrap();
        let mut t = String::new();
        for y in 0..screen::ROWS {
            let mut b = [0u8; screen::COLS];
            let n = s.m.sys.terminal.host.screen.row_text(y, &mut b);
            t.push_str(&String::from_utf8_lossy(&b[..n]));
            t.push('\n');
        }
        t
    }

    fn run_ms(ms: u32) {
        for _ in 0..ms {
            mz_run(2000);
        }
    }

    /// Cały przebieg na PC: start monitora, BASIC z dysku we „flashu”, program
    /// z grafiką (widok przełącza się na obraz Maszyny), CLS i powrót do terminala.
    #[test]
    fn boot_basic_and_graphics() {
        let ram: &'static mut [u8] = Box::leak(vec![0u8; 512 * 1024].into_boxed_slice());
        let pages = unsafe { mz_init(ram.as_mut_ptr(), ram.len(), 2_000_000, 16000) };
        assert_eq!(pages, 32);
        run_ms(300);
        type_text("B\r");
        run_ms(1500);
        let t = screen_text();
        assert!(t.contains("BASIC"), "{t}");
        type_text("10 SCREEN 3\r20 FOR I=0 TO 15\r30 COLOR I\r40 LINE I*10,0,I*10+9,199\r50 NEXT I\rRUN\r");
        run_ms(3000);
        let s = st().unwrap();
        assert_eq!(s.m.sys.video.mode, maszyna_core::devices::video::MODE_GFX16, "{}", screen_text());
        let mut row = [0u8; ROW_BYTES];
        render_row(s, TOP + 100, &mut row);
        // ukośne odcinki w kolorach 1..15 przecinają środkowy wiersz kolejno od lewej
        let mut seen = Vec::new();
        for &b in row.iter().filter(|&&b| b != 0) {
            if seen.last() != Some(&b) {
                seen.push(b);
            }
        }
        let want: Vec<u8> = (1..16u8).map(|i| i * 0x11).collect();
        assert_eq!(seen, want, "{row:?}");
        mz_toggle_view();
        let s = st().unwrap();
        let lit = (TOP..TOP + 200).any(|y| {
            render_row(s, y, &mut row);
            row.iter().any(|&b| b != 0)
        });
        assert!(lit, "terminal pusty: {}", screen_text());
        mz_toggle_view();
        let mut snd = [0i16; 4096];
        let n = unsafe { mz_sound(snd.as_mut_ptr(), snd.len()) };
        assert!(n > 0);
        if let Ok(p) = std::env::var("MASZYNA_ESP32_PPM") {
            save_ppm(&p);
        }
    }

    fn save_ppm(path: &str) {
        let s = st().unwrap();
        let mut img = format!("P6 {FRAME_W} {FRAME_H} 255\n").into_bytes();
        let mut row = [0u8; ROW_BYTES];
        for y in 0..FRAME_H {
            render_row(s, y, &mut row);
            for b in row {
                for c in [b >> 4, b & 15] {
                    let rgb = PALETTE_RGB[c as usize];
                    img.extend_from_slice(&[(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]);
                }
            }
        }
        std::fs::write(path, img).unwrap();
    }
}
