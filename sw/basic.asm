; =====================================================================
;  MASZYNA BASIC v0.2 - interpreter BASIC-a (liczby calkowite 16 bit)
; =====================================================================
;
;  Instrukcje:
;    PRINT (lub ?)  LET  IF..THEN  GOTO  GOSUB  RETURN  FOR..TO..STEP  NEXT
;    INPUT  DIM  REM  END/STOP  POKE  BANK  CLS
;  Polecenia:
;    LIST [n | n, | n,m]  RUN  NEW  SAVE n  LOAD n  BYE
;  Dyski:
;    DISKS  DRIVES  DRIVE d  MOUNT n$,d  UNMOUNT d  MKDISK n$,kb[,e$]
;    RMDISK n$  LABEL d,e$
;  Pod systemem PS/M (BASIC.COM): SAVE n$ / LOAD n$ (pliki NAZWA.BAS),
;    FILES [wzorzec$]  KILL n$; BYE wraca do A>
;  Siec:
;    STATION n[,siec$]  STATIONS  NETOPEN p  NETCLOSE p  NETSEND s,p,t$
;  Funkcje liczbowe: RND ABS PEEK USR FRE LEN ASC VAL NET
;  Funkcje tekstowe: CHR$ STR$ LEFT$ RIGHT$ MID$ INKEY$ NET$
;  Operatory: + - * / MOD  = <> < > <= >=  AND OR  ( );  teksty: +  = <> < >
;  Zmienne: A-Z (liczby 16 bit), A$-Z$ (teksty do 80 znakow),
;           tablice A()-Z() i A$()-Z$() (DIM; bez DIM - indeksy 0..10).
;
;  Pamiec:
;    $1000-...      interpreter i jego dane
;    PROGST-...     tekst programu BASIC, za nim tablice (sterta)
;    ...-$7FFF      koniec obszaru programu i tablic
;    $8000-$BFFF    okno 2 - wolne, do przelaczania bankow (BANK n, PEEK/POKE)
;    $0500-$07FF    stos procesora (jak w monitorze)
;  Dysk: SAVE/LOAD n (n = 0..9) uzywa sektorow 128+64*n .. 191+64*n
;  w napedzie wybranym przez DRIVE.
; =====================================================================
        INCLUDE "rom.inc"

MEMTOP  EQU $8000       ; koniec obszaru programu
PSMBDOS EQU $C006       ; PS/M: wywolania systemowe
PSMWB   EQU $C003       ; PS/M: goracy start
STACKT  EQU $0800       ; szczyt stosu
SLOT2   EQU MMU+2       ; rejestr MMU okna $8000
SAVEMAG EQU $4250       ; "BP" - sygnatura zapisanego programu
MAXSAVE EQU 63*512      ; maks. rozmiar zapisywanego programu
SLOTLEN EQU 64          ; sektorow na jeden program
SLOTLB0 EQU 128         ; pierwszy sektor slotu 0
SMAX    EQU 80          ; maks. dlugosc zmiennej tekstowej
SSIZE   EQU SMAX+1      ; bajt dlugosci + znaki
STKSIZE EQU 600         ; stos tekstow tymczasowych
HMAX    EQU 8           ; liczba zapamietanych polecen
HLEN    EQU 80          ; miejsce na jedno polecenie (78 znakow + 0)

        ORG $1000

; =====================================================================
;  Start i petla glowna
; =====================================================================
COLD    CLR PSMFLG      ; uruchomiony przez PS/M? (CCP: X=$0080, BDOS pod $C006)
        CMPX #$0080
        BNE COLD1
        LDA PSMBDOS
        CMPA #$7E       ; JMP
        BNE COLD1
        INC PSMFLG
COLD1   LDS #STACKT
        LDX #MBANNER
        JSR PUTSX
        LDD #12345
        STD SEED
        CLR KCNT
        CLR TOSTR
        CLR CURDRV
        CLR HCNT
        CLR HISTON
        JSR SNDOFF      ; cisza
        CLR SCRMODE     ; obraz wylaczony, kolory domyslne
        CLR VMODE
        LDA #$1F        ; tekst: bialy na granatowym
        STA TATTR
        LDA #15
        STA PCOL
        JSR DONEW
        JSR SHOWFREE
READY   LDS #STACKT
        LDX CURLN       ; koniec programu (END, blad, Ctrl+C): cisza
        BEQ RDY1
        JSR SNDOFF
RDY1    CLR CURLN
        CLR CURLN+1
        LDX #MOK
        JSR PUTSX
GETL    LDS #STACKT
        CLR CURLN
        CLR CURLN+1
        LDX #LINEBUF
        LDB #78
        INC HISTON      ; historia tylko przy wpisywaniu polecen
        JSR GETLN
        CLR HISTON
        JSR HISTADD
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
EXEC    LDX #STRSTK     ; teksty tymczasowe zyja tylko w obrebie instrukcji
        STX STRSP
        JSR SKIPSP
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
        BEQ EDDONE      ; sam numer = usuniecie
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
EDDONE  JSR CLRVARS     ; tablice leza za programem - zmiana programu je kasuje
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
PRLOOP  LDX #STRSTK
        STX STRSP
        JSR ISSTR
        BCS PR2
        JSR SEXPR
        JSR PRSTR
        BRA PRSEP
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

S_LET   JSR GETLVAL
        LBCS SYNERR
        PSHS X,B        ; ,S = typ, 1,S = adres
        LDB #'='
        JSR EXPECT
        TST ,S
        BNE LETSTR
        JSR EXPR
        LEAS 1,S
        PULS X
        STD ,X
        JMP NEXTST
LETSTR  JSR SEXPR
        LEAS 1,S
        PULS U
        JSR STRSTORE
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
S_FOR   JSR GETNVAR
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
        JSR GETNVAR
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
IN1     JSR GETLVAL
        LBCS SYNERR
        PSHS X,B        ; ,S = typ, 1,S = adres
INASK   LDA #'?'
        JSR OUTCH
        LDA #' '
        JSR OUTCH
        PSHS Y          ; ,S = Y, 2,S = typ, 3,S = adres
        LDX #INBUF
        LDB #SMAX
        JSR GETLN
        TST 2,S
        BNE INSTR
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
IN3     LDX 3,S
        STD ,X
        BRA IN5
INSTR   LDX #INBUF      ; tekst: cala wpisana linia
        LDU 3,S
        PSHS U
        LEAU 1,U
        CLRB
INS1    LDA ,X+
        BEQ INS2
        CMPB #SMAX
        BHS INS2
        STA ,U+
        INCB
        BRA INS1
INS2    PULS U
        STB ,U
IN5     PULS Y
        LEAS 3,S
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
        JSR SCLEAR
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
        JSR SNDOFF
        TST PSMFLG
        BEQ BYE1
        JMP PSMWB       ; powrot do A>
BYE1    CLR DSEL        ; monitor uzywa napedu 0
        JMP WARM

; SAVE n - zapis programu w slocie n na dysku
S_SAVE  TST PSMFLG
        LBNE F_SAVE
        JSR SLOTLBA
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
S_LOAD  TST PSMFLG
        LBNE F_LOAD
        JSR SLOTLBA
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
SLOTLBA LDA CURDRV
        STA DSEL
        JSR EXPR
        CMPD #9
        LBHI ERRSLOT
        LDA #SLOTLEN
        MUL
        ADDD #SLOTLB0
        STD SLBA
        LDA DCMD        ; czy w napedzie jest dysk
        BPL SLE1
        TST DSIZE       ; dysk >= 8 MB - slot na pewno sie miesci
        BNE SLOK
        LDD SLBA
        ADDD #SLOTLEN
        CMPD DSIZE+1
        BHI SLE2
SLOK    RTS
SLE1    LDB #7          ; naped pusty
        JMP DKERRB
SLE2    LDX #MSLOTF
        JMP ERROR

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

REL     JSR ISSTR
        LBCC RELSTR
        BSR SUM
        PSHS D
        JSR GETRELOP
        TSTB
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
        LDX #SNFTAB
        JSR FINDKW
        BEQ FASF
        JSR GETLVAL
        LBCS SYNERR
        TSTB
        LBNE ERRTYPE
        LDD ,X
FARET   RTS
FASF    PSHS X          ; funkcja liczbowa z argumentem tekstowym
        LDB #'('
        JSR EXPECT
        JSR SEXPR
        JSR CLOSEX
        PULS U
        JMP ,U          ; X = tekst, wynik w D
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

CLOSEX  PSHS X
        LDB #')'
        JSR EXPECT
        PULS X,PC

PAREXP  LDB #'('
        JSR EXPECT
        JSR EXPR
        JMP CLOSEP

