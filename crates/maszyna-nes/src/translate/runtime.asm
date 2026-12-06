; =====================================================================
;  Biblioteka czasu wykonania gier NES przetłumaczonych na 6809
;  (wstawiana przez tłumacz maszyna-nes; parametry w {NAWIASACH})
; =====================================================================
;
;  Rejestry procesora 6502 w Maszynie:
;    A 6502  = A 6809 (w kodzie tłumaczonym), R_A (w interpreterze)
;    X, Y    = bajty R_X, R_Y (poprzedzone zerami R_XH, R_YH)
;    S       = U - $0101  (stos 6502 w $0100-$01FF, jak w NES)
;    P       = CC 6809: N, Z, V, C (w kodzie tłumaczonym), R_CC w interpreterze;
;              I w R_I i w karcie NES ($FF89), D w R_D
;  Pamięć NES: RAM $0000-$07FF pod tymi samymi adresami, PRG-ROM w oknie 2.

R_XH    EQU {RB}+$00
R_X     EQU {RB}+$01
R_YH    EQU {RB}+$02
R_Y     EQU {RB}+$03
R_A     EQU {RB}+$04
R_CC    EQU {RB}+$05
R_PC    EQU {RB}+$06
R_I     EQU {RB}+$08
R_D     EQU {RB}+$09
R_CYC   EQU {RB}+$0A
R_OPC   EQU {RB}+$0B
R_FP    EQU {RB}+$0C
R_EA    EQU {RB}+$0E
R_OP    EQU {RB}+$10
R_IOB   EQU {RB}+$11
R_T0    EQU {RB}+$12
R_T1    EQU {RB}+$14
R_IMODE EQU {RB}+$16
R_BM    EQU {RB}+$17
R_DYN   EQU {RB}+$18
R_PEND  EQU {RB}+$1A
R_LO    EQU {RB}+$1C
R_HI    EQU {RB}+$1E
R_MID   EQU {RB}+$20
R_KEY   EQU {RB}+$22
R_ICNT  EQU {RB}+$24
R_W2    EQU {RB}+$28
R_TMP   EQU {RB}+$29
R_VS    EQU {RB}+$30               ; kopia znacznika V (bit 1, układ CC)
R_IBUF  EQU {RB}+$32               ; 3 bajty rozkazu z granicy strony
STACK   EQU {STACK}

SYSCTL  EQU $FF00
EXITREG EQU $FF01
MMU2    EQU $FF0A
NPPU    EQU $FF80
NCFG    EQU $FF88
NIFL    EQU $FF89
NVEC    EQU $FF8A
NPEN    EQU $FF8C
NAPU    EQU $FFA0
TWIN    EQU $FE00
TSTEP   EQU $FEC0
TSTPC   EQU $FEE0

DTABPG  EQU {DTABPG}
DBNKPG  EQU {DBNKPG}
REVPG   EQU {REVPG}
BANK0PG EQU {BANK0PG}
PRGW2   EQU {PRGW2}
MMU3    EQU $FF0B
R_LKO   EQU {RB}+$38
R_SET   EQU {RB}+$3A
R_N     EQU {RB}+$3C
R_DA    EQU {RB}+$40               ; tryb dziesiętny: A, operand, C, znaczniki, pomocnicze
R_DM    EQU {RB}+$41
R_DC    EQU {RB}+$42
R_DF    EQU {RB}+$43
R_DT    EQU {RB}+$44
R_DS    EQU {RB}+$45

        ORG {RTBASE}

; ---------------------------------------------------------------------
;  Start gry: stan 6502 po włączeniu zasilania, skok pod wektor RESET
; ---------------------------------------------------------------------
RT_START
        LDS #STACK
        CLRA
        TFR A,DP
        LDX #R_XH
