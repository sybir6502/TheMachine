; =====================================================================
;  BAZA.COM - baza danych dla PS/M wzorowana na dBASE IV (etap 1)
; =====================================================================
;  Pliki .DBF (dBASE III/IV, pola C N D L), polecenia z kropki:
;  CREATE USE CLOSE APPEND LIST DISPLAY GO SKIP REPLACE DELETE RECALL
;  PACK ZAP LOCATE CONTINUE ? ?? STORE = RELEASE SET DIR CLEAR HELP QUIT
;  Liczby: dziesietne BCD, 14 cyfr calkowitych i 6 po przecinku.
        INCLUDE "../psm/psm.inc"

; pamiec (program od $1000)
STACK   EQU $7C00       ; stos procesora (w dol)
VSTK    EQU $7C00       ; stos wartosci: 64 komorki
VSTKE   EQU $8000
TMPS    EQU $8000       ; napisy tymczasowe
TMPE    EQU $9000
HEAP    EQU $9000       ; napisy zmiennych
HEAPE   EQU $B000
VARTAB  EQU $B000       ; 64 zmienne po 32 B
VE_CAP  EQU 11
VE_VAL  EQU 16
VESIZE  EQU 32
MAXVAR  EQU 64
RECBUF  EQU $B800       ; biezacy rekord (do 1024 B)
FTAB    EQU $BC00       ; opis pol (64 x 16 B)
MAXCOL  EQU 16
DEFDATE EQU 29220       ; 01.01.1980 (brak zegara: SET DATE TO)

        ORG TPA
START   LDS #STACK
        LDX #VARS
ST0     CLR ,X+
        CMPX #VARSE
        BLO ST0
        LDA #2
        STA DECIM
        LDA #1
        STA ATBOL
        LDD #DEFDATE
        STD TODAY
        JSR VCLRALL
        LDX #M_HELLO
        JSR OMSG
        LDX #M_HELLO2
        JSR OMSG
        LDY #TBUF+1     ; BAZA plik: od razu USE
        JSR SKSP
        TSTA
        BEQ PROMPT
        JSR CUSE

PROMPT  LDS #STACK
        CLR KWEXACT
        TST ATBOL
        BNE PR1
        JSR ONL
PR1     LDX #M_DOT
        JSR OSTR
        LDA #250
        JSR INLINE
        JSR UPLINE
        TFR X,Y
        BSR DOCMD
        BRA PROMPT

; DOCMD: wykonaj polecenie z tekstu Y
DOCMD   JSR SKSP
        TSTA
        BEQ DC9
        CMPA #'?'
        LBEQ CMDQ
        CMPA #'*'
        BEQ DC9
        JSR ISDIG
        LBCS CGON
        JSR GETID
        LBCC ESYN
        JSR SKSP
        CMPA #'='       ; zmienna = wyrazenie
        BNE DC2
        LDA 1,Y
        CMPA #'='
        BEQ DC2
        LEAY 1,Y
        JSR SAVEW
        JSR EVALY
        JSR ENDCHK
        JSR RESTW
        TFR X,U
        JMP VARSET
DC2     LDX #CMDTAB
        JSR KWFIND
        LBCC ENOCMD
        JMP ,X
DC9     RTS

SAVEW   PSHS D,X,U
        LDX #WORD
        LDU #VNAME
SVW1    LDB #11
        JSR MOVEB
        PULS D,X,U,PC
RESTW   PSHS D,X,U
        LDX #VNAME
        LDU #WORD
        BRA SVW1

NEEDDB  TST DBOPEN
        LBEQ ENODB
        RTS

; ISKWX: slowo X (cale) w tekscie? C=1 i Y za nim
ISKWX   LDA #1
        STA KWEXACT
        JSR ISKW
        PSHS CC
        CLR KWEXACT
        PULS CC,PC

; ---------------------------------------------------------------------
;  ? ?? - wypisanie wartosci
; ---------------------------------------------------------------------
CMDQ    LEAY 1,Y
        LDA ,Y
        CMPA #'?'
        BNE CQ0
        LEAY 1,Y
        BRA CQ1
CQ0     TST ATBOL
        BNE CQ0A
        JSR ONL
CQ0A    JSR SKSP
        TSTA
        BNE CQ2
        JMP ONL         ; samo "?": pusta linia
CQ1     JSR SKSP
        TSTA
        BEQ CQ9
CQ2     JSR EVALY
        JSR OVAL
        JSR SKSP
        CMPA #','
        BNE CQ8
        LEAY 1,Y
        JSR OSP
        BRA CQ2
CQ8     JMP ENDCHK
CQ9     RTS

; VFMT: komorka X jako tekst -> X adres, B dlugosc
VFMT    LDA V_T,X
        CMPA #'C'
        BNE VFM1
        LDB V_L,X
        LDX V_P,X
        RTS
VFM1    CMPA #'N'
        BNE VFM2
        LDA V_D,X
        LDB V_W,X
        JSR NTOS
        LDX #NSTR
        RTS
VFM2    CMPA #'D'
        BNE VFM3
        LDD V_B,X
        JSR DTXT
        LDX #DSTR
        LDB #10
        RTS
VFM3    LDB V_B,X
        LDX #S_TRUE
        TSTB
        BNE VFM4
        LDX #S_FALSE
VFM4    LDB #3
        RTS

OVAL    BSR VFMT
        JMP OSTRN

; OPADW: po tekscie dlugosci B w kolumnie szerokosci A: spacje + 1 odstep
OPADW   STB OPT
        SUBA OPT
        BHS OPW1
        CLRA
OPW1    INCA
OPW2    JSR OSP
        DECA
        BNE OPW2
        RTS

; ODECN: liczba D w polu A znakow
ODECN   STA OW
        JMP ODECW

; OFN: nazwa pliku 11 B spod X jako NAZWA.TYP
OFN     PSHS D,X
        LDB #8
OFN1    LDA ,X+
        ANDA #$7F
        CMPA #' '
        BEQ OFN2
        JSR OCH
OFN2    DECB
        BNE OFN1
        LDA ,X
        ANDA #$7F
        CMPA #' '
        BEQ OFN9
        LDA #'.'
        JSR OCH
        LDB #3
OFN3    LDA ,X+
        ANDA #$7F
        CMPA #' '
        BEQ OFN4
        JSR OCH
OFN4    DECB
        BNE OFN3
OFN9    PULS D,X,PC

; NAMELEN: dlugosc nazwy pola X -> B
NAMELEN CLRB
NML1    LDA B,X
        BEQ NML9
        INCB
        CMPB #10
        BLO NML1
NML9    RTS

; FCOLW: szerokosc kolumny pola X (wartosc lub nazwa) -> B
FCOLW   JSR FWIDTH
        PSHS B
        BSR NAMELEN
        CMPB ,S
        BHS FCW1
        LDB ,S
FCW1    LEAS 1,S
        RTS

