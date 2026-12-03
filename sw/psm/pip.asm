; =====================================================================
;  PIP.COM - kopiowanie plikow
; =====================================================================
;  PIP cel=zrodlo
;    PIP B:=A:*.COM          wszystkie pliki .COM z A: na B: (te same nazwy)
;    PIP KOPIA.TXT=TEKST.TXT kopia pod inna nazwa
;    PIP B:NOWY.BAS=PROG.BAS
;  Zrodlo moze zawierac * i ?; cel - dysk i nazwa (bez nazwy lub z * - jak zrodlo).
        INCLUDE "psm.inc"

MAXF    EQU 128
BUFST   EQU $2000       ; bufor kopiowania: $2000-$BFFF (320 rekordow)
BUFEND  EQU TPATOP

        ORG TPA
START   LDU #TBUF+1
        JSR SKIPS
        TSTA
        LBEQ USAGE
        STU PTXT        ; cel
        LDX #DFCB
        STX PFCB
        LDX #PTXT
        LDB #F_PARSE
        JSR BDOS
        TFR D,U
        JSR SKIPS
        CMPA #'='
        LBNE USAGE
        LEAU 1,U
        JSR SKIPS
        TSTA
        LBEQ USAGE
        STU PTXT        ; zrodlo
        LDX #SFCB
        STX PFCB
        LDX #PTXT
        LDB #F_PARSE
        JSR BDOS
        LDA SFCB+1
        CMPA #' '
        LBEQ USAGE
        LDB #DRV_GET    ; dyski: 0 -> biezacy
        JSR BDOS
        INCA
        TST DFCB
        BNE ST1
        STA DFCB
ST1     TST SFCB
        BNE ST2
        STA SFCB
ST2     CLR KEEP        ; cel bez nazwy lub z ? - nazwy zrodla
        LDX #DFCB+1
        LDB #11
ST3     LDA ,X+
        CMPA #'?'
        BEQ ST4
        DECB
        BNE ST3
        LDA DFCB+1
        CMPA #' '
        BNE ST5
ST4     INC KEEP

; lista plikow zrodla (pierwsze czesci)
ST5     LDX #DIRB
        LDB #F_DMA
        JSR BDOS
        LDX #NAMES
        STX NEND
        LDB #F_FIRST
ST6     LDX #SFCB
        JSR BDOS
        TSTA
        BMI ST8
        LDX NEND
        CMPX #NAMES+11*MAXF
        BHS ST7
        LDY #DIRB+1
        LDB #11
ST6A    LDA ,Y+
        ANDA #$7F
        STA ,X+
        DECB
        BNE ST6A
        STX NEND
ST7     LDB #F_NEXT
        BRA ST6
ST8     LDX NEND
        CMPX #NAMES
        BNE ST9
        LDX #MNOF
        JMP MSGEND
ST9     TST KEEP        ; jedna nazwa celu dla wielu plikow?
        BNE ST10
        CMPX #NAMES+11
        BEQ ST10
        LDX #MMANY
        JMP MSGEND

ST10    LDY #NAMES
CP1     CMPY NEND
        LBHS DONE
        JSR COPY1
        LEAY 11,Y
        BRA CP1

DONE    LDX #TBUF
        LDB #F_DMA
        JMP BDOS

USAGE   LDX #MUSE
MSGEND  JSR PSTR
        JSR NEWL
        BRA DONE

; kopiuje plik o nazwie spod Y (Y zachowany)
COPY1   LDX #IFCB       ; FCB zrodla i celu
        LDA SFCB
        JSR MKFCB
        LDX #OFCB
        LDA DFCB
        TST KEEP
        BEQ C1A
        JSR MKFCB
        BRA C1B
C1A     PSHS Y
        LDY #DFCB+1
        JSR MKFCB
        PULS Y
C1B     LDA IFCB+0      ; ten sam plik?
        CMPA OFCB+0
        BNE C1D
        LDX #IFCB+1
        LDU #OFCB+1
        LDB #11
C1C     LDA ,X+
        CMPA ,U+
        BNE C1D
        DECB
        BNE C1C
        LDX #MSELF
        JSR PSTR
        JMP NEWL
C1D     LDX #IFCB       ; "A:X.COM -> B:X.COM"
        JSR PFULL
        LDX #MARROW
        JSR PSTR
        LDX #OFCB
        JSR PFULL
        JSR NEWL
        LDX #IFCB
        LDB #F_OPEN
        JSR BDOS
        TSTA
        BPL C1E
        LDX #MNOF
        JSR PSTR
        JMP NEWL
C1E     LDX #OFCB
        LDB #F_DEL
        JSR BDOS
        LDX #OFCB
        LDB #F_MAKE
        JSR BDOS
        TSTA
        BPL C2
        LDX #MDFULL
        JSR PSTR
        JMP NEWL

C2      LDX #BUFST      ; czytaj, ile sie zmiesci
        STX BPTR
        CLR EOF
C3      LDX BPTR
        CMPX #BUFEND
        BHS C4
        LDB #F_DMA
        JSR BDOS
        LDX #IFCB
        LDB #F_READ
        JSR BDOS
        TSTA
        BNE C3E
        LDX BPTR
        LEAX 128,X
        STX BPTR
        BRA C3
C3E     INC EOF
C4      LDX #BUFST      ; zapisz
C5      CMPX BPTR
        BHS C6
        PSHS X
        LDB #F_DMA
        JSR BDOS
        LDX #OFCB
        LDB #F_WRITE
        JSR BDOS
        PULS X
        TSTA
        BNE CFULL
        LEAX 128,X
        BRA C5
C6      TST EOF
        BEQ C2
        LDX #OFCB
        LDB #F_CLOSE
        JSR BDOS
        RTS
CFULL   LDX #OFCB       ; brak miejsca - kopia niepelna, usun ja
        LDB #F_CLOSE
        JSR BDOS
        LDX #OFCB
        LDB #F_DEL
        JSR BDOS
        LDX #MDFULL
        JSR PSTR
        JSR NEWL
        LEAS 2,S        ; koniec kopiowania
        JMP DONE

; FCB pod X: dysk A, nazwa spod Y (11 B), reszta zera
MKFCB   PSHS Y
        STA ,X+
        LDB #11
MK1     LDA ,Y+
        STA ,X+
        DECB
        BNE MK1
        LDB #FCBSIZE-12
MK2     CLR ,X+
        DECB
        BNE MK2
        PULS Y,PC

; "A:NAZWA.TYP" z FCB X
PFULL   LDA ,X+
        ADDA #'@'
        JSR PCH
        LDA #':'
        JSR PCH
        JMP PFN

        INCLUDE "lib.inc"

MUSE    FCC "Uzycie: PIP cel=zrodlo  (np. PIP B:=*.COM, PIP KOPIA.TXT=TEKST.TXT)"
        FCB 0
MNOF    FCC "Brak pliku"
        FCB 0
MMANY   FCC "Wiele plikow - podaj jako cel sam dysk"
        FCB 0
MSELF   FCC "Nie mozna kopiowac pliku na niego samego"
        FCB 0
MDFULL  FCC "Brak miejsca na dysku"
        FCB 0
MARROW  FCC " -> "
        FCB 0

PTXT    RMB 2           ; dla funkcji 152: [adres tekstu][adres FCB]
PFCB    RMB 2
KEEP    RMB 1
EOF     RMB 1
BPTR    RMB 2
NEND    RMB 2
DFCB    RMB FCBSIZE
SFCB    RMB FCBSIZE
IFCB    RMB FCBSIZE
OFCB    RMB FCBSIZE
DIRB    RMB 128
NAMES   RMB 11*MAXF
