; =====================================================================
;  MASZYNA BASIC v0.1 - interpreter BASIC-a (liczby calkowite 16 bit)
; =====================================================================
;
;  Polecenia i instrukcje:
;    PRINT (lub ?)  LET  IF..THEN  GOTO  GOSUB  RETURN  FOR..TO..STEP  NEXT
;    INPUT  REM  END/STOP  POKE  BANK  CLS
; LIST [n | n, | n,m]  RUN  NEW  SAVE n  LOAD n  BYE
;  Funkcje: RND(n) ABS(n) PEEK(adr) USR(adr)
;  Operatory: + - * / MOD  = <> < > <= >=  AND OR  ( )
;  Zmienne: A-Z (16 bit ze znakiem), liczby dziesietne lub $hex.
;
;  Pamiec:
;    $1000-...      interpreter i jego dane
;    PROGST-$7FFF   tekst programu BASIC
;    $8000-$BFFF    okno 2 - wolne, do przelaczania bankow (BANK n, PEEK/POKE)
;    $0500-$07FF    stos procesora (jak w monitorze)
;  Dysk: SAVE/LOAD n (n = 0..9) uzywa sektorow 128+64*n .. 191+64*n.
; =====================================================================
        INCLUDE "rom.inc"

MEMTOP  EQU $8000       ; koniec obszaru programu
STACKT  EQU $0800       ; szczyt stosu
SLOT2   EQU MMU+2       ; rejestr MMU okna $8000
SAVEMAG EQU $4250       ; "BP" - sygnatura zapisanego programu
MAXSAVE EQU 63*512      ; maks. rozmiar zapisywanego programu
SLOTLEN EQU 64          ; sektorow na jeden program
SLOTLB0 EQU 128         ; pierwszy sektor slotu 0

        ORG $1000

; =====================================================================
;  Start i petla glowna
; =====================================================================
COLD    LDS #STACKT
        LDX #MBANNER
        JSR PUTSX
        LDD #12345
        STD SEED
        CLR KCNT
        JSR DONEW
        JSR SHOWFREE
READY   LDS #STACKT
        CLR CURLN
        CLR CURLN+1
        LDX #MOK
        JSR PUTSX
GETL    LDS #STACKT
        CLR CURLN
        CLR CURLN+1
        LDX #LINEBUF
        LDB #78
        JSR GETLN
        JSR UPCASE
        LDY #LINEBUF
        JSR SKIPSP
        TSTA
        BEQ GETL
        JSR ISDIGIT
        LBCC EDITLN
        JMP EXEC        ; tryb bezposredni

; =====================================================================
;  Wykonywanie instrukcji. Y = wskaznik tekstu.
; =====================================================================
EXEC    JSR SKIPSP
        TSTA
        BEQ NEXTLN
        CMPA #':'
        BNE EX1
        LEAY 1,Y
        BRA EXEC
EX1     LDX #STMTAB
        JSR FINDKW
        BNE EX2
        JMP ,X          ; procedura instrukcji (konczy sie skokiem)
EX2     CMPA #'A'
        LBLO SYNERR
        CMPA #'Z'
        LBHI SYNERR
        JMP S_LET       ; przypisanie bez LET

; Koniec instrukcji: ':' lub koniec linii
NEXTST  JSR SKIPSP
        TSTA
        BEQ NEXTLN
        CMPA #':'
        LBNE SYNERR
        LEAY 1,Y
        BRA EXEC

; Przejscie do nastepnej linii programu
NEXTLN  LDX CURLN
        LBEQ READY      ; tryb bezposredni - koniec
        LEAX 2,X
NL1     LDA ,X+
        BNE NL1
; Wykonanie od linii X
GOLINE  CMPX PROGEND
        LBHS READY      ; koniec programu
        STX CURLN
        LEAY 2,X
        JSR CHKBRK      ; Ctrl+C przerywa
        BCC EXEC
        LDX #MBREAK
        JMP ERROR

; =====================================================================
;  Edycja programu: linia zaczyna sie od numeru
; =====================================================================
EDITLN  JSR GETNUM
        CMPD #0
        LBLE ERRLNUM    ; 1..32767
        STD LNUM
        JSR SKIPSP
        STY LTEXT
        LDD LNUM
        JSR FINDLN
        BCS ED1
        JSR DELLINE     ; usun istniejaca linie
ED1     LDY LTEXT
        TST ,Y
        LBEQ GETL       ; sam numer = usuniecie
        PSHS X          ; miejsce wstawienia
        LDX LTEXT
        LDD #3          ; numer (2) + koniec (1)
