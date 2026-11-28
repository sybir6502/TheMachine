; =====================================================================
;  CEGIELKI 6809 - gra: paletka, pilka i cegly do rozbicia
; =====================================================================
;  Sterowanie:  strzalki <- ->  (lub A / D)  - paletka
;               spacja                     - start, wyrzut pilki
;               Q                          - wyjscie
;
;  Grafika: tryb 3 (160x200, 16 kolorow), ekrany tytulowy i koncowy
;  w trybie tekstowym. W oknie (--video) ruch paletki czyta rejestr
;  stanu klawiszy KEYS ($FF50), wiec jest plynny; w terminalu kazde
;  nacisniecie strzalki przesuwa paletke o kilka punktow.
;
;  Dzwiek (uklad zgodny z AY-3-8912): odbicia od scian i paletki,
;  rozbite cegly (wyzej - wyzszy ton), utrata pilki, nowy poziom.
;
;  Start: maszyna disk create cegielki --boot sw/cegielki.asm
;         maszyna run --disk cegielki --video --sound   ->  w monitorze: B
; =====================================================================
        INCLUDE "rom.inc"

SLOT2   EQU MMU+2
SCR     EQU $8000       ; tu wlaczamy strone obrazu
SCREND  EQU SCR+16000
TATTRB  EQU SCR+$400    ; atrybuty w trybie tekstowym

; ---- plansza (wspolrzedne trybu 3: x 0-159, y 0-199) ----
TOPY    EQU 10          ; gorna sciana; wyzej punkty i zycia
MINX    EQU 1           ; najmniejsze x pilki
MAXX    EQU 157         ; najwieksze x pilki (pilka ma 2x2)
MINY    EQU TOPY+1
LOSTY   EQU 198         ; ponizej - pilka stracona
PADY    EQU 186         ; paletka
PADW    EQU 24
PADH    EQU 3
PADMAX  EQU 159-PADW    ; najwieksze x paletki
PADSPD  EQU 3           ; ruch paletki na klatke (stan klawiszy)
PADJMP  EQU 8           ; ruch na jedno nacisniecie (terminal)
BRX0    EQU 5           ; cegly: 10 kolumn po 15, 6 rzedow po 8
BRY0    EQU 30
BRW     EQU 14
BRH     EQU 6
BRCOLS  EQU 10
BRROWS  EQU 6
BRYEND  EQU BRY0+BRROWS*8
BRXEND  EQU BRX0+BRCOLS*15
NLEVELS EQU 4

C_WALL  EQU 8
C_PAD   EQU 14
C_BALL  EQU 15

        ORG $1000

; =====================================================================
;  Start i ekrany
; =====================================================================
START   LDA SLOT2
        STA OLDSLOT
        LDA VPAGE       ; strona obrazu na stale w oknie $8000
        STA SLOT2
        CLR VCTRL
        CLR VCURON
        LDD #0
        STD BEST
        CLR ESCST
        CLR JOYSEEN
        CLR OLDJOY
        JSR SNDINIT

TITLE   JSR SHOWTIT
TT1     JSR WAITFR
        JSR READKEY
        TST KQUIT
        LBNE QUIT
        TST KFIRE
        BEQ TT1

; ---- nowa gra ----
NEWGAME LDD #0
        STD SCORE
        LDA #3
        STA LIVES
        CLR LEVEL
        JSR NEWLEVEL

; ---- glowna petla: jedna klatka obrazu ----
GLOOP   JSR WAITFR
        JSR READKEY
        TST KQUIT
        BNE TITLE
        JSR MOVEPAD
        TST STUCK
        BEQ GL2
        JSR BALLOFF     ; pilka lezy na paletce
        JSR STICK
        JSR BALLON
        TST KFIRE
        BEQ GLOOP
        CLR STUCK       ; wyrzut: kierunek zalezy od numeru klatki
        LDA #1
        LDB VFRAMES
        LSRB
        BCC GL1
        NEGA
GL1     STA DX
        LDA #-2
        STA DY
        BRA GLOOP
GL2     JSR MOVBALL
        BCS LOST
        TST BRLEFT
        BNE GLOOP
        JSR SFXLVL
        INC LEVEL       ; plansza oczyszczona
        JSR NEWLEVEL
        BRA GLOOP

