; =====================================================================
;  BAZA - wyrazenia, funkcje, zmienne pamieciowe
; =====================================================================
;  Wyrazenie liczone na stosie wartosci VSTK (komorki 16 B).
;  Priorytety: .OR. < .AND. < .NOT. < porownania < + - < * / % < znak

; ---------------------------------------------------------------------
;  Stos wartosci, napisy tymczasowe
; ---------------------------------------------------------------------
VPUSH   LDX VSP
        CMPX #VSTKE-VSIZE
        LBHI ECMPLX
        LEAX VSIZE,X
        STX VSP
        LEAX -VSIZE,X
        RTS

VTOP    LDX VSP
        LEAX -VSIZE,X
        RTS

; VPOP2: X = przedostatnia, U = ostatnia (zdjeta)
VPOP2   LDU VSP
        LEAU -VSIZE,U
        STU VSP
        LEAX -VSIZE,U
        RTS

; TALLOC: X = miejsce na B bajtow w obszarze tymczasowym
TALLOC  LDX TMPP
        PSHS X
        ABX
        CMPX #TMPE
        LBHI EMEM
        STX TMPP
        PULS X,PC

; kontrola typow
NEEDN   LDA V_T,X
        CMPA #'N'
        LBNE ETYPE
        RTS
NEEDC   LDA V_T,X
        CMPA #'C'
        LBNE ETYPE
        RTS
NEEDD   LDA V_T,X
        CMPA #'D'
        LBNE ETYPE
        RTS
NEEDL   LDA V_T,X
        CMPA #'L'
        LBNE ETYPE
        RTS
NEEDL2  BSR NEEDL
        LDA V_T,U
        CMPA #'L'
        LBNE ETYPE
        RTS
NEEDN2  BSR NEEDN
        LDA V_T,U
        CMPA #'N'
        LBNE ETYPE
        RTS

; ---------------------------------------------------------------------
;  Wejscie do wyrazen
; ---------------------------------------------------------------------
; EVALY: wyrazenie od Y -> X = wynik, Y za wyrazeniem
EVALY   LDX #VSTK
        STX VSP
        LDX #TMPS
        STX TMPP
        JSR EXPR
        LDX #VSTK
        RTS

EVALN   BSR EVALY
        BRA NEEDN
EVALI   BSR EVALN       ; -> D (0..65535)
        JMP NTOI

; EVALSE: wyrazenie z tekstu [D, EXEND) -> X
EVALSE  TFR D,Y
        BSR EVALY
        JSR SKSP
        CMPY EXEND
        LBNE ESYN
        RTS

; EVALL: warunek [D, EXEND) -> C=1 prawda
EVALL   BSR EVALSE
        BSR NEEDL
        LDA V_B,X
        LSRA
        RTS

; ISTOK: czy w tekscie (po spacjach) jest napis X? C=1 i Y za nim
ISTOK   JSR SKSP
        PSHS Y
IST1    LDA ,X+
        BEQ IST8
        CMPA ,Y+
        BEQ IST1
        PULS Y
        ANDCC #$FE
        RTS
IST8    LEAS 2,S
        ORCC #1
        RTS

; SKIPEXP: pomija tekst wyrazenia (do przecinka, nawiasu zamykajacego,
; slowa kluczowego zakresu lub konca linii)
SKIPEXP CLR SXD
        CLR SXQ
        CLR SXP
SXL     LDA ,Y
        LBEQ SX9
        TST SXQ
        BEQ SX1
        CMPA SXQ
        LBNE SXN
        CLR SXQ
        BRA SXN
SX1     CMPA #'"'
        BEQ SXQ1
        CMPA #$27
        BEQ SXQ1
        CMPA #'['
        BNE SX2
        LDA #']'
        BRA SXQ1
SX2     CMPA #'{'
        BNE SX3
        LDA #'}'
SXQ1    STA SXQ
        BRA SXN
SX3     CMPA #'('
        BNE SX4
        INC SXD
        BRA SXN
SX4     CMPA #')'
        BNE SX5
        TST SXD
        BEQ SX9
        DEC SXD
        BRA SXN