F_FRE   LDD #MEMTOP
        SUBD HEAPP
        RTS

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

; =====================================================================
;  Zmienne i tablice
; =====================================================================
; GETLVAL: zmienna lub element tablicy (A, A(i), A$, A$(i)).
;  Wynik: X = adres, B = typ (0 liczba, 1 tekst), C=0. Brak litery: C=1.
GETLVAL JSR SKIPSP
        CMPA #'A'
        BLO GLNO
        CMPA #'Z'
        BHI GLNO
        LEAY 1,Y
        SUBA #'A'
        LDB ,Y
        CMPB #'$'
        BEQ GLSTR
        CMPB #'('
        BEQ GLNARR
        ASLA            ; zmienna liczbowa
        LDX #VARS
        LEAX A,X
        CLRB
        ANDCC #$FE
        RTS
GLNARR  LEAY 1,Y
        ASLA
        ASLA
        LDU #NARR
        LEAU A,U
        LDB #2
        JSR ARRELEM
        CLRB
        ANDCC #$FE
        RTS
GLSTR   LEAY 1,Y
        LDB ,Y
        CMPB #'('
        BEQ GLSARR
        LDB #SSIZE      ; zmienna tekstowa: SVARS + litera*SSIZE
        MUL
        ADDD #SVARS
        TFR D,X
        LDB #1
        ANDCC #$FE
        RTS
GLSARR  LEAY 1,Y
        ASLA
        ASLA
        LDU #SARR
        LEAU A,U
        LDB #SSIZE
        JSR ARRELEM
        LDB #1
        ANDCC #$FE
        RTS
GLNO    ORCC #1
        RTS

; GETNVAR: jak GETLVAL, ale tylko liczba (inaczej blad typu)
GETNVAR JSR GETLVAL
        BCS GNV1
        TSTB
        LBNE ERRTYPE
        ANDCC #$FE
GNV1    RTS

; ARRELEM: U = opis tablicy, B = rozmiar elementu; Y za '('.
;  Liczy indeks, sprawdza zakres, w razie potrzeby tworzy tablice 0..10.
;  Wynik: X = adres elementu.
ARRELEM PSHS U,B
        JSR EXPR
        JSR CLOSEP
        TFR D,X         ; indeks (PULS B nadpisalby mlodszy bajt)
        PULS B,U
        STB ESIZE
        PSHS X          ; indeks
        LDX ,U
        BNE AE1
        LDD #11         ; tablica bez DIM: indeksy 0..10
        JSR DIMALLOC
AE1     PULS D
        TSTA
        LBMI ERRIDX
        CMPD 2,U
        LBHS ERRIDX
        STD TMP
        CLRA
        LDB ESIZE
        JSR MUL16       ; przesuniecie = indeks * rozmiar
        LDX ,U
        LEAX D,X
        RTS

; DIMALLOC: U = opis tablicy, D = liczba elementow, ESIZE = rozmiar elementu.
;  Przydziela i zeruje pamiec na stercie.
DIMALLOC PSHS D
        CMPD #16000
        LBHI ERRMEM
        LDA ESIZE
        CMPA #2
        BEQ DA0
        LDD ,S
        CMPD #400
        LBHI ERRMEM
DA0     LDD ,S
        STD TMP
        CLRA
        LDB ESIZE
        JSR MUL16       ; liczba bajtow
        ADDD HEAPP
        LBCS ERRMEM
        CMPD #MEMTOP
        LBHI ERRMEM
        LDX HEAPP
        STX ,U          ; adres tablicy
        STD HEAPP
        LDD ,S
        STD 2,U         ; liczba elementow
DA1     CMPX HEAPP
        BHS DA2
        CLR ,X+
        BRA DA1
DA2     PULS D,PC

; DIM A(n) [, B$(m) ...]  - indeksy 0..n
S_DIM   JSR SKIPSP
        CMPA #'A'
        LBLO SYNERR
        CMPA #'Z'
        LBHI SYNERR
        LEAY 1,Y
        SUBA #'A'
        ASLA
        ASLA
        LDU #NARR
        LDB #2
        PSHS A
        LDA ,Y
        CMPA #'$'
        BNE DM1
        LEAY 1,Y
        LDU #SARR
        LDB #SSIZE
DM1     PULS A
        LEAU A,U
        PSHS B
        JSR SKIPSP
        PULS B
        CMPA #'('       ; DIM A / DIM A$ bez nawiasu: zwykla zmienna,
        BNE DM8         ; istnieje zawsze - nic do zrobienia
        PSHS U,B
        LDB #'('
        JSR EXPECT
        JSR EXPR
        JSR CLOSEP
        TFR D,X
        PULS B,U
        STB ESIZE
        TFR X,D
        TSTA
        LBMI ERRIDX
        ADDD #1         ; liczba elementow = n+1
        LDX ,U
        LBNE ERRREDM
        JSR DIMALLOC
DM8     JSR SKIPSP
        CMPA #','
        BNE DM9
        LEAY 1,Y
        BRA S_DIM
DM9     JMP NEXTST

; =====================================================================
;  Teksty
;  Tekst = bajt dlugosci + znaki. Teksty tymczasowe leza na stosie
;  STRSTK..STREND (wskaznik STRSP), kasowanym na poczatku kazdej instrukcji.
;  Kazda procedura zwraca swoj wynik w miejscu, gdzie byl STRSP przy wejsciu.
; =====================================================================

; ISSTR: C=0, gdy pod Y zaczyna sie wyrazenie tekstowe ("..." lub nazwa z $)
ISSTR   JSR SKIPSP
        CMPA #'"'
        BEQ ISTY
        CMPA #'A'
        BLO ISTN
        CMPA #'Z'
        BHI ISTN
        PSHS Y
IST1    LEAY 1,Y
        LDA ,Y
        CMPA #'A'
        BLO IST2
        CMPA #'Z'
        BLS IST1
IST2    PULS Y
        CMPA #'$'
        BEQ ISTY
ISTN    ORCC #1
        RTS
ISTY    ANDCC #$FE
        RTS

; SEXPR: wyrazenie tekstowe  SPRIM { + SPRIM }  ->  X = wynik
SEXPR   JSR SPRIM
        PSHS X
SE1     JSR SKIPSP
        CMPA #'+'
        BNE SE9
        LEAY 1,Y
        JSR SPRIM       ; drugi tekst lezy zaraz za pierwszym
        LDU ,S
        LDB ,U
        ADDB ,X
        LBCS ERRSTR
        STB ,U          ; nowa dlugosc
        LDB ,X
        BEQ SE3
SE2     LDA 1,X         ; usun bajt dlugosci drugiego tekstu
        STA ,X+
        DECB
        BNE SE2
SE3     STX STRSP
        BRA SE1
SE9     PULS X,PC

; SPRIM: "tekst", zmienna, element tablicy lub funkcja tekstowa
SPRIM   JSR SKIPSP
        CMPA #'"'
        BEQ SPLIT
        LDX #SFUNTAB
        JSR FINDKW
        BNE SP1
        JMP ,X
SP1     LDX STRSP
        PSHS X
        JSR GETLVAL
        LBCS SYNERR
        TSTB
        LBEQ ERRTYPE
        PULS U          ; indeks tablicy mogl zostawic teksty - usun je
        STU STRSP
        JMP PUSHSTR
SPLIT   LEAY 1,Y
        LDX STRSP
        PSHS X
        CLR ,X+
SL1     LDA ,Y
        BEQ SL2
        LEAY 1,Y
        CMPA #'"'
        BEQ SL2
        CMPX #STREND
        LBHS ERRSTR
        STA ,X+
        BRA SL1
SL2     STX STRSP
        TFR X,D
        SUBD ,S
        DECB
        PULS X
        STB ,X
        RTS

; PUSHSTR: kopiuje tekst spod X na stos tekstow -> X = kopia
PUSHSTR LDU STRSP
        PSHS U
        CLRA
        LDB ,X
        ADDD #1
        ADDD STRSP
        CMPD #STREND
        LBHI ERRSTR
        LDB ,X+
        STB ,U+
        BEQ PSH2
PSH1    LDA ,X+
        STA ,U+
        DECB
        BNE PSH1
PSH2    STU STRSP
        PULS X,PC

; STRSTORE: zapis tekstu X do zmiennej U (obcina do SMAX znakow)
STRSTORE LDB ,X+
        CMPB #SMAX
        BLS SST1
        LDB #SMAX
SST1    STB ,U+
        BEQ SST3
SST2    LDA ,X+
        STA ,U+
        DECB
        BNE SST2
SST3    RTS

