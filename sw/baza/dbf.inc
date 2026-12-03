; =====================================================================
;  BAZA - pliki .DBF (dBASE III/IV): naglowek, pola, rekordy
; =====================================================================
;  Plik czytany i pisany bajtami przez bufor jednego rekordu CP/M (128 B),
;  operacjami swobodnymi (F_RREAD/F_RWRIT). Po kazdej zmianie DBSYNC
;  zapisuje naglowek i zamyka plik (wpis katalogu aktualny).
;
;  Tablica pol FTAB (16 B na pole): nazwa 0-10, typ 11, dlugosc 12,
;  miejsca 13, przesuniecie w rekordzie 14-15
F_NAME  EQU 0
F_TYPE  EQU 11
F_LEN   EQU 12
F_DEC   EQU 13
F_OFS   EQU 14
FSIZE   EQU 16
MAXFLD  EQU 64
MAXREC  EQU 1024

; ---------------------------------------------------------------------
;  Bajty pliku
; ---------------------------------------------------------------------
; FSECT: sektor z bajtem FOFF w CBUF -> X = adres bajtu
FSECT   LDA FOFF+2
        ROLA
        LDD FOFF
        ROLB
        ROLA            ; D = FOFF / 128
        CMPD CSEC
        BEQ FSC1
        PSHS D
        JSR FFLUSH
        PULS D
        JSR FLOAD
FSC1    LDB FOFF+2
        ANDB #$7F
        LDX #CBUF
        ABX
        RTS

; FLOAD: sektor D do CBUF (poza plikiem: $1A)
FLOAD   STD CSEC
        STD DBFCB+FCB_R+1
        CLR DBFCB+FCB_R
        JSR SETDMA
        LDX #DBFCB
        LDB #F_RREAD
        JSR BDOS
        TSTA
        BEQ FLD9
        CMPA #6
        LBEQ EBIG
        LDX #CBUF
        LDB #128
        LDA #$1A
        JSR FILLB
FLD9    CLR CDIRTY
        RTS

SETDMA  LDX #CBUF
        LDB #F_DMA
        JMP BDOS

; FFLUSH: zapisz zmieniony sektor
FFLUSH  TST CDIRTY
        BEQ FFL9
        CLR CDIRTY
        LDD CSEC
        STD DBFCB+FCB_R+1
        CLR DBFCB+FCB_R
        BSR SETDMA
        LDX #DBFCB
        LDB #F_RWRIT
        JSR BDOS
        TSTA
        BEQ FFL9
        CLR DBOPEN      ; plik niezdatny do dalszej pracy
        LDX #M_DFULL
        JMP ERR
FFL9    RTS

; FGETB: bajt spod FOFF -> A, FOFF++
FGETB   PSHS B,X
        JSR FSECT
        LDA ,X
        BSR FINC
        PULS B,X,PC

; FPUTB: A pod FOFF, FOFF++
FPUTB   PSHS D,X
        JSR FSECT
        LDA ,S
        STA ,X
        LDA #1
        STA CDIRTY
        BSR FINC
        PULS D,X,PC

FINC    INC FOFF+2
        BNE FIN9
        INC FOFF+1
        BNE FIN9
        INC FOFF
FIN9    RTS

; FSEEK: FOFF = D (16 bitow)
FSEEK   STD FOFF+1
        CLR FOFF
        RTS

; FRD: D bajtow do X;  FWR: D bajtow spod X
FRD     STD FCNT
FRD1    LDD FCNT
        BEQ FRD9
        SUBD #1
        STD FCNT
        BSR FGETB
        STA ,X+
        BRA FRD1
FRD9    RTS

FWR     STD FCNT
FWR1    LDD FCNT
        BEQ FRD9
        SUBD #1
        STD FCNT
        LDA ,X+
        BSR FPUTB
        BRA FWR1

; FGETW: slowo LE -> D
FGETW   BSR FGETB
        TFR A,B
        BSR FGETB
        RTS
; FPUTW: D jako slowo LE
FPUTW   PSHS A
        TFR B,A
        BSR FPUTB
        PULS A
        BRA FPUTB

