//! Sieć Maszyn na PC: pakiety UDP.
//!
//! Każda Maszyna ma dwa gniazda:
//! * gniazdo rozgłoszeń na wspólnym porcie (domyślnie 6809, z SO_REUSEADDR, więc kilka
//!   Maszyn na jednym komputerze słucha naraz) – odbiera pakiety „do wszystkich”;
//! * własne gniazdo na losowym porcie – wysyła wszystko i odbiera pakiety do siebie.
//!
//! Adres stacji (IP i port jej własnego gniazda) poznajemy z odebranych pakietów.

use maszyna_core::devices::net::MAX_PACKET;
use maszyna_core::NetLink;
use socket2::{Domain, Protocol, Socket, Type};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::Instant;

pub const DEFAULT_PORT: u16 = 6809;

pub struct UdpLink {
    bcast_sock: UdpSocket,
    sock: UdpSocket,
    bcast: SocketAddr,
    stations: Vec<Option<SocketAddr>>,
    last_from: Option<SocketAddr>,
    start: Instant,
}

impl UdpLink {
    /// `port` – wspólny port sieci; `bcast` – adres rozgłoszeniowy
    /// (domyślnie 255.255.255.255; na jednym komputerze wystarczy 127.255.255.255).
    pub fn open(port: u16, bcast: Ipv4Addr) -> std::io::Result<UdpLink> {
        let b = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        b.set_reuse_address(true)?;
        b.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into())?;
        b.set_nonblocking(true)?;
        let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        sock.set_broadcast(true)?;
        sock.set_nonblocking(true)?;
        Ok(UdpLink {
            bcast_sock: b.into(),
            sock,
            bcast: SocketAddrV4::new(bcast, port).into(),
            stations: vec![None; 256],
            last_from: None,
            start: Instant::now(),
        })
    }

    /// Losowy identyfikator Maszyny (do wykrywania dwóch stacji o tym samym numerze).
    pub fn random_id() -> u32 {
        use std::hash::{BuildHasher, Hasher};
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        h.write_u32(std::process::id());
        h.finish() as u32 | 1
    }

    /// Adres, pod którym znana jest stacja.
    pub fn address(&self, station: u8) -> Option<SocketAddr> {
        self.stations[station as usize]
    }
}

impl NetLink for UdpLink {
    fn now_ms(&mut self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }

    fn send(&mut self, station: u8, packet: &[u8]) -> bool {
        let to = if station == 255 { Some(self.bcast) } else { self.stations[station as usize] };
        match to {
            Some(a) => {
                let _ = self.sock.send_to(packet, a);
                true
            }
            None => false,
        }
    }

    fn recv(&mut self, buf: &mut [u8; MAX_PACKET]) -> Option<usize> {
        for s in [&self.sock, &self.bcast_sock] {
            if let Ok((n, from)) = s.recv_from(buf) {
                self.last_from = Some(from);
                return Some(n);
            }
        }
        None
    }

    fn learn(&mut self, station: u8) {
        if let Some(a) = self.last_from {
            self.stations[station as usize] = Some(a);
        }
    }
}
