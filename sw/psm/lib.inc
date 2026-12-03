; =====================================================================
;  PS/M - wspolne procedury programow .COM (dolaczac za kodem programu)
; =====================================================================
;  PCH    znak A na ekran            PSTR   napis X (zakonczony 0)
;  NEWL   nowa linia                 PSTRW  napis X dopelniony spacjami do B znakow
;  PDEC   liczba D bez znaku         PDECN  to samo, wyrownane do PDW znakow
;  PFN    nazwa 11 B spod X jako NAZWA.TYP
;  SKIPS  pomija spacje w tekscie U -> A = znak
;  GETDEC liczba dziesietna z U -> D (C=1: brak cyfr)
;  KEYW   czy tekst U zaczyna sie od slowa X (0 na koncu)? Z=1 i U za slowem
;  ASKYN  pytanie X, odpowiedz T/N (z Enterem) -> Z=1 gdy T
;  Wszystkie zachowuja rejestry poza wynikiem.

PCH     PSHS D,X
        LDB #C_WRITE
        JSR BDOS
        PULS D,X,PC

PSTR    PSHS A,X
PSTR1   LDA ,X+
        BEQ PSTR9
        BSR PCH
        BRA PSTR1
PSTR9   PULS A,X,PC

PSTRW   PSHS D,X
PSW1    LDA ,X+
        BEQ PSW2
        BSR PCH
        DECB
        BNE PSW1
        BRA PSW9
PSW2    LDA #' '
PSW3    BSR PCH
        DECB
        BNE PSW3
PSW9    PULS D,X,PC

NEWL    PSHS A
        LDA #13
        BSR PCH
        LDA #10
        BSR PCH
        PULS A,PC

PDEC    CLR PDW
PDECN   PSHS D,X,U
        LDU #PDBUF
        LDX #P10TAB
PD1     CLR PDDIG
PD2     CMPD ,X
        BLO PD3
        SUBD ,X
        INC PDDIG
        BRA PD2
PD3     PSHS A
        LDA PDDIG
        ADDA #'0'
        STA ,U+
        PULS A
        LEAX 2,X
        CMPX #P10TAB+10
        BLO PD1
        CLR ,U
        LDX #PDBUF      ; bez zer z przodu (ostatnia cyfra zostaje)
PD4     LDA ,X
        CMPA #'0'
        BNE PD5
        CMPX #PDBUF+4
        BHS PD5
        LEAX 1,X
        BRA PD4
PD5     TFR X,D
        SUBD #PDBUF     ; B = liczba pominietych zer
        ADDB PDW
        SUBB #5         ; B = ile spacji
        BLE PD7
        LDA #' '
PD6     JSR PCH
        DECB
        BNE PD6
PD7     JSR PSTR
        PULS D,X,U,PC

P10TAB  FDB 10000,1000,100,10,1

PFN     PSHS D,X
        LDB #8
PFN1    LDA ,X+
        ANDA #$7F
        CMPA #' '
        BEQ PFN2
        JSR PCH
PFN2    DECB
        BNE PFN1
        LDA ,X
        ANDA #$7F
        CMPA #' '
        BEQ PFN9
        LDA #'.'
        JSR PCH
        LDB #3
PFN3    LDA ,X+
        ANDA #$7F
        CMPA #' '
        BEQ PFN4
        JSR PCH
PFN4    DECB
        BNE PFN3
PFN9    PULS D,X,PC

SKIPS   LDA ,U
        CMPA #' '
        BNE SKIPS9
        LEAU 1,U
        BRA SKIPS
SKIPS9  RTS

GETDEC  BSR SKIPS
        LDD #0
        STD GDV
        LDA ,U
        SUBA #'0'
        CMPA #9
        BHI GDNO
GD1     LDA ,U
        SUBA #'0'
        CMPA #9
        BHI GD9
        LEAU 1,U
        PSHS A
        LDD GDV
        ASLB
        ROLA
        STD GDT
        ASLB
        ROLA
        ASLB
        ROLA
        ADDD GDT
        ADDB ,S+
        ADCA #0
        STD GDV
        BRA GD1
GD9     LDD GDV
        ANDCC #$FE
        RTS
GDNO    ORCC #1
        RTS

KEYW    PSHS U
KW1     LDA ,X+
        BEQ KWOK
        CMPA ,U+
        BEQ KW1
        PULS U,PC       ; Z=0 z porownania
KWOK    LEAS 2,S
        ORCC #4
        RTS

ASKYN   JSR PSTR        ; odpowiedz z Enterem
        LDD #$0400
        STD YNBUF
        LDX #YNBUF
        LDB #C_LINE
        JSR BDOS
        JSR NEWL
        LDA YNBUF+2
        ANDA #$DF
        CMPA #'T'
        RTS

YNBUF   RMB 6
PDW     FCB 0
PDDIG   FCB 0
PDBUF   RMB 6
GDV     FDB 0
GDT     FDB 0
