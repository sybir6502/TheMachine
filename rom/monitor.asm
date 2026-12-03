; =====================================================================
;  MONITOR MASZYNY 6809  (ROM 8 KB, $E000-$FFFF, z dziura I/O $FF00-$FF7F)
; =====================================================================
;
;  Polecenia (liczby szesnastkowo):
;    D [adr [ile]]     zrzut pamieci
;    U [adr [ile]]     deasembler: ile rozkazow od adresu
;    E adr bb bb ...   wpisanie bajtow
;    F adr ile bb      wypelnienie pamieci
;    G adr             uruchomienie (JSR; RTS wraca do monitora)
;    M [okno strona]   MMU: pokaz / przypisz strone 16 KB do okna 0-3
;    L lba adr         odczyt sektora z dysku pod adres
;    W lba adr         zapis sektora z adresu na dysk
;    B [nazwa]         start systemu z dysku (sektor 0); z nazwa: najpierw
;                      podlacza dysk z biblioteki do napedu 0
;    I                 informacje o maszynie
;    N [nr [siec]]     numer stacji i nazwa sieci
;    C                 kontynuacja programu przerwanego Ctrl+B (NMI) lub SWI
;    strzalki gora/dol (na pustej linii, po D lub U) - przewijanie
;    Q                 wyjscie z emulatora
;    H lub ?           pomoc
;
;  Uklad RAM (strona 0, okno 0 - nalezy jej nie przelaczac):
;    $0000-$00FF  wolne (strona bezposrednia programow)
;    $0100-$01FF  zmienne monitora i wektory przerwan w RAM
;    $0200-$02FF  bufor linii
;    $0300-$04FF  bufor sektora
;    $0500-$07FF  stos systemowy (szczyt $0800)
;    $0800-...    programy uzytkownika (zalecany adres $1000)
; =====================================================================

; ---- rejestry wejscia/wyjscia ----
SYSCTL  EQU $FF00
EXITREG EQU $FF01
MACHID  EQU $FF02
RAMPGS  EQU $FF03
MMU     EQU $FF08
TSTAT   EQU $FF10
TDATA   EQU $FF11
DCMD    EQU $FF20
DLBA    EQU $FF21
DSEL    EQU $FF2A
DDMA    EQU $FF25
DSIZE   EQU $FF27
NVADR   EQU $FF52       ; pamiec ustawien: numer bajtu
NVDAT   EQU $FF53       ;  wartosc (numer + 1 po kazdym dostepie)
NV_STN  EQU 2           ;  bajt 2 = numer stacji, 3-18 = nazwa sieci

; ---- RAM ----
SWI3V   EQU $0100       ; wektory przerwan w RAM (JMP [wektor])
SWI2V   EQU $0102
FIRQV   EQU $0104
IRQV    EQU $0106
SWIV    EQU $0108
NMIV    EQU $010A
TMPW    EQU $0110
TMPC    EQU $0112
MAXLEN  EQU $0113
LASTAD  EQU $0114
CNT     EQU $0116
LBA     EQU $0118
ADDR    EQU $011A
VAL     EQU $011C
LASTU   EQU $0120       ; deasembler: nastepny adres
DAST    EQU $0122       ;  poczatek biezacego rozkazu
OPBP    EQU $0124       ;  wskaznik w OPBUF
DAPG    EQU $0126       ;  strona kodu: 0, 2 ($10) lub 3 ($11)
DAOP    EQU $0127       ;  kod rozkazu
DAMN    EQU $0128       ;  numer mnemonika
DAPB    EQU $0129       ;  bajt trybu indeksowego / lista rejestrow
DACNT   EQU $012A
DAFLG   EQU $012B
OPBUF   EQU $0130       ;  tekst argumentu (32 bajty)
CURU    EQU $0150       ; U: poczatek ostatnio wypisanego rozkazu
CURD    EQU $0152       ; D: poczatek ostatnio wypisanej linii
MONSTK  EQU $0154       ; szczyt stosu monitora; po przerwaniu - ramka programu
LASTC   EQU $0156       ; ostatnie polecenie (strzalki dzialaja po D i U)
PVTRY   EQU $0157       ; szukanie poprzedniego rozkazu
PVX     EQU $0159
PVD     EQU $015B
SNDMIX  EQU $015D       ; rejestr 7 dzwieku sprzed przerwania
HIDX    EQU $015E       ; U: historia 16 pokazanych rozkazow (indeks,
UHIST   EQU $0160       ;  adresy $0160-$017F) - do dokladnego cofania
LINEBUF EQU $0200
SECBUF  EQU $0300
STACK   EQU $0800
PSGSEL  EQU $FF60
PSGDAT  EQU $FF61

BOOTMAG EQU $4D39       ; "M9" - sygnatura sektora startowego

        ORG $F000

; =====================================================================
;  Tablica skokow API (stale adresy dla programow uzytkownika)
; =====================================================================
        JMP WARM        ; $F000  powrot do monitora
        JMP GETC        ; $F003  czekaj na znak -> A
        JMP PUTC        ; $F006  wyslij znak z A
        JMP PUTS        ; $F009  wypisz napis z X (zakonczony 0)
        JMP PUTHEX      ; $F00C  wypisz A szesnastkowo
        JMP CRLF        ; $F00F  nowa linia
        JMP CHKC        ; $F012  C=1 i A=znak, jesli jakis czeka
        JMP DREAD       ; $F015  czytaj sektor: D=LBA, X=adres; C=1 blad
        JMP DWRITE      ; $F018  zapisz sektor: D=LBA, X=adres; C=1 blad
        JMP GETLINE     ; $F01B  czytaj linie: X=bufor, B=maks; -> B=dlugosc
        JMP PUTHEX4     ; $F01E  wypisz D szesnastkowo

; =====================================================================
;  Start
; =====================================================================
RESET   LDS #STACK
        LDA #1
        STA SYSCTL      ; ROM wlaczony
        CLR MMU
        LDA #1
        STA MMU+1
        INCA
        STA MMU+2
        INCA
        STA MMU+3
        LDX #NOINT      ; domyslne obsluzenia przerwan
        STX SWI3V
        STX SWI2V
        STX FIRQV
        STX IRQV
        LDX #BRKPT
        STX SWIV
        LDX #NMIBRK     ; Ctrl+B: przerwanie programu
        STX NMIV
        LDX #USERORG
        STX LASTAD
        STX LASTU
        LDX #BANNER
        JSR PUTS
        JSR CMD_I
