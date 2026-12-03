; =====================================================================
;  PS/M 1.0 - system operacyjny Maszyny 6809 (na wzor CP/M 2.2)
; =====================================================================
;  CCP  - wiersz polecen A>: DIR TYPE ERA REN SAVE BYE, programy .COM
;  BDOS - wywolania systemowe (numery jak w CP/M), pliki 8.3, rekordy 128 B
;  BIOS - konsola i sektory przez API ROM-u
;
;  Format dysku (sektory 512 B, bloki 2 KB = 4 sektory):
;    sektor 0     naglowek startowy "M9" + parametry PS/M od $30 ("PSM1",
;                 pierwszy sektor blokow, liczba blokow, bloki katalogu)
;    sektory 1-31 system (ladowany pod $C000 poleceniem B monitora)
;    sektor 32-   bloki; bloki 0-1 = katalog (128 wpisow po 32 B)
;
;  Dyski: A:-D: napedy 0-3 Maszyny, E:-F: dyski sieciowe (serwer sektorow).
;
;  Pamiec: kod $C000-$D3FF, dane $D400-$DFFF, programy $1000-$BFFF.
; =====================================================================
        INCLUDE "../rom.inc"
        INCLUDE "psm.inc"

DSTART  EQU 32          ; pierwszy sektor blokow
NDIR    EQU 128         ; wpisow katalogu
MAXBLK  EQU 2048        ; najwiecej blokow na dysku
NDRV    EQU 6           ; dyski A-F (E, F - sieciowe)
NPORTS  EQU 128         ; port serwera dyskow
NPORTC  EQU 130         ; port klienta (odpowiedzi serwera)
NESIZE  EQU 20          ; wpis tablicy dyskow sieciowych
STACKT  EQU $0800       ; szczyt stosu

; bledy BDOS
E_IO    EQU 0
E_SEL   EQU 1
E_FMT   EQU 2
E_RO    EQU 3
E_NET   EQU 4

; ---------------------------------------------------------------------
;  Dane systemu ($D400-$DFFF)
; ---------------------------------------------------------------------
BITMAP  EQU $D400       ; mapy zajetosci blokow, 256 B na dysk A-F
BUF     EQU $DA00       ; bufor sektora (512 B)
NETBUF  EQU $DC00       ; bufor pakietow sieci (512 B)
V       EQU $DE00
CURDRV  EQU V+0         ; biezacy dysk
ADRV    EQU V+1         ; dysk biezacej operacji
DMA     EQU V+2         ; adres DMA (2)
LOGINV  EQU V+4         ; zalogowane dyski (bity)
BUFDRV  EQU V+5         ; dysk sektora w buforze ($FF = pusty)
BUFLBA  EQU V+6         ; numer sektora w buforze (2)
BUFDIRT EQU V+8         ; bufor zmieniony
ARGA    EQU V+9         ; argument A
ARGX    EQU V+10        ; argument X (2)
SRCHIDX EQU V+12        ; szukanie: nastepny wpis
SRCHDRV EQU V+13        ; szukanie: dysk
SRCHFCB EQU V+14        ; szukanie: FCB (2)
KFULL   EQU V+16        ; znak w zapasie
KCHAR   EQU V+17
LASTCR  EQU V+18        ; ostatnia linia zakonczona CR
FCBP    EQU V+19        ; FCB biezacej operacji (2)
NBLKS   EQU V+$160      ; liczba blokow dyskow A-F (6 x 2)
TMP1    EQU V+29        ; (2)
TMP2    EQU V+31        ; (2)
TMP3    EQU V+33
IGNEX   EQU V+34        ; dopasowanie bez numeru czesci
DIRIDX  EQU V+35        ; numer wpisu katalogu
CNT     EQU V+36
LASTOUT EQU V+37        ; ostatni wypisany znak
; zmienne CCP
AMBIG   EQU V+40        ; w nazwie byl '?'
CCPP    EQU V+41        ; wskaznik w linii (2)
DCNT    EQU V+43
TCNT    EQU V+44
NUM     EQU V+45        ; (2)
NUM2    EQU V+47        ; (2)
SVCNT   EQU V+49        ; (2)
SVPTR   EQU V+51        ; (2)
CCPBUF  EQU V+$40       ; linia polecen: [maks][ile][126 znakow][0]
CMDFCB  EQU V+$D0       ; FCB polecenia (36)
TMPFCB  EQU V+$100      ; FCB argumentu (36)
REN2    EQU V+$130      ; FCB nowej nazwy (36)
; dyski sieciowe E:, F: - wpis: [stacja serwera (0 = brak)][numer dysku u serwera]
;                               [1 = zapis dozwolony][nazwa (16)][zapas]
NETTAB  EQU V+$170      ; 2 x NESIZE
NSTN    EQU V+$198      ; stacja serwera biezacego zapytania
NLBA    EQU V+$199      ; (2)
NHALF   EQU V+$19B
NCNT    EQU V+$19C
NDRVE   EQU V+$19D

        ORG $C000
        JMP COLD        ; $C000
        JMP WARMB       ; $C003
        JMP BDOSE       ; $C006

; =====================================================================
;  Start
; =====================================================================
COLD    LDS #STACKT
        CLR CURDRV
        CLR BUFDIRT
        CLR LASTCR
        CLR KFULL
        CLR NETTAB      ; brak dyskow sieciowych
        CLR NETTAB+NESIZE
        LDX #MBANNER
        JSR OUTS
WARMB   LDS #STACKT
        LDA #1          ; okna 1 i 2 na swoje strony (program mogl je zmienic)
        STA MMU+1
        INCA
        STA MMU+2
        JSR FLUSH
        LDA #$FF
        STA BUFDRV
        STA SRCHIDX
        CLR LOGINV
        LDX #TBUF
        STX DMA
        LDA CURDRV
        CMPA #NDRV
        BLO WB1
        CLR CURDRV
WB1     JMP CCP

; =====================================================================
;  BDOS - wejscie: B = numer funkcji, A/X = argument
; =====================================================================
BDOSE   PSHS Y,U
        STA ARGA
        STX ARGX
        CMPB #NFUNC
        BHS BDEXT
        LDX #FNTAB
        ASLB
        ABX
        LDA ARGA
        JSR [,X]
        PULS Y,U,PC
BDBAD   LDA #$FF
        PULS Y,U,PC
BDEXT   LDA ARGA        ; funkcje spoza tablicy (jak w CP/M 3)
        CMPB #46
        BNE BDX1
        JSR F46
        PULS Y,U,PC
BDX1    CMPB #152
        BNE BDX2
        JSR F152
        PULS Y,U,PC
BDX2    CMPB #200
        BNE BDX3
        JSR F200
        PULS Y,U,PC
BDX3    CMPB #201
        BNE BDX4
        LDD #NETTAB
        PULS Y,U,PC
BDX4    CMPB #202
        BNE BDBAD
        JSR F202
        PULS Y,U,PC