LOST    JSR SFXLOST
        DEC LIVES
        JSR DRAWHUD
        LDA LIVES
        BEQ GAMEOVR
        LDA #1
        STA STUCK
        BRA GLOOP

GAMEOVR LDD SCORE
        CMPD BEST
        BLS GO1
        STD BEST
GO1     JSR SHOWEND
GO2     JSR WAITFR
        JSR READKEY
        TST KQUIT
        BNE QUIT
        TST KFIRE
        BEQ GO2
        LBRA NEWGAME

QUIT    JSR SNDOFF
        CLR VMODE       ; obraz wylaczony, mapowanie jak przed gra
        CLR VBORDER
        LDA OLDSLOT
        STA SLOT2
        RTS             ; powrot do monitora

; WAITFR: czeka na nowa klatke (50 na sekunde)
WAITFR  LDA VSTAT
        BPL WAITFR
        RTS

; =====================================================================
;  Klawisze
;  KFIRE  - spacja nacisnieta w tej klatce
;  KQUIT  - Q
;  PULSE  - przesuniecie paletki z terminala (strzalki, A, D)
;  JOYV   - stan klawiszy z rejestru KEYS
; =====================================================================
READKEY CLR PULSE
        CLR KFIRE
        CLR KQUIT
RK1     JSR CHKC
        BCC RK9
        LDB ESCST
        BEQ RK4
        CMPB #1
        BNE RK3
        CLR ESCST       ; znak po ESC
        CMPA #'['
        BEQ RK2
        CMPA #'O'
        BNE RK4
RK2     LDB #2
        STB ESCST
        BRA RK1
RK3     CMPA #'0'       ; ESC [ ... : pomijamy parametry
        BLO RK3A
        CMPA #';'
        BLS RK1
RK3A    CLR ESCST
        CMPA #'D'
        BEQ RKL
        CMPA #'C'
        BEQ RKR
        BRA RK1
RK4     CMPA #27
        BNE RK5
        LDB #1
        STB ESCST
        BRA RK1
RK5     CMPA #' '
        BEQ RKS
        ANDA #$DF       ; wielkie litery
        CMPA #'Q'
        BEQ RKQ
        CMPA #'A'
        BEQ RKL
        CMPA #'D'
        BEQ RKR
        BRA RK1
RKL     LDA #-PADJMP
        STA PULSE
        BRA RK1
RKR     LDA #PADJMP
        STA PULSE
        BRA RK1
RKS     INC KFIRE
        BRA RK1
RKQ     INC KQUIT
        BRA RK1
RK9     LDA KEYS        ; stan klawiszy (okno)
        STA JOYV
        BEQ RK10
        STA JOYSEEN     ; okno dziala - strzalki z terminala pomijamy
RK10    LDA OLDJOY      ; spacja wcisnieta teraz, a nie w poprzedniej klatce
        COMA
        ANDA JOYV
        BITA #$10
        BEQ RK11
        INC KFIRE
RK11    LDA JOYV
        STA OLDJOY
        RTS

; =====================================================================
;  Paletka i pilka
; =====================================================================
MOVEPAD LDB PADX
        CLRA
        STD TMPW
        LDA JOYV
        BITA #1
        BEQ MP1
        LDD TMPW
        SUBD #PADSPD
        STD TMPW
        LDA JOYV
MP1     BITA #2
        BEQ MP2
        LDD TMPW
        ADDD #PADSPD
        STD TMPW
MP2     TST JOYSEEN
        BNE MP3
        LDB PULSE
        SEX
        ADDD TMPW
        STD TMPW
MP3     LDD TMPW
        CMPD #1
        BGE MP4
        LDD #1
MP4     CMPD #PADMAX
        BLE MP5
        LDD #PADMAX
MP5     CMPB PADX
        BEQ MP9
        PSHS B
        LDA #0          ; zmaz stara paletke, narysuj nowa
        JSR PADDRAW
        PULS B
        STB PADX
        LDA #C_PAD
        JSR PADDRAW
MP9     RTS

; PADDRAW: paletka w kolorze A
PADDRAW JSR SETCOL
        LDA PADX
        STA FX
        LDA #PADY
        STA FY
        LDA #PADW
        STA FW
        LDA #PADH
        STA FH
        JMP FILL

