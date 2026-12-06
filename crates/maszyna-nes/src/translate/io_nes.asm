;  IORD: X = adres NES (urządzenie lub pusta szyna) -> B
IORD    PSHS A,X
        TFR X,D
        CMPA #$20
        BLO IORD_OB
        CMPA #$40
        BLO IORD_P
        BNE IORD_OB
        CMPB #$20
        BHS IORD_OB
        LDX #NAPU
        ABX
        LDB ,X
        PULS A,X,PC
IORD_P  ANDB #7
        LDX #NPPU
        ABX
        LDB ,X
        PULS A,X,PC
IORD_OB TFR A,B
        PULS A,X,PC

;  IOWR: X = adres NES, B = wartość
IOWR    PSHS D,X
        TFR X,D
        CMPA #$20
        BLO IOW_X
        CMPA #$40
        BLO IOWR_P
        BNE IOW_X
        CMPB #$20
        BHS IOW_X
        LDX #NAPU
        ABX
        LDB 1,S
        STB ,X
        PULS D,X,PC
IOWR_P  ANDB #7
        LDX #NPPU
        ABX
        LDB 1,S
        STB ,X
IOW_X   PULS D,X,PC


;  Kod w obszarze urządzeń: zatrzymanie
MCO_E   LDA #$ED
        STA EXITREG
MCO1    BRA MCO1

;  CODEB: X = adres NES kodu -> B = bajt
CODEB   JSR MAPCODE
        LDB ,X
        RTS