RTS1    CLR ,X+
        CMPX #R_XH+$40
        BNE RTS1
        LDA #PRGW2
        STA R_W2
        LDA #4
        STA R_I
        LDA #1
        STA NIFL
        LDU #$01FE              ; S = $FD
        TST TSTEP+7             ; sekwencja RESET: 7 cykli
        LDD #{RESET}
        STD R_PC
        JSR LOOKUP
        BEQ RTS2
        CLRA
        LDB #$50
        TFR B,CC
        JMP ,X
RTS2    CLRA
        LDB #$50
        TFR B,CC
        JMP I_ENTER

; ---------------------------------------------------------------------
;  LOOKUP: D = adres NES -> X = adres przetłumaczonego bloku (Z=1: brak).
;  Blok w banku (X >= $C000): włącza jego stronę w oknie 3. Niszczy A, B.
;  Tablice: 2 bajty adresu (4 strony) i 1 bajt banku (2 strony) na adres $8000-$FFFF.
; ---------------------------------------------------------------------
LOOKUP  CMPA #$80
        BLO LK_NONE
        ANDA #$7F
        STD R_LKO               ; przesunięcie od $8000
        ASLB
        ROLA                    ; D = 2*(adres-$8000), 0-$FFFE
        PSHS A
        LSRA
        LSRA
        LSRA
        LSRA
        LSRA
        LSRA
        ADDA #DTABPG
        STA MMU2
        PULS A
        ANDA #$3F
        ORA #$80
        TFR D,X
        LDX ,X
        CMPX #$C000
        BLO LK_FIX
        LDD R_LKO               ; bank: strona DBNKPG + przesunięcie/16K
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

;  Daleki skok do bloku w innym banku: za JSR strona (FCB) i adres (FDB).
;  Zachowuje wszystkie rejestry i znaczniki.
RT_FAR  PSHS CC,D,X
        LDX 5,S
        LDB ,X                  ; strona banku
        LDX 1,X                 ; adres celu – czytany przed przełączeniem banku
        STX 5,S
        STB MMU3
        PULS CC,D,X,PC

; ---------------------------------------------------------------------
;  Skoki dynamiczne
; ---------------------------------------------------------------------
;  RTS: zdejmij adres powrotu ze stosu 6502, +1, skocz
RT_RTS  PSHS CC,A
        PULU D                  ; A = młodszy, B = starszy
        EXG A,B
        ADDD #1
RT_DISP STD R_PC
        JSR LOOKUP
        BEQ RT_TOI
        PULS CC,A
        JMP ,X
RT_TOI  PULS CC,A
        JMP I_ENTER

;  JMP (wsk): adres wskaźnika NES w FDB za JSR (z błędem strony 6502)
RT_JMPI PSHS CC,A
        LDX 2,S
        LDX ,X
        STX R_T1
        LDD ,S                  ; przesuń CC, A na miejsce adresu powrotu
        STD 2,S
        LEAS 2,S
        LDB R_T1+1
        INCB
        LDA R_T1
        TFR D,X                 ; starszy bajt celu: (wsk & $FF00) | ((wsk+1) & $FF)
        JSR MAPRD
        LDA ,X
        STA R_T0
        LDX R_T1
        JSR MAPRD
        LDB ,X
        LDA R_T0
        BRA RT_DISP

;  RTI: P i PC ze stosu 6502
RT_RTI  PSHS A
        PULU B
        JSR P2CC
        STB R_TMP
        PULU D
        EXG A,B
        STD R_PC
        JSR LOOKUP
        BEQ RTI_I
        LDB R_TMP
        PULS A
        TFR B,CC
        JMP ,X
RTI_I   LDB R_TMP
        STB R_CC
        PULS A
        STA R_A
        LDB #1
        STB R_IMODE
        LDB TSTPC               ; RTI mogło odblokować IRQ – sprawdź przerwania jak 6502
        LBNE I_INT
        JMP I_LOOP

;  Wejście do interpretera pod adres NES zapisany za JSR (FDB); zachowuje A i CC
RT_GOINT
        PSHS CC,A
        LDX 2,S
        LDD ,X
        STD R_PC
        PULS CC,A
        LEAS 2,S
        JMP I_ENTER