; PRSTR: wypisuje tekst X
PRSTR   LDB ,X+
        BEQ PRS2
PRS1    LDA ,X+
        JSR OUTCH
        DECB
        BNE PRS1
PRS2    RTS

; STRCMP: porownanie tekstu U z tekstem X. B = 1 (U<X), 2 (rowne), 4 (U>X)
STRCMP  LDA ,U+
        LDB ,X+
        PSHS D          ; ,S = dlugosc U, 1,S = dlugosc X
SC1     TST ,S
        BEQ SCUEND
        TST 1,S
        BEQ SCGT
        LDA ,U+
        CMPA ,X+
        BLO SCLT
        BHI SCGT
        DEC ,S
        DEC 1,S
        BRA SC1
SCUEND  TST 1,S
        BEQ SCEQ
SCLT    LDB #1
        BRA SCX
SCEQ    LDB #2
        BRA SCX
SCGT    LDB #4
SCX     LEAS 2,S
        RTS

; GETRELOP: relacja pod Y -> B = maska (1 '<', 2 '=', 4 '>'), 0 = brak
GETRELOP JSR SKIPSP
        CLRB
GR1     LDA ,Y
        CMPA #'<'
        BNE GR2
        ORB #1
        BRA GR4
GR2     CMPA #'='
        BNE GR3
        ORB #2
        BRA GR4
GR3     CMPA #'>'
        BNE GR5
        ORB #4
GR4     LEAY 1,Y
        BRA GR1
GR5     RTS

; Porownanie tekstow w wyrazeniu: s1 relacja s2 -> 1 lub 0
RELSTR  JSR SEXPR
        PSHS X
        JSR GETRELOP
        TSTB
        LBEQ ERRTYPE
        PSHS B
        JSR SEXPR
        LDU 1,S
        JSR STRCMP
        ANDB ,S
        LEAS 3,S
        BEQ RSF
        LDD #1
        RTS
RSF     LDD #0
        RTS

; ---- funkcje tekstowe (wynik X) ----
F_CHR   LDX STRSP
        PSHS X
        JSR PAREXP
        PULS X
        JSR CHKSP8
        LDA #1
        STA ,X
        STB 1,X
        LEAU 2,X
        STU STRSP
        RTS

F_STR   LDX STRSP
        PSHS X
        JSR PAREXP
        LDX ,S
        JSR CHKSP8
        LEAX 1,X
        STX STRPOS
        INC TOSTR       ; PRNUM pisze do tekstu
        JSR PRNUM
        CLR TOSTR
        PULS X
        LDD STRPOS
        STD STRSP
        PSHS X
        SUBD ,S++
        DECB
        STB ,X
        RTS

; CHKSP8: czy na stosie tekstow jest 8 wolnych bajtow od X
CHKSP8  PSHS D
        TFR X,D
        ADDD #8
        CMPD #STREND
        LBHI ERRSTR
        PULS D,PC

; SARG1: ( tekst , liczba )  ->  X = tekst, B = liczba obcieta do 0..255
SARG1   LDB #'('
        JSR EXPECT
        JSR SEXPR
        PSHS X
        LDB #','
        JSR EXPECT
        JSR EXPR
        JSR CLOSEP
        JSR CLAMP8
        PULS X,PC

; CLAMP8: D -> B w zakresie 0..255
CLAMP8  TSTA
        BMI CLM0
        BEQ CLM1
        LDB #255
CLM1    RTS
CLM0    CLRB
        RTS

F_LEFT  BSR SARG1
        CMPB ,X
        BLS FLE1
        LDB ,X
FLE1    STB SCNT
        CLR SOFF
        BRA SUBSTR

F_RIGHT BSR SARG1
        CMPB ,X
        BLS FRI1
        LDB ,X
FRI1    STB SCNT
        LDA ,X
        SUBA SCNT
        STA SOFF
        BRA SUBSTR

; MID$(tekst, poczatek [, ile])  - poczatek od 1
F_MID   LDB #'('
        JSR EXPECT
        JSR SEXPR
        PSHS X
        LDB #','
        JSR EXPECT
        JSR EXPR
        JSR CLAMP8
        TSTB
        BNE FMI1
        INCB
FMI1    DECB
        STB SOFF
        LDB #255
        STB SCNT
        JSR SKIPSP
        CMPA #','
        BNE FMI2
        LEAY 1,Y
        JSR EXPR
        JSR CLAMP8
        STB SCNT
FMI2    JSR CLOSEP
        PULS X
        LDA ,X          ; dlugosc
        CMPA SOFF
        BHI FMI3
        STA SOFF        ; poczatek za koncem -> tekst pusty
        CLR SCNT
        BRA SUBSTR
FMI3    SUBA SOFF       ; ile znakow zostalo
        CMPA SCNT
        BHS SUBSTR
        STA SCNT

; SUBSTR: X = tekst; zostawia SCNT znakow od pozycji SOFF (od 0)
SUBSTR  LDB SCNT
        STB ,X
        LEAU 1,X
        PSHS X
        LEAX 1,X
        LDB SOFF
        ABX
        LDB SCNT
        BEQ SUB2
SUB1    LDA ,X+
        STA ,U+
        DECB
        BNE SUB1
SUB2    STU STRSP
        PULS X,PC

; ---- funkcje liczbowe z argumentem tekstowym (X = tekst, wynik D) ----
F_LEN   LDB ,X
        CLRA
        RTS

F_ASC   CLRA
        LDB ,X
        BEQ FAS1
        LDB 1,X
FAS1    RTS

F_VAL   PSHS X          ; zakoncz tekst zerem
        LDB ,X
        LEAX 1,X
        ABX
        CLR ,X
        PULS X
        PSHS Y
        LEAY 1,X
        CLR INNEG
        JSR SKIPSP
        CMPA #'-'
        BNE FVA1
        INC INNEG
        LEAY 1,Y
FVA1    JSR GETNUM
        BCC FVA2
        LDD #0
FVA2    TST INNEG
        BEQ FVA3
        JSR NEGD
FVA3    PULS Y,PC

; =====================================================================
;  Dyski
; =====================================================================
; CLRREC: zeruje rekord opisu dysku
CLRREC  LDX #DREC
        LDB #64
CRC1    CLR ,X+
        DECB
        BNE CRC1
        LDA #$FF
        STA DREC+51
        RTS

; STRTOREC: kopiuje tekst X do U (maks. B znakow; reszta rekordu juz wyzerowana)
STRTOREC CMPB ,X
        BLS STR1
        LDB ,X
STR1    LEAX 1,X
        TSTB
        BEQ STR3
STR2    LDA ,X+
        STA ,U+
        DECB
        BNE STR2
STR3    RTS

; RECNAME: wyrazenie tekstowe -> nazwa w rekordzie
RECNAME JSR SEXPR
        LDU #DREC
        LDB #15
        BRA STRTOREC

; GETDRV: wyrazenie -> B = naped 0-3
GETDRV  JSR EXPR
        CMPD #3
        LBHI ERRDRV
        RTS

; DISKCMD: A = rozkaz kontrolera dla rekordu DREC; blad -> komunikat
DISKCMD LDX #DREC
        STX DDMA
        STA DCMD
        LDA DCMD
        BITA #$40
        BNE DKERR
        RTS
DKERR   LDB DERR
DKERRB  DECB            ; kod 1..7 -> komunikat
        CMPB #6
        BLS DKE1
        LDB #4
DKE1    ASLB
        LDX #DKMSGS
        ABX
        LDX ,X
        JMP ERROR

; po zmianie dyskow w napedach PS/M musi przeczytac katalogi od nowa
DSKDONE TST PSMFLG
        LBEQ NEXTST
        LDB #13
        JSR PSMBDOS
        JMP NEXTST

; =====================================================================
;  Pliki pod systemem PS/M
; =====================================================================
; SAVE nazwa$ - program do pliku (rekord 0: "BP" + dlugosc, dalej tekst)
F_SAVE  JSR FNAME
        LDX #BFCB
        LDB #19         ; usun stary
        JSR PSMBDOS
        LDX #BFCB
        LDB #22         ; utworz
        JSR PSMBDOS
        TSTA
        LBMI ERRDFUL
        LDX #DBUF
        LDB #128
PFS1     CLR ,X+
        DECB
        BNE PFS1
        LDD #SAVEMAG
        STD DBUF
        LDD PROGEND
        SUBD #PROGST
        STD DBUF+2
        LDX #DBUF
        BSR FWREC
        LDX #PROGST
PFS2     CMPX PROGEND
        BHS PFS3
        BSR FWREC
        LEAX 128,X
        BRA PFS2
