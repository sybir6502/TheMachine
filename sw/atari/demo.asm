; DEMO - testowy kartridż Atari 800 (8 KB, $A000-$BFFF) dla Maszyny.
; Sprawdza: display listę (tryby 7, D i 2), paski kolorów z przerwania DLI
; i WSYNC, gracza sterowanego joystickiem, kolizje gracza z polem gry, dźwięk
; POKEY, RANDOM, wynik liczony w trybie dziesiętnym i procedurę VBI
; zainstalowaną przez SETVBV.
;
; Asemblacja: asembler 6502 z crate maszyna-atari (atari2m asm demo.asm).

COLPM0  = $D012
COLBK   = $D01A
HPOSP0  = $D000
P0PF    = $D004
HITCLR  = $D01E
GRACTL  = $D01D
AUDF1   = $D200
AUDC1   = $D201
AUDCTL  = $D208
RANDOM  = $D20A
WSYNC   = $D40A
PMBASE  = $D407
NMIEN   = $D40E

VDSLST  = $0200
SDMCTL  = $022F
SDLSTL  = $0230
GPRIOR  = $026F
STICK0  = $0278
STRIG0  = $0284
PCOLR0  = $02C0
COLOR0  = $02C4
COLOR1  = $02C5
COLOR4  = $02C8
SETVBV  = $E45C
XITVBV  = $E462

; zmienne (strona zerowa)
PX      = $80                   ; pozycja gracza
PY      = $81
SCORE   = $82                   ; 3 bajty BCD (od najstarszego)
SND     = $85                   ; głośność dźwięku
HITS    = $86
PTR     = $88

; pamięć obrazu
TITLE   = $3000                 ; tryb 7: 20 znaków
TEXT    = $3020                 ; tryb 2: 2 × 40 znaków
GFX     = $3100                 ; tryb D: 40 linii × 40 bajtów
PM      = $4000                 ; gracze i pociski (podwójna rozdzielczość)
P0      = PM + $200

        .org $A000
start:  lda #0
        sta SDMCTL
        sta NMIEN
        ; tytuł i tekst (ASCII -> kody wewnętrzne)
        ldx #0
@t:     lda titlestr,x
        sec
        sbc #32
        cpx #8
        bcc @t1
        ora #$40                ; druga część napisu w kolorze PF1
@t1:    sta TITLE,x
        inx
        cpx #20
        bne @t
        ldx #0
@x:     lda textstr,x
        sec
        sbc #32
        sta TEXT,x
        inx
        cpx #80
        bne @x
        ; grafika: gwiazdy z RANDOM, na dole ściana (PF2)
        lda #<GFX
        sta PTR
        lda #>GFX
        sta PTR+1
        ldx #40
@g0:    ldy #39
@g1:    lda RANDOM
        and RANDOM
        and RANDOM
        and #$55                ; tylko kolor PF0
        cpx #6
        bcs @g2
        lda #$AA                ; dolne linie: PF1
        cpx #3
        bcs @g2
        lda #$FF                ; ściana: PF2
@g2:    sta (PTR),y
        dey
        bpl @g1
        lda PTR
        clc
        adc #40
        sta PTR
        bcc @g3
        inc PTR+1
@g3:    dex
        bne @g0
        ; gracz 0: czyszczenie obszaru
        lda #0
        ldx #0
@p:     sta P0-$100,x
        sta P0,x
        inx
        bne @p
        lda #100
        sta PX
        lda #50
        sta PY
        lda #0
        sta SCORE
        sta SCORE+1
        sta SCORE+2
        sta SND
        sta HITS
        lda #>PM
        sta PMBASE
        lda #3
        sta GRACTL
        lda #1
        sta GPRIOR
        lda #$1A
        sta PCOLR0
        lda #$C6
        sta COLOR0
        lda #$1E
        sta COLOR1
        lda #$86
        sta COLOR0+2
        ; display lista, DLI, VBI
        lda #<dlist
        sta SDLSTL
        lda #>dlist
        sta SDLSTL+1
        lda #<dli
        sta VDSLST
        lda #>dli
        sta VDSLST+1
        lda #7
        ldx #>vbi
        ldy #<vbi
        jsr SETVBV
        lda #$2E                ; DL, normalna szerokość, gracze i pociski
        sta SDMCTL
        lda #$C0                ; DLI + VBI
        sta NMIEN
