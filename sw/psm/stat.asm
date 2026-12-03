; =====================================================================
;  STAT.COM - wolne miejsce, rozmiary plikow, atrybuty, biblioteka dyskow
; =====================================================================
;  STAT                 wolne miejsce na uzywanych dyskach
;  STAT d:              wolne miejsce na dysku d:
;  STAT [d:]wzorzec     pliki: rekordy, KB, atrybuty
;  STAT wzorzec $R/O    tylko do odczytu   ($R/W - zapis dozwolony)
;  STAT wzorzec $SYS    plik systemowy (ukryty w DIR)   ($DIR - zwykly)
;  STAT DSK:            dyski w bibliotece i w napedach
;  STAT d:=NAZWA        podlacza dysk z biblioteki do napedu d: (B-D)
;  STAT d:=             odlacza dysk od napedu d:
;  STAT DEL:NAZWA       usuwa dysk z biblioteki (pyta o zgode)
        INCLUDE "psm.inc"
        INCLUDE "../rom.inc"

MAXF    EQU 128         ; najwiecej plikow w tabeli

        ORG TPA
START   LDU #TBUF+1
        JSR SKIPS
        TSTA
        LBEQ ALLDRV
        LDX #KDSK
        JSR KEYW
        LBEQ DSKLST
        LDX #KDEL
        JSR KEYW
        LBEQ DSKDEL
        LDA 1,U
        CMPA #':'
        BNE FILES
        LDA 2,U
        CMPA #'='
        LBEQ MOUNT

; ---------------------------------------------------------------------
;  Pliki
; ---------------------------------------------------------------------
FILES   LDX #TBUF+1     ; opcja po '$'?
        LDD #0
        STD OPTP
FS1     LDA ,X+
        BEQ FS2
        CMPA #'$'
        BNE FS1
        STX OPTP
FS2     LDA FCB1        ; dysk pliku (1-4)
        BNE FS3
        LDB #DRV_GET
        JSR BDOS
        INCA
FS3     STA DRV
        LDA FCB1+1
        CMPA #' '
        BNE FS4
        LDA DRV         ; samo "d:" - wolne miejsce
        DECA
        JMP DFREE
FS4     LDX #FCB1       ; wzorzec, wszystkie czesci plikow
        LDY #SFCB
        LDB #12
FS5     LDA ,X+
        STA ,Y+
        DECB
        BNE FS5
        LDA #'?'
        STA ,Y+
        LDB #FCBSIZE-13
FS6     CLR ,Y+
        DECB
        BNE FS6
        LDX #DIRB
        LDB #F_DMA
        JSR BDOS
        LDX #TABLE
        STX TEND
        LDB #F_FIRST
FS7     LDX #SFCB
        JSR BDOS
        TSTA
        BMI FS8
        JSR ADDENT
        LDB #F_NEXT
        BRA FS7
FS8     LDX #TBUF
        LDB #F_DMA
        JSR BDOS
        LDX TEND
        CMPX #TABLE
        BNE FS9
        LDX #MNOF
        JSR PSTR
        JMP NEWL
FS9     LDD OPTP
        LBNE SETATR

        LDX #MHDR       ; lista plikow
        JSR PSTR
        JSR NEWL
        LDY #TABLE
FL1     CMPY TEND
        BHS FL9
        LDA #6
        STA PDW
        LDD 11,Y
        JSR PDECN
        LDD 13,Y        ; bloki po 2 KB
        ASLB
        ROLA
        JSR PDECN
        LDX #MRW
        LDA 8,Y         ; bajt 9 wpisu = R/O
        BPL FL2
        LDX #MRO
FL2     JSR PSTR
        JSR PDRV
        TFR Y,X
        JSR PFN
        LDA 9,Y         ; bajt 10 wpisu = SYS
        BPL FL3
        LDX #MSYS
        JSR PSTR
FL3     JSR NEWL
        LEAY 16,Y
        BRA FL1
FL9     LDA DRV
        DECA
        JMP DFREE

; dysk DRV jako "A:"
PDRV    LDA DRV
        ADDA #'@'
        JSR PCH
        LDA #':'
        JMP PCH

; wpis katalogu z DIRB do tabeli: 0-10 nazwa, 11-12 rekordy, 13-14 bloki
ADDENT  LDY #TABLE
AE1     CMPY TEND
        BHS AENEW
        LDX #DIRB+1
        LDB #11
        PSHS Y
AE2     LDA ,X+
        EORA ,Y+
        ANDA #$7F
        BNE AE3
        DECB
        BNE AE2
        PULS Y
        BRA AEUPD
AE3     PULS Y
        LEAY 16,Y
        BRA AE1
AENEW   CMPY #TABLE+16*MAXF
        BHS AE9
        LDX #DIRB+1
        LDB #11
AE4     LDA ,X+
        STA ,Y+
        DECB
        BNE AE4
        CLR ,Y+
        CLR ,Y+
        CLR ,Y+
        CLR ,Y+
        CLR ,Y+
        STY TEND
        LEAY -16,Y
