; =====================================================================
;  ARKUSZ 6809 - arkusz kalkulacyjny dla Maszyny
; =====================================================================
;  Siatka A-Z x 1-64, liczby z dwoma miejscami po przecinku (wewnetrznie
;  32-bitowe liczby calkowite x100), teksty i formuly z automatycznym
;  przeliczaniem.
;
;  Wpisywanie:  liczba        12  -3,5  1000.25
;               tekst         Czynsz   (cudzyslow na poczatku wymusza tekst: "123)
;               formula       =A1+B2*2   =SUMA(A1:A9)   =$A$1*B3
;  Funkcje:     SUMA MIN MAX SREDNIA ILE  (argument: komorka lub zakres A1:C9)
;  Klawisze:    strzalki - kursor, Enter - popraw komorke, / - polecenia,
;               podczas wpisywania: Enter, strzalka (zatwierdza i przechodzi),
;               Esc (anuluje), Backspace
;  Polecenia:   /Z zapisz  /W wczytaj  /K kopiuj  /U usun  /S szerokosc
;               /I idz do  /N nowy  /X koniec
;
;  Start: maszyna disk create arkusz --boot sw/arkusz.asm
;         maszyna run --disk arkusz --video     ->  w monitorze: B
;
;  Pamiec: program od $1000; komorki w oknie 1 ($4000-$7FFF):
;          rekordy $4000-$72FF (408 x 32 B), indeks $7300-$7FFF (26 x 64 x 2 B);
;          obraz (tryb tekstowy) w oknie 2 ($8000).
;  Dysk:   slot n (0-9) = sektory 800+40*n .. 832+40*n (naglowek + 32 sektory).
; =====================================================================
        INCLUDE "rom.inc"

SLOT2   EQU MMU+2
SCR     EQU $8000       ; tryb tekstowy: znaki
ATR     EQU $400        ;  i atrybuty (przesuniecie)
NCOLS   EQU 26
NROWS   EQU 64
POOL    EQU $4000
IDX     EQU $7300
IDXEND  EQU IDX+NCOLS*NROWS*2
RECSZ   EQU 32
TXTMAX  EQU 24          ; dlugosc tekstu / formuly w komorce
; rekord komorki
R_TYPE  EQU 0           ; 1 liczba, 2 tekst, 3 formula
R_VAL   EQU 1           ; wartosc (4 B, ze znakiem, x100)
R_ERR   EQU 5           ; formula: <>0 = blad
R_LEN   EQU 6
R_TXT   EQU 7           ; tekst zakonczony zerem (maks. TXTMAX)
T_NUM   EQU 1
T_TXT   EQU 2
T_FRM   EQU 3
; ekran
GRIDY   EQU 3
GRIDH   EQU 21
HELPY   EQU 24
A_NORM  EQU $1F         ; bialy na granatowym
A_STAT  EQU $1E         ; zolty na granatowym
A_HEAD  EQU $70         ; czarny na szarym
A_CUR   EQU $E0         ; czarny na zoltym
A_ERR   EQU $1C
; klawisze specjalne (GETKEY)
K_ESC   EQU 27
K_UP    EQU $81
K_DN    EQU $82
K_RT    EQU $83
K_LT    EQU $84
K_DEL   EQU $85
; dysk
SLOTLB0 EQU 800
SLOTLEN EQU 40

        ORG $1000

; =====================================================================
;  Start, petla glowna
; =====================================================================
START   LDA SLOT2
        STA OLDSLOT
        LDA VPAGE
        STA SLOT2       ; obraz na stale w oknie $8000
        LDA #1
        STA VMODE       ; tryb tekstowy
        STA VBORDER
        CLR VCURON
        JSR SHEETNEW

MLOOP   JSR DRAWALL
        JSR GETKEY
        CLR MSGP        ; komunikat znika po nacisnieciu klawisza
        CMPA #K_UP
        BLO ML1
        CMPA #K_LT
        BHI ML0
        JSR MOVE
        BRA MLOOP
ML0     CMPA #K_DEL
        BNE MLOOP
        JSR DELCUR
        JSR RECALC
        BRA MLOOP
ML1     CMPA #'/'
        LBEQ MENU
        CMPA #13
        BNE ML2
        JSR EDEXIST     ; Enter: popraw zawartosc
        BRA MLOOP
ML2     CMPA #' '
        BLO MLOOP
        JSR EDNEW       ; znak: zacznij wpisywanie
        BRA MLOOP

; MOVE: A = K_UP/K_DN/K_RT/K_LT
MOVE    CMPA #K_UP
        BNE MV1
        TST CURR
        BEQ MV9
        DEC CURR
        RTS
MV1     CMPA #K_DN
        BNE MV2
        LDA CURR
        CMPA #NROWS-1
        BHS MV9
        INC CURR
        RTS
MV2     CMPA #K_RT
        BNE MV3
        LDA CURC
        CMPA #NCOLS-1
        BHS MV9
        INC CURC
        RTS
MV3     CMPA #K_LT
        BNE MV9
        TST CURC
        BEQ MV9
        DEC CURC
MV9     RTS

; =====================================================================
;  Klawiatura: GETKEY -> A (znak lub K_xx)
;  Samotny Esc rozpoznajemy po tym, ze przez kilka klatek nic za nim nie przyszlo.
; =====================================================================
GETKEY  JSR GETC
        CMPA #27
        BEQ GK1
        RTS
GK1     LDB #4
        STB GKW
GK2     JSR CHKC
        BCS GK3
        LDA VSTAT
        BPL GK2
        DEC GKW
        BNE GK2
        LDA #K_ESC
        RTS
GK3     CMPA #'['
        BEQ GK4
        CMPA #'O'
        BEQ GK4
        LDA #K_ESC
        RTS
GK4     CLR GKP
GK4A    JSR GETC
        CMPA #'0'
        BLO GK5
        CMPA #';'
        BHI GK5
        STA GKP
        BRA GK4A
GK5     LDB #K_UP
        CMPA #'A'
        BEQ GK6
        INCB
        CMPA #'B'
        BEQ GK6
        INCB
        CMPA #'C'
        BEQ GK6
        INCB
        CMPA #'D'
        BEQ GK6
        LDB #K_DEL
        CMPA #'~'
        BNE GK7
        LDA GKP
        CMPA #'3'
        BEQ GK6
GK7     CLRB            ; nieznany klawisz
GK6     TFR B,A
        RTS

; =====================================================================
;  Wpisywanie do komorki (wiersz 1 ekranu)
; =====================================================================
EDNEW   STA EDBUF       ; pierwszy znak juz jest
        LDA #1
        STA EDLEN
        BRA EDLOOP
EDEXIST JSR CELLTEXT    ; obecna zawartosc do EDBUF
EDLOOP  JSR SHOWED
        JSR GETKEY
        CMPA #13
        BEQ EDOK
        CMPA #K_ESC
        BEQ EDX
        CMPA #8
        BEQ EDBS
        CMPA #127
        BEQ EDBS
        CMPA #K_UP
        BLO ED1
        CMPA #K_LT
        BHI EDLOOP
        PSHS A          ; strzalka: zatwierdz i przejdz
        JSR COMMIT
        PULS A
        JMP MOVE
ED1     CMPA #' '
        BLO EDLOOP
        LDB EDLEN
        CMPB #TXTMAX
        BHS EDLOOP
        LDX #EDBUF
        ABX
        STA ,X
        INC EDLEN
        BRA EDLOOP
EDBS    TST EDLEN
        BEQ EDLOOP
        DEC EDLEN
        BRA EDLOOP
EDOK    JSR COMMIT
        LDA #K_DN
        JMP MOVE
EDX     RTS

; SHOWED: wiersz 1 = "> " + EDBUF + kursor
SHOWED  LDB #1
        LDA #A_NORM
        JSR CLRROW
        LDA #0
        LDB #1
        JSR SCRADR
        LDA #A_STAT
        STA TAT
        LDA #'>'
        JSR PUTCH
        LDA #' '
        JSR PUTCH
        LDA #A_NORM
        STA TAT
        LDX #EDBUF
        LDB EDLEN
        BEQ SE2
SE1     LDA ,X+
        JSR PUTCH
        DECB
        BNE SE1
SE2     LDA #A_CUR      ; kursor
        STA TAT
        LDA #' '
        JMP PUTCH

; COMMIT: EDBUF -> komorka pod kursorem
COMMIT  LDX #EDBUF
        LDB EDLEN
        BEQ CM9         ; pusto: bez zmian
        ABX
        CLR ,X
        LDA EDBUF
        CMPA #'='
        BEQ CMFRM
        CMPA #'"'
        BEQ CMQ
        LDY #EDBUF      ; liczba?
        JSR PARSENUM
        BCS CMTXT
        JSR SKIPSP
        TSTA
        BNE CMTXT
        JSR GETCUR      ; X = rekord
        BCS CM9
        LDA #T_NUM
        STA R_TYPE,X
        LDD ACC
        STD R_VAL,X
        LDD ACC+2
        STD R_VAL+2,X
        CLR R_ERR,X
        CLR R_LEN,X
        CLR R_TXT,X
        JMP RECALC
CMFRM   JSR UPCASE
        LDB #T_FRM
        LDU #EDBUF
        BRA CMSTORE
CMQ     LDU #EDBUF+1    ; "tekst: bez cudzyslowu
        LDB #T_TXT
        BRA CMSTORE
CMTXT   LDU #EDBUF
        LDB #T_TXT
; CMSTORE: typ B, tekst U (zakonczony 0) -> komorka pod kursorem
CMSTORE PSHS B,U
        JSR GETCUR
        PULS B,U
        BCS CM9
        STB R_TYPE,X
        CLR R_ERR,X
        LDD #0
        STD R_VAL,X
        STD R_VAL+2,X
        JSR SETTXT
        JMP RECALC
CM9     RTS

; SETTXT: tekst spod U do rekordu X (maks. TXTMAX)
SETTXT  PSHS X
        LEAX R_TXT,X
        CLRB
ST1     LDA ,U+
        BEQ ST2
        CMPB #TXTMAX
        BHS ST2
        STA ,X+
        INCB
        BRA ST1
ST2     CLR ,X
        PULS X
        STB R_LEN,X
        RTS

; UPCASE: wielkie litery w EDBUF
UPCASE  LDX #EDBUF
UC1     LDA ,X
        BEQ UC3
        CMPA #'a'
        BLO UC2
        CMPA #'z'
        BHI UC2
        SUBA #$20
        STA ,X
UC2     LEAX 1,X
        BRA UC1
UC3     RTS

; CELLTEXT: zawartosc komorki pod kursorem jako tekst do edycji (EDBUF, EDLEN)
CELLTEXT CLR EDLEN
        LDA CURC
        LDB CURR
        JSR CELLPTR
        LDX ,X
        BEQ CT9
        LDA R_TYPE,X
        CMPA #T_NUM
        BEQ CTNUM
        LEAU R_TXT,X    ; tekst lub formula
        LDX #EDBUF
CT1     LDA ,U+
        BEQ CT9
        STA ,X+
        INC EDLEN
        BRA CT1
CTNUM   LEAX R_VAL,X
        JSR FMTVAL      ; NUMBUF
        LDU #NUMBUF
        LDX #EDBUF
        BRA CT1
CT9     RTS

; =====================================================================
;  Komorki: indeks i rekordy
; =====================================================================
; CELLPTR: A = kolumna, B = wiersz -> X = adres wpisu w indeksie
CELLPTR PSHS A
        LDA #NCOLS
        MUL
        ADDB ,S+
        ADCA #0
        ASLB
        ROLA
        ADDD #IDX
        TFR D,X
        RTS

; GETCUR / GETREC: rekord komorki (istniejacy albo nowy). X = rekord, C=1 brak miejsca
GETCUR  LDA CURC
        LDB CURR
GETREC  JSR CELLPTR
        LDU ,X
        BNE GR1
        LDU FREEP
        BEQ GRFULL
        PSHS X
        LDD R_VAL,U     ; nastepny wolny
        STD FREEP
        PULS X
        STU ,X
        LDD NFREE
        SUBD #1
        STD NFREE
GR1     TFR U,X
        ANDCC #$FE
        RTS
GRFULL  LDX #MFULL
        STX MSGP
        ORCC #1
        RTS

; DELCUR / DELCELL: usun komorke (A = kolumna, B = wiersz)
DELCUR  LDA CURC
        LDB CURR
DELCELL JSR CELLPTR
        LDU ,X
        BEQ DC9
        CLR ,X
        CLR 1,X
        CLR R_TYPE,U
        LDD FREEP
        STD R_VAL,U
        STU FREEP
        LDD NFREE
        ADDD #1
        STD NFREE
DC9     RTS

; SHEETNEW: pusty arkusz
SHEETNEW LDX #IDX
SN1     CLR ,X+
        CMPX #IDXEND
        BLO SN1
        LDX #POOL       ; lista wolnych rekordow
        STX FREEP
        LDD #0
        STD NFREE
SN2     CLR R_TYPE,X
        LEAU RECSZ,X
        CMPU #IDX
        BLO SN3
        LDU #0
SN3     STU R_VAL,X
        LDD NFREE
        ADDD #1
        STD NFREE
        LEAX RECSZ,X
        CMPX #IDX
        BLO SN2
        LDX #COLW
        LDA #9
SN4     STA ,X+
        CMPX #COLW+NCOLS
        BLO SN4
        CLR CURC
        CLR CURR
        CLR LEFTC
        CLR TOPR
        LDD #0
        STD MSGP
        RTS

; =====================================================================
;  Przeliczanie: wszystkie formuly, az wartosci przestana sie zmieniac
;  (maks. 8 przebiegow - odwolania "w przod" tez sie ustalaja)
; =====================================================================
RECALC  LDA #8
        STA PASSES
RC1     CLR CHANGED
        LDX #IDX
RC2     LDU ,X
        BEQ RC4
        LDA R_TYPE,U
        CMPA #T_FRM
        BNE RC4
        PSHS X,U
        LEAY R_TXT+1,U  ; za "="
        JSR EVAL
        PULS X,U
        BCS RCERR
        TST R_ERR,U
        BNE RC3
        LDD ACC
        CMPD R_VAL,U
        BNE RC3
        LDD ACC+2
        CMPD R_VAL+2,U
        BEQ RC4
RC3     LDD ACC
        STD R_VAL,U
        LDD ACC+2
        STD R_VAL+2,U
        CLR R_ERR,U
        INC CHANGED
        BRA RC4
RCERR   TST R_ERR,U
        BNE RC4
        LDA #1
        STA R_ERR,U
        INC CHANGED
RC4     LEAX 2,X
        CMPX #IDXEND
        BLO RC2
        TST CHANGED
        BEQ RC9
        DEC PASSES
        BNE RC1
RC9     RTS

; =====================================================================
;  Formuly: EVAL (Y = tekst za "=") -> ACC, C=1 przy bledzie
;    wyrazenie := skladnik { (+|-) skladnik }
;    skladnik  := czynnik { (*|/) czynnik }
;    czynnik   := liczba | -czynnik | (wyrazenie) | odwolanie | FUNKCJA(zakres)
; =====================================================================
EVAL    STS EVALSP
        JSR EXPR
        JSR SKIPSP
        TSTA
        BNE EVERR
        ANDCC #$FE
        RTS
EVERR   LDS EVALSP      ; blad: powrot z EVAL z C=1
        ORCC #1
        RTS

EXPR    BSR TERM
EX1     JSR SKIPSP
        CMPA #'+'
        BEQ EXADD
        CMPA #'-'
        BEQ EXSUB
        RTS
EXADD   LEAY 1,Y
        JSR PUSHACC
        BSR TERM
        JSR POPOPB
        LDX #ACC
        LDU #OPB
        JSR ADD32
        BRA EX1
EXSUB   LEAY 1,Y
        JSR PUSHACC
        BSR TERM
        JSR POPOPB
        LDX #OPB        ; ACC = OPB - ACC
        LDU #ACC
        JSR SUB32
        JSR OPB2ACC
        BRA EX1

TERM    BSR FACTOR
TE1     JSR SKIPSP
        CMPA #'*'
        BEQ TEMUL
        CMPA #'/'
        BEQ TEDIV
        RTS
TEMUL   LEAY 1,Y
        JSR PUSHACC
        BSR FACTOR
        JSR POPOPB
        JSR MULFX
        BRA TE1
TEDIV   LEAY 1,Y
        JSR PUSHACC
        BSR FACTOR
        JSR POPOPB
        JSR DIVFX
        BRA TE1

FACTOR  JSR SKIPSP
        CMPA #'-'
        BNE FA1
        LEAY 1,Y
        BSR FACTOR
        JMP NEGACC
FA1     CMPA #'+'
        BNE FA2
        LEAY 1,Y
        BRA FACTOR
FA2     CMPA #'('
        BNE FA3
        LEAY 1,Y
        JSR EXPR
        LDA #')'
        JMP EXPECT
FA3     CMPA #'.'
        BEQ FANUM
        CMPA #'0'
        BLO FA4
        CMPA #'9'
        BHI FA4
FANUM   JSR PARSENUM
        LBCS EVERR
        RTS
FA4     CMPA #'$'
        BEQ FAREF
        CMPA #'A'
        LBLO EVERR
        CMPA #'Z'
        LBHI EVERR
        LDB 1,Y         ; dwie litery = funkcja
        CMPB #'A'
        BLO FAREF
        CMPB #'Z'
        BLS FAFUN
FAREF   JSR PARSEREF
        LBCS EVERR
        JMP REFVAL

; EXPECT: znak A pod Y (po spacjach), inaczej blad
EXPECT  PSHS A
        JSR SKIPSP
        CMPA ,S+
        LBNE EVERR
        LEAY 1,Y
        RTS

; ---- funkcje na zakresach ----
FAFUN   LDX #FUNTAB
FF1     TST ,X          ; szukaj nazwy
        LBEQ EVERR
        PSHS X,Y
FF2     LDA ,X+
        BEQ FF3         ; cala nazwa pasuje
        CMPA ,Y+
        BEQ FF2
        PULS X,Y        ; nie pasuje: nastepna
FF2A    LDA ,X+
        BNE FF2A
        LEAX 1,X
        BRA FF1
FF3     LDB ,X          ; numer funkcji
        STB FUNC
        LEAS 4,S        ; porzuc zapisane X, Y (Y zostaje za nazwa)
        LDA #'('
        BSR EXPECT
        JSR SKIPSP
        JSR PARSEREF
        LBCS EVERR
        STA RC1C
        STB RC1R
        STA RC2C
        STB RC2R
        JSR SKIPSP
        CMPA #':'
        BNE FF4
        LEAY 1,Y
        JSR PARSEREF
        LBCS EVERR
        STA RC2C
        STB RC2R
FF4     LDA #')'
        BSR EXPECT
        JSR NORMRNG
        ; przejdz po zakresie: SUMA, ILE, MIN, MAX
        LDD #0
        STD SUM
        STD SUM+2
        STD CNT
        LDA RC1R
        STA LR
FF5     LDA RC1C
        STA LC
FF6     LDA LC
        LDB LR
        JSR CELLPTR
        LDX ,X
        BEQ FF9
        LDA R_TYPE,X
        CMPA #T_TXT
        BEQ FF9
        CMPA #T_FRM
        BNE FF7
        TST R_ERR,X
        LBNE EVERR
FF7     LEAX R_VAL,X    ; liczba
        PSHS X
        LDU ,S
        LDX #SUM
        JSR ADD32
        PULS U
        LDD CNT
        BNE FF8
        LDD ,U          ; pierwsza: MIN = MAX = wartosc
        STD VMIN
        STD VMAX
        LDD 2,U
        STD VMIN+2
        STD VMAX+2
        BRA FF8B
FF8     LDX #VMIN       ; mniejsza od MIN?
        JSR SCMP32      ; B = -1, 0, 1 (U wzgledem X)
        TSTB
        BPL FF8A
        LDD ,U
        STD VMIN
        LDD 2,U
        STD VMIN+2
FF8A    LDX #VMAX
        JSR SCMP32
        TSTB
        BLE FF8B
        LDD ,U
        STD VMAX
        LDD 2,U
        STD VMAX+2
FF8B    LDD CNT
        ADDD #1
        STD CNT
FF9     LDA LC
        CMPA RC2C
        BHS FF10
        INC LC
        BRA FF6
FF10    LDA LR
        CMPA RC2R
        BHS FF11
        INC LR
        LBRA FF5
FF11    LDB FUNC        ; wynik funkcji
        CMPB #1
        BEQ FSUM
        CMPB #2
        BEQ FMIN
        CMPB #3
        BEQ FMAX
        CMPB #4
        BEQ FAVG
        ; 5: ILE = liczba komorek z wartoscia
        BSR CNT2ACC
        RTS
FSUM    LDX #SUM
        BRA FCOPY
FMIN    LDX #VMIN
        BRA FMM
FMAX    LDX #VMAX
FMM     LDD CNT
        BNE FCOPY
        LDX #ZERO4
FCOPY   LDD ,X
        STD ACC
        LDD 2,X
        STD ACC+2
        RTS
FAVG    LDD CNT
        LBEQ EVERR      ; srednia z niczego
        LDD SUM         ; OPB = suma, ACC = liczba*100
        STD OPB
        LDD SUM+2
        STD OPB+2
        BSR CNT2ACC
        JMP DIVFX

; CNT2ACC: ACC = CNT * 100 (CNT jako liczba z dwoma miejscami)
CNT2ACC LDD #0
        STD ACC
        LDD CNT
        STD ACC+2
        JSR MUL10
        JMP MUL10

; NORMRNG: zakres RC1..RC2 uporzadkowany (lewy gorny, prawy dolny)
NORMRNG LDA RC1C
        CMPA RC2C
        BLS NR1
        LDB RC2C
        STB RC1C
        STA RC2C
NR1     LDA RC1R
        CMPA RC2R
        BLS NR2
        LDB RC2R
        STB RC1R
        STA RC2R
NR2     RTS

; FUNTAB: nazwa, 0, numer
FUNTAB  FCC "SUMA"
        FCB 0,1
        FCC "MIN"
        FCB 0,2
        FCC "MAX"
        FCB 0,3
        FCC "SREDNIA"
        FCB 0,4
        FCC "ILE"
        FCB 0,5
        FCB 0

; REFVAL: wartosc komorki A = kolumna, B = wiersz -> ACC (pusta i tekst = 0)
REFVAL  JSR CELLPTR
        LDX ,X
        BEQ RV0
        LDA R_TYPE,X
        CMPA #T_TXT
        BEQ RV0
        CMPA #T_FRM
        BNE RV1
        TST R_ERR,X
        LBNE EVERR
RV1     LDD R_VAL,X
        STD ACC
        LDD R_VAL+2,X
        STD ACC+2
        RTS
RV0     LDD #0
        STD ACC
        STD ACC+2
        RTS

; PARSEREF: odwolanie pod Y: [$]litera[$]cyfry -> A = kolumna, B = wiersz (od 0),
;  RABS: b0 = kolumna bezwzgledna, b1 = wiersz bezwzgledny. C=1 gdy to nie odwolanie.
PARSEREF CLR RABS
        LDA ,Y
        CMPA #'$'
        BNE PR1
        LEAY 1,Y
        INC RABS
        LDA ,Y
PR1     CMPA #'A'
        BLO PRNO
        CMPA #'Z'
        BHI PRNO
        SUBA #'A'
        STA RCOL
        LEAY 1,Y
        LDA ,Y
        CMPA #'$'
        BNE PR2
        LEAY 1,Y
        LDA RABS
        ORA #2
        STA RABS
PR2     CLRB
        CLR RDIG
PR3     LDA ,Y
        CMPA #'0'
        BLO PR4
        CMPA #'9'
        BHI PR4
        SUBA #'0'
        PSHS A
        LDA #10
        MUL
        ADDB ,S+
        LEAY 1,Y
        INC RDIG
        LDA RDIG
        CMPA #2
        BHI PRNO
        BRA PR3
PR4     TST RDIG
        BEQ PRNO
        TSTB
        BEQ PRNO
        CMPB #NROWS
        BHI PRNO
        DECB
        STB RROW
        LDA RCOL
        ANDCC #$FE
        RTS
PRNO    ORCC #1
        RTS

; =====================================================================
;  Liczby: ACC, OPB - 32 bity ze znakiem, wartosc x100
; =====================================================================
; PARSENUM: liczba pod Y ("-12", "3,5", "1000.25") -> ACC. C=1, gdy brak cyfr.
PARSENUM CLR PNEG
        CLR PDIG
        LDD #0
        STD ACC
        STD ACC+2
        JSR SKIPSP      ; A = pierwszy znak (po wyzerowaniu ACC!)
        CMPA #'-'
        BNE PN1
        INC PNEG
        LEAY 1,Y
PN1     LDA ,Y          ; czesc calkowita
        CMPA #'0'
        BLO PN2
        CMPA #'9'
        BHI PN2
        JSR MUL10
        LDA ,Y+
        SUBA #'0'
        JSR ADDACC8
        INC PDIG
        BRA PN1
PN2     JSR MUL10       ; x100
        JSR MUL10
        LDA ,Y
        CMPA #'.'
        BEQ PN3
        CMPA #','
        BNE PN6
PN3     LEAY 1,Y        ; ulamek: do dwoch cyfr
        LDA ,Y
        CMPA #'0'
        BLO PN6
        CMPA #'9'
        BHI PN6
        LEAY 1,Y
        SUBA #'0'
        LDB #10
        MUL
        TFR B,A
        JSR ADDACC8
        INC PDIG
        LDA ,Y
        CMPA #'0'
        BLO PN6
        CMPA #'9'
        BHI PN6
        LEAY 1,Y
        SUBA #'0'
        JSR ADDACC8
PN5     LDA ,Y          ; dalsze cyfry pomijamy
        CMPA #'0'
        BLO PN6
        CMPA #'9'
        BHI PN6
        LEAY 1,Y
        BRA PN5
PN6     TST PDIG
        BEQ PNNO
        TST PNEG
        BEQ PN7
        JSR NEGACC
PN7     ANDCC #$FE
        RTS
PNNO    ORCC #1
        RTS

SKIPSP  LDA ,Y
        CMPA #' '
        BNE SK1
        LEAY 1,Y
        BRA SKIPSP
SK1     RTS

; ADDACC8: ACC += A (bez znaku)
ADDACC8 ADDA ACC+3
        STA ACC+3
        BCC AA9
        INC ACC+2
        BNE AA9
        INC ACC+1
        BNE AA9
        INC ACC
AA9     RTS

; MUL10: ACC = ACC * 10
MUL10   LDD ACC
        STD T4
        LDD ACC+2
        STD T4+2
        LDX #ACC
        BSR SHL32       ; x2
        BSR SHL32       ; x4
        LDU #T4
        JSR ADD32       ; x5
        ; x10
SHL32   ASL 3,X
        ROL 2,X
        ROL 1,X
        ROL ,X
        RTS

; ADD32: (X) = (X) + (U)
ADD32   LDD 2,X
        ADDD 2,U
        STD 2,X
        LDD ,X
        ADCB 1,U
        ADCA ,U
        STD ,X
        RTS

; SUB32: (X) = (X) - (U)
SUB32   LDD 2,X
        SUBD 2,U
        STD 2,X
        LDD ,X
        SBCB 1,U
        SBCA ,U
        STD ,X
        RTS

; NEG32: (X) = -(X)
NEG32   COM ,X
        COM 1,X
        COM 2,X
        COM 3,X
        INC 3,X
        BNE NG9
        INC 2,X
        BNE NG9
        INC 1,X
        BNE NG9
        INC ,X
NG9     RTS

NEGACC  PSHS X
        LDX #ACC
        BSR NEG32
        PULS X,PC

OPB2ACC LDD OPB
        STD ACC
        LDD OPB+2
        STD ACC+2
        RTS

; SCMP32: porownanie ze znakiem (U) wzgledem (X): B = -1 (mniejsze), 0, 1
SCMP32  LDA ,U
        CMPA ,X
        BLT SC_LT
        BGT SC_GT
        LDA 1,U
        CMPA 1,X
        BLO SC_LT
        BHI SC_GT
        LDD 2,U
        CMPD 2,X
        BLO SC_LT
        BHI SC_GT
        CLRB
        RTS
SC_LT   LDB #-1
        RTS
SC_GT   LDB #1
        RTS

; stos wartosci w wyrazeniach: ACC na stos procesora, zdjecie do OPB
PUSHACC PULS X          ; adres powrotu
        LDD ACC+2
        PSHS D
        LDD ACC
        PSHS D
        JMP ,X
POPOPB  PULS X
        PULS D
        STD OPB
        PULS D
        STD OPB+2
        JMP ,X

; SIGNS: OPB i ACC na wartosci bezwzgledne, RSIGN = znak wyniku
SIGNS   CLR RSIGN
        TST OPB
        BPL SG1
        COM RSIGN
        LDX #OPB
        JSR NEG32
SG1     TST ACC
        BPL SG2
        COM RSIGN
        LDX #ACC
        JSR NEG32
SG2     RTS

; MULFX: ACC = OPB * ACC / 100 (zaokraglone)
MULFX   BSR SIGNS
        LDD OPB
        STD M1
        LDD OPB+2
        STD M1+2
        LDD ACC
        STD M2
        LDD ACC+2
        STD M2+2
        JSR MULU32      ; P64 = M1 * M2
        LDD #0
        STD DV
        LDD #50         ; zaokraglenie
        JSR ADDP64
        LDD #100
        STD DV+2
        JSR DIVU64
        BRA FXEND

; DIVFX: ACC = OPB * 100 / ACC (zaokraglone); dzielenie przez 0 = blad
DIVFX   LDD ACC
        BNE DF1
        LDD ACC+2
        LBEQ EVERR
DF1     BSR SIGNS
        LDD ACC         ; dzielnik
        STD DV
        LDD ACC+2
        STD DV+2
        LDD OPB
        STD M1
        LDD OPB+2
        STD M1+2
        LDD #0
        STD M2
        LDD #100
        STD M2+2
        JSR MULU32      ; P64 = OPB * 100
        LDD DV          ; + dzielnik/2 (zaokraglenie)
        LSRA
        RORB
        STD T4
        LDD DV+2
        RORA
        RORB
        PSHS D
        LDD T4
        JSR ADDP64H     ; starsze slowo polowy dzielnika
        PULS D
        JSR ADDP64
        JSR DIVU64
FXEND   LDD P64         ; wynik musi zmiescic sie w 31 bitach
        LBNE EVERR
        LDD P64+2
        LBNE EVERR
        TST P64+4
        LBMI EVERR
        LDD P64+4
        STD ACC
        LDD P64+6
        STD ACC+2
        TST RSIGN
        BEQ FX9
        JMP NEGACC
FX9     RTS

; ADDP64: P64 += D (16 bitow, bez znaku); ADDP64H: P64 += D * 65536
ADDP64  ADDD P64+6
        STD P64+6
        BCC AP9
        LDX #P64+6
        BRA APC
ADDP64H ADDD P64+4
        STD P64+4
        BCC AP9
        LDX #P64+4
APC     LDA ,-X         ; przeniesienie w gore
        ADDA #1
        STA ,X
        BCC AP9
        CMPX #P64
        BHI APC
AP9     RTS

; MULU32: P64 = M1 * M2 (bez znaku, 32 x 32 -> 64 bity; dodawanie z przesuwaniem)
MULU32  LDX #P64
        LDD #0
        STD ,X
        STD 2,X
        STD 4,X
        STD 6,X
        STD MC64        ; MC64 = M1 rozszerzone do 64 bitow
        STD MC64+2
        LDD M1
        STD MC64+4
        LDD M1+2
        STD MC64+6
        LDA #32
        STA MCNT
MU1     LSR M2
        ROR M2+1
        ROR M2+2
        ROR M2+3
        BCC MU2
        LDU #MC64       ; P64 += MC64
        LDD 6,X
        ADDD 6,U
        STD 6,X
        LDD 4,X
        ADCB 5,U
        ADCA 4,U
        STD 4,X
        LDD 2,X
        ADCB 3,U
        ADCA 2,U
        STD 2,X
        LDD ,X
        ADCB 1,U
        ADCA ,U
        STD ,X
MU2     ASL MC64+7
        ROL MC64+6
        ROL MC64+5
        ROL MC64+4
        ROL MC64+3
        ROL MC64+2
        ROL MC64+1
        ROL MC64
        DEC MCNT
        BNE MU1
        RTS

; DIVU64: P64 = P64 / DV (bez znaku, 64 / 32 bity), reszta w REM
DIVU64  CLR REM
        LDD #0
        STD REM+1
        STD REM+3
        LDA #64
        STA MCNT
DV1     ASL P64+7
        ROL P64+6
        ROL P64+5
        ROL P64+4
        ROL P64+3
        ROL P64+2
        ROL P64+1
        ROL P64
        ROL REM+4
        ROL REM+3
        ROL REM+2
        ROL REM+1
        ROL REM
        LDD REM+3       ; REM - DV
        SUBD DV+2
        STD TT+3
        LDD REM+1
        SBCB DV+1
        SBCA DV
        STD TT+1
        LDA REM
        SBCA #0
        BCS DV2         ; za malo
        STA REM
        LDD TT+1
        STD REM+1
        LDD TT+3
        STD REM+3
        INC P64+7       ; bit ilorazu
DV2     DEC MCNT
        BNE DV1
        RTS

; FMTVAL: liczba (4 B pod X, x100) -> NUMBUF tekst ("-12", "3.50"); B = dlugosc
FMTVAL  LDD ,X
        STD T4
        LDD 2,X
        STD T4+2
        CLR FNEG
        TST T4
        BPL FV0
        INC FNEG
        LDX #T4
        JSR NEG32
FV0     LDU #DIGS       ; 10 cyfr przez odejmowanie poteg dziesieciu
        LDY #P10TAB
FV1     CLR ,U
FV2     LDD T4+2
        SUBD 2,Y
        STD TT+2
        LDD T4
        SBCB 1,Y
        SBCA ,Y
        BCS FV3
        STD T4
        LDD TT+2
        STD T4+2
        INC ,U
        BRA FV2
FV3     LEAU 1,U
        LEAY 4,Y
        CMPY #P10TAB+40
        BLO FV1
        LDX #NUMBUF
        TST FNEG
        BEQ FV4
        LDA #'-'
        STA ,X+
FV4     LDU #DIGS       ; czesc calkowita: DIGS[0..7] bez zer wiodacych
FV5     TST ,U
        BNE FV6
        CMPU #DIGS+7
        BHS FV6
        LEAU 1,U
        BRA FV5
FV6     LDA ,U+
        ADDA #'0'
        STA ,X+
        CMPU #DIGS+8
        BLO FV6
        LDA DIGS+8      ; ulamek tylko, gdy niezerowy
        ORA DIGS+9
        BEQ FV7
        LDA #'.'
        STA ,X+
        LDA DIGS+8
        ADDA #'0'
        STA ,X+
        LDA DIGS+9
        ADDA #'0'
        STA ,X+
FV7     CLR ,X
        TFR X,D
        SUBD #NUMBUF
        RTS

P10TAB  FDB $3B9A,$CA00 ; 1000000000
        FDB $05F5,$E100 ; 100000000
        FDB $0098,$9680 ; 10000000
        FDB $000F,$4240 ; 1000000
        FDB $0001,$86A0 ; 100000
        FDB $0000,$2710 ; 10000
        FDB $0000,$03E8 ; 1000
        FDB $0000,$0064 ; 100
        FDB $0000,$000A ; 10
        FDB $0000,$0001 ; 1
ZERO4   FDB 0,0

; =====================================================================
;  Ekran (tryb tekstowy 40 x 25, obraz w oknie $8000)
;   wiersz 0: adres i zawartosc komorki, 1: wpisywanie / komunikaty,
;   2: naglowki kolumn, 3-23: siatka, 24: pomoc
; =====================================================================
; SCRADR: A = kolumna, B = wiersz -> U = adres znaku na ekranie
SCRADR  PSHS A
        LDA #40
        MUL
        ADDB ,S+
        ADCA #0
        ADDD #SCR
        TFR D,U
        RTS

; PUTCH: znak A pod U z atrybutem TAT, U++
PUTCH   PSHS B
        STA ,U
        LDB TAT
        STB ATR,U
        LEAU 1,U
        PULS B,PC

; PUTSTR: napis X (zakonczony 0) pod U
PUTSTR  LDA ,X+
        BEQ PS9
        BSR PUTCH
        BRA PUTSTR
PS9     RTS

; CLRROW: wiersz B wypelniony spacjami w atrybucie A
CLRROW  PSHS A
        CLRA
        JSR SCRADR
        PULS A
        LDB #40
CR1     PSHS B
        LDB #' '
        STB ,U
        STA ATR,U
        LEAU 1,U
        PULS B
        DECB
        BNE CR1
        RTS

; PUTREF: adres komorki A = kolumna, B = wiersz (np. "B12") pod U
PUTREF  ADDA #'A'
        JSR PUTCH
        INCB
        TFR B,A
; PUTDEC2: liczba 1-99 z A (bez zer wiodacych) pod U
PUTDEC2 CLRB
PD1     CMPA #10
        BLO PD2
        SUBA #10
        INCB
        BRA PD1
PD2     PSHS A
        TSTB
        BEQ PD3
        TFR B,A
        ADDA #'0'
        JSR PUTCH
PD3     PULS A
        ADDA #'0'
        JMP PUTCH

; VISCOLS: widoczne kolumny od LEFTC: VISC/VISX (kolumna, x), NVIS, ENDX
VISCOLS LDA LEFTC
        STA VC
        LDA #3
        STA VX
        CLR NVIS
VS1     LDX #COLW
        LDB VC
        LDA B,X         ; szerokosc kolumny
        ADDA VX
        CMPA #40
        BHI VS9
        LDB NVIS
        LDX #VISC
        LDA VC
        STA B,X
        LDX #VISX
        LDA VX
        STA B,X
        INC NVIS
        LDX #COLW
        LDB VC
        LDA B,X
        ADDA VX
        STA VX
        INC VC
        LDA VC
        CMPA #NCOLS
        BLO VS1
VS9     LDA VX
        STA ENDX
        RTS

; DRAWALL: caly ekran
DRAWALL LDA CURR        ; przewiniecie w pionie
        CMPA TOPR
        BHS DA1
        STA TOPR
DA1     LDA TOPR
        ADDA #GRIDH-1
        CMPA CURR
        BHS DA2
        LDA CURR
        SUBA #GRIDH-1
        STA TOPR
DA2     LDA CURC        ; i w poziomie
        CMPA LEFTC
        BHS DA3
        STA LEFTC
DA3     JSR VISCOLS
        LDA LEFTC
        ADDA NVIS
        CMPA CURC
        BHI DA4
        INC LEFTC
        BRA DA3
DA4     JSR DRAWTOP
        JSR DRAWHEAD
        CLR GI
DA5     JSR DRAWROW
        INC GI
        LDA GI
        CMPA #GRIDH
        BLO DA5
        LDB #HELPY      ; pomoc
        LDA #A_HEAD
        JSR CLRROW
        LDA #A_HEAD
        STA TAT
        CLRA
        LDB #HELPY
        JSR SCRADR
        LDX #MHELP
        JMP PUTSTR

; DRAWTOP: wiersz 0 (adres, zawartosc, wolne miejsce) i wiersz 1 (komunikat)
DRAWTOP LDB #0
        LDA #A_STAT
        JSR CLRROW
        LDA #A_STAT
        STA TAT
        CLRA
        CLRB
        JSR SCRADR
        LDA CURC
        LDB CURR
        JSR PUTREF
        LDA #':'
        JSR PUTCH
        LDA #' '
        JSR PUTCH
        LDA #A_NORM
        STA TAT
        PSHS U
        JSR CELLTEXT    ; zawartosc jak do edycji
        PULS U
        LDX #EDBUF
        LDB EDLEN
        BEQ DT2
DT1     LDA ,X+
        JSR PUTCH
        DECB
        BNE DT1
DT2     LDA #30         ; wolne rekordy po prawej
        CLRB
        JSR SCRADR
        LDA #A_HEAD
        STA TAT
        LDX #MFREE
        JSR PUTSTR
        PSHS U          ; liczba wolnych rekordow przez FMTVAL (wartosc x100)
        LDD #0
        STD T4
        LDD NFREE
        STD T4+2
        LDX #T4
        JSR SHL100
        LDX #T4
        JSR FMTVAL
        PULS U
        LDX #NUMBUF
        JSR PUTSTR
        LDB #1          ; wiersz 1: komunikat
        LDA #A_NORM
        JSR CLRROW
        LDX MSGP
        BEQ DT9
        CLRA
        LDB #1
        JSR SCRADR
        LDA #A_STAT
        STA TAT
        JMP PUTSTR
DT9     RTS

; SHL100: (X) = (X) * 100  (4 B; przez ACC)
SHL100  LDD ,X
        STD ACC
        LDD 2,X
        STD ACC+2
        PSHS X
        JSR MUL10
        JSR MUL10
        PULS X
        LDD ACC
        STD ,X
        LDD ACC+2
        STD 2,X
        RTS

; DRAWHEAD: wiersz 2 - litery kolumn
DRAWHEAD LDB #2
        LDA #A_HEAD
        JSR CLRROW
        LDA #A_HEAD
        STA TAT
        CLR GJ
DH1     LDB GJ
        CMPB NVIS
        BHS DH9
        LDX #VISC
        LDA B,X
        STA VC
        LDX #COLW
        LDB VC
        LDA B,X         ; srodek kolumny
        DECA
        LSRA
        LDX #VISX
        LDB GJ
        ADDA B,X
        LDB #2
        JSR SCRADR
        LDA VC
        ADDA #'A'
        LDB CURC        ; kolumna kursora wyrozniona
        CMPB VC
        BNE DH2
        LDB #A_CUR
        STB TAT
DH2     JSR PUTCH
        LDA #A_HEAD
        STA TAT
        INC GJ
        BRA DH1
DH9     RTS

; DRAWROW: wiersz siatki GI (wiersz arkusza TOPR+GI)
DRAWROW LDB GI
        ADDB #GRIDY
        STB GY
        LDA #A_NORM
        JSR CLRROW
        LDA TOPR
        ADDA GI
        STA GR
        CMPA #NROWS
        BHS DR9
        CLRA            ; numer wiersza
        LDB GY
        JSR SCRADR
        LDA #A_HEAD
        STA TAT
        LDA GR
        INCA
        CMPA #10
        BHS DR1
        PSHS A
        LDA #' '
        JSR PUTCH
        PULS A
DR1     JSR PUTDEC2
        LDA #' '
        JSR PUTCH
        CLR GJ
DR2     LDB GJ
        CMPB NVIS
        BHS DR9
        LDX #VISC
        LDA B,X
        STA GC
        LDX #VISX
        LDA B,X
        LDB GY
        JSR SCRADR
        LDX #COLW
        LDB GC
        LDA B,X
        STA GW
        LDA #A_NORM
        LDB GC          ; kursor?
        CMPB CURC
        BNE DR3
        LDB GR
        CMPB CURR
        BNE DR3
        LDA #A_CUR
DR3     STA TAT
        JSR DRAWCELL
        INC GJ
        BRA DR2
DR9     RTS

; DRAWCELL: komorka (GC, GR) w polu o szerokosci GW pod U
DRAWCELL LDA GC
        LDB GR
        JSR CELLPTR
        LDX ,X
        BEQ DCBLANK
        LDA R_TYPE,X
        CMPA #T_TXT
        BEQ DCTEXT
        CMPA #T_FRM
        BNE DCNUM
        TST R_ERR,X
        BEQ DCNUM
        LDX #MERRV      ; blad formuly
        LDA TAT
        CMPA #A_CUR
        BEQ DCTEXT1
        LDA #A_ERR
        STA TAT
        BRA DCTEXT1
DCTEXT  LEAX R_TXT,X
DCTEXT1 LDB GW          ; tekst od lewej, obciety
DT3     LDA ,X+
        BEQ DCPAD
        JSR PUTCH
        DECB
        BNE DT3
        RTS
DCPAD   LDA #' '
DT4     JSR PUTCH
        DECB
        BNE DT4
DT5     RTS
DCBLANK LDB GW
        BRA DCPAD
DCNUM   PSHS U          ; liczba od prawej (ostatnia pozycja pusta)
        LEAX R_VAL,X
        JSR FMTVAL      ; B = dlugosc
        PULS U
        STB GL
        LDA GW
        DECA
        SUBA GL
        BCS DCHASH      ; nie miesci sie
        TFR A,B
        TSTB
        BEQ DN2
        LDA #' '
DN1     JSR PUTCH
        DECB
        BNE DN1
DN2     LDX #NUMBUF
        JSR PUTSTR
        LDA #' '
        JMP PUTCH
DCHASH  LDB GW          ; ####
        DECB
        LDA #'#'
DH3     JSR PUTCH
        DECB
        BNE DH3
        LDA #' '
        JMP PUTCH

; =====================================================================
;  Polecenia (/)
; =====================================================================
MENU    LDX #MMENU      ; podpowiedz w wierszu 1 i 24
        STX MSGP
        JSR DRAWALL
        LDB #HELPY
        LDA #A_HEAD
        JSR CLRROW
        LDA #A_HEAD
        STA TAT
        CLRA
        LDB #HELPY
        JSR SCRADR
        LDX #MCMDS
        JSR PUTSTR
        CLR MSGP
        JSR GETKEY
        ANDA #$DF       ; wielkie litery
        LDX #CMDTAB
MN1     TST ,X
        LBEQ MLOOP      ; nieznane / Esc: bez zmian
        CMPA ,X
        BEQ MN2
        LEAX 3,X
        BRA MN1
MN2     JSR [1,X]
        LBRA MLOOP

CMDTAB  FCB 'Z'
        FDB CSAVE
        FCB 'W'
        FDB CLOAD
        FCB 'K'
        FDB CCOPY
        FCB 'U'
        FDB CDEL
        FCB 'S'
        FDB CWIDTH
        FCB 'I'
        FDB CGOTO
        FCB 'N'
        FDB CNEW
        FCB 'X'
        FDB CEXIT
        FCB 0

; ASK: pytanie X w wierszu 1, odpowiedz -> EDBUF (zakonczona 0, wielkie litery).
;  C=1 przy Esc lub pustej odpowiedzi.
ASK     STX ASKP
        CLR EDLEN
AS1     LDB #1
        LDA #A_NORM
        JSR CLRROW
        CLRA
        LDB #1
        JSR SCRADR
        LDA #A_STAT
        STA TAT
        LDX ASKP
        JSR PUTSTR
        LDA #A_NORM
        STA TAT
        LDX #EDBUF
        LDB EDLEN
        BEQ AS3
AS2     LDA ,X+
        JSR PUTCH
        DECB
        BNE AS2
AS3     LDA #A_CUR
        STA TAT
        LDA #' '
        JSR PUTCH
        JSR GETKEY
        CMPA #13
        BEQ AS5
        CMPA #K_ESC
        BEQ AS6
        CMPA #8
        BEQ AS4
        CMPA #127
        BEQ AS4
        CMPA #' '
        BLO AS1
        CMPA #$80
        BHS AS1
        LDB EDLEN
        CMPB #TXTMAX
        BHS AS1
        LDX #EDBUF
        ABX
        STA ,X
        INC EDLEN
        BRA AS1
AS4     TST EDLEN
        BEQ AS1
        DEC EDLEN
        BRA AS1
AS5     LDB EDLEN
        BEQ AS6
        LDX #EDBUF
        ABX
        CLR ,X
        JSR UPCASE
        LDY #EDBUF
        ANDCC #$FE
        RTS
AS6     ORCC #1
        RTS

; ASKSLOT: numer slotu 0-9 -> SLBA (pierwszy sektor), C=1 gdy anulowano
ASKSLOT JSR ASK
        BCS AK9
        JSR SKIPSP
        SUBA #'0'
        CMPA #9
        BHI AKBAD
        LDB #SLOTLEN
        MUL
        ADDD #SLOTLB0
        STD SLBA
        ANDCC #$FE
AK9     RTS
AKBAD   LDX #MBADSL
        STX MSGP
        ORCC #1
        RTS

; /Z: zapis - sektor naglowka + 32 sektory pamieci komorek ($4000-$7FFF)
CSAVE   LDX #MQSAVE
        BSR ASKSLOT
        BCS CS9
        LDX #SECB       ; naglowek
        LDD #$4152      ; "AR"
        STD ,X
        LDD FREEP
        STD 2,X
        LDD NFREE
        STD 4,X
        LDA CURC
        STA 6,X
        LDA CURR
        STA 7,X
        LDA LEFTC
        STA 8,X
        LDA TOPR
        STA 9,X
        LEAU 10,X
        LDY #COLW
CS1     LDA ,Y+
        STA ,U+
        CMPY #COLW+NCOLS
        BLO CS1
        LDD SLBA
        JSR DWRITE
        BCS CSERR
        LDX #POOL
CS2     LDD SLBA
        ADDD #1
        STD SLBA
        JSR DWRITE
        BCS CSERR
        LEAX 512,X
        CMPX #$8000     ; komorki: $4000-$7FFF = 32 sektory
        BLO CS2
        LDX #MSAVED
        STX MSGP
CS9     RTS
CSERR   LDX #MDISK
        STX MSGP
        RTS

; /W: wczytanie
CLOAD   LDX #MQLOAD
        JSR ASKSLOT
        BCS CL9
        LDX #SECB
        LDD SLBA
        JSR DREAD
        BCS CSERR
        LDD SECB
        CMPD #$4152
        BNE CLBAD
        LDX #POOL
CL1     LDD SLBA
        ADDD #1
        STD SLBA
        JSR DREAD
        BCS CSERR
        LEAX 512,X
        CMPX #$8000
        BLO CL1
        LDX #SECB
        LDD 2,X
        STD FREEP
        LDD 4,X
        STD NFREE
        LDA 6,X
        STA CURC
        LDA 7,X
        STA CURR
        LDA 8,X
        STA LEFTC
        LDA 9,X
        STA TOPR
        LEAU 10,X
        LDY #COLW
CL2     LDA ,U+
        STA ,Y+
        CMPY #COLW+NCOLS
        BLO CL2
        LDX #MLOADED
        STX MSGP
CL9     RTS
CLBAD   LDX #MNOSHEET
        STX MSGP
        RTS

; /U: usun komorke
CDEL    JSR DELCUR
        JMP RECALC

; /S: szerokosc biezacej kolumny (3-15)
CWIDTH  LDX #MQWIDTH
        JSR ASK
        BCS CW9
        JSR PARSENUM
        BCS CWBAD
        LDD ACC         ; wartosc x100 -> calkowita (dzielimy przez 100 odejmowaniem)
        BNE CWBAD
        LDD ACC+2
        CLR GW
CW1     SUBD #100
        BCS CW2
        INC GW
        BRA CW1
CW2     LDA GW
        CMPA #3
        BLO CWBAD
        CMPA #15
        BHI CWBAD
        LDX #COLW
        LDB CURC
        STA B,X
CW9     RTS
CWBAD   LDX #MBADW
        STX MSGP
        RTS

; /I: idz do komorki
CGOTO   LDX #MQGOTO
        JSR ASK
        BCS CG9
        JSR SKIPSP
        JSR PARSEREF
        BCS CGBAD
        STA CURC
        STB CURR
CG9     RTS
CGBAD   LDX #MBADREF
        STX MSGP
        RTS

; /N: nowy arkusz (po potwierdzeniu)
CNEW    LDX #MQNEW
        JSR ASK
        BCS CN9
        LDA EDBUF
        CMPA #'T'
        BNE CN9
        JMP SHEETNEW
CN9     RTS

; /X: koniec - powrot do monitora
CEXIT   LEAS 2,S        ; nie wracamy do menu
        CLR VMODE
        CLR VBORDER
        LDA OLDSLOT
        STA SLOT2
        RTS

; /K: kopiuj komorke pod kursorem na zakres; odwolania w formulach przesuwaja sie
CCOPY   LDX #MQCOPY
        JSR ASK
        LBCS CK9
        JSR SKIPSP
        JSR PARSEREF
        LBCS CKBAD
        STA RC1C
        STB RC1R
        STA RC2C
        STB RC2R
        LDA ,Y
        CMPA #':'
        BNE CK1
        LEAY 1,Y
        JSR PARSEREF
        LBCS CKBAD
        STA RC2C
        STB RC2R
CK1     JSR NORMRNG
        LDA CURC        ; zrodlo
        LDB CURR
        JSR CELLPTR
        LDD ,X
        STD SRCP
        LDA RC1R
        STA LR
CK2     LDA RC1C
        STA LC
CK3     LDA LC          ; pomijamy sama komorke zrodlowa
        CMPA CURC
        BNE CK4
        LDA LR
        CMPA CURR
        BEQ CK8
CK4     LDX SRCP
        BNE CK5
        LDA LC          ; zrodlo puste: usun
        LDB LR
        JSR DELCELL
        BRA CK8
CK5     LDA LC
        LDB LR
        JSR GETREC      ; X = rekord docelowy
        BCS CK10
        LDU SRCP
        LDA R_TYPE,U
        STA R_TYPE,X
        LDD R_VAL,U
        STD R_VAL,X
        LDD R_VAL+2,U
        STD R_VAL+2,X
        LDA R_ERR,U
        STA R_ERR,X
        LDA R_TYPE,U
        CMPA #T_FRM
        BEQ CK6
        LEAU R_TXT,U    ; liczba / tekst: kopia tekstu
        JSR SETTXT
        BRA CK8
CK6     LDA LC          ; formula: przesun odwolania o (LC-CURC, LR-CURR)
        SUBA CURC
        STA DCOL
        LDA LR
        SUBA CURR
        STA DROW
        PSHS X
        LEAY R_TXT,U
        LDX #RLBUF
        JSR RELOC
        PULS X
        LDU #RLBUF
        JSR SETTXT
CK8     LDA LC
        CMPA RC2C
        BHS CK9A
        INC LC
        BRA CK3
CK9A    LDA LR
        CMPA RC2R
        BHS CK10
        INC LR
        LBRA CK2
CK10    JMP RECALC
CK9     RTS
CKBAD   LDX #MBADREF
        STX MSGP
        RTS

; RELOC: formula Y -> X z przesunietymi odwolaniami (DCOL, DROW);
;  czesci z "$" sie nie zmieniaja; odwolanie poza arkuszem -> "?" (blad przy liczeniu)
RELOC   STX RLEND
        LDD RLEND
        ADDD #TXTMAX
        STD RLEND
RL1     CMPX RLEND
        LBHS RL9
        LDA ,Y
        LBEQ RL9
        CMPA #'$'
        BEQ RLREF
        CMPA #'A'
        BLO RLCOPY
        CMPA #'Z'
        BHI RLCOPY
        LDB 1,Y         ; nazwa funkcji: kopiuj litery
        CMPB #'A'
        BLO RLREF
        CMPB #'Z'
        BHI RLREF
RLWORD  LDA ,Y
        CMPA #'A'
        BLO RL1
        CMPA #'Z'
        BHI RL1
        STA ,X+
        LEAY 1,Y
        CMPX RLEND
        BLO RLWORD
        LBRA RL9
RLCOPY  STA ,X+
        LEAY 1,Y
        BRA RL1
RLREF   PSHS X
        JSR PARSEREF
        PULS X
        BCS RLBAD
        LDA RABS        ; kolumna
        BITA #1
        BNE RL2
        LDA RCOL
        ADDA DCOL
        CMPA #NCOLS
        BHS RLBAD       ; (ujemne tez sa >= NCOLS bez znaku)
        STA RCOL
RL2     LDA RABS
        BITA #2
        BNE RL3
        LDA RROW
        ADDA DROW
        CMPA #NROWS
        BHS RLBAD
        STA RROW
RL3     LDA RABS        ; zapis: [$]litera[$]numer
        BITA #1
        BEQ RL4
        LDA #'$'
        STA ,X+
RL4     LDA RCOL
        ADDA #'A'
        STA ,X+
        LDA RABS
        BITA #2
        BEQ RL5
        LDA #'$'
        STA ,X+
RL5     LDA RROW
        INCA
        CLRB
RL6     CMPA #10
        BLO RL7
        SUBA #10
        INCB
        BRA RL6
RL7     TSTB
        BEQ RL8
        ADDB #'0'
        STB ,X+
RL8     ADDA #'0'
        STA ,X+
        LBRA RL1
RLBAD   LDA #'?'        ; niepoprawne odwolanie
        STA ,X+
        LEAY 1,Y
        LBRA RL1
RL9     CLR ,X
        RTS

; =====================================================================
;  Teksty
; =====================================================================
MHELP   FCC " / polecenia  =formula  Enter popraw"
        FCB 0
MMENU   FCC "Polecenie (Esc - powrot):"
        FCB 0
MCMDS   FCC "Zapis Wczyt Kopiuj Usun Szer Idz Nowy X"
        FCB 0
MFREE   FCC "wolne "
        FCB 0
MERRV   FCC "#BLAD"
        FCB 0
MFULL   FCC "Brak miejsca na nowe komorki"
        FCB 0
MQSAVE  FCC "Zapisz w slocie (0-9): "
        FCB 0
MQLOAD  FCC "Wczytaj ze slotu (0-9): "
        FCB 0
MQWIDTH FCC "Szerokosc kolumny (3-15): "
        FCB 0
MQGOTO  FCC "Idz do komorki: "
        FCB 0
MQNEW   FCC "Wyczyscic arkusz? (T/N): "
        FCB 0
MQCOPY  FCC "Kopiuj do (np. B1:B9): "
        FCB 0
MSAVED  FCC "Zapisano"
        FCB 0
MLOADED FCC "Wczytano"
        FCB 0
MDISK   FCC "Blad dysku"
        FCB 0
MNOSHEET FCC "W tym slocie nie ma arkusza"
        FCB 0
MBADSL  FCC "Slot 0-9"
        FCB 0
MBADW   FCC "Szerokosc 3-15"
        FCB 0
MBADREF FCC "Niepoprawny adres komorki"
        FCB 0

; =====================================================================
;  Zmienne
; =====================================================================
OLDSLOT RMB 1
CURC    RMB 1           ; kursor: kolumna 0-25
CURR    RMB 1           ;  wiersz 0-63
LEFTC   RMB 1           ; pierwsza widoczna kolumna
TOPR    RMB 1           ; pierwszy widoczny wiersz
COLW    RMB NCOLS       ; szerokosci kolumn
FREEP   RMB 2           ; pierwszy wolny rekord
NFREE   RMB 2
MSGP    RMB 2           ; komunikat w wierszu 1 (0 = brak)
ASKP    RMB 2
GKW     RMB 1
GKP     RMB 1
EDLEN   RMB 1
EDBUF   RMB TXTMAX+2
RLBUF   RMB TXTMAX+2
RLEND   RMB 2
TAT     RMB 1           ; atrybut zapisu na ekran
VC      RMB 1
VX      RMB 1
NVIS    RMB 1
ENDX    RMB 1
VISC    RMB NCOLS
VISX    RMB NCOLS
GI      RMB 1
GJ      RMB 1
GY      RMB 1
GR      RMB 1
GC      RMB 1
GW      RMB 1
GL      RMB 1
PASSES  RMB 1
CHANGED RMB 1
EVALSP  RMB 2
ACC     RMB 4           ; akumulator wyrazen
OPB     RMB 4           ; drugi argument
T4      RMB 4
TT      RMB 5
M1      RMB 4
M2      RMB 4
MC64    RMB 8
P64     RMB 8
DV      RMB 4
REM     RMB 5
MCNT    RMB 1
RSIGN   RMB 1
PNEG    RMB 1
PDIG    RMB 1
FNEG    RMB 1
DIGS    RMB 10
NUMBUF  RMB 16
RABS    RMB 1
RCOL    RMB 1
RROW    RMB 1
RDIG    RMB 1
FUNC    RMB 1
RC1C    RMB 1
RC1R    RMB 1
RC2C    RMB 1
RC2R    RMB 1
LC      RMB 1
LR      RMB 1
SUM     RMB 4
VMIN    RMB 4
VMAX    RMB 4
CNT     RMB 2
SRCP    RMB 2
DCOL    RMB 1
DROW    RMB 1
SLBA    RMB 2
SECB    RMB 512         ; bufor sektora naglowka
CODEEND EQU *
        END START