FNTAB   FDB WARMB,F1,F2,FNONE,FNONE,FNONE,F6,FNONE      ; 0-7
        FDB FNONE,F9,F10,F11,F12,F13,F14,F15            ; 8-15
        FDB F16,F17,F18,F19,F20,F21,F22,F23             ; 16-23
        FDB F24,F25,F26,FNONE,FNONE,FNONE,F30,FNONE     ; 24-31
        FDB FNONE,F33,F34,F35,F36                       ; 32-36
NFUNC   EQU (*-FNTAB)/2

FNONE   LDA #$FF
        RTS

; ---------------------------------------------------------------------
;  Konsola
; ---------------------------------------------------------------------
; wyjscie zapamietuje ostatni znak (CCP nie dodaje wtedy pustych linii)
OUTC    STA LASTOUT
        JMP PUTC
OCRLF   PSHS A
        LDA #13
        BSR OUTC
        LDA #10
        BSR OUTC
        PULS A,PC
OUTS    LDA ,X+
        BEQ OS9
        BSR OUTC
        BRA OUTS
OS9     RTS

KGET    TST KFULL       ; czekaj na znak -> A
        BEQ KG1
        CLR KFULL
        LDA KCHAR
        RTS
KG1     JMP GETC

KSTAT   TST KFULL       ; -> A=$FF jest znak, 0 brak
        BNE KS1
        JSR CHKC
        BCC KS0
        STA KCHAR
        LDA #1
        STA KFULL
KS1     LDA #$FF
        RTS
KS0     CLRA
        RTS

F1      BSR KGET
        JMP OUTC        ; echo (PUTC zachowuje A)

F2      JMP OUTC

F6      CMPA #$FF
        BNE F6A
        BSR KSTAT
        TSTA
        BEQ F6R
        BRA KGET
F6A     CMPA #$FE
        BEQ KSTAT
        JMP OUTC
F6R     RTS

F9      LDX ARGX
F9A     LDA ,X+
        CMPA #'$'
        BEQ F6R
        JSR OUTC
        BRA F9A

F11     BRA KSTAT

; funkcja 202: przerwanie? A=$FF, gdy czeka Esc lub Ctrl+C (zjada go);
; inne znaki zostaja w zapasie dla nastepnego odczytu
F202    BSR KSTAT
        TSTA
        BEQ F202N
        LDA KCHAR
        CMPA #27
        BEQ F202Y
        CMPA #3
        BNE F202N
F202Y   CLR KFULL
        LDA #$FF
        RTS
F202N   CLRA
        RTS

F12     LDA #$10
        CLRB
        RTS

; linia z klawiatury: X -> [maks][ile][znaki]
F10     LDX ARGX
        LEAY 2,X
        CLRB
RS1     BSR KGET
        CMPA #13
        BEQ RSCR
        CMPA #10
        BNE RS3
        TST LASTCR      ; LF zaraz po CR konczacym poprzednia linie: pomin
        BEQ RSEND
        CLR LASTCR
        TSTB
        BEQ RS1
        BRA RSEND
RSCR    LDA #1
        STA LASTCR
        BRA RSEND
RS3     CLR LASTCR
        CMPA #8
        BEQ RSBS
        CMPA #127
        BEQ RSBS
        CMPA #3         ; Ctrl+C na poczatku linii: goracy start
        BNE RS4
        TSTB
        LBEQ WARMB
        BRA RS1
RS4     CMPA #27        ; ESC [ x (strzalki) - pomin
        BNE RS5
        JSR KGET
        CMPA #'['
        BNE RS1
        JSR KGET
        BRA RS1
RS5     CMPA #' '
        BLO RS1         ; inne znaki sterujace
        CMPB ,X
        BHS RS1         ; bufor pelny
        STA ,Y+
        INCB
        JSR OUTC
        BRA RS1
RSBS    TSTB
        BEQ RS1
        DECB
        LEAY -1,Y
        LDA #8
        JSR OUTC
        LDA #' '
        JSR OUTC
        LDA #8
        JSR OUTC
        BRA RS1
RSEND   STB 1,X
        RTS

; ---------------------------------------------------------------------
;  Dyski: funkcje ogolne
; ---------------------------------------------------------------------
F13     JSR FLUSH       ; zeruj dyski
        LDA #$FF
        STA BUFDRV
        CLR LOGINV
        LDX #TBUF
        STX DMA
        CLRA
        RTS

F14     CMPA #NDRV      ; wybierz dysk
        BLO F14A
        STA ADRV
        LDA #E_SEL
        JMP BDERR
F14A    STA CURDRV
        STA ADRV
        JSR LOGIN
        CLRA
        RTS

; wolne miejsce na dysku A: DMA = [wolne rekordy (3 B)][liczba blokow (2 B)];
; D = wolne KB
F46     CMPA #NDRV
        BLO F46A
        STA ADRV
        LDA #E_SEL
        JMP BDERR
F46A    STA ADRV
        JSR LOGIN
        LDD #0
        STD TMP2
F46B    JSR BLKOK
        BCC F46D
        PSHS D
        JSR BITPOS
        BITA ,X
        BNE F46C
        LDD TMP2
        ADDD #1
        STD TMP2
F46C    PULS D
        ADDD #1
        BRA F46B
F46D    LDX DMA
        STD 3,X         ; liczba blokow
        LDD TMP2
        ASLB
        ROLA
        ASLB
        ROLA
        ASLB
        ROLA
        ASLB
        ROLA
        CLR ,X
        STD 1,X         ; wolne rekordy
        LDD TMP2
        ASLB
        ROLA
        RTS

; analiza nazwy pliku: X -> [adres tekstu][adres FCB];
; -> D = adres za nazwa (na znaku konczacym)
F152    LDX ARGX
        LDU ,X
        LDX 2,X
        JSR PARSE
        TFR U,D
        RTS

F24     LDB LOGINV
        CLRA
        RTS

F25     LDA CURDRV
        RTS

F26     LDX ARGX
        STX DMA
        CLRA
        RTS

; ---------------------------------------------------------------------
;  BIOS: bufor sektora
; ---------------------------------------------------------------------
; czytaj sektor D dysku ADRV do bufora -> X = BUF
RDSEC   CMPD BUFLBA
        BNE RD1
        PSHS A
        LDA ADRV
        CMPA BUFDRV
        PULS A
        BNE RD1
        LDX #BUF
        RTS
RD1     PSHS D
        BSR FLUSH
        PULS D
        STD BUFLBA
        LDA ADRV
        STA BUFDRV
        CMPA #4
        BHS RDNET
        STA DSEL
        LDD BUFLBA
        LDX #BUF
        JSR DREAD
        BCS IOERR
        RTS
RDNET   LDD BUFLBA
        JSR NREAD
        LDX #BUF
        RTS

; zapisz bufor, jesli zmieniony
FLUSH   TST BUFDIRT
        BEQ FL1
        CLR BUFDIRT
        LDA BUFDRV
        CMPA #4
        LBHS NWRITE
        STA DSEL
        LDD BUFLBA
        LDX #BUF
        JSR DWRITE
        BCS IOERR
