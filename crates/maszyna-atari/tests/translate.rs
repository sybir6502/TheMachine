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
    check_os(cart, maszyna_atari::os::rom(), frames, input, Options::default());
}

/// Jak [`check`], z podanym systemem operacyjnym i wskazówkami dla tłumacza.
fn check_os(cart: Option<Cart>, os: &'static [u8], frames: usize, input: &str, mut opts: Options) {
    let input = Input::parse(input).unwrap();
    opts.entries.extend(maszyna_atari::os::entries(os));
    let (data, base) = cart.as_ref().map_or((&[][..], 0xA000), |c| (&c.data[..], c.base));
    let out = translate_atari(data, base, os, &opts).unwrap();
    let r = run_reference(cart, os, frames, &input, 44100);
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

/// Kartridż 16 KB (`$8000-$BFFF`): display lista i tekst w dolnej połówce
/// (czytane przez DMA ANTIC-a prosto z kartridża), kod w obu połówkach.
#[test]
fn cartridge_16k() {
    let src = "
SDLSTL  = $0230
COLOR1  = $02C5
COLOR2  = $02C6
        .org $8000
dl:     .byte $70, $70, $70, $42
        .word text
        .byte $02, $02, $41
        .word dl
text:   .byte $28, $25, $2C, $2C, $2F, $00, $11, $16, $2B
        .ds 111
low:    inc $0400
        lda $0400
        and #$0F
        sta COLOR2
        rts
        .org $A000
start:  lda #<dl
        sta SDLSTL
        lda #>dl
        sta SDLSTL+1
        lda #$0E
        sta COLOR1
@lp:    lda $14
@w:     cmp $14
        beq @w
        jsr low
        ldx $0400
        stx $0401
        jmp @lp
init:   rts
        .org $BFFA
        .word start
        .byte 0, 4
        .word init
";
    let img = assemble(src).unwrap();
    let cart = Cart::parse(&img.range(0x8000, 0xC000)).unwrap();
    assert_eq!(cart.base, 0x8000);
    check(Some(cart), 60, "");
}

/// AltirraOS bez kartridża (ekran edytora, „READY” z DOS-a nie ma).
#[test]
fn altirra_os() {
    check_os(None, maszyna_atari::os::altirra(), 90, "", Options::default());
}

/// Altirra BASIC pod AltirraOS: program wpisany z klawiatury i uruchomiony.
/// Wskazówki tłumacza (wykonane rozkazy, cele skoków, dostępy do układów)
/// pochodzą z przebiegu wzorcowego, jak w `atari2m translate`.
#[test]
fn altirra_basic() {
    let os = maszyna_atari::os::altirra();
    let input = r#"100:"10 FOR I=1 TO 3:PRINT I*I:NEXT I\nRUN\n""#;
    let frames = 420;
    let cart = maszyna_atari::os::altirra_basic();
    let opts = maszyna_atari::refatari::trace_hints(Some(cart.clone()), os, frames, &Input::parse(input).unwrap());
    check_os(Some(cart), os, frames, input, opts);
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