ED2     TST ,X+
        BEQ ED3
        ADDD #1
        BRA ED2
ED3     STD LLEN
        ADDD PROGEND
        CMPD #MEMTOP
        LBHI ERRMEM
        PULS X
        JSR OPENGAP
        LDD LNUM
        STD ,X++
        LDY LTEXT
ED4     LDA ,Y+
        STA ,X+
        BNE ED4
        JMP GETL

; DELLINE: usuwa linie spod X (X bez zmian)
DELLINE PSHS X
        LEAY 2,X
DL1     LDA ,Y+
        BNE DL1
DL2     CMPY PROGEND
        BHS DL3
        LDA ,Y+
        STA ,X+
        BRA DL2
DL3     STX PROGEND
        PULS X,PC

; OPENGAP: rozsuwa program od X o LLEN bajtow (X bez zmian)
OPENGAP PSHS X
        LDY PROGEND
        LDD PROGEND
        ADDD LLEN
        STD PROGEND
        TFR D,U
OG1     CMPY ,S
        BLS OG2
        LDA ,-Y
        STA ,-U
        BRA OG1
OG2     PULS X,PC

; FINDLN: D = numer. X = pierwsza linia o numerze >= D; C=0 gdy rowny.
FINDLN  STD TMP2
        LDX #PROGST
FL1     CMPX PROGEND
        BHS FLNO
        LDD ,X
        CMPD TMP2
        BHS FLGE
        LEAX 2,X
FL2     LDA ,X+
        BNE FL2
        BRA FL1
FLGE    BNE FLNO
        ANDCC #$FE
        RTS
FLNO    ORCC #1
        RTS

; =====================================================================
;  Instrukcje
; =====================================================================
S_PRINT JSR SKIPSP
        TSTA
        BEQ PRNL
        CMPA #':'
        BEQ PRNL
PRLOOP  JSR SKIPSP
        CMPA #'"'
        BNE PR2
        LEAY 1,Y
PR1     LDA ,Y
        BEQ PRSEP
        LEAY 1,Y
        CMPA #'"'
        BEQ PRSEP
        JSR OUTCH
        BRA PR1
PR2     JSR EXPR
        JSR PRNUM
PRSEP   JSR SKIPSP
        CMPA #';'
        BNE PR3
        LEAY 1,Y
        BRA PRCHK
PR3     CMPA #','
        BNE PRNL
        LEAY 1,Y
        JSR TABZ
PRCHK   JSR SKIPSP
        TSTA
        BEQ PRDONE
        CMPA #':'
        BEQ PRDONE
        BRA PRLOOP
PRNL    JSR NEWLINE
PRDONE  JMP NEXTST

S_LET   JSR GETVAR
        LBCS SYNERR
        PSHS X
        LDB #'='
        JSR EXPECT
        JSR EXPR
        PULS X
        STD ,X
        JMP NEXTST

S_IF    JSR EXPR
        PSHS D
        LDX #KTHEN
        JSR MATCHKW
        PULS D
        LBNE SYNERR
        CMPD #0
        LBEQ NEXTLN     ; warunek falszywy: reszta linii pominieta
        JSR SKIPSP
        JSR ISDIGIT
        BCC S_GOTO      ; THEN numer
        JMP EXEC

S_GOTO  JSR EXPR
        JSR FINDLN
        LBCS ERRNOLN
        JMP GOLINE

S_GOSUB JSR EXPR
        JSR FINDLN
        LBCS ERRNOLN
        LDU GSP
        CMPU #GSTEND
        LBHS ERRNEST
        LDD CURLN
        STD ,U++
        STY ,U++
        STU GSP
        JMP GOLINE

S_RET   LDU GSP
        CMPU #GSTACK
        LBLS ERRRET
        LDY ,--U
        LDD ,--U
        STD CURLN
        STU GSP
        JMP NEXTST

; FOR v = start TO limit [STEP krok]
; wpis stosu FOR (10 B): zmienna, limit, krok, linia, pozycja w tekscie
S_FOR   JSR GETVAR
        LBCS SYNERR
        PSHS X
        LDB #'='
        JSR EXPECT
        JSR EXPR
        LDX ,S
        STD ,X
        LDX #KTO
        JSR MATCHKW
        LBNE SYNERR
        JSR EXPR
        PSHS D          ; limit
        LDX #KSTEP
        JSR MATCHKW
        BNE FS1
        JSR EXPR
        BRA FS2
FS1     LDD #1
FS2     PSHS D          ; krok.  Stos: krok, limit, zmienna
        LDX 4,S
        LDU FSP
