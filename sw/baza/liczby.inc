; =====================================================================
;  BAZA - liczby dziesietne (BCD) i daty
; =====================================================================
;  Wartosc (komorka 16 B):
;    'N': [1] znak 0/$80  [2] miejsca dziesietne  [3] szerokosc (0 = domyslna)
;         [4..13] 20 cyfr BCD: 14 calkowitych i 6 po przecinku
;    'C': [1] dlugosc  [2..3] adres tekstu
;    'D': [1..2] numer dnia (1 = 01.01.1900, 0 = pusta data)
;    'L': [1] 0 / 1
V_T     EQU 0
V_S     EQU 1
V_D     EQU 2
V_W     EQU 3
V_N     EQU 4
V_L     EQU 1
V_P     EQU 2
V_B     EQU 1
VSIZE   EQU 16

; ---------------------------------------------------------------------
;  Operacje na ciagach BCD (X, U - poczatki, B - liczba bajtow)
; ---------------------------------------------------------------------
; BADDN: X += U; C=1 przeniesienie
BADDN   PSHS D,X,U
        ABX
        LEAU B,U
        ANDCC #$FE
BAN1    LDA ,-X
        ADCA ,-U
        DAA
        STA ,X
        DECB
        BNE BAN1
        PULS D,X,U,PC

; BSUBN: X -= U; C=0 pozyczka (X byl mniejszy)
BSUBN   PSHS D,X,U
        ABX
        LEAU B,U
        ORCC #1
BSN1    PSHS CC
        LDA #$99
        SUBA ,-U
        PULS CC
        ADCA ,-X
        DAA
        STA ,X
        DECB
        BNE BSN1
        PULS D,X,U,PC

; BCMPN: porownanie X z U (bez znaku): Z=1 rowne, C=1 X<U
BCMPN   PSHS D,X,U
BCN1    LDA ,X+
        CMPA ,U+
        BNE BCN9
        DECB
        BNE BCN1
BCN9    PULS D,X,U,PC

; BZERO: zeruje B bajtow od X
BZERO   PSHS B,X
BZ1     CLR ,X+
        DECB
        BNE BZ1
        PULS B,X,PC

; BTST: Z=1 gdy B bajtow od X to zera
BTST    PSHS B,X
BT1     TST ,X+
        BNE BT9
        DECB
        BNE BT1
BT9     PULS B,X,PC

; BSHL4: przesuniecie o jedna cyfre w lewo (wchodzi 0)
BSHL4   PSHS D,X
        LDA #4
        STA SHC
BH1     LDX 2,S
        LDB 1,S
        ABX
        ANDCC #$FE
BH2     ROL ,-X
        DECB
        BNE BH2
        DEC SHC
        BNE BH1
        PULS D,X,PC

; NDIG: cyfra nr B (0 = najstarsza) spod X -> A (B>=20: 0)
NDIG    CMPB #20
        BHS NDG0
        PSHS B,X
        LSRB
        ABX
        LDA ,X
        BCS NDG1
        LSRA
        LSRA
        LSRA
        LSRA
        PULS B,X,PC
NDG1    ANDA #$0F
        PULS B,X,PC
NDG0    CLRA
        RTS

; SETDIG: dopisz (OR) cyfre A na pozycji B ciagu X
SETDIG  PSHS D,X
        LSRB
        ABX
        BCS SDG1
        ASLA
        ASLA
        ASLA
        ASLA
SDG1    ORA ,X
        STA ,X
        PULS D,X,PC

; ---------------------------------------------------------------------
;  Liczby w komorkach
; ---------------------------------------------------------------------
; NCLR: komorka X = liczba 0
NCLR    PSHS D
        LDA #'N'
        STA V_T,X
        CLR V_S,X
        CLR V_D,X
        CLR V_W,X
        PSHS X
        LEAX V_N,X
        LDB #10
        JSR BZERO
        PULS X
        PULS D,PC

; NNORM: zero bez znaku
NNORM   PSHS B,X
        LEAX V_N,X
        LDB #10
        JSR BTST
        PULS B,X
        BNE NNO9
        CLR V_S,X
NNO9    RTS

; NNEG: zmiana znaku
NNEG    PSHS A
        LDA V_S,X
        EORA #$80
        STA V_S,X
        PULS A
        BRA NNORM