SX5     TST SXD
        BNE SXN
        CMPA #','
        BEQ SX9
        JSR ISLET
        BCC SXN
        LDA SXP         ; poczatek slowa?
        JSR ISLET
        BCS SXN
        JSR ISDIG
        BCS SXN
        CMPA #'.'
        BEQ SXN
        CMPA #'>'
        BEQ SXN
        PSHS Y
        JSR GETID
        LDA #1
        STA KWEXACT
        LDX #STOPTAB
        JSR KWFIND
        PSHS CC
        CLR KWEXACT
        PULS CC
        BCS SX8
        LEAS 2,S        ; zwykla nazwa: pomin
        LDA -1,Y
        STA SXP
        LBRA SXL
SX8     PULS Y
SX9     RTS
SXN     LDA ,Y+
        STA SXP
        LBRA SXL

; ---------------------------------------------------------------------
;  Poziomy wyrazenia
; ---------------------------------------------------------------------
EXPR    BSR EAND
EXP1    LDX #T_OR
        JSR ISTOK
        BCC EXP9
        BSR EAND
        JSR VPOP2
        JSR NEEDL2
        LDA V_B,U
        ORA V_B,X
        STA V_B,X
        BRA EXP1
EXP9    RTS

EAND    BSR ENOT
EAN1    LDX #T_AND
        JSR ISTOK
        BCC EXP9
        BSR ENOT
        JSR VPOP2
        JSR NEEDL2
        LDA V_B,U
        ANDA V_B,X
        STA V_B,X
        BRA EAN1

ENOT    LDX #T_NOT
        JSR ISTOK
        BCS ENT1
        JSR SKSP
        CMPA #'!'
        BNE EREL
        LDA 1,Y
        CMPA #'='
        BEQ EREL
        LEAY 1,Y
ENT1    BSR ENOT
        JSR VTOP
        JSR NEEDL
        LDA V_B,X
        EORA #1
        STA V_B,X
        RTS

EREL    JSR ESUM
        LDX #RELTAB
ERL1    LDA ,X
        BEQ ERL9
        PSHS X
        JSR ISTOK
        PULS X
        BCS ERL3
ERL2    LDA ,X+
        BNE ERL2
        LEAX 1,X
        BRA ERL1
ERL3    LDA ,X+
        BNE ERL3
        LDA ,X
        PSHS A
        JSR ESUM
        JSR VPOP2
        PULS A
        JMP VREL
ERL9    RTS

ESUM    JSR ETERM
ES1     JSR SKSP
        CMPA #'+'
        BEQ ES2
        CMPA #'-'
        BNE ES9
ES2     LEAY 1,Y
        PSHS A
        JSR ETERM
        JSR VPOP2
        PULS A
        CMPA #'+'
        BNE ES3
        JSR VADD
        BRA ES1
ES3     JSR VSUB
        BRA ES1
ES9     RTS

ETERM   JSR EUNARY
ET1     JSR SKSP
        CMPA #'*'
        BEQ ET2
        CMPA #'/'
        BEQ ET2
        CMPA #'%'
        BNE ES9
ET2     LEAY 1,Y
        PSHS A
        JSR EUNARY
        JSR VPOP2
        JSR NEEDN2
        PULS A
        CMPA #'*'
        BNE ET3
        JSR NMUL
        BRA ET1
ET3     CMPA #'/'
        BNE ET4
        JSR NDIV
        BRA ET1
ET4     JSR NMOD
        BRA ET1

EUNARY  JSR SKSP
        CMPA #'-'
        BNE EUN1
        LEAY 1,Y
        BSR EUNARY
        JSR VTOP
        JSR NEEDN
        JMP NNEG
EUN1    CMPA #'+'
        BNE EPRIM
        LEAY 1,Y
        BRA EUNARY

; ---------------------------------------------------------------------
;  Elementy: liczba, napis, data, wartosc logiczna, (..), funkcja, pole,
;  zmienna (M->nazwa: tylko zmienna)
; ---------------------------------------------------------------------
EPRIM   JSR SKSP
        CMPA #'('
        BNE EP1
        LEAY 1,Y
        JSR EXPR
        LDA #')'
        JMP EXPECT
EP1     JSR ISDIG
        BCS EPNUM
        CMPA #'.'
        BNE EP2
        LDA 1,Y
        JSR ISDIG
        BCS EPNUM
        LDA 2,Y         ; .T. .F. .Y. .N.
        CMPA #'.'
        LBNE ESYN
        LDA 1,Y
        LEAY 3,Y
        LDB #1
        CMPA #'T'
        BEQ EPL
        CMPA #'Y'
        BEQ EPL
        CLRB
        CMPA #'F'
        BEQ EPL
        CMPA #'N'
        LBNE ESYN