;  Zatrzymanie (np. rozkaz KIL): adres NES za JSR
RT_HALT LDX ,S
        LDD ,X
        STD R_PC
        LDA #$EE
        STA EXITREG
RTH1    BRA RTH1

; ---------------------------------------------------------------------
;  Znaczniki: P (6502) <-> CC (6809)
; ---------------------------------------------------------------------
;  B = P -> B = obraz CC (z maskami I, F); ustawia R_I, R_D i znacznik I karty
P2CC    PSHS A
        CLRA
        BITB #$80
        BEQ P2C1
        ORA #$08
P2C1    BITB #$40
        BEQ P2C2
        ORA #$02
P2C2    BITB #$02
        BEQ P2C3
        ORA #$04
P2C3    BITB #$01
        BEQ P2C4
        ORA #$01
P2C4    ORA #$50
        STA R_TMP
        STA R_VS
        TFR B,A
        ANDA #$08
        STA R_D
        TFR B,A
        ANDA #$04
        STA R_I
        LSRA
        LSRA
        STA NIFL
        LDB R_TMP
        PULS A,PC

;  B = obraz CC -> B = P (bit 5 = 1, B = 0)
CC2P    PSHS A
        LDA #$20
        BITB #$08
        BEQ C2P1
        ORA #$80
C2P1    BITB #$02
        BEQ C2P2
        ORA #$40
C2P2    BITB #$04
        BEQ C2P3
        ORA #$02
C2P3    BITB #$01
        BEQ C2P4
        ORA #$01
C2P4    ORA R_I
        ORA R_D
        TFR A,B
        PULS A,PC

;  B = obraz CC z kodu tłumaczonego -> V wzięte z kopii R_VS
VFIX    ANDB #$FD
        PSHS B
        LDB R_VS
        ANDB #$02
        ORB ,S+
        RTS

;  PHP (kod tłumaczony): zachowuje A, CC
RT_PHP  PSHS CC
        LDB ,S
        JSR VFIX
        JSR CC2P
        ORB #$30
        STB ,-U
        PULS CC,PC

;  PLP
RT_PLP  PULU B
        JSR P2CC
        TFR B,CC
        RTS

;  BIT: B = M; N = M7, V = M6, Z = (A & M) = 0, C bez zmian
RT_BIT  PSHS CC
        STB R_BM
        LDB ,S
        ANDB #$F1
        TST R_BM
        BPL BIT1
        ORB #$08
BIT1    PSHS A
        LDA R_BM
        BITA #$40
        BEQ BIT2
        ORB #$02
BIT2    ANDA ,S
        BNE BIT3
        ORB #$04
BIT3    PULS A
        STB ,S
        STB R_VS
        PULS CC,PC

RT_SEI  PSHS CC,B
        LDB #4
        STB R_I
        LDB #1
        STB NIFL
        PULS CC,B,PC
RT_CLI  PSHS CC,B
        CLR R_I
        CLR NIFL
        PULS CC,B,PC
RT_SED  PSHS CC,B
        LDB #8
        STB R_D
        PULS CC,B,PC
RT_CLD  PSHS CC
        CLR R_D
        PULS CC,PC

;  ADC w trybie dziesiętnym (NMOS 6502): A = akumulator, B = operand, C = przeniesienie.
;  Wynik w A; Z z sumy binarnej, N i V z wyniku pośredniego, C dziesiętne.
RT_ADCD PSHS CC
        STA R_DA
        STB R_DM
        LDB ,S
        ANDB #1
        STB R_DC
        LDB ,S
        ANDB #$F0
        STB R_DF
        ADDA R_DM
        ADDA R_DC
        BNE ADC1
        LDB R_DF
        ORB #4
        STB R_DF
ADC1    LDA R_DA
        ANDA #$0F
        STA R_DT
        LDA R_DM
        ANDA #$0F
        ADDA R_DT
        ADDA R_DC
        CMPA #9
        BLS ADC2
        ADDA #6
        ANDA #$0F
        ADDA #$10
