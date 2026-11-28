; Wypisuje litere "A" i wraca do monitora.
; Ten sam program, ktory mozna wpisac recznie: E 2000 86 41 BD F0 06 39
        INCLUDE "rom.inc"       ; adresy procedur ROM (PUTC = $F006)

        ORG $2000               ; program zaczyna sie pod adresem $2000
START   LDA #'A'                ; 86 41     A = kod znaku 'A' ($41)
        JSR PUTC                ; BD F0 06  wywolaj ROM: wyslij znak z A
        RTS                     ; 39        powrot do monitora
        END START