PFS3     LDX #BFCB
        LDB #16         ; zamknij
        JSR PSMBDOS
        BSR FDMA0
        JMP NEXTST

; zapisz rekord spod X (X zachowany)
FWREC   PSHS X
        LDB #26
        JSR PSMBDOS
        LDX #BFCB
        LDB #21
        JSR PSMBDOS
        PULS X
        TSTA
        BEQ FDMA9
        LDX #BFCB       ; dysk pelny: zamknij to, co jest
        LDB #16
        JSR PSMBDOS
        BSR FDMA0
        JMP ERRDFUL

FDMA0   LDX #$0080      ; domyslny bufor DMA systemu
        LDB #26
        JSR PSMBDOS
FDMA9   RTS

; czytaj rekord do X (X zachowany) -> A=0 ok
FRREC   PSHS X
        LDB #26
        JSR PSMBDOS
        LDX #BFCB
        LDB #20
        JSR PSMBDOS
        PULS X,PC

; LOAD nazwa$
F_LOAD  JSR FNAME
        LDX #BFCB
        LDB #15         ; otworz
        JSR PSMBDOS
        TSTA
        LBMI ERRNOF
        LDX #DBUF
        BSR FRREC
        TSTA
        BNE FLBAD
        LDD DBUF
        CMPD #SAVEMAG
        BNE FLBAD
        LDD DBUF+2
        CMPD #MEMTOP-PROGST
        BHI FLBAD
        ADDD #PROGST
        STD LEND
        LDX #PROGST
PFL1     CMPX LEND
        BHS PFL2
        BSR FRREC
        TSTA
        BNE FLBAD
        LEAX 128,X
        BRA PFL1
PFL2     BSR FDMA0
        LDD LEND
        STD PROGEND
        JSR CLRVARS
        JMP READY
FLBAD   BSR FDMA0
        JSR DONEW
        JMP ERRNOPR

; KILL nazwa$ - usuwa plik
S_KILL  TST PSMFLG
        LBEQ ERRNOPSM
        JSR SEXPR
        CLRB
        JSR MKFCB
        LDX #BFCB
        LDB #19
        JSR PSMBDOS
        TSTA
        LBMI ERRNOF
        JMP NEXTST

; FILES [wzorzec$] - lista plikow (domyslnie wszystkie na biezacym dysku)
S_FILES TST PSMFLG
        LBEQ ERRNOPSM
        JSR SKIPSP
        TSTA
        BEQ FI0
        CMPA #':'
        BEQ FI0
        JSR SEXPR
        LDB #1          ; wolno * i ?
        JSR MKFCB
        BRA FI1
FI0     LDX #MALL
        LDB #1
        JSR MKFCB
FI1     CLR BFCB+12
        LDX #DBUF
        LDB #26
        JSR PSMBDOS
        CLR DIDX
        LDB #17         ; szukaj pierwszego
FI2     LDX #BFCB
        JSR PSMBDOS
        TSTA
        BMI FI9
        LDA DBUF+10     ; plik systemowy - ukryty
        BMI FI5
        INC DIDX
        LDX #DBUF+1
        LDB #8
FI3     LDA ,X+
        ANDA #$7F
        CMPA #' '
        BEQ FI3A
        JSR OUTCH
FI3A    DECB
        BNE FI3
        LDA #'.'
        JSR OUTCH
        LDB #3
FI4     LDA ,X+
        ANDA #$7F
        JSR OUTCH
        DECB
        BNE FI4
        LDB COL         ; kolumny co 14 znakow
        ADDB #13
        CMPB #64
        BHS FI4B
        LDA #' '
FI4A    JSR OUTCH
        LDB COL
        CMPB #14
        BEQ FI5
        CMPB #28
        BEQ FI5
        CMPB #42
        BEQ FI5
        CMPB #56
        BEQ FI5
        BRA FI4A
FI4B    JSR NEWLINE
FI5     LDB #18         ; szukaj nastepnego
        BRA FI2
FI9     JSR FDMA0
        TST COL
        BEQ FI10
        JSR NEWLINE
FI10    TST DIDX
        LBNE NEXTST
        LDX #MPUSTY
        JSR PUTSX
        JSR NEWLINE
        JMP NEXTST

; FNAME: wyrazenie tekstowe -> jednoznaczna nazwa w BFCB (typ domyslny BAS)
FNAME   JSR SEXPR
        CLRB
        JSR MKFCB
        LDX #BFCB+1
        LDB #11
FN1     LDA ,X+
        CMPA #'?'
        LBEQ ERRFNAM
        DECB
        BNE FN1
        RTS

; MKFCB: tekst X ([dlugosc][znaki]) -> BFCB: [d:]nazwa[.typ];
; B=1: wolno * i ?; bez typu - BAS
MKFCB   PSHS Y          ; Y = wskaznik tekstu programu
        BSR MKFCB0
        PULS Y,PC
MKFCB0  STB FNWILD
        LDU #BFCB
        CLR ,U
        LDB #11
        LDA #' '
MF0     STA B,U
        DECB
        BNE MF0
        LDB #12
MF00    CLR B,U
        INCB
        CMPB #36
        BLO MF00
        LDB ,X+
        STB FNLEN
        CMPB #2
        BLO MF1
        LDA 1,X
        CMPA #':'
        BNE MF1
        LDA ,X
        ANDA #$DF
        SUBA #'A'
        CMPA #5          ; A-F (E, F - dyski sieciowe PS/M)
        LBHI ERRFNAM
        INCA
        STA ,U
        LEAX 2,X
        DEC FNLEN
        DEC FNLEN
MF1     LEAY 1,U
        LDB #8
        BSR MFFLD
        LDA 1,U
        CMPA #' '
        LBEQ ERRFNAM    ; pusta nazwa
        TST FNLEN
        BEQ MFDEF
        LDA ,X+
        DEC FNLEN
        CMPA #'.'
        LBNE ERRFNAM
        LEAY 9,U
        LDB #3
        BSR MFFLD
        TST FNLEN
        LBNE ERRFNAM
        RTS
MFDEF   LDD #$4241      ; "BA"
        STD 9,U
        LDA #'S'
        STA 11,U
        RTS

; pole nazwy: do B znakow z X do Y (do kropki lub konca tekstu)
MFFLD   TST FNLEN
        BEQ MFF9
        LDA ,X
        CMPA #'.'
        BEQ MFF9
        LEAX 1,X
        DEC FNLEN
        CMPA #'*'
        BEQ MFSTAR
        CMPA #'a'
        BLO MFF1
        CMPA #'z'
        BHI MFF1
        SUBA #32
MFF1    CMPA #' '
        LBLS ERRFNAM
        CMPA #':'
        LBEQ ERRFNAM
        CMPA #'?'
        BNE MFF2
        TST FNWILD
        LBEQ ERRFNAM
MFF2    TSTB
        LBEQ ERRFNAM    ; za dluga
        STA ,Y+
        DECB
        BRA MFFLD
MFSTAR  TST FNWILD
        LBEQ ERRFNAM
        LDA #'?'
MFS1    TSTB
        BEQ MFFLD
        STA ,Y+
        DECB
        BRA MFS1
MFF9    RTS

ERRFNAM LDX #MFNAM
        JMP ERROR
ERRNOF  LDX #MNOF
        JMP ERROR
ERRDFUL LDX #MDFUL
        JMP ERROR
ERRNOPSM LDX #MNOPSM
        JMP ERROR

; DRIVE d - naped dla SAVE i LOAD
S_DRIVE JSR GETDRV
        STB CURDRV
        JMP NEXTST

; MOUNT nazwa$, d - podlacza dysk z biblioteki do napedu d
S_MOUNT JSR CLRREC
        JSR RECNAME
        LDB #','
        JSR EXPECT
        JSR GETDRV
        STB DSEL
        LDA #$13
        JSR DISKCMD
        JMP DSKDONE

; UNMOUNT d - odlacza dysk od napedu
S_UMNT  JSR GETDRV
        STB DSEL
        LDA #$14
        JSR DISKCMD
        JMP DSKDONE

; RMDISK nazwa$ - usuwa dysk z biblioteki
S_RMDSK JSR CLRREC
        JSR RECNAME
        LDA #$12
        JSR DISKCMD
        JMP NEXTST

; MKDISK nazwa$, kb [, etykieta$] - tworzy dysk w bibliotece
S_MKDSK JSR CLRREC
        JSR RECNAME
        LDB #','
        JSR EXPECT
        JSR EXPR        ; rozmiar w KB
        TSTA
        BMI MKBAD
        CMPD #0
        BEQ MKBAD
        ASLB            ; sektory = KB * 2
        ROLA
        STD DREC+49
        JSR SKIPSP
        CMPA #','
        BNE MKD1
        LEAY 1,Y
        JSR SEXPR
        LDU #DREC+16
        LDB #31
        JSR STRTOREC