; ---------------------------------------------------------------------
;  Zakres i warunki: [ALL | NEXT n | RECORD n | REST] [FOR w] [WHILE w] [OFF]
;  A = 0: nic wiecej; 1: lista wyrazen (LIST); 2: pary "pole WITH w"
; ---------------------------------------------------------------------
PCLAUSE STA PCLX
        CLR SCMODE
        CLR OFFF
        CLR NCOL
        LDD #0
        STD FORS
        STD WHS
PC1     JSR SKSP
        TSTA
        LBEQ PC9
        PSHS Y
        JSR GETID
        BCC PC2
        LDA #1
        STA KWEXACT
        LDX #CLTAB
        JSR KWFIND
        PSHS CC
        CLR KWEXACT
        PULS CC
        BCC PC2
        LEAS 2,S
        JMP ,X
PC2     PULS Y
PCITEM  TST PCLX
        LBEQ ESYN
        LDB NCOL
        CMPB #MAXCOL
        LBHS ECMPLX
        LDA PCLX
        CMPA #2
        BNE PCI2
        JSR GETID       ; pole WITH wyrazenie
        LBCC ESYN
        JSR FLDFIND
        LBCC ENOFLD
        LDB NCOL
        ASLB
        LDU #COLF
        STX B,U
        LDX #K_WITH
        JSR ISKWX
        LBCC ESYN
PCI2    JSR SKSP
        PSHS Y
        JSR SKIPEXP
        CMPY ,S
        LBEQ ESYN
        LDB NCOL
        ASLB
        ASLB
        LDX #COLS
        ABX
        PULS D
        STD ,X
        STY 2,X
        INC NCOL
        JSR SKSP
        CMPA #','
        LBNE PC1
        LEAY 1,Y
        BRA PCITEM
PC9     RTS

PCALL   LDA #1
PCSET   STA SCMODE
        LBRA PC1
PCNEXT  JSR EVALI
        STD SCNUM
        LDA #2
        BRA PCSET
PCREC   JSR EVALI
        STD SCNUM
        LDA #3
        BRA PCSET
PCREST  LDA #4
        BRA PCSET
PCFOR   JSR SKSP
        STY FORS
        JSR SKIPEXP
        STY FORE
        CMPY FORS
        LBEQ ESYN
        LBRA PC1
PCWHILE JSR SKSP
        STY WHS
        JSR SKIPEXP
        STY WHE
        CMPY WHS
        LBEQ ESYN
        LBRA PC1
PCOFF   LDA #1
        STA OFFF
        LBRA PC1

; SCAN: wywoluje SCFN dla rekordow z zakresu (A = domyslny: 1 ALL, 2 NEXT 1)
;       -> SCCNT = liczba rekordow
SCAN    STA SCDEF
        CLR SCSTOP
        LDD #0
        STD SCCNT
        LDB SCMODE
        BNE SN1
        LDB SCDEF
        LDX WHS
        BEQ SN0
        LDB #4          ; WHILE: od biezacego
        BRA SN1
SN0     CMPB #2
        BNE SN1
        LDX FORS
        BEQ SN0A
        LDB #1          ; FOR bez zakresu: wszystkie
        BRA SN1
SN0A    LDX #1
        STX SCNUM
SN1     STB SCM
        CMPB #1
        BNE SN2
        JSR GOTOP
        BRA SNL
SN2     CMPB #3
        BNE SNL
        LDD SCNUM
        LBEQ ERANGE
        CMPD NREC
        LBHI ERANGE
        JSR GOREC
SNL     LDB SCM
        CMPB #2
        BNE SNL1
        LDD SCNUM
        BEQ SNE
SNL1    TST ISEOF
        BNE SNE
        LDD WHS
        BEQ SNL2
        LDX WHE
        STX EXEND
        JSR EVALL
        BCC SNE
SNL2    LDD FORS
        BEQ SNL3
        LDX FORE
        STX EXEND
        JSR EVALL
        BCC SNL4
SNL3    LDX SCFN
        JSR ,X
        LDD SCCNT
        ADDD #1
        STD SCCNT
        TST SCSTOP
        BNE SNE
SNL4    LDB SCM
        CMPB #3
        BEQ SNE
        CMPB #2
        BNE SNL5
        LDD SCNUM
        SUBD #1
        STD SCNUM
        BEQ SNE
SNL5    JSR BRKCHK
        JSR SKIP1
        BRA SNL1
SNE     RTS

; BRKCHK: Esc lub Ctrl+C przerywa
BRKCHK  LDB #C_BRK
        JSR BDOS
        TSTA
        LBNE EBRK
        RTS

; ---------------------------------------------------------------------
;  USE, CLOSE, CREATE
; ---------------------------------------------------------------------
CUSE    JSR DBCLOSE
        JSR SKSP
        TSTA
        BEQ CU9
        LDX #DBFCB
        JSR PFNAME
        JSR ENDCHK
        JMP DBOPENF
CU9     RTS

CCLOSE  JMP DBCLOSE

CCREATE JSR DBCLOSE
        LDX #DBFCB
        JSR PFNAME
        JSR ENDCHK
        LDX #DBFCB
        LDB #F_OPEN
        JSR BDOS
        INCA
        BEQ CR1
        JSR OFLUSH
        LDX #M_EXIST
        JSR ASKYN
        LBNE CR9X
        LDX #DBFCB
        LDB #F_DEL
        JSR BDOS
CR1     LDX #DBFCB+12
        LDB #24
        JSR BZERO
        LDX #M_CRH
        JSR OMSG
        CLR NFLD
        LDD #1
        STD FOFS
CR2     LDB NFLD
        CMPB #MAXFLD
        BHS CR5
        LDX #M_FLD
        JSR OSTR
        LDB NFLD
        INCB
        CLRA
        PSHS D
        LDA #2
        STA OW
        PULS D
        JSR ODECW
        LDX #M_COLSP
        JSR OSTR
        LDA #40
        JSR INLINE
        JSR UPLINE
        TFR X,Y
        JSR SKSP
        TSTA
        BEQ CR5
        LDB NFLD
        LDA #FSIZE
        MUL
        ADDD #FTAB
        TFR D,X
        JSR PFIELD
        BCC CR3
        LDX #M_BADF
        JSR OMSG
        BRA CR2
CR3     INC NFLD
        BRA CR2
CR5     TST NFLD
        BNE CR6
        LDX #M_NOFLDS
        JMP OMSG
CR6     LDX #DBFCB
        LDB #F_MAKE
        JSR BDOS
        INCA
        LBEQ EFULL
        LDD #$FFFF
        STD CSEC
        CLR CDIRTY
        LDD FOFS
        STD RECLEN
        LDB NFLD
        CLRA
        ADDD #1
        LDX #5
CR7     ASLB
        ROLA
        LEAX -1,X
        BNE CR7
        ADDD #1
        STD HDRLEN
        LDD #0
        JSR FSEEK
        LDA #3
        STA DBVER
        JSR FPUTB
        JSR PUTDATE
        LDD #0
        JSR FPUTW
        JSR FPUTW
        LDD HDRLEN
        JSR FPUTW
        LDD RECLEN
        JSR FPUTW
        LDB #20
        JSR PUTZ
        LDX #FTAB
        LDA NFLD
        STA LCNT