WARM    JMP WARM2
MAIN    LDX #PROMPT
        JSR PUTS
        LDX #LINEBUF
        LDB #72
        JSR GETLINE
        LDX #LINEBUF
        JSR SKIPSP
        LDA ,X+
        BEQ MAIN
        ANDA #$DF       ; wielkie litery
        LDY #CMDTAB
FINDCMD TST ,Y
        BEQ UNKNOWN
        CMPA ,Y
        BEQ FOUND
        LEAY 3,Y
        BRA FINDCMD
FOUND   STA LASTC
        JSR [1,Y]
        BRA MAIN
UNKNOWN CMPA #'?'&$DF
        BEQ HELPJ
ERROR   LDX #ERRMSG
        JSR PUTS
        LDS MONSTK
        BRA MAIN
HELPJ   JSR HELP
        BRA MAIN

USERORG EQU $1000

CMDTAB  FCB 'D'
        FDB CMD_D
        FCB 'U'
        FDB CMD_U
        FCB 'E'
        FDB CMD_E
        FCB 'F'
        FDB CMD_F
        FCB 'G'
        FDB CMD_G
        FCB 'M'
        FDB CMD_M
        FCB 'L'
        FDB CMD_L
        FCB 'W'
        FDB CMD_W
        FCB 'B'
        FDB CMD_B
        FCB 'I'
        FDB CMD_I
        FCB 'N'
        FDB CMD_N
        FCB 'C'
        FDB CMD_C
        FCB 'Q'
        FDB CMD_Q
        FCB 'H'
        FDB HELP
        FCB 0

; =====================================================================
;  Polecenia
; =====================================================================

; D [adr [ile]]
CMD_D   JSR GETHEX
        BCS CD0
        STD LASTAD
CD0     JSR GETHEX
        BCC CD1
        LDD #$80
CD1     STD CNT
        LDY LASTAD
CDLINE  STY CURD
        JSR DLINE
        LDD CNT
        SUBD #16
        BLS CDEND
        STD CNT
        BRA CDLINE
CDEND   STY LASTAD
        RTS

; E adr bb bb ...
CMD_E   JSR GETHEX
        LBCS ERROR
        TFR D,Y
CE1     JSR GETHEX
        BCS CE2
        STB ,Y+
        BRA CE1
CE2     STY LASTAD
        RTS

; F adr ile bb
CMD_F   JSR GETHEX
        LBCS ERROR
        STD ADDR
        JSR GETHEX
        LBCS ERROR
        STD CNT
        JSR GETHEX
        LBCS ERROR
        LDY ADDR
        LDX CNT
        BEQ CF2
CF1     STB ,Y+
        LEAX -1,X
        BNE CF1
CF2     RTS

; G adr
CMD_G   JSR GETHEX
        BCC CG1
        LDD LASTAD
CG1     TFR D,Y
        JSR CRLF
        JSR ,Y
        RTS

; M [okno strona]
CMD_M   JSR GETHEX
        BCS CMSHOW
        CMPD #3
        LBHI ERROR
        STB VAL
        JSR GETHEX
        LBCS ERROR
        LDY #MMU
        LDA VAL
        STB A,Y
CMSHOW  LDX #MMUMSG
        JSR PUTS
        LDY #MMU
        LDB #4
CMS1    LDA #' '
        JSR PUTC
        LDA ,Y+
        JSR PUTHEX
        DECB
        BNE CMS1
        JMP CRLF

; L lba adr
CMD_L   BSR LBAADR
        JSR DREAD
        BRA DSKRES
; W lba adr
CMD_W   BSR LBAADR
        JSR DWRITE
DSKRES  LBCS DSKERR
        RTS
LBAADR  JSR GETHEX
        LBCS ERROR
        STD LBA
        JSR GETHEX
        LBCS ERROR
        TFR D,X
        LDD LBA
        RTS

; B [nazwa] - start z dysku (z nazwa: dysk z biblioteki do napedu 0)
;  Sektor 0: "M9", adres ladowania, adres startu, liczba sektorow (od LBA 1)
CMD_B   JSR SKIPSP
        TSTA
        BEQ CBOOT
        LDU #SECBUF     ; rekord biblioteki: nazwa, reszta zera
        LDB #64
CBZ     CLR ,U+
        DECB
        BNE CBZ
        LDU #SECBUF
        LDB #15
CBN     LDA ,X+
        BEQ CBM
        CMPA #' '
        BEQ CBM
        CMPA #'a'
        BLO CBN1
        SUBA #$20
CBN1    STA ,U+
        DECB
        BNE CBN
CBM     CLR DSEL
        LDX #SECBUF
        STX DDMA
        LDA #$13        ; podlacz do napedu 0
        STA DCMD
        LDA DCMD
        BITA #$40
        BEQ CBOOT
        LDX #NODSKM
        JMP PUTS
CBOOT   LDX #SECBUF
        LDD #0
        JSR DREAD
        LBCS DSKERR
        LDD SECBUF
        CMPD #BOOTMAG
        BNE NOBOOT
        LDD SECBUF+6
        STD CNT
        LDX SECBUF+2
        LDD #1
        STD LBA
CB1     LDD CNT
        BEQ CBGO
        LDD LBA
        JSR DREAD
        BCS DSKERR
        LEAX 512,X
        LDD LBA
        ADDD #1
        STD LBA
        LDD CNT
        SUBD #1
        STD CNT
        BRA CB1
CBGO    LDX #BOOTMSG
        JSR PUTS
        LDD SECBUF+4
        JSR PUTHEX4
        JSR CRLF
        LDY SECBUF+4
        JMP ,Y          ; program konczy sie RTS -> powrot do MAIN
NOBOOT  LDX #NOBOOTM
        JMP PUTS
DSKERR  LDX #DSKERRM
        JMP PUTS

; I - informacje
INFO    LDX #INFOMSG
        JSR PUTS
        CLRA
        LDB RAMPGS
        BNE IN1
        INCA            ; 0 = 256 stron
IN1     ASLB            ; * 16 KB
        ROLA
        ASLB
        ROLA
        ASLB
        ROLA
        ASLB
        ROLA
        JSR PUTDEC
        LDX #KBMSG
        JSR PUTS
        LDA DCMD
        BMI IN2
        LDX #NODISK
        JMP PUTS
IN2     LDX #DISKMSG
        JSR PUTS
        LDA DSIZE
        JSR PUTHEX
        LDD DSIZE+1
        JSR PUTHEX4
        LDX #SECTMSG
        JMP PUTS

; I - informacje: RAM, dysk, stacja sieci
CMD_I   BSR INFO
        BRA CNSHOW