FS3     CMPU #FSTACK    ; petla tej zmiennej juz jest? uzyj jej miejsca
        BLS FS5
        LEAU -10,U
        CMPX ,U
        BNE FS3
        BRA FS6
FS5     LDU FSP
        CMPU #FSTEND
        LBHS ERRNEST
FS6     STX ,U
        LDD 2,S
        STD 2,U
        LDD ,S
        STD 4,U
        LDD CURLN
        STD 6,U
        STY 8,U
        LEAU 10,U
        STU FSP
        LEAS 6,S
        JMP NEXTST

S_NEXT  LDU FSP
        CMPU #FSTACK
        LBLS ERRNEXT
        JSR GETVAR
        BCS NX2         ; NEXT bez zmiennej - petla wewnetrzna
NX1     CMPU #FSTACK
        LBLS ERRNEXT
        LEAU -10,U
        CMPX ,U
        BNE NX1
        LEAU 10,U
        STU FSP
NX2     LEAU -10,U
        LDX ,U
        LDD ,X
        ADDD 4,U
        STD ,X
        TST 4,U
        BMI NXNEG
        CMPD 2,U
        BGT NXDONE
        BRA NXLOOP
NXNEG   CMPD 2,U
        BLT NXDONE
NXLOOP  LDD 6,U
        STD CURLN
        LDY 8,U
        JMP NEXTST
NXDONE  STU FSP
        JMP NEXTST

; INPUT ["tekst";] v [,v ...]
S_INPUT JSR SKIPSP
        CMPA #'"'
        BNE IN1
        LEAY 1,Y
IP1     LDA ,Y
        BEQ IP2
        LEAY 1,Y
        CMPA #'"'
        BEQ IP2
        JSR OUTCH
        BRA IP1
IP2     JSR SKIPSP
        CMPA #';'
        BEQ IP3
        CMPA #','
        LBNE SYNERR
IP3     LEAY 1,Y
IN1     JSR GETVAR
        LBCS SYNERR
        PSHS X
INASK   LDA #'?'
        JSR OUTCH
        LDA #' '
        JSR OUTCH
        PSHS Y
        LDX #INBUF
        LDB #30
        JSR GETLN
        LDY #INBUF
        CLR INNEG
        JSR SKIPSP
        CMPA #'-'
        BNE INP
        INC INNEG
        LEAY 1,Y
INP     JSR GETNUM
        BCS INBAD
        PSHS D
        JSR SKIPSP
        TSTA
        PULS D
        BNE INBAD
        TST INNEG
        BEQ IN3
        JSR NEGD
IN3     PULS Y
        PULS X
        STD ,X
        JSR SKIPSP
        CMPA #','
        BNE IN4
        LEAY 1,Y
        BRA IN1
IN4     JMP NEXTST
INBAD   PULS Y
        LDX #MREDO
        JSR PUTSX
        BRA INASK

S_REM   JMP NEXTLN

S_END   JMP READY

S_POKE  JSR EXPR
        PSHS D
        LDB #','
        JSR EXPECT
        JSR EXPR
        PULS X
        STB ,X
        JMP NEXTST

; BANK n - wlacza strone n pamieci w okno $8000-$BFFF
S_BANK  JSR EXPR
        STB SLOT2
        JMP NEXTST

S_CLS   LDX #MCLS
        JSR PUTSX
        CLR COL
        JMP NEXTST

; LIST, LIST n, LIST n, (od n), LIST n,m
S_LIST  LDD #$7FFF
        STD LTO
        JSR GETNUM
        BCC LS1
        LDD #0          ; LIST bez argumentow - calosc
        STD LFROM
        BRA LS2
LS1     STD LFROM
        STD LTO         ; LIST n - tylko linia n
        JSR SKIPSP
        CMPA #','
        BEQ LS0
        CMPA #'-'
        BNE LS2
LS0     LEAY 1,Y
        LDD #$7FFF      ; LIST n, - od n do konca
        STD LTO
        JSR GETNUM
        BCS LS2
        STD LTO         ; LIST n,m
LS2     PSHS Y
        LDD LFROM
        JSR FINDLN
LS3     CMPX PROGEND
        BHS LSEND
        LDD ,X
        CMPD LTO
        BHI LSEND
        JSR PRUNS
        LDA #' '
        JSR OUTCH
        LEAX 2,X
        JSR PUTSX
        JSR NEWLINE
        JSR CHKBRK
        BCC LS3
LSEND   PULS Y
        JMP NEXTST

S_RUN   JSR CLRVARS
        LDX #PROGST
        JMP GOLINE

