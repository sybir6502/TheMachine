; =====================================================================
;  DEMO 6809 - grafika i muzyka Maszyny w jednym
; =====================================================================
;  Gwiazdy w trzech warstwach, kolorowe paski na sinusoidzie, teczowy
;  przewijany napis i wskazniki glosnosci; muzyka na trzech kanalach
;  ukladu zgodnego z AY-3-8912 (melodia, bas, perkusja z szumu)
;  odtwarzana w przerwaniu zegara 50 Hz. Ramka blyska w rytm stopy.
;
;  Start: maszyna disk create demo --boot sw/demo.asm
;         maszyna run --disk demo --video --sound   ->  w monitorze: B
;  Wyjscie: Q
;
;  Tryb obrazu 3: 160x200, 16 kolorow; obraz w oknie $8000.
;  Budzet: 40000 cykli na klatke (2 MHz / 50).
; =====================================================================
        INCLUDE "rom.inc"

SLOT2   EQU MMU+2
IRQV    EQU $0106       ; wektor IRQ w RAM (monitor)
SCR     EQU $8000
SCREND  EQU SCR+16000

NSTARS  EQU 24
STARY0  EQU 4           ; gwiazdy: wiersze 4..59
STARYN  EQU 56
BARY0   EQU 64          ; paski: wiersze 64..151
BARLN   EQU 88
BARH    EQU 11
SCRY    EQU 162         ; napis: wiersze 162..177
METY    EQU 184         ; wskazniki: 3 x 2 wiersze co 5
STEPLEN EQU 6           ; krok utworu = 6 klatek (125 uderzen/min)

        ORG $1000

; =====================================================================
;  Start i koniec
; =====================================================================
START   LDA SLOT2
        STA OLDSLOT
        LDA VPAGE
        STA SLOT2       ; obraz na stale w oknie $8000
        LDA #3
        STA VMODE
        CLR VBORDER
        CLR VCTRL
        LDX #SCR        ; czysty ekran
        LDD #0
ST1     STD ,X++
        CMPX #SCREND
        BLO ST1
        LDX #OLDC       ; paski: nic jeszcze nie narysowano
ST2     CLR ,X+
        CMPX #OLDC+BARLN
        BLO ST2
        JSR STARINIT
        LDX #TEXT
        STX TXTP
        CLR TXTCOL
        CLR TIME
        CLR OLDVA       ; wskazniki puste (ekran wyczyszczony)
        CLR OLDVB
        CLR OLDVC
        JSR MUSINIT
        ORCC #$10       ; przerwanie zegara -> muzyka
        LDX IRQV
        STX OLDIRQ
        LDX #MUSIRQ
        STX IRQV
        LDA #1
        STA TIMER
        ANDCC #$EF

; ---- petla glowna: jedna klatka ----
MAIN    LDA VSTAT       ; czekaj na nowa klatke
        BPL MAIN
        JSR STARS
        JSR BARS
        JSR SCROLL
        JSR METERS
        INC TIME
        JSR CHKC        ; Q - wyjscie
        BCC MAIN
        ANDA #$DF
        CMPA #'Q'
        BNE MAIN

        ORCC #$10       ; koniec: przerwania, dzwiek, obraz jak przed demem
        CLR TIMER
        LDX OLDIRQ
        STX IRQV
        JSR SNDOFF
        CLR VMODE
        CLR VBORDER
        LDA OLDSLOT
        STA SLOT2
        RTS

; =====================================================================
;  Gwiazdy: trzy predkosci (1, 2, 3 punkty na klatke), szybsze jasniejsze
; =====================================================================
STARINIT LDX #SX
        LDB #NSTARS
SI1     PSHS B
        JSR RAND
        CMPA #160
        BLO SI2
        SUBA #96
SI2     STA ,X          ; x
        JSR RANDY
        STA NSTARS,X    ; y
        PULS B
        PSHS B
        ANDB #3         ; predkosc 1..3
        BNE SI3
        INCB
SI3     STB 2*NSTARS,X
        PULS B
        LEAX 1,X
        DECB
        BNE SI1
        RTS

