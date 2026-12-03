; =====================================================================
;  NET.COM - dyski sieciowe E: i F: (z serwera sektorow, SERWER.COM)
; =====================================================================
;  NET                    lista dyskow sieciowych
;  NET E: 254 DANE        podlacza dysk DANE ze stacji 254 jako E: (z zapisem,
;                         jesli nikt inny nie pisze - inaczej tylko do odczytu)
;  NET E: 254 DANE R      tylko do odczytu
;  NET E:                 odlacza dysk E:
        INCLUDE "psm.inc"
        INCLUDE "../rom.inc"

F_NET   EQU 200         ; dysk sieciowy
F_NETT  EQU 201         ; adres tablicy dyskow sieciowych
NESIZE  EQU 20

        ORG TPA
START   LDB #F_NETT
        JSR BDOS
        STD TAB
        LDU #TBUF+1
        JSR SKIPS
        TSTA
        LBEQ LIST
        LDA NMYST
        BNE ST1
        LDX #MNONET
        JMP MSG
ST1     LDA ,U          ; dysk E: lub F:
        CMPA #'E'
        LBLO USAGE
        CMPA #'F'
        LBHI USAGE
        LDB 1,U
        CMPB #':'
        LBNE USAGE
        SUBA #'A'
        STA PB          ; blok dla funkcji 200
        LEAU 2,U
        CLR PB+1
        JSR GETDEC      ; stacja serwera
        LBCS UNMNT
        TSTA
        LBNE USAGE
        TSTB
        LBEQ USAGE
        CMPB #254
        LBHI USAGE
        STB PB+1
        LDX #PB+3       ; nazwa
        LDB #16
ST2     CLR ,X+
        DECB
        BNE ST2
        JSR SKIPS
        LDX #PB+3
        LDB #15
ST3     LDA ,U
        BEQ ST4
        CMPA #' '
        BEQ ST4
        STA ,X+
        LEAU 1,U
        DECB
        BNE ST3
ST4     LDA PB+3
        LBEQ USAGE
        LDA #1          ; z zapisem, chyba ze "R"
        STA PB+2
        JSR SKIPS
        CMPA #'R'
        BNE ST5
        CLR PB+2
ST5     LDX #PB
        LDB #F_NET
        JSR BDOS
        TSTA
        BEQ OK
        CMPA #$FE
        BNE ST6
        LDX #MNORESP
        JMP MSG
ST6     CMPA #6
        BLS ST7
        LDA #4
ST7     DECA
        ASLA
        LDX #ERRS
        LDX A,X
        JMP MSG
OK      LDA PB          ; "E: = DANE na stacji 254, zapis"
        JSR PENTRY
        TST PB+21       ; zapis odmowiony?
        BNE OK9
        TST PB+2
        BEQ OK9
        LDX #MWRBY
        JSR PSTR
        LDB PB+22
        CLRA
        JSR PDEC
        LDA #')'
        JSR PCH
OK9     JMP NEWL

UNMNT   JSR SKIPS       ; samo "NET E:"
        TSTA
        BNE USAGE
        LDX #PB
        LDB #F_NET
        JSR BDOS
        LDA PB
        ADDA #'A'
        JSR PCH
        LDX #MUNM
        JMP MSG

LIST    LDA #4
        STA DRV
LS1     LDA DRV
        JSR PENTRY
        JSR NEWL
        INC DRV
        LDA DRV
        CMPA #6
        BLO LS1
        RTS

; wpis dysku A: "E: DANE na stacji 254, zapis" / "E: (brak)"
PENTRY  PSHS A
        ADDA #'A'
        JSR PCH
        LDA #':'
        JSR PCH
        LDA #' '
        JSR PCH
        PULS A
        SUBA #4
        LDB #NESIZE
        MUL
        ADDD TAB
        TFR D,Y
        LDA ,Y
        BNE PE1
        LDX #MNONE
        JMP PSTR
PE1     LEAX 3,Y
        JSR PSTR
        LDX #MSTN
        JSR PSTR
        LDB ,Y
        CLRA
        JSR PDEC
        LDX #MRW
        TST 2,Y
        BNE PE2
        LDX #MRO
PE2     JMP PSTR

USAGE   LDX #MUSE
MSG     JSR PSTR
        JMP NEWL

        INCLUDE "lib.inc"

ERRS    FDB E1,E2,E3,E4,E5,E6
E1      FCC "Serwer nie ma takiego dysku"
        FCB 0
E2      FCC "Serwer nie ma wolnego napedu"
        FCB 0
E3      FCC "Dysk zajety na serwerze"
        FCB 0
E4      FCC "Zle zapytanie"
        FCB 0
E5      FCC "Blad dysku serwera"
        FCB 0
E6      FCC "Dysk tylko do odczytu"
        FCB 0
MNORESP FCC "Serwer nie odpowiada"
        FCB 0
MNONET  FCC "Siec wylaczona (w monitorze: N numer NAZWA)"
        FCB 0
MUSE    FCC "Uzycie: NET  |  NET E: stacja NAZWA [R]  |  NET E:"
        FCB 0
MNONE   FCC "(brak)"
        FCB 0
MSTN    FCC " na stacji "
        FCB 0
MRW     FCC ", zapis"
        FCB 0
MRO     FCC ", tylko odczyt"
        FCB 0
MWRBY   FCC " (pisze stacja "
        FCB 0
MUNM    FCC ": odlaczony"
        FCB 0

TAB     RMB 2
DRV     RMB 1
PB      RMB 24          ; [dysk][stacja][zapis][nazwa 16][odpowiedz 4]