S_NEW   JSR DONEW
        JMP READY

S_BYE   LDA #2          ; standardowe mapowanie okna 2
        STA SLOT2
        JMP WARM

; SAVE n - zapis programu w slocie n na dysku
S_SAVE  JSR SLOTLBA
        LDD PROGEND
        SUBD #PROGST
        CMPD #MAXSAVE
        LBHI ERRBIG
        LDX #DBUF
        STD 2,X
        LDD #SAVEMAG
        STD ,X
        LDD SLBA
        JSR DWRITE
        LBCS ERRDISK
        LDX #PROGST
SV1     CMPX PROGEND
        BHS SV2
        LDD SLBA
        ADDD #1
        STD SLBA
        JSR DWRITE
        LBCS ERRDISK
        LEAX 512,X
        BRA SV1
SV2     JMP NEXTST

; LOAD n - wczytanie programu ze slotu n
S_LOAD  JSR SLOTLBA
        LDX #DBUF
        LDD SLBA
        JSR DREAD
        LBCS ERRDISK
        LDD DBUF
        CMPD #SAVEMAG
        LBNE ERRNOPR
        LDD DBUF+2
        CMPD #MAXSAVE
        LBHI ERRNOPR
        ADDD #PROGST
        STD LEND
        LDX #PROGST
LD1     CMPX LEND
        BHS LD2
        LDD SLBA
        ADDD #1
        STD SLBA
        JSR DREAD
        LBCS ERRDISK
        LEAX 512,X
        BRA LD1
LD2     LDD LEND
        STD PROGEND
        JSR CLRVARS
        JMP READY

; SLOTLBA: wyrazenie n (0-9) -> SLBA = 128 + 64*n
SLOTLBA JSR EXPR
        CMPD #9
        LBHI ERRSLOT
        LDA #SLOTLEN
        MUL
        ADDD #SLOTLB0
        STD SLBA
        RTS

; =====================================================================
;  Wyrazenia. Wynik w D.
;    EXPR := REL {(AND|OR) REL}
;    REL  := SUM [relacja SUM]
;    SUM  := TERM {(+|-) TERM}
;    TERM := FACTOR {(*|/|MOD) FACTOR}
; =====================================================================
EXPR    BSR REL
EXLOOP  PSHS D
        LDX #KAND
        JSR MATCHKW
        BEQ EXAND
        LDX #KOR
        JSR MATCHKW
        BEQ EXOR
        PULS D,PC
EXAND   BSR REL
        ANDA ,S
        ANDB 1,S
        LEAS 2,S
        BRA EXLOOP
EXOR    BSR REL
        ORA ,S
        ORB 1,S
        LEAS 2,S
        BRA EXLOOP

REL     BSR SUM
        PSHS D
        JSR SKIPSP
        CLRB            ; maska relacji: 1 '<', 2 '=', 4 '>'
RL1     LDA ,Y
        CMPA #'<'
        BNE RL2
        ORB #1
        BRA RL4
RL2     CMPA #'='
        BNE RL3
        ORB #2
        BRA RL4
RL3     CMPA #'>'
        BNE RL5
        ORB #4
RL4     LEAY 1,Y
        BRA RL1
RL5     TSTB
        BNE RL6
        PULS D,PC       ; brak relacji
RL6     PSHS B
        BSR SUM
        STD TMP
        LDD 1,S
        CMPD TMP
        BLT RLLT
        BEQ RLEQ
        LDB #4
        BRA RLCMP
RLLT    LDB #1
        BRA RLCMP
RLEQ    LDB #2
RLCMP   ANDB ,S
        LEAS 3,S
        BEQ RLF
        LDD #1
        RTS
RLF     LDD #0
        RTS

SUM     BSR TERM
SULOOP  PSHS D
        JSR SKIPSP
        CMPA #'+'
        BEQ SUADD
        CMPA #'-'
        BEQ SUSUB
        PULS D,PC
SUADD   LEAY 1,Y
        BSR TERM
        ADDD ,S++
        BRA SULOOP
SUSUB   LEAY 1,Y
        BSR TERM
        STD TMP
        PULS D
        SUBD TMP
        BRA SULOOP

TERM    BSR FACTOR
TLOOP   PSHS D
        JSR SKIPSP
        CMPA #'*'
        BEQ TMUL
        CMPA #'/'
        BEQ TDIV
        LDX #KMOD
        JSR MATCHKW
        BEQ TMOD
        PULS D,PC
TMUL    LEAY 1,Y
        BSR FACTOR
        PULS X
        STX TMP
        JSR MUL16
        BRA TLOOP