MKD1     LDA #$11
        JSR DISKCMD
        JMP NEXTST
MKBAD   LDX #MDINV
        JMP ERROR

; LABEL d, etykieta$ - zmienia etykiete dysku w napedzie d
S_LABEL JSR GETDRV
        STB DSEL
        LDB #','
        JSR EXPECT
        JSR CLRREC
        JSR SEXPR
        LDU #DREC+16
        LDB #31
        JSR STRTOREC
        LDA #$16
        JSR DISKCMD
        JMP DSKDONE

; DISKS - lista dyskow w bibliotece
S_DISKS CLR DIDX
        CLR DIDX+1
DS1     JSR CLRREC
        CLR DLBA
        LDD DIDX
        STD DLBA+1      ; numer pozycji w bibliotece
        LDX #DREC
        STX DDMA
        LDA #$10
        STA DCMD
        LDA DCMD
        BITA #$40
        BNE DS9
        JSR PRDREC
        LDD DIDX
        ADDD #1
        STD DIDX
        JSR CHKBRK
        BCC DS1
        JMP NEXTST
DS9     LDB DERR
        CMPB #1         ; "nie ma" = koniec listy
        LBNE DKERRB
        LDD DIDX
        BNE DS10
        LDX #MPUSTY
        JSR PUTSX
        JSR NEWLINE
DS10    JMP NEXTST

; DRIVES - zawartosc napedow 0-3
S_DRVS  CLR DIDX
DRV1    LDA DIDX
        ADDA #'0'
        JSR OUTCH
        LDA #':'
        JSR OUTCH
        LDA #' '
        JSR OUTCH
        LDB DIDX
        STB DSEL
        JSR CLRREC
        LDX #DREC
        STX DDMA
        LDA #$15
        STA DCMD
        LDA DCMD
        BITA #$40
        BNE DRV2
        LDA #$FF        ; numer napedu juz wypisany
        STA DREC+51
        JSR PRDREC
        BRA DRV3
DRV2    LDX #MPUSTY
        JSR PUTSX
        JSR NEWLINE
DRV3    INC DIDX
        LDA DIDX
        CMPA #4
        BLO DRV1
        JMP NEXTST

; PRDREC: wypisuje rekord: nazwa, rozmiar, [naped], etykieta
PRDREC  LDX #DREC
        JSR PUTSX
        LDB #18
        JSR TABTO
        LSR DREC+48     ; sektory / 2 = KB
        ROR DREC+49
        ROR DREC+50
        LDD DREC+49
        JSR PRUNS
        LDX #MKB
        JSR PUTSX
        LDB #29
        JSR TABTO
        LDA DREC+51
        CMPA #$FF
        BEQ PDR1
        LDA #'['
        JSR OUTCH
        LDA DREC+51
        ADDA #'0'
        JSR OUTCH
        LDA #']'
        JSR OUTCH
PDR1    LDB #33
        JSR TABTO
        LDX #DREC+16
        JSR PUTSX
        JMP NEWLINE

; TABTO: spacje do kolumny B
TABTO   CMPB COL
        BLS TT1
        LDA #' '
        JSR OUTCH
        BRA TABTO
TT1     RTS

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

; GETLN: X = bufor, B = maks. dlugosc. Echo, Backspace i klawisze strzalek:
;   strzalka w gore - poprzednie polecenie z historii (gdy HISTON<>0),
;                     kolejne nacisniecia siegaja dalej wstecz;
;   strzalka w dol  - czysci linie.
;   Inne sekwencje ESC (strzalki w bok, Delete...) sa pomijane.
GETLN   PSHS X
        STB MAXLEN
        CLR HPOS
        CLRB
GL1     JSR GETCH
GLCH    CMPA #13
        BEQ GL3
        CMPA #10
        BEQ GL3
        CMPA #8
        BEQ GL2
        CMPA #127
        BEQ GL2
        CMPA #27
        BEQ GLESC
        CMPA #' '
        BLO GL1
        CMPB MAXLEN
        BHS GL1
        STA ,X+
        INCB
        JSR ECHO
        BRA GL1
GL2     TSTB
        BEQ GL1
        JSR RUBOUT
        BRA GL1
GL3     CLR ,X
        JSR NEWLINE     ; (NEWLINE -> OUTCH -> takze ekran)
        PULS X,PC
