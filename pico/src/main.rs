//! Maszyna 6809 na Raspberry Pi Pico (RP2040).
//!
//! * terminal: port szeregowy przez USB (na PC np. `/dev/ttyACM0`) i jednocześnie
//!   UART0 na pinach GP0 (TX) / GP1 (RX), 115200 b/s 8N1, poziomy 3,3 V;
//! * RAM Maszyny: 128 KB (8 stron po 16 KB);
//! * biblioteka dysków we flashu (1,5 MB): dysk BASIC (podłączony do napędu 0
//!   przy starcie), dyski PS/M: systemowy PSM i BAZA (start: `B PSM`, `B BAZA`
//!   w monitorze) i dyski tworzone przez użytkownika (MKDISK w BASIC-u, FORMAT w PS/M);
//!   zapisy są trwałe – trafiają do flasha po ok. 0,3 s bez kolejnych zapisów;
//! * port szeregowy AUX Maszyny ($FF54, np. CAT radia): UART1 na pinach GP4 (TX) / GP5 (RX),
//!   8N1, prędkość ustawia program (domyślnie 9600 b/s), poziomy 3,3 V;
//! * Ctrl+B przerywa program (NMI), dioda na płytce świeci, gdy Maszyna działa.
//!
//! Brak obrazu i dźwięku (Pico H nie ma wyjścia wideo), sieć wyłączona.

#![no_std]
#![no_main]

use embedded_hal::digital::OutputPin;
use maszyna_core::devices::aux::AuxLink;
use maszyna_core::devices::flashlib::BLOCK;
use maszyna_core::{Builtin, Flash, FlashLibrary, Machine, Terminal};
use panic_halt as _;
use rp_pico::entry;
use rp_pico::hal::fugit::RateExtU32;
use rp_pico::hal::gpio::{FunctionUart, PullUp};
use rp_pico::hal::uart::{DataBits, Enabled, StopBits, UartConfig, UartDevice, UartPeripheral, ValidUartPinout};
use rp_pico::hal::{self, pac, Clock};
use usb_device::class_prelude::UsbBusAllocator;
use usb_device::prelude::*;
use usbd_serial::SerialPort;

static ROM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/monitor.bin"));
static BASIC_DISK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/basic_disk.bin"));
static PSM_DISK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/psm_disk.bin"));
static BAZA_DISK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/baza_disk.bin"));

const CLOCK_HZ: u32 = 2_000_000;
const UART_BAUD: u32 = 115_200;
const RAM_SIZE: usize = 128 * 1024;
/// Ctrl+B – przerwanie programu.
const BREAK_KEY: u8 = 0x02;

static mut RAM: [u8; RAM_SIZE] = [0; RAM_SIZE];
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

/// Terminal Maszyny: kolejki wymieniane z USB i UART w pętli głównej.
/// Wyjście trafia na oba porty, wejście jest zbierane z obu.
struct PicoTerminal {
    input: Queue<256>,
    usb_out: Queue<4096>,
    uart_out: Queue<4096>,
}

fn push_drop_oldest<const N: usize>(q: &mut Queue<N>, byte: u8) {
    if !q.push(byte) {
        // nikt nie czyta portu – najstarsze znaki przepadają
        q.pop();
        q.push(byte);
    }
}

impl Terminal for PicoTerminal {
    fn poll(&mut self) -> Option<u8> {
        self.input.pop()
    }
    fn put(&mut self, byte: u8) {
        push_drop_oldest(&mut self.usb_out, byte);
        push_drop_oldest(&mut self.uart_out, byte);
    }
}

/// Obszar flasha na bibliotekę dysków: od 512 KB do końca (1,5 MB).
/// Program zajmuje początek flasha (memory.x ogranicza go do 512 KB).
const FS_OFFSET: u32 = 512 * 1024;
const FS_SIZE: u32 = 2048 * 1024 - FS_OFFSET;
/// Dysk BASIC: 384 KB (sloty SAVE 0-9 kończą się na sektorze 768).
const BASIC_KB: u32 = 384;
/// Dyski PS/M (rozmiary jak w build.rs): system z programami i baza danych.
const PSM_KB: u32 = 384;
const BAZA_KB: u32 = 256;
const XIP_BASE: usize = 0x1000_0000;

/// Pamięć flash Pico widziana przez bibliotekę dysków.
struct PicoFlash;

impl Flash for PicoFlash {
    fn size(&self) -> u32 {
        FS_SIZE
    }
    fn read(&mut self, offset: u32, buf: &mut [u8]) {
        let src = (XIP_BASE + (FS_OFFSET + offset) as usize) as *const u8;
        unsafe { core::ptr::copy_nonoverlapping(src, buf.as_mut_ptr(), buf.len()) };
    }
    fn write_block(&mut self, offset: u32, data: &[u8; BLOCK]) -> bool {
        // w trakcie kasowania i zapisu nic nie może czytać flasha: przerwania wyłączone,
        // drugi rdzeń nieużywany, dane są w RAM
        cortex_m::interrupt::free(|_| unsafe {
            rp2040_flash::flash::flash_range_erase_and_program(FS_OFFSET + offset, data, true);
        });
        true
    }
}

type PicoMachine<'a> = Machine<'a, PicoTerminal, FlashLibrary<PicoFlash>>;

