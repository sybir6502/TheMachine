; =====================================================================
;  DEMO 6809 - grafika i muzyka Maszyny w jednym
; =====================================================================
;  Gwiazdy w trzech warstwach, kolorowe paski na sinusoidzie, teczowy
;  przewijany napis i wskazniki glosnosci; muzyka na trzech kanalach
;  ukladu zgodnego z AY-3-8912 - utwor "Nocny lot" (wlasna kompozycja
;  w klimacie elektroniki lat 80.): arpeggio, melodia z narastaniem
;  i vibrato, pulsujacy bas; odtwarzany w przerwaniu zegara 50 Hz.
;  Ramka rozblyskuje na poczatku kazdego taktu.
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
STEPLEN EQU 8           ; krok melodii i basu = 8 klatek (ok. 94 uderzenia/min)
ARPLEN  EQU 4           ; nowa nuta arpeggia co 4 klatki (80 ms)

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
;  Muzyka: "Nocny lot" (w przerwaniu zegara 50 Hz)
;  Kanal A: arpeggio z dzwiekow akordu (krotkie, "szarpniete" nuty).
;  Kanal B: melodia - glosnosc narasta jak pad syntezatora, po chwili
;           wchodzi vibrato, po koncu nuty dzwiek powoli wybrzmiewa.
;  Kanal C: bas - podstawa akordu osemkami, na przemian w dwoch oktawach.
; =====================================================================
MUSIRQ  LDA TIMER       ; odczyt kasuje zgloszenie
        JSR MUSIC
        RTI

; PSGW: rejestr A = wartosc B
PSGW    STA PSGSEL
        STB PSGDAT
        RTS

MUSINIT CLR STEP
        CLR BAR
        CLR ARPPOS
        CLR VOLA
        CLR VOLB
        CLR VOLC
        CLR LHOLD
        CLR FLASH
        LDA #1
        STA STEPCNT
        STA ARPCNT
        LDA #7
        LDB #$38        ; tony A, B, C; bez szumu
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

; NOTEPER: kod nuty A (1..60) -> D = okres
NOTEPER DECA
        ASLA
        LDX #NOTES
        LDD A,X
        RTS

MUSIC   DEC STEPCNT
        BNE MU1
        LDA #STEPLEN
        STA STEPCNT
        JSR MSTEP
MU1     DEC ARPCNT
        BNE MU2
        LDA #ARPLEN
        STA ARPCNT
        JSR ARPNEXT
MU2     INC MFRAME
        LDA VOLA        ; arpeggio: szybko gasnie do cichego tla
        CMPA #5
        BLS MU3
        DEC VOLA
MU3     LDA MFRAME      ; bas gasnie co 2 klatki
        ANDA #1
        BNE MU4
        TST VOLC
        BEQ MU4
        DEC VOLC
MU4     TST LHOLD       ; melodia: narastanie / wybrzmiewanie
        BEQ MU5
        LDA VOLB
        CMPA #13
        BHS MU6
        ADDA #2
        CMPA #13
        BLS MU4A
        LDA #13
MU4A    STA VOLB
        BRA MU6
MU5     LDA MFRAME      ; wybrzmiewanie: co 4 klatki ciszej (ok. 1 s)
        ANDA #3
        BNE MU6
        TST VOLB
        BEQ MU6
        DEC VOLB
MU6     INC LFRAMES     ; vibrato po 16 klatkach trzymania nuty
        LDA LFRAMES
        CMPA #16
        BLO MU7
        LDD LBASE       ; glebokosc = okres/128 (co najmniej 1)
        LSRA
        RORB
        LSRA
        RORB
        LSRA
        RORB
        LSRA
        RORB
        LSRA
        RORB
        LSRA
        RORB
        LSRA
        RORB
        TSTB
        BNE MU6V
        INCB
MU6V    STB VDEPTH
        LDA LFRAMES
        LSRA            ; jeden krok vibrato co 2 klatki
        ANDA #7
        LDX #VIB
        LDB A,X         ; -2..2
        BEQ MU6C
        BPL MU6A
        NEGB
        LDA VDEPTH
        MUL
        COMA            ; ujemne przesuniecie
        COMB
        ADDD #1
        BRA MU6B
MU6A    LDA VDEPTH
        MUL
MU6B    ADDD LBASE
        BRA MU6D
MU6C    LDD LBASE
MU6D    PSHS D
        LDA #2
        LDB 1,S
        JSR PSGW
        LDA #3
        LDB ,S
        JSR PSGW
        LEAS 2,S
MU7     TST FLASH       ; rozblysk ramki
        BEQ MU8
        DEC FLASH
        BNE MU8
        CLR VBORDER
MU8     JMP WRVOL