; NADD: X = X + U   (obie liczby)
NADD    LDA V_D,X
        CMPA V_D,U
        BHS NAD1
        LDA V_D,U
NAD1    STA V_D,X
        CLR V_W,X
        STX NPA
        STU NPB
        LDA V_S,X
        CMPA V_S,U
        PSHS CC
        LEAX V_N,X
        LEAU V_N,U
        LDB #10
        PULS CC
        BNE NAD3
        JSR BADDN       ; ten sam znak: dodaj moduly
        LBCS EOVF
        BRA NAD9
NAD3    JSR BCMPN
        BLO NAD4
        JSR BSUBN       ; |A| >= |B|: A-B, znak A
        BRA NAD9
NAD4    PSHS X          ; |A| < |B|: B-A, znak B
        LDX #NT1
        EXG X,U
        JSR MOVEB10
        LDX #NT1
        LDU ,S
        JSR BSUBN
        PULS U
        LDX #NT1
        JSR MOVEB10
        LDX NPA
        LDU NPB
        LDA V_S,U
        STA V_S,X
NAD9    LDX NPA
        LDU NPB
        LBRA NNORM

; MOVEB10: 10 bajtow z X do U (rejestry zachowane)
MOVEB10 PSHS D,X,U
        LDB #10
        JSR MOVEB
        PULS D,X,U,PC

; NSUB: X = X - U (U zmienione: znak odwrocony)
NSUB    EXG X,U
        BSR NNEG
        EXG X,U
        BRA NADD

; NCMP: X ? U -> A = $FF (mniejsza), 0, 1 (wieksza)
NCMP    LDA V_S,X
        CMPA V_S,U
        BEQ NCP2
        TSTA
        BMI NCPL
NCPG    LDA #1
        RTS
NCPL    LDA #$FF
        RTS
NCP2    PSHS X,U
        LEAX V_N,X
        LEAU V_N,U
        LDB #10
        JSR BCMPN
        PULS X,U
        BEQ NCPE
        BLO NCP3
        TST V_S,X       ; |A|>|B|
        BMI NCPL
        BRA NCPG
NCP3    TST V_S,X
        BMI NCPG
        BRA NCPL
NCPE    CLRA
        RTS

; NMUL: X = X * U
NMUL    STX NPA
        STU NPB
        LDA V_D,X
        ADDA V_D,U
        CMPA #6
        BLS NMU0
        LDA #6
NMU0    STA V_D,X
        CLR V_W,X
        LDA V_S,X
        EORA V_S,U
        STA NSGN
        LDX #MP
        LDB #20
        JSR BZERO
        LDX #MA
        JSR BZERO
        LDX NPA
        LEAX V_N,X
        LDU #MP+10
        JSR MOVEB10
        CLR NI
NMU1    LDX #MA
        LDB #20
        JSR BSHL4
        LDX NPB
        LEAX V_N,X
        LDB NI
        JSR NDIG
        TSTA
        BEQ NMU3
        STA NCNT
NMU2    LDX #MA
        LDU #MP
        LDB #20
        JSR BADDN
        DEC NCNT
        BNE NMU2
NMU3    INC NI
        LDA NI
        CMPA #20
        BLO NMU1
        LDX #MA
        LDB #7
        JSR BTST
        LBNE EOVF
        LDA MA+17       ; zaokraglenie
        CMPA #$50
        BLO NMU4
        LDX #MA+7
        JSR BINC
        LBCS EOVF
NMU4    LDX #MA+7
NMRES   LDU NPA
        LEAU V_N,U
        JSR MOVEB10
        LDX NPA
        LDA NSGN
        STA V_S,X
        LDU NPB
        JMP NNORM

; BINC: X (10 B) += 1 w ostatniej cyfrze; C=1 przepelnienie
BINC    PSHS D,X,U
        LDU #BONE
        LDB #10
        JSR BADDN
        PULS D,X,U,PC
BONE    FCB 0,0,0,0,0,0,0,0,0,1

