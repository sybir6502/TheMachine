; =====================================================================
;  Biblioteka uruchomieniowa Pascala dla PS/M (dolaczana do kazdego
;  programu przez kompilator). Program .COM laduje sie od $1000.
;
;  Konwencje: wartosci 16-bit w D; U = ramka biezacej procedury
;  (procedury biblioteki zachowuja U); X, Y, D moga byc zniszczone,
;  chyba ze opis mowi inaczej. Procedury z argumentami na stosie
;  (jak procedury Pascala) nie zdejmuja ich - robi to wywolujacy.
;  Napisy: [dlugosc][znaki], zbiory: 32 bajty (bit n = element n).
; =====================================================================

RBDOS   EQU $C006
RTOP    EQU $C000       ; koniec obszaru programow
RTBUF   EQU $0080       ; argumenty programu: [dlugosc][tekst][0]
RTICKS  EQU $FF31       ; licznik zegara 50 Hz

; ---------------------------------------------------------------------
;  Start i koniec programu
; ---------------------------------------------------------------------
RSTART  STS RSAVES
        LDS #RTOP
        LDD #0
        STD ROUTF
        STD RINF
        STA RIORES
        INCA
        STA RIOCHK
        LDX #_GLOBS     ; zmienne globalne = 0
RST1    CMPX #_GLEND
        BHS RST2
        CLR ,X+
        BRA RST1
RST2    STX RHEAP       ; sterta od konca zmiennych
        LDD #0
        STD RFREE
        CLR RLST
        LDD #$ACE1
        STD RSEED
        JSR _MAIN
RHALT   LDS RSAVES      ; Halt: powrot do A>
        RTS

; bledy wykonania: B = kod (jak w Turbo Pascalu)
RERDIV  LDB #200
        BRA RERROR
RERPTR  LDB #204
        BRA RERROR
RERNUM  LDB #106
RERROR  PSHS B
        LDD #0          ; komunikat na ekran, nie do pliku
        STD ROUTF
        JSR RWRLN
        LDX #RERMSG
        JSR RWRSTR0
        PULS B
        CLRA
        PSHS D
        LDX #0
        JSR RWRINT
        PULS D
        LDX #RERTAB
RER1    LDA ,X+
        BEQ RER3
        CMPB -1,X
        BEQ RER2
RER0    LDA ,X+
        BNE RER0
        BRA RER1
RER2    LDB #' '
        JSR RWRCH
RER4    LDB ,X+
        BEQ RER3
        JSR RWRCH
        BRA RER4
RER3    JSR RWRLN
        BRA RHALT

RERMSG  FCB 15
        FCC "Blad wykonania "
RERTAB  FCB 2
        FCC "(brak pliku)"
        FCB 0
        FCB 100
        FCC "(odczyt za koncem pliku)"
        FCB 0
        FCB 101
        FCC "(blad zapisu, dysk pelny?)"
        FCB 0
        FCB 103
        FCC "(plik nie jest otwarty)"
        FCB 0
        FCB 104
        FCC "(plik nie jest otwarty do odczytu)"
        FCB 0
        FCB 105
        FCC "(plik nie jest otwarty do zapisu)"
        FCB 0
        FCB 106
        FCC "(zla liczba)"
        FCB 0
        FCB 200
        FCC "(dzielenie przez zero)"
        FCB 0
        FCB 201
        FCC "(poza zakresem)"
        FCB 0
        FCB 203
        FCC "(brak pamieci na stercie)"
        FCB 0
        FCB 204
        FCC "(zly wskaznik)"
        FCB 0
        FCB 0

; ---------------------------------------------------------------------
;  Arytmetyka
; ---------------------------------------------------------------------
; RNEGD: D = -D
RNEGD   COMA
        COMB
        ADDD #1
        RTS

; RIMUL: D = D * X (mlodsze 16 bitow; X zachowane)
RIMUL   PSHS D,X        ; 0 a.hi 1 a.lo 2 b.hi 3 b.lo
        LDA 1,S
        LDB 3,S
        MUL
        PSHS D          ; 0-1 wynik, a od 2, b od 4
        LDA 3,S
        LDB 4,S
        MUL
        ADDB ,S
        STB ,S
        LDA 2,S
        LDB 5,S
        MUL
        ADDB ,S
        STB ,S
        PULS D
        LEAS 4,S
        RTS