; STICK: pilka na srodku paletki
STICK   LDA PADX
        ADDA #PADW/2-1
        STA BX
        LDA #PADY-2
        STA BY
        RTS

BALLOFF LDA #0
        BRA BALLC
BALLON  LDA #C_BALL
BALLC   JSR SETCOL
        LDA BX
        STA FX
        LDA BY
        STA FY
        LDA #2
        STA FW
        STA FH
        JMP FILL

; MOVBALL: ruch pilki o jedna klatke. C=1, gdy pilka wypadla.
MOVBALL JSR BALLOFF
        LDA BX          ; --- x ---
        ADDA DX
        BEQ MB1         ; 0 lub "ujemne" (>= $F0): lewa sciana
        CMPA #$F0
        BHS MB1
        CMPA #MAXX
        BLS MB2
        LDA #MAXX       ; prawa sciana
        BRA MB1A
MB1     LDA #MINX
MB1A    NEG DX
        JSR SFXWALL
MB2     STA NX
        LDA BY          ; --- y ---
        ADDA DY
        CMPA #MINY
        BHS MB3
        LDA #MINY       ; gorna sciana
        NEG DY
        JSR SFXWALL
MB3     STA NY
        LDA NX          ; --- cegly: naroznik pilki od strony ruchu ---
        TST DX
        BMI MB4
        INCA
MB4     LDB NY
        TST DY
        BMI MB5
        INCB
MB5     JSR HITTEST
        BCC MB6
        NEG DY          ; odbicie, pilka zostaje na swojej wysokosci
        LDA BY
        STA NY
MB6     TST DY          ; --- paletka (tylko gdy pilka leci w dol) ---
        BMI MB8
        LDA NY
        INCA
        CMPA #PADY
        BLO MB8
        LDA NY
        CMPA #PADY+PADH-1
        BHI MB7
        LDA NX
        INCA
        CMPA PADX
        BLO MB7
        SUBA PADX       ; A = 0..PADW: miejsce uderzenia
        CMPA #PADW
        BHI MB7
        LDB #-1         ; strefa = A / 6  (0-3)
MB6A    INCB
        SUBA #6
        BPL MB6A
        CMPB #3
        BLS MB6B
        LDB #3
MB6B    LDX #ZONEDX
        LDA B,X
        STA DX
        NEG DY
        JSR SFXPAD
        LDA #PADY-2
        STA NY
        BRA MB8
MB7     LDA NY          ; minela paletke: czy wypadla?
        CMPA #LOSTY
        BLO MB8
        ORCC #1
        RTS
MB8     LDA NX
        STA BX
        LDA NY
        STA BY
        JSR BALLON
        ANDCC #$FE
        RTS

ZONEDX  FCB -2,-1,1,2

; =====================================================================
;  Dzwiek
;  Efekt: ton (lub szum) na jednym kanale, glosnosc z obwiedni \___
;  (sama wygasa). Pozostale kanaly sa wtedy wyciszane, bo obwiednia jest
;  wspolna dla wszystkich kanalow. Procedury SFX* zachowuja rejestry.
; =====================================================================
; PSGW: rejestr A = wartosc B
PSGW    STA PSGSEL
        STB PSGDAT
        RTS

; SNDINIT: tony A i B, szum na kanale C, wszystko wyciszone
SNDINIT LDA #7
        LDB #%00011100  ; ton A, ton B, szum C
        BSR PSGW
        LDA #6
        LDB #12         ; okres szumu
        BSR PSGW
; SNDOFF: cisza
SNDOFF  PSHS D
        LDA #8
        CLRB
        BSR PSGW
        INCA
        BSR PSGW
        INCA
        BSR PSGW
        PULS D,PC

; SFX: kanal FXCH, okres tonu FXPER, czas obwiedni FXLEN (starszy bajt okresu)
SFX     BSR SNDOFF
        LDA FXCH
        ASLA
        LDB FXPER+1
        BSR PSGW
        INCA
        LDB FXPER
        BSR PSGW
        LDA #11
        CLRB
        BSR PSGW
        INCA
        LDB FXLEN
        BSR PSGW
        LDA #13         ; obwiednia \___ od poczatku
        CLRB
        BSR PSGW
        LDA FXCH        ; glosnosc z obwiedni
        ADDA #8
        LDB #16
        BRA PSGW

