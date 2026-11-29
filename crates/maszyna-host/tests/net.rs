//! Sieć: kilka Maszyn w jednym procesie wymienia pakiety przez prawdziwe UDP.

use maszyna_core::{Bus, Machine, NullDisk};
use maszyna_host::net::UdpLink;
use maszyna_host::term::ScriptTerminal;
use maszyna_host::MONITOR_ROM;
use std::net::Ipv4Addr;

const LOCAL: Ipv4Addr = Ipv4Addr::new(127, 255, 255, 255);
type M<'a> = Machine<'a, ScriptTerminal, NullDisk>;

fn run_all(ms: &mut [&mut M], ms_total: u64, mut until: impl FnMut(&mut [&mut M]) -> bool) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < ms_total as u128 {
        for m in ms.iter_mut() {
            m.run(20_000);
        }
        if until(ms) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    false
}

fn wr(m: &mut M, a: u16, v: u8) {
    m.sys.write(a, v)
}
fn rd(m: &mut M, a: u16) -> u8 {
    m.sys.read(a)
}

#[test]
fn two_stations_exchange_packets() {
    let port = 46810;
    let mut l1 = UdpLink::open(port, LOCAL).unwrap();
    let mut l2 = UdpLink::open(port, LOCAL).unwrap();
    let mut l3 = UdpLink::open(port, LOCAL).unwrap();
    let (mut r1, mut r2, mut r3) = (vec![0u8; 65536], vec![0u8; 65536], vec![0u8; 65536]);
    let mut m1 = Machine::new(&mut r1, MONITOR_ROM, ScriptTerminal::new(""), NullDisk, 2_000_000);
    let mut m2 = Machine::new(&mut r2, MONITOR_ROM, ScriptTerminal::new(""), NullDisk, 2_000_000);
    let mut m3 = Machine::new(&mut r3, MONITOR_ROM, ScriptTerminal::new(""), NullDisk, 2_000_000);
    m1.sys.net.attach(&mut l1, 11);
    m2.sys.net.attach(&mut l2, 22);
    m3.sys.net.attach(&mut l3, 33);
    for (m, n, net) in [(&mut m1, 1, "TEST"), (&mut m2, 2, "TEST"), (&mut m3, 3, "INNA")] {
        m.sys.nvram.set_station(n);
        m.sys.nvram.set_net_name(net.as_bytes());
    }
    // stacje 1 i 2 widzą się nawzajem, stacja 3 (inna sieć) – nie
    let ok = run_all(&mut [&mut m1, &mut m2, &mut m3], 3000, |ms| {
        ms[0].sys.net.station_table()[0] == 0b110 && ms[1].sys.net.station_table()[0] == 0b110
    });
    assert!(ok, "stacje się nie widzą");
    assert_eq!(m3.sys.net.station_table()[0], 0b1000);
    assert_eq!(rd(&mut m1, 0xFF7B), 1);

    // stacja 2 otwiera port 7, stacja 1 wysyła
    wr(&mut m2, 0xFF73, 7);
    wr(&mut m2, 0xFF70, 3);
    for (i, c) in b"Czesc!".iter().enumerate() {
        wr(&mut m1, 0x2000 + i as u16, *c);
    }
    let send = |m: &mut M, dst: u8, port: u8, len: u8| {
        wr(m, 0xFF72, dst);
        wr(m, 0xFF73, port);
        wr(m, 0xFF74, 0x20);
        wr(m, 0xFF75, 0x00);
        wr(m, 0xFF76, 0);
        wr(m, 0xFF77, len);
        wr(m, 0xFF70, 1);
    };
    send(&mut m1, 2, 7, 6);
    assert!(run_all(&mut [&mut m1, &mut m2], 2000, |ms| rd(ms[0], 0xFF70) & 0x80 == 0));
    assert_eq!(rd(&mut m1, 0xFF71), 0, "wynik wysyłania");
    assert_eq!(rd(&mut m2, 0xFF70) & 0x40, 0x40, "pakiet czeka");
    wr(&mut m2, 0xFF74, 0x30);
    wr(&mut m2, 0xFF75, 0x00);
    wr(&mut m2, 0xFF70, 2);
    assert_eq!((rd(&mut m2, 0xFF71), rd(&mut m2, 0xFF78), rd(&mut m2, 0xFF79), rd(&mut m2, 0xFF77)), (0, 1, 7, 6));
    let got: Vec<u8> = (0..6).map(|i| rd(&mut m2, 0x3000 + i)).collect();
    assert_eq!(&got, b"Czesc!");

    // port zamknięty -> odmowa; nieznana stacja; stacja nie odpowiada
    send(&mut m1, 2, 8, 6);
    assert!(run_all(&mut [&mut m1, &mut m2], 2000, |ms| rd(ms[0], 0xFF70) & 0x80 == 0));
    assert_eq!(rd(&mut m1, 0xFF71), 2);
    send(&mut m1, 9, 7, 6);
    assert_eq!(rd(&mut m1, 0xFF71), 3);
    send(&mut m1, 2, 7, 6);
    let t = std::time::Instant::now();
    assert!(run_all(&mut [&mut m1], 3000, |ms| rd(ms[0], 0xFF70) & 0x80 == 0)); // m2 milczy
    assert_eq!(rd(&mut m1, 0xFF71), 1);
    assert!(t.elapsed().as_millis() >= 700, "4 próby po 200 ms");
    // pakiet, który jednak dotarł (bez potwierdzeń), jest w skrzynce stacji 2 tylko raz
    run_all(&mut [&mut m2], 100, |_| false);
    assert_eq!(rd(&mut m2, 0xFF7C), 1);

    // rozgłoszenie do wszystkich z otwartym portem
    send(&mut m1, 255, 7, 6);
    assert_eq!(rd(&mut m1, 0xFF71), 0);
    assert!(run_all(&mut [&mut m1, &mut m2], 1000, |ms| rd(ms[1], 0xFF7C) == 2));
}