ADC2    STA R_DT
        CLRA
        LDB R_DA
        ANDB #$F0
        STD R_DS
        LDB R_DM
        ANDB #$F0
        ADDD R_DS
        STD R_DS
        LDB R_DT
        CLRA
        ADDD R_DS
        STD R_DS
        BITB #$80
        BEQ ADC3
        LDA R_DF
        ORA #8
        STA R_DF
ADC3    LDA R_DA
        EORA R_DM
        COMA
        STA R_DT
        LDA R_DA
        EORA R_DS+1
        ANDA R_DT
        BPL ADC4
        LDA R_DF
        ORA #2
        STA R_DF
ADC4    LDD R_DS
        CMPD #$00A0
        BLO ADC5
        ADDD #$0060
ADC5    CMPD #$0100
        BLO ADC6
        PSHS A
        LDA R_DF
        ORA #1
        STA R_DF
        PULS A
ADC6    TFR B,A
        LDB R_DF
        STB ,S
        PULS CC,PC

;  SBC w trybie dziesiętnym (NMOS 6502): A, B = operand, C = pożyczka (jak SBCA 6809).
;  Znaczniki jak przy odejmowaniu binarnym, wynik w A poprawiony dziesiętnie.
RT_SBCD PSHS CC
        STA R_DA
        STB R_DM
        LDB ,S
        ANDB #1
        STB R_DC
        LDB ,S
        TFR B,CC
        SBCA R_DM
        TFR CC,B
        STB ,S
        LDA R_DA
        ANDA #$0F
        LDB R_DM
        ANDB #$0F
        STB R_DT
        SUBA R_DT
        SUBA R_DC
        BPL SBD1
        SUBA #6
        ANDA #$0F
        SUBA #$10
SBD1    TFR A,B
        SEX
        STD R_DS
        CLRA
        LDB R_DA
        ANDB #$F0
        ADDD R_DS
        STD R_DS
        CLRA
        LDB R_DM
        ANDB #$F0
        PSHS D
        LDD R_DS
        SUBD ,S++
        BPL SBD2
        SUBD #$0060
SBD2    TFR B,A
        PULS CC,PC

;  ARR (nieudokumentowany): B = argument; A = (A & arg) >> 1 | C << 7
RT_ARR  PSHS CC
        STB R_BM
        ANDA R_BM
        LDB ,S
        TFR B,CC
        RORA
        LDB ,S
        ANDB #$F0
        TSTA
        BPL ARR1
        ORB #8
ARR1    TSTA
        BNE ARR2
        ORB #4
ARR2    BITA #$40
        BEQ ARR3
        ORB #1
ARR3    PSHS A
        ANDA #$60
        BEQ ARR4
        CMPA #$60
        BEQ ARR4
        ORB #2
ARR4    PULS A
        STB ,S
        STB R_VS
        PULS CC,PC

;  TSX: X = S, N i Z jak w 6502 (V, C bez zmian)
RT_TSX  PSHS CC
        STU R_T0
        LDB R_T0+1
        DECB
        STB R_X
        TFR CC,B
        EORB ,S
        ANDB #$0C
        EORB ,S
        STB ,S
        PULS CC,PC

;  TXS: U = $0101 + X (znaczniki bez zmian)
RT_TXS  PSHS CC,B,X
        LDB R_X
        LDX #$0101
        ABX
        TFR X,U
        PULS CC,B,X,PC

;  BRK: odłóż adres (FDB za JSR) i P|$30, ustaw I, skok pod wektor IRQ
RT_BRK  PSHS CC,A
        LDX 2,S
        LDD ,X
        STA ,-U
        STB ,-U
        LDB ,S
        JSR VFIX
        JSR CC2P
        ORB #$30
        STB ,-U
        LDB #4
        STB R_I
        LDB #1
        STB NIFL
        LDD ,S                  ; CC, A na miejsce adresu powrotu
        STD 2,S
        LEAS 2,S
        LDD #{IRQ}
        JMP RT_DISP

