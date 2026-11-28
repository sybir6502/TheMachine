; =====================================================================
;  MONITOR MASZYNY 6809  (ROM 4 KB, $F000-$FFFF, z dziura I/O $FF00-$FF7F)
; =====================================================================
;
;  Polecenia (liczby szesnastkowo):
;    D [adr [ile]]     zrzut pamieci
;    E adr bb bb ...   wpisanie bajtow
;    F adr ile bb      wypelnienie pamieci
;    G adr             uruchomienie (JSR; RTS wraca do monitora)
;    M [okno strona]   MMU: pokaz / przypisz strone 16 KB do okna 0-3
;    L lba adr         odczyt sektora z dysku pod adres
;    W lba adr         zapis sektora z adresu na dysk
;    B                 start systemu z dysku (sektor 0)
;    I                 informacje o maszynie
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
DDMA    EQU $FF25
DSIZE   EQU $FF27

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
LINEBUF EQU $0200
SECBUF  EQU $0300
STACK   EQU $0800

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
        STX NMIV
        LDX #BRKPT
        STX SWIV
        LDX #USERORG
        STX LASTAD
        LDX #BANNER
        JSR PUTS
        JSR INFO
WARM    LDS #STACK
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
FOUND   JSR [1,Y]
        BRA MAIN
UNKNOWN CMPA #'?'&$DF
        BEQ HELPJ
ERROR   LDX #ERRMSG
        JSR PUTS
        LDS #STACK
        BRA MAIN
HELPJ   JSR HELP
        BRA MAIN

USERORG EQU $1000

CMDTAB  FCB 'D'
        FDB CMD_D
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
        FDB INFO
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
CDLINE  TFR Y,D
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

; B - start z dysku
;  Sektor 0: "M9", adres ladowania, adres startu, liczba sektorow (od LBA 1)
CMD_B   LDX #SECBUF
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

CMD_Q   CLR EXITREG
        RTS

HELP    LDX #HELPMSG
        JMP PUTS

; =====================================================================
;  Pulapka SWI: wypisanie rejestrow i powrot do monitora
; =====================================================================
BRKPT   LDX #BRKMSG
        JSR PUTS
        LDX #REGNAME
        TFR S,U         ; U -> ramka stosu (CC,A,B,DP,X,Y,U,PC)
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
        TFR S,D
        ADDD #12
        JSR PUTHEX4
        JSR CRLF
        JMP WARM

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
NOBOOTM FCC "Brak sektora startowego"
        FCB 13,10,0
BOOTMSG FCC "Start od $"
        FCB 0
BRKMSG  FCB 13,10
        FCC "SWI"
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
HELPMSG FCC "D [adr [ile]]   zrzut pamieci"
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
        FCC "B               start z dysku"
        FCB 13,10
        FCC "I               informacje"
        FCB 13,10
        FCC "Q               wyjscie z emulatora"
        FCB 13,10,0
ROMEND  EQU *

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
