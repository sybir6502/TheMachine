//! Kontroler sieci (wzorowanej na Econecie). Rejestry względem $FF70:
//!
//! | off | R                                              | W        |
//! |-----|------------------------------------------------|----------|
//! | 0   | status: b7 wysyłanie trwa, b6 pakiet czeka, b5 sieć włączona, b4 konflikt numerów | rozkaz |
//! | 1   | wynik ostatniego rozkazu (patrz [`NetResult`]) | –        |
//! | 2   | stacja docelowa                                | =        |
//! | 3   | port                                           | =        |
//! | 4-5 | adres danych (DMA)                             | =        |
//! | 6-7 | długość danych (wysyłanie; po odbiorze: długość odebranych) | = |
//! | 8   | nadawca odebranego pakietu                     | –        |
//! | 9   | port odebranego pakietu                        | –        |
//! | A   | b0 = IRQ, gdy czeka pakiet                     | =        |
//! | B   | numer własnej stacji (0 = sieć wyłączona)      | –        |
//! | C   | liczba czekających pakietów                    | –        |
//!
//! Rozkazy: 1 wyślij, 2 odbierz (najstarszy pakiet do pamięci), 3 otwórz port,
//! 4 zamknij port, 5 tabela stacji (32 B: bit n = stacja n jest w sieci),
//! 6 ogłoś się ponownie (kasuje konflikt numerów), 7 zamknij wszystkie porty.
//!
//! Transport (np. UDP) dostarcza platforma przez [`NetLink`]. Pakiet:
//! `"M9N"`, wersja, nazwa sieci (16 B), nadawca, odbiorca, port, rodzaj,
//! numer kolejny (2 B), długość (2 B), dane (do 512 B).

use super::nvram::{Nvram, NET_NAME_LEN};

pub const MAX_DATA: usize = 512;
pub const HEADER: usize = 28;
pub const MAX_PACKET: usize = HEADER + MAX_DATA;
pub const VERSION: u8 = 1;
pub const BROADCAST: u8 = 255;
/// Czas oczekiwania na potwierdzenie i liczba powtórzeń.
pub const ACK_TIMEOUT_MS: u32 = 200;
pub const RETRIES: u8 = 3;
/// Co ile stacja ogłasza swoją obecność; po jakim czasie milczenia znika z tabeli.
pub const ANNOUNCE_MS: u32 = 30_000;
pub const FORGET_MS: u32 = 95_000;
const INBOX: usize = 4;

const K_DATA: u8 = 1;
const K_ACK: u8 = 2;
const K_NAK: u8 = 3;
const K_HELLO: u8 = 4;
const K_IAM: u8 = 5;

/// Transport pakietów dostarczany przez platformę.
pub trait NetLink {
    /// Zegar w milisekundach (może się przekręcać).
    fn now_ms(&mut self) -> u32;
    /// Wysyła pakiet do stacji (255 = do wszystkich). `false` – adres stacji nieznany.
    fn send(&mut self, station: u8, packet: &[u8]) -> bool;
    /// Odbiera pakiet, jeśli czeka (nie blokuje).
    fn recv(&mut self, buf: &mut [u8; MAX_PACKET]) -> Option<usize>;
    /// Adres nadawcy ostatnio odebranego pakietu należy do stacji `station`.
    fn learn(&mut self, station: u8);
}

/// Kody wyniku (rejestr $FF71).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum NetResult {
    Ok = 0,
    NoResponse = 1,
    Refused = 2,
    UnknownStation = 3,
    Off = 4,
    Invalid = 5,
    NoPacket = 6,
    Busy = 7,
}

/// Co System ma zrobić z pamięcią po zapisie rozkazu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetCmd {
    None,
    /// Skopiuj `len` bajtów spod `dma` i wywołaj [`NetController::send`].
    Send,
    /// Wywołaj [`NetController::receive`] i skopiuj dane pod `dma`.
    Recv,
    /// Skopiuj [`NetController::station_table`] (32 B) pod `dma`.
    Table,
}

#[derive(Clone, Copy)]
struct Packet {
    src: u8,
    port: u8,
    len: u16,
    data: [u8; MAX_DATA],
}