; RANDY: losowy wiersz gwiazd
RANDY   JSR RAND
        ANDA #63
        CMPA #STARYN
        BHS RANDY
        ADDA #STARY0
        RTS

STARS   LDX #SX
        LDA #NSTARS
        STA CNT
SR1     CLRA            ; zmaz
        JSR SETCOL
        LDA ,X
        LDB NSTARS,X
        JSR PSET
        LDA ,X          ; przesun w lewo
        SUBA 2*NSTARS,X
        BCC SR2
        ADDA #160       ; wyszla z lewej - wraca z prawej na innej wysokosci
        STA ,X
        JSR RANDY
        STA NSTARS,X
        LDA ,X
SR2     STA ,X
        LDB 2*NSTARS,X  ; kolor wg predkosci
        PSHS X
        LDX #STARCOL
        LDA B,X
        PULS X
        JSR SETCOL
        LDA ,X
        LDB NSTARS,X
        JSR PSET
        LEAX 1,X
        DEC CNT
        BNE SR1
        RTS

STARCOL FCB 0,8,7,15

; =====================================================================
;  Paski: najpierw tablica kolorow linii (NEWC), potem rysowanie tylko
;  tych linii, ktore zmienily sie od poprzedniej klatki (OLDC).
; =====================================================================
BARS    LDX #NEWC
BA1     CLR ,X+
        CMPX #NEWC+BARLN
        BLO BA1
        CLR CNT         ; numer paska 0..2
BA2     LDA CNT         ; faza = czas + pasek*21
        LDB #21
        MUL
        LDA TIME
        PSHS B
        ADDA ,S+
        ANDA #63
        LDX #SINTAB
        LDB A,X         ; wiersz paska 0..80
        LDX #NEWC
        ABX
        LDA CNT
        LDB #BARH
        MUL
        LDU #GRAD
        LEAU B,U
        LDB #BARH
BA3     LDA ,U+
        STA ,X+
        DECB
        BNE BA3
        INC CNT
        LDA CNT
        CMPA #3
        BLO BA2
        LDX #NEWC       ; porownaj i przerysuj zmienione linie
        LDU #OLDC
        CLRB
BA4     LDA ,X+
        CMPA ,U
        BEQ BA5
        STA ,U
        PSHS B,X,U
        ADDB #BARY0
        JSR HLINE
        PULS B,X,U
BA5     LEAU 1,U
        INCB
        CMPB #BARLN
        BLO BA4
        RTS

; kolory paskow (bajt = dwa punkty tego samego koloru)
GRAD    FCB $44,$44,$CC,$CC,$EE,$FF,$EE,$CC,$CC,$44,$44
        FCB $22,$22,$AA,$AA,$AA,$FF,$AA,$AA,$AA,$22,$22
        FCB $11,$11,$99,$99,$BB,$FF,$BB,$99,$99,$11,$11

; HLINE: linia B (0-199) w calosci wypelniona bajtem A.
;  PSHU D,X,Y zapisuje 6 bajtow jednym rozkazem (od konca linii w dol).
HLINE   PSHS A
        LDA #80
        MUL
        ADDD #SCR+80
        TFR D,U         ; U = koniec linii
        PULS A
        TFR A,B
        TFR D,X
        TFR D,Y
        PSHU D,X,Y
        PSHU D,X,Y
        PSHU D,X,Y
        PSHU D,X,Y
        PSHU D,X,Y
        PSHU D,X,Y
        PSHU D,X,Y
        PSHU D,X,Y
        PSHU D,X,Y
        PSHU D,X,Y
        PSHU D,X,Y
        PSHU D,X,Y
        PSHU D,X,Y
        STD ,--U        ; 13 x 6 + 2 = 80 bajtow
        RTS

; =====================================================================
;  Napis: 16 linii przesuwanych o bajt (2 punkty) w lewo; z prawej
;  dochodzi kolejna para kolumn znaku (czcionka 8x8, wiersz = 2 linie).
; =====================================================================
SCROLL  LDU #SCR+SCRY*80+1  ; U = zrodlo (bajt dalej niz cel)
        LDA #16
        STA SLINES