EPL     JSR VPUSH
        LDA #'L'
        STA V_T,X
        STB V_B,X
        RTS
EPNUM   JSR VPUSH
        JMP NPARSE
EP2     CMPA #'"'
        BEQ EPSTR
        CMPA #$27
        BEQ EPSTR
        CMPA #'['
        BNE EP3
        LDA #']'
EPSTR   STA EQC
        LEAY 1,Y
        JSR VPUSH
        STY V_P,X
        CLRB
EPS1    LDA ,Y+
        LBEQ ESYN
        CMPA EQC
        BEQ EPS2
        INCB
        BRA EPS1
EPS2    STB V_L,X
        LDA #'C'
        STA V_T,X
        RTS
EP3     CMPA #'{'
        BNE EP4
        LEAY 1,Y
        TFR Y,X
        CLRB
EPD1    LDA ,Y+
        LBEQ ESYN
        CMPA #'}'
        BEQ EPD2
        INCB
        BRA EPD1
EPD2    JSR DPARSE
        LBCS EDATE
RETDP   PSHS D          ; nowa komorka z data D
        JSR VPUSH
        PULS D
RETDX   STD V_B,X
        LDA #'D'
        STA V_T,X
        RTS
EP4     JSR GETID
        LBCC ESYN
        JSR SKSP
        CMPA #'('
        LBEQ EFUNC
        LDD WORD        ; M->nazwa
        CMPD #$4D00
        BNE EP5
        LDD ,Y
        CMPD #$2D3E
        BNE EP5
        LEAY 2,Y
        JSR GETID
        LBCC ESYN
        BRA EPVAR
EP5     JSR FLDFIND
        BCC EPVAR
        PSHS X
        JSR VPUSH
        TFR X,U
        PULS X
        JMP FLDGET
EPVAR   JSR VARFIND
        LBCC ENOVAR
        LEAX VE_VAL,X
        PSHS X
        JSR VPUSH
        TFR X,U
        PULS X
        LDB #VSIZE
        JMP MOVEB

; ---------------------------------------------------------------------
;  Dzialania
; ---------------------------------------------------------------------
; VREL: X ? U wg kodu A (1 ==, 2 =, 3 <>, 4 <=, 5 >=, 6 <, 7 >, 8 $)
VREL    STA RELOP
        CMPA #8
        BEQ VRSUB
        BSR VCMP
        LDB RELOP
        CMPB #3
        BHI VRS4
        TSTA
        BEQ VREQ
        CMPB #3
        BEQ VRT
        BRA VRF0
VREQ    CMPB #3
        BEQ VRF0
        BRA VRT
VRS4    CMPB #4
        BNE VRS5
        CMPA #1
        BEQ VRF0
        BRA VRT
VRS5    CMPB #5
        BNE VRS6
        CMPA #$FF
        BEQ VRF0
        BRA VRT
VRS6    CMPB #6
        BNE VRS7
        CMPA #$FF
        BEQ VRT
        BRA VRF0
VRS7    CMPA #1
        BEQ VRT
VRF0    CLRB
        BRA VRSET
VRT     LDB #1
VRSET   LDA #'L'
        STA V_T,X
        STB V_B,X
        RTS
VRSUB   JSR NEEDC
        EXG X,U
        JSR NEEDC
        EXG X,U
        JSR SFIND
        CMPD #0
        BEQ VRF0
        BRA VRT

; VCMP: X ? U (ten sam typ) -> A = $FF / 0 / 1
VCMP    LDA V_T,X
        CMPA V_T,U
        LBNE ETYPE
        CMPA #'N'
        LBEQ NCMP
        CMPA #'C'
        BEQ SCMP
        CMPA #'D'
        BNE VC2
        LDD V_B,X
        CMPD V_B,U
        BRA VCF
VC2     LDA V_B,X
        CMPA V_B,U
VCF     BEQ VCE
        BLO VCL
        LDA #1
        RTS
VCL     LDA #$FF
        RTS
VCE     CLRA
        RTS

; SCMP: porownanie napisow X ? U; dla "=" i SET EXACT OFF na dlugosci
; prawego, inaczej na dluzszym (krotszy uzupelniony spacjami)
SCMP    PSHS X,U
        LDA V_L,X
        STA SCA
        LDB V_L,U
        STB SCB
        LDA RELOP
        CMPA #1
        BEQ SCM1
        TST SETEXA
        BEQ SCM2
SCM1    CMPB SCA
        BHS SCM2
        LDB SCA