; RUDIV: D = D / X bez znaku, X = reszta (dzielnik do 32768)
RUDIV   PSHS D,X        ; 0-1 dzielna (tu powstaje iloraz), 2-3 dzielnik
        LDD #0
        LDY #16
RUD1    ASL 1,S
        ROL ,S
        ROLB
        ROLA
        CMPD 2,S
        BLO RUD2
        SUBD 2,S
        INC 1,S
RUD2    LEAY -1,Y
        BNE RUD1
        TFR D,X
        PULS D
        LEAS 2,S
        RTS

; RIDIV: D = D div X, X = D mod X (ze znakiem, jak w Pascalu)
RIDIV   CMPX #0
        LBEQ RERDIV
        PSHS D,X        ; 0 dzielna, 2 dzielnik
        TSTA
        BPL RID1
        BSR RNEGD
RID1    PSHS D          ; 0 |dzielna|, 2 dzielna, 4 dzielnik
        LDD 4,S
        BPL RID2
        BSR RNEGD
RID2    TFR D,X
        PULS D
        BSR RUDIV       ; D iloraz, X reszta
        PSHS D,X        ; 0 iloraz, 2 reszta, 4 dzielna, 6 dzielnik
        LDA 4,S
        EORA 6,S
        PULS D
        BPL RID3
        BSR RNEGD
RID3    PSHS D          ; 0 iloraz, 2 reszta, 4 dzielna
        LDD 2,S
        TST 4,S
        BPL RID4
        BSR RNEGD
RID4    TFR D,X
        PULS D
        LEAS 6,S
        RTS

; RSHL / RSHR: D = D shl X / D shr X
RSHL    CMPX #0
        BLE RSH9
        ASLB
        ROLA
        LEAX -1,X
        BRA RSHL
RSHR    CMPX #0
        BLE RSH9
        LSRA
        RORB
        LEAX -1,X
        BRA RSHR
RSH9    RTS

; ---------------------------------------------------------------------
;  Wyjscie na ekran
; ---------------------------------------------------------------------
; RWRCH: znak z B (zachowuje wszystkie rejestry)
RWRCH   PSHS D,X,Y
        LDX ROUTF
        BEQ RWC1
        JSR RWRF
        PULS D,X,Y,PC
RWC1    TFR B,A
        LDB #2
        JSR RBDOS
        PULS D,X,Y,PC

RWRLN   PSHS B
        LDB #13
        BSR RWRCH
        LDB #10
        BSR RWRCH
        PULS B,PC

; RSPACES: X spacji (X <= 0: nic)
RSPACES PSHS B
RSP1    CMPX #0
        BLE RSP9
        LDB #' '
        BSR RWRCH
        LEAX -1,X
        BRA RSP1
RSP9    PULS B,PC

; RWRCHW: znak B w polu szerokosci X
RWRCHW  LEAX -1,X
        BSR RSPACES
        BRA RWRCH

; RWRSTR: napis spod X w polu szerokosci Y; RWRSTR0: bez pola
RWRSTR0 LDY #0
RWRSTR  PSHS X
        LDB ,X
        CLRA
        PSHS D
        TFR Y,D
        SUBD ,S++
        TFR D,X
        BSR RSPACES
        PULS X
        LDB ,X+
RWS1    BEQ RWS9
        PSHS B
        LDB ,X+
        BSR RWRCH
        PULS B
        DECB
        BRA RWS1
RWS9    RTS

; RWRINT: liczba D w polu szerokosci X
RWRINT  PSHS X
        BSR RITOA
        LDX #RNUMS
        PULS Y
        BRA RWRSTR

; RWRBOOL: B = 0/1, szerokosc X
RWRBOOL TFR X,Y
        LDX #RFALSE
        TSTB
        BEQ RWRSTR
        LDX #RTRUE
        BRA RWRSTR
RTRUE   FCB 4
        FCC "TRUE"
RFALSE  FCB 5
        FCC "FALSE"

; RITOA: D -> napis dziesietny w RNUMS
RITOA   PSHS U
        LDU #RNUMS+7
        CLR RNEG
        TSTA
        BPL RIT1
        COM RNEG
        JSR RNEGD       ; -32768 zostaje $8000 = 32768 bez znaku
