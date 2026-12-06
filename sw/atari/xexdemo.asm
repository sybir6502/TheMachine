; XEXDEMO - testowy plik .xex dla Maszyny (atari2m asm xexdemo.asm -o xexdemo.xex).
; Sprawdza: ładowanie segmentów, INITAD wołany po segmencie, RUNAD, wydruk
; przez CIO (edytor ekranowy AltirraOS), zapis do pamięci ekranu przez wskaźnik
; SAVMSC, kod samomodyfikujący się, pętlę czekania na VBI, joystick i dźwięk.

RUNAD   = $02E0
INITAD  = $02E2
ICCOM   = $0342
ICBAL   = $0344
ICBLL   = $0348
CIOV    = $E456
SAVMSC  = $58
RTCLOK  = $12
COLOR2  = $02C6
COLOR4  = $02C8
STICK0  = $0278
STRIG0  = $0284
AUDF1   = $D200
AUDC1   = $D201

COUNT   = $80                   ; licznik klatek (BCD, 2 bajty)
TONE    = $82

; ---- segment 1: procedura startowa (INITAD) ----
        .org $2000
init:   lda #$94                ; niebieskie tło
        sta COLOR2
        lda #0
        sta COUNT
        sta COUNT+1
        lda #$40
        sta TONE
        rts

        .org INITAD
        .word init

; ---- segment 2: program ----
        .org $3000
start:  ldx #0
        lda #$09                ; PUT RECORD na IOCB 0 (E:)
        sta ICCOM
        lda #<msg
        sta ICBAL
        lda #>msg
        sta ICBAL+1
        lda #msgend-msg
        sta ICBLL
        lda #0
        sta ICBLL+1
        jsr CIOV

loop:   lda RTCLOK+2            ; czekaj na następną klatkę
@w:     cmp RTCLOK+2
        beq @w
        ; licznik BCD
        sed
        lda COUNT+1
        clc
        adc #1
        sta COUNT+1
        lda COUNT
        adc #0
        sta COUNT
        cld
        ; licznik na ekranie (wiersz 5, kolumna 10) przez wskaźnik SAVMSC
        ldy #5*40+10
        lda COUNT
        jsr digits
        lda COUNT+1
        jsr digits
        ; kod samomodyfikujący się: kolor ramki rośnie co klatkę
        inc smc+1
smc:    lda #0
        and #$F6
        sta COLOR4
        ; joystick: w lewo / w prawo zmienia ton, przycisk gra
        lda STICK0
        cmp #11
        bne @r
        dec TONE
@r:     cmp #7
        bne @f
        inc TONE
@f:     lda TONE
        sta AUDF1
        ldx #0
        lda STRIG0
        bne @s
        ldx #$A8
@s:     stx AUDC1
        jmp loop

; A (BCD) -> dwie cyfry na ekranie od (SAVMSC),Y
digits: pha
        lsr a
        lsr a
        lsr a
        lsr a
        ora #$10                ; kod wewnętrzny cyfry
        sta (SAVMSC),y
        iny
        pla
        and #$0F
        ora #$10
        sta (SAVMSC),y
        iny
        rts

msg:    .byte "XEX Z PORTU KARTY MASZYNY"
        .byte $9B
msgend:

        .org RUNAD
        .word start