CR8     PSHS X
        LDD #11
        JSR FWR
        PULS X
        LDA F_TYPE,X
        JSR FPUTB
        LDB #4
        JSR PUTZ
        LDA F_LEN,X
        JSR FPUTB
        LDA F_DEC,X
        JSR FPUTB
        LDB #14
        JSR PUTZ
        LEAX FSIZE,X
        DEC LCNT
        BNE CR8
        LDA #$0D
        JSR FPUTB
        LDA #$1A
        JSR FPUTB
        LDD #0
        STD NREC
        LDD TODAY
        STD DBDATE
        CLR DBDIRTY
        LDA #1
        STA DBOPEN
        JSR DBSYNC
        JSR GOTOP
        LDX #M_CREATED
        JSR OSTR
        LDB NFLD
        CLRA
        JSR ODEC
        JMP ONL
CR9X    RTS

; PUTZ: B zer do pliku
PUTZ    CLRA
        JSR FPUTB
        DECB
        BNE PUTZ
        RTS

; PUTDATE: data TODAY jako 3 bajty RR MM DD
PUTDATE LDD TODAY
        JSR N2DMY
        LDD DY
        SUBD #1900
        TFR B,A
        JSR FPUTB
        LDA DM
        JSR FPUTB
        LDA DD
        JMP FPUTB

; PFIELD: opis pola "NAZWA,typ,dlugosc[,miejsca]" z Y do wpisu X; C=1 blad
PFIELD  STX PFX
        JSR GETID
        LBCC PFE
        LDX #FTAB
        LDB NFLD
        BEQ PFD2
PFD1    PSHS B
        JSR NAMEEQ
        PULS B
        LBEQ PFE
        LEAX FSIZE,X
        DECB
        BNE PFD1
PFD2    LDX #WORD
        LDU PFX
        LDB #11
        JSR MOVEB
        JSR PFSEP
        LDA ,Y+
        LDX PFX
        STA F_TYPE,X
        CLR F_DEC,X
        CMPA #'D'
        BNE PF1
        LDB #8
        BRA PF5
PF1     CMPA #'L'
        BNE PF2
        LDB #1
        BRA PF5
PF2     CMPA #'C'
        BEQ PF3
        CMPA #'N'
        BNE PFE
PF3     JSR PFSEP
        JSR YNUM
        BCS PFE
        TSTA
        BNE PFE
        TSTB
        BEQ PFE
        CMPB #254
        BHI PFE
        STB F_LEN,X
        LDA F_TYPE,X
        CMPA #'N'
        BNE PF6
        CMPB #19
        BHI PFE
        JSR SKSP
        TSTA
        BEQ PF6
        JSR PFSEP
        JSR YNUM
        BCS PFE
        TSTA
        BNE PFE
        TSTB
        BEQ PF4
        CMPB #15
        BHI PFE
        LDA F_LEN,X
        SUBA #2
        PSHS B
        CMPA ,S+
        BLO PFE
PF4     STB F_DEC,X
        BRA PF6
PF5     STB F_LEN,X
        JSR PFSEP       ; dlugosc dla D i L pomijana
        JSR YNUM
PF6     JSR SKSP
        TSTA
        BNE PFE
        LDX PFX
        LDD FOFS
        STD F_OFS,X
        LDB F_LEN,X
        CLRA
        ADDD FOFS
        CMPD #MAXREC
        BHI PFE
        STD FOFS
        ANDCC #$FE
        RTS
PFE     ORCC #1
        RTS
PFSEP   JSR SKSP
        CMPA #','
        BNE PFS9
        LEAY 1,Y
        JSR SKSP
PFS9    RTS

; ---------------------------------------------------------------------
;  APPEND [BLANK]
; ---------------------------------------------------------------------
CAPPEND JSR NEEDDB
        LDX #K_BLANK
        JSR ISKW
        BCC CAP1
        JSR ENDCHK
        JSR BLANKR
        JMP ADDREC
CAP1    JSR ENDCHK
CAP2    JSR BLANKR
        LDX #M_NEWREC
        JSR OSTR
        LDD NREC
        ADDD #1
        JSR ODEC
        LDX #M_NEWR2
        JSR OSTR
        JSR ONL
        LDX #FTAB
        STX APF
        CLR APN
CAP3    LDB APN
        CMPB NFLD
        BHS CAP8
        LDX APF
        LDA F_TYPE,X
        CMPA #'M'
        BEQ CAP7
        JSR OSTR
        LDB #11
        JSR OPADTO
        LDA #':'
        JSR OCH
        JSR OSP
        JSR FWIDTH
        CMPB #250
        BLS CAP3A
        LDB #250
CAP3A   LDA F_TYPE,X
        CMPA #'L'
        BNE CAP3B
        LDB #1
CAP3B   TFR B,A
        JSR INLINE
        TSTB
        BNE CAP4
        TST APN
        BEQ CAP9
        BRA CAP7
CAP4    JSR APCONV
        BCC CAP7
        LDX #M_BADV
        JSR OMSG
        BRA CAP3
CAP7    LDX APF
        LEAX FSIZE,X
        STX APF
        INC APN
        BRA CAP3
CAP8    JSR ADDREC
        LBRA CAP2
CAP9    RTS

; APCONV: tekst X (B znakow) do pola APF w RECBUF; C=1 zla wartosc
APCONV  STX APX
        STB APL
        LDX APF
        JSR FADDR       ; U = miejsce w rekordzie
        STU APU
        LDA F_TYPE,X
        CMPA #'N'
        BEQ APN1
        CMPA #'D'
        BEQ APD1
        CMPA #'L'
        BEQ APL1
        LDB F_LEN,X     ; C: kopia i spacje
        CMPB APL
        BLS APC1
        LDB APL
APC1    LDX APX
        JSR MOVEB
        LDX APF
        LDB F_LEN,X
        SUBB APL
        BLS APOK
        TFR U,X
        LDA #' '
        JSR FILLB
APOK    ANDCC #$FE
        RTS
APN1    LDY APX
        LDX #VSTK
        JSR NPARSE
        BCS APBAD
        JSR SKSP
        TSTA
        BNE APBAD
        LDU APF
        LDA F_DEC,U
        LDB F_LEN,U
        JSR NTOS
        BCS APBAD
        LDU APU
        LDX #NSTR
        JSR MOVEB
        BRA APOK
APD1    LDX APX
        LDB APL
        JSR DPARSE
        BCS APBAD
        LDX APU
        JSR DSTOR
        BRA APOK
APL1    LDA [APX]
        ANDA #$DF
        LDB #'T'
        CMPA #'T'
        BEQ APL2
        CMPA #'Y'
        BEQ APL2
        LDB #'F'
        CMPA #'F'
        BEQ APL2
        CMPA #'N'
        BNE APBAD
APL2    STB [APU]
        BRA APOK
APBAD   ORCC #1
        RTS

; ADDREC: dopisz RECBUF jako nowy rekord
ADDREC  LDD NREC
        CMPD #$FFFE
        LBHS EBIG
        ADDD #1
        STD RECNO
        STD NREC
        JSR WRCUR
        LDA #$1A
        JSR FPUTB
        CLR ISEOF
        CLR ISBOF
        LDA #1
        STA DBDIRTY
        JMP DBSYNC