; N [nr [siec]] - numer stacji (1-254, dziesietnie; 0 = siec wylaczona)
;  i nazwa sieci (do 16 znakow) w pamieci ustawien. Bez argumentow - pokaz.
CMD_N   JSR GETDEC
        BCS CNSHOW
        TSTA
        BNE CNERR
        INCB
        BEQ CNERR       ; 255 = wszyscy - niedozwolony
        DECB
        LDA #NV_STN
        STA NVADR
        STB NVDAT       ; dalej NVADR wskazuje nazwe sieci
        JSR SKIPSP
        TST ,X
        BEQ CNSHOW      ; bez nazwy - nazwa bez zmian
        LDB #16
CN1     LDA ,X
        CMPA #' '
        BHI CN2
        CLRA            ; koniec nazwy - reszta zerami
        BRA CN3
CN2     LEAX 1,X
        CMPA #'a'
        BLO CN3
        CMPA #'z'
        BHI CN3
        ANDA #$DF
CN3     STA NVDAT
        DECB
        BNE CN1
CNSHOW  LDX #STNMSG
        JSR PUTS
        LDA #NV_STN
        STA NVADR
        LDB NVDAT
        BEQ CNOFF
        CLRA
        JSR PUTDEC
        LDX #NETMSG
        JSR PUTS
        LDB #16
CN4     LDA NVDAT
        BEQ CN5
        JSR PUTC
        DECB
        BNE CN4
CN5     JMP CRLF
CNOFF   LDX #OFFMSG
        JMP PUTS
CNERR   JMP ERROR

CMD_Q   CLR EXITREG
        RTS

HELP    LDX #HELPMSG
        JMP PUTS

; =====================================================================
;  Pulapka SWI: wypisanie rejestrow i powrot do monitora
; =====================================================================

; =====================================================================
;  Procedury wejscia/wyjscia
; =====================================================================
PUTC    PSHS A
PC1     LDA TSTAT
        BITA #2
        BEQ PC1
        PULS A
        STA TDATA
        RTS

GETC    LDA TSTAT
        BITA #1
        BEQ GETC
        LDA TDATA
        RTS

CHKC    LDA TSTAT
        BITA #1
        BEQ CK0
        LDA TDATA
        ORCC #1
        RTS
CK0     ANDCC #$FE
        RTS

PUTS    LDA ,X+
        BEQ PS1
        BSR PUTC
        BRA PUTS
PS1     RTS

CRLF    PSHS A
        LDA #13
        BSR PUTC
        LDA #10
        BSR PUTC
        PULS A,PC

PUTHEX4 PSHS B
        BSR PUTHEX
        PULS A
PUTHEX  PSHS A
        LSRA
        LSRA
        LSRA
        LSRA
        BSR PUTNIB
        PULS A
PUTNIB  PSHS A
        ANDA #$0F
        ADDA #'0'
        CMPA #'9'
        BLS PN1
        ADDA #7
PN1     BSR PUTC
        PULS A,PC

; PUTDEC: D bez znaku dziesietnie
PUTDEC  PSHS X,Y
        LDX #DECTAB
        CLR TMPC        ; czy juz wypisano cyfre
PD1     LDY #0
PD2     CMPD ,X
        BLO PD3
        SUBD ,X
        LEAY 1,Y
        BRA PD2
PD3     PSHS D
        TFR Y,D
        TSTB
        BNE PD4
        TST TMPC
        BNE PD4
        LDA 1,X         ; ostatnia pozycja (jednosci) zawsze
        CMPA #1
        BNE PD5
PD4     INC TMPC
        TFR B,A
        ADDA #'0'
        JSR PUTC
PD5     PULS D
        LEAX 2,X
        TST 1,X
        BNE PD1
        PULS X,Y,PC
DECTAB  FDB 10000,1000,100,10,1,0

; GETLINE: X=bufor, B=maks. dlugosc. Echo, Backspace. Zwraca B=dlugosc.
GETLINE PSHS X
        STB MAXLEN
        CLRB
GL1     JSR GETC
        CMPA #13
        BEQ GLEND
        CMPA #10
        BEQ GLEND
        CMPA #8
        BEQ GLBS
        CMPA #127
        BEQ GLBS
        CMPA #27
        LBEQ GLESC
        CMPA #' '
        BLO GL1
        CMPB MAXLEN
        BHS GL1
        STA ,X+
        INCB
        JSR PUTC
        BRA GL1
GLBS    TSTB
        BEQ GL1
        DECB
        LEAX -1,X
        LDA #8
        JSR PUTC
        LDA #' '
        JSR PUTC
        LDA #8
        JSR PUTC
        BRA GL1
GLEND   CLR ,X
        JSR CRLF
        PULS X,PC

SKIPSP  LDA ,X
        CMPA #' '
        BNE SS1
        LEAX 1,X
        BRA SKIPSP
SS1     RTS

; GETHEX: X -> tekst. D = wartosc, C=0 ok; C=1 brak liczby.
GETHEX  BSR SKIPSP
        CLR TMPW
        CLR TMPW+1
        CLR TMPC
GH1     LDA ,X
        BSR HEXVAL
        BCS GHEND
        LEAX 1,X
        LDB #4
GH2     ASL TMPW+1
        ROL TMPW
        DECB
        BNE GH2
        ORA TMPW+1
        STA TMPW+1
        INC TMPC
        BRA GH1
GHEND   LDD TMPW
        TST TMPC
        BEQ GHERR
        ANDCC #$FE
        RTS
GHERR   ORCC #1
        RTS

; GETDEC: X -> tekst. D = wartosc dziesietna, C=0 ok; C=1 brak liczby.
GETDEC  BSR SKIPSP
        CLR TMPW
        CLR TMPW+1
        CLR TMPC
GD1     LDA ,X
        SUBA #'0'
        CMPA #9
        BHI GHEND
        LEAX 1,X
        PSHS A
        LDD TMPW
        ASLB
        ROLA
        PSHS D          ; 2n
        ASLB
        ROLA
        ASLB
        ROLA            ; 8n
        ADDD ,S++       ; 10n
        ADDB ,S+
        ADCA #0
        STD TMPW
        INC TMPC
        BRA GD1

HEXVAL  CMPA #'0'
        BLO HVBAD
        CMPA #'9'
        BLS HVDIG
        ANDA #$DF
        CMPA #'A'
        BLO HVBAD
        CMPA #'F'
        BHI HVBAD
        SUBA #'A'-10
        ANDCC #$FE
        RTS