; NDIV: X = X / U
NDIV    STX NPA
        STU NPB
        LEAX V_N,U
        LDB #10
        JSR BTST
        LBEQ EDIV
        LDX NPA
        LDA DECIM
        STA V_D,X
        CLR V_W,X
        LDA V_S,X
        EORA V_S,U
        STA NSGN
        LDX #DV
        LDB #11
        JSR BZERO
        LDX #REM
        JSR BZERO
        LDX #QT
        LDB #14
        JSR BZERO
        LDX NPB
        LEAX V_N,X
        LDU #DV+1
        JSR MOVEB10
        CLR NI
NDV1    LDX #REM
        LDB #11
        JSR BSHL4
        LDX NPA
        LEAX V_N,X
        LDB NI
        JSR NDIG        ; poza 20 cyframi: 0
        ORA REM+10
        STA REM+10
        CLR NCNT
NDV2    LDX #REM
        LDU #DV
        LDB #11
        JSR BCMPN
        BLO NDV3
        JSR BSUBN
        INC NCNT
        BRA NDV2
NDV3    LDX #QT
        LDB #14
        JSR BSHL4
        LDA NCNT
        ORA QT+13
        STA QT+13
        INC NI
        LDA NI
        CMPA #26
        BLO NDV1
        LDX #QT
        LDB #4
        JSR BTST
        LBNE EOVF
        LDX #REM        ; reszta*2 >= dzielnik: zaokraglij w gore
        LDU #REM
        LDB #11
        JSR BADDN
        LDU #DV
        JSR BCMPN
        BLO NDV4
        LDX #QT+4
        JSR BINC
        LBCS EOVF
NDV4    LDX #QT+4
        JMP NMRES

; NROUND: zaokraglenie komorki X do A miejsc (0-6), reszta cyfr = 0
NROUND  CMPA #6
        BHS NRD9
        PSHS D,X,U
        STA NRD
        LEAX V_N,X
        ADDA #14
        TFR A,B
        JSR NDIG
        CMPA #5
        BLO NRD2
        LDU #NT2        ; jednostka na pozycji 13+miejsca
        EXG X,U
        LDB #10
        JSR BZERO
        LDA #1
        LDB NRD
        ADDB #13
        JSR SETDIG
        EXG X,U
        LDB #10
        JSR BADDN
        LBCS EOVF
NRD2    LDB NRD         ; zeruj cyfry od 14+miejsca
        ADDB #14
NRD3    CMPB #20
        BHS NRD8
        PSHS B
        LSRB
        LDA B,X
        BCS NRD4
        ANDA #$0F
        BRA NRD5
NRD4    ANDA #$F0
NRD5    STA B,X
        PULS B
        INCB
        BRA NRD3
NRD8    PULS D,X,U
        JMP NNORM
NRD9    RTS

; NINT: obciecie czesci ulamkowej
NINT    CLR V_N+7,X
        CLR V_N+8,X
        CLR V_N+9,X
        CLR V_D,X
        JMP NNORM

; NPARSE: liczba z tekstu Y do komorki X; C=1 brak cyfr (Y bez zmian)
NPARSE  STX NPA
        STY NPY
        JSR NCLR
        CLR NDIGS
        JSR SKSP
        CMPA #'-'
        BNE NPA1
        LDA #$80
        STA V_S,X
        LEAY 1,Y
        BRA NPA2
NPA1    CMPA #'+'
        BNE NPA2
        LEAY 1,Y
NPA2    LDA ,Y
        JSR ISDIG
        BCC NPA4
        LEAY 1,Y
        INC NDIGS
        LDX NPA
        LDB V_N,X       ; miejsce na nastepna cyfre?
        BITB #$F0
        LBNE EOVF
        LEAX V_N,X
        PSHS A
        LDB #7
        JSR BSHL4
        PULS A
        ANDA #$0F
        ORA 6,X
        STA 6,X
        BRA NPA2
NPA4    CMPA #'.'
        BNE NPA8
        LDA 1,Y
        JSR ISDIG
        BCC NPA8
        LEAY 1,Y
        LDB #14
NPA5    LDA ,Y
        JSR ISDIG
        BCC NPA8
        LEAY 1,Y
        INC NDIGS
        CMPB #20
        BHS NPA5
        ANDA #$0F
        LDX NPA
        LEAX V_N,X
        JSR SETDIG
        LDX NPA
        INC V_D,X
        INCB
        BRA NPA5
NPA8    LDX NPA
        TST NDIGS
        BEQ NPA9
        JSR NNORM
        ANDCC #$FE
        RTS
