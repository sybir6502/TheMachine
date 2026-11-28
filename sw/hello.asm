; Najprostszy program: wypisuje powitanie i wraca do monitora.
        INCLUDE "rom.inc"

        ORG $1000
START   LDX #MSG
        JSR PUTS
        RTS

MSG     FCC "Witaj! Tu program z dysku Maszyny 6809."
        FCB 13,10,0
        END START