SC1
; PULU D,X,Y czyta 6 bajtow; zapis o bajt wczesniej (U juz przesuniete o 6)
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        PULU D,X,Y
        STD -7,U
        STX -5,U
        STY -3,U
        LDA ,U          ; 79. bajt
        STA -1,U
        LEAU 2,U        ; nastepna linia (ostatni bajt zostaje na nowa kolumne)
        DEC SLINES
        LBNE SC1
        ; nowa kolumna: znak *TXTP, para kolumn TXTCOL (0..3)
        LDX TXTP
        LDA ,X
        BNE SC3
        LDX #TEXT       ; koniec tekstu - od poczatku
        STX TXTP
        LDA ,X
SC3     SUBA #32
        LDB #8
        MUL
        ADDD #FONT
        STD GLYPH
        LDX #SCR+SCRY*80+79
        LDU #SCRCOL
        CLR CNT         ; wiersz znaku 0..7
SC4     LDY GLYPH
        LDA CNT
        LDB A,Y         ; wiersz znaku
        LDA TXTCOL      ; przesun do kolumn 2k, 2k+1
        ASLA
        BEQ SC6
SC5     LSRB
        DECA
        BNE SC5
SC6     STB BITS
        BSR SCPIX       ; dwie linie z tym samym wierszem znaku
        BSR SCPIX
        INC CNT
        LDA CNT
        CMPA #8
        BLO SC4
        INC TXTCOL      ; nastepna para kolumn
        LDA TXTCOL
        CMPA #4
        BLO SC9
        CLR TXTCOL
        LDX TXTP
        LEAX 1,X
        STX TXTP
SC9     RTS

; SCPIX: bajt (dwa punkty) dla jednej linii: kolor z SCRCOL, bity z BITS
SCPIX   LDA ,U+         ; kolor linii
        CLRB
        PSHS A
        LDA BITS
        BITA #1         ; lewy punkt
        BEQ SP1
        LDB ,S
        ASLB
        ASLB
        ASLB
        ASLB
SP1     BITA #2         ; prawy punkt
        BEQ SP2
        ORB ,S
SP2     LEAS 1,S
        STB ,X
        LEAX 80,X
        RTS

; tecza napisu: kolor kazdej z 16 linii
SCRCOL  FCB 14,14,15,15,11,11,9,9,13,13,12,12,4,4,6,6

; =====================================================================
;  Wskazniki glosnosci trzech kanalow. Dlugosc paska = glosnosc * 5 bajtow;
;  przy zmianie dorysowujemy lub zmazujemy tylko roznice.
; =====================================================================
METERS  LDA VOLA
        LDU #OLDVA
        LDB #METY
        LDX #$CC00      ; jasnoczerwony
        BSR METER
        LDA VOLB
        LDU #OLDVB
        LDB #METY+5
        LDX #$AA00      ; jasnozielony
        BSR METER
        LDA VOLC
        LDU #OLDVC
        LDB #METY+10
        LDX #$BB00      ; blekitny
; METER: A = glosnosc, U -> poprzednia glosnosc, B = wiersz, X = kolor (starszy bajt)
METER   CMPA ,U
        BEQ MT9
        PSHS A
        LDA ,U          ; dlugosci stara i nowa (w bajtach)
        STA MOLD
        PULS A
        STA ,U
        PSHS X
        PSHS B
        LDB #5
        MUL
        STB MNEW
        LDA MOLD
        LDB #5
        MUL
        STB MOLD
        PULS B          ; adres wiersza
        LDA #80
        MUL
        ADDD #SCR
        TFR D,U
        PULS D          ; A = kolor
        LDB MNEW
        CMPB MOLD
        BHS MT1
        CLRA            ; krotszy: zmaz od nowej do starej dlugosci
        LDB MNEW
        STB MFROM
        LDB MOLD
        BRA MT2
MT1     LDB MOLD        ; dluzszy: dorysuj od starej do nowej
        STB MFROM
        LDB MNEW
MT2     STB MTO
        LDB MFROM
        LEAU B,U        ; B < 128
        LDB MTO
        SUBB MFROM
        BEQ MT9
        STB MLEN