NPA9    LDY NPY
        ORCC #1
        RTS

; ITON: D (bez znaku) -> komorka X
ITON    PSHS D,Y
        JSR UTOA
        LDY #NUMTXT
        JSR NPARSE
        PULS D,Y,PC

; NTOI: komorka X -> D (czesc calkowita, bez znaku); blad gdy poza 0..65535
NTOI    TST V_S,X
        LBNE ERANGE
        PSHS X
        LEAX V_N,X
        LDB #4          ; cyfry 0-8 musza byc zerami
        JSR BTST
        LBNE ERANGE
        LDA 4,X
        BITA #$F0
        LBNE ERANGE
        LDD #0
        STD NIV
        LDB #9
NTI1    PSHS B
        JSR NDIG
        PSHS A
        LDD NIV
        JSR MUL10
        LBCS ERANGE
        ADDB ,S+
        ADCA #0
        LBCS ERANGE
        STD NIV
        PULS B
        INCB
        CMPB #14
        BLO NTI1
        PULS X
        LDD NIV
        RTS

; NTOIS: komorka X -> D ze znakiem (-32768..32767)
NTOIS   LDA V_S,X
        STA NTSG
        CLR V_S,X
        JSR NTOI
        PSHS D
        LDA NTSG
        STA V_S,X
        PULS D
        TST NTSG
        BPL NIS1
        CMPD #$8000
        LBHI ERANGE
        COMA
        COMB
        ADDD #1
        RTS
NIS1    CMPD #$7FFF
        LBHI ERANGE
        RTS

; SITON: D ze znakiem -> komorka X
SITON   PSHS D
        TSTA
        BPL STN1
        COMA
        COMB
        ADDD #1
        JSR ITON
        JSR NNEG
        PULS D,PC
STN1    JSR ITON
        PULS D,PC

; NTOS: liczba X jako tekst w polu B znakow (0 = domyslne), A miejsc
;       -> NSTR (zakonczony 0), B = dlugosc; C=1 nie miesci sie (gwiazdki)
NTOS    PSHS X,Y,U
        STA NSD
        STB NSW
        LDU #NT3        ; kopia do zaokraglenia
        LDB #VSIZE
        JSR MOVEB
        LDX #NT3
        LDA NSD
        CMPA #6
        BHS NTX2
        JSR NROUND
NTX2    LDY #NTB+1      ; NTB+0 zarezerwowany na minus
        LEAX V_N,X
        CLRB            ; pierwsza niezerowa cyfra calkowita
NTX3    JSR NDIG
        TSTA
        BNE NTX4
        INCB
        CMPB #13
        BLO NTX3
NTX4    JSR NDIG
        ADDA #'0'
        STA ,Y+
        INCB
        CMPB #14
        BLO NTX4
        LDA NSD
        BEQ NTX6
        LDA #'.'
        STA ,Y+
        LDA NSD
        STA NSDC
NTX5    JSR NDIG
        ADDA #'0'
        STA ,Y+
        INCB
        DEC NSDC
        BNE NTX5
NTX6    CLR ,Y
        LDX #NTB+1      ; minus, jesli liczba po zaokragleniu nie jest zerem
        TST NT3+V_S
        BEQ NTX8
        PSHS X
NTX7    LDA ,X+
        BEQ NTX7A
        CMPA #'1'
        BLO NTX7
        CMPA #'9'
        BHI NTX7
        PULS X
        LEAX -1,X
        LDA #'-'
        STA ,X
        BRA NTX8
NTX7A   PULS X
NTX8    TFR Y,D         ; B = dlugosc tekstu
        STX NSP
        SUBD NSP
        STB NSL
        LDA NSW         ; szerokosc
        BNE NTX9
        LDA #10
        LDB NSD
        BEQ NTX8A
        ADDA NSD
        INCA
NTX8A   CMPA NSL
        BHS NTX10
        LDA NSL         ; domyslna szerokosc za mala: bez wyrownania
        BRA NTX10
NTX9    CMPA NSL
        BHS NTX10
        LDX #NSTR       ; gwiazdki
        LDB NSW
        LDA #'*'
        JSR FILLB
        CLR ,X
        LDB NSW
        PULS X,Y,U
        ORCC #1
        RTS