FL1     RTS

IOERR   LDA #E_IO
        JMP BDERR

DIRTY   PSHS A
        LDA #1
        STA BUFDIRT
        PULS A,PC

; ---------------------------------------------------------------------
;  BIOS: dyski sieciowe E:, F: (serwer sektorow, port 128)
; ---------------------------------------------------------------------
;  Zapytania (klient -> serwer, port 128), odpowiedzi na port 130:
;    'M' [b0: zapis][nazwa 16]  -> [stan][dysk][zapis 0/1][stacja piszaca]
;    'U' [dysk]                 -> [stan]
;    'R' [dysk][sektor 2]       -> 512 B danych albo [stan]
;    'W' [dysk][sektor 2][polowa 0/1][256 B] -> [stan]
;  Stan: 0 ok, 1 brak dysku, 2 brak wolnego napedu, 3 dysk zajety,
;        4 zle zapytanie, 5 blad dysku, 6 tylko do odczytu

; A = dysk 4-5 -> X = jego wpis w NETTAB
NENT    PSHS D
        SUBA #4
        LDB #NESIZE
        MUL
        ADDD #NETTAB
        TFR D,X
        PULS D,PC

; otwiera port klienta i odbiera zalegle pakiety (do NETBUF)
NDRAIN  PSHS X
        LDA #NPORTC
        STA NPORT
        LDA #3
        STA NSTAT
ND1     LDA NSTAT
        BITA #$40
        BEQ ND9
        LDX #NETBUF
        STX NDMA
        LDA #2
        STA NSTAT
        BRA ND1
ND9     PULS X,PC

; wysyla NETBUF (D bajtow) do stacji NSTN, odpowiedz odbiera pod U
; -> C=0 ok (NLEN = dlugosc odpowiedzi), C=1 siec nie odpowiada
NXCHG   PSHS X,Y
        STD NLEN
        LDA NSTN
        STA NDST
        LDA #NPORTS
        STA NPORT
        LDD #NETBUF
        STD NDMA
        LDA #1
        STA NSTAT
NX1     LDA NSTAT
        BMI NX1
        LDA NRES
        BNE NXERR
        LDA #10         ; czekaj na odpowiedz (kilka sekund)
        STA NCNT
NX2     LDY #0
NX3     LDA NSTAT
        BITA #$40
        BNE NX4
        LEAY -1,Y
        BNE NX3
        DEC NCNT
        BNE NX2
NXERR   ORCC #1
        PULS X,Y,PC
NX4     STU NDMA
        LDA #2
        STA NSTAT
        LDA NRXPRT
        CMPA #NPORTC
        BNE NX3
        LDA NRXSRC
        CMPA NSTN
        BNE NX3
        ANDCC #$FE
        PULS X,Y,PC

; czytaj sektor D dysku sieciowego BUFDRV do BUF
NREAD   PSHS Y,U
        STD NLBA
        LDA BUFDRV
        STA NDRVE
        JSR NENT
        JSR NDRAIN
        LDA ,X
        STA NSTN
        LDA #'R'
        STA NETBUF
        LDA 1,X
        STA NETBUF+1
        LDD NLBA
        STD NETBUF+2
        LDD #4
        LDU #BUF
        JSR NXCHG
        BCS NERR
        LDD NLEN
        CMPD #512
        BNE NSTERR
        PULS Y,U,PC
NSTERR  LDA BUF         ; stan zamiast danych
        BRA NST1

; zapisz BUF do sektora BUFLBA dysku sieciowego BUFDRV (dwie polowy)
NWRITE  PSHS Y,U
        LDA BUFDRV
        STA NDRVE
        JSR NENT
        JSR NDRAIN
        LDA ,X
        STA NSTN
        CLR NHALF
NW1     LDA #'W'
        STA NETBUF
        LDA 1,X
        STA NETBUF+1
        LDD BUFLBA
        STD NETBUF+2
        LDA NHALF
        STA NETBUF+4
        LDY #BUF
        TSTA
        BEQ NW2
        LEAY 256,Y
NW2     LDU #NETBUF+5
        CLRB
NW3     LDA ,Y+
        STA ,U+
        DECB
        BNE NW3
        LDD #261
        LDU #NETBUF
        JSR NXCHG
        BCS NERR
        LDA NETBUF
        BNE NST1
        INC NHALF
        LDA NHALF
        CMPA #2
        BLO NW1
        PULS Y,U,PC

NERR    LDA NDRVE
        STA ADRV
        LDA #E_NET
        JMP BDERR
NST1    LDB NDRVE
        STB ADRV
        CMPA #6
        BNE NST2
        LDA #E_RO
        JMP BDERR
NST2    CMPA #1
        BNE NST3
        LDA #E_SEL
        JMP BDERR
NST3    LDA #E_IO
        JMP BDERR

; funkcja 200: dysk sieciowy. X -> [dysk 4-5][stacja serwera; 0 = odlacz]
;   [b0: zapis][nazwa 16][odpowiedz serwera 4 B] -> A = stan serwera,
;   $FE siec nie odpowiada, $FF zly dysk
F200    JSR FLUSH
        LDA #$FF
        STA BUFDRV
        LDU ARGX
        LDA ,U
        CMPA #4
        BLO F2BAD
        CMPA #NDRV
        BHS F2BAD
        LDX #BITS       ; dysk do ponownego zalogowania
        LDB A,X
        COMB
        ANDB LOGINV
        STB LOGINV
        JSR NENT
        BSR NUMNT
        LDA 1,U
        BEQ F2OK
        STA NSTN
        JSR NDRAIN
        LDA #'M'
        STA NETBUF
        LDA 2,U
        STA NETBUF+1
        LDB #16
        PSHS X,U
        LEAU 3,U
        LDX #NETBUF+2
F2A     LDA ,U+
        STA ,X+
        DECB
        BNE F2A
        LDD #18
        LDU #NETBUF
        JSR NXCHG
        PULS X,U
        BCS F2NET
        LDD NETBUF      ; odpowiedz do bloku programu
        STD 19,U
        LDD NETBUF+2
        STD 21,U
        LDA NETBUF
        BNE F2RET
        LDA 1,U         ; wpis tablicy
        STA ,X
        LDD NETBUF+1
        STD 1,X
        LDB #16
        PSHS X,U
        LEAU 3,U
        LEAX 3,X
F2B     LDA ,U+
        STA ,X+
        DECB
        BNE F2B
        PULS X,U
F2OK    CLRA
F2RET   RTS
F2NET   LDA #$FE
        RTS
F2BAD   LDA #$FF
        RTS

; odlacz dysk sieciowy z wpisu X (serwer zwalnia prawo zapisu)
NUMNT   LDA ,X
        BEQ NU9
        STA NSTN
        JSR NDRAIN
        LDA #'U'
        STA NETBUF
        LDA 1,X
        STA NETBUF+1
        PSHS U
        LDD #2
        LDU #NETBUF
        JSR NXCHG
        PULS U
        CLR ,X
