//! Port szeregowy AUX Maszyny po stronie PC: port szeregowy komputera (także Bluetooth:
//! `/dev/rfcomm0`, `COM5`), połączenie TCP (np. mostek WiFi↔port szeregowy)
//! albo wbudowany symulator radia Yaesu FT-817.

use maszyna_core::devices::aux::AuxLink;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::mpsc::{channel, Receiver};

/// Opis z opcji `--aux`: `ft817` (symulator), `tcp:HOST:PORT` albo ścieżka portu szeregowego.
pub fn open(spec: &str) -> Result<Box<dyn AuxLink>, String> {
    if spec.eq_ignore_ascii_case("ft817") {
        return Ok(Box::new(Ft817Sim::new()));
    }
    if let Some(addr) = spec.strip_prefix("tcp:") {
        let s = std::net::TcpStream::connect(addr).map_err(|e| format!("--aux {addr}: {e}"))?;
        s.set_nodelay(true).ok();
        let r = s.try_clone().map_err(|e| e.to_string())?;
        return Ok(Box::new(StreamLink::new(Box::new(r), Writer::Tcp(s))));
    }
    let port = serialport::new(spec, 9600)
        .timeout(std::time::Duration::from_millis(100))
        .open()
        .map_err(|e| format!("--aux {spec}: {e}"))?;
    let r = port.try_clone().map_err(|e| format!("--aux {spec}: {e}"))?;
    Ok(Box::new(StreamLink::new(Box::new(r), Writer::Serial(port))))
}

enum Writer {
    Tcp(std::net::TcpStream),
    Serial(Box<dyn serialport::SerialPort>),
}

/// Strumień bajtów; odbiór w osobnym wątku, żeby nie blokować emulatora.
struct StreamLink {
    rx: Receiver<u8>,
    tx: Writer,
}

impl StreamLink {
    fn new(mut r: Box<dyn Read + Send>, tx: Writer) -> Self {
        let (s, rx) = channel();
        std::thread::spawn(move || {
            let mut buf = [0u8; 256];
            loop {
                match r.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        for &b in &buf[..n] {
                            if s.send(b).is_err() {
                                return;
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::TimedOut || e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
        });
        StreamLink { rx, tx }
    }
}

impl AuxLink for StreamLink {
    fn read(&mut self) -> Option<u8> {
        self.rx.try_recv().ok()
    }

    fn write(&mut self, byte: u8) {
        let _ = match &mut self.tx {
            Writer::Tcp(s) => s.write_all(&[byte]),
            Writer::Serial(p) => p.write_all(&[byte]),
        };
    }

    fn set_baud(&mut self, baud: u32) {
        if let Writer::Serial(p) = &mut self.tx {
            let _ = p.set_baud_rate(baud);
        }
    }
}

/// Symulator Yaesu FT-817 (polecenia CAT: 4 bajty parametrów i kod polecenia).
pub struct Ft817Sim {
    cmd: Vec<u8>,
    out: VecDeque<u8>,
    /// Częstotliwość w jednostkach 10 Hz.
    pub freq: u32,
    /// Emisja: 0 LSB, 1 USB, 2 CW, 3 CWR, 4 AM, 6 WFM, 8 FM, $0A DIG, $0C PKT.
    pub mode: u8,
    pub ptt: bool,
    pub lock: bool,
    /// S-metr 0-15 (9 = S9).
    pub smeter: u8,
    /// Wszystkie odebrane polecenia (do testów).
    pub log: Vec<[u8; 5]>,
}

impl Default for Ft817Sim {
    fn default() -> Self {
        Self::new()
    }
}

fn bcd(v: u8) -> u32 {
    (v >> 4) as u32 * 10 + (v & 15) as u32
}

fn to_bcd(v: u32) -> u8 {
    (((v / 10 % 10) << 4) | (v % 10)) as u8
}

impl Ft817Sim {
    pub fn new() -> Self {
        Ft817Sim { cmd: vec![], out: VecDeque::new(), freq: 1_420_000, mode: 1, ptt: false, lock: false, smeter: 9, log: vec![] }
    }

    fn command(&mut self, c: [u8; 5]) {
        self.log.push(c);
        let ok_or = |cond: bool| if cond { 0x00 } else { 0xF0 };
        match c[4] {
            0x01 => self.freq = c[..4].iter().fold(0, |a, &b| a * 100 + bcd(b)),
            0x03 => {
                let f = self.freq;
                self.out.extend([to_bcd(f / 1_000_000), to_bcd(f / 10_000), to_bcd(f / 100), to_bcd(f), self.mode]);
            }
            0x07 => self.mode = c[0],
            0x08 => {
                self.out.push_back(ok_or(!self.ptt));
                self.ptt = true;
            }
            0x88 => {
                self.out.push_back(ok_or(self.ptt));
                self.ptt = false;
            }
            0x00 => {
                self.out.push_back(ok_or(!self.lock));
                self.lock = true;
            }
            0x80 => {
                self.out.push_back(ok_or(self.lock));
                self.lock = false;
            }
            0xE7 => self.out.push_back(if self.ptt { 0 } else { self.smeter & 15 }),
            0xF7 => self.out.push_back(if self.ptt { 0x05 } else { 0xFF }),
            _ => {}
        }
    }
}

impl AuxLink for Ft817Sim {
    fn read(&mut self) -> Option<u8> {
        self.out.pop_front()
    }

    fn write(&mut self, byte: u8) {
        self.cmd.push(byte);
        if self.cmd.len() == 5 {
            let c = [self.cmd[0], self.cmd[1], self.cmd[2], self.cmd[3], self.cmd[4]];
            self.cmd.clear();
            self.command(c);
        }
    }
}