; FXSET: X -> kanal, okres (2 B), czas -> FXCH, FXPER, FXLEN
FXSET   LDA ,X+
        STA FXCH
        LDD ,X++
        STD FXPER
        LDA ,X
        STA FXLEN
        RTS

SFXWALL PSHS D,X
        LDX #FXWALL
        BRA SFXGO
SFXPAD  PSHS D,X
        LDX #FXPAD
        BRA SFXGO
SFXLOST PSHS D,X
        LDX #FXLOST
        BRA SFXGO
SFXLVL  PSHS D,X
        LDX #FXLVL
SFXGO   BSR FXSET
        BSR SFX
        PULS D,X,PC

; SFXBRK: rozbita cegla - wyzszy rzad, wyzszy ton
SFXBRK  PSHS D,X
        LDX #FXBRK
        BSR FXSET
        LDA HROW        ; okres = 60 + 20*rzad (rzad 0 u gory = najwyzszy ton)
        LDB #20
        MUL
        ADDD #60
        STD FXPER
        BSR SFX
        PULS D,X,PC

;          kanal, okres, czas
FXWALL  FCB 0
        FDB 500
        FCB 1
FXPAD   FCB 0
        FDB 250
        FCB 2
FXBRK   FCB 1
        FDB 100
        FCB 2
FXLOST  FCB 2
        FDB 0
        FCB 24
FXLVL   FCB 1
        FDB 70
        FCB 12

; =====================================================================
;  Cegly
; =====================================================================
; HITTEST: punkt A=x, B=y. Jesli trafia w cegle - usuwa ja, dodaje punkty,
;  C=1. Inaczej C=0.
HITTEST CMPB #BRY0
        BLO HTNO
        CMPB #BRYEND
        BHS HTNO
        CMPA #BRX0
        BLO HTNO
        CMPA #BRXEND
        BHS HTNO
        SUBB #BRY0
        PSHS B
        ANDB #7
        CMPB #BRH
        PULS B
        BHS HTNO        ; szpara miedzy rzedami
        LSRB
        LSRB
        LSRB
        STB HROW
        SUBA #BRX0
        CLR HCOL
HT1     CMPA #15
        BLO HT2
        SUBA #15
        INC HCOL
        BRA HT1
HT2     CMPA #BRW
        BHS HTNO        ; szpara miedzy kolumnami
        LDA HROW
        LDB #BRCOLS
        MUL
        ADDB HCOL
        LDX #BRICKS
        ABX
        TST ,X
        BEQ HTNO
        CLR ,X          ; cegla rozbita
        DEC BRLEFT
        JSR SFXBRK
        LDA #0
        JSR SETCOL
        LDA HROW
        LDB HCOL
        JSR BRICKXY
        JSR FILL
        LDA #BRROWS     ; punkty: 10 * (6 - rzad)
        SUBA HROW
        LDB #10
        MUL
        ADDD SCORE
        STD SCORE
        JSR DRAWSCO
        ORCC #1
        RTS
HTNO    ANDCC #$FE
        RTS

; BRICKXY: A=rzad, B=kolumna -> FX, FY, FW, FH cegly
BRICKXY PSHS A
        LDA #15
        MUL
        ADDB #BRX0
        STB FX
        PULS A
        LDB #8
        MUL
        ADDB #BRY0
        STB FY
        LDA #BRW
        STA FW
        LDA #BRH
        STA FH
        RTS

; LOADLVL: wzor poziomu LEVEL (mod NLEVELS) -> BRICKS, BRLEFT
LOADLVL LDA LEVEL
LL0     CMPA #NLEVELS
        BLO LL0A
        SUBA #NLEVELS
        BRA LL0
LL0A    LDB #BRROWS*2
        MUL
        LDX #LEVELS
        ABX
        LDU #BRICKS
        CLR BRLEFT
        CLR LROW
LL1     LDD ,X++
        STD LBITS
        LDA #BRCOLS
        STA LCOL