NTX10   STA NSW         ; wyrownaj do prawej w NSTR
        LDX NSP
        LDU #NSTR
        LDB NSW
        SUBB NSL
        BEQ NTX12
        LDA #' '
NTX11   STA ,U+
        DECB
        BNE NTX11
NTX12   LDB NSL
        JSR MOVEB
        CLR ,U
        LDB NSW
        PULS X,Y,U
        ANDCC #$FE
        RTS

; MOVEOV: B bajtow z X do U (moga sie nakladac, U <= X)
MOVEOV  TSTB
        BEQ MVO9
MVO1    LDA ,X+
        STA ,U+
        DECB
        BNE MVO1
MVO9    RTS

; ---------------------------------------------------------------------
;  Daty
; ---------------------------------------------------------------------
; LEAPY: A=1 gdy rok DY przestepny (lata 1900-2078)
LEAPY   PSHS B
        LDD DY
        CMPD #1900
        BEQ LPN
        ANDB #3
        BNE LPN
        LDA #1
        PULS B,PC
LPN     CLRA
        PULS B,PC

; MLEN: A = dni miesiaca DM roku DY
MLEN    PSHS B,X
        LDX #MDAYS
        LDB DM
        DECB
        LDA B,X
        CMPB #1
        BNE ML9
        PSHS A
        BSR LEAPY
        ADDA ,S+
ML9     PULS B,X,PC
MDAYS   FCB 31,28,31,30,31,30,31,31,30,31,30,31

; DMY2N: DD, DM, DY -> D numer dnia; C=1 zla data
DMY2N   LDD DY
        CMPD #1900
        BLO DMN
        CMPD #2078
        BHI DMN
        LDA DM
        BEQ DMN
        CMPA #12
        BHI DMN
        LDA DD
        BEQ DMN
        BSR MLEN
        CMPA DD
        BLO DMN
        LDD DY
        STD DTY
        LDD #1900
        STD DY
        LDD #1
        STD DTN
DMN1    LDD DY
        CMPD DTY
        BHS DMN2
        BSR LEAPY
        TFR A,B
        CLRA
        ADDD #365
        ADDD DTN
        STD DTN
        LDD DY
        ADDD #1
        STD DY
        BRA DMN1
DMN2    LDA DM
        STA DTM
        LDA #1
        STA DM
DMN3    LDA DM
        CMPA DTM
        BHS DMN4
        JSR MLEN
        TFR A,B
        CLRA
        ADDD DTN
        STD DTN
        INC DM
        BRA DMN3
DMN4    LDB DD
        DECB
        CLRA
        ADDD DTN
        ANDCC #$FE
        RTS
DMN     ORCC #1
        RTS

; N2DMY: D numer dnia (>0) -> DD, DM, DY
N2DMY   SUBD #1
        STD DTN
        LDD #1900
        STD DY
N2D1    JSR LEAPY
        TFR A,B
        CLRA
        ADDD #365
        STD DTY
        LDD DTN
        CMPD DTY
        BLO N2D2
        SUBD DTY
        STD DTN
        LDD DY
        ADDD #1
        STD DY
        BRA N2D1
N2D2    LDA #1
        STA DM
N2D3    JSR MLEN
        TFR A,B
        CLRA
        STD DTY
        LDD DTN
        CMPD DTY
        BLO N2D4
        SUBD DTY
        STD DTN
        INC DM
        BRA N2D3
N2D4    LDA DTN+1
        INCA
        STA DD
        RTS

; DTXT: D (numer dnia) -> DSTR "dd.mm.rrrr" (0: "  .  .    ")
DTXT    PSHS D,X
        LDX #DSTR
        CMPD #0
        BNE DTX1
        LDD #$2020
        STD ,X
        STD 3,X
        STD 6,X
        STD 8,X
        LDA #'.'
        STA 2,X
        STA 5,X
        CLR 10,X
        PULS D,X,PC
DTX1    JSR N2DMY
        LDA DD
        JSR P2DIG
        LDA #'.'
        STA ,X+
        LDA DM
        JSR P2DIG
        LDA #'.'
        STA ,X+
        JSR P4YEAR
        CLR ,X
        PULS D,X,PC

