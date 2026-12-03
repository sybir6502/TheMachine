; =====================================================================
;  BAZA - wyjscie, wejscie, analiza tekstu polecen
; =====================================================================

; ---------------------------------------------------------------------
;  Wyjscie przez bufor linii OBUF (spacje na koncu linii sa obcinane)
; ---------------------------------------------------------------------
; OCH: znak A do bufora
OCH     PSHS B,X
        LDB OBN
        CMPB #250
        BLO OCH1
        JSR OFLUSH
        CLRB
OCH1    LDX #OBUF
        ABX
        STA ,X
        INC OBN
        CLR ATBOL
        PULS B,X,PC

; OFLUSH: wypisz bufor bez konca linii
OFLUSH  PSHS D,X
        LDX #OBUF
        LDB OBN
        BEQ OF9
OF1     LDA ,X+
        JSR PCH
        DECB
        BNE OF1
        CLR OBN
OF9     PULS D,X,PC

; ONL: koniec linii (bez spacji na koncu)
ONL     PSHS D,X
        LDB OBN
ONL1    TSTB
        BEQ ONL2
        LDX #OBUF
        ABX
        LDA -1,X
        CMPA #' '
        BNE ONL2
        DECB
        BRA ONL1
ONL2    STB OBN
        JSR OFLUSH
        JSR NEWL
        LDA #1
        STA ATBOL
        PULS D,X,PC

; OSTR: napis X zakonczony 0
OSTR    PSHS A,X
OS1     LDA ,X+
        BEQ OS9
        JSR OCH
        BRA OS1
OS9     PULS A,X,PC

; OSTRN: B znakow spod X
OSTRN   PSHS D,X
        TSTB
        BEQ OSN9
OSN1    LDA ,X+
        JSR OCH
        DECB
        BNE OSN1
OSN9    PULS D,X,PC

OSP     PSHS A
        LDA #' '
        JSR OCH
        PULS A,PC

; OPADTO: spacje do kolumny B
OPADTO  PSHS A
OP1     CMPB OBN
        BLS OP9
        LDA #' '
        JSR OCH
        BRA OP1
OP9     PULS A,PC

; ODEC: liczba D bez znaku
ODEC    PSHS X
        JSR UTOA
        LDX #NUMTXT
        JSR OSTR
        PULS X,PC

; ODECW: liczba D wyrownana do prawej w OW znakach
ODECW   PSHS D,X
        JSR UTOA
        LDB OW
        SUBB UTLEN
        BLS ODW2
ODW1    JSR OSP
        DECB
        BNE ODW1
ODW2    LDX #NUMTXT
        JSR OSTR
        PULS D,X,PC

; UTOA: D bez znaku -> NUMTXT (zakonczony 0), UTLEN = dlugosc
UTOA    PSHS D,X,Y
        LDY #NUMTXT
        LDX #T10K
        CLR UTZ
UT1     CLR UTD
UT2     CMPD ,X
        BLO UT3
        SUBD ,X
        INC UTD
        BRA UT2
UT3     PSHS A
        LDA UTD
        BNE UT4
        TST UTZ
        BNE UT4
        CMPX #T10K+8
        BNE UT5
UT4     ADDA #'0'
        STA ,Y+
        INC UTZ
UT5     PULS A
        LEAX 2,X
        CMPX #T10K+10
        BLO UT1
        CLR ,Y
        TFR Y,D
        SUBD #NUMTXT
        STB UTLEN
        PULS D,X,Y,PC
T10K    FDB 10000,1000,100,10,1

; OMSG: komunikat X jako osobna linia
OMSG    TST OBN
        BEQ OMS1
        JSR ONL
OMS1    JSR OSTR
        JMP ONL

; ---------------------------------------------------------------------
;  Wejscie
; ---------------------------------------------------------------------
; INLINE: A = maks. dlugosc -> X = tekst (zakonczony 0), B = dlugosc
INLINE  JSR OFLUSH
        STA LBUF
        CLR LBUF+1
        LDX #LBUF
        LDB #C_LINE
        JSR BDOS
        JSR NEWL
        LDA #1
        STA ATBOL
        LDX #LBUF+2
        LDB LBUF+1
        ABX
        CLR ,X
        LDX #LBUF+2
        LDB LBUF+1
        RTS

; UPLINE: wielkie litery w tekscie X poza napisami; "&&" konczy linie
UPLINE  PSHS X
        CLR UPQ
UL1     LDA ,X
        BEQ UL9
        TST UPQ
        BEQ UL2
        CMPA UPQ
        BNE UL5
        CLR UPQ
        BRA UL5
UL2     CMPA #'"'
        BEQ UL3
        CMPA #$27
        BEQ UL3
        CMPA #'&'
        BNE UL2A
        LDB 1,X
        CMPB #'&'
        BNE UL5
        CLR ,X          ; komentarz do konca linii
        BRA UL9
UL2A    CMPA #'['
        BNE UL4
        LDA #']'
UL3     STA UPQ
        BRA UL5
UL4     CMPA #'a'
        BLO UL5
        CMPA #'z'
        BHI UL5
        SUBA #32
        STA ,X
UL5     LEAX 1,X
        BRA UL1
UL9     PULS X,PC

; ---------------------------------------------------------------------
;  Analiza tekstu (wskaznik Y)
; ---------------------------------------------------------------------
SKSP    LDA ,Y
        CMPA #' '
        BEQ SKS1
        CMPA #9
        BNE SKS9
SKS1    LEAY 1,Y
        BRA SKSP
SKS9    RTS

; C=1: litera lub _
ISLET   CMPA #'_'
        BEQ ISY
        CMPA #'A'
        BLO ISN
        CMPA #'Z'
        BHI ISN