MT3     STA ,U          ; dwa wiersze
        STA 80,U
        LEAU 1,U
        DEC MLEN
        BNE MT3
MT9     RTS

; =====================================================================
;  Muzyka (w przerwaniu zegara 50 Hz)
;  Kanal A: melodia, B: bas, C: perkusja (stopa = ton opadajacy,
;  werbel i hi-hat = szum). Glosnosc wygaszana programowo co klatke.
; =====================================================================
MUSIRQ  LDA TIMER       ; odczyt kasuje zgloszenie
        JSR MUSIC
        RTI

; PSGW: rejestr A = wartosc B
PSGW    STA PSGSEL
        STB PSGDAT
        RTS

MUSINIT CLR STEP
        CLR ORDPOS
        CLR VOLA
        CLR VOLB
        CLR VOLC
        CLR KICK
        CLR FLASH
        LDA #1
        STA STEPCNT
        LDA #7
        LDB #$38        ; ton A, B, C; bez szumu
        BSR PSGW
        BRA WRVOL

SNDOFF  CLR VOLA
        CLR VOLB
        CLR VOLC
WRVOL   LDA #8
        LDB VOLA
        BSR PSGW
        INCA
        LDB VOLB
        BSR PSGW
        INCA
        LDB VOLC
        BRA PSGW

MUSIC   DEC STEPCNT
        BNE MU1
        LDA #STEPLEN
        STA STEPCNT
        BSR MSTEP
MU1     INC MFRAME      ; melodia gasnie co 2 klatki
        LDA MFRAME
        ANDA #1
        BNE MU2
        TST VOLA
        BEQ MU2
        DEC VOLA
MU2     TST VOLB        ; bas co klatke
        BEQ MU3
        DEC VOLB
MU3     LDA VOLC        ; perkusja szybko
        SUBA #2
        BCC MU4
        CLRA
MU4     STA VOLC
        TST KICK        ; stopa: ton coraz nizszy
        BEQ MU5
        DEC KICK
        LDD KPER
        ADDD #150
        STD KPER
        BSR KICKPER
MU5     TST FLASH       ; blysk ramki
        BEQ MU6
        DEC FLASH
        BNE MU6
        CLR VBORDER
MU6     BRA WRVOL

KICKPER LDA #4
        LDB KPER+1
        JSR PSGW
        LDA #5
        LDB KPER
        LBRA PSGW

; MSTEP: jeden krok utworu (szesnastka)
MSTEP   LDA ORDPOS      ; ktory wzor melodii
        LDX #ORDER
        LDA A,X
        LDX #MEL1
        TSTA
        BEQ MS1
        LDX #MEL2
MS1     LDB STEP
        LDA B,X
        BEQ MS2
        JSR NOTEPER
        STD TMPP
        LDA #0
        LDB TMPP+1
        JSR PSGW
        LDA #1
        LDB TMPP
        JSR PSGW
        LDA #13
        STA VOLA
MS2     LDX #BASS
        LDB STEP
        LDA B,X
        BEQ MS3
        JSR NOTEPER
        STD TMPP
        LDA #2
        LDB TMPP+1
        JSR PSGW
        LDA #3
        LDB TMPP
        JSR PSGW
        LDA #12
        STA VOLB
MS3     LDA STEP
        ANDA #15
        LDX #DRUMS
        LDA A,X
        STA DRUM
        BITA #1
        BEQ MS4
        LDA #7          ; stopa: ton na kanale C
        LDB #$38
        JSR PSGW
        LDD #600
        STD KPER
        JSR KICKPER
        LDA #5
        STA KICK
        LDA #15
        STA VOLC
        LDA #9          ; ramka blyska
        STA VBORDER
        LDA #3
        STA FLASH
        BRA MS6
MS4     LDA DRUM
        BITA #2
        BEQ MS5
        LDB #10         ; werbel: szum sredni
        BRA MS4A
MS5     BITA #4
        BEQ MS6
        LDB #1          ; hi-hat: szum wysoki
MS4A    LDA #6
        JSR PSGW
        LDA #7          ; szum zamiast tonu na kanale C
        LDB #$1C
        JSR PSGW
        CLR KICK
        LDA DRUM
        LDB #14
        BITA #2
        BNE MS4B
        LDB #8          ; hi-hat ciszej
