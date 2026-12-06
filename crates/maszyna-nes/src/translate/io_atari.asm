;  IORD: X = adres Atari (rejestr układu, pusta szyna albo ROM systemu) -> B
IORD    PSHS A,X
        TFR X,D
        CMPA #$D8
        BHS IORD_OS
        CMPA #$D0
        BEQ IORD_G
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
        CMPA #$D0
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