pub struct NetController<'a> {
    link: Option<&'a mut dyn NetLink>,
    id: u32,
    station: u8,
    name: [u8; NET_NAME_LEN],
    conflict: bool,
    pub dst: u8,
    pub port: u8,
    pub dma: u16,
    pub len: u16,
    rx_src: u8,
    rx_port: u8,
    result: u8,
    ctrl: u8,
    open: [u8; 32],
    heard: [u32; 256],
    known: [u8; 32],
    last_seq: [u16; 256],
    seq_valid: [u8; 32],
    inbox: [Packet; INBOX],
    in_head: usize,
    in_count: usize,
    seq: u16,
    tx: [u8; MAX_PACKET],
    tx_len: usize,
    busy: bool,
    attempts: u8,
    sent_at: u32,
    next_announce: u32,
    last_poll: u32,
}

fn bit(map: &[u8; 32], n: u8) -> bool {
    map[n as usize / 8] & (1 << (n % 8)) != 0
}
fn set_bit(map: &mut [u8; 32], n: u8, on: bool) {
    let m = 1 << (n % 8);
    if on {
        map[n as usize / 8] |= m
    } else {
        map[n as usize / 8] &= !m
    }
}

impl Default for NetController<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> NetController<'a> {
    pub fn new() -> Self {
        NetController {
            link: None,
            id: 0,
            station: 0,
            name: [0; NET_NAME_LEN],
            conflict: false,
            dst: 0,
            port: 0,
            dma: 0,
            len: 0,
            rx_src: 0,
            rx_port: 0,
            result: 0,
            ctrl: 0,
            open: [0; 32],
            heard: [0; 256],
            known: [0; 32],
            last_seq: [0; 256],
            seq_valid: [0; 32],
            inbox: [Packet { src: 0, port: 0, len: 0, data: [0; MAX_DATA] }; INBOX],
            in_head: 0,
            in_count: 0,
            seq: 0,
            tx: [0; MAX_PACKET],
            tx_len: 0,
            busy: false,
            attempts: 0,
            sent_at: 0,
            next_announce: 0,
            last_poll: 0,
        }
    }

    /// Podłącza transport. `id` – liczba losowa, po której stacja rozpoznaje
    /// własne ogłoszenia i wykrywa inną Maszynę z tym samym numerem.
    pub fn attach(&mut self, link: &'a mut dyn NetLink, id: u32) {
        self.link = Some(link);
        self.id = id;
        self.station = 0; // ogłoszenie przy pierwszym poll
    }

    pub fn is_on(&self) -> bool {
        self.link.is_some() && self.station != 0 && !self.conflict
    }

    pub fn conflict(&self) -> bool {
        self.conflict
    }

    pub fn reset(&mut self) {
        self.open = [0; 32];
        self.in_count = 0;
        self.busy = false;
        self.ctrl = 0;
        self.result = 0;
    }

    pub fn irq(&self) -> bool {
        self.ctrl & 1 != 0 && self.in_count > 0
    }

    pub fn read(&mut self, reg: u8) -> u8 {
        match reg {
            0 => {
                (self.busy as u8) << 7
                    | ((self.in_count > 0) as u8) << 6
                    | (self.is_on() as u8) << 5
                    | (self.conflict as u8) << 4
            }
            1 => self.result,
            2 => self.dst,
            3 => self.port,
            4 => (self.dma >> 8) as u8,
            5 => self.dma as u8,
            6 => (self.len >> 8) as u8,
            7 => self.len as u8,
            8 => self.rx_src,
            9 => self.rx_port,
            0xA => self.ctrl,
            0xB => {
                if self.is_on() {
                    self.station
                } else {
                    0
                }
            }
            0xC => self.in_count as u8,
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, reg: u8, val: u8) -> NetCmd {
        match reg {
            0 => return self.command(val),
            2 => self.dst = val,
            3 => self.port = val,
            4 => self.dma = (self.dma & 0x00FF) | (val as u16) << 8,
            5 => self.dma = (self.dma & 0xFF00) | val as u16,
            6 => self.len = (self.len & 0x00FF) | (val as u16) << 8,
            7 => self.len = (self.len & 0xFF00) | val as u16,
            0xA => self.ctrl = val & 1,
            _ => {}
        }
        NetCmd::None
    }

    fn set_result(&mut self, r: NetResult) {
        self.result = r as u8;
    }

    fn command(&mut self, cmd: u8) -> NetCmd {
        match cmd {
            1 => {
                if self.busy {
                    self.set_result(NetResult::Busy);
                    return NetCmd::None;
                }
                return NetCmd::Send;
            }
            2 => return NetCmd::Recv,
            3 | 4 => {
                if self.port == 0 {
                    self.set_result(NetResult::Invalid);
                } else {
                    let p = self.port;
                    set_bit(&mut self.open, p, cmd == 3);
                    self.set_result(NetResult::Ok);
                }
            }
            5 => return NetCmd::Table,
            6 => {
                self.conflict = false;
                self.station = 0; // poll ogłosi stację na nowo
                self.set_result(NetResult::Ok);
            }
            7 => {
                self.open = [0; 32];
                self.set_result(NetResult::Ok);
            }
            _ => self.set_result(NetResult::Invalid),
        }
        NetCmd::None
    }

    fn header(&self, buf: &mut [u8], dst: u8, port: u8, kind: u8, seq: u16, len: usize) {
        buf[0..3].copy_from_slice(b"M9N");
        buf[3] = VERSION;
        buf[4..20].copy_from_slice(&self.name);
        buf[20] = self.station;
        buf[21] = dst;
        buf[22] = port;
        buf[23] = kind;
        buf[24..26].copy_from_slice(&seq.to_be_bytes());
        buf[26..28].copy_from_slice(&(len as u16).to_be_bytes());
    }

    fn send_small(&mut self, dst: u8, port: u8, kind: u8, seq: u16, data: &[u8]) {
        let mut buf = [0u8; HEADER + 8];
        self.header(&mut buf, dst, port, kind, seq, data.len());
        buf[HEADER..HEADER + data.len()].copy_from_slice(data);
        if let Some(l) = self.link.as_deref_mut() {
            l.send(dst, &buf[..HEADER + data.len()]);
        }
    }

    fn announce(&mut self, kind: u8, dst: u8) {
        let id = self.id.to_be_bytes();
        self.send_small(dst, 0, kind, 0, &id);
    }

    /// Rozkaz „wyślij” z danymi skopiowanymi przez System spod `dma`.
    pub fn send(&mut self, data: &[u8]) {
        if !self.is_on() {
            return self.set_result(NetResult::Off);
        }
        let dst = self.dst;
        if data.len() > MAX_DATA || self.port == 0 || dst == 0 || dst == self.station {
            return self.set_result(NetResult::Invalid);
        }
        if dst != BROADCAST && !bit(&self.known, dst) {
            return self.set_result(NetResult::UnknownStation);
        }
        self.seq = self.seq.wrapping_add(1);
        let mut tx = [0u8; MAX_PACKET];
        self.header(&mut tx, dst, self.port, K_DATA, self.seq, data.len());
        tx[HEADER..HEADER + data.len()].copy_from_slice(data);
        self.tx = tx;
        self.tx_len = HEADER + data.len();
        let link = self.link.as_deref_mut().unwrap();
        let now = link.now_ms();
        if !link.send(dst, &self.tx[..self.tx_len]) {
            return self.set_result(NetResult::UnknownStation);
        }
        if dst == BROADCAST {
            return self.set_result(NetResult::Ok);
        }
        self.busy = true;
        self.attempts = 1;
        self.sent_at = now;
    }

    /// Rozkaz „odbierz”: najstarszy pakiet (dane do skopiowania pod `dma`).
    pub fn receive(&mut self) -> Option<&[u8]> {
        if self.in_count == 0 {
            self.set_result(NetResult::NoPacket);
            self.len = 0;
            return None;
        }
        let i = self.in_head;
        self.in_head = (self.in_head + 1) % INBOX;
        self.in_count -= 1;
        self.set_result(NetResult::Ok);
        let p = &self.inbox[i];
        self.rx_src = p.src;
        self.rx_port = p.port;
        self.len = p.len;
        Some(&p.data[..p.len as usize])
    }

    /// Tabela stacji obecnych w sieci (bit n = stacja n), łącznie z własną.
    pub fn station_table(&mut self) -> [u8; 32] {
        self.set_result(if self.is_on() { NetResult::Ok } else { NetResult::Off });
        let mut t = [0u8; 32];
        if self.is_on() {
            t = self.known;
            set_bit(&mut t, self.station, true);
        }
        t
    }

    /// Obsługa sieci; wywoływana często przez System. Czyta ustawienia z `nv`.
    pub fn poll(&mut self, nv: &Nvram) {
        let Some(link) = self.link.as_deref_mut() else { return };
        let now = link.now_ms();
        if now == self.last_poll {
            return;
        }
        self.last_poll = now;
        // zmiana ustawień (polecenie N, STATION) – ogłoś się na nowo
        let name: &[u8] = nv.net_name();
        let mut nm = [0u8; NET_NAME_LEN];
        nm[..name.len()].copy_from_slice(name);
        if nv.station() != self.station || nm != self.name {
            self.station = nv.station();
            self.name = nm;
            self.conflict = false;
            self.known = [0; 32];
            self.seq_valid = [0; 32];
            self.busy = false;
            if self.station != 0 {
                self.announce(K_HELLO, BROADCAST);
                self.next_announce = now.wrapping_add(ANNOUNCE_MS);
            }
        }
        let mut buf = [0u8; MAX_PACKET];
        while let Some(n) = self.link.as_deref_mut().and_then(|l| l.recv(&mut buf)) {
            self.handle(&buf[..n], now);
        }
        if !self.is_on() {
            return;
        }
        if self.busy && now.wrapping_sub(self.sent_at) >= ACK_TIMEOUT_MS {
            if self.attempts > RETRIES {
                self.busy = false;
                self.set_result(NetResult::NoResponse);
            } else {
                self.attempts += 1;
                self.sent_at = now;
                let dst = self.dst_of_tx();
                let link = self.link.as_deref_mut().unwrap();
                link.send(dst, &self.tx[..self.tx_len]);
            }
        }
        if now.wrapping_sub(self.next_announce) < 0x8000_0000 {
            self.next_announce = now.wrapping_add(ANNOUNCE_MS);
            self.announce(K_IAM, BROADCAST);
        }
        for s in 1..255u8 {
            if bit(&self.known, s) && now.wrapping_sub(self.heard[s as usize]) > FORGET_MS {
                set_bit(&mut self.known, s, false);
            }
        }
    }

    fn dst_of_tx(&self) -> u8 {
        self.tx[21]
    }

    fn handle(&mut self, p: &[u8], now: u32) {
        if p.len() < HEADER || &p[0..3] != b"M9N" || p[3] != VERSION || p[4..20] != self.name || !self.is_on() {
            return;
        }
        let (src, dst, port, kind) = (p[20], p[21], p[22], p[23]);
        let seq = u16::from_be_bytes([p[24], p[25]]);
        let len = u16::from_be_bytes([p[26], p[27]]) as usize;
        if src == 0 || src == BROADCAST || p.len() < HEADER + len || len > MAX_DATA {
            return;
        }
        let data = &p[HEADER..HEADER + len];
        if dst != self.station && dst != BROADCAST {
            return;
        }
        if kind == K_HELLO || kind == K_IAM {
            let id = if len >= 4 { u32::from_be_bytes([data[0], data[1], data[2], data[3]]) } else { 0 };
            if src == self.station {
                if id != self.id {
                    // inna Maszyna ma nasz numer: niech też się dowie, potem wyłącz sieć
                    if let Some(l) = self.link.as_deref_mut() {
                        l.learn(src);
                    }
                    self.announce(K_IAM, src);
                    self.conflict = true;
                    self.busy = false;
                }
                return;
            }
            self.heard_from(src, now);
            if kind == K_HELLO {
                self.announce(K_IAM, src);
            }
            return;
        }
        if src == self.station {
            return;
        }
        self.heard_from(src, now);
        match kind {
            K_DATA => {
                if dst == BROADCAST {
                    if bit(&self.open, port) && self.in_count < INBOX {
                        self.enqueue(src, port, data);
                    }
                    return;
                }
                if !bit(&self.open, port) {
                    self.send_small(src, port, K_NAK, seq, &[1]);
                    return;
                }
                if bit(&self.seq_valid, src) && self.last_seq[src as usize] == seq {
                    self.send_small(src, port, K_ACK, seq, &[]); // powtórzenie – już przyjęty
                    return;
                }
                if self.in_count >= INBOX {
                    return; // brak miejsca – nadawca powtórzy
                }
                self.enqueue(src, port, data);
                self.last_seq[src as usize] = seq;
                set_bit(&mut self.seq_valid, src, true);
                self.send_small(src, port, K_ACK, seq, &[]);
            }
            K_ACK | K_NAK if self.busy && src == self.dst_of_tx() && seq == self.seq => {
                self.busy = false;
                self.set_result(if kind == K_ACK { NetResult::Ok } else { NetResult::Refused });
            }
            _ => {}
        }
    }

    fn heard_from(&mut self, src: u8, now: u32) {
        if let Some(l) = self.link.as_deref_mut() {
            l.learn(src);
        }
        self.heard[src as usize] = now;
        set_bit(&mut self.known, src, true);
    }

    fn enqueue(&mut self, src: u8, port: u8, data: &[u8]) {
        let i = (self.in_head + self.in_count) % INBOX;
        let slot = &mut self.inbox[i];
        slot.src = src;
        slot.port = port;
        slot.len = data.len() as u16;
        slot.data[..data.len()].copy_from_slice(data);
        self.in_count += 1;
    }
}