NU9     RTS

; blad BDOS: komunikat i goracy start
BDERR   PSHS A
        LDA #$FF
        STA BUFDRV
        CLR BUFDIRT
        LDX #MBDOS
        JSR OUTS
        LDA ADRV
        ADDA #'A'
        JSR OUTC
        LDX #MCOLON
        JSR OUTS
        PULS A
        PSHS A
        LDX #ERRTAB
        ASLA
        LDX A,X
        JSR OUTS
        PULS A
        CMPA #E_SEL     ; dysk nie do uzycia: wroc na A:
        BEQ BE1
        CMPA #E_NET
        BEQ BE1
        CMPA #E_FMT
        BNE BE2
BE1     LDA ADRV
        CMPA CURDRV
        BNE BE2
        CLR CURDRV
BE2     JMP WARMB

; ---------------------------------------------------------------------
;  Logowanie dysku ADRV: sprawdz format, zbuduj mape zajetosci
; ---------------------------------------------------------------------
LOGIN   LDA ADRV
        LDX #BITS
        LDB A,X
        BITB LOGINV
        BEQ LG0
        RTS
LG0     PSHS B
        LDA ADRV
        CMPA #4
        BLO LG0A
        JSR NENT        ; dysk sieciowy: czy podlaczony?
        TST ,X
        BNE LG1
        BRA LG0B
LG0A    STA DSEL
        LDA DCMD        ; status: b7 = nosnik w napedzie
        BMI LG1
LG0B    LDA #E_SEL
        JMP BDERR
LG1     LDD #0
        JSR RDSEC
        LDD $30,X
        CMPD #$5053     ; "PS"
        BNE LGF
        LDD $32,X
        CMPD #$4D31     ; "M1"
        BNE LGF
        LDD $36,X       ; liczba blokow
        CMPD #MAXBLK
        BLS LG2
        LDD #MAXBLK
LG2     PSHS D
        LDB ADRV
        ASLB
        LDX #NBLKS
        ABX
        PULS D
        STD ,X
        JSR BMAP        ; wyczysc mape
        CLRB
LG3     CLR ,X+
        DECB
        BNE LG3
        JSR BMAP
        LDA #$C0        ; bloki 0-1: katalog
        STA ,X
        CLRB
LG4     STB DIRIDX
        JSR GETDIR
        LDA ,X
        CMPA #16
        BHS LG6         ; wpis wolny
        LEAY 16,X
        LDA #8
        STA CNT
LG5     LDD ,Y++
        JSR SETBIT
        DEC CNT
        BNE LG5
LG6     LDB DIRIDX
        INCB
        CMPB #NDIR
        BLO LG4
        PULS B
        ORB LOGINV
        STB LOGINV
        RTS
LGF     LDA #E_FMT
        JMP BDERR

BITS    FCB 1,2,4,8,16,32

; X = mapa zajetosci dysku ADRV
BMAP    LDA ADRV
        CLRB
        ADDD #BITMAP
        TFR D,X
        RTS

; D = blok -> X = bajt mapy, A = maska bitu
BITPOS  PSHS D
        BSR BMAP
        LDD ,S
        LSRA
        RORB
        LSRA
        RORB
        LSRA
        RORB
        LEAX D,X
        LDB 1,S
        ANDB #7
        LDA #$80
BP1     TSTB
        BEQ BP2
        LSRA
        DECB
        BRA BP1
BP2     LEAS 2,S
        RTS

; C=1, jesli blok D istnieje na dysku ADRV (D < liczba blokow)
BLKOK   PSHS D,X
        LDB ADRV
        ASLB
        LDX #NBLKS
        ABX
        LDD ,S
        CMPD ,X
        PULS D,X,PC

; zaznacz / zwolnij blok D (0 i bloki spoza dysku pomija)
SETBIT  CMPD #0
        BEQ SB0
        BSR BLKOK
        BCC SB0
        BSR BITPOS
        ORA ,X
        STA ,X
SB0     RTS

CLRBIT  CMPD #0
        BEQ SB0
        BSR BLKOK
        BCC SB0
        BSR BITPOS
        COMA
        ANDA ,X
        STA ,X
        RTS

; przydziel wolny blok -> D, C=1 brak miejsca
ALLOC   LDD #2
AL1     BSR BLKOK
        BCC ALFULL
        PSHS D
        BSR BITPOS
        BITA ,X
        BEQ ALGOT
        PULS D
        ADDD #1
        BRA AL1
ALGOT   ORA ,X
        STA ,X
        PULS D
        ANDCC #$FE
        RTS
ALFULL  ORCC #1
        RTS

; ---------------------------------------------------------------------
;  Katalog
; ---------------------------------------------------------------------
; B = numer wpisu -> X = wpis w buforze
GETDIR  PSHS B
        LSRB
        LSRB
        LSRB
        LSRB
        CLRA
        ADDD #DSTART
        JSR RDSEC
        PULS B
        ANDB #15
        LDA #32
        MUL
        LEAX D,X
        RTS

; czy wpis Y pasuje do FCB X ('?' = dowolny znak; IGNEX = bez numeru czesci)
; -> Z=1 pasuje
MATCH   LDA ,Y
        CMPA #16
        BHS MNO
        PSHS X,Y
        LDB #11
MT1     LDA 1,X
        CMPA #'?'
        BEQ MT2
        EORA 1,Y
        ANDA #$7F
        BNE MTN
MT2     LEAX 1,X
        LEAY 1,Y
        DECB
        BNE MT1
        PULS X,Y
        TST IGNEX
        BNE MYES
        LDA 12,X
        CMPA #'?'
        BEQ MYES
        CMPA 12,Y
        BNE MNO
        LDA 14,X
        CMPA 14,Y
        BNE MNO
MYES    ORCC #4
        RTS
MTN     PULS X,Y
MNO     ANDCC #$FB
        RTS

; szukaj od wpisu DIRIDX wpisu pasujacego do FCBP
; -> C=0: Y = wpis, DIRIDX = jego numer; C=1 brak
FIND    LDB DIRIDX
FD1     CMPB #NDIR
        BHS FDNO
        STB DIRIDX
        BSR GETDIR
        TFR X,Y
        LDX FCBP
        BSR MATCH
        BEQ FDYES
        LDB DIRIDX
        INCB
        BRA FD1
FDNO    ORCC #1
        RTS
FDYES   ANDCC #$FE
        RTS

; wolny wpis -> Y, C=1 katalog pelny
FINDFR  CLRB
FF1     STB DIRIDX
        BSR GETDIR
        LDA ,X
        CMPA #16
        BHS FF2
        LDB DIRIDX
        INCB
        CMPB #NDIR
        BLO FF1
        ORCC #1
        RTS
FF2     TFR X,Y
        ANDCC #$FE
        RTS

; nowy wpis z nazwa, EX i S2 z FCBP (pusty) -> Y, C=1 katalog pelny
MAKEENT BSR FINDFR
        BCS ME9
        LDX FCBP
        CLR ,Y
        LDB #1