HVDIG   SUBA #'0'
        ANDCC #$FE
        RTS
HVBAD   ORCC #1
        RTS

; DREAD / DWRITE: D = LBA (0-65535), X = adres w pamieci. C=1 przy bledzie.
DREAD   PSHS B,A
        LDB #3
        BRA DIO
DWRITE  PSHS B,A
        LDB #4
DIO     CLR DLBA
        LDA ,S          ; starszy bajt LBA
        STA DLBA+1
        LDA 1,S         ; mlodszy bajt LBA
        STA DLBA+2
        STX DDMA
        STB DCMD        ; rozkaz DMA
        LDB DCMD        ; status
        BITB #$40
        PULS A,B        ; przywroc D (flagi bez zmian)
        BNE DERR
        ANDCC #$FE
        RTS
DERR    ORCC #1
        RTS

; =====================================================================
;  Obsluga przerwan - skoki przez wektory w RAM
; =====================================================================
V_SWI3  JMP [SWI3V]
V_SWI2  JMP [SWI2V]
V_FIRQ  JMP [FIRQV]
V_IRQ   JMP [IRQV]
V_SWI   JMP [SWIV]
V_NMI   JMP [NMIV]
NOINT   RTI

; =====================================================================
;  Teksty
; =====================================================================
BANNER  FCB 13,10
        FCC "MASZYNA 6809  monitor v0.1"
        FCB 13,10,0
INFOMSG FCC "RAM: "
        FCB 0
KBMSG   FCC " KB"
        FCB 13,10,0
NODISK  FCC "Dysk: brak"
        FCB 13,10,0
DISKMSG FCC "Dysk: $"
        FCB 0
SECTMSG FCC " sektorow"
        FCB 13,10,0
PROMPT  FCC "> "
        FCB 0
ERRMSG  FCC "?"
        FCB 13,10,0
MMUMSG  FCC "MMU:"
        FCB 0
DSKERRM FCC "Blad dysku"
        FCB 13,10,0
STNMSG  FCC "Stacja: "
        FCB 0
NETMSG  FCC ", siec "
        FCB 0
OFFMSG  FCC "brak"
        FCB 13,10,0
NOBOOTM FCC "Brak sektora startowego"
        FCB 13,10,0
NODSKM  FCC "Nie ma takiego dysku albo jest w innym napedzie"
        FCB 13,10,0
BOOTMSG FCC "Start od $"
        FCB 0
BRKMSG  FCB 13,10
        FCC "SWI"
        FCB 0
STOPMSG FCB 13,10
        FCC "STOP"
        FCB 0
REGNAME FCC " CC="
        FCB 0,1
        FCC " A="
        FCB 0,1
        FCC " B="
        FCB 0,1
        FCC " DP="
        FCB 0,1
        FCC " X="
        FCB 0,2
        FCC " Y="
        FCB 0,2
        FCC " U="
        FCB 0,2
        FCC " PC="
        FCB 0,2
        FCB 0
SMSG    FCC " S="
        FCB 0
; =====================================================================
;  U [adr [ile]] - deasembler: ile rozkazow (domyslnie $10) od adresu.
;  Bez adresu - dalej od miejsca, gdzie skonczylo poprzednie U.
;  Format: adres, bajty, mnemonik, argument (skladnia assemblera Maszyny).
; =====================================================================
CMD_U   JSR GETHEX
        BCS CU0
        STD LASTU
CU0     JSR GETHEX
        BCC CU1
        LDD #$10
CU1     STD CNT
        LDX LASTU
CU2     JSR ULINE
        LDD CNT
        SUBD #1
        STD CNT
        BNE CU2
        RTS

; PUTMN: wypisuje mnemonik nr B; zwraca B = liczba znakow
PUTMN   LDX #DANAMES
PM1     TSTB            ; pomin B nazw
        BEQ PM3
PM2     LDA ,X+
        BPL PM2
        DECB
        BRA PM1
PM3     LDA ,X+
        PSHS A
        ANDA #$7F
        JSR PUTC
        INCB
        PULS A
        TSTA
        BPL PM3
        RTS

; DIS1: rozklada rozkaz pod X. Wynik: DAMN = numer mnemonika,
;  OPBUF = argument (tekst zakonczony 0), X = adres nastepnego rozkazu.
DIS1    STX DAST
        LDU #OPBUF
        STU OPBP
        CLR ,U
        CLR DAPG
        LDA ,X+
        CMPA #$10
        BNE DI1
        LDB #2
        BRA DI2
DI1     CMPA #$11
        BNE DI3
        LDB #3
DI2     STB DAPG
        LDA ,X+
DI3     STA DAOP
        LDB DAPG
        BNE DIPG
        LDU #DAOPS0     ; strona 0: tablica 256 bajtow
        TFR A,B
        CLRA
        LEAU D,U
        LDB ,U
        BRA DI5
DIPG    LDU #DAOPS2
        CMPB #2
        BEQ DI4
        LDU #DAOPS3
DI4     LDB ,U          ; szukaj (kod, mnemonik)
        BEQ DI5         ; koniec listy: nieznany
        CMPB DAOP
        BEQ DI4A
        LEAU 2,U
        BRA DI4
DI4A    LDB 1,U
DI5     STB DAMN
        BNE DIMODE
        LDX DAST        ; nieznany kod: jeden bajt
        LEAX 1,X
        RTS

; tryb adresowania wg kodu (DAOP) i strony (DAPG)
DIMODE  LDA DAOP
        TST DAPG
        BEQ DM0
        CMPA #$3F       ; strony 2 i 3
        LBEQ DMINH
        CMPA #$30
        LBLO DMR16       ; LBcc
        BRA DMCOL16
DM0     CMPA #$10
        BLO DMDIR
        CMPA #$16
        LBEQ DMR16
        CMPA #$17
        LBEQ DMR16
        CMPA #$1A
        BEQ DMIM8
        CMPA #$1C
        BEQ DMIM8
        CMPA #$3C
        BEQ DMIM8
        CMPA #$1E
        LBEQ DMPAIR
        CMPA #$1F
        LBEQ DMPAIR
        CMPA #$8D
        BEQ DMR8
        CMPA #$20
        BLO DMINH
        CMPA #$30
        BLO DMR8
        CMPA #$34
        BLO DMIDX
        CMPA #$36
        LBLO DMLSTS
        CMPA #$38
        LBLO DMLSTU
        CMPA #$60
        BLO DMINH
        CMPA #$70
        BLO DMIDX
        CMPA #$80
        BLO DMEXT
        ANDA #$0F       ; $80-$FF: kolumna 0 = natychmiastowy 8 lub 16 bit
        CMPA #$03
        BEQ DMCOL16
        CMPA #$0C
        BEQ DMCOL16
        CMPA #$0E
        BEQ DMCOL16
        LDA DAOP        ; 8-bitowy natychmiastowy
        BSR DMCOL
        BNE DMRET
