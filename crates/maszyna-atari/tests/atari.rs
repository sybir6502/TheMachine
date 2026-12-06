//! Testy wzorcowego Atari 800: system operacyjny Maszyny, kartridż testowy
//! (`sw/atari/demo.asm`), tryb dziesiętny 6502 i pliki `.car`.

use maszyna_atari::asm6502::assemble;
use maszyna_atari::cart::Cart;
use maszyna_atari::refatari::RefAtari;
use maszyna_core::devices::atari::Controls;

const DEMO: &str = include_str!("../../../sw/atari/demo.asm");

/// Kartridż 8 KB z programu (kod od `$A000`, nagłówek pod `$BFFA`).
fn cart8(src: &str) -> Cart {
    let img = assemble(src).unwrap();
    Cart::parse(&img.range(0xA000, 0xC000)).unwrap()
}

/// Tekst w kodach wewnętrznych Atari (ASCII 32-95 → 0-63).
fn internal(s: &str) -> Vec<u8> {
    s.bytes().map(|b| b - 32).collect()
}

fn run(a: &mut RefAtari, frames: u32) {
    for _ in 0..frames {
        assert!(a.run_frame(), "procesor zatrzymany: {:?}", a.cpu.halted);
    }
}

#[test]
fn os_without_cartridge_shows_message() {
    let mut a = RefAtari::new(None);
    run(&mut a, 100);
    // ekran GR.0 tuż pod RAMTOP ($C0 bez kartridża)
    assert_eq!(a.bus.ram[0x6A], 0xC0);
    let scr = &a.bus.ram[0xBC40..0xBC40 + 40];
    let msg = internal("MASZYNA 6809 - ATARI: BRAK KARTRIDZA");
    assert_eq!(&scr[..msg.len()], &msg[..]);
    assert_eq!(a.bus.card.antic.dlist, 0xBC00);
    // tło PF2 na całym obszarze tekstu, napis jaśniejszy
    let f = &a.bus.card.frame;
    assert!(f.iter().filter(|&&c| c != 0).count() > 50_000);
}

#[test]
fn cpu_decimal_mode() {
    let src = "
        .org $A000
start:  sed
        clc
        lda #$19
        adc #$28
        sta $0600       ; 47
        lda #$99
        adc #$01
        sta $0601       ; 00, C=1
        lda #0
        rol a
        sta $0602
        sec
        lda #$40
        sbc #$01
        sta $0603       ; 39
        clc
        lda #$19
        cld
        adc #$28
        sta $0604       ; binarnie: 41
@l:     jmp @l
init:   rts
        .org $BFFA
        .word start
        .byte 0, 4
        .word init
";
    let mut a = RefAtari::new(Some(cart8(src)));
    run(&mut a, 60);
    assert_eq!(&a.bus.ram[0x600..0x605], &[0x47, 0x00, 0x01, 0x39, 0x41]);
}

#[test]
fn car_files() {
    let mut car = b"CART".to_vec();
    car.extend(1u32.to_be_bytes());
    car.extend([0; 8]);
    car.extend(vec![0xEA; 8192]);
    let c = Cart::parse(&car).unwrap();
    assert_eq!((c.base, c.get(0xA000), c.get(0x9FFF)), (0xA000, Some(0xEA), None));
    let raw16 = vec![1u8; 16384];
    assert_eq!(Cart::parse(&raw16).unwrap().base, 0x8000);
    car[7] = 2; // typ 16 KB z danymi 8 KB
    assert!(Cart::parse(&car).is_err());
    car[7] = 13; // XEGS – jeszcze nie
    assert!(Cart::parse(&car).unwrap_err().contains("typu 13"));
    assert!(Cart::parse(&[0; 100]).is_err());
}

#[test]
fn assembler_rejects_case_clash() {
    let e = assemble("TEXT = $3000\ntext: .byte 1\n").err().unwrap();
    assert!(e.contains("dwa razy"), "{e}");
}

#[test]
fn demo_cartridge() {
    let mut a = RefAtari::with_sample_rate(Some(cart8(DEMO)), 44100);
    // system czyści pamięć przez ok. 60 klatek, potem startuje kartridż
    run(&mut a, 90);
    let ram = |a: &RefAtari, i: usize| a.bus.ram[i];
    // tytuł (część w kolorze PF1 z bitem 6) i tekst
    let title: Vec<u8> = a.bus.ram[0x3000..0x3007].to_vec();
    assert_eq!(title, internal("MASZYNA"));
    assert_eq!(&a.bus.ram[0x3022..0x302A], &internal("JOYSTICK")[..]);
    assert_eq!(a.bus.ram[0x3008], b'A' - 32 + 0x40);
    assert_eq!(a.bus.card.antic.dlist, assemble(DEMO).unwrap().sym("dlist"));
    // paski DLI: w pustej linii pod tytułem kilka różnych kolorów tła
    let f = &a.bus.card.frame;
    let w = maszyna_core::devices::atari::WIDTH;
    let mut bars: Vec<u8> = (0..240).map(|y| f[y * w + 200]).collect();
    bars.dedup();
    assert!(bars.len() >= 8, "za mało pasków: {bars:02X?}");

    // ruch w prawo: PX rośnie, wynik BCD rośnie o 1 na klatkę ruchu
    let (px0, score0) = (ram(&a, 0x80), ram(&a, 0x84));
    assert_eq!(score0, 0);
    a.set_controls(Controls { sticks: 8, ..Default::default() });
    run(&mut a, 12);
    a.set_controls(Controls::default());
    run(&mut a, 2);
    assert!(ram(&a, 0x80) > px0 + 8, "PX {} -> {}", px0, ram(&a, 0x80));
    let s = ram(&a, 0x84);
    assert!(s & 0x0F <= 9 && s >> 4 <= 9 && s >= 0x10, "wynik nie w BCD: {s:02X}");
    // wynik na ekranie: cyfry z kodami $10-$19 od kolumny 9 drugiej linii
    let digits = &a.bus.ram[0x3020 + 49..0x3020 + 55];
    assert_eq!(digits[4], 0x10 + (s >> 4));
    assert_eq!(digits[5], 0x10 + (s & 15));

    // przycisk: dźwięk POKEY
    let mut buf = vec![0i16; 4096];
    a.bus.card.pokey.read_samples(&mut buf);
    let quiet = buf.iter().filter(|&&v| v != 0).count();
    a.set_controls(Controls { trig: 1, ..Default::default() });
    run(&mut a, 3);
    a.set_controls(Controls::default());
    let n = a.bus.card.pokey.read_samples(&mut buf);
    let loud = buf[..n].windows(2).filter(|w| w[0] != w[1]).count();
    assert!(n > 1000 && loud > 20, "brak dźwięku (n={n}, zmiany={loud}, cisza={quiet})");

    // w dół aż do ściany: kolizja gracza z polem gry
    a.set_controls(Controls { sticks: 2, ..Default::default() });
    run(&mut a, 150);
    assert!(ram(&a, 0x86) > 0, "brak kolizji (PY={})", ram(&a, 0x81));
}
