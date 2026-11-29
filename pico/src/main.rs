//! Maszyna 6809 na Raspberry Pi Pico (RP2040).
//!
//! * terminal: port szeregowy przez USB (na PC np. `/dev/ttyACM0`);
//! * RAM Maszyny: 128 KB (8 stron po 16 KB);
//! * napęd 0: dysk startowy z MASZYNA BASIC we flashu; zapisy (SAVE) trafiają
//!   do 32 KB pamięci podręcznej w RAM i giną po odłączeniu zasilania;
//! * Ctrl+B przerywa program (NMI), dioda na płytce świeci, gdy Maszyna działa.
//!
//! Brak obrazu i dźwięku (Pico H nie ma wyjścia wideo), sieć wyłączona.

#![no_std]
#![no_main]

use embedded_hal::digital::OutputPin;
use maszyna_core::{BlockDevice, Machine, Terminal, SECTOR_SIZE};
use panic_halt as _;
use rp_pico::entry;
use rp_pico::hal::{self, pac, Clock};
use usb_device::class_prelude::UsbBusAllocator;
use usb_device::prelude::*;
use usbd_serial::SerialPort;

static ROM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/monitor.bin"));
static BASIC_DISK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/basic_disk.bin"));

const CLOCK_HZ: u32 = 2_000_000;
const RAM_SIZE: usize = 128 * 1024;
/// Wielkość dysku widziana przez Maszynę (sloty SAVE 0-9 kończą się na sektorze 768).
const DISK_SECTORS: u32 = 1024;
const CACHE_SECTORS: usize = 64;
/// Ctrl+B – przerwanie programu.
const BREAK_KEY: u8 = 0x02;

static mut RAM: [u8; RAM_SIZE] = [0; RAM_SIZE];
static mut CACHE: [[u8; SECTOR_SIZE]; CACHE_SECTORS] = [[0; SECTOR_SIZE]; CACHE_SECTORS];
static mut USB_BUS: Option<UsbBusAllocator<hal::usb::UsbBus>> = None;

/// Kolejka bajtów o stałym rozmiarze.
struct Queue<const N: usize> {
    buf: [u8; N],
    head: usize,
    len: usize,
}

impl<const N: usize> Queue<N> {
    const fn new() -> Self {
        Queue { buf: [0; N], head: 0, len: 0 }
    }
    fn push(&mut self, b: u8) -> bool {
        if self.len == N {
            return false;
        }
        self.buf[(self.head + self.len) % N] = b;
        self.len += 1;
        true
    }
    fn pop(&mut self) -> Option<u8> {
        if self.len == 0 {
            return None;
        }
        let b = self.buf[self.head];
        self.head = (self.head + 1) % N;
        self.len -= 1;
        Some(b)
    }
    /// Ciągły fragment danych od początku kolejki.
    fn front(&self) -> &[u8] {
        let end = (self.head + self.len).min(N);
        &self.buf[self.head..end]
    }
    fn drop_front(&mut self, n: usize) {
        self.head = (self.head + n) % N;
        self.len -= n;
    }
}

/// Terminal Maszyny: kolejki wymieniane z portem USB w pętli głównej.
struct UsbTerminal {
    input: Queue<256>,
    output: Queue<4096>,
}

impl Terminal for UsbTerminal {
    fn poll(&mut self) -> Option<u8> {
        self.input.pop()
    }
    fn put(&mut self, byte: u8) {
        if !self.output.push(byte) {
            // nikt nie czyta portu – najstarsze znaki przepadają
            self.output.pop();
            self.output.push(byte);
        }
    }
}

/// Dysk we flashu (tylko odczyt) z pamięcią podręczną zapisów w RAM.
struct PicoDisk {
    image: &'static [u8],
    cache: &'static mut [[u8; SECTOR_SIZE]; CACHE_SECTORS],
    lba: [u32; CACHE_SECTORS],
    used: usize,
}

impl PicoDisk {
    fn slot(&self, lba: u32) -> Option<usize> {
        self.lba[..self.used].iter().position(|&l| l == lba)
    }
}

