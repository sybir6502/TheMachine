;  IORD: X = adres Atari (rejestr układu, pusta szyna albo ROM systemu) -> B
IORD    PSHS A,X
        TFR X,D
        CMPA #$D8
        BHS IORD_OS
        CMPA #$D0
        BEQ IORD_G
        CMPA #$D1
        BEQ IORD_X
        CMPA #$D2
        BEQ IORD_K
        CMPA #$D3
        BEQ IORD_P
        CMPA #$D4
        BEQ IORD_A
        LDB #$FF
        PULS A,X,PC
IORD_G  ANDB #$1F
        LDX #AGTIA
        LDB B,X
        PULS A,X,PC
IORD_X  ANDB #$01
        LDX #AXPORT
        LDB B,X
        PULS A,X,PC
IORD_K  ANDB #$0F
        LDX #APOKEY
        LDB B,X
        PULS A,X,PC
IORD_P  ANDB #$03
        LDX #APIA
        LDB B,X
        PULS A,X,PC
IORD_A  ANDB #$0F
        LDX #AANTIC
        LDB B,X
        PULS A,X,PC
;  ROM systemu ($C000-$FFFF Atari) – strona OSPG włączana na chwilę w oknie 2
IORD_OS ANDA #$3F
        ORA #$80
        TFR D,X
        LDA #OSPG
        STA MMU2
        LDB ,X
        LDA R_W2
        STA MMU2
        PULS A,X,PC

;  IOWR: X = adres Atari, B = wartość (poza rejestrami układów: ignorowany)
IOWR    PSHS D,X
        TFR X,D
{WIOWR}        CMPA #$D0
        BEQ IOWR_G
        CMPA #$D2
        BEQ IOWR_K
        CMPA #$D3
        BEQ IOWR_P
        CMPA #$D4
        BEQ IOWR_A
        PULS D,X,PC
IOWR_G  ANDB #$1F
        LDX #AGTIA
        BRA IOWR_S
IOWR_K  ANDB #$0F
        LDX #APOKEY
        BRA IOWR_S
IOWR_P  ANDB #$03
        LDX #APIA
        BRA IOWR_S
IOWR_A  ANDB #$0F
        LDX #AANTIC
IOWR_S  ABX
        LDB 1,S
        STB ,X
        PULS D,X,PC


;  Kod poza oknami (ROM systemu): rozkaz pobierany bajt po bajcie
MCO_E   LEAS 4,S                ; D i adres powrotu z MAPCODE
        LDX R_EA
        JMP IL_SLOW

;  CODEB: X = adres Atari kodu -> B = bajt (bez synchronizacji czasu)
CODEB   CMPX #$C000
        BHS CODEB1
        LDB ,X
        RTS
CODEB1  JMP IORD

; ---------------------------------------------------------------------
;  Kod w RAM (pliki .xex): strona z kodem ma znacznik w GFLAGS (0 = zawartość
;  zgodna z tłumaczeniem). Zapis przez MAPWR do strony z kodem porównuje bajt
;  z oczekiwanym i prowadzi licznik niezgodnych bajtów kodu strony.
; ---------------------------------------------------------------------
R_CBANK EQU {RB}+$4E              ; bank kartridża w oknie ($FF: kartridż wyłączony)
R_GS    EQU {RB}+$4C
R_GE    EQU {RB}+$4D

;  wejście z MAPWR (ramka MAPWR: CC, A, B = wartość, X); A = strona Maszyny,
;  B = numer znacznika + 1
MWR_G   DECB
        STB R_GS
        LDB R_EA+1
        TFR D,X
        LDA ,X                  ; stara wartość
        LDB 2,S
        STB ,X
        CMPA 2,S
        BEQ MWG_X
        JSR GUPD
MWG_X   PULS CC,D,X,PC

;  A = stara, B = nowa wartość bajtu R_EA (strona ze znacznikiem R_GS)
GUPD    PSHS D
        LDA R_GS
        LSRA
        LSRA
        LSRA
        LSRA
        LSRA
        LSRA
        ADDA #GEXPPG
        STA MMU2
        LDA R_GS
        ANDA #$3F
        ORA #$80
        LDB R_EA+1
        TFR D,X
        LDB ,X
        STB R_GE                ; bajt oczekiwany
        LDA #GBITPG
        STA MMU2
        LDB R_GS
        LDA #32
        MUL
        ADDD #$8000
        TFR D,X
        LDB R_EA+1
        LSRB
        LSRB
        LSRB
        ABX
        LDA ,X                  ; mapa bajtów kodu
        LDB R_EA+1
        ANDB #7
        LDX #GBITS
        ABX
        ANDA ,X
        BEQ GU_X                ; to nie bajt kodu
        LDB R_GS
        CLRA
        ASLB
        ROLA
        ADDD #$9000
        TFR D,X                 ; licznik niezgodności
        LDA ,S
        CMPA R_GE
        BNE GU1
        LDD ,X                  ; był zgodny, jest inny
        ADDD #1
        STD ,X
        BRA GU2
GU1     LDA 1,S
        CMPA R_GE
        BNE GU_X
        LDD ,X                  ; był inny, jest zgodny
        SUBD #1
        STD ,X
GU2     LDD ,X
        BEQ GU3
        LDA #1
GU3     LDX #GFLAGS
        LDB R_GS
        ABX
        STA ,X
GU_X    LDA R_W2
        STA MMU2
        PULS D,PC
GBITS   FCB 1,2,4,8,16,32,64,128

; ---------------------------------------------------------------------
;  LOOKUP: D = adres 6502 -> X = adres przetłumaczonego bloku (Z=1: brak).
;  Blok w banku: włącza jego stronę w oknie 3. Niszczy A, B. Tablice na całe
;  64 KB: 2 bajty adresu (8 stron) i 1 bajt banku (4 strony). Strona kodu w RAM
;  niezgodna z tłumaczeniem – brak (wykona interpreter).
; ---------------------------------------------------------------------
LOOKUP  STD R_LKO
{WLOOKUP}        CMPA #$C0
        BHS LKA1
        TFR A,B
        LDX #CODEPG
        ABX
        LDB ,X
        BEQ LKA0
        LDX #GFLAGS-1
        ABX
        TST ,X
        BNE LK_NONE
LKA0    LDD R_LKO
LKA1    ASLB
        ROLA                    ; D = 2*adres (młodsze 16 bitów)
        PSHS A
        LDA R_LKO
        LSRA
        LSRA
        LSRA
        LSRA
        LSRA                    ; adres / 8K = strona tablicy adresów
        ADDA #DTABPG
        STA MMU2
        PULS A
        ANDA #$3F
        ORA #$80
        TFR D,X
        LDX ,X
        BEQ LK_FIX
        LDD R_LKO               ; strona tablicy banków: adres / 16K
        PSHS A
        LSRA
        LSRA
        LSRA
        LSRA
        LSRA
        LSRA
        ADDA #DBNKPG
        STA MMU2
        PULS A
        ANDA #$3F
        ORA #$80
        PSHS X
        TFR D,X
        LDB ,X
        STB MMU3
        PULS X
LK_FIX  LDA R_W2
        STA MMU2
        CMPX #0
        RTS
LK_NONE LDX #0
        RTS
{WROUT}
