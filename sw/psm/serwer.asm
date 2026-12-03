; =====================================================================
;  SERWER.COM - serwer sektorow: udostepnia dyski z biblioteki w sieci
; =====================================================================
;  Uruchamiany na Maszynie nr 254 (umownie) pod PS/M. Klienci podlaczaja
;  dyski poleceniem NET; serwer podlacza je do wolnych napedow B:-D:
;  (dysk juz podlaczony do napedu jest udostepniany z tego napedu).
;  Zasada: wielu czyta, jeden pisze. Dysk A: (systemowy) - tylko odczyt.
;  Esc lub Ctrl+C konczy prace serwera.
;
;  Zapytania na porcie 128, odpowiedzi na port 130 nadawcy:
;    'M' [b0: zapis][nazwa 16]  -> [stan][dysk][zapis 0/1][stacja piszaca]
;    'U' [dysk]                 -> [stan]
;    'R' [dysk][sektor 2]       -> 512 B danych albo [stan]
;    'W' [dysk][sektor 2][polowa 0/1][256 B] -> [stan]
;  Stan: 0 ok, 1 brak dysku, 2 brak wolnego napedu, 3 dysk zajety,
;        4 zle zapytanie, 5 blad dysku, 6 tylko do odczytu
        INCLUDE "psm.inc"
        INCLUDE "../rom.inc"

SPORT   EQU 128
CPORT   EQU 130

        ORG TPA
START   LDA NMYST
        BNE S1
        LDX #MNONET
        JSR PSTR
        JMP NEWL
S1      LDB #DRV_RST    ; zapisz bufory systemu
        JSR BDOS
        LDX #MHELLO
        JSR PSTR
        LDB NMYST
        CLRA
        JSR PDEC
        LDX #MHELLO2
        JSR PSTR
        JSR NEWL
        CLR WRITER
        CLR WRITER+1
        CLR WRITER+2
        CLR WRITER+3
        LDD #0
        STD NREQ
        LDA #SPORT
        STA NPORT
        LDA #3          ; otworz port
        STA NSTAT

LOOP    LDA #$FF        ; klawisz?
        LDB #C_RAWIO
        JSR BDOS
        TSTA
        BEQ L2
        CMPA #27
        BEQ QUIT
        CMPA #3
        BEQ QUIT
L2      LDA NSTAT
        BITA #$40
        BEQ LOOP
        LDX #RX
        STX NDMA
        LDA #2
        STA NSTAT
        LDA NRES
        BNE LOOP
        LDA NRXPRT
        CMPA #SPORT
        BNE LOOP
        LDA NRXSRC
        STA SRC
        LDD NREQ
        ADDD #1
        STD NREQ
        LDA RX
        CMPA #'R'
        LBEQ DOREAD
        CMPA #'W'
        LBEQ DOWRIT
        CMPA #'M'
        LBEQ DOMNT
        CMPA #'U'
        LBEQ DOUMNT
BADREQ  LDA #4
        BRA RSTAT

QUIT    LDA #SPORT
        STA NPORT
        LDA #4          ; zamknij port
        STA NSTAT
        LDX #MBYE
        JSR PSTR
        LDD NREQ
        JSR PDEC
        JSR NEWL
        LDB #DRV_RST
        JMP BDOS

; odpowiedz: stan A (1 bajt)
RSTAT   STA TX
        LDX #TX
        LDD #1
; odpowiedz: D bajtow spod X do nadawcy, port 130
REPLY   STD NLEN
        STX NDMA
        LDA SRC
        STA NDST
        LDA #CPORT
        STA NPORT
        LDA #1
        STA NSTAT
RP1     LDA NSTAT
        BMI RP1
        LBRA LOOP

; numer dysku z RX+1 -> DSEL; C=1 (i odpowiedz) gdy zly lub pusty
SELDRV  LDA RX+1
        CMPA #3
        BHI SD9
        STA DSEL
        LDA DCMD
        BPL SD9
        ANDCC #$FE
        RTS
SD9     LEAS 2,S        ; bez powrotu: odpowiedz "brak dysku"
        LDA #1
        BRA RSTAT

DOREAD  BSR SELDRV
        LDD RX+2
        LDX #SEC
        JSR DREAD
        BCS DKERR
        LDD #512
        BRA REPLY
DKERR   LDA #5
        BRA RSTAT

DOWRIT  BSR SELDRV
        LDX #WRITER     ; czy ta stacja moze pisac?
        LDB RX+1
        ABX
        LDA ,X
        BEQ ROERR
        CMPA SRC
        BNE ROERR
        LDD RX+2        ; odczyt - zmiana polowy - zapis
        LDX #SEC
        JSR DREAD
        BCS DKERR
        LDU #SEC
        TST RX+4
        BEQ DW1
        LEAU 256,U
