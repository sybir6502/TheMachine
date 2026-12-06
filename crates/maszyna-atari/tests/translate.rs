//! Tłumaczenie 6502 -> 6809 dla Atari: przetłumaczony program na Maszynie z kartą
//! Atari daje te same klatki, ten sam stan przy każdym NMI i te same dostępy do
//! układów (cykl, adres, wartość) co emulator wzorcowy.

use maszyna_atari::asm6502::assemble;
use maszyna_atari::cart::Cart;
use maszyna_atari::compare::{compare, run_machine, run_reference, Input};
use maszyna_atari::Software;
use maszyna_nes::translate::Options;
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
    check_sw(&Software::cart(cart, maszyna_atari::os::rom()), frames, input, Options::default());
}

/// Jak [`check`], z podanym systemem operacyjnym i wskazówkami dla tłumacza.
fn check_sw(sw: &Software, frames: usize, input: &str, opts: Options) {
    let input = Input::parse(input).unwrap();
    let out = sw.translate(&opts).unwrap();
    let r = run_reference(sw, frames, &input, 44100);
    let m = run_machine(&out.disk, &monitor(), frames, &input, 44100, 1 << 40);
    assert!(m.error.is_none(), "{:?}", m.error);
    let rep = compare(&r, &m);
    if std::env::var("DIFFDBG").is_ok() {
        eprintln!("interpretowane: {} rozkazów, bloki {}, banki kodu {}, strony {}", m.interpreted, out.stats.leaders, out.stats.banks, out.stats.pages);
    }
    if !rep.identical() && std::env::var("DIFFDBG").is_ok() {
        for (f, (a, b)) in r.frames.iter().zip(&m.frames).enumerate() {
            let w = a.len() / 240;
            let rows: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).map(|i| i / w).collect();
            if !rows.is_empty() {
                eprintln!("klatka {f}: w={w} wiersze {:?}..{:?} ({})", rows.first(), rows.last(), rows.len());
            }
        }
    }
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
    check_sw(&Software::cart(None, maszyna_atari::os::altirra()), 90, "", Options::default());
}

/// Altirra BASIC pod AltirraOS: program wpisany z klawiatury i uruchomiony.
/// Wskazówki tłumacza (wykonane rozkazy, cele skoków, dostępy do układów)
/// pochodzą z przebiegu wzorcowego, jak w `atari2m translate`.
#[test]
fn altirra_basic() {
    let os = maszyna_atari::os::altirra();
    let input = r#"100:"10 FOR I=1 TO 3:PRINT I*I:NEXT I\nRUN\n""#;
    let frames = 420;
    let sw = Software::cart(Some(maszyna_atari::os::altirra_basic()), os);
    let opts = maszyna_atari::refatari::trace_hints(&sw, frames, &Input::parse(input).unwrap());
    check_sw(&sw, frames, input, opts);
}

/// Plik `.xex` ładowany z portu programu karty przez ładowarkę w AltirraOS:
/// segmenty, INITAD, RUNAD, CIO, kod samomodyfikujący się, joystick i dźwięk.
#[test]
fn xex_program() {
    let img = assemble(include_str!("../../../sw/atari/xexdemo.asm")).unwrap();
    let sw = Software::xex(&img.xex(), maszyna_atari::os::altirra()).unwrap();
    check_sw(&sw, 200, "100:14,150:08,170:00", Options::default());
}

