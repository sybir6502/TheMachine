; DUMP.COM - zrzut pliku szesnastkowo:  DUMP plik
;   adres  16 bajtow szesnastkowo  znaki; dowolny klawisz przerywa
        INCLUDE "psm.inc"

        ORG TPA
START   LDA FCB1+1
        CMPA #' '
        BEQ USAGE
        LDX #FCB1
        LDB #F_OPEN
        JSR BDOS
        TSTA
        BMI NOFILE
        LDD #0
        STD OFFS
NEXT    LDX #FCB1       ; rekord 128 B do TBUF
        LDB #F_READ
        JSR BDOS
        TSTA
        BNE DONE
        LDU #TBUF
        LDA #8
        STA LINES
LINE    LDD OFFS
        BSR HEX4
        LDA #' '
        BSR PUTCH
        LDA #16
        STA CNT
HX1     LDA #' '
        BSR PUTCH
        LDA ,U+
        BSR HEX2
        DEC CNT
        BNE HX1
        LDA #' '
        BSR PUTCH
        BSR PUTCH
        LEAU -16,U
        LDA #16
        STA CNT
AS1     LDA ,U+
        CMPA #' '
        BLO AS2
        CMPA #'~'
        BLS AS3
AS2     LDA #'.'
AS3     BSR PUTCH
        DEC CNT
        BNE AS1
        LDA #13
        BSR PUTCH
        LDA #10
        BSR PUTCH
        LDD OFFS
        ADDD #16
        STD OFFS
        DEC LINES
        BNE LINE
        LDB #C_STAT     ; klawisz przerywa
        JSR BDOS
        TSTA
        BEQ NEXT
DONE    RTS

USAGE   LDX #MUSAGE
        BRA PRINT
NOFILE  LDX #MNOFILE
PRINT   LDB #C_PRINT
        JMP BDOS        ; BDOS wraca prosto do systemu (RTS)

; znak A na ekran (rejestry zachowane)
PUTCH   PSHS D,X
        LDB #C_WRITE
        JSR BDOS
        PULS D,X,PC

HEX4    PSHS B
        BSR HEX2
        PULS A
HEX2    PSHS A
        LSRA
        LSRA
        LSRA
        LSRA
        BSR NIB
        PULS A
        ANDA #15
NIB     ADDA #'0'
        CMPA #'9'
        BLS PUTCH
        ADDA #7
        BRA PUTCH

MUSAGE  FCC "Uzycie: DUMP plik"
        FCB 13,10
        FCC "$"
MNOFILE FCC "Brak pliku"
        FCB 13,10
        FCC "$"

OFFS    RMB 2
LINES   RMB 1
CNT     RMB 1