DMIM8   LDA #'#'
        JSR OPCH
        LDA ,X+
        JMP OPHEX2
DMCOL16 LDA DAOP
        BSR DMCOL
        BNE DMRET
        LDA #'#'
        JSR OPCH
        LDD ,X++
        JMP OPHEX4
DMINH   RTS
DMDIR   LDA #'<'
        JSR OPCH
        LDA ,X+
        JMP OPHEX2
DMEXT   LDD ,X++        ; adres $00xx: ">" (inaczej assembler wybralby tryb bezposredni)
        TSTA
        BNE DME1
        JSR OPGT
DME1    JMP OPHEX4
DMR8    LDB ,X+
        SEX
        BRA DMR
DMR16   LDD ,X++
DMR     PSHS X
        ADDD ,S++       ; cel = adres po rozkazie + przesuniecie
        JMP OPHEX4
DMIDX   JMP DIIDX
DMPAIR  JMP DIPAIR
; DMCOL: kolumna kodu $80-$FF (b5-4) inna niz 0 -> obsluguje bezp./ind./rozsz.,
;  wraca z Z=0 (wynik gotowy); kolumna 0 -> Z=1 (tryb natychmiastowy)
DMCOL   ANDA #$30
        BEQ DMC0
        LEAS 2,S        ; bez powrotu do wywolujacego: od razu z DIS1
        CMPA #$10
        BEQ DMDIR
        CMPA #$20
        BEQ DMIDX
        BRA DMEXT
DMC0    RTS
DMRET   RTS

; ---- tryb indeksowy ----
DIIDX   LDB ,X+         ; bajt trybu
        STB DAPB
        BITB #$80
        BNE DX1
        ANDB #$1F       ; przesuniecie 5-bitowe ze znakiem
        BITB #$10
        BEQ DX0
        ORB #$E0
DX0     TFR B,A
        JSR OPSHEX
        LBRA DXREG
DX1     BITB #$10
        BEQ DX2
        LDA #'['
        JSR OPCH
DX2     LDB DAPB
        ANDB #$0F
        ASLB
        LDU #DXTAB
        JMP [B,U]
DXTAB   FDB DXINC1,DXINC2,DXDEC1,DXDEC2,DXZERO,DXB,DXA,DXBAD
        FDB DXN8,DXN16,DXBAD,DXD,DXP8,DXP16,DXBAD,DXEXTI
DXINC1  JSR DXINDCK     ; [,R+] nie istnieje
        JSR DXCOMMA
        JSR DXRCH
        LDA #'+'
        LBRA DXEND1
DXINC2  JSR DXCOMMA
        JSR DXRCH
        LDA #'+'
        JSR OPCH
        LBRA DXEND1
DXDEC1  JSR DXINDCK     ; [,-R] nie istnieje
        JSR DXCOMMA
        LDA #'-'
        JSR OPCH
        LBRA DXREGE
DXDEC2  JSR DXCOMMA
        LDA #'-'
        JSR OPCH
        JSR OPCH
        LBRA DXREGE
DXZERO  BRA DXREG
DXB     LDA #'B'
        BRA DXACC
DXA     LDA #'A'
        BRA DXACC
DXD     LDA #'D'
DXACC   JSR OPCH
        BRA DXREG
DXN8    LDA ,X+         ; 8 bitow; gdy miesci sie w 5 bitach - wymuszenie "<"
        CMPA #-16
        BLT DXN8A
        CMPA #15
        BGT DXN8A
        PSHS A
        LDA #'<'
        JSR OPCH
        PULS A
DXN8A   JSR OPSHEX
        BRA DXREG
DXN16   LDD ,X++        ; 16 bitow; gdy miesci sie w 8 - wymuszenie ">"
        JSR FITS8
        BNE DXN16A
        JSR OPGT
DXN16A  JSR OPHEX4
        BRA DXREG
DXP8    LDB ,X+
        SEX
        BRA DXP
DXP16   LDD ,X++
        BSR FITS8
        BNE DXP
        JSR OPGT
DXP     PSHS X          ; cel = adres po rozkazie + przesuniecie
        ADDD ,S++
        JSR OPHEX4
        LDU #SPCR
        JSR OPSTR
        BRA DXEND
DXEXTI  LDD ,X++
        LDB DAPB        ; bez nawiasow ($8F...) - nieudokumentowane
        BITB #$10
        BEQ DXBAD
        LDD -2,X
        JSR OPHEX4
        BRA DXEND
DXBAD   LDU #SQQQ
        BSR OPSTR
        BRA DXEND
DXREG   BSR DXCOMMA
DXREGE  BSR DXRCH
        BRA DXEND
DXEND1  JSR OPCH
DXEND   LDB DAPB
        BPL DXE9
        BITB #$10
        BEQ DXE9
        LDA #']'
        JSR OPCH
DXE9    RTS
DXCOMMA LDA #','
        JMP OPCH
; DXINDCK: tryb nie moze byc posredni - jesli jest, wypisz ??? i zakoncz
DXINDCK LDB DAPB
        BITB #$10
        BEQ DXI9
        LEAS 2,S
        JMP DXBAD
DXI9    RTS
; DXRCH: litera rejestru indeksowego z bajtu trybu
DXRCH   LDB DAPB
        LSRB
        LSRB
        LSRB
        LSRB
        LSRB
        ANDB #3
        LDU #SXYUS
        LDA B,U
        JMP OPCH

; FITS8: Z=1, gdy D (ze znakiem) miesci sie w -128..127. Zachowuje D.
FITS8   PSHS D
        TSTA
        BEQ FT1
        CMPA #$FF
        BNE FT9         ; Z=0
        TSTB            ; $FFxx: miesci sie, gdy b7 B = 1
        BMI FTY
        BRA FTN
FT1     TSTB            ; $00xx: miesci sie, gdy b7 B = 0
        BPL FTY
FTN     ANDCC #$FB
        BRA FT9
FTY     ORCC #$04
FT9     PULS D,PC

; OPGT: znak ">" (wymuszenie dluzszej formy)
OPGT    PSHS A
        LDA #'>'
        JSR OPCH
        PULS A,PC