; RECPOS: FOFF = HDRLEN + (D-1)*RECLEN
RECPOS  SUBD #1
        STD MX
        LDA MX+1
        LDB RECLEN+1
        MUL
        STD MPR+2
        LDA MX
        LDB RECLEN
        MUL
        STD MPR
        LDA MX+1
        LDB RECLEN
        MUL
        ADDD MPR+1
        STD MPR+1
        BCC RCP1
        INC MPR
RCP1    LDA MX
        LDB RECLEN+1
        MUL
        ADDD MPR+1
        STD MPR+1
        BCC RCP2
        INC MPR
RCP2    LDD MPR+2
        ADDD HDRLEN
        STD FOFF+1
        LDA MPR+1
        ADCA #0
        STA FOFF
        RTS

; ---------------------------------------------------------------------
;  Rekordy
; ---------------------------------------------------------------------
; RDCUR: wczytaj rekord RECNO do RECBUF
RDCUR   LDD RECNO
        BSR RECPOS
        LDX #RECBUF
        LDD RECLEN
        JMP FRD

; WRCUR: zapisz RECBUF jako rekord RECNO
WRCUR   LDD RECNO
        BSR RECPOS
        LDX #RECBUF
        LDD RECLEN
        JMP FWR

; BLANKR: RECBUF = pusty rekord (spacje)
BLANKR  LDX #RECBUF
        LDD RECLEN
BLR1    PSHS D
        LDA #' '
        STA ,X+
        PULS D
        SUBD #1
        BNE BLR1
        RTS

; GOREC: przejdz do rekordu D (poza 1..NREC: koniec pliku)
GOREC   CLR ISEOF
        CLR ISBOF
        CMPD #0
        BEQ GOEOF
        CMPD NREC
        BHI GOEOF
        STD RECNO
        BRA RDCUR
GOEOF   LDD NREC
        ADDD #1
        STD RECNO
        LDA #1
        STA ISEOF
        BRA BLANKR

; ISDEL: Z=0 gdy rekord w RECBUF usuniety
ISDEL   LDA RECBUF
        CMPA #'*'
        BEQ ISD1
        CLRA
        RTS
ISD1    LDA #1
        RTS

; SKIPOK: Z=0 gdy biezacy rekord trzeba pominac (SET DELETED ON)
SKIPOK  TST SETDEL
        BEQ SKO9
        BSR ISDEL
SKO9    RTS

; GOTOP / GOBOT
GOTOP   LDD #1
        BSR GOREC
GT1     TST ISEOF
        BNE GT9
        BSR SKIPOK
        BEQ GT9
        LDD RECNO
        ADDD #1
        BSR GOREC
        BRA GT1
GT9     LDD NREC
        BNE GT10
        LDA #1
        STA ISBOF
GT10    RTS

GOBOT   LDD NREC
GB1     STD GBN
        BEQ GOREC       ; brak rekordow: koniec pliku
        BSR GOREC
        BSR SKIPOK
        BEQ GB9
        LDD GBN
        SUBD #1
        BRA GB1
GB9     RTS

; SKIP1: nastepny rekord (z konca pliku: blad)
SKIP1   TST ISEOF
        LBNE EEOF
        CLR ISBOF
SK1A    LDD RECNO
        ADDD #1
        JSR GOREC
        TST ISEOF
        BNE SK1B
        BSR SKIPOK
        BNE SK1A
SK1B    RTS

; SKIPB1: poprzedni rekord (przed pierwszym: poczatek pliku)
SKIPB1  TST ISBOF
        LBNE EBOF
        LDD RECNO
SKB1    STD GBN
        CMPD #1
        BLS SKB8
        SUBD #1
        JSR GOREC
        BSR SKIPOK
        BEQ SKB9
        LDD RECNO
        BRA SKB1
SKB8    JSR GOTOP       ; przed pierwszym rekordem
        LDA #1
        STA ISBOF
SKB9    RTS

; ---------------------------------------------------------------------
;  Otwieranie, tworzenie, zapis naglowka
; ---------------------------------------------------------------------
; PFNAME: nazwa pliku z tekstu Y do FCB X (typ domyslny .DBF)
PFNAME  STX PFP+2
        JSR SKSP
        TSTA
        LBEQ ESYN
        STY PFP
        LDX #PFP
        LDB #F_PARSE
        JSR BDOS
        TFR D,Y
        LDX PFP+2
        LDA 1,X
        CMPA #' '
        LBEQ ESYN
        LDA 9,X
        CMPA #' '
        BNE PFNM9
        LDD #$4442      ; "DB"
        STD 9,X
        LDA #'F'
        STA 11,X