#[test]
fn duplicate_station_numbers_detected() {
    let port = 46811;
    let mut l1 = UdpLink::open(port, LOCAL).unwrap();
    let mut l2 = UdpLink::open(port, LOCAL).unwrap();
    let (mut r1, mut r2) = (vec![0u8; 65536], vec![0u8; 65536]);
    let mut m1 = Machine::new(&mut r1, MONITOR_ROM, ScriptTerminal::new(""), NullDisk, 2_000_000);
    let mut m2 = Machine::new(&mut r2, MONITOR_ROM, ScriptTerminal::new(""), NullDisk, 2_000_000);
    m1.sys.net.attach(&mut l1, 11);
    m2.sys.net.attach(&mut l2, 22);
    for m in [&mut m1, &mut m2] {
        m.sys.nvram.set_station(5);
        m.sys.nvram.set_net_name(b"DOM");
    }
    assert!(run_all(&mut [&mut m1, &mut m2], 3000, |ms| ms[0].sys.net.conflict() && ms[1].sys.net.conflict()));
    assert_eq!(rd(&mut m1, 0xFF70) & 0x30, 0x10, "konflikt, sieć wyłączona");
    assert_eq!(rd(&mut m1, 0xFF7B), 0);
    // zmiana numeru usuwa konflikt
    m2.sys.nvram.set_station(6);
    assert!(run_all(&mut [&mut m1, &mut m2], 3000, |ms| !ms[1].sys.net.conflict() && ms[1].sys.net.is_on()));
}