TDIV    LEAY 1,Y
        BSR FACTOR
        PULS X
        STX TMP
        JSR DIV16
        BRA TLOOP
TMOD    BSR FACTOR
        PULS X
        STX TMP
        JSR DIV16
        LDD RMNDR
        BRA TLOOP

FACTOR  JSR SKIPSP
        CMPA #'-'
        BNE FA1
        LEAY 1,Y
        BSR FACTOR
        JMP NEGD
FA1     CMPA #'+'
        BNE FA2
        LEAY 1,Y
        BRA FACTOR
FA2     CMPA #'('
        BNE FA3
        LEAY 1,Y
        JSR EXPR
        JMP CLOSEP
FA3     JSR GETNUM
        BCC FARET
        LDX #FUNTAB
        JSR FINDKW
        BEQ FAFUN
        JSR GETVAR
        LBCS SYNERR
        LDD ,X
FARET   RTS
FAFUN   PSHS X
        LDB #'('
        JSR EXPECT
        JSR EXPR
        JSR CLOSEP
        PULS X
        JMP ,X          ; funkcja: argument w D, wynik w D

CLOSEP  PSHS D
        LDB #')'
        JSR EXPECT
        PULS D,PC

; ---- funkcje ----
F_ABS   TSTA
        BPL FAB1
        JMP NEGD
FAB1    RTS

F_PEEK  TFR D,X
        LDB ,X
        CLRA
        RTS

F_USR   TFR D,X
        PSHS Y
        JSR ,X          ; procedura maszynowa zwraca wynik w D
        PULS Y,PC

; RND(n): liczba losowa 1..n; RND(0) - surowa wartosc 0..32767
F_RND   STD RNDN
        LDD SEED
        STD TMP
        LDD #25173
        JSR MUL16
        ADDD #13849
        STD SEED
        EXG A,B         ; starsze bity sa bardziej losowe
        ANDA #$7F
        STD TMP
        LDD RNDN
        BNE FR1
        LDD TMP
        RTS
FR1     JSR DIV16
        LDD RMNDR
        ADDD #1
        RTS

; =====================================================================
;  Arytmetyka
; =====================================================================
NEGD    COMA
        COMB
        ADDD #1
        RTS

; MUL16: D = TMP * D (mlodsze 16 bitow)
MUL16   STD MB
        LDA TMP+1
        LDB MB+1
        MUL
        STD MR
        LDA TMP
        LDB MB+1
        MUL
        ADDB MR
        STB MR
        LDA TMP+1
        LDB MB
        MUL
        ADDB MR
        STB MR
        LDD MR
        RTS

; DIV16: D = TMP / D (ze znakiem), RMNDR = reszta (znak dzielnej)
DIV16   STD DVSR
        LBEQ ERRDIV0
        CLR DSIGN
        CLR RSIGN
        TSTA
        BPL DV1
        COM DSIGN
        JSR NEGD
        STD DVSR
DV1     LDD TMP
        BPL DV2
        COM DSIGN
        COM RSIGN
        JSR NEGD
        STD TMP
DV2     LDD #0
        STD RMNDR
        LDB #16
        STB DCNT
DV3     ASL TMP+1
        ROL TMP
        ROL RMNDR+1
        ROL RMNDR
        LDD RMNDR
        SUBD DVSR
        BLO DV4
        STD RMNDR
        INC TMP+1
DV4     DEC DCNT
        BNE DV3
        TST RSIGN
        BEQ DV5
        LDD RMNDR
        JSR NEGD
        STD RMNDR
DV5     LDD TMP
        TST DSIGN
        BEQ DV6
        JSR NEGD
DV6     RTS

; =====================================================================
;  Analiza tekstu
; =====================================================================
SKIPSP  LDA ,Y
        CMPA #' '
        BNE SK1
        LEAY 1,Y
        BRA SKIPSP
SK1     RTS

; EXPECT: wymaga znaku z B (po spacjach), inaczej blad skladni
EXPECT  BSR SKIPSP
        PSHS B
        CMPA ,S+
        LBNE SYNERR
        LEAY 1,Y
        RTS

ISDIGIT CMPA #'0'
        BLO NOTDIG
        CMPA #'9'
        BHI NOTDIG
        ANDCC #$FE
        RTS
NOTDIG  ORCC #1
        RTS

; GETNUM: liczba dziesietna lub $hex -> D, C=0. Brak liczby: C=1.
GETNUM  BSR SKIPSP
        CMPA #'$'
        BEQ GNHEX
        BSR ISDIGIT
        BCS GNNO
        LDD #0