MS4B    STB VOLC
MS6     INC STEP
        LDA STEP
        CMPA #64
        BLO MS7
        CLR STEP
        INC ORDPOS
        LDA ORDPOS
        CMPA #4
        BLO MS7
        CLR ORDPOS
MS7     RTS

; NOTEPER: kod nuty A (1..60) -> D = okres
NOTEPER DECA
        ASLA
        LDX #NOTES
        LDD A,X
        RTS

ORDER   FCB 0,0,1,1     ; kolejnosc wzorow melodii

; =====================================================================
;  Punkty w trybie 3 (jak w grze CEGIELKI)
; =====================================================================
SETCOL  ANDA #15
        STA COLLO
        ASLA
        ASLA
        ASLA
        ASLA
        STA COLHI
        RTS

; PSET: punkt A=x (0-159), B=y (0-199). Zachowuje rejestry.
PSET    PSHS D,X
        PSHS A
        LDA #80
        MUL
        ADDD #SCR
        TFR D,X
        PULS A
        LSRA
        LEAX A,X
        BCS PS1
        LDA ,X
        ANDA #$0F
        ORA COLHI
        STA ,X
        PULS D,X,PC
PS1     LDA ,X
        ANDA #$F0
        ORA COLLO
        STA ,X
        PULS D,X,PC

; RAND: liczba losowa w A (16-bitowy rejestr przesuwny)
RAND    LDD SEED
        LSRA
        RORB
        BCC RN1
        EORA #$B4
RN1     STD SEED
        TFR B,A
        RTS

; =====================================================================
;  Dane
; =====================================================================
TEXT    FCC "          MASZYNA 6809 PREZENTUJE...   DEMO GRAFIKI I DZWIEKU   "
        FCC "***   160 X 200 PUNKTOW W 16 KOLORACH   ***   "
        FCC "TRZY KANALY DZWIEKU W STYLU AY-3-8912   ***   "
        FCC "GWIAZDY, PASKI, PRZEWIJANY NAPIS I MUZYKA - "
        FCC "WSZYSTKO W ASEMBLERZE 6809 PRZY 2 MHZ   ***   "
        FCC "MUZYKA GRA W PRZERWANIU ZEGARA 50 HZ   ***   "
        FCC "POZDROWIENIA DLA WSZYSTKICH MILOSNIKOW 8 BITOW!   ***   "
        FCC "Q - WYJSCIE   ***   "
        FCB 0