RIT1    LDX #10
        JSR RUDIV
        PSHS D
        TFR X,D
        ADDB #'0'
        STB ,-U
        PULS D
        CMPD #0
        BNE RIT1
        TST RNEG
        BEQ RIT2
        LDB #'-'
        STB ,-U
RIT2    TFR U,D
        SUBD #RNUMS+7
        NEGB            ; dlugosc
        STB ,-U
        ; przesun na poczatek RNUMS
        LDX #RNUMS
        INCB
RIT3    LDA ,U+
        STA ,X+
        DECB
        BNE RIT3
        PULS U,PC

; ---------------------------------------------------------------------
;  Wejscie z klawiatury
;  RLST: 0 = trzeba wczytac linie (readln tez czeka), 1 = linia w buforze,
;        2 = linia wykorzystana razem z koncem linii
; ---------------------------------------------------------------------
RFETCH  LDX RINF
        LBNE RFETF
        LDX #RLBUF
        LDA #126
        STA ,X
        LDB #10
        JSR RBDOS
        JSR RWRLN
        CLR RLPOS
        LDA #1
        STA RLST
        RTS

RNEED   LDA RLST
        CMPA #1
        BNE RFETCH
        RTS

; RLPTR: X = biezacy znak, B = ile zostalo w linii (Z gdy koniec)
RLPTR   LDX #RLBUF+2
        LDB RLPOS
        ABX
        LDB RLBUF+1
        SUBB RLPOS
        RTS

; RRDINT: liczba -> D (pomija spacje i konce linii)
RRDINT  BSR RNEED
        BSR RLPTR
        BNE RRI2
        LDX RINF        ; koniec pliku: 0
        BEQ RRI1
        TST FFEOF,X
        BNE RRIZ
        TST RIORES
        BNE RRIZ
RRI1    LDA #2          ; koniec linii: nastepna
        STA RLST
        BRA RRDINT
RRIZ    LDD #0
        RTS
RRI2    LDA ,X
        CMPA #' '
        BNE RRI3
        INC RLPOS
        BRA RRDINT
RRI3    JSR RATOI
        BCS RRIE
        PSHS D
        TST RACNT
        BEQ RRI4
        LDA [RAPTR]
        CMPA #' '
        BNE RRIE
RRI4    LDD RAPTR
        SUBD #RLBUF+2
        STB RLPOS
        PULS D,PC
RRIE    JMP RERNUM

; RRDCH: znak -> D (koniec linii daje 13)
RRDCH   BSR RNEED
        BSR RLPTR
        BNE RRC1
        LDA #2
        STA RLST
        LDD #13
        RTS
RRC1    INC RLPOS
        LDB ,X
        CLRA
        RTS

; RRDSTR: reszta linii do napisu X, B = dlugosc maks.
RRDSTR  PSHS B,X
        BSR RNEED
        BSR RLPTR       ; X znaki, B ile
        CMPB ,S
        BLS RRS1
        LDB ,S
RRS1    LDY 1,S
        STB ,Y+
        PSHS B
        ADDB RLPOS
        STB RLPOS
        PULS B
RRS2    TSTB
        BEQ RRS9
        LDA ,X+
        STA ,Y+
        DECB
        BRA RRS2
RRS9    LEAS 3,S
        RTS

; RRDLN: koniec readln
RRDLN   LDA RLST
        BNE RRL1
        JSR RFETCH
RRL1    CLR RLST
        RTS

; REOLN: D = 1, gdy koniec linii
REOLN   JSR RNEED
        JSR RLPTR
        BEQ RTRUE1
RFALS1  LDD #0
        RTS
RTRUE1  LDD #1
        RTS

; RREADK: klawisz bez echa -> D
RREADK  LDA #$FF
        LDB #6
        JSR RBDOS
        TSTA
        BEQ RREADK
        TFR A,B
        CLRA
        RTS

; RKEYPR: D = 1, gdy czeka klawisz
RKEYPR  LDB #11
        JSR RBDOS
        TSTA
        BEQ RFALS1
        BRA RTRUE1

; RATOI: liczba z X (B znakow): [+|-]cyfry albo $szesnastkowo
;  -> D, C=1 blad; RAPTR/RACNT = miejsce za liczba
RATOI   STX RAPTR
        STB RACNT
        LDD #0
        STD RAVAL
        CLR RNEG
        CLR RADIG
        JSR RAGET
        BCS RAERR
        CMPA #'-'
        BNE RAT1
        COM RNEG
        BRA RAT2