; ---------------------------------------------------------------------
;  LIST / DISPLAY
; ---------------------------------------------------------------------
CLIST   LDA #1
        BRA CLS0
CDISP   LDA #2
CLS0    STA LDEF
        LDX #K_STRU
        JSR ISKW
        LBCS CSTRUCT
        LDX #K_MEMO
        JSR ISKW
        LBCS CMEMORY
        JSR NEEDDB
        LDA #1
        JSR PCLAUSE
        JSR LHEAD
        LDX #LROW
        STX SCFN
        LDA LDEF
        JMP SCAN

; COLX: X = wpis kolumny LI w COLS
COLX    LDB LI
        ASLB
        ASLB
        LDX #COLS
        ABX
        RTS

; COLEVAL: wartosc kolumny LI -> X
COLEVAL BSR COLX
        LDD 2,X
        STD EXEND
        LDD ,X
        JMP EVALSE

; COLTXT: tekst wyrazenia kolumny LI -> X, B (bez spacji na koncu)
COLTXT  BSR COLX
        LDD 2,X
        SUBD ,X
        LDX ,X
CTX1    TSTB
        BEQ CTX9
        DECB
        LDA B,X
        CMPA #' '
        BEQ CTX1
        INCB
CTX9    RTS

LHEAD   TST NCOL
        BNE LH5
        TST OFFF
        BNE LH9
        LDX #M_RECH
        JSR OSTR
        LDX #FTAB
        LDA NFLD
        STA LCNT
LH1     JSR FCOLW
        STB LW
        JSR NAMELEN
        JSR OSTRN
        LDA LW
        JSR OPADW
        LEAX FSIZE,X
        DEC LCNT
        BNE LH1
        JMP ONL
LH9     RTS
LH5     CLR LI          ; szerokosci kolumn z biezacego rekordu
LH6     LDB LI
        CMPB NCOL
        BHS LH7
        BSR COLEVAL
        JSR VFMT
        PSHS B
        BSR COLTXT
        CMPB ,S
        BHS LH6A
        LDB ,S
LH6A    LEAS 1,S
        LDX #COLW
        LDA LI
        STB A,X
        INC LI
        BRA LH6
LH7     TST OFFF
        BNE LH9
        LDX #M_RECH
        JSR OSTR
        CLR LI
LH8     LDB LI
        CMPB NCOL
        BHS LH8A
        JSR COLTXT
        JSR OSTRN
        LDX #COLW
        LDA LI
        LDA A,X
        JSR OPADW
        INC LI
        BRA LH8
LH8A    JMP ONL

LROW    TST OFFF
        BNE LR1
        LDA #7
        LDD RECNO
        PSHS A
        LDA #7
        STA OW
        PULS A
        JSR ODECW
        JSR OSP
        LDA RECBUF
        CMPA #'*'
        BEQ LR0
        LDA #' '
LR0     JSR OCH
LR1     TST NCOL
        BNE LR5
        LDX #FTAB
        LDA NFLD
        STA LCNT
LR2     JSR FCOLW
        STB LW
        PSHS X
        LDU #VSTK
        JSR FLDGET
        LDX #VSTK
        JSR VFMT
        JSR OSTRN
        LDA LW
        JSR OPADW
        PULS X
        LEAX FSIZE,X
        DEC LCNT
        BNE LR2
        JMP ONL
LR5     CLR LI
LR6     LDB LI
        CMPB NCOL
        BHS LR9
        JSR COLEVAL
        JSR VFMT
        JSR OSTRN
        LDX #COLW
        LDA LI
        LDA A,X
        JSR OPADW
        INC LI
        BRA LR6
LR9     JMP ONL

; DISPLAY STRUCTURE
CSTRUCT JSR ENDCHK
        JSR NEEDDB
        LDX #M_ST1
        JSR OSTR
        LDA DBFCB
        BEQ CST0
        ADDA #'A'-1
        JSR OCH
        LDA #':'
        JSR OCH
CST0    LDX #DBFCB+1
        JSR OFN
        JSR ONL
        LDX #M_ST2
        JSR OSTR
        LDD NREC
        JSR ODEC
        JSR ONL
        LDX #M_ST3
        JSR OSTR
        LDD DBDATE
        JSR DTXT
        LDX #DSTR
        JSR OSTR
        JSR ONL
        LDX #M_ST4
        JSR OSTR
        LDB #6
        JSR OPADTO
        LDX #M_ST5
        JSR OSTR
        LDB #18
        JSR OPADTO
        LDX #M_ST6
        JSR OSTR
        LDB #29
        JSR OPADTO
        LDX #M_ST7
        JSR OSTR
        JSR ONL
        LDX #FTAB
        CLR LI
CSR1    LDB LI
        CMPB NFLD
        BHS CSR5
        INCB
        CLRA
        PSHS D
        LDA #4
        STA OW
        PULS D
        JSR ODECW
        LDB #6
        JSR OPADTO
        JSR OSTR
        LDB #18
        JSR OPADTO
        LDA F_TYPE,X
        LDU #TYPTAB
CSR2    LDB ,U+
        BEQ CSR3
        CMPA -1,U
        BEQ CSR3
CSR2A   LDB ,U+
        BNE CSR2A
        BRA CSR2
CSR3    PSHS X
        TFR U,X
        TSTB
        BNE CSR3A
        LDX #M_TUNK
CSR3A   JSR OSTR
        PULS X
        LDB #29
        JSR OPADTO
        LDB F_LEN,X
        CLRA
        PSHS D
        LDA #4
        STA OW
        PULS D
        JSR ODECW
        LDA F_TYPE,X
        CMPA #'N'
        BNE CSR4
        LDB F_DEC,X
        CLRA
        PSHS D
        LDA #7
        STA OW
        PULS D
        JSR ODECW
CSR4    JSR ONL
        LEAX FSIZE,X
        INC LI
        LBRA CSR1
CSR5    LDX #M_ST8
        JSR OSTR
        LDB #29
        JSR OPADTO
        LDA #4
        STA OW
        LDD RECLEN
        JSR ODECW
        JMP ONL

; DISPLAY MEMORY
CMEMORY JSR ENDCHK
        CLR LCNT
        LDX #VARTAB
CMM1    TST ,X
        BEQ CMM5
        INC LCNT
        JSR OSTR
        LDB #11
        JSR OPADTO
        LDA VE_VAL+V_T,X
        JSR OCH
        JSR OSP
        JSR OSP
        PSHS X
        LEAX VE_VAL,X
        LDA V_T,X
        CMPA #'C'
        BNE CMM2
        LDA #'"'
        JSR OCH
        JSR OVAL
        LDA #'"'
        JSR OCH
        BRA CMM3
CMM2    JSR OVAL
CMM3    JSR ONL
        PULS X
CMM5    LEAX VESIZE,X
        CMPX #VARTAB+MAXVAR*VESIZE
        BLO CMM1
        LDX #M_MEM1
        JSR OSTR
        LDB LCNT
        CLRA
        JSR ODEC
        LDX #M_MEM2
        JSR OSTR
        LDB #MAXVAR
        SUBB LCNT
        CLRA
        JSR ODEC
        JMP ONL

