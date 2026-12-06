; System operacyjny Maszyny dla kartridży Atari 800 (zamiennik ROM-u Atari,
; tylko to, czego potrzebują gry na kartridżach): start i test pamięci, przerwania
; VBI (rejestry-cienie, zegar, joysticki) i IRQ (klawiatura, timery), tablica
; skoków systemu pod $E450, ekran tekstowy 40x24, znaki pod $E000.
; Nie ma: obsługi urządzeń (CIO, SIO – zwracają błąd), edytora ekranu,
; arytmetyki zmiennoprzecinkowej ($D800).

; układy
COLPM0  = $D012
PRIOR   = $D01B
CONSOL  = $D01F
TRIG0   = $D010
TRIG1   = $D011
POT0    = $D200
AUDCTL  = $D208
KBCODE  = $D209
IRQEN   = $D20E
IRQST   = $D20E
SKCTL   = $D20F
POTGO   = $D20B
PORTA   = $D300
PORTB   = $D301
PACTL   = $D302
PBCTL   = $D303
DMACTL  = $D400
CHACTL  = $D401
DLISTL  = $D402
DLISTH  = $D403
CHBASE  = $D409
NMIEN   = $D40E
NMIST   = $D40F
NMIRES  = $D40F

; zmienne systemu
PTR     = $00
POKMSK  = $10
BRKKEY  = $11
RTCLOK  = $12
CRITIC  = $42
ATRACT  = $4D
SAVMSC  = $58
RAMTOP  = $6A
VDSLST  = $0200
VKEYBD  = $0208
VTIMR1  = $0210
VTIMR2  = $0212
VTIMR4  = $0214
VIMIRQ  = $0216
VBREAK  = $0206
CDTMV1  = $0218
VVBLKI  = $0222
VVBLKD  = $0224
CDTMA1  = $0226
INTEMP  = $022D
SDMCTL  = $022F
SDLSTL  = $0230
GPRIOR  = $026F
PADDL0  = $0270
STICK0  = $0278
STRIG0  = $0284
PCOLR0  = $02C0
COLOR0  = $02C4
RAMSIZ  = $02E4
CHACT   = $02F3
CHBAS   = $02F4
CH      = $02FC

; kartridż
CARTCS  = $BFFA
CART    = $BFFC
CARTFG  = $BFFD
CARTAD  = $BFFE

        .org $E450
DISKIV: jmp nothing
DSKINV: jmp sioerr
CIOV:   jmp cioerr
SIOV:   jmp sioerr
SETVBV: jmp vbiset
SYSVBV: jmp vbisys
XITVBV: jmp vbiexit
SIOINV: jmp nothing
SENDEV: jmp nothing
INTINV: jmp nothing
CIOINV: jmp nothing
BLKBDV: jmp nothing
WARMSV: jmp reset
COLDSV: jmp reset
RBLOKV: jmp nothing
CSOPIV: jmp nothing

        .org $E480
reset:  sei
        cld
        ldx #$FF
        txs
        ; układy: zera
        lda #0
        ldx #$0F
@hw:    sta $D000,x
        sta $D010,x
        sta $D200,x
        sta $D400,x
        dex
        bpl @hw
        lda #3
        sta SKCTL
        lda #0
        sta PACTL               ; porty PIA: wejścia
        sta PORTA
        sta PBCTL
        sta PORTB
        lda #$3C
        sta PACTL
        sta PBCTL
        ; strona zerowa i stos
        lda #0
        tax
@z:     sta $00,x
        sta $0100,x
        inx
        bne @z
        ; test pamięci co 4 KB (kartridż nie przyjmuje zapisów)
        lda #$10
        sta PTR+1
        ldy #0
@mt:    lda #$AA
        sta (PTR),y
        cmp (PTR),y
        bne @mtend
        lda #$55
        sta (PTR),y
        cmp (PTR),y
        bne @mtend
        lda PTR+1
        clc
        adc #$10
        sta PTR+1
        cmp #$C0
        bne @mt
@mtend: lda PTR+1
        sta RAMTOP
        sta RAMSIZ
        ; RAM od $0200 do RAMTOP: zera
        lda #2
        sta PTR+1
        lda #0
        sta PTR
@cl:    sta (PTR),y
        iny
        bne @cl
        inc PTR+1
        ldx PTR+1
        cpx RAMTOP
        bne @cl
        sta PTR+1
        ; wektory
        ldx #vecend-vectab-1
@v:     lda vectab,x
        sta $0200,x
        dex
        bpl @v
        ; cienie
        ldx #4
@c:     lda colors,x
        sta COLOR0,x
        dex
        bpl @c
        lda #$22
        sta SDMCTL
        lda #$E0
        sta CHBAS
        lda #2
        sta CHACT
        lda #$40
        sta POKMSK
        sta IRQEN
        lda #$FF
        sta CH
        ; ekran 40x24: display lista na RAMTOP-4 KB... -1 KB, ekran tuż za nią
        lda RAMTOP
        sec
        sbc #4
        sta PTR+1
        sta SDLSTL+1
        sta SAVMSC+1
        lda #0
        sta PTR
        sta SDLSTL
        lda #$40
        sta SAVMSC
        ldy #0
        lda #$70
        sta (PTR),y
        iny
        sta (PTR),y
        iny
        sta (PTR),y
        iny
        lda #$42
        sta (PTR),y
        iny
        lda SAVMSC
        sta (PTR),y
        iny
        lda SAVMSC+1
        sta (PTR),y
        iny
        lda #2