RAT1    CMPA #'+'
        BNE RAT3
RAT2    JSR RAGET
        BCS RAERR
RAT3    CMPA #'$'
        BEQ RAHEX
RADEC   SUBA #'0'
        BLO RAEND
        CMPA #9
        BHI RAEND
        STA RADIG+1
        LDD RAVAL
        CMPD #6553
        BHI RAERR
        ASLB
        ROLA
        PSHS D
        ASLB
        ROLA
        ASLB
        ROLA
        ADDD ,S++
        ADDB RADIG+1
        ADCA #0
        BCS RAERR
        STD RAVAL
        LDA #1
        STA RADIG
        BSR RAGET
        BCC RADEC
        BRA RADONE
RAEND   JSR RAUNG
RADONE  TST RADIG
        BEQ RAERR
        LDD RAVAL
        TST RNEG
        BEQ RAPOS
        CMPD #32768
        BHI RAERR
        JSR RNEGD
        ANDCC #$FE
        RTS
RAPOS   CMPD #32767
        BHI RAERR
        ANDCC #$FE
        RTS
RAERR   ORCC #1
        RTS
RAHEX   BSR RAGET
        BCS RAHX
        SUBA #'0'
        BLO RAHE
        CMPA #9
        BLS RAH1
        ANDA #$DF       ; male litery
        SUBA #7
        CMPA #10
        BLO RAHE
        CMPA #15
        BHI RAHE
RAH1    LDB RAVAL
        BITB #$F0
        BNE RAERR
        LDB #4
RAH2    ASL RAVAL+1
        ROL RAVAL
        DECB
        BNE RAH2
        ORA RAVAL+1
        STA RAVAL+1
        LDA #1
        STA RADIG
        BRA RAHEX
RAHE    BSR RAUNG
RAHX    TST RADIG
        BEQ RAERR
        LDD RAVAL       ; $FFFF = -1
        TST RNEG
        BEQ RAH9
        JSR RNEGD
RAH9    ANDCC #$FE
        RTS

RAGET   TST RACNT
        BEQ RAG1
        DEC RACNT
        LDX RAPTR
        LDA ,X+
        STX RAPTR
        ANDCC #$FE
        RTS
RAG1    ORCC #1
        RTS
RAUNG   INC RACNT
        LDX RAPTR
        LEAX -1,X
        STX RAPTR
        RTS

; ---------------------------------------------------------------------
;  Napisy
; ---------------------------------------------------------------------
; RSTRASG: napis X -> Y, najwyzej B znakow
RSTRASG CMPB ,X
        BLS RSA1
        LDB ,X
RSA1    STB ,Y+
        LEAX 1,X
RSA2    TSTB
        BEQ RSA9
        LDA ,X+
        STA ,Y+
        DECB
        BRA RSA2
RSA9    RTS

; RSTRCAT: dolacz napis X do napisu Y (najwyzej 255 znakow)
RSTRCAT PSHS U
        LDB ,Y
        CLRA
        LEAU D,Y
        LEAU 1,U        ; pierwszy wolny bajt
        COMB            ; miejsce = 255 - dlugosc
        TFR B,A
        LDB ,X+
        PSHS A
        CMPB ,S+
        BLS RSC1
        TFR A,B
RSC1    PSHS B
        ADDB ,Y
        STB ,Y
        PULS B
RSC2    TSTB
        BEQ RSC9
        LDA ,X+
        STA ,U+
        DECB
        BRA RSC2
RSC9    PULS U,PC

; RSTRCMP: porownanie napisow X i Y -> D = -1/0/1 (znaczniki jak po LDD)
RSTRCMP LDA ,X+
        LDB ,Y+
        PSHS D
        CMPA 1,S
        BLS RSM1
        LDA 1,S
RSM1    TSTA
        BEQ RSM5
        LDB ,X+
        CMPB ,Y+
        BLO RSMLT
        BHI RSMGT
        DECA
        BRA RSM1
RSM5    LDA ,S
        CMPA 1,S
        BLO RSMLT
        BHI RSMGT
        LEAS 2,S
        LDD #0
        RTS
RSMLT   LEAS 2,S
        LDD #-1
        RTS
RSMGT   LEAS 2,S
        LDD #1
        RTS

