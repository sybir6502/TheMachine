; Test bankow pamieci.
; Kazda strona fizyczna (16 KB) jest kolejno wlaczana w okno 2 ($8000-$BFFF).
; Przebieg 1 zapisuje do kazdej strony jej numer (na poczatku, w srodku, na koncu),
; przebieg 2 sprawdza, czy zadna strona nie nadpisala innej.
; Strona 0 (z programem i stosem) jest pomijana.
        INCLUDE "rom.inc"

WINDOW  EQU $8000
SLOT    EQU MMU+2

        ORG $1000
START   LDX #TITLE
        JSR PUTS
        LDA RAMPGS
        STA NPAGES

; --- przebieg 1: zapis ---
        LDA #1
WR1     CMPA NPAGES
        BHS VERIFY
        STA SLOT
        STA WINDOW
        STA WINDOW+$2000
        STA WINDOW+$3FFF
        COMA
        STA WINDOW+1
        COMA
        INCA
        BRA WR1

; --- przebieg 2: weryfikacja ---
VERIFY  LDA #1
        STA CUR
VR1     LDA CUR
        CMPA NPAGES
        BHS DONE
        STA SLOT
        CMPA WINDOW
        BNE BAD
        CMPA WINDOW+$2000
        BNE BAD
        CMPA WINDOW+$3FFF
        BNE BAD
        COMA
        CMPA WINDOW+1
        BNE BAD
        LDA #'.'
        JSR PUTC
        INC CUR
        BRA VR1

BAD     LDX #BADMSG
        JSR PUTS
        LDA CUR
        JSR PUTHEX
        JSR CRLF
        BRA RESTORE

DONE    JSR CRLF
        LDX #OKMSG
        JSR PUTS
        CLRA
        LDB NPAGES
        LDX #0          ; KB = strony * 16
        ASLB
        ROLA
        ASLB
        ROLA
        ASLB
        ROLA
        ASLB
        ROLA
        BSR PUTDEC
        LDX #KBMSG
        JSR PUTS

RESTORE LDA #2          ; przywroc standardowe mapowanie
        STA SLOT
        RTS

; PUTDEC: D bez znaku dziesietnie (bez zer wiodacych)
PUTDEC  LDX #POW10
        CLR STARTED
PD1     CLR DIGIT
PD2     CMPD ,X
        BLO PD3
        SUBD ,X
        INC DIGIT
        BRA PD2
PD3     PSHS D
        LDA DIGIT
        BNE PD4
        TST STARTED
        BNE PD4
        CMPX #POW10+8   ; jednosci wypisujemy zawsze
        BNE PD5
PD4     INC STARTED
        ADDA #'0'
        JSR PUTC
PD5     PULS D
        LEAX 2,X
        CMPX #POW10+10
        BNE PD1
        RTS

POW10   FDB 10000,1000,100,10,1
NPAGES  RMB 1
CUR     RMB 1
DIGIT   RMB 1
STARTED RMB 1

TITLE   FCC "Test bankow pamieci (okno $8000):"
        FCB 13,10,0
OKMSG   FCC "OK, sprawne: "
        FCB 0
KBMSG   FCC " KB RAM"
        FCB 13,10,0
BADMSG  FCC "BLAD na stronie $"
        FCB 0
        END START