/// Znaki z USB lub UART do Maszyny; Ctrl+B zgłasza NMI.
fn feed(m: &mut PicoMachine<'_>, bytes: &[u8]) {
    for &b in bytes {
        match b {
            BREAK_KEY => m.cpu.nmi(),
            0 => {} // zakłócenia na linii
            _ => {
                m.sys.terminal.host.input.push(b);
            }
        }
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

    // UART0: GP0 = TX, GP1 = RX (podciągnięty do 3,3 V, gdy nic nie jest podłączone)
    let uart_pins = (pins.gpio0.reconfigure::<FunctionUart, PullUp>(), pins.gpio1.reconfigure::<FunctionUart, PullUp>());
    let uart = UartPeripheral::new(pac.UART0, uart_pins, &mut pac.RESETS)
        .enable(
            UartConfig::new(UART_BAUD.Hz(), DataBits::Eight, None, StopBits::One),
            clocks.peripheral_clock.freq(),
        )
        .unwrap();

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
    let mut disks = FlashLibrary::open(
        PicoFlash,
        &[
            Builtin { name: b"BASIC", image: BASIC_DISK, kb: BASIC_KB },
            Builtin { name: b"PSM", image: PSM_DISK, kb: PSM_KB },
            Builtin { name: b"BAZA", image: BAZA_DISK, kb: BAZA_KB },
        ],
    );
    let _ = disks.mount(0, b"BASIC");
    let term = PicoTerminal { input: Queue::new(), usb_out: Queue::new(), uart_out: Queue::new() };

    // UART1 (port AUX): GP4 = TX, GP5 = RX
    let aux_pins = (pins.gpio4.reconfigure::<FunctionUart, PullUp>(), pins.gpio5.reconfigure::<FunctionUart, PullUp>());
    let aux_uart = UartPeripheral::new(pac.UART1, aux_pins, &mut pac.RESETS)
        .enable(aux_config(9600), clocks.peripheral_clock.freq())
        .unwrap();
    let mut aux = PicoAux { uart: Some(aux_uart), clock: clocks.peripheral_clock.freq() };

    let mut m = Machine::new(ram, ROM, term, disks, CLOCK_HZ);
    m.sys.aux.attach(&mut aux);

    // Maszyna rusza od razu po włączeniu zasilania (konsola na UART nie ma sygnału
    // „terminal otwarty”). Po otwarciu terminala na USB pojawia się podpowiedź.
    let _ = led.set_high();
    let mut start_us = timer.get_counter().ticks();
    let mut start_cycles = m.cpu.cycles;
    let mut usb_open = false;
    let mut buf = [0u8; 64];
    loop {
        usb.poll(&mut [&mut serial]);

        let dtr = serial.dtr();
        if dtr && !usb_open {
            let q = &mut m.sys.terminal.host.usb_out;
            while q.pop().is_some() {} // stare wyjście bez czytelnika nie ma znaczenia
            for &b in b"\r\n[Maszyna 6809 - nacisnij Enter]\r\n" {
                q.push(b);
            }
        }
        usb_open = dtr;

        if let Ok(n) = serial.read(&mut buf) {
            feed(&mut m, &buf[..n]);
        }
        if let Ok(n) = uart.read_raw(&mut buf) {
            feed(&mut m, &buf[..n]);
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
            if due.saturating_sub(m.cpu.cycles) > CLOCK_HZ as u64 / 20 {
                start_cycles = m.cpu.cycles;
                start_us = timer.get_counter().ticks();
            }
        }

        // zmieniony blok dysku trafia do flasha po chwili bez zapisów
        m.sys.disk.dev.idle((timer.get_counter().ticks() / 1000) as u32);

        let host = &mut m.sys.terminal.host;
        while host.usb_out.len > 0 {
            match serial.write(host.usb_out.front()) {
                Ok(n) if n > 0 => host.usb_out.drop_front(n),
                _ => break,
            }
        }
        while host.uart_out.len > 0 {
            let chunk = host.uart_out.front();
            match uart.write_raw(chunk) {
                Ok(rest) => {
                    let n = chunk.len() - rest.len();
                    host.uart_out.drop_front(n);
                }
                Err(_) => break, // kolejka nadawcza UART pełna
            }
        }
    }
}

fn aux_config(baud: u32) -> UartConfig {
    UartConfig::new(baud.Hz(), DataBits::Eight, None, StopBits::One)
}

/// Port AUX Maszyny na UART1.
struct PicoAux<D: UartDevice, P: ValidUartPinout<D>> {
    uart: Option<UartPeripheral<Enabled, D, P>>,
    clock: hal::fugit::HertzU32,
}

impl<D: UartDevice, P: ValidUartPinout<D>> AuxLink for PicoAux<D, P> {
    fn read(&mut self) -> Option<u8> {
        let mut b = [0u8; 1];
        match self.uart.as_mut()?.read_raw(&mut b) {
            Ok(1) => Some(b[0]),
            _ => None,
        }
    }

    fn write(&mut self, byte: u8) {
        if let Some(u) = self.uart.as_mut() {
            u.write_full_blocking(&[byte]);
        }
    }

    fn set_baud(&mut self, baud: u32) {
        if let Some(u) = self.uart.take() {
            let d = u.disable();
            self.uart = d.enable(aux_config(baud), self.clock).ok();
        }
    }
}