; RCHSTR: znak B jako napis pod X
RCHSTR  STB 1,X
        LDB #1
        STB ,X
        RTS

; RCOPY(cel, napis, od, ile): stos 2 ile, 4 od, 6 napis, 8 cel
RCOPY   LDX 6,S
        LDY 8,S
        CLR ,Y
        LDD 4,S
        CMPD #1
        BGE RCP1
        LDD #1
RCP1    PSHS D          ; od; dalej: 4 ile
        LDB ,X
        CLRA
        SUBD ,S
        ADDD #1         ; dostepne
        BLE RCP9
        CMPD 4,S
        BLE RCP2
        LDD 4,S
        BLE RCP9
RCP2    STB ,Y+
        PSHS B
        LDD 1,S
        LEAX D,X
        PULS B
RCP3    LDA ,X+
        STA ,Y+
        DECB
        BNE RCP3
RCP9    LEAS 2,S
        RTS

; RPOS(szukany, napis) -> D: stos 2 napis, 4 szukany
RPOS    LDX 2,S
        LDY 4,S
        LDB ,Y
        BEQ RPS0
        LDA ,X
        SUBA ,Y
        BLO RPS0
        INCA
        LDB #1
        PSHS D          ; 0 ile pozycji, 1 i; 4 napis, 6 szukany
RPS1    LDX 4,S
        LDB 1,S
        ABX
        LDY 6,S
        LDB ,Y+
RPS2    LDA ,X+
        CMPA ,Y+
        BNE RPS3
        DECB
        BNE RPS2
        LDB 1,S
        CLRA
        LEAS 2,S
        RTS
RPS3    INC 1,S
        DEC ,S
        BNE RPS1
        LEAS 2,S
RPS0    LDD #0
        RTS

; RDELETE(var napis, od, ile): stos 2 ile, 4 od, 6 napis
RDELETE LDX 6,S
        LDD 4,S
        CMPD #1
        BLT RDL9
        PSHS D          ; od; 4 ile
        LDB ,X
        CLRA
        SUBD ,S
        ADDD #1
        BLE RDL8
        CMPD 4,S
        BLE RDL1
        LDD 4,S
        BLE RDL8
RDL1    PSHS B          ; 0 n, 1-2 od
        LDA ,X
        SUBA ,S
        STA ,X          ; nowa dlugosc
        PSHS A          ; 0 nowa, 1 n, 2-3 od
        LDD 2,S
        LEAY D,X        ; cel
        LDB 1,S
        CLRA
        LEAX D,Y        ; zrodlo
        LDA ,S
        SUBA 3,S
        INCA            ; ile przesunac
        BEQ RDL7
RDL2    LDB ,X+
        STB ,Y+
        DECA
        BNE RDL2
RDL7    LEAS 2,S
RDL8    LEAS 2,S
RDL9    RTS

; RAPPN: dolacz B znakow spod X do RSTMP (do 255)
RAPPN   TSTB
        BEQ RAP9
RAP1    LDA RSTMP
        CMPA #255
        BEQ RAP9
        INCA
        STA RSTMP
        PSHS B
        TFR A,B
        CLRA
        LDY #RSTMP
        LEAY D,Y
        LDA ,X+
        STA ,Y
        PULS B
        DECB
        BNE RAP1
RAP9    RTS

; RAPSP: dolacz D spacji do RSTMP
RAPSP   CMPD #0
        BLE RAS9
        PSHS D
        LDX #RSPC1
        LDB #1
        BSR RAPPN
        PULS D
        SUBD #1
        BRA RAPSP
RAS9    RTS
RSPC1   FCC " "

; RINSERT(napis, var cel, maks, od): stos 2 od, 4 maks, 6 cel, 8 napis
RINSERT CLR RSTMP
        LDX 6,S
        LDB ,X
        CLRA
        ADDD #1
        CMPD 2,S
        BLE RIN1
        LDD 2,S
        CMPD #1
        BGE RIN1
        LDD #1
RIN1    STD RTMPW       ; od (1..dlugosc+1)
        SUBD #1
        LEAX 1,X
        BSR RAPPN
        LDX 8,S
        LDB ,X+
        BSR RAPPN
        LDX 6,S
        LDB ,X
        CLRA
        ADDD #1
        SUBD RTMPW
        PSHS B
        LDD RTMPW
        LEAX D,X
        PULS B
        BSR RAPPN
        LDX #RSTMP
        LDY 6,S
        LDB 5,S
        JMP RSTRASG

