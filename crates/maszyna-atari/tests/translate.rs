//! Tłumaczenie 6502 -> 6809 dla Atari: przetłumaczony program na Maszynie z kartą
//! Atari daje te same klatki, ten sam stan przy każdym NMI i te same dostępy do
//! układów (cykl, adres, wartość) co emulator wzorcowy.

use maszyna_atari::asm6502::assemble;
use maszyna_atari::cart::Cart;
use maszyna_atari::compare::{compare, run_machine, run_reference, Input};
use maszyna_nes::translate::{translate_atari, Options};
use std::path::PathBuf;

fn monitor() -> Vec<u8> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mon = maszyna_asm::assemble_file(&root.join("rom/monitor.asm")).unwrap_or_else(|e| panic!("{e:?}"));
    mon.image(0xE000, 0xFFFF, 0xFF)
}

fn cart8(src: &str) -> Cart {
    let img = assemble(src).unwrap();
    Cart::parse(&img.range(0xA000, 0xC000)).unwrap()
}

/// Tłumaczy, uruchamia oba przebiegi i sprawdza zgodność.
fn check(cart: Option<Cart>, frames: usize, input: &str) {
    let input = Input::parse(input).unwrap();
    let mut opts = Options::default();
    opts.entries.extend(maszyna_atari::os::entries());
    let (data, base) = cart.as_ref().map_or((&[][..], 0xA000), |c| (&c.data[..], c.base));
    let out = translate_atari(data, base, maszyna_atari::os::rom(), &opts).unwrap();
    let r = run_reference(cart, frames, &input, 44100);
    let m = run_machine(&out.disk, &monitor(), frames, &input, 44100, 1 << 40);
    assert!(m.error.is_none(), "{:?}", m.error);
    let rep = compare(&r, &m);
    assert!(rep.identical(), "{}", rep.text);
    assert_eq!(rep.frames_compared, frames);
}

#[test]
fn os_without_cartridge() {
    check(None, 120, "");
}

#[test]
fn demo_cartridge() {
    let src = include_str!("../../../sw/atari/demo.asm");
    check(Some(cart8(src)), 300, "100:18,130:0a,160:00,200:10,210:00");
}

/// ADC/SBC w trybie dziesiętnym: znany stan D (po SED/CLD w tym samym bloku)
/// i nieznany (podprogram wołany raz z D=1, raz z D=0), wszystkie przeniesienia.
#[test]
fn decimal_mode() {
    let src = "
        .org $A000
start:  ldx #0
        ldy #0
@lp:    sed
        txa
        clc
        adc tab,y
        sta $0400,x     ; dziesiętnie, C=0
        sec
        txa
        sbc tab,y
        sta $0500,x     ; dziesiętnie, C=1
        php
        pla
        sta $0600,x     ; znaczniki
        jsr both        ; D=1
        sta $0700,x
        cld
        jsr both        ; D=0
        sta $0300,x
        iny
        cpy #6
        bne @n
        ldy #0
@n:     inx
        bne @lp
@l:     jmp @l
both:   adc tab,y
        php
        sbc #$27
        sta $00F0
        pla
        eor $00F0
        rts
tab:    .byte $00, $01, $09, $50, $99, $3A
init:   rts
        .org $BFFA
        .word start
        .byte 0, 4
        .word init
";
    check(Some(cart8(src)), 40, "");
}