; sekwencje ESC [ ... lub ESC O ...
GLESC   JSR GETCH
        CMPA #'['
        BEQ GLCSI
        CMPA #'O'
        BEQ GLSS3
        BRA GLCH        ; samo ESC - nastepny znak traktujemy zwyczajnie
GLCSI   JSR GETCH       ; pomin parametry (cyfry i ';')
        CMPA #'0'
        BLO GLFIN
        CMPA #';'
        BLS GLCSI
        BRA GLFIN
GLSS3   JSR GETCH
GLFIN   CMPA #'A'
        BEQ GLUP
        CMPA #'B'
        BEQ GLDOWN
        BRA GL1         ; inne klawisze - bez dzialania
GLDOWN  JSR ERASEL
        CLR HPOS
        BRA GL1
GLUP    TST HISTON
        BEQ GL1
        LDA HPOS
        CMPA HCNT
        BHS GL1         ; starszych polecen nie ma
        JSR ERASEL
        LDA HPOS
        INC HPOS
        LDB #HLEN
        MUL
        ADDD #HIST
        TFR D,U         ; U = wpis historii
        CLRB
GLU1    LDA ,U+
        LBEQ GL1
        CMPB MAXLEN
        LBHS GL1
        STA ,X+
        INCB
        JSR ECHO
        BRA GLU1

; RUBOUT: usuwa ostatni znak linii (X, B) z bufora i z ekranu
RUBOUT  DECB
        LEAX -1,X
        LDA #8
        JSR ECHO
        LDA #' '
        JSR ECHO
        LDA #8
        JMP ECHO

; ERASEL: usuwa cala wpisana linie
ERASEL  TSTB
        BEQ ERL9
        BSR RUBOUT
        BRA ERASEL
ERL9    RTS

; HISTADD: LINEBUF -> poczatek historii (bez pustych linii i powtorzen)
HISTADD LDX #LINEBUF
        TST ,X
        BEQ HA9
        TST HCNT
        BEQ HA2
        LDU #HIST       ; takie samo jak ostatnie?
HA1     LDA ,X+
        CMPA ,U+
        BNE HA2
        TSTA
        BNE HA1
        RTS
HA2     LDX #HIST+(HMAX-1)*HLEN ; przesun starsze wpisy o jeden
        LDU #HIST+HMAX*HLEN
HA3     CMPX #HIST
        BLS HA4
        LDA ,-X
        STA ,-U
        BRA HA3
HA4     LDX #LINEBUF
        LDU #HIST
HA5     LDA ,X+
        STA ,U+
        BNE HA5
        LDA HCNT
        CMPA #HMAX
        BHS HA9
        INC HCNT
HA9     RTS

; =====================================================================
;  Grafika
;  Obraz lezy w stronie VPAGE; na czas rysowania wlaczamy ja w okno 2
;  ($8000-$BFFF), a potem przywracamy poprzednie mapowanie (BANK).
; =====================================================================
VWIN    EQU $8000

VMAP    PSHS A
        LDA SLOT2
        STA VSAVE
        LDA VPAGE
        STA SLOT2
        PULS A,PC

VUNMAP  PSHS A
        LDA VSAVE
        STA SLOT2
        PULS A,PC

; SCREEN n - tryb obrazu: 0 wylaczony, 1 tekst 40x25, 2 grafika 320x200
;            w 4 kolorach, 3 grafika 160x200 w 16 kolorach
S_SCRN  JSR EXPR
        CMPD #3
        LBHI ERRMODE
        STB VMODE
        STB SCRMODE
        JSR SCLEAR
        JMP NEXTST

; SCLEAR: czysci ekran w biezacym trybie
SCLEAR  PSHS D,X
        JSR VMAP
        LDA SCRMODE
        CMPA #1
        BEQ SCTX
        CLR VCURON
        TSTA
        BEQ SCLX
        LDX #VWIN
SCLG    CLR ,X+
        CMPX #VWIN+16000
        BLO SCLG
        BRA SCLX
SCTX    LDX #VWIN
        LDA #' '
        LDB TATTR
SCT1    STA ,X
        STB $400,X
        LEAX 1,X
        CMPX #VWIN+1000
        BLO SCT1
        CLR CROW
        CLR CCOL
        JSR SETCUR
        LDA #1
        STA VCURON
SCLX    JSR VUNMAP
        PULS D,X,PC

SETCUR  PSHS A
        LDA CCOL
        STA VCURX
        LDA CROW
        STA VCURY
        PULS A,PC

; SCRCH: znak z A takze na ekran tekstowy (gdy SCREEN 1). Zachowuje rejestry.
SCRCH   PSHS CC,D,X
        LDB SCRMODE
        CMPB #1
        BNE SCX9
        JSR VMAP
        CMPA #13
        BEQ SCCR
        CMPA #10
        BEQ SCLF
        CMPA #8
        BEQ SCBS
        CMPA #' '
        BLO SCXU
        CMPA #$7F
        BEQ SCXU
        PSHS A
        LDA CROW
        LDB #40
        MUL
        ADDB CCOL
        ADCA #0
        ADDD #VWIN
        TFR D,X
        PULS A
        STA ,X
        LDB TATTR
        STB $400,X
        INC CCOL
        LDB CCOL
        CMPB #40
        BLO SCXU
        CLR CCOL
        JSR SCROLLN
        BRA SCXU
SCCR    CLR CCOL
        BRA SCXU
SCLF    JSR SCROLLN
        BRA SCXU
SCBS    TST CCOL
        BEQ SCXU
        DEC CCOL
SCXU    JSR SETCUR
        JSR VUNMAP
SCX9    PULS CC,D,X,PC

; SCROLLN: nastepny wiersz; na dole przewija ekran o wiersz
SCROLLN INC CROW
        LDB CROW
        CMPB #25
        BLO SCN9
        DEC CROW
        LDX #VWIN
SCN1    LDA 40,X
        STA ,X
        LDA $428,X
        STA $400,X
        LEAX 1,X
        CMPX #VWIN+960
        BLO SCN1
        LDA #' '
        LDB TATTR
SCN2    STA ,X
        STB $400,X
        LEAX 1,X
        CMPX #VWIN+1000
        BLO SCN2
SCN9    RTS

; ECHO: echo znaku z klawiatury (terminal i ekran)
ECHO    JSR PUTC
        JMP SCRCH

; COLOR k [, tlo] - kolor rysowania i tekstu (0-15)
S_COLOR JSR EXPR
        ANDB #15
        STB PCOL
        PSHS B
        LDA TATTR
        ANDA #$F0
        ORA ,S+
        STA TATTR
        JSR SKIPSP
        CMPA #','
        BNE SCO9
        LEAY 1,Y
        JSR EXPR
        ANDB #15
        ASLB
        ASLB
        ASLB
        ASLB
        PSHS B
        LDA TATTR
        ANDA #$0F
        ORA ,S+
        STA TATTR
SCO9    JMP NEXTST

; BORDER k - kolor ramki
S_BORD  JSR EXPR
        STB VBORDER
        JMP NEXTST

; PALETTE i, k - kolor numer i (0-3) w trybie 2 = kolor k (0-15)
S_PAL   JSR EXPR
        CMPD #3
        LBHI ERRIDX
        PSHS B
        LDB #','
        JSR EXPECT
        JSR EXPR
        LDX #VPAL
        PULS A
        STB A,X
        JMP NEXTST

; LOCATE kolumna, wiersz - pozycja tekstu na ekranie (SCREEN 1)
S_LOC   JSR EXPR
        JSR CLAMP8
        CMPB #39
        BLS SLC1
        LDB #39
SLC1    STB CCOL
        LDB #','
        JSR EXPECT
        JSR EXPR
        JSR CLAMP8
        CMPB #24
        BLS SLC2
        LDB #24
SLC2    STB CROW
        JSR SETCUR
        JMP NEXTST

; VSYNC - czeka na poczatek nastepnej klatki obrazu (50 Hz)
S_VSYNC LDA VSTAT
SVS1    LDA VSTAT
        BPL SVS1
        JMP NEXTST

; GFXMODE: blad, jesli nie ma trybu graficznego
GFXMODE LDA SCRMODE
        CMPA #2
        LBLO ERRMODE
        RTS

; XYARG: x , y -> PX, PY
XYARG   JSR EXPR
        STD PX
        LDB #','
        JSR EXPECT
        JSR EXPR
        STD PY
        RTS

; OPTCOL: opcjonalnie ", kolor" -> PCOL
OPTCOL  JSR SKIPSP
        CMPA #','
        BNE OPC9
        LEAY 1,Y
        JSR EXPR
        STB PCOL
OPC9    RTS

; PLOT x, y [, kolor]
S_PLOT  JSR GFXMODE
        JSR XYARG
        JSR OPTCOL
        JSR VMAP
        JSR PSET
        JSR VUNMAP
        JMP NEXTST

; LINE x1, y1, x2, y2 [, kolor]
S_LINE  JSR GFXMODE
        JSR XYARG
        LDD PX
        STD LX
        LDD PY
        STD LY
        LDB #','
        JSR EXPECT
        JSR XYARG
        LDD PX
        STD LX2
        LDD PY
        STD LY2
        JSR OPTCOL
        JSR VMAP
        JSR DOLINE
        JSR VUNMAP
        JMP NEXTST

; DOLINE: odcinek LX,LY - LX2,LY2 (algorytm Bresenhama)
DOLINE  LDD #1
        STD LSX
        STD LSY
        LDD LX2
        SUBD LX
        BPL DL10
        JSR NEGD
        LDX #-1
        STX LSX
DL10    STD LDXV        ; |dx|
        LDD LY2
        SUBD LY
        BMI DL11
        JSR NEGD        ; dy >= 0: zapisz -dy
        BRA DL12
DL11    LDX #-1
        STX LSY
DL12    STD LDYV        ; -|dy|
        ADDD LDXV
        STD LERR
DLLOOP  LDD LX
        STD PX
        LDD LY
        STD PY
        JSR PSET
        LDD LX
        CMPD LX2
        BNE DL13
        LDD LY
        CMPD LY2
        BEQ DLEND
DL13    LDD LERR
        ASLB
        ROLA
        STD LE2         ; e2 = 2*err
        CMPD LDYV
        BLT DL14        ; e2 >= dy: krok w x
        LDD LERR
        ADDD LDYV
        STD LERR
        LDD LX
        ADDD LSX
        STD LX
DL14    LDD LE2
        CMPD LDXV
        BGT DLLOOP      ; e2 <= dx: krok w y
        LDD LERR
        ADDD LDXV
        STD LERR
        LDD LY
        ADDD LSY
        STD LY
        BRA DLLOOP
DLEND   RTS

; PSET: punkt PX,PY w kolorze PCOL (obraz wlaczony w okno 2).
;  Punkty poza ekranem sa pomijane.
PSET    LDD PY
        BMI PST9
        CMPD #200
        BHS PST9
        LDA SCRMODE
        CMPA #2
        BEQ PST2
        CMPA #3
        BEQ PST3
PST9    RTS
PST2    LDD PX          ; 320x200, 4 punkty w bajcie
        BMI PST9
        CMPD #320
        BHS PST9
        LSRA
        RORB
        LSRA
        RORB
        PSHS D
        LDA PY+1
        LDB #80
        MUL
        ADDD ,S++
        ADDD #VWIN
        TFR D,X
        LDB PX+1
        ANDB #3
        LDU #MASK2
        LDA B,U         ; maska punktu
        PSHS A
        LDB PCOL
        ANDB #3
        LDU #CBYTE2
        LDB B,U         ; kolor powtorzony w calym bajcie
        BRA PSTW
PST3    LDD PX          ; 160x200, 2 punkty w bajcie
        BMI PST9
        CMPD #160
        BHS PST9
        LSRA
        RORB
        PSHS D
        LDA PY+1
        LDB #80
        MUL
        ADDD ,S++
        ADDD #VWIN
        TFR D,X
        LDA #$F0
        LDB PX+1
        ANDB #1
        BEQ PST31
        LDA #$0F
PST31   PSHS A
        LDB PCOL
        ANDB #15
        LDA #$11
        MUL
; PSTW: X = bajt, ,S = maska, B = kolor w calym bajcie
PSTW    ANDB ,S
        LDA ,S+
        COMA
        ANDA ,X
        PSHS B
        ORA ,S+
        STA ,X
        RTS

MASK2   FCB $C0,$30,$0C,$03
CBYTE2  FCB $00,$55,$AA,$FF

; =====================================================================
;  Dzwiek (uklad zgodny z AY-3-8912, rejestry PSGSEL/PSGDAT)
; =====================================================================
; PSGW: rejestr A = wartosc B
PSGW    STA PSGSEL
        STB PSGDAT
        RTS

; SNDOFF: cisza - glosnosci 0, mikser wylaczony
SNDOFF  PSHS D
        LDA #8
        CLRB
        JSR PSGW
        INCA
        JSR PSGW
        INCA
        JSR PSGW
        LDA #7
        LDB #$3F
        JSR PSGW
        PULS D,PC

; PSG rejestr, wartosc
S_PSG   JSR EXPR
        CMPD #15
        LBHI ERRIDX
        PSHS B
        LDB #','
        JSR EXPECT
        JSR EXPR
        PULS A
        JSR PSGW
        JMP NEXTST

; =====================================================================
;  Siec
; =====================================================================
; STATION n [, siec$] - numer stacji (0 = siec wylaczona) i nazwa sieci
;  w pamieci ustawien Maszyny (pamietane po wylaczeniu)
S_STN   JSR EXPR
        CMPD #254
        BHI STNBAD
        LDA #NV_STN
        STA NVADR
        STB NVDAT       ; dalej NVADR wskazuje nazwe sieci
        JSR SKIPSP
        CMPA #','
        BNE STN9
        LEAY 1,Y
        JSR SEXPR
        LDB ,X+
        PSHS B          ; ile znakow nazwy zostalo
        LDB #16
STN1    CLRA
        TST ,S
        BEQ STN2
        DEC ,S
        LDA ,X+
        CMPA #'a'
        BLO STN2
        CMPA #'z'
        BHI STN2
        SUBA #$20
STN2    STA NVDAT
        DECB
        BNE STN1
        LEAS 1,S
STN9    JMP NEXTST
STNBAD  LDX #MSTN
        JMP ERROR

; STATIONS - numery stacji obecnych w sieci, wlasna z gwiazdka
S_STNS  LDX #DREC
        STX NDMA
        LDA #5
        STA NSTAT
        TST NRES
        BEQ STS0
        LDX #MNOFF
        JMP ERROR
STS0    CLR DIDX
STS1    LDB DIDX
        LSRB
        LSRB
        LSRB
        LDX #DREC
        LDA B,X
        LDB DIDX
        ANDB #7
STS2    BEQ STS3
        LSRA
        DECB
        BRA STS2
STS3    LSRA
        BCC STS4
        CLRA
        LDB DIDX
        JSR PRNUM
        LDB DIDX
        CMPB NMYST
        BNE STS35
        LDA #'*'
        JSR OUTCH
STS35   LDA #' '
        JSR OUTCH
STS4    INC DIDX
        BNE STS1
        JSR NEWLINE
        JMP NEXTST

; NETOPEN p / NETCLOSE p - otwiera / zamyka port do odbioru wiadomosci
S_NOPEN LDA #3
        BRA NOC
S_NCLOS LDA #4
NOC     PSHS A
        JSR EXPR
        STB NPORT
        PULS A
        STA NSTAT
        JMP NEXTST

; NETSEND s, p, t$ - wysyla tekst do portu p stacji s (255 = wszyscy) i czeka
;  na potwierdzenie. Wynik w NET(1): 0 doszlo, 1 brak odpowiedzi, 2 port
;  zamkniety, 3 nieznana stacja, 4 siec wylaczona, 5 zle argumenty.
S_NSEND JSR EXPR
        STB NDST
        LDB #','
        JSR EXPECT
        JSR EXPR
        STB NPORT
        LDB #','
        JSR EXPECT
        JSR SEXPR
        LDB ,X+
        STX NDMA
        CLR NLEN
        STB NLEN+1
        LDA #1
        STA NSTAT
NS1     LDA NSTAT       ; czekaj na potwierdzenie (najwyzej ok. 1 s)
        BMI NS1
        JMP NEXTST

; NET(n): 0 numer stacji, 1 wynik ostatniej operacji, 2 nadawca i 3 port
;  ostatniej wiadomosci z NET$, 4 liczba czekajacych wiadomosci
F_NET   CMPD #4
        LBHI ERRIDX
        LDX #NETREG
        LDB B,X
        LDX #$FF00
        LDB B,X
        CLRA
        RTS
NETREG  FCB NMYST-$FF00,NRES-$FF00,NRXSRC-$FF00,NRXPRT-$FF00,NINCNT-$FF00

; INKEY$ - wcisniety klawisz albo "" (nie czeka)
F_INKEY JSR CHKBRK
        BCC FIK1
        LDX #MBREAK
        JMP ERROR
FIK1    LDX STRSP
        JSR CHKSP8
        CLR ,X
        LEAU 1,X
        TST KCNT
        BEQ FIK2
        JSR GETCH
        STA 1,X
        INC ,X
        LEAU 1,U
FIK2    STU STRSP
        RTS

; NET$ - najstarsza wiadomosc z otwartych portow albo "" (nie czeka)
F_NETS  LDX #DBUF
        STX NDMA
        LDA #2
        STA NSTAT
        LDD NLEN
        CMPD #SMAX
        BLS FNS1
        LDB #SMAX
FNS1    LDX STRSP
        PSHS X,B
        CLRA
        ADDD #1
        ADDD STRSP
        CMPD #STREND
        LBHI ERRSTR
        PULS B
        STB ,X+
        LDU #DBUF
        TSTB
        BEQ FNS3
FNS2    LDA ,U+
        STA ,X+
        DECB
        BNE FNS2
FNS3    STX STRSP
        PULS X,PC

; SOUND kanal, okres, glosnosc
;  kanal 0-2 (A, B, C), okres 0-4095 (czestotliwosc = 125000/okres Hz,
;  0 = ton wylaczony), glosnosc 0-15 lub 16 = wedlug obwiedni (ENVELOPE)
S_SOUND JSR EXPR
        CMPD #2
        LBHI ERRIDX
        STB SNDCH
        LDB #','
        JSR EXPECT
        JSR EXPR
        STD SNDPER
        LDB #','
        JSR EXPECT
        JSR EXPR
        CMPD #16
        LBHI ERRIDX
        LDA SNDCH       ; glosnosc
        ADDA #8
        JSR PSGW
        LDA SNDCH       ; okres tonu
        ASLA
        LDB SNDPER+1
        JSR PSGW
        INCA
        LDB SNDPER
        ANDB #15
        JSR PSGW
        LDX #CHBIT      ; mikser: ton kanalu wlaczony lub wylaczony
        LDA SNDCH
        LDA A,X
        STA SNDMSK
        LDA #7
        STA PSGSEL
        LDB PSGDAT
        ORB SNDMSK
        LDX SNDPER
        BEQ SND1
        COM SNDMSK
        ANDB SNDMSK
SND1    LDA #7
        JSR PSGW
        JMP NEXTST

CHBIT   FCB 1,2,4

; ENVELOPE ksztalt, okres - obwiednia glosnosci (ksztalt 0-15, okres 0-65535)
;  dla kanalow z glosnoscia 16; czas jednego przebiegu = okres*256/2000000 s
S_ENV   JSR EXPR
        CMPD #15
        LBHI ERRIDX
        STB SNDCH
        LDB #','
        JSR EXPECT
        JSR EXPR
        PSHS A
        LDA #11
        JSR PSGW
        PULS B
        LDA #12
        JSR PSGW
        LDA #13         ; zapis ksztaltu uruchamia obwiednie
        LDB SNDCH
        JSR PSGW
        JMP NEXTST

; =====================================================================
;  Wyjscie
; =====================================================================
OUTCH   TST TOSTR
        BNE OCSTR
        JSR PUTC
        JSR SCRCH       ; kopia na ekranie tekstowym
        CMPA #13
        BNE OC1
        CLR COL
        RTS
OC1     CMPA #10
        BEQ OC2
        INC COL
OC2     RTS
OCSTR   PSHS X          ; STR$: znaki trafiaja do tekstu
        LDX STRPOS
        STA ,X+
        STX STRPOS
        PULS X,PC

NEWLINE LDA #13
        JSR OUTCH
        LDA #10
        BRA OUTCH

PUTSX   LDA ,X+
        BEQ PX1
        JSR OUTCH
        BRA PUTSX
PX1     RTS

TABZ    LDA #' '
        JSR OUTCH
        LDA COL
        ANDA #7
        BNE TABZ
        RTS

; PRNUM: D ze znakiem dziesietnie
PRNUM   TSTA
        BPL PRUNS
        PSHS D
        LDA #'-'
        JSR OUTCH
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
        JSR OUTCH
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
        LDX #NARR       ; opisy tablic (NARR i SARR leza obok siebie)
        LDB #208
CV2     CLR ,X+
        DECB
        BNE CV2
        LDX #SVARS      ; teksty puste
        LDB #26
CV3     CLR ,X
        LEAX SSIZE,X
        DECB
        BNE CV3
        LDX PROGEND     ; sterta tablic zaczyna sie za programem
        STX HEAPP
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
ERRDISK LDB DERR        ; dokladny powod z kontrolera
        JMP DKERRB
ERRNOPR LDX #MNOPR
        BRA ERROR
ERRBIG  LDX #MBIG
        BRA ERROR
ERRSLOT LDX #MSLOT
        BRA ERROR
ERRTYPE LDX #MTYPE
        BRA ERROR
ERRIDX  LDX #MIDX
        BRA ERROR
ERRREDM LDX #MREDIM
        BRA ERROR
ERRSTR  LDX #MSTR
        BRA ERROR
ERRDRV  LDX #MDRV
        BRA ERROR
ERRMODE LDX #MMODE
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
        FCC "FILES"
        FCB 0
        FDB S_FILES
        FCC "KILL"
        FCB 0
        FDB S_KILL
        FCC "LOAD"
        FCB 0
        FDB S_LOAD
        FCC "BYE"
        FCB 0
        FDB S_BYE
        FCC "DIM"
        FCB 0
        FDB S_DIM
        FCC "DRIVES"    ; przed DRIVE (wspolny poczatek)
        FCB 0
        FDB S_DRVS
        FCC "DRIVE"
        FCB 0
        FDB S_DRIVE
        FCC "DISKS"
        FCB 0
        FDB S_DISKS
        FCC "MKDISK"
        FCB 0
        FDB S_MKDSK
        FCC "RMDISK"
        FCB 0
        FDB S_RMDSK
        FCC "MOUNT"
        FCB 0
        FDB S_MOUNT
        FCC "UNMOUNT"
        FCB 0
        FDB S_UMNT
        FCC "LABEL"
        FCB 0
        FDB S_LABEL
        FCC "SCREEN"
        FCB 0
        FDB S_SCRN
        FCC "COLOR"
        FCB 0
        FDB S_COLOR
        FCC "BORDER"
        FCB 0
        FDB S_BORD
        FCC "PALETTE"
        FCB 0
        FDB S_PAL
        FCC "LOCATE"
        FCB 0
        FDB S_LOC
        FCC "PLOT"
        FCB 0
        FDB S_PLOT
        FCC "LINE"
        FCB 0
        FDB S_LINE
        FCC "VSYNC"
        FCB 0
        FDB S_VSYNC
        FCC "SOUND"
        FCB 0
        FDB S_SOUND
        FCC "ENVELOPE"
        FCB 0
        FDB S_ENV
        FCC "PSG"
        FCB 0
        FDB S_PSG
        FCC "STATIONS"  ; przed STATION (wspolny poczatek)
        FCB 0
        FDB S_STNS
        FCC "STATION"
        FCB 0
        FDB S_STN
        FCC "NETOPEN"
        FCB 0
        FDB S_NOPEN
        FCC "NETCLOSE"
        FCB 0
        FDB S_NCLOS
        FCC "NETSEND"
        FCB 0
        FDB S_NSEND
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
        FCC "FRE"
        FCB 0
        FDB F_FRE
        FCC "NET"
        FCB 0
        FDB F_NET
        FCB 0

SNFTAB  FCC "LEN"       ; funkcje liczbowe z argumentem tekstowym
        FCB 0
        FDB F_LEN
        FCC "ASC"
        FCB 0
        FDB F_ASC
        FCC "VAL"
        FCB 0
        FDB F_VAL
        FCB 0

SFUNTAB FCC "CHR$"      ; funkcje tekstowe
        FCB 0
        FDB F_CHR
        FCC "STR$"
        FCB 0
        FDB F_STR
        FCC "LEFT$"
        FCB 0
        FDB F_LEFT
        FCC "RIGHT$"
        FCB 0
        FDB F_RIGHT
        FCC "MID$"
        FCB 0
        FDB F_MID
        FCC "INKEY$"
        FCB 0
        FDB F_INKEY
        FCC "NET$"
        FCB 0
        FDB F_NETS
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
        FCC "MASZYNA BASIC v0.2"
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
MSLOTF  FCC "?SLOT POZA DYSKIEM"
        FCB 0
MLNUM   FCC "?NUMER LINII 1-32767"
        FCB 0
MNOFF   FCC "?SIEC WYLACZONA"
        FCB 0
MSTN    FCC "?STACJA 0-254"
        FCB 0
MTYPE   FCC "?ZLY TYP"
        FCB 0
MIDX    FCC "?ZLY INDEKS"
        FCB 0
MREDIM  FCC "?TABLICA JUZ ISTNIEJE"
        FCB 0
MSTR    FCC "?ZA DLUGI TEKST"
        FCB 0
MDRV    FCC "?NAPED 0-3"
        FCB 0
MMODE   FCC "?ZLY TRYB EKRANU"
        FCB 0
MDNF    FCC "?NIE MA TAKIEGO DYSKU"
        FCB 0
MDEX    FCC "?DYSK JUZ ISTNIEJE"
        FCB 0
MDBUSY  FCC "?DYSK JEST PODLACZONY"
        FCB 0
MDINV   FCC "?ZLA NAZWA LUB ROZMIAR"
        FCB 0
MDUNS   FCC "?BRAK BIBLIOTEKI DYSKOW"
        FCB 0
MDEMPTY FCC "?NAPED PUSTY"
        FCB 0
DKMSGS  FDB MDNF,MDEX,MDBUSY,MDINV,MDISK,MDUNS,MDEMPTY
MKB     FCC " KB"
        FCB 0
MPUSTY  FCC "(pusty)"
        FCB 0
MFNAM   FCC "?ZLA NAZWA PLIKU"
        FCB 0
MNOF    FCC "?BRAK PLIKU"
        FCB 0
MDFUL   FCC "?DYSK PELNY"
        FCB 0
MNOPSM  FCC "?TYLKO POD PS/M"
        FCB 0
MALL    FCB 3
        FCC "*.*"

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
CURDRV  RMB 1           ; naped dla SAVE/LOAD
SCRMODE RMB 1           ; tryb obrazu (kopia VMODE)
SNDCH   RMB 1           ; SOUND/ENVELOPE: kanal lub ksztalt
SNDPER  RMB 2           ; SOUND: okres
SNDMSK  RMB 1
VSAVE   RMB 1           ; mapowanie okna 2 sprzed VMAP
CROW    RMB 1           ; kursor tekstu na ekranie
CCOL    RMB 1
TATTR   RMB 1           ; atrybut tekstu: tlo*16 + kolor
PCOL    RMB 1           ; kolor rysowania
PX      RMB 2
PY      RMB 2
LX      RMB 2           ; LINE: biezacy punkt, koniec, kroki, blad
LY      RMB 2
LX2     RMB 2
LY2     RMB 2
LDXV    RMB 2
LDYV    RMB 2
LSX     RMB 2
LSY     RMB 2
LERR    RMB 2
LE2     RMB 2
DIDX    RMB 2
HEAPP   RMB 2           ; pierwszy wolny bajt sterty tablic
STRSP   RMB 2           ; szczyt stosu tekstow tymczasowych
STRPOS  RMB 2           ; STR$: miejsce zapisu znaku
TOSTR   RMB 1           ; <>0: OUTCH pisze do tekstu
ESIZE   RMB 1           ; rozmiar elementu tablicy (2 lub SSIZE)
SOFF    RMB 1
SCNT    RMB 1
NARR    RMB 4*26        ; tablice liczbowe: adres, liczba elementow
SARR    RMB 4*26        ; tablice tekstowe
SVARS   RMB SSIZE*26    ; zmienne A$-Z$
DREC    RMB 64          ; rekord opisu dysku (DMA)
PSMFLG  RMB 1           ; 1 = BASIC dziala pod PS/M
FNLEN   RMB 1
FNWILD  RMB 1
BFCB    RMB 36          ; FCB pliku (PS/M)
STRSTK  RMB STKSIZE
STREND  EQU *
        RMB 2           ; zapas na znak konca (VAL)
HCNT    RMB 1           ; liczba polecen w historii
HPOS    RMB 1           ; ktore polecenie podpowie strzalka w gore
HISTON  RMB 1           ; <>0: GETLN obsluguje historie
HIST    RMB HMAX*HLEN   ; historia polecen, najnowsze pierwsze
LINEBUF RMB 80
INBUF   RMB SMAX+2
DBUF    RMB 512         ; bufor sektora (SAVE/LOAD)
PROGST  EQU *           ; tu zaczyna sie program BASIC
        END COLD