LL2     LDA LBITS       ; bit 9 = lewa kolumna
        BITA #$02
        BEQ LL3
        PSHS X
        LDX #ROWCOL
        LDB LROW
        LDA B,X
        PULS X
        INC BRLEFT
        BRA LL4
LL3     CLRA
LL4     STA ,U+
        ASL LBITS+1
        ROL LBITS
        DEC LCOL
        BNE LL2
        INC LROW
        LDA LROW
        CMPA #BRROWS
        BLO LL1
        RTS

; DRAWBR: rysuje wszystkie cegly
DRAWBR  CLR LROW
DB1     CLR LCOL
DB2     LDA LROW
        LDB #BRCOLS
        MUL
        ADDB LCOL
        LDX #BRICKS
        ABX
        LDA ,X
        BEQ DB3
        JSR SETCOL
        LDA LROW
        LDB LCOL
        JSR BRICKXY
        JSR FILL
DB3     INC LCOL
        LDA LCOL
        CMPA #BRCOLS
        BLO DB2
        INC LROW
        LDA LROW
        CMPA #BRROWS
        BLO DB1
        RTS

; NEWLEVEL: plansza poziomu LEVEL od nowa
NEWLEVEL LDA #3
        STA VMODE
        LDA #1
        STA VBORDER
        JSR GCLEAR
        LDA #C_WALL     ; sciany: gora, lewa, prawa
        JSR SETCOL
        CLR FX
        LDA #TOPY
        STA FY
        LDA #160
        STA FW
        LDA #1
        STA FH
        JSR FILL
        LDA #1
        STA FW
        LDA #200-TOPY
        STA FH
        JSR FILL
        LDA #159
        STA FX
        JSR FILL
        JSR LOADLVL
        JSR DRAWBR
        LDA #(160-PADW)/2
        STA PADX
        LDA #C_PAD
        JSR PADDRAW
        LDA #1
        STA STUCK
        JSR STICK
        JSR DRAWHUD
        RTS

; =====================================================================
;  Punkty, zycia i poziom (u gory ekranu)
; =====================================================================
DRAWHUD LDA #0          ; wyczysc pasek
        JSR SETCOL
        CLR FX
        CLR FY
        LDA #160
        STA FW
        LDA #TOPY
        STA FH
        JSR FILL
        JSR DRAWSCO
        LDA #3
        STA GY
        LDA #11         ; numer poziomu na srodku
        JSR SETCOL
        LDA #78
        STA GX
        LDA LEVEL
        INCA
        JSR DRAWDIG
        LDA #C_PAD      ; zycia jako male paletki
        JSR SETCOL
        LDA #4
        STA FY
        LDA #5
        STA FW
        LDA #2
        STA FH
        LDA #153
        STA FX
        LDB LIVES
        BEQ DH9
DH1     PSHS B
        JSR FILL
        LDA FX
        SUBA #7
        STA FX
        PULS B
        DECB
        BNE DH1
DH9     RTS

; DRAWSCO: tylko punkty (szybko - po kazdej rozbitej cegle)
DRAWSCO LDA #0
        JSR SETCOL
        LDA #2
        STA FX
        LDA #3
        STA FY
        LDA #20
        STA FW
        LDA #5
        STA FH
        JSR FILL
        LDA #C_BALL
        JSR SETCOL
        LDA #2
        STA GX
        LDA #3
        STA GY
        LDD SCORE
        JMP DRAWNUM

; DRAWNUM: D jako 5 cyfr od GX, GY
DRAWNUM JSR DEC5
        LDX #DIGBUF
        LDB #5
DN1     PSHS B,X
        LDA ,X
        JSR DRAWDIG
        LDA GX
        ADDA #4
        STA GX
        PULS B,X
        LEAX 1,X
        DECB
        BNE DN1
        RTS

; DRAWDIG: cyfra A (0-9, czcionka 3x5) w GX, GY
DRAWDIG CMPA #9
        BLS DD0
        LDA #9
DD0     LDB #5
        MUL
        LDX #DIGF
        ABX
        LDB GY
        LDA #5
        STA GCNT
DD1     LDA ,X+
        STA GBITS
        LDA GX
        PSHS A
DD2     ASL GBITS
        BCC DD3
        JSR PSET