PFNM9   CLR FCB_CR,X
        RTS

; DBCLOSE: zapisz i zamknij baze
DBCLOSE TST DBOPEN
        BEQ DBC9
        JSR DBSYNC
        CLR DBOPEN
        CLR NFLD
DBC9    RTS

; DBSYNC: zapisz naglowek (gdy zmieniony), bufor i wpis katalogu
DBSYNC  TST DBOPEN
        BEQ DBS9
        TST DBDIRTY
        BEQ DBS2
        CLR DBDIRTY
        LDD #1
        JSR FSEEK
        LDD TODAY
        JSR N2DMY
        LDD DY
        SUBD #1900
        TFR B,A
        JSR FPUTB
        LDA DM
        JSR FPUTB
        LDA DD
        JSR FPUTB
        LDD NREC
        JSR FPUTW
        LDD #0
        JSR FPUTW
DBS2    JSR FFLUSH
        LDX #DBFCB
        LDB #F_CLOSE
        JSR BDOS
DBS9    RTS

; DBOPENF: otworz plik z DBFCB i wczytaj opis pol
DBOPENF LDX #DBFCB
        LDB #F_OPEN
        JSR BDOS
        INCA
        LBEQ ENOFILE
        LDD #$FFFF
        STD CSEC
        CLR CDIRTY
        CLR DBDIRTY
        LDD #0
        JSR FSEEK
        JSR FGETB
        STA DBVER
        ANDA #7
        CMPA #3
        LBNE EBADDB
        JSR FGETB       ; data zmiany
        TFR A,B
        CLRA
        ADDD #1900
        STD DY
        JSR FGETB
        STA DM
        JSR FGETB
        STA DD
        JSR DMY2N
        BCC DBO1
        LDD #0
DBO1    STD DBDATE
        JSR FGETW
        STD NREC
        JSR FGETW
        CMPD #0
        LBNE EBIG
        JSR FGETW
        STD HDRLEN
        JSR FGETW
        STD RECLEN
        CMPD #MAXREC
        LBHI EBIG
        CLR NFLD
        LDD #1
        STD FOFS
        LDU #FTAB
        LDD #32
        JSR FSEEK
DBO2    JSR FGETB       ; $0D konczy opis pol
        CMPA #$0D
        BEQ DBO5
        LDB NFLD
        CMPB #MAXFLD
        LBHS EBADDB
        STA FDESC
        LDX #FDESC+1
        LDD #31
        JSR FRD
        LDX #FDESC
        LDB #11
        PSHS U
        JSR MOVEB
        PULS U
        LDA FDESC+11
        CMPA #'F'       ; zmiennoprzecinkowe jak N
        BNE DBO3
        LDA #'N'
DBO3    STA F_TYPE,U
        LDD FDESC+16
        STD F_LEN,U
        LDD FOFS
        STD F_OFS,U
        LDB F_LEN,U
        CLRA
        ADDD FOFS
        STD FOFS
        LEAU FSIZE,U
        INC NFLD
        BRA DBO2
DBO5    LDD FOFS
        CMPD RECLEN
        LBNE EBADDB
        LDA #1
        STA DBOPEN
        JMP GOTOP

; FLDFIND: pole o nazwie WORD -> X wpis, C=1; C=0 brak
FLDFIND TST DBOPEN
        BEQ FFN0
        LDX #FTAB
        LDB NFLD
        BEQ FFN0
FFN1    PSHS B
        JSR NAMEEQ
        PULS B
        BEQ FFN8
        LEAX FSIZE,X
        DECB
        BNE FFN1
FFN0    ANDCC #$FE
        RTS
FFN8    ORCC #1
        RTS

; NAMEEQ: Z=1 gdy 11 B spod X rowne WORD
NAMEEQ  PSHS X,U
        LDU #WORD
        LDB #11
NQ1     LDA ,X+
        CMPA ,U+
        BNE NQ9
        DECB
        BNE NQ1