@l:     jmp @l

; paski kolorów tła: 16 linii, każda po WSYNC
dli:    pha
        txa
        pha
        ldx #0
@d:     lda bars,x
        sta WSYNC
        sta COLBK
        inx
        cpx #16
        bne @d
        lda #0
        sta WSYNC
        sta COLBK
        pla
        tax
        pla
        rti

; VBI (odroczone): joystick, gracz, wynik, kolizje, dźwięk
vbi:    lda STICK0
        lsr a                   ; b0 = góra (0 = wychylony)
        bcs @n1
        dec PY
@n1:    lsr a
        bcs @n2
        inc PY
@n2:    lsr a
        bcs @n3
        dec PX
@n3:    lsr a
        bcs @n4
        inc PX
@n4:    lda STICK0
        cmp #15
        beq @still
        sed                     ; ruch: wynik + 1 (BCD)
        clc
        lda SCORE+2
        adc #1
        sta SCORE+2
        lda SCORE+1
        adc #0
        sta SCORE+1
        lda SCORE
        adc #0
        sta SCORE
        cld
@still: lda STRIG0
        bne @nf
        lda #15
        sta SND
        lda PCOLR0
        clc
        adc #$20
        sta PCOLR0
@nf:    lda PX
        sta HPOSP0
        ; gracz: 8 linii od PY
        ldx PY
        dex
        lda #0
        sta P0,x
        ldy #0
@s:     inx
        lda shape,y
        sta P0,x
        iny
        cpy #8
        bne @s
        inx
        lda #0
        sta P0,x
        ; wynik: 6 cyfr w drugiej linii tekstu (kolumna 9)
        ldx #0
        ldy #0
@w:     lda SCORE,x
        lsr a
        lsr a
        lsr a
        lsr a
        ora #$10
        sta TEXT+49,y
        iny
        lda SCORE,x
        and #15
        ora #$10
        sta TEXT+49,y
        iny
        inx
        cpx #3
        bne @w
        ; kolizja z polem gry: ramka miga
        lda P0PF
        beq @nc
        inc HITS
        lda #$34
        sta COLOR4
        bne @c2
@nc:    lda #0
        sta COLOR4
@c2:    sta HITCLR
        ; dźwięk
        lda #60
        sta AUDF1
        lda SND
        ora #$A0
        sta AUDC1
        lda SND
        beq @q
        dec SND
@q:     jmp XITVBV

shape:  .byte $3C, $7E, $DB, $FF, $FF, $DB, $66, $3C
bars:   .byte $12, $14, $16, $18, $1A, $1C, $1E, $1C, $1A, $18, $16, $14, $12, $42, $44, $46
titlestr: .byte "MASZYNA ATARI 800   "
textstr: .byte "  JOYSTICK: RUCH, PRZYCISK: DZWIEK      "
        .byte "  WYNIK:                                "

dlist:  .byte $70, $70, $70
        .byte $47, <TITLE, >TITLE
        .byte $F0                       ; 8 pustych linii z DLI na końcu
        .byte $4D, <GFX, >GFX
        .byte $0D, $0D, $0D, $0D, $0D, $0D, $0D, $0D, $0D
        .byte $0D, $0D, $0D, $0D, $0D, $0D, $0D, $0D, $0D, $0D
        .byte $0D, $0D, $0D, $0D, $0D, $0D, $0D, $0D, $0D, $0D
        .byte $0D, $0D, $0D, $0D, $0D, $0D, $0D, $0D, $0D, $0D
        .byte $70
        .byte $42, <TEXT, >TEXT
        .byte $02
        .byte $41, <dlist, >dlist

init:   rts

        .org $BFFA
        .word start
        .byte 0, 4
        .word init