SEED    FDB $ACE1
; Czcionka 8x8 dla znakow 32-95 (b0 = lewy punkt) z biblioteki font8x8 (licencja MIT)
FONT    FCB $00,$00,$00,$00,$00,$00,$00,$00  ; ' '
        FCB $18,$3C,$3C,$18,$18,$00,$18,$00  ; '!'
        FCB $36,$36,$00,$00,$00,$00,$00,$00  ; '"'
        FCB $36,$36,$7F,$36,$7F,$36,$36,$00  ; '#'
        FCB $0C,$3E,$03,$1E,$30,$1F,$0C,$00  ; '$'
        FCB $00,$63,$33,$18,$0C,$66,$63,$00  ; '%'
        FCB $1C,$36,$1C,$6E,$3B,$33,$6E,$00  ; '&'
        FCB $06,$06,$03,$00,$00,$00,$00,$00  ; "'"
        FCB $18,$0C,$06,$06,$06,$0C,$18,$00  ; '('
        FCB $06,$0C,$18,$18,$18,$0C,$06,$00  ; ')'
        FCB $00,$66,$3C,$FF,$3C,$66,$00,$00  ; '*'
        FCB $00,$0C,$0C,$3F,$0C,$0C,$00,$00  ; '+'
        FCB $00,$00,$00,$00,$00,$0C,$0C,$06  ; ','
        FCB $00,$00,$00,$3F,$00,$00,$00,$00  ; '-'
        FCB $00,$00,$00,$00,$00,$0C,$0C,$00  ; '.'
        FCB $60,$30,$18,$0C,$06,$03,$01,$00  ; '/'
        FCB $3E,$63,$73,$7B,$6F,$67,$3E,$00  ; '0'
        FCB $0C,$0E,$0C,$0C,$0C,$0C,$3F,$00  ; '1'
        FCB $1E,$33,$30,$1C,$06,$33,$3F,$00  ; '2'
        FCB $1E,$33,$30,$1C,$30,$33,$1E,$00  ; '3'
        FCB $38,$3C,$36,$33,$7F,$30,$78,$00  ; '4'
        FCB $3F,$03,$1F,$30,$30,$33,$1E,$00  ; '5'
        FCB $1C,$06,$03,$1F,$33,$33,$1E,$00  ; '6'
        FCB $3F,$33,$30,$18,$0C,$0C,$0C,$00  ; '7'
        FCB $1E,$33,$33,$1E,$33,$33,$1E,$00  ; '8'
        FCB $1E,$33,$33,$3E,$30,$18,$0E,$00  ; '9'
        FCB $00,$0C,$0C,$00,$00,$0C,$0C,$00  ; ':'
        FCB $00,$0C,$0C,$00,$00,$0C,$0C,$06  ; ';'
        FCB $18,$0C,$06,$03,$06,$0C,$18,$00  ; '<'
        FCB $00,$00,$3F,$00,$00,$3F,$00,$00  ; '='
        FCB $06,$0C,$18,$30,$18,$0C,$06,$00  ; '>'
        FCB $1E,$33,$30,$18,$0C,$00,$0C,$00  ; '?'
        FCB $3E,$63,$7B,$7B,$7B,$03,$1E,$00  ; '@'
        FCB $0C,$1E,$33,$33,$3F,$33,$33,$00  ; 'A'
        FCB $3F,$66,$66,$3E,$66,$66,$3F,$00  ; 'B'
        FCB $3C,$66,$03,$03,$03,$66,$3C,$00  ; 'C'
        FCB $1F,$36,$66,$66,$66,$36,$1F,$00  ; 'D'
        FCB $7F,$46,$16,$1E,$16,$46,$7F,$00  ; 'E'
        FCB $7F,$46,$16,$1E,$16,$06,$0F,$00  ; 'F'
        FCB $3C,$66,$03,$03,$73,$66,$7C,$00  ; 'G'
        FCB $33,$33,$33,$3F,$33,$33,$33,$00  ; 'H'
        FCB $1E,$0C,$0C,$0C,$0C,$0C,$1E,$00  ; 'I'
        FCB $78,$30,$30,$30,$33,$33,$1E,$00  ; 'J'
        FCB $67,$66,$36,$1E,$36,$66,$67,$00  ; 'K'
        FCB $0F,$06,$06,$06,$46,$66,$7F,$00  ; 'L'
        FCB $63,$77,$7F,$7F,$6B,$63,$63,$00  ; 'M'
        FCB $63,$67,$6F,$7B,$73,$63,$63,$00  ; 'N'
        FCB $1C,$36,$63,$63,$63,$36,$1C,$00  ; 'O'
        FCB $3F,$66,$66,$3E,$06,$06,$0F,$00  ; 'P'
        FCB $1E,$33,$33,$33,$3B,$1E,$38,$00  ; 'Q'
        FCB $3F,$66,$66,$3E,$36,$66,$67,$00  ; 'R'
        FCB $1E,$33,$07,$0E,$38,$33,$1E,$00  ; 'S'
        FCB $3F,$2D,$0C,$0C,$0C,$0C,$1E,$00  ; 'T'
        FCB $33,$33,$33,$33,$33,$33,$3F,$00  ; 'U'
        FCB $33,$33,$33,$33,$33,$1E,$0C,$00  ; 'V'
        FCB $63,$63,$63,$6B,$7F,$77,$63,$00  ; 'W'
        FCB $63,$63,$36,$1C,$1C,$36,$63,$00  ; 'X'
        FCB $33,$33,$33,$1E,$0C,$0C,$1E,$00  ; 'Y'
        FCB $7F,$63,$31,$18,$4C,$66,$7F,$00  ; 'Z'
        FCB $1E,$06,$06,$06,$06,$06,$1E,$00  ; '['
        FCB $03,$06,$0C,$18,$30,$60,$40,$00  ; '\\'
        FCB $1E,$18,$18,$18,$18,$18,$1E,$00  ; ']'
        FCB $08,$1C,$36,$63,$00,$00,$00,$00  ; '^'
        FCB $00,$00,$00,$00,$00,$00,$00,$FF  ; '_'