DD3     INCA
        TST GBITS
        BNE DD2
        PULS A
        INCB
        DEC GCNT
        BNE DD1
        RTS

; DEC5: D -> DIGBUF (5 cyfr)
DEC5    LDX #P10TAB
        LDU #DIGBUF
DC1     CLR ,U
DC2     CMPD ,X
        BLO DC3
        SUBD ,X
        INC ,U
        BRA DC2
DC3     LEAU 1,U
        LEAX 2,X
        CMPX #P10TAB+10
        BNE DC1
        RTS

; =====================================================================
;  Rysowanie w trybie 3 (strona obrazu w oknie SCR)
; =====================================================================
; SETCOL: kolor A (0-15) dla PSET/FILL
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
        LDA ,X          ; punkt parzysty: starsza tetrada
        ANDA #$0F
        ORA COLHI
        STA ,X
        PULS D,X,PC
PS1     LDA ,X          ; punkt nieparzysty: mlodsza tetrada
        ANDA #$F0
        ORA COLLO
        STA ,X
        PULS D,X,PC

; FILL: prostokat FX, FY, FW, FH w kolorze z SETCOL
FILL    LDA FH
        STA FCH
        LDB FY
FL1     LDA FW
        STA FCW
        LDA FX
FL2     JSR PSET
        INCA
        DEC FCW
        BNE FL2
        INCB
        DEC FCH
        BNE FL1
        RTS

; GCLEAR: czysci obraz
GCLEAR  LDX #SCR
        LDD #0
GCL1    STD ,X++
        CMPX #SCREND
        BLO GCL1
        RTS

; =====================================================================
;  Tryb tekstowy: ekran tytulowy i koniec gry
; =====================================================================
; TXTCLR: tekst wyczyszczony atrybutem A
TXTCLR  LDX #SCR
        LDB #' '
TC1     STB ,X
        STA $400,X
        LEAX 1,X
        CMPX #SCR+1000
        BLO TC1
        RTS

; TXTAT: napis X w kolumnie A, wierszu B, atrybut TATR
TXTAT   PSHS A
        LDA #40
        MUL
        ADDB ,S+
        ADCA #0
        ADDD #SCR
        TFR D,U
TA1     LDA ,X+
        BEQ TA2
        STA ,U
        LDA TATR
        STA $400,U
        LEAU 1,U
        BRA TA1
TA2     RTS

; SHOWTXT: lista (kolumna, wiersz, atrybut, napis...0), zakonczona $FF
SHOWTXT LDA ,X+
        CMPA #$FF
        BEQ ST9
        LDB ,X+
        PSHS A
        LDA ,X+
        STA TATR
        PULS A
        JSR TXTAT
        BRA SHOWTXT
ST9     RTS

SHOWTIT LDA #1
        STA VMODE
        LDA #1
        STA VBORDER
        LDA #$17        ; jasnoszary na granatowym
        JSR TXTCLR
        LDX #TITTXT
        JSR SHOWTXT
        LDA #$1F        ; rekord
        STA TATR
        LDA #20
        STA TCOL
        LDA #18
        STA TROW
        LDD BEST
        JSR DEC5
        JMP TITNUM

; TITNUM/ENDNUM: wypisuje DIGBUF w kolumnie TCOL, wierszu TROW
TITNUM  LDX #DIGBUF
        LDU #NUMSTR
        LDB #5
TI1     LDA ,X+
        ADDA #'0'
        STA ,U+
        DECB
        BNE TI1
        CLR ,U
        LDX #NUMSTR
        LDA TCOL
        LDB TROW
        JMP TXTAT

SHOWEND LDA #1
        STA VMODE
        LDA #4
        STA VBORDER
        LDA #$47        ; jasnoszary na czerwonym
        JSR TXTCLR
        LDX #ENDTXT
        JSR SHOWTXT
        LDA #$4F
        STA TATR
        LDD SCORE
        LDA #22
        STA TCOL
        LDA #10
        STA TROW
        LDD SCORE
        JSR DEC5
        JSR TITNUM
        LDA #22
        STA TCOL
        LDA #12
        STA TROW
        LDD BEST
        JSR DEC5
        JMP TITNUM

