; Demonstracja przerwan: zegar 50 Hz zglasza IRQ, procedura obslugi liczy
; tykniecia, a petla glowna czeka rozkazem SYNC i co sekunde wypisuje licznik.
        INCLUDE "rom.inc"

IRQV    EQU $0106       ; wektor IRQ w RAM (patrz monitor)

        ORG $1000
START   LDX #TITLE
        JSR PUTS
        LDX IRQV
        STX OLDIRQ
        LDX #TICKH
        STX IRQV        ; wlasna obsluga IRQ
        CLR COUNT
        CLR SECS
        LDA #1
        STA TIMER       ; zegar: wlacz zglaszanie IRQ
        ANDCC #$EF      ; CPU: odblokuj IRQ
LOOP    LDA COUNT
        CMPA #50
        BLO WAIT
        CLR COUNT
        INC SECS
        LDA SECS
        ADDA #'0'
        JSR PUTC
        LDA #' '
        JSR PUTC
        LDA SECS
        CMPA #5
        BHS FIN
WAIT    SYNC            ; czekaj na przerwanie
        BRA LOOP

FIN     ORCC #$10       ; zablokuj IRQ
        CLR TIMER
        LDX OLDIRQ
        STX IRQV
        JSR CRLF
        RTS

TICKH   LDA TIMER       ; odczyt kasuje zgloszenie
        INC COUNT
        RTI

OLDIRQ  RMB 2
COUNT   RMB 1
SECS    RMB 1
TITLE   FCC "Zegar 50 Hz, przerwania IRQ - odliczam 5 s:"
        FCB 13,10,0
        END START