SCM2    STB SCN
        LDX V_P,X
        LDU V_P,U
SC1     TST SCN
        BEQ SCEQ
        DEC SCN
        LDA #' '
        TST SCA
        BEQ SC2
        DEC SCA
        LDA ,X+
SC2     LDB #' '
        TST SCB
        BEQ SC3
        DEC SCB
        LDB ,U+
SC3     PSHS B
        CMPA ,S+
        BEQ SC1
        PULS X,U
        BLO SCL
        LDA #1
        RTS
SCL     LDA #$FF
        RTS
SCEQ    PULS X,U
        CLRA
        RTS

; SFIND: pozycja napisu X w napisie U -> D (1..; 0 brak)
SFIND   PSHS X,Y,U
        LDA V_L,X
        STA SFN
        BEQ SFNO
        LDA V_L,U
        STA SFH
        LDD V_P,X
        STD SFNP
        LDY V_P,U
        CLR SFPOS
SF1     LDA SFH
        CMPA SFN
        BLO SFNO
        INC SFPOS
        LDX SFNP
        PSHS Y
        LDB SFN
SF2     LDA ,X+
        CMPA ,Y+
        BNE SF3
        DECB
        BNE SF2
        PULS Y
        LDB SFPOS
        CLRA
        PULS X,Y,U,PC
SF3     PULS Y
        LEAY 1,Y
        DEC SFH
        BRA SF1
SFNO    LDD #0
        PULS X,Y,U,PC

; VADD: X = X + U
VADD    LDA V_T,X
        LDB V_T,U
        CMPA #'N'
        BNE VAD1
        CMPB #'N'
        LBEQ NADD
        CMPB #'D'
        LBNE ETYPE
        JSR NTOIS       ; liczba + data
        ADDD V_B,U
        JMP RETDX
VAD1    CMPA #'D'
        BNE VAD2
        CMPB #'N'
        LBNE ETYPE
        PSHS X
        TFR U,X
        JSR NTOIS
        PULS X
        ADDD V_B,X
        JMP RETDX
VAD2    CMPA #'C'
        LBNE ETYPE
        CMPB #'C'
        LBNE ETYPE
        CLR SCX
; SCAT: X = X + U (napisy) + SCX spacji
SCAT    LDA V_L,X
        ADDA V_L,U
        LBCS ESTRL
        ADDA SCX
        LBCS ESTRL
        CMPA #254
        LBHI ESTRL
        STA SCN
        PSHS X,U
        TFR A,B
        JSR TALLOC
        STX SCT
        LEAU ,X
        LDX ,S
        LDB V_L,X
        LDX V_P,X
        JSR MOVEB
        LDX 2,S
        LDB V_L,X
        LDX V_P,X
        JSR MOVEB
        TFR U,X
        LDB SCX
        LDA #' '
        JSR FILLB
        PULS X,U
        LDA SCN
        STA V_L,X
        LDD SCT
        STD V_P,X
        RTS

; VSUB: X = X - U
VSUB    LDA V_T,X
        LDB V_T,U
        CMPA #'N'
        BNE VSB1
        CMPB #'N'
        LBNE ETYPE
        JMP NSUB
VSB1    CMPA #'D'
        BNE VSB3
        CMPB #'N'
        BNE VSB2
        PSHS X          ; data - liczba
        TFR U,X
        JSR NTOIS
        PULS X
        PSHS D
        LDD V_B,X
        SUBD ,S++
        JMP RETDX
VSB2    CMPB #'D'       ; data - data = liczba dni
        LBNE ETYPE
        LDD V_B,X
        SUBD V_B,U
        BCS VSB2A
        JMP ITON
VSB2A   LDD V_B,U
        SUBD V_B,X
        JSR ITON
        JMP NNEG
VSB3    CMPA #'C'       ; napis - napis: spacje z konca lewego na koniec
        LBNE ETYPE
        CMPB #'C'
        LBNE ETYPE
        LDB V_L,X
        PSHS B,U
        JSR RTRIMX
        PULS A,U
        SUBA V_L,X
        STA SCX
        JMP SCAT

; NMOD: X = X - U * podloga(X / U)
NMOD    STX MDA
        STU MDB
        LDU #MT1
        LDB #VSIZE
        JSR MOVEB
        LDX #MT1
        LDU MDB
        JSR NDIV
        LDX #MT1
        JSR NFLOOR
        LDU MDB
        JSR NMUL
        LDX MDA
        LDU #MT1
        JMP NSUB