ME1     LDA B,X
        ANDA #$7F
        STA B,Y
        INCB
        CMPB #12
        BLO ME1
        LDA 12,X
        STA 12,Y
        CLR 13,Y
        LDA 14,X
        STA 14,Y
        LDB #15
ME2     CLR B,Y
        INCB
        CMPB #32
        BLO ME2
        JSR DIRTY
        ANDCC #$FE
ME9     RTS

; FCB z ARGX: ustaw FCBP i ADRV, zaloguj dysk
SETFCB  LDX ARGX
        STX FCBP
        LDA ,X
        BEQ SF1
        DECA
        BRA SF2
SF1     LDA CURDRV
SF2     STA ADRV
        CMPA #NDRV
        LBLO LOGIN
        LDA #E_SEL
        JMP BDERR

; D = numer czesci (EX + 32*S2) wpisu lub FCB spod Y
EXTNO   LDB 14,Y
        CLRA
        ASLB
        ROLA
        ASLB
        ROLA
        ASLB
        ROLA
        ASLB
        ROLA
        ASLB
        ROLA
        ADDB 12,Y
        ADCA #0
        RTS

; D = D * 128
SHL7    PSHS X
        LDX #7
SH1     ASLB
        ROLA
        LEAX -1,X
        BNE SH1
        PULS X,PC

RETFF   LDA #$FF
        RTS

; ---------------------------------------------------------------------
;  Pliki
; ---------------------------------------------------------------------
F15     BSR SETFCB      ; otworz
        CLR IGNEX
        CLR DIRIDX
        JSR FIND
        BCS RETFF
        LDX FCBP
        LDB #1
OP1     LDA B,Y
        STA B,X
        INCB
        CMPB #32
        BLO OP1
        CLR 13,X
        CLR 32,X
        CLRA
        RTS

F16     BSR SETFCB      ; zamknij
CLOSE   LDX FCBP
        TST 13,X
        BPL CLOK        ; plik nie byl zmieniany
        CLR IGNEX
        CLR DIRIDX
        JSR FIND
        BCC CL1
        JSR MAKEENT     ; nowa czesc pliku bez wpisu
        BCS RETFF
CL1     LDX FCBP
        LDB #15
CL2     LDA B,X
        STA B,Y
        INCB
        CMPB #32
        BLO CL2
        JSR DIRTY
        JSR FLUSH
        LDX FCBP
        CLR 13,X
CLOK    CLRA
        RTS

F22     JSR SETFCB      ; utworz
        JSR MAKEENT
        BCS RETFF
        JSR FLUSH
        LDX FCBP
        CLR 13,X
        LDB #15
MK1     CLR B,X
        INCB
        CMPB #33
        BLO MK1
        CLRA
        RTS

F19     JSR SETFCB      ; usun
        LDA #1
        STA IGNEX
        LDA #$FF
        STA TMP3
        CLR DIRIDX
DL1     JSR FIND
        BCS DLEND
        LDA 9,Y
        BPL DL2
        LDA #E_RO
        JMP BDERR
DL2     LDA #$E5
        STA ,Y
        JSR DIRTY
        CLR TMP3
        LEAY 16,Y
        LDA #8
        STA CNT
DL3     LDD ,Y++
        JSR CLRBIT
        DEC CNT
        BNE DL3
        INC DIRIDX
        BRA DL1
DLEND   JSR FLUSH
        LDA TMP3
        RTS

F23     JSR SETFCB      ; zmien nazwe
        LDA #1
        STA IGNEX
        LDA #$FF
        STA TMP3
        CLR DIRIDX
RN1     JSR FIND
        BCS DLEND
        LDX FCBP
        LEAX 16,X
        LDB #1
RN2     LDA B,X
        ANDA #$7F
        PSHS A
        LDA B,Y
        ANDA #$80
        ORA ,S+
        STA B,Y
        INCB
        CMPB #12
        BLO RN2
        JSR DIRTY
        CLR TMP3
        INC DIRIDX
        BRA RN1

F30     JSR SETFCB      ; atrybuty
        LDA #1
        STA IGNEX
        LDA #$FF
        STA TMP3
        CLR DIRIDX
AT1     JSR FIND
        BCS DLEND
        LDX FCBP
        LDB #9
AT2     LDA B,Y
        ANDA #$7F
        PSHS A
        LDA B,X
        ANDA #$80
        ORA ,S+
        STA B,Y
        INCB
        CMPB #11
        BLO AT2
        JSR DIRTY
        CLR TMP3
        INC DIRIDX
        BRA AT1

F17     JSR SETFCB      ; szukaj pierwszego
        LDA ADRV
        STA SRCHDRV
        LDX FCBP
        STX SRCHFCB
        CLR SRCHIDX
        BRA SRCH
F18     LDX SRCHFCB     ; szukaj nastepnego
        STX FCBP
        LDA SRCHDRV
        STA ADRV
SRCH    CLR IGNEX
        LDA SRCHIDX
        STA DIRIDX
        JSR FIND
        LBCS RETFF
        LDB DIRIDX
        INCB
        STB SRCHIDX
        LDX DMA
        LDB #32
SR1     LDA ,Y+
        STA ,X+
        DECB
        BNE SR1
        CLRA
        RTS

; ---------------------------------------------------------------------
;  Rekordy
; ---------------------------------------------------------------------
; rekord CR pliku FCBP -> D = sektor, TMP1 = przesuniecie w sektorze;
; C=1, gdy rekord nie ma bloku
RECADR  LDX FCBP
        LDB 32,X
        PSHS B
        LSRB
        LSRB
        LSRB
        ANDB #$FE       ; 2 * (CR / 16)
        ABX
        LDD 16,X        ; numer bloku
        BEQ RA0
        ASLB
        ROLA
        ASLB
        ROLA
        ADDD #DSTART
        STD TMP2
        LDB ,S
        LSRB
        LSRB
        ANDB #3         ; sektor w bloku
        CLRA
        ADDD TMP2
        STD TMP2
        PULS B
        ANDB #3
        LDA #128
        MUL
        STD TMP1
        LDD TMP2
        ANDCC #$FE
        RTS
RA0     PULS B
        ORCC #1
        RTS

; przejdz do nastepnej czesci pliku; C=1, gdy jej nie ma (FCB wyzerowany)
NEXTEXT JSR CLOSE
        LDX FCBP
        INC 12,X
        LDA 12,X
        CMPA #32
        BLO NE1
        CLR 12,X
        INC 14,X
NE1     CLR IGNEX
        CLR DIRIDX
        JSR FIND
        BCS NE2
        LDX FCBP
        LDB #15
NE3     LDA B,Y
        STA B,X
        INCB
        CMPB #32
        BLO NE3
        CLR 32,X
        CLR 13,X
        ANDCC #$FE
        RTS
NE2     LDX FCBP
        LDB #15
NE4     CLR B,X
        INCB
        CMPB #33
        BLO NE4
        ORCC #1
        RTS