; =====================================================================
;  Dane stale
; =====================================================================
; Wzory poziomow: 6 rzedow po 10 bitow (bit 9 = lewa kolumna)
LEVELS  FDB $3FF,$3FF,$3FF,$3FF,$3FF,$3FF       ; mur
        FDB $2AA,$155,$2AA,$155,$2AA,$155       ; szachownica
        FDB $030,$078,$0FC,$1FE,$0FC,$078       ; romb
        FDB $3FF,$201,$279,$279,$201,$3FF       ; ramka z wyspa
; Kolory rzedow (od gory)
ROWCOL  FCB 12,14,10,11,9,13
; Cyfry 3x5 (b7 = lewy punkt)
DIGF    FCB $E0,$A0,$A0,$A0,$E0         ; 0
        FCB $40,$C0,$40,$40,$E0         ; 1
        FCB $E0,$20,$E0,$80,$E0         ; 2
        FCB $E0,$20,$E0,$20,$E0         ; 3
        FCB $A0,$A0,$E0,$20,$20         ; 4
        FCB $E0,$80,$E0,$20,$E0         ; 5
        FCB $E0,$80,$E0,$A0,$E0         ; 6
        FCB $E0,$20,$40,$40,$40         ; 7
        FCB $E0,$A0,$E0,$A0,$E0         ; 8
        FCB $E0,$A0,$E0,$20,$E0         ; 9
P10TAB  FDB 10000,1000,100,10,1

; Teksty: kolumna, wiersz, atrybut, napis, 0
TITTXT  FCB 13,3,$1E
        FCC "C E G I E L K I"
        FCB 0
        FCB 17,5,$1B
        FCC "6 8 0 9"
        FCB 0
        FCB 5,8,$17
        FCC "Rozbij pilka wszystkie cegly,"
        FCB 0
        FCB 5,9,$17
        FCC "odbijajac ja paletka."
        FCB 0
        FCB 5,12,$1F
        FCC "<- ->  lub A D   paletka"
        FCB 0
        FCB 5,13,$1F
        FCC "spacja           wyrzut pilki"
        FCB 0
        FCB 5,14,$1F
        FCC "Q                wyjscie"
        FCB 0
        FCB 12,18,$17
        FCC "Rekord:"
        FCB 0
        FCB 7,22,$1E
        FCC "Nacisnij SPACJE, aby zaczac"
        FCB 0
        FCB $FF

ENDTXT  FCB 14,5,$4E
        FCC "KONIEC GRY"
        FCB 0
        FCB 13,10,$47
        FCC "Wynik:"
        FCB 0
        FCB 13,12,$47
        FCC "Rekord:"
        FCB 0
        FCB 5,18,$4F
        FCC "SPACJA - jeszcze raz, Q - wyjscie"
        FCB 0
        FCB $FF

; =====================================================================
;  Zmienne
; =====================================================================
OLDSLOT RMB 1
SCORE   RMB 2
BEST    RMB 2
LIVES   RMB 1
LEVEL   RMB 1
STUCK   RMB 1           ; <>0: pilka lezy na paletce
PADX    RMB 1
BX      RMB 1
BY      RMB 1
DX      RMB 1           ; predkosc pilki (ze znakiem)
DY      RMB 1
NX      RMB 1
NY      RMB 1
BRICKS  RMB BRCOLS*BRROWS ; kolor cegly lub 0
BRLEFT  RMB 1
HROW    RMB 1
HCOL    RMB 1
LROW    RMB 1
LCOL    RMB 1
LBITS   RMB 2
KFIRE   RMB 1
KQUIT   RMB 1
PULSE   RMB 1
ESCST   RMB 1
JOYV    RMB 1
OLDJOY  RMB 1
JOYSEEN RMB 1
TMPW    RMB 2
COLLO   RMB 1
COLHI   RMB 1
FX      RMB 1
FY      RMB 1
FW      RMB 1
FH      RMB 1
FCW     RMB 1
FCH     RMB 1
GX      RMB 1
GY      RMB 1
GCNT    RMB 1
GBITS   RMB 1
DIGBUF  RMB 5
NUMSTR  RMB 6
TATR    RMB 1
TCOL    RMB 1
TROW    RMB 1
FXCH    RMB 1
FXPER   RMB 2
FXLEN   RMB 1
        END START