; NFLOOR: zaokraglenie w dol do calkowitej
NFLOOR  LDA V_S,X
        STA NFS
        PSHS X
        LEAX V_N+7,X
        LDB #3
        JSR BTST
        PULS X
        PSHS CC
        JSR NINT
        PULS CC
        BEQ NFL9
        TST NFS
        BPL NFL9
        PSHS X
        LEAX V_N,X
        LDU #BUNIT
        LDB #10
        JSR BADDN
        PULS X
        LDA #$80
        STA V_S,X
NFL9    RTS
BUNIT   FCB 0,0,0,0,0,0,1,0,0,0

; ---------------------------------------------------------------------
;  Funkcje
; ---------------------------------------------------------------------
EFUNC   LEAY 1,Y
        LDA #1
        STA KWEXACT
        LDX #FUNTAB
        JSR KWFIND
        PSHS CC
        CLR KWEXACT
        PULS CC
        BCS EF0
        LDX #M_NOFUN
        JMP ERRW
EF0     PSHS X          ; adres obslugi
        LDX VSP
        PSHS X          ; pierwszy argument
        CLRA
        PSHS A          ; liczba argumentow
        JSR SKSP
        CMPA #')'
        BEQ EF3
EF1     JSR EXPR
        INC ,S
        JSR SKSP
        CMPA #','
        BNE EF2
        LEAY 1,Y
        BRA EF1
EF2     LDA #')'
        JSR EXPECT
        BRA EF4
EF3     LEAY 1,Y
EF4     PULS A
        STA ARGC
        PULS X
        CMPX #VSTKE-VSIZE
        LBHI ECMPLX
        STX A1
        LEAU VSIZE,X
        STU VSP
        STU A2
        LEAU VSIZE,U
        STU A3
        PULS X
        JMP ,X

; NARGS: A = min, B = maks. liczba argumentow; X = A1
NARGS   CMPA ARGC
        BHI NAR9
        CMPB ARGC
        BLO NAR9
        LDX A1
        RTS
NAR9    LDX #M_NARG
        JMP ERR

; wyniki funkcji w komorce A1
RETN    LDX A1          ; liczba D
        JMP ITON
RETL    LDX A1          ; logiczna B
        LDA #'L'
        STA V_T,X
        STB V_B,X
        RTS
RETC    LDX A1          ; napis U, dlugosc B
        STU V_P,X
        STB V_L,X
        LDA #'C'
        STA V_T,X
        RTS
RETD    LDX A1
        JMP RETDX

; ARGI: argument X jako liczba 0..65535 -> D
ARGI    JSR NEEDN
        JMP NTOI

; STRCPY: napis z komorki X do nowego obszaru tymczasowego -> U, B
STRCPY  PSHS X
        LDB V_L,X
        JSR TALLOC
        LEAU ,X
        LDX ,S
        LDX V_P,X
        JSR MOVEB
        LDX ,S
        LDB V_L,X
        CLRA
        PSHS D
        TFR U,D
        SUBD ,S++
        TFR D,U
        STU V_P,X
        LDB V_L,X
        PULS X,PC

FUPPER  LDD #$0101
        JSR NARGS
        JSR NEEDC
        BSR STRCPY
        BRA FUP2
FUP1    LDA ,U
        CMPA #'a'
        BLO FUP3
        CMPA #'z'
        BHI FUP3
        SUBA #32
        STA ,U
FUP3    LEAU 1,U
        DECB
FUP2    TSTB
        BNE FUP1
        RTS

FLOWER  LDD #$0101
        JSR NARGS
        JSR NEEDC
        BSR STRCPY
        BRA FLW2
FLW1    LDA ,U
        CMPA #'A'
        BLO FLW3
        CMPA #'Z'
        BHI FLW3
        ADDA #32
        STA ,U
FLW3    LEAU 1,U
        DECB
FLW2    TSTB
        BNE FLW1
        RTS

FTRIM   LDD #$0101
        JSR NARGS
        JSR NEEDC
; RTRIMX: obcina spacje z konca napisu X
RTRIMX  LDB V_L,X
        BEQ RT9
        LDU V_P,X
        CLRA
        LEAU D,U
RT1     LDA ,-U
        CMPA #' '
        BNE RT9
        DECB
        BNE RT1
RT9     STB V_L,X
        RTS

FLTRIM  LDD #$0101
        JSR NARGS
        JSR NEEDC
LTRIMX  LDB V_L,X
        LDU V_P,X