; ---------------------------------------------------------------------
;  Dostęp do pamięci NES pod adresem znanym dopiero w czasie działania
; ---------------------------------------------------------------------
;  MAPRD: X = adres NES -> X = wskaźnik bajtu do odczytu (rejestr urządzenia
;  odczytany do R_IOB). Zachowuje A, B, CC.
MAPRD   PSHS CC,D
        STX R_EA
        LDB R_EA
        LDX #RDMAP
        ABX
        LDA ,X
        CMPA #$FF
        BEQ MRD_IO
        LDB R_EA+1
        TFR D,X
        PULS CC,D,PC
MRD_IO  JSR IOSYNC
        LDX R_EA
        JSR IORD
        STB R_IOB
        LDX #R_IOB
        PULS CC,D,PC

;  MAPWR: X = adres NES, B = wartość. Zachowuje A, B, X, CC.
MAPWR   PSHS CC,D,X
        STX R_EA
        LDB R_EA
        LDX #WRMAP
        ABX
        LDA ,X
        CMPA #$FF
        BEQ MWR_IO
        LDB R_EA+1
        TFR D,X
        LDB 2,S
        STB ,X
        PULS CC,D,X,PC
MWR_IO  JSR IOSYNC
        LDX R_EA
        LDB 2,S
        JSR IOWR
        PULS CC,D,X,PC

;  W interpreterze: czas do ostatniego cyklu rozkazu przed dostępem do urządzenia
IOSYNC  TST R_IMODE
        BEQ IOS_D
        PSHS B,X
        LDB R_CYC
        DECB
        BEQ IOS1
        LDX #TSTEP
        LDB B,X
IOS1    LDB #1
        STB R_CYC
        PULS B,X,PC
IOS_D   PSHS D
        LDD R_DYN
        ADDD #1
        STD R_DYN
        PULS D,PC

{IO}
;  (zp),Y: B = zp -> X = wskaźnik operandu; IZY_RD dolicza cykl przy
;  przekroczeniu strony. Zachowują A i CC.
IZY_RD  PSHS CC,A
        JSR IZY_EA
        BCC IZYR1
        LDA #1
        STA NPEN
IZYR1   LDX R_T0
        JSR MAPRD
        PULS CC,A,PC
IZY_RDN PSHS CC,A
        JSR IZY_EA
        LDX R_T0
        JSR MAPRD
        PULS CC,A,PC
IZY_STA PSHS CC,D
        JSR IZY_EA
        LDX R_T0
        LDB 1,S
        JSR MAPWR
        PULS CC,D,PC
;  R_T0 = (zp) + Y, C = przekroczenie strony
IZY_EA  CLRA
        TFR D,X
        LDA ,X
        STA R_T0+1
        INCB
        CLRA
        TFR D,X
        LDA ,X
        LDB R_T0+1
        ADDB R_Y
        BCC IZE1
        INCA
        STD R_T0
        ORCC #1
        RTS
IZE1    STD R_T0
        ANDCC #$FE
        RTS

;  (zp,X): B = zp
IZX_RD  PSHS CC,A
        JSR IZX_EA
        LDX R_T0
        JSR MAPRD
        PULS CC,A,PC
IZX_STA PSHS CC,D
        JSR IZX_EA
        LDX R_T0
        LDB 1,S
        JSR MAPWR
        PULS CC,D,PC
IZX_EA  ADDB R_X
        CLRA
        TFR D,X
        LDA ,X
        STA R_T0+1
        INCB
        CLRA
        TFR D,X
        LDA ,X
        STA R_T0
        RTS

;  abs,X / abs,Y o zakresie wymagającym sprawdzenia: X = adres bazowy NES.
;  Wersje „P” doliczają cykl przy przekroczeniu strony.
ABX_RDP PSHS CC,D
        LDB R_X
        BRA ABRP
ABY_RDP PSHS CC,D
        LDB R_Y
ABRP    STX R_T0
        ABX
        TFR X,D
        CMPA R_T0
        BEQ ABRP1
        LDA #1
        STA NPEN
