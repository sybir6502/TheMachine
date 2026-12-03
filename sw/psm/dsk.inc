; =====================================================================
;  PS/M - biblioteka dyskow (kontroler $FF20); wymaga rom.inc i lib.inc
; =====================================================================
;  REC     rekord opisu dysku (64 B): nazwa 0-15, etykieta 16-47,
;          sektory 48-50, naped 51 ($FF = zaden)
;  CLRREC  zeruje REC
;  RECNM   nazwa dysku z tekstu U do REC (do spacji, maks. 15 znakow)
;  DKCMD   rozkaz A z rekordem REC; blad: komunikat i C=1
;  DKMSG   komunikat bledu kontrolera nr B

CLRREC  PSHS D,X
        LDX #REC
        LDB #64
DSK_C1     CLR ,X+
        DECB
        BNE DSK_C1
        LDA #$FF
        STA REC+51
        PULS D,X,PC

RECNM   JSR SKIPS
        LDX #REC
        LDB #15
DSK_R1     LDA ,U
        BEQ DSK_R9
        CMPA #' '
        BEQ DSK_R9
        STA ,X+
        LEAU 1,U
        DECB
        BNE DSK_R1
DSK_R9     RTS

DKCMD   LDX #REC
        STX DDMA
        STA DCMD
        LDA DCMD
        BITA #$40
        BNE DSK_E
        ANDCC #$FE
        RTS
DSK_E     LDB DERR
        BSR DKMSG
        ORCC #1
        RTS

DKMSG   DECB            ; kod 1..7
        CMPB #6
        BLS DSK_M1
        LDB #4
DSK_M1     ASLB
        LDX #DKMSGS
        ABX
        LDX ,X
        JSR PSTR
        JMP NEWL

DKMSGS  FDB DM_NF,DM_EX,DM_BSY,DM_INV,DM_IO,DM_UNS,DM_EMP
DM_NF   FCC "Nie ma takiego dysku"
        FCB 0
DM_EX   FCC "Dysk juz istnieje"
        FCB 0
DM_BSY  FCC "Dysk jest podlaczony"
        FCB 0
DM_INV  FCC "Zla nazwa lub rozmiar"
        FCB 0
DM_IO   FCC "Blad dysku"
        FCB 0
DM_UNS  FCC "Brak biblioteki dyskow"
        FCB 0
DM_EMP  FCC "Naped pusty"
        FCB 0

REC     RMB 64