DW1     LDY #RX+5
        CLRB
DW2     LDA ,Y+
        STA ,U+
        DECB
        BNE DW2
        LDD RX+2
        LDX #SEC
        JSR DWRITE
        BCS DKERR
        CLRA
        LBRA RSTAT
ROERR   LDA #6
        LBRA RSTAT

; 'M': znajdz dysk w napedach albo podlacz do wolnego
DOMNT   CLR RX+17       ; nazwa najwyzej 15 znakow
        CLR DRV
DM1     LDA DRV         ; czy juz jest w ktoryms napedzie?
        STA DSEL
        JSR CLRREC
        LDA #$15
        JSR DKINFO
        BCS DM3
        LDX #REC
        LDU #RX+2
        LDB #16
DM2     LDA ,X+
        CMPA ,U+
        BNE DM3
        TSTA
        BEQ DMFND
        DECB
        BNE DM2
        BRA DMFND
DM3     INC DRV
        LDA DRV
        CMPA #4
        BLO DM1
        LDA #1          ; wolny naped B:-D:
        STA DRV
DM4     LDA DRV
        STA DSEL
        LDA DCMD
        BPL DM5
        INC DRV
        LDA DRV
        CMPA #4
        BLO DM4
        LDA #2          ; brak wolnego napedu
        LBRA RSTAT
DM5     JSR CLRREC
        LDX #RX+2
        LDU #REC
        LDB #16
DM6     LDA ,X+
        STA ,U+
        DECB
        BNE DM6
        LDA #$13
        JSR DKINFO
        BCC DMFND
        LDA DERR        ; kod kontrolera = stan (1 brak, 3 zajety, 4 zla nazwa)
        CMPA #6
        BLS DM7
        LDA #5
DM7     LBRA RSTAT
DMFND   CLR TX+2        ; prawo zapisu
        LDX #WRITER
        LDB DRV
        ABX
        LDA RX+1
        BITA #1
        BEQ DM9
        TST DRV         ; A: - tylko odczyt
        BEQ DM9
        LDA ,X
        BEQ DM8
        CMPA SRC
        BNE DM9
DM8     LDA SRC
        STA ,X
        INC TX+2
DM9     CLR TX
        LDA DRV
        STA TX+1
        LDA ,X
        STA TX+3
        BSR LOGSTN      ; "Stacja 1: DANE (B:) zapis"
        LDX #RX+2
        JSR PSTR
        LDX #MOPEN
        JSR PSTR
        LDA DRV
        ADDA #'A'
        JSR PCH
        LDX #MRW
        TST TX+2
        BNE DM10
        LDX #MRO
DM10    JSR PSTR
        JSR NEWL
        LDX #TX
        LDD #4
        LBRA REPLY

; 'U': stacja konczy prace z dyskiem
DOUMNT  LDA RX+1
        CMPA #3
        LBHI BADREQ
        LDX #WRITER
        LDB RX+1
        ABX
        LDA ,X
        CMPA SRC
        BNE DU1
        CLR ,X
DU1     BSR LOGSTN
        LDX #MCLOSE
        JSR PSTR
        LDA RX+1
        ADDA #'A'
        JSR PCH
        LDA #':'
        JSR PCH
        JSR NEWL
        CLRA
        LBRA RSTAT

; "Stacja N: "
LOGSTN  LDX #MSTN
        JSR PSTR
        LDB SRC
        CLRA
        JSR PDEC
        LDX #MCOL
        JMP PSTR

; rozkaz biblioteki A z rekordem REC (bez komunikatow) -> C=1 blad
DKINFO  LDX #REC
        STX DDMA
        STA DCMD
        LDA DCMD
        BITA #$40
        BNE DKI9
        ANDCC #$FE
        RTS
DKI9    ORCC #1
        RTS

        INCLUDE "lib.inc"
        INCLUDE "dsk.inc"

MNONET  FCC "Siec wylaczona - ustaw numer stacji (w monitorze: N 254 NAZWA)"
        FCB 0
MHELLO  FCC "Serwer dyskow PS/M: stacja "
        FCB 0
MHELLO2 FCC ", port 128. Esc konczy."
        FCB 0
MBYE    FCC "Serwer zatrzymany, zapytan: "
        FCB 0
MSTN    FCC "Stacja "
        FCB 0
MCOL    FCC ": "
        FCB 0
MOPEN   FCC " w "
        FCB 0
MRW     FCC ": zapis"
        FCB 0
MRO     FCC ": odczyt"
        FCB 0
MCLOSE  FCC "koniec pracy z "
        FCB 0

SRC     RMB 1
DRV     RMB 1
NREQ    RMB 2
WRITER  RMB 4           ; stacja piszaca na dysku w napedzie 0-3
TX      RMB 4
RX      RMB 520
SEC     RMB 512