; Okresy nut dla generatora (125000/f): C2 .. B6, kod nuty = indeks+1
NOTES   FDB 1911,1804,1703,1607,1517,1432,1351,1276,1204,1136,1073,1012  ; oktawa 2
        FDB 956,902,851,804,758,716,676,638,602,568,536,506  ; oktawa 3
        FDB 478,451,426,402,379,358,338,319,301,284,268,253  ; oktawa 4
        FDB 239,225,213,201,190,179,169,159,150,142,134,127  ; oktawa 5
        FDB 119,113,106,100,95,89,84,80,75,71,67,63  ; oktawa 6
; Melodia, wzor 1 (64 kroki; 0 = pauza)
MEL1    FCB 34,0,37,0,41,0,0,39,0,37,0,0,34,0,0,0
        FCB 34,0,37,0,42,0,0,41,0,37,0,0,34,0,32,0
        FCB 32,0,37,0,41,0,0,44,0,41,0,0,37,0,0,0
        FCB 36,0,39,0,44,0,0,42,0,39,0,0,36,0,32,0
; Melodia, wzor 2
MEL2    FCB 41,0,0,46,0,0,44,0,41,0,0,39,0,37,0,0
        FCB 37,0,0,42,0,0,41,0,37,0,0,34,0,37,0,0
        FCB 41,0,0,44,0,0,49,0,44,0,0,41,0,39,0,0
        FCB 39,0,0,44,0,0,42,0,39,0,0,36,0,34,0,0
; Bas (wspolny dla obu wzorow)
BASS    FCB 10,0,22,0,10,0,22,0,10,0,22,0,10,0,22,0
        FCB 6,0,18,0,6,0,18,0,6,0,18,0,6,0,18,0
        FCB 13,0,25,0,13,0,25,0,13,0,25,0,13,0,25,0
        FCB 8,0,20,0,8,0,20,0,8,0,20,0,8,0,20,0
; Perkusja na takt: 1 stopa, 2 werbel, 4 hi-hat
DRUMS   FCB 1,0,4,0,2,0,4,0,1,0,1,4,2,0,4,4
; Sinus: 64 probki, 0..76 (pasek 11 linii miesci sie w 88)
SINTAB  FCB 38,42,45,49,53,56,59,62,65,67,70,72,73,74,75,76
        FCB 76,76,75,74,73,72,70,67,65,62,59,56,53,49,45,42
        FCB 38,34,31,27,23,20,17,14,11,9,6,4,3,2,1,0
        FCB 0,0,1,2,3,4,6,9,11,14,17,20,23,27,31,34

; =====================================================================
;  Zmienne
; =====================================================================
OLDSLOT RMB 1
OLDIRQ  RMB 2
TIME    RMB 1
CNT     RMB 1
SX      RMB 3*NSTARS    ; x, y, predkosc gwiazd
NEWC    RMB BARLN       ; kolory linii paskow: nowe
OLDC    RMB BARLN       ;  i narysowane
TXTP    RMB 2
TXTCOL  RMB 1
SLINES  RMB 1
GLYPH   RMB 2
BITS    RMB 1
COLLO   RMB 1
COLHI   RMB 1
OLDVA   RMB 1
OLDVB   RMB 1
OLDVC   RMB 1
MLEN    RMB 1
MOLD    RMB 1
MNEW    RMB 1
MFROM   RMB 1
MTO     RMB 1
; muzyka
STEP    RMB 1
STEPCNT RMB 1
ORDPOS  RMB 1
MFRAME  RMB 1
VOLA    RMB 1
VOLB    RMB 1
VOLC    RMB 1
DRUM    RMB 1
KICK    RMB 1
KPER    RMB 2
FLASH   RMB 1
TMPP    RMB 2
        END START