/// Kod w RAM, który się zmienia: segment INIT pod `$2000` nadpisany potem przez
/// program główny (ta sama strona, inny kod), zmiana kodu zapisem przez wskaźnik
/// (strona traci zgodność z tłumaczeniem i wraca do niej) oraz procedura kopiowana
/// w czasie działania pod `$5000`.
#[test]
fn xex_changing_code() {
    let src = "
RUNAD   = $02E0
INITAD  = $02E2
RTCLOK  = $12
COLOR4  = $02C8
PTR     = $90
        .org $2000
first:  lda #$11                ; INIT: inny kod pod adresem programu głównego
        sta $0600
        ldx #0
@l:     txa
        sta $0700,x
        inx
        bne @l
        rts
        .org INITAD
        .word first
        .org $2000
main:   ldx #rtnend-rtn         ; kopia procedury pod $5000
@c:     lda rtn-1,x
        sta $5000-1,x
        dex
        bne @c
        lda #<[patch+1]
        sta PTR
        lda #>[patch+1]
        sta PTR+1
loop:   lda RTCLOK+2
@w:     cmp RTCLOK+2
        beq @w
        ; co 16 klatek zmiana stałej w rozkazie przez wskaźnik
        lda RTCLOK+2
        and #$0F
        bne @n
        ldy #0
        lda (PTR),y
        eor #$07
        sta (PTR),y
@n:
patch:  lda #$30
        sta COLOR4
        jsr $5000
        inc $0601
        jmp loop
rtn:    lda RTCLOK+2
        lsr a
        sta $0602
        rts
rtnend:
        .org RUNAD
        .word main
";
    let img = assemble(src).unwrap();
    let sw = Software::xex(&img.xex(), maszyna_atari::os::altirra()).unwrap();
    check_sw(&sw, 150, "", Options::default());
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

/// Obraz banku: bajty programu pod `org..org+size`, reszta `$FF` (`$9FFC` różne
/// od zera – system nie widzi drugiego kartridża); znaki (1 KB od `$9000`) zależne
/// od banku.
fn bank_image(src: &str, org: u16, size: usize, k: usize) -> Vec<u8> {
    let img = assemble(src).unwrap_or_else(|e| panic!("{e}"));
    let mut v: Vec<u8> = (0..size).map(|i| org as usize + i).map(|a| if img.used[a] { img.mem[a] } else { 0xFF }).collect();
    if org <= 0x9000 {
        for i in 0..0x400 {
            v[0x9000 - org as usize + i] = (i as u8).wrapping_mul(3 + 2 * k as u8) ^ (0x11 * (k as u8 + 1));
        }
    }
    v
}

/// Procedura banku `k` pod `$8000`: wiersz ekranu zależny od banku, wywołanie kodu
/// stałego (`$A000`), odczyt tablicy z okna.
fn bank_routine(k: usize) -> String {
    let row = 2 + k;
    format!(
        "SAVMSC = $58
        .org $8000
entry:  lda $80
        clc
        adc #{a}
        ldy #{r0}
@l:     sta (SAVMSC),y
        clc
        adc #1
        and #$3F
        iny
        cpy #{r1}
        bne @l
        jsr $A000
        lda tbl
        sta $0610,x
        rts
tbl:    .byte {t}
",
        a = k * 16 + 1,
        r0 = row * 40,
        r1 = row * 40 + 20,
        t = 0x30 + k * 7
    )
}

/// Wspólne: czekanie na klatkę i opóźnienie (~11 linii) między przełączeniami, żeby
/// znaki z różnych banków (DMA ANTIC-a z okna) trafiały na różne linie obrazu.
const BANK_COMMON: &str = "
RTCLOK  = $12
CHBAS   = $02F4
CTL     = $D500
";

/// Dane kartridża XEGS z `banks` bankami po 8 KB: kod stały w ostatnim banku
/// (`$A000`), kod i znaki w bankach 0-2, reszta – same dane (znaki); przełączanie
/// w środku klatki, przełączenie banku przez kod w oknie (dalszy ciąg w innym
/// banku pod następnym adresem), odczyt z banku `banks - 24` (bez kodu).
fn xegs_data(banks: usize) -> Vec<u8> {
    let fixed = format!(
        "{BANK_COMMON}
        .org $A000
fx_inc: inc $0600
        rts
start:  lda #$90
        sta CHBAS
loop:   lda RTCLOK+2
@w:     cmp RTCLOK+2
        beq @w
        ldx #0
@b:     stx CTL
        stx $81
        jsr $8000
        ldy #0
@d:     dey
        bne @d
        inx
        cpx #3
        bne @b
        lda #2
        sta CTL
        jsr $8020
        lda #{data}
        sta CTL
        lda $9000
        sta $0630
        inc $80
        jmp loop
init:   rts
        .org $BFFA
        .word start
        .byte 0, 4
        .word init
",
        data = banks.saturating_sub(24) & 0xFF
    );
    let mut data = Vec::new();
    for k in 0..banks - 1 {
        let mut src = if k < 3 { bank_routine(k) } else { String::from("        .org $8000\n        .byte 0\n") };
        if k == 2 {
            // przełącza na bank 1; następny rozkaz ($8025) pochodzi już z banku 1
            src.push_str("        .org $8020\n        lda #1\n        sta $D500\n        nop\n        rts\n");
        }
        if k == 1 {
            src.push_str("        .org $8025\n        inc $0601\n        lda $0601\n        sta $02C8\n        rts\n");
        }
        data.extend(bank_image(&src, 0x8000, 0x2000, k));
    }
    data.extend(bank_image(&fixed, 0xA000, 0x2000, banks - 1));
    data
}

/// Kartridż XEGS 32 KB (4 banki) i XEGS z wyłączaniem; bez wskazówek i ze
/// wskazówkami przebiegu wzorcowego (według banku).
#[test]
fn xegs_cartridge() {
    let data = xegs_data(4);
    for kind in [12, 33] {
        if let Ok(dir) = std::env::var("MASZYNA_ATARI_DUMP") {
            std::fs::write(format!("{dir}/xegs{kind}.car"), Cart::car_file(kind, &data)).unwrap();
        }
        let cart = Cart::parse(&Cart::car_file(kind, &data)).unwrap();
        let sw = Software::cart(Some(cart), maszyna_atari::os::altirra());
        check_sw(&sw, 60, "", Options::default());
        let hints = maszyna_atari::refatari::trace_hints(&sw, 60, &Input::default());
        assert!(hints.bank_hints.len() >= 3, "{:?}", hints.bank_hints.keys());
        check_sw(&sw, 60, "", hints);
    }
}

/// XEGS 512 KB (64 banki, kod w czterech): obrazy okna dla wszystkich banków,
/// Maszyna potrzebuje więcej niż 1 MB RAM.
#[test]
fn xegs_512k() {
    let cart = Cart::parse(&Cart::car_file(24, &xegs_data(64))).unwrap();
    let sw = Software::cart(Some(cart), maszyna_atari::os::altirra());
    let out = sw.translate(&Options::default()).unwrap();
    assert!(out.ram_kb > 1024, "{} KB", out.ram_kb);
    check_sw(&sw, 40, "", Options::default());
}

/// MegaCart 64 KB (4 banki po 16 KB w `$8000-$BFFF`): ten sam kod główny w każdym
/// banku (przełączanie z okna – dalszy ciąg w nowym banku), procedury i znaki
/// różne; procedura w RAM wyłącza kartridż, pisze i czyta RAM pod nim, włącza bank 1.
#[test]
fn megacart() {
    let main = format!(
        "{BANK_COMMON}
        .org $A000
fx_inc: inc $0600
        rts
start:  ldx #ramend-ramr-1
@c:     lda ramr,x
        sta $3000,x
        dex
        bpl @c
        lda #$90
        sta CHBAS
loop:   lda RTCLOK+2
@w:     cmp RTCLOK+2
        beq @w
        ldx #0
@b:     stx CTL
        stx $81
        jsr $8000
        ldy #0
@d:     dey
        bne @d
        inx
        cpx #4
        bne @b
        jsr $3000
        inc $80
        jmp loop
init:   rts
ramr:   lda #$80
        sta CTL
        lda $80
        sta $8123
        inc $8123
        lda $8123
        sta $0620
        ldy #240
        sta (SAVMSC),y
        lda #1
        sta CTL
        rts
ramend:
        .org $BFFA
        .word start
        .byte 0, 4
        .word init
"
    );
    let mut data = Vec::new();
    for k in 0..4 {
        let src = format!("{}\n{main}", bank_routine(k));
        data.extend(bank_image(&src, 0x8000, 0x4000, k));
    }
    let cart = Cart::parse(&Cart::car_file(28, &data)).unwrap();
    let sw = Software::cart(Some(cart), maszyna_atari::os::altirra());
    check_sw(&sw, 60, "", Options::default());
    let hints = maszyna_atari::refatari::trace_hints(&sw, 60, &Input::default());
    check_sw(&sw, 60, "", hints);
}