@dl:    sta (PTR),y
        iny
        cpy #29
        bne @dl
        lda #$41
        sta (PTR),y
        iny
        lda #0
        sta (PTR),y
        iny
        lda PTR+1
        sta (PTR),y
        lda #0
        sta PTR
        sta PTR+1
        ; przerwania
        lda #$40
        sta NMIEN
        cli
        ; kartridż (ROM: RAM kończy się poniżej $C000): inicjalizacja i start
        lda RAMTOP
        cmp #$C0
        beq nocart
        lda CART
        bne nocart
        jsr cinit
        lda CARTFG
        and #4
        beq nocart
        jmp (CARTCS)
cinit:  jmp (CARTAD)

nocart: ldy #0
@m:     lda msg,y
        beq @w
        sec
        sbc #32
        sta (SAVMSC),y
        iny
        bne @m
@w:     jmp @w

msg:    .byte "MASZYNA 6809 - ATARI: BRAK KARTRIDZA", 0
colors: .byte $28, $CA, $94, $46, $00

vectab: .word rtionly           ; VDSLST
        .word plarti, plarti    ; VPRCED, VINTER
        .word plarti            ; VBREAK
        .word kbd               ; VKEYBD
        .word plarti, plarti, plarti ; VSERIN, VSEROR, VSEROC
        .word plarti, plarti, plarti ; VTIMR1, VTIMR2, VTIMR4
        .word irqh              ; VIMIRQ
        .word 0, 0, 0, 0, 0     ; CDTMV1-5
        .word SYSVBV, XITVBV    ; VVBLKI, VVBLKD
        .word nothing, nothing  ; CDTMA1, CDTMA2
vecend:

nothing: rts
cioerr: ldy #$92                ; funkcja niedostępna
        rts
sioerr: ldy #$8A                ; urządzenie nie odpowiada
        rts
rtionly: rti
plarti: pla
        rti

; NMI: DLI albo VBI
nmi:    bit NMIST
        bpl @vbi
        jmp (VDSLST)
@vbi:   pha
        txa
        pha
        tya
        pha
        sta NMIRES
        jmp (VVBLKI)

; VBI systemu: zegar, timer 1, cienie rejestrów, joysticki
vbisys: inc RTCLOK+2
        bne @t
        inc RTCLOK+1
        bne @t
        inc RTCLOK
@t:     lda CDTMV1
        ora CDTMV1+1
        beq @n1
        lda CDTMV1
        bne @d1
        dec CDTMV1+1
@d1:    dec CDTMV1
        lda CDTMV1
        ora CDTMV1+1
        bne @n1
        jsr @call
        jmp @n1
@call:  jmp (CDTMA1)
@n1:    lda CRITIC
        bne @exit
        tsx                     ; przerwany kod z zablokowanym IRQ: tylko część pierwsza
        lda $0104,x
        and #$04
        bne @exit
        lda SDLSTL
        sta DLISTL
        lda SDLSTL+1
        sta DLISTH
        lda SDMCTL
        sta DMACTL
        lda GPRIOR
        sta PRIOR
        lda CHACT
        sta CHACTL
        lda CHBAS
        sta CHBASE
        ldx #8
@col:   lda PCOLR0,x
        sta COLPM0,x
        dex
        bpl @col
        lda PORTA
        pha
        and #$0F
        sta STICK0
        pla
        lsr a
        lsr a
        lsr a
        lsr a
        sta STICK0+1
        lda #$0F
        sta STICK0+2
        sta STICK0+3
        lda TRIG0
        sta STRIG0
        lda TRIG1
        sta STRIG0+1
        ldx #7
@pot:   lda POT0,x
        sta PADDL0,x
        dex
        bpl @pot
        sta POTGO
        lda #8
        sta CONSOL
@exit:  jmp (VVBLKD)

vbiexit: pla
        tay
        pla
        tax
        pla
        rti

; SETVBV: A = 1-5 timery CDTMV1-5, 6 = VVBLKI, 7 = VVBLKD; X = starszy, Y = młodszy bajt
vbiset: php
        sei
        asl a
        sta INTEMP
        txa
        ldx INTEMP
        sta VIMIRQ+1,x
        tya
        sta VIMIRQ,x
        plp
        rts

; IRQ: BRK, klawiatura, timery POKEY
irq:    jmp (VIMIRQ)
irqh:   pha
        txa
        pha
        tsx
        lda $0103,x             ; P na stosie: rozkaz BRK?
        and #$10
        beq @nb
        pla
        tax
        jmp (VBREAK)
@nb:    pla
        tax
        lda IRQST
        and #$40
        bne @nk
        lda #$BF
        sta IRQEN
        lda POKMSK
        sta IRQEN
        jmp (VKEYBD)
@nk:    lda IRQST
        and #$01
        bne @n1
        lda #$FE
        sta IRQEN
        lda POKMSK
        sta IRQEN
        jmp (VTIMR1)
@n1:    lda IRQST
        and #$02
        bne @n2
        lda #$FD
        sta IRQEN
        lda POKMSK
        sta IRQEN
        jmp (VTIMR2)
@n2:    lda IRQST
        and #$04
        bne @n4
        lda #$FB
        sta IRQEN
        lda POKMSK
        sta IRQEN
        jmp (VTIMR4)
@n4:    lda IRQST
        and #$80
        bne @n8
        lda #$7F
        sta IRQEN
        lda POKMSK
        sta IRQEN
        lda #0
        sta BRKKEY
@n8:    pla
        rti

kbd:    lda KBCODE
        sta CH
        pla
        rti

        .org $FFFA
        .word nmi, reset, irq