; P2DIG: A (0-99) jako 2 cyfry pod X+
P2DIG   PSHS B
        LDB #'0'-1
P2D1    INCB
        SUBA #10
        BCC P2D1
        ADDA #10+'0'
        STB ,X+
        STA ,X+
        PULS B,PC

; P4YEAR: rok DY jako 4 cyfry pod X+
P4YEAR  PSHS D
        LDD DY
        SUBD #1900
        CMPB #100
        BLO P4Y1
        SUBB #100
        PSHS B
        LDD #$3230      ; "20"
        BRA P4Y2
P4Y1    PSHS B
        LDD #$3139      ; "19"
P4Y2    STD ,X++
        PULS A
        BSR P2DIG
        PULS D,PC

; DSTOR: D -> "RRRRMMDD" pod X (0: spacje)
DSTOR   PSHS D,X
        CMPD #0
        BNE DSS1
        LDA #' '
        LDB #8
        JSR FILLB
        PULS D,X,PC
DSS1    JSR N2DMY
        BSR P4YEAR
        LDA DM
        BSR P2DIG
        LDA DD
        BSR P2DIG
        PULS D,X,PC

; DLOAD: "RRRRMMDD" spod X -> D (0: puste lub bledne)
DLOAD   PSHS X
        LDA ,X
        CMPA #' '
        BEQ DLD0
        LDB #4
        JSR GETNUM
        BCS DLD0
        STD DY
        LDB #2
        JSR GETNUM
        BCS DLD0
        STB DM
        LDB #2
        JSR GETNUM
        BCS DLD0
        STB DD
        JSR DMY2N
        BCS DLD0
        PULS X,PC
DLD0    LDD #0
        PULS X,PC

; GETNUM: B cyfr spod X+ -> D; C=1 nie cyfra
GETNUM  STB GNC
        LDD #0
        STD GNV
GN1     LDA ,X+
        SUBA #'0'
        CMPA #9
        BHI GN8
        PSHS A
        LDD GNV
        JSR MUL10
        ADDB ,S+
        ADCA #0
        STD GNV
        DEC GNC
        BNE GN1
        LDD GNV
        ANDCC #$FE
        RTS
GN8     ORCC #1
        RTS

; DPARSE: data "dd.mm.rrrr" (lub rr) z tekstu X (B znakow) -> D; C=1 zla
;         bez cyfr (spacje, kropki): D=0
DPARSE  PSHS X,Y,U
        CMPB #20
        LBHI DPSE
        LDU #NUMTXT
        JSR MOVEB
        CLR ,U
        LDX #NUMTXT
DPS1    LDA ,X+
        BEQ DPS0
        JSR ISDIG
        BCS DPS1A
        CMPA #' '       ; bez cyfr: tylko spacje i separatory
        BEQ DPS1
        CMPA #'.'
        BEQ DPS1
        CMPA #'-'
        BEQ DPS1
        CMPA #'/'
        BEQ DPS1
        BRA DPSE
DPS1A
        LDY #NUMTXT
        JSR YNUM
        BCS DPSE
        TSTA
        BNE DPSE
        STB DD
        BSR DPSEP
        JSR YNUM
        BCS DPSE
        TSTA
        BNE DPSE
        STB DM
        BSR DPSEP
        JSR SKSP
        STY DPY
        JSR YNUM
        BCS DPSE
        STD DY
        TFR Y,D         ; 1-2 cyfry roku: 19rr / 20rr (rr < 50)
        SUBD DPY
        CMPB #2
        BHI DPS3
        LDD DY
        CMPD #50
        BHS DPS2
        ADDD #100
DPS2    ADDD #1900
        STD DY
DPS3    JSR SKSP
        TSTA
        BNE DPSE
        JSR DMY2N
        BCS DPSE
        PULS X,Y,U
        ANDCC #$FE
        RTS
DPS0    LDD #0
        PULS X,Y,U
        ANDCC #$FE
        RTS
DPSE    PULS X,Y,U
        ORCC #1
        RTS
DPSEP   LDA ,Y
        CMPA #'.'
        BEQ DPP1
        CMPA #'-'
        BEQ DPP1
        CMPA #'/'
        BNE DPP2
DPP1    LEAY 1,Y
        RTS
DPP2    LEAS 2,S
        BRA DPSE