#[test]
fn basic_chat_between_two_machines() {
    use maszyna_core::RamDisk;
    use maszyna_host::disk::boot_image;
    type B<'a> = Machine<'a, ScriptTerminal, RamDisk<'a>>;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let a = maszyna_asm::assemble_file(&root.join("sw/basic.asm")).unwrap();
    let (lo, hi) = a.range().unwrap();
    let basic = a.image(lo, hi, 0);
    let chat = std::fs::read_to_string(root.join("sw/czat.bas")).unwrap().replace('\n', "\r");
    let port = 46812;
    let mut l1 = UdpLink::open(port, LOCAL).unwrap();
    let mut l2 = UdpLink::open(port, LOCAL).unwrap();
    let (mut d1, mut d2) = (boot_image(&basic, 0x1000, 0x1000, 512).unwrap(), boot_image(&basic, 0x1000, 0x1000, 512).unwrap());
    let (mut r1, mut r2) = (vec![0u8; 512 * 1024], vec![0u8; 512 * 1024]);
    let start = |n: u8| format!("B\rPRINT NET(0)\rSTATION {n},\"test\"\r{chat}RUN\r");
    let mut m1: B = Machine::new(&mut r1, MONITOR_ROM, ScriptTerminal::new(&start(1)), RamDisk { data: &mut d1 }, 2_000_000);
    let mut m2: B = Machine::new(&mut r2, MONITOR_ROM, ScriptTerminal::new(&start(2)), RamDisk { data: &mut d2 }, 2_000_000);
    m1.sys.net.attach(&mut l1, 1);
    m2.sys.net.attach(&mut l2, 2);
    let out = |m: &B| m.sys.terminal.host.output_text();
    let step = |m1: &mut B, m2: &mut B, what: &str, cond: &dyn Fn(&B, &B) -> bool| {
        let t = std::time::Instant::now();
        while !cond(m1, m2) {
            assert!(t.elapsed().as_secs() < 10, "{what}\n--- 1:\n{}\n--- 2:\n{}", out(m1), out(m2));
            m1.run(40_000);
            m2.run(40_000);
        }
    };
    step(&mut m1, &mut m2, "start czatu", &|a, b| {
        out(a).contains("wszystkich)?") && out(b).contains("wszystkich)?") && a.sys.net.is_on() && b.sys.net.is_on()
    });
    assert!(out(&m1).contains("PRINT NET(0)\r\n0\r\n"), "{}", out(&m1));
    assert_eq!(m1.sys.nvram.net_name(), b"TEST");
    // poczekaj, aż stacje się poznają
    step(&mut m1, &mut m2, "ogloszenia", &|a, b| a.sys.net.is_on() && b.sys.net.is_on());
    let t = std::time::Instant::now();
    while t.elapsed().as_millis() < 300 {
        m1.run(20_000);
        m2.run(20_000);
    }
    m1.sys.terminal.host.input.extend(b"2\rCzesc od jedynki\r");
    m2.sys.terminal.host.input.extend(b"1\r");
    step(&mut m1, &mut m2, "wiadomosc 1->2", &|_, b| out(b).contains("[1] Czesc od jedynki"));
    // wiadomość przychodzi, gdy stacja 1 jest w trakcie pisania
    m1.sys.terminal.host.input.extend(b"abc");
    step(&mut m1, &mut m2, "pisanie", &|a, _| out(a).ends_with("abc"));
    m2.sys.terminal.host.input.extend(b"Witaj\r");
    step(&mut m1, &mut m2, "wiadomosc 2->1", &|a, _| out(a).contains("abc\r\n[2] Witaj\r\nabc"));
    m1.sys.terminal.host.input.extend(b"\x08d\r\r");
    step(&mut m1, &mut m2, "koniec 1", &|a, b| out(a).contains("\nKoniec czatu.\r") && out(b).contains("[1] abd"));
    // stacja 1 zamknęła czat: wiadomość do niej jest odrzucana
    m2.sys.terminal.host.input.extend(b"halo\r\r");
    step(&mut m1, &mut m2, "odmowa", &|_, b| out(b).contains("\nKoniec czatu.\r"));
    assert!(out(&m2).contains("?stacja 1 nie ma otwartego czatu"), "{}", out(&m2));
}