GN1     STD TMP
        LDA ,Y
        BSR ISDIGIT
        BCS GNEND
        LEAY 1,Y
        SUBA #'0'
        PSHS A
        LDD TMP
        ASLB
        ROLA
        STD TMP2        ; *2
        ASLB
        ROLA
        ASLB
        ROLA            ; *8
        ADDD TMP2       ; *10
        ADDB ,S+
        ADCA #0
        BRA GN1
GNHEX   LEAY 1,Y
        LDD #0
GH1     STD TMP
        LDA ,Y
        BSR HEXDIG
        BCS GNEND
        LEAY 1,Y
        PSHS A
        LDD TMP
        ASLB
        ROLA
        ASLB
        ROLA
        ASLB
        ROLA
        ASLB
        ROLA
        ORB ,S+
        BRA GH1
GNEND   LDD TMP
        ANDCC #$FE
GNNO    RTS

HEXDIG  BSR ISDIGIT
        BCS HD1
        SUBA #'0'
        RTS
HD1     ANDA #$DF
        CMPA #'A'
        BLO HDBAD
        CMPA #'F'
        BHI HDBAD
        SUBA #'A'-10
        ANDCC #$FE
        RTS
HDBAD   ORCC #1
        RTS

; GETVAR: litera A-Z -> X = adres zmiennej, C=0; inaczej C=1
GETVAR  JSR SKIPSP
        CMPA #'A'
        BLO GVNO
        CMPA #'Z'
        BHI GVNO
        LEAY 1,Y
        SUBA #'A'
        ASLA
        LDX #VARS
        LEAX A,X
        ANDCC #$FE
        RTS
GVNO    ORCC #1
        RTS

; MATCHKW: X -> slowo (zakonczone 0). Z=1 i Y za slowem, gdy pasuje.
MATCHKW JSR SKIPSP
        PSHS Y
MK1     LDA ,X+
        BEQ MKOK
        CMPA ,Y+
        BEQ MK1
        PULS Y,PC       ; Z=0 z porownania
MKOK    LEAS 2,S
        ORCC #$04
        RTS

; FINDKW: X -> tablica (slowo,0,adres)...,0. Z=1 i X = adres, gdy znaleziono.
FINDKW  TST ,X
        BEQ FKNO
        PSHS X
        BSR MATCHKW
        PULS X
        BEQ FKYES
FK1     LDA ,X+
        BNE FK1
        LEAX 2,X
        BRA FINDKW
FKYES   LDA ,X+
        BNE FKYES
        LDX ,X
        ORCC #$04
        RTS
FKNO    JSR SKIPSP      ; A = biezacy znak dla wywolujacego
        ANDCC #$FB
        RTS

; UPCASE: wielkie litery w LINEBUF (poza napisami w cudzyslowie)
UPCASE  LDX #LINEBUF
        CLRB
UC1     LDA ,X
        BEQ UC4
        CMPA #'"'
        BNE UC2
        COMB
UC2     TSTB
        BNE UC3
        CMPA #'a'
        BLO UC3
        CMPA #'z'
        BHI UC3
        SUBA #$20
        STA ,X
UC3     LEAX 1,X
        BRA UC1
UC4     RTS

; =====================================================================
;  Wejscie z buforem znakow wpisanych z wyprzedzeniem
; =====================================================================
; CHKBRK: przenosi czekajace znaki do KBUF. C=1, gdy wcisnieto Ctrl+C.
CHKBRK  PSHS B,X
CBK1    LDB KCNT
        CMPB #KBSIZE
        BHS CBK4        ; bufor pelny - reszta czeka w terminalu
        JSR CHKC
        BCC CBK3
        CMPA #3
        BEQ CBK2
        LDX #KBUF
        ABX
        STA ,X
        INC KCNT
        BRA CBK1
CBK2    CLR KCNT        ; Ctrl+C kasuje bufor
        ORCC #1
        BRA CBK3
CBK4    ANDCC #$FE
CBK3    PULS B,X,PC

; GETCH: znak z KBUF, a gdy pusty - z terminala (czeka)
GETCH   TST KCNT
        LBEQ GETC
        PSHS B,X
        LDX #KBUF
        LDB ,X
        PSHS B
        DEC KCNT
        LDB KCNT
        BEQ GCH2
GCH1    LDA 1,X
        STA ,X+
        DECB
        BNE GCH1
GCH2    PULS A
        PULS B,X,PC

; GETLN: X = bufor, B = maks. dlugosc. Echo i Backspace.
GETLN   PSHS X
        STB MAXLEN
        CLRB