; ---------------------------------------------------------------------
;  GO, SKIP
; ---------------------------------------------------------------------
CGO     JSR NEEDDB
        LDX #K_TOP
        JSR ISKW
        BCC CG1
        JSR ENDCHK
        JMP GOTOP
CG1     LDX #K_BOTT
        JSR ISKW
        BCC CG2
        JSR ENDCHK
        JMP GOBOT
CG2     LDX #K_RECORD
        JSR ISKW
CGON    JSR NEEDDB
        JSR EVALI
        PSHS D
        JSR ENDCHK
        PULS D
        CMPD #0
        LBEQ ERANGE
        CMPD NREC
        LBHI ERANGE
        JMP GOREC

CSKIP   JSR NEEDDB
        LDD #1
        STD SKN
        JSR SKSP
        TSTA
        BEQ CSK1
        JSR EVALN
        JSR NTOIS
        STD SKN
CSK1    JSR ENDCHK
        LDD SKN
        BMI CSK5
        BEQ CSK9
        TST ISEOF
        LBNE EEOF
CSK2    TST ISEOF
        BNE CSK9
        JSR SKIP1
        LDD SKN
        SUBD #1
        STD SKN
        BNE CSK2
        RTS
CSK5    TST ISBOF
        LBNE EBOF
CSK6    TST ISBOF
        BNE CSK9
        JSR SKIPB1
        LDD SKN
        ADDD #1
        STD SKN
        BNE CSK6
CSK9    RTS

; ---------------------------------------------------------------------
;  REPLACE, DELETE, RECALL, PACK, ZAP
; ---------------------------------------------------------------------
CREPL   JSR NEEDDB
        LDA #2
        JSR PCLAUSE
        TST NCOL
        LBEQ ESYN
        LDX #RROW
        STX SCFN
        LDA #2
        JSR SCAN
        JSR DBSYNC
        LDX #M_REPL
CNTMSG  JSR OSTR
        LDD SCCNT
        JSR ODEC
        JMP ONL

RROW    CLR LI
RR1     LDB LI
        CMPB NCOL
        BHS RR9
        JSR COLEVAL
        TFR X,U
        LDB LI
        ASLB
        LDX #COLF
        ABX
        LDX ,X
        JSR FLDPUT
        INC LI
        BRA RR1
RR9     JSR WRCUR
        LDA #1
        STA DBDIRTY
        RTS

CDELETE LDA #'*'
        LDX #M_DELD
        BRA CDR
CRECALL LDA #' '
        LDX #M_RECD
CDR     STA DRCH
        STX DRMSG
        JSR NEEDDB
        CLRA
        JSR PCLAUSE
        LDX #DROW
        STX SCFN
        LDA #2
        JSR SCAN
        JSR DBSYNC
        LDX DRMSG
        BRA CNTMSG

DROW    LDA DRCH
        CMPA RECBUF
        BEQ DR9
        STA RECBUF
        JSR WRCUR
        LDA #1
        STA DBDIRTY
DR9     RTS

CPACK   JSR NEEDDB
        JSR ENDCHK
        LDD #0
        STD PKD
        LDD #1
        STD PKS
PK1     LDD PKS
        CMPD NREC
        BHI PK5
        STD RECNO
        JSR RDCUR
        LDA RECBUF
        CMPA #'*'
        BEQ PK4
        LDD PKD
        ADDD #1
        STD PKD
        CMPD PKS
        BEQ PK4
        STD RECNO
        JSR WRCUR
PK4     LDD PKS
        ADDD #1
        STD PKS
        BRA PK1
PK5     LDD PKD
        BSR TRUNC
        LDX #M_PACK
        JSR OSTR
        LDD NREC
        JSR ODEC
        JMP ONL

; TRUNC: nowy koniec pliku po D rekordach
TRUNC   STD NREC
        ADDD #1
        JSR RECPOS
        LDA #$1A
        JSR FPUTB
        LDA #1
        STA DBDIRTY
        JSR DBSYNC
        JMP GOTOP

CZAP    JSR NEEDDB
        JSR ENDCHK
        JSR OFLUSH
        LDX #M_ZAPQ
        JSR ASKYN
        BNE CZ9
        LDD #0
        BRA TRUNC
CZ9     RTS

; ---------------------------------------------------------------------
;  LOCATE, CONTINUE
; ---------------------------------------------------------------------
CLOCATE JSR NEEDDB
        CLRA
        JSR PCLAUSE
        LDD FORS
        LBEQ ESYN
        LDD FORE        ; warunek zapamietany dla CONTINUE
        SUBD FORS
        STD LOCLEN
        LDX FORS
        LDU #LOCBUF
        JSR MOVEB
        CLR ,U
        BSR LOCSET
        LDA #1
LOCGO   CLR FOUND
        LDX #LOCF
        STX SCFN
        JSR SCAN
        TST FOUND
        BEQ LOC8
        LDX #M_LOC1
        JSR OSTR
        LDD RECNO
        JSR ODEC
        JMP ONL
LOC8    LDX #M_LOC2
        JMP OMSG
LOCF    LDA #1
        STA FOUND
        STA SCSTOP
        RTS
LOCSET  LDD #LOCBUF
        STD FORS
        ADDD LOCLEN
        STD FORE
        RTS

CCONT   JSR NEEDDB
        JSR ENDCHK
        LDD LOCLEN
        BNE CCN1
        LDX #M_NOLOC
        JMP ERR
CCN1    BSR LOCSET
        LDD #0
        STD WHS
        LDA #4
        STA SCMODE
        CLR FOUND
        TST ISEOF
        BNE LOC8
        JSR SKIP1
        LDA #4
        BRA LOCGO

; ---------------------------------------------------------------------
;  STORE, RELEASE, SET
; ---------------------------------------------------------------------
CSTORE  JSR EVALY
        LDX #K_TO
        JSR ISKWX
        LBCC ESYN
CSTO1   JSR GETID
        LBCC ESYN
        LDU #VSTK
        JSR VARSET
        JSR SKSP
        CMPA #','
        BNE CSTO9
        LEAY 1,Y
        BRA CSTO1
CSTO9   JMP ENDCHK

CRELEAS LDX #K_ALL
        JSR ISKW
        BCC CRL1
        JSR ENDCHK
        JMP VCLRALL
CRL1    JSR GETID
        LBCC ESYN
        JSR VARFIND
        LBCC ENOVAR
        CLR ,X
        CLR VE_CAP,X
        JSR SKSP
        CMPA #','
        BNE CSTO9
        LEAY 1,Y
        BRA CRL1

CSET    JSR GETID
        LBCC ESYN
        LDX #SETTAB
        JSR KWFIND
        LBCC ESYN
        JMP ,X

SDECIM  LDX #K_TO
        JSR ISKWX
        LBCC ESYN
        JSR EVALI
        PSHS D
        JSR ENDCHK
        PULS D
        CMPD #6
        LBHI ERANGE
        STB DECIM
        RTS

