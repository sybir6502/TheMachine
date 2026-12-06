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