; ARPNEXT: kolejna nuta arpeggia z akordu biezacego taktu
ARPNEXT LDA ARPPOS
        INCA
        ANDA #15
        STA ARPPOS
        LDX #ARPPAT
        LDB A,X         ; ktory dzwiek akordu (0-3)
        LDA BAR
        ASLA
        ASLA
        PSHS B
        ADDA ,S+
        LDX #CHORDS
        LDA A,X
        JSR NOTEPER
        PSHS D
        LDA #0
        LDB 1,S
        JSR PSGW
        LDA #1
        LDB ,S
        JSR PSGW
        LEAS 2,S
        LDA #10
        STA VOLA
        RTS

; MSTEP: krok melodii i basu (szesnastka)
MSTEP   LDA BAR         ; melodia: LEAD[takt*16 + krok]
        LDB #16
        MUL
        ADDB STEP
        LDX #LEAD
        ABX
        LDA ,X
        BEQ MS1         ; cisza: wybrzmiewanie
        CMPA #255
        BEQ MS2         ; nuta trwa
        JSR NOTEPER     ; nowa nuta
        STD LBASE
        PSHS D
        LDA #2
        LDB 1,S
        JSR PSGW
        LDA #3
        LDB ,S
        JSR PSGW
        LEAS 2,S
        CLR LFRAMES
        LDA #1
        STA LHOLD
        LDA VOLB        ; legato: od biezacej glosnosci, lecz nie od zera
        CMPA #6
        BHS MS2
        LDA #6
        STA VOLB
        BRA MS2
MS1     CLR LHOLD
MS2     LDA STEP        ; bas: osemki, na przemian nisko i oktawe wyzej
        BITA #1
        BNE MS4
        LDX #BASSRT
        LDB BAR
        LDA B,X
        LDB STEP
        BITB #2
        BEQ MS3
        ADDA #12
MS3     JSR NOTEPER
        PSHS D
        LDA #4
        LDB 1,S
        JSR PSGW
        LDA #5
        LDB ,S
        JSR PSGW
        LEAS 2,S
        LDA #12
        STA VOLC
MS4     TST STEP        ; poczatek taktu: rozblysk ramki
        BNE MS5
        LDA #1
        STA VBORDER
        LDA #6
        STA FLASH
MS5     INC STEP
        LDA STEP
        CMPA #16
        BLO MS6
        CLR STEP
        INC BAR
        LDA BAR
        CMPA #8
        BLO MS6
        CLR BAR
MS6     RTS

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
        FCC "MUZYKA: NOCNY LOT - GRANA W PRZERWANIU ZEGARA 50 HZ   ***   "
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
; ---- "Nocny lot" (wlasna kompozycja) ----
; CHORDS: 4 nuty arpeggia na takt (kody nut: indeks w NOTES + 1)
CHORDS  FCB 27,30,34,39  ; Dm
        FCB 23,27,30,35  ; Bb
        FCB 20,23,27,32  ; Gm
        FCB 22,26,29,34  ; A
        FCB 27,30,34,39  ; Dm
        FCB 18,22,25,30  ; F
        FCB 25,29,32,37  ; C
        FCB 22,26,29,34  ; A
; BASSRT: podstawa basu w kazdym takcie
BASSRT  FCB 3,11,8,10,3,6,13,10
; LEAD: melodia, 16 krokow na takt; 0 = cisza, 255 = nuta trwa
LEAD    FCB 39,255,255,255,255,255,34,255,255,255,255,255,42,255,255,255  ; Dm
        FCB 41,255,255,255,39,255,255,255,255,255,255,255,0,0,0,0  ; Bb
        FCB 39,255,255,255,255,255,35,255,255,255,255,255,44,255,255,255  ; Gm
        FCB 42,255,255,255,41,255,255,255,38,255,255,255,255,255,255,255  ; A
        FCB 46,255,255,255,255,255,44,255,255,255,42,255,41,255,255,255  ; Dm
        FCB 42,255,255,255,255,255,255,255,37,255,255,255,255,255,255,255  ; F
        FCB 41,255,255,255,44,255,255,255,255,255,41,255,37,255,255,255  ; C
        FCB 38,255,255,255,255,255,255,255,41,255,255,255,255,255,255,0  ; A
; ARPPAT: kolejnosc dzwiekow arpeggia (0-3), 16 krokow
ARPPAT  FCB 0,1,2,3,2,1,2,3,0,2,1,3,2,3,1,2
; VIB: vibrato melodii (mnozone przez okres/64)
VIB     FCB 0,1,2,1,0,-1,-2,-1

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
STEP    RMB 1           ; krok w takcie 0-15
STEPCNT RMB 1
BAR     RMB 1           ; takt 0-7
ARPPOS  RMB 1
ARPCNT  RMB 1
MFRAME  RMB 1
VOLA    RMB 1           ; glosnosci kanalow
VOLB    RMB 1
VOLC    RMB 1
LHOLD   RMB 1           ; <>0: nuta melodii trwa
LBASE   RMB 2           ; okres nuty melodii (bez vibrato)
LFRAMES RMB 1           ; ile klatek trwa nuta
VDEPTH  RMB 1           ; glebokosc vibrato
FLASH   RMB 1
        END START
