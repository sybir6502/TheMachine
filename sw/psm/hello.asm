; HELLO.COM - najprostszy program dla PS/M
        INCLUDE "psm.inc"

        ORG TPA
START   LDX #MSG
        LDB #C_PRINT
        JSR BDOS
        RTS             ; powrot do A>

MSG     FCC "Witaj w PS/M!"
        FCB 13,10
        FCC "$"