; RSTR(liczba, szerokosc, var cel, maks): stos 2 maks, 4 cel, 6 szer, 8 liczba
RSTR    LDD 8,S
        JSR RITOA
        CLR RSTMP
        LDB RNUMS
        CLRA
        PSHS D
        LDD 8,S
        SUBD ,S++
        BSR RAPSP
        LDX #RNUMS+1
        LDB RNUMS
        JSR RAPPN
        LDX #RSTMP
        LDY 4,S
        LDB 3,S
        JMP RSTRASG

; RVAL(napis, var liczba, var kod): stos 2 kod, 4 liczba, 6 napis
RVAL    LDX 6,S
        LDB ,X+
RVA1    TSTB            ; spacje na poczatku
        BEQ RVA2
        LDA ,X
        CMPA #' '
        BNE RVA2
        LEAX 1,X
        DECB
        BRA RVA1
RVA2    JSR RATOI
        BCS RVAE
        TST RACNT
        BNE RVAE
        STD [4,S]
        LDD #0
        STD [2,S]
        RTS
RVAE    LDD #0
        STD [4,S]
        LDD RAPTR
        SUBD 6,S
        STD [2,S]
        RTS

; RUPCASE: B -> wielka litera
RUPCASE CMPB #'a'
        BLO RUP9
        CMPB #'z'
        BHI RUP9
        SUBB #$20
RUP9    CLRA
        RTS

; ---------------------------------------------------------------------
;  Pamiec
; ---------------------------------------------------------------------
; RMOVE: D bajtow z X do Y (od poczatku)
RMOVE   CMPD #0
        BEQ RMV9
        PSHS D
RMV1    LDA ,X+
        STA ,Y+
        LDD ,S
        SUBD #1
        STD ,S
        BNE RMV1
        LEAS 2,S
RMV9    RTS

; RMOVEP(zrodlo, cel, ile): Move z Pascala (obszary moga sie nakladac)
RMOVEP  LDD 2,S
        BLE RMV9
        LDX 6,S
        LDY 4,S
        CMPX 4,S
        BHS RMOVE
        LEAX D,X        ; od konca
        LEAY D,Y
        PSHS D
RMP1    LDA ,-X
        STA ,-Y
        LDD ,S
        SUBD #1
        STD ,S
        BNE RMP1
        LEAS 2,S
        RTS

; RFILL(adres, ile, wartosc): stos 2 wartosc, 4 ile, 6 adres
RFILL   LDX 6,S
        LDY 4,S
        BLE RFL9
        LDB 3,S
RFL1    STB ,X+
        LEAY -1,Y
        BNE RFL1
RFL9    RTS

; RNEW: D = rozmiar -> D = adres (pierwszy pasujacy blok listy wolnych,
;  inaczej z konca sterty)
RNEW    CMPD #4
        BHS RNW1
        LDD #4
RNW1    STD RTMPW
        LDX #RFREE
RNW2    LDY ,X
        BEQ RNW5
        LDD 2,Y
        SUBD RTMPW
        BLO RNW4
        CMPD #4
        BHS RNW3
        LDD ,Y          ; caly blok
        STD ,X
        TFR Y,D
        RTS
RNW3    STD 2,Y         ; reszta zostaje na liscie, przydzial z konca bloku
        LEAY D,Y
        TFR Y,D
        RTS
RNW4    TFR Y,X
        BRA RNW2
RNW5    LDD RHEAP
        ADDD RTMPW
        BCS RNWER
        PSHS D
        TFR S,D
        SUBD #512
        CMPD ,S
        BLO RNWER2
        PULS D
        LDX RHEAP
        STD RHEAP
        TFR X,D
        RTS
RNWER2  LEAS 2,S
RNWER   LDB #203
        JMP RERROR

; RDISPOS: X = adres, D = rozmiar
RDISPOS CMPX #0
        LBEQ RERPTR
        CMPD #4
        BHS RDS1
        LDD #4
RDS1    PSHS D
        TFR X,D
        ADDD ,S
        CMPD RHEAP
        BNE RDS2
        STX RHEAP       ; ostatni blok sterty: sterta maleje
        PULS D,PC