; OPSTR: napis U (zakonczony 0) do argumentu
OPSTR   LDA ,U+
        BEQ OPS9
        JSR OPCH
        BRA OPSTR
OPS9    RTS

; ---- PSHS/PULS/PSHU/PULU: lista rejestrow ----
DMLSTS  LDU #SREGS
        BRA DML
DMLSTU  LDU #SREGU
DML     LDB ,X+
        STB DAPB
        LDA #8
        STA DACNT
        CLR DAFLG
DML1    LSR DAPB
        BCC DML3
        TST DAFLG
        BEQ DML2
        LDA #','
        JSR OPCH
DML2    INC DAFLG
        PSHS U
        BSR OPSTR
        PULS U
DML3    LDA ,U+         ; nastepna nazwa
        BNE DML3
        DEC DACNT
        BNE DML1
        RTS

; ---- TFR/EXG: para rejestrow ----
DIPAIR  LDB ,X+
        PSHS B
        LSRB
        LSRB
        LSRB
        LSRB
        BSR DPREG
        LDA #','
        JSR OPCH
        PULS B
        ANDB #$0F
DPREG   LDU #SPAIR      ; nazwy po 2 znaki (spacja = brak drugiej litery)
        ASLB
        LDA B,U
        JSR OPCH
        INCB
        LDA B,U
        CMPA #' '
        BEQ DPR9
        JMP OPCH
DPR9    RTS

; ---- zapis do bufora argumentu ----
OPCH    PSHS U
        LDU OPBP
        STA ,U+
        CLR ,U
        STU OPBP
        PULS U,PC
OPHEX4  PSHS D          ; D jako $xxxx
        LDA #'$'
        BSR OPCH
        LDA ,S
        BSR OPBYTE
        LDA 1,S
        BSR OPBYTE
        PULS D,PC
OPHEX2  PSHS A          ; A jako $xx
        LDA #'$'
        BSR OPCH
        PULS A
OPBYTE  PSHS A
        LSRA
        LSRA
        LSRA
        LSRA
        BSR OPNIB
        PULS A
OPNIB   ANDA #$0F
        ADDA #'0'
        CMPA #'9'
        BLS OPCH
        ADDA #7
        BRA OPCH
; OPSHEX: A jako liczba ze znakiem ($xx lub -$xx)
OPSHEX  TSTA
        BPL OPHEX2
        PSHS A
        LDA #'-'
        BSR OPCH
        PULS A
        NEGA
        BRA OPHEX2

SXYUS   FCC "XYUS"
SPCR    FCC ",PCR"
        FCB 0
SQQQ    FCC "???"
        FCB 0
SREGS   FCC "CC"
        FCB 0
        FCC "A"
        FCB 0
        FCC "B"
        FCB 0
        FCC "DP"
        FCB 0
        FCC "X"
        FCB 0
        FCC "Y"
        FCB 0
        FCC "U"
        FCB 0
        FCC "PC"
        FCB 0
SREGU   FCC "CC"
        FCB 0
        FCC "A"
        FCB 0
        FCC "B"
        FCB 0
        FCC "DP"
        FCB 0
        FCC "X"
        FCB 0
        FCC "Y"
        FCB 0
        FCC "S"
        FCB 0
        FCC "PC"
        FCB 0
SPAIR   FCC "D X Y U S PC? ? A B CCDP? ? ? ? "

; ---- tablice deasemblera (wygenerowane skryptem; 0 = nieznany kod) ----
; DAOPS0: numer mnemonika dla kodow strony 0 ($00-$FF)
DAOPS0  FCB 1,0,0,2,3,0,4,5,6,7,8,0,9,10,11,12  ; $00
        FCB 0,0,13,14,0,0,15,16,0,17,18,0,19,20,21,22  ; $10
        FCB 23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38  ; $20
        FCB 39,40,41,42,43,44,45,46,0,47,48,49,50,51,0,52  ; $30
        FCB 53,0,0,54,55,0,56,57,58,59,60,0,61,62,0,63  ; $40
        FCB 64,0,0,65,66,0,67,68,69,70,71,0,72,73,0,74  ; $50
        FCB 1,0,0,2,3,0,4,5,6,7,8,0,9,10,11,12  ; $60
        FCB 1,0,0,2,3,0,4,5,6,7,8,0,9,10,11,12  ; $70
        FCB 75,76,77,78,79,80,81,0,82,83,84,85,86,87,88,0  ; $80
        FCB 75,76,77,78,79,80,81,89,82,83,84,85,86,90,88,91  ; $90
        FCB 75,76,77,78,79,80,81,89,82,83,84,85,86,90,88,91  ; $A0
        FCB 75,76,77,78,79,80,81,89,82,83,84,85,86,90,88,91  ; $B0
        FCB 92,93,94,95,96,97,98,0,99,100,101,102,103,0,104,0  ; $C0
        FCB 92,93,94,95,96,97,98,105,99,100,101,102,103,106,104,107  ; $D0
        FCB 92,93,94,95,96,97,98,105,99,100,101,102,103,106,104,107  ; $E0
        FCB 92,93,94,95,96,97,98,105,99,100,101,102,103,106,104,107  ; $F0
; DAOPS2: pary (kod, numer mnemonika) strony 2 (prefiks $11), koniec 0
DAOPS2  FCB $21,108,$22,109,$23,110,$24,111,$25,112,$26,113,$27,114,$28,115
        FCB $29,116,$2A,117,$2B,118,$2C,119,$2D,120,$2E,121,$2F,122,$3F,123
        FCB $83,124,$8C,125,$8E,126,$93,124,$9C,125,$9E,126,$9F,127,$A3,124
        FCB $AC,125,$AE,126,$AF,127,$B3,124,$BC,125,$BE,126,$BF,127,$CE,128
        FCB $DE,128,$DF,129,$EE,128,$EF,129,$FE,128,$FF,129
        FCB 0
; DAOPS3: pary (kod, numer mnemonika) strony 3 (prefiks $12), koniec 0
DAOPS3  FCB $3F,130,$83,131,$8C,132,$93,131,$9C,132,$A3,131,$AC,132,$B3,131
        FCB $BC,132
        FCB 0