LT1     TSTB
        BEQ LT9
        LDA ,U
        CMPA #' '
        BNE LT9
        LEAU 1,U
        DECB
        BRA LT1
LT9     STB V_L,X
        STU V_P,X
        RTS

FATRIM  LDD #$0101
        JSR NARGS
        JSR NEEDC
        BSR RTRIMX
        BRA LTRIMX

FSUBSTR LDD #$0203
        JSR NARGS
        JSR NEEDC
        LDX A2
        JSR ARGI
        CMPD #0
        BNE FSS1
        LDD #1
FSS1    STD SSS
        LDD #255
        LDA ARGC
        CMPA #3
        BNE FSS2
        LDX A3
        JSR ARGI
FSS2    STD SSL
        LDX A1
        LDB V_L,X
        CLRA
        CMPD SSS
        BHS FSS3
        CLR V_L,X       ; poczatek za koncem
        RTS
FSS3    SUBD SSS
        ADDD #1         ; D = ile zostaje
        CMPD SSL
        BLS FSS4
        LDD SSL
FSS4    STB V_L,X
        LDD SSS
        SUBD #1
        ADDD V_P,X
        STD V_P,X
        RTS

FLEFT   LDD #$0202
        JSR NARGS
        JSR NEEDC
        LDX A2
        JSR ARGI
        LDX A1
        TSTA
        BNE FLF9
        CMPB V_L,X
        BHS FLF9
        STB V_L,X
FLF9    RTS

FRIGHT  LDD #$0202
        JSR NARGS
        JSR NEEDC
        LDX A2
        JSR ARGI
        LDX A1
        TSTA
        BNE FRG9
        CMPB V_L,X
        BHS FRG9
        PSHS B
        LDB V_L,X
        SUBB ,S
        CLRA
        ADDD V_P,X
        STD V_P,X
        PULS B
        STB V_L,X
FRG9    RTS

FLEN    LDD #$0101
        JSR NARGS
        JSR NEEDC
        LDB V_L,X
        CLRA
        JMP ITON

FAT     LDD #$0202
        JSR NARGS
        JSR NEEDC
        LDU A2
        EXG X,U
        JSR NEEDC
        EXG X,U
        JSR SFIND
        JMP RETN

FSPACE  LDD #$0101
        JSR NARGS
        JSR ARGI
        TSTA
        LBNE ESTRL
        CMPB #254
        LBHI ESTRL
        JSR TALLOC
        LEAU ,X
        LDA #' '
        PSHS B
        JSR FILLB
        PULS B
        JMP RETC

FREPL   LDD #$0202
        JSR NARGS
        JSR NEEDC
        LDX A2
        JSR ARGI
        TSTA
        LBNE ESTRL
        STB RPN
        LDX A1
        LDA V_L,X
        MUL
        TSTA
        LBNE ESTRL
        CMPB #254
        LBHI ESTRL
        STB RPT
        JSR TALLOC
        STX RPP
        LEAU ,X
        TST RPT
        BEQ FRP2
FRP1    LDX A1
        LDB V_L,X
        LDX V_P,X
        JSR MOVEB
        DEC RPN
        BNE FRP1
FRP2    LDU RPP
        LDB RPT
        JMP RETC

FSTR    LDD #$0103
        JSR NARGS
        JSR NEEDN
        LDD #10
        STD STL
        LDD #0
        STD STDEC
        LDA ARGC
        CMPA #2
        BLO FST1
        LDX A2
        JSR ARGI
        STD STL
        LDA ARGC
        CMPA #3
        BLO FST1
        LDX A3
        JSR ARGI
        STD STDEC
FST1    LDD STL
        CMPD #0
        LBEQ ERANGE
        CMPD #40
        LBHI ERANGE
        LDD STDEC
        CMPD #6
        LBHI ERANGE
        LDX A1
        LDA STDEC+1
        LDB STL+1
        JSR NTOS
        JSR TALLOC
        PSHS X
        LEAU ,X
        LDX #NSTR
        PSHS B
        JSR MOVEB
        PULS B
        PULS U
        JMP RETC

FVAL    LDD #$0101
        JSR NARGS
        JSR NEEDC
        LDB V_L,X
        CMPB #30
        BLS FVL1
        LDB #30
FVL1    LDX V_P,X
        LDU #NUMTXT
        JSR MOVEB
        CLR ,U
        PSHS Y
        LDY #NUMTXT
        LDX A1
        JSR NPARSE
        BCC FVL2
        JSR NCLR