RDS2    PULS D
        STD 2,X
        LDD RFREE
        STD ,X
        STX RFREE
        RTS

; RMEMAV: D = wolna pamiec (koniec sterty + lista wolnych)
; RMAXAV: D = najwiekszy blok
RMEMAV  BSR RFREETOP
        LDX RFREE
RMA1    BEQ RMA9
        ADDD 2,X
        LDX ,X
        BRA RMA1
RMA9    RTS
RMAXAV  BSR RFREETOP
        LDX RFREE
RMX1    BEQ RMA9
        CMPD 2,X
        BHS RMX2
        LDD 2,X
RMX2    LDX ,X
        BRA RMX1
RFREETOP TFR S,D
        SUBD #512+2
        SUBD RHEAP
        BHS RFT1
        LDD #0
RFT1    RTS

; ---------------------------------------------------------------------
;  Zbiory (32 bajty)
; ---------------------------------------------------------------------
RBITS   FCB 1,2,4,8,16,32,64,128

RSETCLR LDB #32
RSZ1    CLR ,X+
        DECB
        BNE RSZ1
        RTS

; RSETINC: element D do zbioru X (poza 0..255 - pomijany)
RSETINC TSTA
        BNE RSI9
        TFR B,A
        LSRB
        LSRB
        LSRB
        ABX
        ANDA #7
        LDY #RBITS
        LDB A,Y
        ORB ,X
        STB ,X
RSI9    RTS

; RSETRNG: elementy D..Y do zbioru X
RSETRNG PSHS Y
RSR1    CMPD ,S
        BGT RSR9
        PSHS D,X
        BSR RSETINC
        PULS D,X
        ADDD #1
        BRA RSR1
RSR9    PULS Y,PC

; RSETIN: D = 1, gdy element D jest w zbiorze X
RSETIN  TSTA
        BNE RSN0
        TFR B,A
        LSRB
        LSRB
        LSRB
        ABX
        ANDA #7
        LDY #RBITS
        LDB A,Y
        ANDB ,X
        BEQ RSN0
        LDD #1
        RTS
RSN0    LDD #0
        RTS

; RSETOR / RSETAND / RSETSUB: zbior X := X + Y / X * Y / X - Y
RSETOR  LDB #32
RSO1    LDA ,Y+
        ORA ,X
        STA ,X+
        DECB
        BNE RSO1
        RTS
RSETAND LDB #32
RSN1    LDA ,Y+
        ANDA ,X
        STA ,X+
        DECB
        BNE RSN1
        RTS
RSETSUB LDB #32
RSU1    LDA ,Y+
        COMA
        ANDA ,X
        STA ,X+
        DECB
        BNE RSU1
        RTS

; RSETEQ: D = 1, gdy X = Y; RSETLE: D = 1, gdy X zawiera sie w Y
RSETEQ  LDB #32
RSE1    LDA ,X+
        CMPA ,Y+
        BNE RSN0
        DECB
        BNE RSE1
        LDD #1
        RTS
RSETLE  LDB #32
RSL1    LDA ,Y+
        COMA
        ANDA ,X+
        BNE RSN0
        DECB
        BNE RSL1
        LDD #1
        RTS

; ---------------------------------------------------------------------
;  Rozne
; ---------------------------------------------------------------------
; RRANDOM: D = losowa liczba 0..D-1 (D <= 0: 0)
RRANDOM CMPD #0
        BLE RRN0
        PSHS D
        BSR RRAND16
        ANDA #$7F
        PULS X
        JSR RUDIV
        TFR X,D
        RTS
RRN0    LDD #0
        RTS
; xorshift 16-bit (7, 9, 8)
RRAND16 LDD RSEED       ; x ^= x << 7
        LDX #7
        JSR RSHL
        EORA RSEED
        EORB RSEED+1
        STD RSEED
        LDX #9          ; x ^= x >> 9
        JSR RSHR
        EORA RSEED
        EORB RSEED+1
        STD RSEED
        TFR B,A         ; x ^= x << 8
        CLRB
        EORA RSEED
        EORB RSEED+1
        STD RSEED
        RTS

RRANDZ  LDA RTICKS      ; Randomize
        LDB RTICKS
        ADDD RSEED
        ADDD #$1234
        BNE RRZ1
        LDD #$ACE1
RRZ1    STD RSEED
        RTS