; DANAMES: mnemoniki; ostatnia litera ma ustawiony bit 7
DANAMES FCB '?','?','?'+$80,'N','E','G'+$80,'C','O','M'+$80,'L','S','R'+$80
        FCB 'R','O','R'+$80,'A','S','R'+$80,'A','S','L'+$80,'R','O','L'+$80
        FCB 'D','E','C'+$80,'I','N','C'+$80,'T','S','T'+$80,'J','M','P'+$80
        FCB 'C','L','R'+$80,'N','O','P'+$80,'S','Y','N','C'+$80,'L','B','R','A'+$80
        FCB 'L','B','S','R'+$80,'D','A','A'+$80,'O','R','C','C'+$80,'A','N','D','C','C'+$80
        FCB 'S','E','X'+$80,'E','X','G'+$80,'T','F','R'+$80,'B','R','A'+$80
        FCB 'B','R','N'+$80,'B','H','I'+$80,'B','L','S'+$80,'B','C','C'+$80
        FCB 'B','C','S'+$80,'B','N','E'+$80,'B','E','Q'+$80,'B','V','C'+$80
        FCB 'B','V','S'+$80,'B','P','L'+$80,'B','M','I'+$80,'B','G','E'+$80
        FCB 'B','L','T'+$80,'B','G','T'+$80,'B','L','E'+$80,'L','E','A','X'+$80
        FCB 'L','E','A','Y'+$80,'L','E','A','S'+$80,'L','E','A','U'+$80,'P','S','H','S'+$80
        FCB 'P','U','L','S'+$80,'P','S','H','U'+$80,'P','U','L','U'+$80,'R','T','S'+$80
        FCB 'A','B','X'+$80,'R','T','I'+$80,'C','W','A','I'+$80,'M','U','L'+$80
        FCB 'S','W','I'+$80,'N','E','G','A'+$80,'C','O','M','A'+$80,'L','S','R','A'+$80
        FCB 'R','O','R','A'+$80,'A','S','R','A'+$80,'A','S','L','A'+$80,'R','O','L','A'+$80
        FCB 'D','E','C','A'+$80,'I','N','C','A'+$80,'T','S','T','A'+$80,'C','L','R','A'+$80
        FCB 'N','E','G','B'+$80,'C','O','M','B'+$80,'L','S','R','B'+$80,'R','O','R','B'+$80
        FCB 'A','S','R','B'+$80,'A','S','L','B'+$80,'R','O','L','B'+$80,'D','E','C','B'+$80
        FCB 'I','N','C','B'+$80,'T','S','T','B'+$80,'C','L','R','B'+$80,'S','U','B','A'+$80
        FCB 'C','M','P','A'+$80,'S','B','C','A'+$80,'S','U','B','D'+$80,'A','N','D','A'+$80
        FCB 'B','I','T','A'+$80,'L','D','A'+$80,'E','O','R','A'+$80,'A','D','C','A'+$80
        FCB 'O','R','A'+$80,'A','D','D','A'+$80,'C','M','P','X'+$80,'B','S','R'+$80
        FCB 'L','D','X'+$80,'S','T','A'+$80,'J','S','R'+$80,'S','T','X'+$80
        FCB 'S','U','B','B'+$80,'C','M','P','B'+$80,'S','B','C','B'+$80,'A','D','D','D'+$80
        FCB 'A','N','D','B'+$80,'B','I','T','B'+$80,'L','D','B'+$80,'E','O','R','B'+$80
        FCB 'A','D','C','B'+$80,'O','R','B'+$80,'A','D','D','B'+$80,'L','D','D'+$80
        FCB 'L','D','U'+$80,'S','T','B'+$80,'S','T','D'+$80,'S','T','U'+$80
        FCB 'L','B','R','N'+$80,'L','B','H','I'+$80,'L','B','L','S'+$80,'L','B','C','C'+$80
        FCB 'L','B','C','S'+$80,'L','B','N','E'+$80,'L','B','E','Q'+$80,'L','B','V','C'+$80
        FCB 'L','B','V','S'+$80,'L','B','P','L'+$80,'L','B','M','I'+$80,'L','B','G','E'+$80
        FCB 'L','B','L','T'+$80,'L','B','G','T'+$80,'L','B','L','E'+$80,'S','W','I','2'+$80
        FCB 'C','M','P','D'+$80,'C','M','P','Y'+$80,'L','D','Y'+$80,'S','T','Y'+$80
        FCB 'L','D','S'+$80,'S','T','S'+$80,'S','W','I','3'+$80,'C','M','P','U'+$80
        FCB 'C','M','P','S'+$80

ROMEND  EQU *

; =====================================================================
;  Druga czesc ROM ($E000-$EFFF)
; =====================================================================
        ORG $E000

WARM2   LDX #STACK      ; powrot do monitora: koniec ewentualnego przerwania
        STX MONSTK
        TFR X,S
        CLR LASTC
        JMP MAIN

; ---------------------------------------------------------------------
;  Przerwanie programu: SWI (pulapka) albo NMI (Ctrl+B).
;  Ramka z rejestrami zostaje na stosie programu; monitor pracuje dalej
;  na stosie ponizej niej, wiec niczego programowi nie niszczy, a C
;  wznawia program dokladnie w miejscu przerwania.
; ---------------------------------------------------------------------
BRKPT   LDX #BRKMSG
        BRA BRK0
NMIBRK  LDX #STOPMSG
BRK0    LDD MONSTK
        CMPD #STACK
        BNE BRK1        ; przerwanie w trakcie przerwania - dzwiek juz wylaczony
        LDA #7          ; wycisz dzwiek, zapamietaj ustawienie
        STA PSGSEL
        LDA PSGDAT
        STA SNDMIX
        LDA #$3F
        STA PSGDAT
BRK1    STS MONSTK
        JSR PUTS
        LDX #REGNAME
        LDU MONSTK      ; U -> ramka stosu (CC,A,B,DP,X,Y,U,PC)
BR1     LDA ,X
        BEQ BR3
        JSR PUTS        ; nazwa rejestru, X -> za nia, potem bajt rozmiaru
        LDA ,X+
        CMPA #2
        BEQ BR2
        LDA ,U+
        JSR PUTHEX
        BRA BR1
BR2     LDD ,U++
        JSR PUTHEX4
        BRA BR1
BR3     LDX #SMSG
        JSR PUTS
        LDD MONSTK
        ADDD #12
        JSR PUTHEX4
        JSR CRLF
        CLR LASTC
        LDS MONSTK
        JMP MAIN

; C - kontynuacja przerwanego programu
CMD_C   LDX MONSTK
        CMPX #STACK
        LBEQ ERROR      ; nic nie przerwano
        LDD #STACK
        STD MONSTK
        LDA #7          ; przywroc dzwiek
        STA PSGSEL
        LDA SNDMIX
        STA PSGDAT
        TFR X,S
        RTI