GL1     JSR GETCH
        CMPA #13
        BEQ GL3
        CMPA #10
        BEQ GL3
        CMPA #8
        BEQ GL2
        CMPA #127
        BEQ GL2
        CMPA #' '
        BLO GL1
        CMPB MAXLEN
        BHS GL1
        STA ,X+
        INCB
        JSR PUTC
        BRA GL1
GL2     TSTB
        BEQ GL1
        DECB
        LEAX -1,X
        LDA #8
        JSR PUTC
        LDA #' '
        JSR PUTC
        LDA #8
        JSR PUTC
        BRA GL1
GL3     CLR ,X
        JSR NEWLINE
        PULS X,PC

; =====================================================================
;  Wyjscie
; =====================================================================
OUTCH   JSR PUTC
        CMPA #13
        BNE OC1
        CLR COL
        RTS
OC1     CMPA #10
        BEQ OC2
        INC COL
OC2     RTS

NEWLINE LDA #13
        BSR OUTCH
        LDA #10
        BRA OUTCH

PUTSX   LDA ,X+
        BEQ PX1
        BSR OUTCH
        BRA PUTSX
PX1     RTS

TABZ    LDA #' '
        BSR OUTCH
        LDA COL
        ANDA #7
        BNE TABZ
        RTS

; PRNUM: D ze znakiem dziesietnie
PRNUM   TSTA
        BPL PRUNS
        PSHS D
        LDA #'-'
        BSR OUTCH
        PULS D
        JSR NEGD
; PRUNS: D bez znaku dziesietnie
PRUNS   PSHS X
        LDX #POW10
        CLR STARTED
PU1     CLR DIGIT
PU2     CMPD ,X
        BLO PU3
        SUBD ,X
        INC DIGIT
        BRA PU2
PU3     PSHS D
        LDA DIGIT
        BNE PU4
        TST STARTED
        BNE PU4
        CMPX #POW10+8
        BNE PU5
PU4     INC STARTED
        ADDA #'0'
        BSR OUTCH
PU5     PULS D
        LEAX 2,X
        CMPX #POW10+10
        BNE PU1
        PULS X,PC

SHOWFREE LDD #MEMTOP
        SUBD PROGEND
        BSR PRUNS
        LDX #MFREE
        JMP PUTSX

; =====================================================================
;  Pomocnicze
; =====================================================================
DONEW   LDX #PROGST
        STX PROGEND
CLRVARS LDX #VARS
        LDB #52
CV1     CLR ,X+
        DECB
        BNE CV1
        LDX #GSTACK
        STX GSP
        LDX #FSTACK
        STX FSP
        LDB TICKS       ; domieszka z zegara do generatora losowego
        CLRA
        ADDD SEED
        STD SEED
        RTS

; =====================================================================
;  Bledy
; =====================================================================
SYNERR  LDX #MSYN
        BRA ERROR
ERRNOLN LDX #MNOLN
        BRA ERROR
ERRDIV0 LDX #MDIV0
        BRA ERROR
ERRMEM  LDX #MMEM
        BRA ERROR
ERRRET  LDX #MRET
        BRA ERROR
ERRNEXT LDX #MNEXT
        BRA ERROR
ERRNEST LDX #MNEST
        BRA ERROR
ERRDISK LDX #MDISK
        BRA ERROR
ERRNOPR LDX #MNOPR
        BRA ERROR
ERRBIG  LDX #MBIG
        BRA ERROR
ERRSLOT LDX #MSLOT
        BRA ERROR
ERRLNUM LDX #MLNUM
ERROR   TST COL
        BEQ ER1
        JSR NEWLINE
ER1     JSR PUTSX
        LDX CURLN
        BEQ ER2
        LDX #MINLN
        JSR PUTSX
        LDX CURLN
        LDD ,X
        JSR PRUNS
ER2     JSR NEWLINE
        JMP READY