SDATE   LDX #K_TO
        JSR ISKWX
        LBCC ESYN
        JSR EVALY
        JSR NEEDD
        LDD V_B,X
        LBEQ EDATE
        PSHS D
        JSR ENDCHK
        PULS D
        STD TODAY
        RTS

SEXACT  BSR ONOFF
        STA SETEXA
        RTS
SDELET  BSR ONOFF
        STA SETDEL
        RTS

ONOFF   LDX #K_ON
        JSR ISKWX
        BCS ONF1
        LDX #K_OFF
        JSR ISKWX
        LBCC ESYN
        JSR ENDCHK
        CLRA
        RTS
ONF1    JSR ENDCHK
        LDA #1
        RTS

; ---------------------------------------------------------------------
;  DIR, CLEAR, HELP, QUIT
; ---------------------------------------------------------------------
CDIR    JSR SKSP
        TSTA
        BNE CD1
        LDX #SFCB       ; domyslnie *.DBF
        LDB #FCBSIZE
        JSR BZERO
        LDA #'?'
        LDB #8
        LEAX 1,X
        JSR FILLB
        LDD #$4442
        STD ,X
        LDA #'F'
        STA 2,X
        BRA CD2
CD1     LDX #SFCB
        JSR PFNAME
        JSR ENDCHK
CD2     LDX #DIRBUF
        LDB #F_DMA
        JSR BDOS
        CLR DCNT
        LDB #F_FIRST
CD3     LDX #SFCB
        JSR BDOS
        TSTA
        BMI CD8
        LDA DIRBUF+12   ; tylko pierwsza czesc pliku
        ORA DIRBUF+14
        BNE CD4
        LDA DCNT
        INC DCNT
CD3A    SUBA #5
        BHS CD3A
        ADDA #5
        BNE CD3B
        TST ATBOL
        BNE CD3B
        JSR ONL
CD3B    LDB #14
        MUL
        JSR OPADTO
        LDX #DIRBUF+1
        JSR OFN
CD4     LDB #F_NEXT
        BRA CD3
CD8     TST ATBOL
        BNE CD9
        JSR ONL
CD9     LDX #M_FILES
        JSR OSTR
        LDB DCNT
        CLRA
        JSR ODEC
        JMP ONL

CCLEAR  LDX #K_ALL
        JSR ISKW
        BCC CCL1
        JSR ENDCHK
        JSR DBCLOSE
        JMP VCLRALL
CCL1    JSR ENDCHK
        LDX #M_CLS
        JSR OSTR
        JSR OFLUSH
        LDA #1
        STA ATBOL
        RTS

CHELP   LDX #M_HELP
CHL1    TST ,X
        BEQ CHL9
        JSR OSTR
        JSR ONL
CHL2    LDA ,X+
        BNE CHL2
        BRA CHL1
CHL9    RTS

CQUIT   JSR DBCLOSE
        LDX #M_BYE
        JSR OMSG
        JMP WBOOT

CNOTE   RTS

        INCLUDE "tekst.inc"
        INCLUDE "liczby.inc"
        INCLUDE "dbf.inc"
        INCLUDE "wyraz.inc"
        INCLUDE "../psm/lib.inc"

; MUL10: D = D*10; C=1 przepelnienie
MUL10   PSHS D
        ASLB
        ROLA
        BCS M10V
        STD M10T
        ASLB
        ROLA
        BCS M10V
        ASLB
        ROLA
        BCS M10V
        ADDD M10T
        BCS M10V
        LEAS 2,S
        ANDCC #$FE
        RTS
M10V    PULS D
        ORCC #1
        RTS

; ---------------------------------------------------------------------
;  Tablice slow
; ---------------------------------------------------------------------
CMDTAB  FCC "APPEND"
        FCB 0
        FDB CAPPEND
        FCC "CLEAR"
        FCB 0
        FDB CCLEAR
        FCC "CLOSE"
        FCB 0
        FDB CCLOSE
        FCC "CONTINUE"
        FCB 0
        FDB CCONT
        FCC "CREATE"
        FCB 0
        FDB CCREATE
        FCC "DELETE"
        FCB 0
        FDB CDELETE
        FCC "DIR"
        FCB 0
        FDB CDIR
        FCC "DISPLAY"
        FCB 0
        FDB CDISP
        FCC "GO"
        FCB 0
        FDB CGO
        FCC "GOTO"
        FCB 0
        FDB CGO
        FCC "HELP"
        FCB 0
        FDB CHELP
        FCC "LIST"
        FCB 0
        FDB CLIST
        FCC "LOCATE"
        FCB 0
        FDB CLOCATE
        FCC "NOTE"
        FCB 0
        FDB CNOTE
        FCC "PACK"
        FCB 0
        FDB CPACK
        FCC "QUIT"
        FCB 0
        FDB CQUIT
        FCC "RECALL"
        FCB 0
        FDB CRECALL
        FCC "RELEASE"
        FCB 0
        FDB CRELEAS
        FCC "REPLACE"
        FCB 0
        FDB CREPL
        FCC "SET"
        FCB 0
        FDB CSET
        FCC "SKIP"
        FCB 0
        FDB CSKIP
        FCC "STORE"
        FCB 0
        FDB CSTORE
        FCC "USE"
        FCB 0
        FDB CUSE
        FCC "ZAP"
        FCB 0
        FDB CZAP
        FCB 0

CLTAB   FCC "ALL"
        FCB 0
        FDB PCALL
        FCC "NEXT"
        FCB 0
        FDB PCNEXT
        FCC "RECORD"
        FCB 0
        FDB PCREC
        FCC "REST"
        FCB 0
        FDB PCREST
        FCC "FOR"
        FCB 0
        FDB PCFOR
        FCC "WHILE"
        FCB 0
        FDB PCWHILE
        FCC "OFF"
        FCB 0
        FDB PCOFF
        FCB 0

STOPTAB FCC "ALL"
        FCB 0,0,0
        FCC "NEXT"
        FCB 0,0,0
        FCC "RECORD"
        FCB 0,0,0
        FCC "REST"
        FCB 0,0,0
        FCC "FOR"
        FCB 0,0,0
        FCC "WHILE"
        FCB 0,0,0
        FCC "OFF"
        FCB 0,0,0
        FCC "TO"
        FCB 0,0,0
        FCC "WITH"
        FCB 0,0,0
        FCB 0

SETTAB  FCC "DECIMALS"
        FCB 0
        FDB SDECIM
        FCC "DATE"
        FCB 0
        FDB SDATE
        FCC "EXACT"
        FCB 0
        FDB SEXACT
        FCC "DELETED"
        FCB 0
        FDB SDELET
        FCB 0