impl BlockDevice for PicoDisk {
    fn sectors(&self) -> u32 {
        DISK_SECTORS
    }
    fn read_sector(&mut self, lba: u32, buf: &mut [u8; SECTOR_SIZE]) -> bool {
        if lba >= DISK_SECTORS {
            return false;
        }
        if let Some(i) = self.slot(lba) {
            buf.copy_from_slice(&self.cache[i]);
            return true;
        }
        let off = lba as usize * SECTOR_SIZE;
        match self.image.get(off..off + SECTOR_SIZE) {
            Some(s) => buf.copy_from_slice(s),
            None => buf.fill(0),
        }
        true
    }
    fn write_sector(&mut self, lba: u32, buf: &[u8; SECTOR_SIZE]) -> bool {
        if lba >= DISK_SECTORS {
            return false;
        }
        let i = match self.slot(lba) {
            Some(i) => i,
            None if self.used < CACHE_SECTORS => {
                self.used += 1;
                self.lba[self.used - 1] = lba;
                self.used - 1
            }
            None => return false, // pamięć podręczna pełna: „błąd dysku”
        };
        self.cache[i].copy_from_slice(buf);
        true
    }
}

#[entry]
fn main() -> ! {
    let mut pac = pac::Peripherals::take().unwrap();
    let mut watchdog = hal::Watchdog::new(pac.WATCHDOG);
    let clocks = hal::clocks::init_clocks_and_plls(
        rp_pico::XOSC_CRYSTAL_FREQ,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .ok()
    .unwrap();
    let _ = clocks.system_clock.freq();
    let timer = hal::Timer::new(pac.TIMER, &mut pac.RESETS, &clocks);
    let sio = hal::Sio::new(pac.SIO);
    let pins = rp_pico::Pins::new(pac.IO_BANK0, pac.PADS_BANK0, sio.gpio_bank0, &mut pac.RESETS);
    let mut led = pins.led.into_push_pull_output();

    // USB: port szeregowy (CDC)
    let bus = unsafe {
        USB_BUS = Some(UsbBusAllocator::new(hal::usb::UsbBus::new(
            pac.USBCTRL_REGS,
            pac.USBCTRL_DPRAM,
            clocks.usb_clock,
            true,
            &mut pac.RESETS,
        )));
        (*core::ptr::addr_of!(USB_BUS)).as_ref().unwrap()
    };
    let mut serial = SerialPort::new(bus);
    let mut usb = UsbDeviceBuilder::new(bus, UsbVidPid(0x16c0, 0x27dd))
        .strings(&[StringDescriptors::default()
            .manufacturer("TheMachine")
            .product("Maszyna 6809")
            .serial_number("6809")])
        .unwrap()
        .device_class(usbd_serial::USB_CLASS_CDC)
        .build();

    let ram = unsafe { &mut *core::ptr::addr_of_mut!(RAM) };
    let cache = unsafe { &mut *core::ptr::addr_of_mut!(CACHE) };
    let disk = PicoDisk { image: BASIC_DISK, cache, lba: [0; CACHE_SECTORS], used: 0 };
    let term = UsbTerminal { input: Queue::new(), output: Queue::new() };
    let mut m = Machine::new(ram, ROM, term, disk, CLOCK_HZ);

    let mut started = false;
    let mut start_us = 0u64;
    let mut start_cycles = 0u64;
    let mut buf = [0u8; 64];
    loop {
        usb.poll(&mut [&mut serial]);

        // Maszyna rusza, gdy na PC otwarto terminal – wtedy widać powitanie monitora.
        if !started {
            if serial.dtr() {
                started = true;
                m.reset();
                start_us = timer.get_counter().ticks();
                start_cycles = m.cpu.cycles;
                let _ = led.set_high();
            }
            continue;
        }

        if let Ok(n) = serial.read(&mut buf) {
            for &b in &buf[..n] {
                if b == BREAK_KEY {
                    m.cpu.nmi();
                } else {
                    m.sys.terminal.host.input.push(b);
                }
            }
        }

        // tempo 2 MHz: emuluj tylko, gdy Maszyna nie wyprzedza czasu rzeczywistego
        let elapsed_us = timer.get_counter().ticks() - start_us;
        let due = start_cycles + elapsed_us * (CLOCK_HZ as u64 / 1_000_000);
        if m.cpu.cycles < due {
            m.run(4000);
            if m.sys.exit_code.take().is_some() {
                // Q w monitorze: na Pico nie ma dokąd wyjść – start od nowa
                m.reset();
            }
            // nie nadrabiaj zaległości dłużej niż 50 ms (np. gdy rdzeń nie nadąża)
            if due - m.cpu.cycles > CLOCK_HZ as u64 / 20 {
                start_cycles = m.cpu.cycles;
                start_us = timer.get_counter().ticks();
            }
        }

        let out = &mut m.sys.terminal.host.output;
        while out.len > 0 {
            match serial.write(out.front()) {
                Ok(n) if n > 0 => out.drop_front(n),
                _ => break,
            }
        }
    }
}