; =====================================================================
;  Tablice
; =====================================================================
STMTAB  FCC "PRINT"
        FCB 0
        FDB S_PRINT
        FCC "?"
        FCB 0
        FDB S_PRINT
        FCC "LET"
        FCB 0
        FDB S_LET
        FCC "IF"
        FCB 0
        FDB S_IF
        FCC "GOTO"
        FCB 0
        FDB S_GOTO
        FCC "GOSUB"
        FCB 0
        FDB S_GOSUB
        FCC "RETURN"
        FCB 0
        FDB S_RET
        FCC "FOR"
        FCB 0
        FDB S_FOR
        FCC "NEXT"
        FCB 0
        FDB S_NEXT
        FCC "INPUT"
        FCB 0
        FDB S_INPUT
        FCC "REM"
        FCB 0
        FDB S_REM
        FCC "END"
        FCB 0
        FDB S_END
        FCC "STOP"
        FCB 0
        FDB S_END
        FCC "POKE"
        FCB 0
        FDB S_POKE
        FCC "BANK"
        FCB 0
        FDB S_BANK
        FCC "CLS"
        FCB 0
        FDB S_CLS
        FCC "LIST"
        FCB 0
        FDB S_LIST
        FCC "RUN"
        FCB 0
        FDB S_RUN
        FCC "NEW"
        FCB 0
        FDB S_NEW
        FCC "SAVE"
        FCB 0
        FDB S_SAVE
        FCC "LOAD"
        FCB 0
        FDB S_LOAD
        FCC "BYE"
        FCB 0
        FDB S_BYE
        FCB 0

FUNTAB  FCC "RND"
        FCB 0
        FDB F_RND
        FCC "ABS"
        FCB 0
        FDB F_ABS
        FCC "PEEK"
        FCB 0
        FDB F_PEEK
        FCC "USR"
        FCB 0
        FDB F_USR
        FCB 0

KTHEN   FCC "THEN"
        FCB 0
KTO     FCC "TO"
        FCB 0
KSTEP   FCC "STEP"
        FCB 0
KAND    FCC "AND"
        FCB 0
KOR     FCC "OR"
        FCB 0
KMOD    FCC "MOD"
        FCB 0

POW10   FDB 10000,1000,100,10,1

; =====================================================================
;  Komunikaty
; =====================================================================
MBANNER FCB 13,10
        FCC "MASZYNA BASIC v0.1"
        FCB 13,10,0
MFREE   FCC " bajtow wolnych"
        FCB 13,10,0
MOK     FCC "OK"
        FCB 13,10,0
MREDO   FCC "?POWTORZ"
        FCB 13,10,0
MINLN   FCC " W LINII "
        FCB 0
MBREAK  FCC "PRZERWANO"
        FCB 0
MSYN    FCC "?BLAD SKLADNI"
        FCB 0
MNOLN   FCC "?BRAK LINII"
        FCB 0
MDIV0   FCC "?DZIELENIE PRZEZ ZERO"
        FCB 0
MMEM    FCC "?BRAK PAMIECI"
        FCB 0
MRET    FCC "?RETURN BEZ GOSUB"
        FCB 0
MNEXT   FCC "?NEXT BEZ FOR"
        FCB 0
MNEST   FCC "?ZBYT GLEBOKIE ZAGNIEZDZENIE"
        FCB 0
MDISK   FCC "?BLAD DYSKU"
        FCB 0
MNOPR   FCC "?BRAK PROGRAMU"
        FCB 0
MBIG    FCC "?PROGRAM ZA DUZY"
        FCB 0
MSLOT   FCC "?SLOT 0-9"
        FCB 0
MLNUM   FCC "?NUMER LINII 1-32767"
        FCB 0
MCLS    FCB 27
        FCC "[2J"
        FCB 27
        FCC "[H"
        FCB 0

; =====================================================================
;  Dane (niezainicjowane)
; =====================================================================
VARS    RMB 52          ; A-Z
CURLN   RMB 2           ; biezaca linia (0 = tryb bezposredni)
PROGEND RMB 2           ; pierwszy wolny bajt za programem
GSP     RMB 2
FSP     RMB 2
TMP     RMB 2
TMP2    RMB 2
MB      RMB 2
MR      RMB 2
DVSR    RMB 2
RMNDR   RMB 2
DSIGN   RMB 1
RSIGN   RMB 1
DCNT    RMB 1
SEED    RMB 2
RNDN    RMB 2
COL     RMB 1
DIGIT   RMB 1
STARTED RMB 1
INNEG   RMB 1
LNUM    RMB 2
LTEXT   RMB 2
LLEN    RMB 2
LFROM   RMB 2
LTO     RMB 2
SLBA    RMB 2
LEND    RMB 2
MAXLEN  RMB 1
KCNT    RMB 1
KBSIZE  EQU 80
KBUF    RMB KBSIZE
GSTACK  RMB 4*16        ; GOSUB: 16 poziomow
GSTEND  EQU *
FSTACK  RMB 10*8        ; FOR: 8 poziomow
FSTEND  EQU *
LINEBUF RMB 80
INBUF   RMB 32
DBUF    RMB 512         ; bufor sektora (SAVE/LOAD)
PROGST  EQU *           ; tu zaczyna sie program BASIC
        END COLD