AEUPD   LDA DIRB+14     ; numer czesci = EX + 32*S2
        LDB #32
        MUL
        ADDB DIRB+12
        TFR B,A         ; rekordy = numer * 128 + RC
        CLRB
        LSRA
        RORB
        ADDB DIRB+15
        ADCA #0
        CMPD 11,Y
        BLS AE5
        STD 11,Y
AE5     LDX #DIRB+16
        LDB #8
AE6     LDA ,X
        ORA 1,X
        BEQ AE7
        PSHS X
        LDX 13,Y
        LEAX 1,X
        STX 13,Y
        PULS X
AE7     LEAX 2,X
        DECB
        BNE AE6
AE9     RTS

; atrybuty: $R/O $R/W $SYS $DIR
SETATR  LDU OPTP
        LDX #KRO
        JSR KEYW
        BNE SA1
        LDD #$0980
        BRA SA5
SA1     LDX #KRW
        JSR KEYW
        BNE SA2
        LDD #$0900
        BRA SA5
SA2     LDX #KSYS
        JSR KEYW
        BNE SA3
        LDD #$0A80
        BRA SA5
SA3     LDX #KDIR
        JSR KEYW
        BNE BADARG
        LDD #$0A00
SA5     STD ATOFF       ; ATOFF = bajt nazwy, ATVAL = bit 7
        LDY #TABLE
SA6     CMPY TEND
        BHS SA9
        LDA DRV
        STA AFCB
        LDX #AFCB+1
        LDB #11
SA7     LDA ,Y+
        STA ,X+
        DECB
        BNE SA7
        LDB #FCBSIZE-12
SA8     CLR ,X+
        DECB
        BNE SA8
        LEAY 5,Y
        LDX #AFCB
        LDB ATOFF
        ABX
        LDA ,X
        ANDA #$7F
        ORA ATVAL
        STA ,X
        LDX #AFCB
        LDB #F_ATTR
        JSR BDOS
        JSR PDRV
        LDX #AFCB+1
        JSR PFN
        LDX #MSET
        JSR PSTR
        LDX OPTP
        LDB #3
SA10    LDA ,X+
        JSR PCH
        DECB
        BNE SA10
        JSR NEWL
        BRA SA6
SA9     RTS

BADARG  LDX #MBAD
        JSR PSTR
        JMP NEWL

; ---------------------------------------------------------------------
;  Wolne miejsce
; ---------------------------------------------------------------------
ALLDRV  LDB #DRV_LOG    ; zalogowane dyski i biezacy
        JSR BDOS
        STB MASK
        LDB #DRV_GET
        JSR BDOS
        LDB #1
AD0     TSTA
        BEQ AD1
        ASLB
        DECA
        BRA AD0
AD1     ORB MASK
        STB MASK
        CLR DCNT
AD2     LSR MASK
        BCC AD3
        LDA DCNT
        JSR DFREE
AD3     INC DCNT
        LDA DCNT
        CMPA #6
        BLO AD2
        RTS

; A = dysk 0-3: "A: wolne 1002 KB z 1022 KB"
DFREE   PSHS A
        LDX #FREEB
        LDB #F_DMA
        JSR BDOS
        LDA ,S
        LDB #F_FREE
        JSR BDOS
        STD FREEKB
        PULS A
        ADDA #'A'
        JSR PCH
        LDX #MFREE
        JSR PSTR
        LDD FREEKB
        JSR PDEC
        LDX #MKBZ
        JSR PSTR
        LDD FREEB+3
        ASLB
        ROLA
        JSR PDEC
        LDX #MKB
        JSR PSTR
        JSR NEWL
        LDX #TBUF
        LDB #F_DMA
        JMP BDOS

; ---------------------------------------------------------------------
;  Biblioteka dyskow
; ---------------------------------------------------------------------
DSKLST  LDB #DRV_RST    ; zapisz bufory systemu
        JSR BDOS
        LDX #MLIB
        JSR PSTR
        JSR NEWL
        LDD #0
        STD IDX
DL1     JSR CLRREC
        CLR DLBA
        LDD IDX
        STD DLBA+1
        LDX #REC
        STX DDMA
        LDA #$10
        STA DCMD
        LDA DCMD
        BITA #$40
        BNE DL8
        JSR PREC
        LDD IDX
        ADDD #1
        STD IDX
        BRA DL1
DL8     LDB DERR
        CMPB #1         ; "nie ma" = koniec listy
        BEQ DL9
        JSR DKMSG
        BRA DL10
DL9     LDD IDX
        BNE DL10
        LDX #MEMPTY
        JSR PSTR
        JSR NEWL
DL10    LDX #MDRV       ; zawartosc napedow
        JSR PSTR
        JSR NEWL
        CLR DCNT