; czytaj rekord CR do DMA -> A=0 ok, 1 koniec
RDREC   LDX FCBP
        LDB 32,X
        CMPB #128
        BLO RR1
        BSR NEXTEXT
        BCS REOF
RR1     LDX FCBP
        LDB 32,X
        CMPB 15,X
        BHS REOF
        JSR RECADR
        BCS REOF
        JSR RDSEC
        LDD TMP1
        LEAX D,X
        LDY DMA
        LDB #128
RR2     LDA ,X+
        STA ,Y+
        DECB
        BNE RR2
        LDX FCBP
        INC 32,X
        CLRA
        RTS
REOF    LDA #1
        RTS

; zapisz rekord CR z DMA -> A=0 ok, 2 dysk pelny
WRREC   LDX FCBP
        LDB 32,X
        CMPB #128
        BLO WR1
        JSR NEXTEXT     ; brak czesci: powstanie przy zamknieciu
WR1     LDX FCBP
        LDB 32,X
        LSRB
        LSRB
        LSRB
        ANDB #$FE
        ABX
        TFR X,Y         ; Y = FCB + 2 * numer bloku w czesci
        LDD 16,Y
        BNE WR2
        JSR ALLOC
        BCS WFULL
        STD 16,Y
        LDX FCBP
        LDA #$80
        ORA 13,X
        STA 13,X
WR2     JSR RECADR
        JSR RDSEC
        LDD TMP1
        LEAX D,X
        LDY DMA
        LDB #128
WR3     LDA ,Y+
        STA ,X+
        DECB
        BNE WR3
        JSR DIRTY
        LDX FCBP
        LDB 32,X
        INCB
        CMPB 15,X
        BLS WR4
        STB 15,X
WR4     STB 32,X
        LDA #$80
        ORA 13,X
        STA 13,X
        CLRA
        RTS
WFULL   LDA #2
        RTS

F20     JSR SETFCB
        JMP RDREC

F21     JSR SETFCB
        BRA WRREC

; ustaw CR i czesc pliku wg numeru rekordu swobodnego
; -> A=0 ok, 4 czesc nie istnieje, 6 numer poza zakresem; TMP3 = CR
SEEK    LDX FCBP
        TST 33,X
        BNE SKBAD
        LDB 35,X
        ANDB #$7F
        STB TMP3
        LDD 34,X        ; czesc = numer / 128
        ASLB
        ROLA
        STA TMP2+1
        LDA #0
        ROLA
        STA TMP2
        TFR X,Y
        BSR EXTNO2
        CMPD TMP2
        BEQ SKSAME
        JSR CLOSE
        LDX FCBP
        LDD TMP2
        ANDB #31
        STB 12,X
        LDD TMP2
        LSRA
        RORB
        LSRA
        RORB
        LSRA
        RORB
        LSRA
        RORB
        LSRA
        RORB
        STB 14,X
        CLR IGNEX
        CLR DIRIDX
        JSR FIND
        BCS SKNEW
        LDX FCBP
        LDB #15
SK1     LDA B,Y
        STA B,X
        INCB
        CMPB #32
        BLO SK1
        CLR 13,X
SKSAME  LDX FCBP
        LDA TMP3
        STA 32,X
        CLRA
        RTS
SKNEW   LDX FCBP
        LDB #15
SK2     CLR B,X
        INCB
        CMPB #32
        BLO SK2
        CLR 13,X
        LDA TMP3
        STA 32,X
        LDA #4
        RTS
SKBAD   LDA #6
        RTS

EXTNO2  JMP EXTNO

F33     JSR SETFCB      ; czytaj swobodnie
        JSR SEEK
        TSTA
        BNE F33R
        JSR RDREC
RNDCR   PSHS A
        LDX FCBP
        LDA TMP3
        STA 32,X
        PULS A
F33R    RTS

F34     JSR SETFCB      ; zapisz swobodnie
        JSR SEEK
        CMPA #6
        BEQ F33R
        JSR WRREC
        BRA RNDCR

F35     JSR SETFCB      ; rozmiar pliku
        LDA #1
        STA IGNEX
        LDD #0
        STD TMP2
        CLR DIRIDX
SZ1     JSR FIND
        BCS SZEND
        BSR EXTNO2
        JSR SHL7
        ADDB 15,Y
        ADCA #0
        CMPD TMP2
        BLS SZ2
        STD TMP2
SZ2     INC DIRIDX
        BRA SZ1
SZEND   LDX FCBP
        CLR 33,X
        LDD TMP2
        STD 34,X
        CLRA
        RTS

F36     LDY ARGX        ; numer biezacego rekordu
        BSR EXTNO2
        JSR SHL7
        ADDB 32,Y
        ADCA #0
        STD 34,Y
        CLR 33,Y
        CLRA
        RTS

; =====================================================================
;  CCP - wiersz polecen
; =====================================================================
CCP     LDS #STACKT
        LDA LASTOUT     ; nowa linia, jesli kursor nie jest na poczatku
        CMPA #10
        BEQ CCP0
        JSR OCRLF
CCP0        LDA CURDRV
        ADDA #'A'
        JSR OUTC
        LDA #'>'
        JSR OUTC
        LDA #126
        STA CCPBUF
        LDX #CCPBUF
        LDB #C_LINE
        JSR BDOS
        JSR OCRLF
        LDX #CCPBUF+2   ; zakoncz zerem, zamien na wielkie litery
        LDB CCPBUF+1
        CLR B,X
CU1     LDA ,X
        BEQ CU3
        CMPA #'a'
        BLO CU2
        CMPA #'z'
        BHI CU2
        SUBA #32
        STA ,X
CU2     LEAX 1,X
        BRA CU1
CU3     LDU #CCPBUF+2
        JSR SKIPSP
        LDA ,U
        BEQ CCP
        LDX #CMDFCB
        JSR PARSE
        STU CCPP
        LDX #CMDFCB
        LDA 1,X
        CMPA #' '
        BNE CC2
        LDA ,X          ; samo "d:" - zmiana dysku
        BEQ CCERR
        JSR SKIPSP
        TST ,U
        BNE CCERR
        LDA CMDFCB
        DECA
        LDB #DRV_SET
        JSR BDOS
        BRA CCP
CC2     TST ,X
        BNE TRANS       ; z dyskiem: zawsze program
        LDA 9,X
        CMPA #' '
        BNE TRANS
        LDY #CMDTAB
CC3     TST ,Y
        BEQ TRANS
        LDX #CMDFCB+1
        CLRB
CC4     LDA ,X+
        CMPA B,Y
        BNE CC5
        INCB
        CMPB #8
        BLO CC4
        LDU CCPP
        JMP [8,Y]
CC5     LEAY 10,Y
        BRA CC3

CCERR   LDX #CMDFCB     ; NAZWA?
        JSR PRNAME
        LDA #'?'
        JSR OUTC
        JMP CCP