FVL2    PULS Y,PC

FINT    LDD #$0101
        JSR NARGS
        JSR NEEDN
        JMP NINT

FABS    LDD #$0101
        JSR NARGS
        JSR NEEDN
        CLR V_S,X
        CLR V_W,X
        RTS

FROUND  LDD #$0202
        JSR NARGS
        JSR NEEDN
        LDX A2
        JSR ARGI
        CMPD #6
        LBHI ERANGE
        LDX A1
        TFR B,A
        STA V_D,X
        CLR V_W,X
        JMP NROUND

FMOD    LDD #$0202
        JSR NARGS
        LDU A2
        JSR NEEDN2
        JMP NMOD

FMAX    LDD #$0202
        JSR NARGS
        LDU A2
        LDA #1
        STA RELOP
        JSR VCMP
        CMPA #$FF
        BEQ FMX1
        RTS
FMX1    LDX A2          ; wynik = drugi argument
FMX2    LDU A1
        LDB #VSIZE
        JMP MOVEB

FMIN    LDD #$0202
        JSR NARGS
        LDU A2
        LDA #1
        STA RELOP
        JSR VCMP
        CMPA #1
        BEQ FMX1
        RTS

FCHR    LDD #$0101
        JSR NARGS
        JSR ARGI
        TSTA
        LBNE ERANGE
        PSHS B
        LDB #1
        JSR TALLOC
        PULS A
        STA ,X
        LEAU ,X
        LDB #1
        JMP RETC

FASC    LDD #$0101
        JSR NARGS
        JSR NEEDC
        CLRB
        TST V_L,X
        BEQ FAS1
        LDU V_P,X
        LDB ,U
FAS1    CLRA
        JMP ITON

FIIF    LDD #$0303
        JSR NARGS
        JSR NEEDL
        TST V_B,X
        BEQ FII1
        LDX A2
        BRA FMX2
FII1    LDX A3
        BRA FMX2

FRECNO  LDD #$0000
        JSR NARGS
        LDD #0
        TST DBOPEN
        BEQ FRN1
        LDD RECNO
FRN1    JMP RETN

FRECCNT LDD #$0000
        JSR NARGS
        LDD #0
        TST DBOPEN
        BEQ FRN1
        LDD NREC
        JMP RETN

FEOF    LDD #$0000
        JSR NARGS
        CLRB
        TST DBOPEN
        BEQ FEO1
        LDB ISEOF
FEO1    JMP RETL

FBOF    LDD #$0000
        JSR NARGS
        CLRB
        TST DBOPEN
        BEQ FEO1
        LDB ISBOF
        JMP RETL

FDELETD LDD #$0000
        JSR NARGS
        CLRB
        TST DBOPEN
        BEQ FEO1
        JSR ISDEL
        TFR A,B
        JMP RETL

FFOUND  LDD #$0000
        JSR NARGS
        LDB FOUND
        JMP RETL

FDATE   LDD #$0000
        JSR NARGS
        LDD TODAY
        JMP RETD

FDTOC   LDD #$0101
        JSR NARGS
        JSR NEEDD
        LDD V_B,X
        JSR DTXT
        LDB #10
        JSR TALLOC
        LEAU ,X
        PSHS U
        LDX #DSTR
        JSR MOVEB
        PULS U
        LDB #10
        JMP RETC

FCTOD   LDD #$0101
        JSR NARGS
        JSR NEEDC
        LDB V_L,X
        LDX V_P,X
        JSR DPARSE
        BCC FCT1
        LDD #0
FCT1    JMP RETD

FDTOS   LDD #$0101
        JSR NARGS
        JSR NEEDD
        LDB #8
        JSR TALLOC
        PSHS X
        LDU A1
        LDD V_B,U
        JSR DSTOR
        PULS U
        LDB #8
        JMP RETC

FDAY    LDA #1
        BRA FDMY
FMONTH  LDA #2
        BRA FDMY
FYEAR   LDA #3
FDMY    STA DPL
        LDD #$0101
        JSR NARGS
        JSR NEEDD
        LDD V_B,X
        BEQ FDM9
        JSR N2DMY
        LDA DPL
        CMPA #2
        BLO FDM1
        BEQ FDM2
        LDD DY
        BRA FDM9
FDM1    LDB DD
        CLRA
        BRA FDM9
FDM2    LDB DM
        CLRA
FDM9    JMP RETN