; RDELAY: czekaj D milisekund (dokladnosc 20 ms)
RDELAY  CMPD #0
        BLE RDY9
        ADDD #19
        LDX #20
        JSR RUDIV
RDY1    CMPD #0
        BEQ RDY9
        PSHS D
        LDA RTICKS
RDY2    CMPA RTICKS
        BEQ RDY2
        PULS D
        SUBD #1
        BRA RDY1
RDY9    RTS

; RPCOUNT: D = liczba argumentow programu
RPCOUNT LDX #RTBUF+1
        LDD #0
RPC1    LDA ,X+         ; A = znak, B = licznik
        BEQ RPC9
        CMPA #' '
        BEQ RPC1
        INCB
RPC2    LDA ,X+
        BEQ RPC9
        CMPA #' '
        BNE RPC2
        BRA RPC1
RPC9    CLRA
        RTS

; RPSTR(cel, n): n-ty argument programu; stos 2 n, 4 cel
RPSTR   LDY 4,S
        CLR ,Y
        LDX #RTBUF+1
        LDD 2,S
        BLE RPS9
        CMPD #127
        BHI RPS9
        PSHS B
RPA1    LDA ,X+         ; pomin spacje
        BEQ RPA8
        CMPA #' '
        BEQ RPA1
        DEC ,S
        BEQ RPA3
RPA2    LDA ,X+         ; pomin slowo
        BEQ RPA8
        CMPA #' '
        BNE RPA2
        BRA RPA1
RPA3    LDB #0          ; kopiuj slowo
        LEAY 1,Y
RPA4    STA ,Y+
        INCB
        LDA ,X+
        BEQ RPA5
        CMPA #' '
        BNE RPA4
RPA5    LDY 5,S
        STB ,Y
RPA8    LEAS 1,S
RPS9    RTS

; ekran (sekwencje ANSI)
RCLRSCR LDX #RANSICL
        JMP RWRSTR0
RCLREOL LDX #RANSIEL
        JMP RWRSTR0
RANSICL FCB 7,27
        FCC "[2J"
        FCB 27
        FCC "[H"
RANSIEL FCB 3,27
        FCC "[K"
; RGOTOXY(x, y): stos 2 y, 4 x
RGOTOXY LDB #27
        JSR RWRCH
        LDB #'['
        JSR RWRCH
        LDD 2,S
        BSR RWRNUM
        LDB #';'
        JSR RWRCH
        LDD 4,S
        BSR RWRNUM
        LDB #'H'
        JMP RWRCH
RWRNUM  LDX #0
        JMP RWRINT


; ---------------------------------------------------------------------
;  Zegar czasu rzeczywistego ($FF32: 1 = zatrzasnij, 2 = ustaw;
;  $FF33 s, $FF34 min, $FF35 godz, $FF36 dzien, $FF37 mies, $FF38-39 rok)
; ---------------------------------------------------------------------
RRTC    EQU $FF32
; GetDate(var r, m, d, dt): stos 2 dt, 4 d, 6 m, 8 r (adresy)
RGETD   LDA #1
        STA RRTC
        LDD RRTC+6
        STD [8,S]
        CLRA
        LDB RRTC+5
        STD [6,S]
        LDB RRTC+4
        STD [4,S]
        LDB RRTC+8
        STD [2,S]
        RTS
; GetTime(var g, m, s, s100): stos 2 s100, 4 s, 6 m, 8 g
RGETT   LDA #1
        STA RRTC
        CLRA
        LDB RRTC+3
        STD [8,S]
        LDB RRTC+2
        STD [6,S]
        LDB RRTC+1
        STD [4,S]
        CLRB
        STD [2,S]
        RTS
; SetDate(r, m, d): stos 2 d, 4 m, 6 r
RSETD   LDA #1
        STA RRTC
        LDD 6,S
        STD RRTC+6
        LDB 5,S
        STB RRTC+5
        LDB 3,S
        STB RRTC+4
        BRA RSETT9
; SetTime(g, m, s, s100): stos 2 s100, 4 s, 6 m, 8 g
RSETT   LDA #1
        STA RRTC
        LDB 9,S
        STB RRTC+3
        LDB 7,S
        STB RRTC+2
        LDB 5,S
        STB RRTC+1
RSETT9  LDA #2
        STA RRTC
        RTS