ABRP1   JSR MAPRD
        PULS CC,D,PC
ABX_RD  PSHS CC,D
        LDB R_X
        ABX
        JSR MAPRD
        PULS CC,D,PC
ABY_RD  PSHS CC,D
        LDB R_Y
        ABX
        JSR MAPRD
        PULS CC,D,PC
ABX_STA PSHS CC,D
        LDB R_X
        ABX
        LDB 1,S
        JSR MAPWR
        PULS CC,D,PC
ABY_STA PSHS CC,D
        LDB R_Y
        ABX
        LDB 1,S
        JSR MAPWR
        PULS CC,D,PC

; ---------------------------------------------------------------------
;  Tryb dokładny: karta wykryła przerwanie w oknie czasu segmentu.
;  Na stosie adres powrotu za rozkazem JSR >$FExx. Odszukaj adres NES
;  segmentu w tablicy odwrotnej i wykonaj go w interpreterze.
; ---------------------------------------------------------------------
PRECISE TFR CC,B                ; najpierw znaczniki – STA zmienia N, Z, V
        STA R_A
        ANDB #$0F
        ORB #$50
        JSR VFIX
        STB R_CC
        PULS X
        STX R_KEY
        JSR REVLOOK
        LDB #1
        STB R_IMODE
        LDB R_PEND
        LDX #TSTPC
        LDB B,X                 ; reszta cykli poprzedniego rozkazu + sprawdzenie przerwań
        LBNE I_INT
        JMP I_LOOP

;  Wyszukiwanie binarne R_KEY w tablicy odwrotnej -> R_PC, R_PEND.
;  Zestaw: 0 = kod stały, k+1 = bank k (strona w oknie 3).
;  Strona zestawu: klucze od $8000 (2N B), adresy NES od $8000+2N, zaległe cykle od $8000+4N.
REVLOOK CLRB
        LDX R_KEY
        CMPX #$C000
        BLO RVL0
        LDB MMU3
        SUBB #BANK0PG
        INCB
RVL0    STB R_SET
        TFR B,A
        ADDA #REVPG
        STA MMU2
        ASLB
        LDX #REVNT
        ABX
        LDD ,X
        STD R_N
        LDD #0
        STD R_LO
        LDD R_N
        SUBD #1
        STD R_HI
RVL1    LDD R_LO
        ADDD R_HI
        LSRA
        RORB
        STD R_MID
        ASLB
        ROLA
        ADDD #$8000
        TFR D,X
        LDD ,X
        CMPD R_KEY
        BEQ RVL4
        BLO RVL3
        LDD R_MID                ; klucz większy: hi = mid - 1
        BEQ RVL6
        SUBD #1
        STD R_HI
        BRA RVL2
RVL3    LDD R_MID                ; klucz mniejszy: lo = mid + 1
        ADDD #1
        STD R_LO
RVL2    LDD R_LO
        CMPD R_HI
        BLS RVL1
RVL6    LDA #$EF                 ; nie znaleziono – błąd tłumacza
        STA EXITREG
RVL5    BRA RVL5
RVL4    LDD R_MID
        ADDD R_N
        ASLB
        ROLA                    ; 2*(N+mid)
        ADDD #$8000
        TFR D,X
        LDD ,X
        STD R_PC
        LDD R_N
        ASLB
        ROLA
        ASLB
        ROLA                    ; 4N
        ADDD R_MID
        ADDD #$8000
        TFR D,X
        LDB ,X
        STB R_PEND
        LDA R_W2
        STA MMU2
        RTS

; ---------------------------------------------------------------------
;  Interpreter 6502 (tryb dokładny i kod nieprzetłumaczony)
; ---------------------------------------------------------------------
;  Wejście z kodu tłumaczonego: R_PC ustawiony, A i CC = stan 6502
I_ENTER TFR CC,B
        STA R_A
        ANDB #$0F
        ORB #$50
        JSR VFIX
        STB R_CC
        LDB #1
        STB R_IMODE
        JMP I_LOOP