CMDTAB  FCC "DIR     "
        FDB C_DIR
        FCC "TYPE    "
        FDB C_TYPE
        FCC "ERA     "
        FDB C_ERA
        FCC "REN     "
        FDB C_REN
        FCC "SAVE    "
        FDB C_SAVE
        FCC "BYE     "
        FDB C_BYE
        FCB 0

; ---------------------------------------------------------------------
;  Program .COM
; ---------------------------------------------------------------------
TRANS   TST AMBIG
        BNE CCERR
        LDX #CMDFCB
        LDA 9,X
        CMPA #' '
        BEQ TR0
        LDD 9,X         ; podany typ musi byc COM
        CMPD #$434F     ; "CO"
        BNE CCERR
        LDA 11,X
        CMPA #'M'
        BNE CCERR
TR0     LDD #$434F
        STD 9,X
        LDA #'M'
        STA 11,X
        LDB #F_OPEN
        JSR BDOS
        TSTA
        BPL TRLOAD
        LDX #CMDFCB     ; nie ma: sprobuj z A:
        TST ,X
        BNE TRERR
        TST CURDRV
        BEQ TRERR
        LDA #1
        STA ,X
        LDB #F_OPEN
        JSR BDOS
        TSTA
        BPL TRLOAD
TRERR   LDD #$2020      ; NAZWA? (bez typu)
        STD CMDFCB+9
        STA CMDFCB+11
        JMP CCERR
TRLOAD  LDD #TPA
        STD SVPTR
TL1     LDX SVPTR
        CMPX #TPATOP
        BHS TLBIG
        LDB #F_DMA
        JSR BDOS
        LDX #CMDFCB
        LDB #F_READ
        JSR BDOS
        TSTA
        BNE TLDONE
        LDD SVPTR
        ADDD #128
        STD SVPTR
        BRA TL1
TLBIG   LDX #TBUF       ; czy plik ma jeszcze cos?
        LDB #F_DMA
        JSR BDOS
        LDX #CMDFCB
        LDB #F_READ
        JSR BDOS
        TSTA
        BNE TLDONE
        LDX #MBIG
        JMP CMSG
TLDONE  LDX #TBUF
        LDB #F_DMA
        JSR BDOS
        LDU CCPP        ; reszta linii -> $0080: [dlugosc][tekst][0]
        LDX #TBUF+1
        CLRB
TA1     LDA ,U+
        BEQ TA2
        STA ,X+
        INCB
        CMPB #126
        BLO TA1
TA2     CLR ,X
        STB TBUF
        LDU CCPP        ; argumenty jako FCB 1 i 2
        LDX #FCB1
        JSR PARSE
        LDX #TMPFCB
        JSR PARSE
        LDX #TMPFCB
        LDY #FCB2
        LDB #16
TA3     LDA ,X+
        STA ,Y+
        DECB
        BNE TA3
        CLR LASTOUT     ; program moze pisac przez ROM, z pominieciem BDOS
        LDX #TBUF
        JSR TPA
        JMP WARMB

; ---------------------------------------------------------------------
;  Polecenia wbudowane (U = reszta linii)
; ---------------------------------------------------------------------
C_DIR   LDX #TMPFCB
        JSR PARSE
        LDX #TMPFCB
        LDA 1,X
        CMPA #' '
        BNE DI1
        LDB #11         ; bez wzorca: *.*
        LDA #'?'
DI0     STA B,X
        DECB
        BNE DI0
DI1     CLR 12,X
        CLR DCNT
        LDB #F_FIRST
DI2     LDX #TMPFCB
        JSR BDOS
        TSTA
        BMI DIEND
        LDA TBUF+10     ; plik systemowy - ukryty
        BMI DINEXT
        LDA DCNT
        ANDA #3
        BNE DI3
        TST DCNT
        BEQ DI4
        JSR OCRLF
DI4     LDA TMPFCB
        BEQ DI5
        DECA
        BRA DI6
DI5     LDA CURDRV
DI6     ADDA #'A'
        JSR OUTC
        LDA #':'
        JSR OUTC
        LDA #' '
        JSR OUTC
        BRA DI7
DI3     LDX #MSEP
        JSR OUTS
DI7     LDX #TBUF+1
        LDB #8
        BSR PRFLD
        LDA #' '
        JSR OUTC
        LDB #3
        BSR PRFLD
        INC DCNT
DINEXT  LDB #F_NEXT
        BRA DI2
DIEND   TST DCNT
        LBNE CCP
        LDX #MNOFILE
        JMP CMSG

; wypisz B znakow spod X (bez bitu 7)
PRFLD   LDA ,X+
        ANDA #$7F
        JSR OUTC
        DECB
        BNE PRFLD
        RTS

; wypisz nazwe z FCB X: NAZWA[.TYP]
PRNAME  PSHS X
        LEAX 1,X
        LDB #8
PN1     LDA ,X+
        ANDA #$7F
        CMPA #' '
        BEQ PN2
        JSR OUTC
PN2     DECB
        BNE PN1
        LDX ,S
        LDA 9,X
        ANDA #$7F
        CMPA #' '
        BEQ PN4
        LDA #'.'
        JSR OUTC
        LEAX 9,X
        LDB #3
PN3     LDA ,X+
        ANDA #$7F
        CMPA #' '
        BEQ PN5
        JSR OUTC
PN5     DECB
        BNE PN3
PN4     PULS X,PC

; nazwa jednoznaczna w TMPFCB? (inaczej blad skladni)
NEEDNM  LDA TMPFCB+1
        CMPA #' '
        BEQ CSYN
        TST AMBIG
        BNE CSYN
        RTS

CSYN    LDX #MSYNTAX
        BRA CMSG
CNOFILE LDX #MNOFILE
CMSG    JSR OUTS
        JMP CCP

C_TYPE  LDX #TMPFCB
        JSR PARSE
        BSR NEEDNM
        LDX #TMPFCB
        LDB #F_OPEN
        JSR BDOS
        TSTA
        BMI CNOFILE
TY1     LDX #TMPFCB
        LDB #F_READ
        JSR BDOS
        TSTA
        BNE TYEND
        LDY #TBUF
        LDA #128
        STA TCNT
TY2     LDA ,Y+
        CMPA #$1A       ; Ctrl+Z - koniec tekstu
        BEQ TYEND
        CMPA #13
        BEQ TY3
        CMPA #10
        BNE TY4
        JSR OCRLF
        BRA TY3
TY4     JSR OUTC
TY3     DEC TCNT
        BNE TY2
        LDB #C_STAT     ; Ctrl+C lub Esc przerywa; inne klawisze czekaja
        JSR BDOS        ; na nastepne polecenie
        TSTA
        BEQ TY1
        LDA KCHAR
        CMPA #3
        BEQ TYSTOP
        CMPA #27
        BNE TY1
TYSTOP  CLR KFULL
TYEND   JMP CCP

C_ERA   LDX #TMPFCB
        JSR PARSE
        LDA TMPFCB+1
        CMPA #' '
        BEQ CSYN
        LDX #TMPFCB+1   ; *.* ?
        LDB #11