DL11    LDA DCNT
        STA DSEL
        ADDA #'A'
        JSR PCH
        LDX #MCOL
        JSR PSTR
        JSR CLRREC
        LDX #REC
        STX DDMA
        LDA #$15
        STA DCMD
        LDA DCMD
        BITA #$40
        BNE DL12
        LDA #$FF
        STA REC+51
        JSR PREC
        BRA DL13
DL12    LDX #MEMPTY
        JSR PSTR
        JSR NEWL
DL13    INC DCNT
        LDA DCNT
        CMPA #4
        BLO DL11
        RTS

; linia opisu dysku: nazwa, KB, naped, etykieta
PREC    LDX #REC
        LDB #16
        JSR PSTRW
        LSR REC+48      ; sektory / 2 = KB
        ROR REC+49
        ROR REC+50
        LDA #5
        STA PDW
        LDD REC+49
        JSR PDECN
        LDX #MKB
        JSR PSTR
        LDA REC+51
        CMPA #$FF
        BEQ PR1
        LDA #' '
        JSR PCH
        LDA REC+51
        ADDA #'A'
        JSR PCH
        LDA #':'
        JSR PCH
        BRA PR2
PR1     LDX #MSP3
        JSR PSTR
PR2     LDA #' '
        JSR PCH
        JSR PCH
        LDX #REC+16
        JSR PSTR
        JMP NEWL

; d:=NAZWA / d:=
MOUNT   LDA ,U
        SUBA #'A'
        CMPA #3
        LBHI BADARG
        STA DCNT
        BNE MN1
        LDX #MNOA       ; dysk systemowy zostaje
        JSR PSTR
        JMP NEWL
MN1     LEAU 3,U
        LDB #DRV_RST
        JSR BDOS
        JSR CLRREC
        LDA DCNT
        STA DSEL
        JSR SKIPS
        TSTA
        BEQ UNMNT
        JSR RECNM
        LDA #$13
        JSR DKCMD
        BCS MN9
        JSR MNDRV
        LDX #MEQ
        JSR PSTR
        LDX #REC
        JSR PSTR
        JSR NEWL
        BRA MN9
UNMNT   LDA #$14
        JSR DKCMD
        BCS MN9
        JSR MNDRV
        LDX #MUNM
        JSR PSTR
        JSR NEWL
MN9     LDB #DRV_RST
        JMP BDOS

MNDRV   LDA DCNT
        ADDA #'A'
        JSR PCH
        LDA #':'
        JMP PCH

; DEL:NAZWA
DSKDEL  JSR CLRREC
        JSR RECNM
        LDA REC
        LBEQ BADARG
        LDX #MDEL1
        JSR PSTR
        LDX #REC
        JSR PSTR
        LDX #MDEL2
        JSR ASKYN
        BNE DD9
        LDA #$12
        JSR DKCMD
        BCS DD9
        LDX #MDELOK
        JSR PSTR
        JSR NEWL
DD9     RTS

        INCLUDE "lib.inc"
        INCLUDE "dsk.inc"

KDSK    FCC "DSK:"
        FCB 0
KDEL    FCC "DEL:"
        FCB 0
KRO     FCC "R/O"
        FCB 0
KRW     FCC "R/W"
        FCB 0
KSYS    FCC "SYS"
        FCB 0
KDIR    FCC "DIR"
        FCB 0
MHDR    FCC "   Rek    KB  Atr  Nazwa"
        FCB 0
MRW     FCC "  R/W  "
        FCB 0
MRO     FCC "  R/O  "
        FCB 0
MSYS    FCC "  (SYS)"
        FCB 0
MSET    FCC " -> $"
        FCB 0
MNOF    FCC "Brak pliku"
        FCB 0
MBAD    FCC "Zly argument (STAT, STAT d:, STAT plik [$R/O|$R/W|$SYS|$DIR], STAT DSK:, STAT d:=NAZWA)"
        FCB 0
MFREE   FCC ": wolne "
        FCB 0
MKBZ    FCC " KB z "
        FCB 0
MKB     FCC " KB"
        FCB 0
MLIB    FCC "Dyski w bibliotece:"
        FCB 0
MDRV    FCC "Napedy:"
        FCB 0
MCOL    FCC ": "
        FCB 0
MEMPTY  FCC "(pusty)"
        FCB 0
MSP3    FCC "   "
        FCB 0
MNOA    FCC "Dysku A: nie mozna zmienic"
        FCB 0
MEQ     FCC " = "
        FCB 0
MUNM    FCC " odlaczony"
        FCB 0
MDEL1   FCC "Usunac dysk "
        FCB 0
MDEL2   FCC " z biblioteki (T/N)? "
        FCB 0
MDELOK  FCC "Usuniety"
        FCB 0

OPTP    RMB 2
DRV     RMB 1
DCNT    RMB 1
MASK    RMB 1
IDX     RMB 2
FREEKB  RMB 2
ATOFF   RMB 1
ATVAL   RMB 1
TEND    RMB 2
FREEB   RMB 8
SFCB    RMB FCBSIZE
AFCB    RMB FCBSIZE
DIRB    RMB 128
TABLE   RMB 16*MAXF