ISY     ORCC #1
        RTS
ISN     ANDCC #$FE
        RTS

; C=1: cyfra
ISDIG   CMPA #'0'
        BLO ISN
        CMPA #'9'
        BHI ISN
        BRA ISY

; GETID: nazwa (do 10 znakow) -> WORD (11 B, zera), WLEN; C=0 brak nazwy
GETID   JSR SKSP
        JSR ISLET
        BCC GI9
        LDX #WORD
        LDB #11
GI0     CLR ,X+
        DECB
        BNE GI0
        LDX #WORD
        CLRB
GI1     LDA ,Y
        JSR ISLET
        BCS GI2
        JSR ISDIG
        BCC GI3
GI2     LEAY 1,Y
        CMPB #10
        BHS GI1
        STA ,X+
        INCB
        BRA GI1
GI3     STB WLEN
        ORCC #1
GI9     RTS

; MATCHW: czy WORD to slowo X (zakonczone 0)? Wystarcza 4 pierwsze litery
; (KWEXACT<>0: cale slowo). C=1 pasuje. X zachowany.
MATCHW  PSHS X,Y
        LDY #WORD
        CLRB
MW1     CMPB WLEN
        BEQ MW2
        LDA ,X+
        BEQ MWN
        CMPA ,Y+
        BNE MWN
        INCB
        BRA MW1
MW2     TST ,X
        BEQ MWY
        TST KWEXACT
        BNE MWN
        CMPB #4
        BHS MWY
MWN     ANDCC #$FE
        PULS X,Y,PC
MWY     ORCC #1
        PULS X,Y,PC

; KWFIND: WORD w tablicy X (slowo,0,adres)...,0 -> C=1 i X = adres
KWFIND  TST ,X
        BEQ KFN
        JSR MATCHW
        BCS KFY
KF1     LDA ,X+
        BNE KF1
        LEAX 2,X
        BRA KWFIND
KFY     LDA ,X+
        BNE KFY
        LDX ,X
        ORCC #1
        RTS
KFN     ANDCC #$FE
        RTS

; ISKW: czy w tekscie jest slowo X? C=1 i Y za nim; inaczej Y bez zmian
ISKW    PSHS X,Y
        JSR GETID
        BCC IK9
        LDX ,S
        JSR MATCHW
        BCC IK9
        PULS X
        LEAS 2,S
        ORCC #1
        RTS
IK9     PULS X,Y
        ANDCC #$FE
        RTS

; EXPECT: znak A (po spacjach) albo blad skladni
EXPECT  PSHS A
        JSR SKSP
        CMPA ,S+
        LBNE ESYN
        LEAY 1,Y
        RTS

; ENDCHK: koniec polecenia albo blad skladni
ENDCHK  JSR SKSP
        TSTA
        LBNE ESYN
        RTS

; YNUM: liczba dziesietna bez znaku -> D; C=1 brak cyfr
YNUM    JSR SKSP
        JSR ISDIG
        BCC YN8
        LDD #0
        STD YNV
YN1     LDA ,Y
        JSR ISDIG
        BCC YN9
        LEAY 1,Y
        SUBA #'0'
        PSHS A
        LDD YNV
        JSR MUL10
        ADDB ,S+
        ADCA #0
        STD YNV
        BRA YN1
YN9     LDD YNV
        ANDCC #$FE
        RTS
YN8     ORCC #1
        RTS

; MOVEB: B bajtow z X do U (X, U za skopiowanymi)
MOVEB   TSTB
        BEQ MV9
MV1     LDA ,X+
        STA ,U+
        DECB
        BNE MV1
MV9     RTS

; FILLB: B bajtow A od X
FILLB   TSTB
        BEQ FB9
FB1     STA ,X+
        DECB
        BNE FB1
FB9     RTS

; ---------------------------------------------------------------------
;  Bledy: komunikat i powrot do kropki
; ---------------------------------------------------------------------
ERR     PSHS X
        TST OBN
        BEQ ER1
        JSR ONL
ER1     PULS X
        JSR OSTR
        JSR ONL
        JSR DBSYNC
        LDS #STACK
        JMP PROMPT

; ERRW: komunikat X i nazwa z WORD
ERRW    PSHS X
        TST OBN
        BEQ ERW1
        JSR ONL
ERW1    PULS X
        JSR OSTR
        LDX #WORD
        JSR OSTR
        JSR ONL
        JSR DBSYNC
        LDS #STACK
        JMP PROMPT

ESYN    LDX #M_SYN
        BRA ERR
ETYPE   LDX #M_TYPE
        BRA ERR
ENODB   LDX #M_NODB
        BRA ERR
ENOVAR  LDX #M_NOVAR
        BRA ERRW
ENOFLD  LDX #M_NOFLD
        BRA ERRW
EOVF    LDX #M_OVF
        BRA ERR
EDIV    LDX #M_DIV
        BRA ERR
ERANGE  LDX #M_RANGE
        BRA ERR
EMEM    LDX #M_MEM
        BRA ERR
ENOFILE LDX #M_NOFILE
        BRA ERR
EDATE   LDX #M_DATE
        BRA ERR
EBIG    LDX #M_BIG
        BRA ERR
ECMPLX  LDX #M_CMPLX
        BRA ERR
EBADDB  LDX #M_BADDB
        LBRA ERR
EFULL   LDX #M_FULL
        LBRA ERR
EEOF    LDX #M_EOF
        LBRA ERR
EBRK    LDX #M_BRK
        LBRA ERR
EBOF    LDX #M_BOF
        LBRA ERR
ESTRL   LDX #M_STRL
        LBRA ERR
ENOCMD  LDX #M_NOCMD
        LBRA ERRW
