; =====================================================================
;  FORMAT.COM - formatowanie dysku dla PS/M
; =====================================================================
;  FORMAT d:              formatuje dysk w napedzie d: (etykieta zostaje)
;  FORMAT d: NAZWA [KB]   tworzy dysk NAZWA w bibliotece (domyslnie 1024 KB),
;                         podlacza go do napedu d: i formatuje
;  Na dysk trafia system z pamieci ($C000-$D3FF), wiec kazdy dysk jest startowy.
        INCLUDE "psm.inc"
        INCLUDE "../rom.inc"

DSTART  EQU 32          ; pierwszy sektor blokow
NSYS    EQU 10          ; sektory systemu ($C000-$D3FF)
MAXBLK  EQU 2048

        ORG TPA
START   LDU #TBUF+1
        JSR SKIPS
        LDA ,U
        SUBA #'A'
        CMPA #3
        LBHI USAGE
        LDB 1,U
        CMPB #':'
        LBNE USAGE
        STA DRV
        LEAU 2,U
        JSR CLRREC
        JSR SKIPS
        TSTA
        BEQ OLD

        JSR RECNM       ; nowy dysk w bibliotece
        JSR GETDEC
        BCC NW1
        LDD #1024
NW1     CMPD #4096
        LBHI USAGE
        STD KB
        ASLB            ; sektory = KB * 2
        ROLA
        STD REC+49
        LDX #REC        ; etykieta = nazwa
        LDU #REC+16
        LDB #16
NW2     LDA ,X+
        STA ,U+
        DECB
        BNE NW2
        LDX #MNEW1
        JSR PSTR
        LDX #REC
        JSR PSTR
        LDX #MNEW2
        JSR PSTR
        LDD KB
        JSR PDEC
        LDX #MNEW3
        JSR PSTR
        JSR PDRV
        LDX #MYN
        JSR ASKYN
        LBNE QUIT
        LDB #DRV_RST
        JSR BDOS
        LDA #$11
        JSR DKCMD
        LBCS QUIT
        LDA DRV
        STA DSEL
        LDA #$13
        JSR DKCMD
        LBCS QUIT
        BRA GO

OLD     LDA DRV         ; dysk w napedzie
        STA DSEL
        LDA #$15
        JSR DKCMD
        LBCS QUIT
        LDX #MOLD1
        JSR PSTR
        JSR PDRV
        LDX #MOLD2
        JSR PSTR
        LDX #REC
        JSR PSTR
        LDX #MOLD3
        JSR ASKYN
        LBNE QUIT
        LDB #DRV_RST
        JSR BDOS

GO      LDA DRV
        STA DSEL
        LDA DSIZE       ; bloki = (sektory - 32) / 4, najwyzej 2048
        BNE GO2
        LDD DSIZE+1
        CMPD #DSTART+12
        BHS GO1
        LDX #MSMALL
        JSR PSTR
        JSR NEWL
        LBRA QUIT
GO1     SUBD #DSTART
        LSRA
        RORB
        LSRA
        RORB
        CMPD #MAXBLK
        BLS GO3
GO2     LDD #MAXBLK
GO3     STD NBLK
        LDD #0          ; stara etykieta
        LDX #SEC
        JSR DREAD
        LDX #SEC+$10
        LDU #LABEL
        LDB #32
GO4     LDA ,X+
        STA ,U+
        DECB
        BNE GO4
        LDX #SEC        ; sektor 0
        LDD #0
GO5     STD ,X++
        CMPX #SEC+512
        BLO GO5
        LDD #$4D39      ; "M9"
        STD SEC
        LDD #$C000      ; ladowanie i start
        STD SEC+2
        STD SEC+4
        LDD #NSYS
        STD SEC+6
        LDX #LABEL
        LDU #SEC+$10
        LDB #32
GO6     LDA ,X+
        STA ,U+
        DECB
        BNE GO6
        LDD #$5053      ; "PSM1"
        STD SEC+$30
        LDD #$4D31
        STD SEC+$32
        LDD #DSTART
        STD SEC+$34
        LDD NBLK
        STD SEC+$36
        LDA #2
        STA SEC+$38
        LDD #0
        LDX #SEC
        JSR DWRITE
        BCS WERR
        LDD #1          ; system: sektory 1..NSYS
        LDX #$C000
GO7     PSHS D
        JSR DWRITE
        PULS D
        BCS WERR
        LEAX 512,X
        ADDD #1
        CMPD #NSYS
        BLS GO7
        LDX #SEC        ; pusty katalog: bloki 0-1
        LDA #$E5
GO8     STA ,X+
        CMPX #SEC+512
        BLO GO8
        LDD #DSTART
GO9     LDX #SEC
        PSHS D
        JSR DWRITE
        PULS D
        BCS WERR
        ADDD #1
        CMPD #DSTART+8
        BLO GO9
        LDX #MDONE1
        JSR PSTR
        JSR PDRV
        LDX #MDONE2
        JSR PSTR
        LDD NBLK        ; (bloki - 2) * 2 KB na pliki
        SUBD #2
        ASLB
        ROLA
        JSR PDEC
        LDX #MDONE3
        JSR PSTR
        JSR NEWL
        BRA QUIT
WERR    LDX #MWERR
        JSR PSTR
        JSR NEWL
QUIT    LDB #DRV_RST
        JMP BDOS

USAGE   LDX #MUSE
        JSR PSTR
        JMP NEWL

PDRV    LDA DRV
        ADDA #'A'
        JSR PCH
        LDA #':'
        JMP PCH

        INCLUDE "lib.inc"
        INCLUDE "dsk.inc"

MUSE    FCC "Uzycie: FORMAT d: [NAZWA [KB]]"
        FCB 0
MNEW1   FCC "Utworzyc dysk "
        FCB 0
MNEW2   FCC " ("
        FCB 0
MNEW3   FCC " KB) w napedzie "
        FCB 0
MYN     FCC " (T/N)? "
        FCB 0
MOLD1   FCC "Formatowac dysk "
        FCB 0
MOLD2   FCC " ("
        FCB 0
MOLD3   FCC ")? Wszystkie pliki zostana usuniete (T/N) "
        FCB 0
MSMALL  FCC "Dysk za maly"
        FCB 0
MWERR   FCC "Blad zapisu"
        FCB 0
MDONE1  FCC "Dysk "
        FCB 0
MDONE2  FCC " sformatowany, na pliki: "
        FCB 0
MDONE3  FCC " KB"
        FCB 0

DRV     RMB 1
KB      RMB 2
NBLK    RMB 2
LABEL   RMB 32
SEC     RMB 512