;  Po rozkazie: jeśli PC jest początkiem przetłumaczonego bloku – wyjdź
I_NEXT  LDD R_PC
        JSR LOOKUP
        BEQ I_LOOP
        CLR R_IMODE
        LDA R_A
        LDB R_CC
        STB R_VS
        TFR B,CC
        JMP ,X

;  Pobranie i wykonanie jednego rozkazu
I_LOOP  LDD R_ICNT+2
        ADDD #1
        STD R_ICNT+2
        BCC IL0
        LDD R_ICNT
        ADDD #1
        STD R_ICNT
IL0     LDX R_PC
        LDB R_PC+1
        CMPB #$FE               ; rozkaz może przekraczać granicę strony (inne odwzorowanie)
        BHS IL_SLOW
        JSR MAPCODE
IL1     STX R_FP
        LDB ,X
        STB R_OPC
        LDX #ILEN
        ABX
        LDB ,X
        CLRA
        ADDD R_PC
        STD R_PC
        LDB R_OPC
        LDX #ICYC
        ABX
        LDB ,X
        STB R_CYC
        LDB R_OPC
        LDX #IHND
        ABX
        ABX
        JMP [,X]

;  rozkaz przy końcu strony: 3 bajty po jednym do R_IBUF
IL_SLOW LDY #R_IBUF
ILS1    PSHS X
        JSR CODEB
        STB ,Y+
        PULS X
        LEAX 1,X
        CMPY #R_IBUF+3
        BNE ILS1
        LDX #R_IBUF
        BRA IL1

;  X = adres NES kodu -> X = wskaźnik w Maszynie
MAPCODE PSHS D
        STX R_EA
        LDB R_EA
        LDX #RDMAP
        ABX
        LDA ,X
        CMPA #$FF
        LBEQ MCO_E
        LDB R_EA+1
        TFR D,X
        PULS D,PC

;  Koniec rozkazu: zgłoś cykle, przyjmij przerwanie
I_DONE  LDB R_CYC
        LDX #TSTPC
        LDB B,X
        BNE I_INT
        JMP I_NEXT

;  Przerwanie: B = stan z karty (b7 NMI, b6 IRQ)
I_INT   LDX #$FFFA
        BITB #$80
        BNE I_INT1
        LDX #$FFFE
I_INT1  STX R_T1
        LDD R_PC
        STA ,-U
        STB ,-U
        LDB R_CC
        JSR CC2P
        STB ,-U
        LDB #4
        STB R_I
        LDB #1
        STB NIFL
        LDX R_T1                ; wektor (bez synchronizacji czasu: ROM)
        JSR CODEB
        STB R_PC+1
        LDX R_T1
        LEAX 1,X
        JSR CODEB
        STB R_PC
        TST TSTEP+7             ; sekwencja przerwania: 7 cykli
        JMP I_LOOP              ; pierwszy rozkaz obsługi zanim 6502 znów sprawdzi przerwania

;  Wspólne końcówki rozkazów interpretera
;  scal znaczniki: B = nowe CC, R_TMP = maska znaczników ustawianych
I_MNZ   EORB R_CC
        ANDB #$0C
        EORB R_CC
        STB R_CC
        JMP I_DONE
I_MNZC  EORB R_CC
        ANDB #$0D
        EORB R_CC
        STB R_CC
        JMP I_DONE
I_MALL  EORB R_CC
        ANDB #$0F
        EORB R_CC
        STB R_CC
        JMP I_DONE
;  skok warunkowy wykonany: cel = PC + przesunięcie, +1 (+1 przy zmianie strony)
I_TAKE  LDX R_FP
        LDB 1,X
        SEX
        ADDD R_PC
        STD R_T0
        INC R_CYC
        LDA R_T0
        CMPA R_PC
        BEQ ITK1
        INC R_CYC
ITK1    LDD R_T0
        STD R_PC
        JMP I_DONE
I_KIL   LDA #$EE
        STA EXITREG
IKL1    BRA IKL1