FUNTAB  FCC "UPPER"
        FCB 0
        FDB FUPPER
        FCC "LOWER"
        FCB 0
        FDB FLOWER
        FCC "TRIM"
        FCB 0
        FDB FTRIM
        FCC "RTRIM"
        FCB 0
        FDB FTRIM
        FCC "LTRIM"
        FCB 0
        FDB FLTRIM
        FCC "ALLTRIM"
        FCB 0
        FDB FATRIM
        FCC "SUBSTR"
        FCB 0
        FDB FSUBSTR
        FCC "LEFT"
        FCB 0
        FDB FLEFT
        FCC "RIGHT"
        FCB 0
        FDB FRIGHT
        FCC "LEN"
        FCB 0
        FDB FLEN
        FCC "AT"
        FCB 0
        FDB FAT
        FCC "SPACE"
        FCB 0
        FDB FSPACE
        FCC "REPLICATE"
        FCB 0
        FDB FREPL
        FCC "STR"
        FCB 0
        FDB FSTR
        FCC "VAL"
        FCB 0
        FDB FVAL
        FCC "INT"
        FCB 0
        FDB FINT
        FCC "ABS"
        FCB 0
        FDB FABS
        FCC "ROUND"
        FCB 0
        FDB FROUND
        FCC "MOD"
        FCB 0
        FDB FMOD
        FCC "MAX"
        FCB 0
        FDB FMAX
        FCC "MIN"
        FCB 0
        FDB FMIN
        FCC "CHR"
        FCB 0
        FDB FCHR
        FCC "ASC"
        FCB 0
        FDB FASC
        FCC "IIF"
        FCB 0
        FDB FIIF
        FCC "RECNO"
        FCB 0
        FDB FRECNO
        FCC "RECCOUNT"
        FCB 0
        FDB FRECCNT
        FCC "EOF"
        FCB 0
        FDB FEOF
        FCC "BOF"
        FCB 0
        FDB FBOF
        FCC "DELETED"
        FCB 0
        FDB FDELETD
        FCC "FOUND"
        FCB 0
        FDB FFOUND
        FCC "DATE"
        FCB 0
        FDB FDATE
        FCC "DTOC"
        FCB 0
        FDB FDTOC
        FCC "CTOD"
        FCB 0
        FDB FCTOD
        FCC "DTOS"
        FCB 0
        FDB FDTOS
        FCC "DAY"
        FCB 0
        FDB FDAY
        FCC "MONTH"
        FCB 0
        FDB FMONTH
        FCC "YEAR"
        FCB 0
        FDB FYEAR
        FCB 0

RELTAB  FCC "=="
        FCB 0,1
        FCC "="
        FCB 0,2
        FCC "<>"
        FCB 0,3
        FCC "#"
        FCB 0,3
        FCC "!="
        FCB 0,3
        FCC "<="
        FCB 0,4
        FCC ">="
        FCB 0,5
        FCC "<"
        FCB 0,6
        FCC ">"
        FCB 0,7
        FCC "$"
        FCB 0,8
        FCB 0

T_OR    FCC ".OR."
        FCB 0
T_AND   FCC ".AND."
        FCB 0
T_NOT   FCC ".NOT."
        FCB 0
K_TOP   FCC "TOP"
        FCB 0
K_BOTT  FCC "BOTTOM"
        FCB 0
K_RECORD FCC "RECORD"
        FCB 0
K_STRU  FCC "STRUCTURE"
        FCB 0
K_MEMO  FCC "MEMORY"
        FCB 0
K_BLANK FCC "BLANK"
        FCB 0
K_WITH  FCC "WITH"
        FCB 0
K_TO    FCC "TO"
        FCB 0
K_ALL   FCC "ALL"
        FCB 0
K_ON    FCC "ON"
        FCB 0
K_OFF   FCC "OFF"
        FCB 0

TYPTAB  FCC "CZnakowe"
        FCB 0
        FCC "NNumeryczne"
        FCB 0
        FCC "DData"
        FCB 0
        FCC "LLogiczne"
        FCB 0
        FCC "MMemo"
        FCB 0
        FCB 0

; ---------------------------------------------------------------------
;  Komunikaty
; ---------------------------------------------------------------------
M_HELLO FCC "BAZA 1.0 - baza danych dla PS/M (pliki .DBF jak w dBASE IV)"
        FCB 0
M_HELLO2 FCC "HELP - lista polecen, QUIT - koniec"
        FCB 0
M_DOT   FCC ". "
        FCB 0
M_BYE   FCC "Koniec pracy z BAZA"
        FCB 0
M_SYN   FCC "Blad skladni"
        FCB 0
M_TYPE  FCC "Niezgodne typy danych"
        FCB 0
M_NODB  FCC "Brak otwartej bazy (USE)"
        FCB 0
M_NOVAR FCC "Nie ma pola ani zmiennej: "
        FCB 0
M_NOFLD FCC "Nie ma pola: "
        FCB 0
M_OVF   FCC "Przepelnienie liczby"
        FCB 0
M_DIV   FCC "Dzielenie przez zero"
        FCB 0
M_RANGE FCC "Wartosc poza zakresem"
        FCB 0
M_MEM   FCC "Brak pamieci na napisy"
        FCB 0
M_NOFILE FCC "Nie ma takiego pliku"
        FCB 0
M_DATE  FCC "Zla data"
        FCB 0
M_BIG   FCC "Plik za duzy"
        FCB 0
M_CMPLX FCC "Wyrazenie zbyt zlozone"
        FCB 0
M_NOFUN FCC "Nieznana funkcja: "
        FCB 0
M_BADDB FCC "To nie jest plik bazy .DBF"
        FCB 0
M_FULL  FCC "Katalog dysku pelny"
        FCB 0
M_DFULL FCC "Dysk pelny - baza zamknieta"
        FCB 0
M_EOF   FCC "Koniec pliku"
        FCB 0
M_BOF   FCC "Poczatek pliku"
        FCB 0
M_BRK   FCC "*** Przerwano"
        FCB 0
M_STRL  FCC "Napis za dlugi"
        FCB 0
M_NOCMD FCC "Nieznane polecenie: "
        FCB 0
M_NARG  FCC "Zla liczba argumentow funkcji"
        FCB 0
M_VFULL FCC "Za duzo zmiennych"
        FCB 0
M_NOLOC FCC "Najpierw LOCATE"
        FCB 0
M_MEMO  FCC "Memo"
S_TRUE  FCC ".T."
S_FALSE FCC ".F."
M_EXIST FCC "Plik istnieje. Zastapic (T/N)? "
        FCB 0
M_CRH   FCC "Pola: NAZWA,typ,dlugosc[,miejsca] (typ C N D L); pusta linia konczy"
        FCB 0
M_FLD   FCC "Pole "
        FCB 0
M_COLSP FCC ": "
        FCB 0
M_BADF  FCC "Zly opis pola"
        FCB 0
M_NOFLDS FCC "Brak pol - plik nie utworzony"
        FCB 0
M_CREATED FCC "Utworzono baze, pol: "
        FCB 0
M_NEWREC FCC "Rekord "
        FCB 0
M_NEWR2 FCC " (pusta pierwsza wartosc konczy)"
        FCB 0
M_BADV  FCC "Zla wartosc"
        FCB 0
M_RECH  FCC "Rekord#  "
        FCB 0
M_ST1   FCC "Struktura bazy: "
        FCB 0
M_ST2   FCC "Liczba rekordow: "
        FCB 0
M_ST3   FCC "Ostatnia zmiana: "
        FCB 0