NQ9     PULS X,U,PC

; FADDR: X = wpis pola -> U = adres pola w RECBUF, B = dlugosc
FADDR   LDU #RECBUF
        LDD F_OFS,X
        LEAU D,U
        LDB F_LEN,X
        RTS

; ---------------------------------------------------------------------
;  Wartosci pol
; ---------------------------------------------------------------------
; FLDGET: wartosc pola X do komorki U
FLDGET  PSHS X,Y,U
        STU FGU
        LDA F_TYPE,X
        CMPA #'N'
        BEQ FG_N
        CMPA #'D'
        BEQ FG_D
        CMPA #'L'
        BEQ FG_L
        CMPA #'M'
        BEQ FG_M
        JSR FADDR       ; C i inne: tekst w rekordzie
        TFR U,D
        LDU FGU
        STD V_P,U
        LDA ,X
        LDA F_LEN,X
        STA V_L,U
        LDA #'C'
        STA V_T,U
        PULS X,Y,U,PC
FG_M    LDU FGU
        LDD #M_MEMO
        STD V_P,U
        LDA #4
        STA V_L,U
        LDA #'C'
        STA V_T,U
        PULS X,Y,U,PC
FG_N    JSR FADDR
        PSHS X
        TFR U,X
        LDU #FGTXT
        JSR MOVEB
        CLR ,U
        PULS X
        LDY #FGTXT
        LDA F_LEN,X
        LDB F_DEC,X
        LDX FGU
        PSHS D
        JSR NPARSE      ; puste pole lub bledne: 0
        PULS D
        STA V_W,X
        STB V_D,X
        PULS X,Y,U,PC
FG_D    JSR FADDR
        TFR U,X
        JSR DLOAD
        LDU FGU
        STD V_B,U
        LDA #'D'
        STA V_T,U
        PULS X,Y,U,PC
FG_L    JSR FADDR
        LDA ,U
        LDB #1
        CMPA #'T'
        BEQ FGL1
        CMPA #'t'
        BEQ FGL1
        CMPA #'Y'
        BEQ FGL1
        CMPA #'y'
        BEQ FGL1
        CLRB
FGL1    LDU FGU
        STB V_B,U
        LDA #'L'
        STA V_T,U
        PULS X,Y,U,PC

; FLDPUT: wartosc z komorki U do pola X w RECBUF (zgodnosc typow)
FLDPUT  PSHS X,Y,U
        STU FGU
        LDA F_TYPE,X
        CMPA #'M'
        LBEQ ETYPE
        CMPA V_T,U
        LBNE ETYPE
        CMPA #'N'
        BEQ FP_N
        CMPA #'D'
        BEQ FP_D
        CMPA #'L'
        BEQ FP_L
        JSR FADDR       ; C: kopia i spacje do konca pola
        STB FPL
        LDX FGU
        LDB V_L,X
        LDX V_P,X
        CMPB FPL
        BLS FPC1
        LDB FPL
FPC1    PSHS B
        JSR MOVEB
        LDB FPL
        SUBB ,S+
        LDA #' '
        TFR U,X
        JSR FILLB
        PULS X,Y,U,PC
FP_N    LDA F_DEC,X
        LDB F_LEN,X
        PSHS X
        LDX FGU
        JSR NTOS
        PULS X
        LBCS EOVF
        JSR FADDR
        LDX #NSTR
        JSR MOVEB
        PULS X,Y,U,PC
FP_D    JSR FADDR
        TFR U,X
        LDU FGU
        LDD V_B,U
        JSR DSTOR
        PULS X,Y,U,PC
FP_L    JSR FADDR
        LDX FGU
        LDA #'F'
        TST V_B,X
        BEQ FPL1
        LDA #'T'
FPL1    STA ,U
        PULS X,Y,U,PC

; FWIDTH: szerokosc wyswietlania pola X -> B
FWIDTH  LDB F_LEN,X
        LDA F_TYPE,X
        CMPA #'D'
        BNE FW1
        LDB #10
FW1     CMPA #'L'
        BNE FW2
        LDB #3
FW2     CMPA #'M'
        BNE FW3
        LDB #4
FW3     RTS