ER1     LDA ,X+
        CMPA #'?'
        BNE ER3
        DECB
        BNE ER1
        LDX #MALL
        JSR OUTS
        LDB #C_READ
        JSR BDOS
        ANDA #$DF
        CMPA #'T'
        LBNE CCP
ER3     LDX #TMPFCB
        LDB #F_DEL
        JSR BDOS
        TSTA
        LBMI CNOFILE
        JMP CCP

C_REN   LDX #REN2       ; REN nowa=stara
        JSR PARSE
        LDA REN2+1
        CMPA #' '
        LBEQ CSYN
        TST AMBIG
        LBNE CSYN
        JSR SKIPSP
        LDA ,U+
        CMPA #'='
        LBNE CSYN
        LDX #TMPFCB
        JSR PARSE
        JSR NEEDNM
        LDA TMPFCB      ; nowa nazwa na tym samym dysku
        STA REN2
        LDX #REN2
        LDB #F_OPEN
        JSR BDOS
        TSTA
        BMI RE0
        LDX #MEXIST
        JMP CMSG
RE0     LDX #REN2+1
        LDY #TMPFCB+17
        LDB #11
RE1     LDA ,X+
        STA ,Y+
        DECB
        BNE RE1
        LDX #TMPFCB
        LDB #F_REN
        JSR BDOS
        TSTA
        LBMI CNOFILE
        JMP CCP

C_SAVE  JSR GETNUM      ; SAVE n plik
        LBCS CSYN
        CMPD #(TPATOP-TPA)/256
        LBHI CSYN
        ASLB            ; strony -> rekordy
        ROLA
        STD SVCNT
        LDX #TMPFCB
        JSR PARSE
        JSR NEEDNM
        LDX #TMPFCB
        LDB #F_DEL
        JSR BDOS
        LDX #TMPFCB
        LDB #F_MAKE
        JSR BDOS
        TSTA
        BPL SV0
        LDX #MDIRFUL
        JMP CMSG
SV0     LDD #TPA
        STD SVPTR
SV1     LDD SVCNT
        BEQ SVEND
        SUBD #1
        STD SVCNT
        LDX SVPTR
        LDB #F_DMA
        JSR BDOS
        LDX #TMPFCB
        LDB #F_WRITE
        JSR BDOS
        TSTA
        BNE SVFULL
        LDD SVPTR
        ADDD #128
        STD SVPTR
        BRA SV1
SVFULL  LDX #MFULL
        JSR OUTS
SVEND   LDX #TMPFCB
        LDB #F_CLOSE
        JSR BDOS
        LDX #TBUF
        LDB #F_DMA
        JSR BDOS
        JMP CCP

C_BYE   LDB #DRV_RST
        JSR BDOS
        CLR DSEL
        JMP WARM

; ---------------------------------------------------------------------
;  Analiza linii
; ---------------------------------------------------------------------
SKIPSP  LDA ,U
        CMPA #' '
        BNE SK9
        LEAU 1,U
        BRA SKIPSP
SK9     RTS

; liczba dziesietna spod U -> D, C=1 brak liczby
GETNUM  BSR SKIPSP
        LDA ,U
        CMPA #'0'
        BLO GNERR
        CMPA #'9'
        BHI GNERR
        LDD #0
        STD NUM
GN1     LDB ,U
        SUBB #'0'
        CMPB #9
        BHI GNEND
        PSHS B
        LDD NUM
        ASLB
        ROLA
        STD NUM2
        ASLB
        ROLA
        ASLB
        ROLA
        ADDD NUM2
        ADDB ,S+
        ADCA #0
        STD NUM
        LEAU 1,U
        BRA GN1
GNEND   LDD NUM
        ANDCC #$FE
        RTS
GNERR   ORCC #1
        RTS

; nazwa pliku spod U do FCB X ([d:]nazwa[.typ], * i ?); U za nazwa
PARSE   PSHS X
        CLR ,X
        LDB #11
        LDA #' '
PA0     STA B,X
        DECB
        BNE PA0
        LDB #12
PA1     CLR B,X
        INCB
        CMPB #FCBSIZE
        BLO PA1
        CLR AMBIG
        BSR SKIPSP
        LDA 1,U
        CMPA #':'
        BNE PA2
        LDA ,U
        CMPA #'A'
        BLO PA2
        CMPA #'P'
        BHI PA2
        SUBA #'@'
        STA ,X
        LEAU 2,U
PA2     LEAX 1,X
        LDB #8
        BSR PAFLD
        LDX ,S
        LDA ,U
        CMPA #'.'
        BNE PA3
        LEAU 1,U
        LEAX 9,X
        LDB #3
        BSR PAFLD
PA3     PULS X,PC

PAFLD   LDA ,U
        BSR ISDELIM
        BEQ PF9
        CMPA #'*'
        BEQ PFSTAR
        TSTB
        BEQ PF1         ; za dlugie - reszte pomin
        STA ,X+
        DECB
        CMPA #'?'
        BNE PF1
        STA AMBIG
PF1     LEAU 1,U
        BRA PAFLD
PFSTAR  LDA #'?'
        STA AMBIG
PF2     TSTB
        BEQ PF1
        STA ,X+
        DECB
        BRA PF2
PF9     RTS

; Z=1, jesli A konczy nazwe
ISDELIM PSHS X,B
        LDX #DELIMS
        LDB #NDELIM
ID1     CMPA ,X+
        BEQ ID9
        DECB
        BNE ID1
        ANDCC #$FB
ID9     PULS X,B,PC

DELIMS  FCB 0,' ','.',',','=','<','>','|',':',';','[',']','/'
NDELIM  EQU *-DELIMS

; ---------------------------------------------------------------------
;  Komunikaty
; ---------------------------------------------------------------------
MBANNER FCB 13,10
        FCC "PS/M 1.0 dla Maszyny 6809, programy: 44 KB"
        FCB 13,10,0
MBDOS   FCB 13,10
        FCC "Blad BDOS na "
        FCB 0
MCOLON  FCC ": "
        FCB 0
ERRTAB  FDB MEIO,MESEL,MEFMT,MERO,MENET
MEIO    FCC "ZLY SEKTOR"
        FCB 0
MESEL   FCC "BRAK DYSKU"
        FCB 0
MEFMT   FCC "NIE SFORMATOWANY"
        FCB 0
MERO    FCC "TYLKO DO ODCZYTU"
        FCB 0
MENET   FCC "SIEC NIE ODPOWIADA"
        FCB 0
MSEP    FCC " : "
        FCB 0
MNOFILE FCC "Brak pliku"
        FCB 0
MSYNTAX FCC "Zly argument"
        FCB 0
MEXIST  FCC "Plik juz istnieje"
        FCB 0
MALL    FCC "Usunac wszystkie pliki (T/N)? "
        FCB 0
MDIRFUL FCC "Katalog pelny"
        FCB 0
MFULL   FCC "Brak miejsca na dysku"
        FCB 0
MBIG    FCC "Za malo pamieci"
        FCB 0

SYSEND  EQU *