M_ST4   FCC "Pole"
        FCB 0
M_ST5   FCC "Nazwa"
        FCB 0
M_ST6   FCC "Typ"
        FCB 0
M_ST7   FCC "Dlug  Dzies"
        FCB 0
M_ST8   FCC "** Razem **"
        FCB 0
M_TUNK  FCC "?"
        FCB 0
M_MEM1  FCC "Zmiennych: "
        FCB 0
M_MEM2  FCC ", wolnych: "
        FCB 0
M_REPL  FCC "Zmienione rekordy: "
        FCB 0
M_DELD  FCC "Usuniete rekordy: "
        FCB 0
M_RECD  FCC "Przywrocone rekordy: "
        FCB 0
M_PACK  FCC "Rekordow po PACK: "
        FCB 0
M_ZAPQ  FCC "Usunac wszystkie rekordy (T/N)? "
        FCB 0
M_LOC1  FCC "Rekord = "
        FCB 0
M_LOC2  FCC "Koniec zakresu LOCATE"
        FCB 0
M_FILES FCC "Plikow: "
        FCB 0
M_CLS   FCB 27
        FCC "[2J"
        FCB 27
        FCC "[H"
        FCB 0
M_HELP  FCC "Polecenia (wystarcza 4 pierwsze litery):"
        FCB 0
        FCC " CREATE plik  USE [plik]  CLOSE  APPEND [BLANK]  DIR [maska]"
        FCB 0
        FCC " LIST/DISPLAY [zakres] [wyrazenia] [FOR w] [WHILE w] [OFF]"
        FCB 0
        FCC " DISPLAY STRUCTURE / MEMORY   GO TOP / BOTTOM / n   SKIP [n]"
        FCB 0
        FCC " REPLACE [zakres] pole WITH w [, ...] [FOR w] [WHILE w]"
        FCB 0
        FCC " DELETE / RECALL [zakres] [FOR w]   PACK   ZAP"
        FCB 0
        FCC " LOCATE [zakres] FOR w   CONTINUE"
        FCB 0
        FCC " ? / ?? w, ...   STORE w TO zm   zm = w   RELEASE ALL / zm"
        FCB 0
        FCC " SET DECIMALS TO n / DATE TO {dd.mm.rrrr} / EXACT ON|OFF / DELETED ON|OFF"
        FCB 0
        FCC " CLEAR [ALL]   HELP   QUIT"
        FCB 0
        FCC "Zakres: ALL, NEXT n, RECORD n, REST"
        FCB 0
        FCB 0

; ---------------------------------------------------------------------
;  Zmienne (zerowane przy starcie)
; ---------------------------------------------------------------------
VARS    EQU *
; tekst
OBN     RMB 1
OBUF    RMB 256
OW      RMB 1
NUMTXT  RMB 32
UTLEN   RMB 1
UTZ     RMB 1
UTD     RMB 1
LBUF    RMB 256
UPQ     RMB 1
WORD    RMB 11
WLEN    RMB 1
KWEXACT RMB 1
YNV     RMB 2
ATBOL   RMB 1
OPT     RMB 1
M10T    RMB 2
; liczby
SHC     RMB 1
NPA     RMB 2
NPB     RMB 2
NPY     RMB 2
NT1     RMB 10
NT2     RMB 10
NT3     RMB 16
NSGN    RMB 1
MP      RMB 20
MA      RMB 20
NI      RMB 1
NCNT    RMB 1
DECIM   RMB 1
DV      RMB 11
REM     RMB 11
QT      RMB 14
NRD     RMB 1
NDIGS   RMB 1
NIV     RMB 2
NTSG    RMB 1
NSD     RMB 1
NSW     RMB 1
NSDC    RMB 1
NSP     RMB 2
NSL     RMB 1
NTB     RMB 48
NSTR    RMB 256
DY      RMB 2
DM      RMB 1
DD      RMB 1
DTY     RMB 2
DTN     RMB 2
DTM     RMB 1
DSTR    RMB 12
GNC     RMB 1
GNV     RMB 2
DPL     RMB 1
DPY     RMB 2
; plik bazy
DBOPEN  RMB 1
DBFCB   RMB FCBSIZE
DBVER   RMB 1
DBDATE  RMB 2
DBDIRTY RMB 1
FOFF    RMB 3
CSEC    RMB 2
CDIRTY  RMB 1
CBUF    RMB 128
FCNT    RMB 2
MX      RMB 2
MPR     RMB 4
HDRLEN  RMB 2
RECLEN  RMB 2
RECNO   RMB 2
NREC    RMB 2
ISEOF   RMB 1
ISBOF   RMB 1
SETDEL  RMB 1
GBN     RMB 2
PFP     RMB 4
TODAY   RMB 2
NFLD    RMB 1
FOFS    RMB 2
FDESC   RMB 32
FGU     RMB 2
FGTXT   RMB 256
FPL     RMB 1
; wyrazenia
VSP     RMB 2
TMPP    RMB 2
EXEND   RMB 2
SXD     RMB 1
SXQ     RMB 1
SXP     RMB 1
RELOP   RMB 1
EQC     RMB 1
SCA     RMB 1
SCB     RMB 1
SCN     RMB 1
SCX     RMB 1
SCT     RMB 2
SFN     RMB 1
SFH     RMB 1
SFNP    RMB 2
SFPOS   RMB 1
MDA     RMB 2
MDB     RMB 2
MT1     RMB 16
NFS     RMB 1
ARGC    RMB 1
A1      RMB 2
A2      RMB 2
A3      RMB 2
SSS     RMB 2
SSL     RMB 2
RPN     RMB 1
RPT     RMB 1
RPP     RMB 2
STL     RMB 2
STDEC   RMB 2
SETEXA  RMB 1
FOUND   RMB 1
VSU     RMB 2
VSX     RMB 2
VSC     RMB 1
HSZ     RMB 1
HEAPP   RMB 2
HDST    RMB 2
HLAST   RMB 2
HMIN    RMB 2
HENT    RMB 2
; polecenia
VNAME   RMB 11
PCLX    RMB 1
SCMODE  RMB 1
SCNUM   RMB 2
OFFF    RMB 1
NCOL    RMB 1
FORS    RMB 2
FORE    RMB 2
WHS     RMB 2
WHE     RMB 2
COLS    RMB MAXCOL*4
COLF    RMB MAXCOL*2
COLW    RMB MAXCOL
SCDEF   RMB 1
SCSTOP  RMB 1
SCCNT   RMB 2
SCM     RMB 1
SCFN    RMB 2
LDEF    RMB 1
LI      RMB 1
LW      RMB 1
LCNT    RMB 1
SKN     RMB 2
DRCH    RMB 1
DRMSG   RMB 2
PKD     RMB 2
PKS     RMB 2
LOCLEN  RMB 2
LOCBUF  RMB 256
SFCB    RMB FCBSIZE
DIRBUF  RMB 128
DCNT    RMB 1
PFX     RMB 2
APF     RMB 2
APN     RMB 1
APX     RMB 2
APL     RMB 1
APU     RMB 2
VARSE   EQU *