; ---------------------------------------------------------------------
;  Zmienne pamieciowe: VARTAB, 32 B na zmienna:
;  nazwa 0-10, pojemnosc napisu 11, wartosc 16-31 (komorka)
; ---------------------------------------------------------------------
; VARFIND: zmienna o nazwie WORD -> X, C=1
VARFIND LDX #VARTAB
VFD1    TST ,X
        BEQ VFD2
        JSR NAMEEQ
        BEQ VFD8
VFD2    LEAX VESIZE,X
        CMPX #VARTAB+MAXVAR*VESIZE
        BLO VFD1
        ANDCC #$FE
        RTS
VFD8    ORCC #1
        RTS

; VARSET: zmienna WORD = komorka U
VARSET  STU VSU
        BSR VARFIND
        BCS VST2
        LDX #VARTAB     ; nowa zmienna
VST1    TST ,X
        BEQ VST1A
        LEAX VESIZE,X
        CMPX #VARTAB+MAXVAR*VESIZE
        BLO VST1
        LDX #M_VFULL
        JMP ERR
VST1A   PSHS X
        LDU ,S
        LDX #WORD
        LDB #11
        JSR MOVEB
        PULS X
        CLR VE_CAP,X
        CLR VE_VAL+V_T,X
VST2    STX VSX
        LDU VSU
        LDA V_T,U
        CMPA #'C'
        BEQ VST3
        CLR VE_CAP,X    ; inna wartosc: miejsce napisu zwolnione
VST2A   LEAX VE_VAL,X
        EXG X,U
        LDB #VSIZE
        JMP MOVEB
VST3    LDA V_L,U       ; napis miesci sie w dotychczasowym miejscu?
        CMPA VE_CAP,X
        BLS VST6
        CLR VE_CAP,X
        LDD V_P,U       ; zrodlo na stercie: najpierw kopia tymczasowa
        CMPD #HEAP
        BLO VST4
        CMPD #HEAPE
        BHS VST4
        TFR U,X
        JSR STRCPY
        LDU VSU
VST4    LDB V_L,U
        BNE VST5
        INCB
VST5    STB VSC
        JSR HALLOC
        LDU VSX
        STX VE_VAL+V_P,U
        LDA VSC
        STA VE_CAP,U
        LDX VSX
VST6    LDU VSU         ; kopia napisu
        LDA #'C'
        STA VE_VAL+V_T,X
        LDB V_L,U
        STB VE_VAL+V_L,X
        LDX VE_VAL+V_P,X
        EXG X,U
        LDX V_P,X
        JMP MOVEB

; HALLOC: B bajtow na stercie -> X
HALLOC  STB HSZ
        BSR HTRY
        BCC HAL9
        BSR HCOMP
        LDB HSZ
        BSR HTRY
        LBCS EMEM
HAL9    RTS
HTRY    LDX HEAPP
        ABX
        CMPX #HEAPE
        BHI HTR8
        LDX HEAPP
        PSHS X
        ABX
        STX HEAPP
        PULS X
        ANDCC #$FE
        RTS
HTR8    ORCC #1
        RTS

; HCOMP: upakowanie sterty (napisy przesuwane w dol, w kolejnosci adresow)
HCOMP   LDX #HEAP
        STX HDST
        LDD #0
        STD HLAST
HC1     LDD #$FFFF
        STD HMIN
        LDX #VARTAB
HC2     TST ,X
        BEQ HC3
        TST VE_CAP,X
        BEQ HC3
        LDD VE_VAL+V_P,X
        CMPD HLAST
        BLS HC3
        CMPD HMIN
        BHS HC3
        STD HMIN
        STX HENT
HC3     LEAX VESIZE,X
        CMPX #VARTAB+MAXVAR*VESIZE
        BLO HC2
        LDD HMIN
        CMPD #$FFFF
        BEQ HC9
        STD HLAST
        LDX HENT
        LDB VE_CAP,X
        LDU HDST
        STU VE_VAL+V_P,X
        LDX HMIN
        JSR MOVEB
        STU HDST
        BRA HC1
HC9     LDD HDST
        STD HEAPP
        RTS

; VCLRALL: usun wszystkie zmienne
VCLRALL LDX #VARTAB
VCA1    CLR ,X
        CLR VE_CAP,X
        LEAX VESIZE,X
        CMPX #VARTAB+MAXVAR*VESIZE
        BLO VCA1
        LDX #HEAP
        STX HEAPP
        RTS