; ---------------------------------------------------------------------
;  Strzalki w GETLINE: ESC [ A (gora) / ESC [ B (dol).
;  Na pustej linii polecen, po D lub U, przewijaja wydruk.
; ---------------------------------------------------------------------
GLESC   JSR GETC
        CMPA #'['
        LBNE GL1
        JSR GETC
        TSTB
        LBNE GL1        ; linia niepusta - pomin
        PSHS X
        BSR SCROLL
        PULS X
        CLRB
        JMP GL1

SCROLL  LDB LASTC
        CMPB #'U'
        BEQ SCU
        CMPB #'D'
        BNE SCX
        LDY CURD
        CMPA #'B'
        BEQ SD1
        CMPA #'A'
        BNE SCX
        LEAY -32,Y
SD1     LEAY 16,Y
        BSR SCRCR
        STY CURD
        JSR DLINE
        STY LASTAD
        BRA SCP
SCU     CMPA #'B'
        BEQ SU1
        CMPA #'A'
        BNE SCX
        BSR PREVI
        BRA SU2
SU1     LDX LASTU
SU2     BSR SCRCR
        JSR ULINE
SCP     LDX #PROMPT
        JMP PUTS
SCX     RTS

SCRCR   PSHS A          ; powrot na poczatek linii (nadpisanie znaku zachety)
        LDA #13
        JSR PUTC
        PULS A,PC

; PREVI: X = poczatek rozkazu poprzedzajacego CURU.
;  Najpierw historia: rozkaz juz pokazany, ktory konczy sie na CURU.
;  Inaczej zgadywanie - dlugosc rozkazow jest zmienna, wiec probujemy
;  deasemblowac od CURU-16, CURU-15, ... i bierzemy pierwszy start, ktorego
;  rozkazy (bez nieznanych kodow) trafiaja dokladnie w CURU.
PREVI   LDB #15
PH1     PSHS B
        ASLB
        LDU #UHIST
        LDX B,U
        STX PVX
        JSR DIS1
        PULS B
        CMPX CURU
        BNE PH2
        TST DAMN
        BEQ PH2
        LDX PVX
        RTS
PH2     DECB
        BPL PH1
        LDD CURU
        SUBD #16
        STD PVTRY
PV1     LDX PVTRY
PV2     STX PVX
        JSR DIS1        ; X -> nastepny rozkaz
        TST DAMN
        BEQ PVNXT       ; nieznany kod - to nie ten start
        CMPX CURU
        BEQ PVOK
        TFR X,D         ; jeszcze przed CURU?
        SUBD PVTRY
        STD PVD
        LDD CURU
        SUBD PVTRY
        CMPD PVD
        BHI PV2
PVNXT   LDX PVTRY       ; przeskoczylismy - zacznij bajt dalej
        LEAX 1,X
        STX PVTRY
        CMPX CURU
        BNE PV1
        LEAX -1,X       ; nic nie pasuje: bajt wczesniej
        RTS
PVOK    LDX PVX
        RTS

; DLINE: Y = adres; wypisuje 16 bajtow (szesnastkowo i jako znaki), Y += 16
DLINE   TFR Y,D
        JSR PUTHEX4
        LDA #':'
        JSR PUTC
        LDB #16
CDB     LDA #' '
        JSR PUTC
        LDA ,Y+
        JSR PUTHEX
        DECB
        BNE CDB
        LEAY -16,Y
        LDA #' '
        JSR PUTC
        JSR PUTC
        LDB #16
CDA     LDA ,Y+
        CMPA #' '
        BLO CDDOT
        CMPA #$7E
        BLS CDOK
CDDOT   LDA #'.'
CDOK    JSR PUTC
        DECB
        BNE CDA
        JSR CRLF
        RTS

; ULINE: X = adres; wypisuje jeden rozkaz; X = LASTU = nastepny, CURU = ten
ULINE   STX CURU
        LDB HIDX        ; zapamietaj adres w historii
        INCB
        ANDB #15
        STB HIDX
        ASLB
        LDU #UHIST
        STX B,U
        JSR DIS1        ; X -> nastepny rozkaz, OPBUF = argument
        STX LASTU
        LDY CURU        ; Y = poczatek rozkazu
        TFR Y,D
        JSR PUTHEX4
        LDA #' '
        JSR PUTC
        JSR PUTC
        LDB #6          ; bajty rozkazu (maks. 5), pole szerokosci 16
CU3     CMPY LASTU
        BHS CU4
        LDA ,Y+
        JSR PUTHEX
        LDA #' '
        JSR PUTC
        DECB
        BRA CU3
CU4     LDA #' '        ; dopelnienie pola bajtow
        JSR PUTC
        JSR PUTC
        JSR PUTC
        DECB
        BNE CU4
        LDB DAMN        ; mnemonik, dopelniony do 6 znakow
        JSR PUTMN
CU5     LDA #' '
        JSR PUTC
        INCB
        CMPB #6
        BLO CU5
        LDX #OPBUF
        JSR PUTS
        JSR CRLF
        LDX LASTU
        RTS

HELPMSG FCC "D [adr [ile]]   zrzut pamieci"
        FCB 13,10
        FCC "U [adr [ile]]   deasembler (ile rozkazow)"
        FCB 13,10
        FCC "E adr bb ..     wpisz bajty"
        FCB 13,10
        FCC "F adr ile bb    wypelnij"
        FCB 13,10
        FCC "G adr           uruchom (JSR)"
        FCB 13,10
        FCC "M [okno strona] MMU (okna 0-3, strony 16 KB)"
        FCB 13,10
        FCC "L lba adr       czytaj sektor"
        FCB 13,10
        FCC "W lba adr       zapisz sektor"
        FCB 13,10
        FCC "B [dysk]        start z dysku (z nazwa: z biblioteki)"
        FCB 13,10
        FCC "I               informacje"
        FCB 13,10
        FCC "N [nr [siec]]   numer stacji, nazwa sieci"
        FCB 13,10
        FCC "C               kontynuuj program (po Ctrl+B lub SWI)"
        FCB 13,10
        FCC "Q               wyjscie z emulatora"
        FCB 13,10
        FCC "Ctrl+B przerywa program; strzalki po D/U przewijaja"
        FCB 13,10,0

ROM2END EQU *

; =====================================================================
;  Wektory
; =====================================================================
        ORG $FFF0
        FDB RESET
        FDB V_SWI3
        FDB V_SWI2
        FDB V_FIRQ
        FDB V_IRQ
        FDB V_SWI
        FDB V_NMI
        FDB RESET
