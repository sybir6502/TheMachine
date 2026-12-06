; =====================================================================
;  Pliki (PS/M: rekordy 128 B, dostep swobodny funkcjami 33/34)
;
;  Zmienna plikowa (FileRec), U = jej adres w procedurach ponizej:
;    0-35  FCB          36 tryb: 0 zamkniety, 1 tekst do odczytu,
;    37-38 rozmiar rekordu       2 tekst do zapisu, 3 plik binarny
;    39-41 pozycja w bajtach (24 bit, od starszego)
;    42-44 dlugosc w bajtach      45-46 numer rekordu w buforze
;    47 bufor zmieniony   48 koniec pliku tekstowego (^Z)
;    49 naglowek typowanego pliku (4 B jak w TP3)   50 plik zmieniony
;    52-179 bufor rekordu         180- linia pliku tekstowego (259 B:
;    stan, pozycja, maks., dlugosc, znaki - jak RLST/RLPOS/RLBUF)
; =====================================================================
FFMODE  EQU 36
FFRSZ   EQU 37
FFPOS   EQU 39
FFEND   EQU 42
FFBREC  EQU 45
FFDIRT  EQU 47
FFEOF   EQU 48
FFHDR   EQU 49
FFCHG   EQU 50
FFBUF   EQU 52
FFLINE  EQU 180

; RIOE: blad pliku o kodzie B. Przy {$I+} konczy program, przy {$I-}
; zapamietuje kod dla IOResult (pierwszy blad). Wraca z C=1.
RIOE    TST RIOCHK
        LBNE RERROR
        TST RIORES
        BNE RIOE1
        STB RIORES
RIOE1   ORCC #1
        RTS

; RIORS: IOResult -> D (i zeruje)
RIORS   LDB RIORES
        CLRA
        CLR RIORES
        RTS

; RFCHKO: C=1 (blad 103), gdy plik U nie jest otwarty
RFCHKO  TST FFMODE,U
        BNE RFCK9
        LDB #103
        JMP RIOE
RFCK9   ANDCC #$FE
        RTS

RFINC   INC FFPOS+2,U
        BNE RFI9
        INC FFPOS+1,U
        BNE RFI9
        INC FFPOS,U
RFI9    RTS

RFUNGET LDD FFPOS+1,U
        SUBD #1
        STD FFPOS+1,U
        BCC RFU9
        DEC FFPOS,U
RFU9    RTS

; DMA = bufor pliku, numer rekordu swobodnego = rekord bufora; X = FCB
RFDMA   LEAX FFBUF,U
        LDB #26
        JSR RBDOS
        LDD FFBREC,U
        STD 34,U
        CLR 33,U
        TFR U,X
        RTS

; RFFLUSH: zapisuje zmieniony bufor
RFFLUSH TST FFDIRT,U
        BEQ RFS9
        CLR FFDIRT,U
        BSR RFDMA
        LDB #34
        JSR RBDOS
        TSTA
        BEQ RFS9
        LDB #101
        JMP RIOE
RFS9    ANDCC #$FE
        RTS

; RFLOAD: w buforze rekord z biezaca pozycja (brak danych: same $1A)
RFLOAD  LDA FFPOS+1,U
        LDB FFPOS+2,U
        ASLB
        ROLA
        TFR A,B
        LDA FFPOS,U
        ROLA            ; D = pozycja / 128
        CMPD FFBREC,U
        BEQ RFLD9
        PSHS D
        BSR RFFLUSH
        PULS D
        STD FFBREC,U
        BSR RFDMA
        LDB #33
        JSR RBDOS
        TSTA
        BEQ RFLD9
        LEAX FFBUF,U
        LDD #$1A80
RFLD1    STA ,X+
        DECB
        BNE RFLD1
RFLD9    RTS

; RFATEND: C=1, gdy pozycja >= dlugosc
RFATEND LDA FFPOS,U
        CMPA FFEND,U
        BLO RFAE0
        BHI RFAE1
        LDD FFPOS+1,U
        CMPD FFEND+1,U
        BHS RFAE1
RFAE0   ANDCC #$FE
        RTS
RFAE1   ORCC #1
        RTS

; RFGETB: bajt -> B, C=1 na koncu pliku (niszczy D, X)
RFGETB  BSR RFATEND
        BCS RFG9
        BSR RFLOAD
        LDB FFPOS+2,U
        ANDB #$7F
        LEAX FFBUF,U
        LDB B,X
        JSR RFINC
        ANDCC #$FE
RFG9    RTS

; RFPUTB: bajt B do pliku (niszczy D, X)
RFPUTB  PSHS B
        BSR RFLOAD
        LDB FFPOS+2,U
        ANDB #$7F
        LEAX FFBUF,U
        ABX
        PULS B
        STB ,X
        LDA #1
        STA FFDIRT,U
        STA FFCHG,U
        JSR RFINC
        BSR RFATEND
        BCC RFP9
        LDD FFPOS,U     ; za koncem: plik sie wydluza
        STD FFEND,U
        LDA FFPOS+2,U
        STA FFEND+2,U
RFP9    RTS

; RMUL24: RM32 = D * X (bez znaku, 32 bit)
RMUL24  PSHS D,X        ; 0 a.hi 1 a.lo 2 b.hi 3 b.lo
        LDA 1,S
        LDB 3,S
        MUL
        STD RM32+2
        LDA ,S
        LDB 2,S
        MUL
        STD RM32
        LDA ,S
        LDB 3,S
        MUL
        ADDD RM32+1
        STD RM32+1
        BCC RMU1
        INC RM32
RMU1    LDA 1,S
        LDB 2,S
        MUL
        ADDD RM32+1
        STD RM32+1
        BCC RMU2
        INC RM32
RMU2    PULS D,X,PC

; RFDIVF: D = (24-bitowa wartosc spod X - naglowek) / rozmiar rekordu
RFDIVF  LDA ,X
        STA RM32+1
        LDD 1,X
        TST FFHDR,U
        BEQ RFD1
        SUBD #4
        BCC RFD1
        DEC RM32+1
RFD1    STD RM32+2
        LDX FFRSZ,U
; RDIV24: D = RM32+1..3 / X (bez znaku; reszta w RTMPW)
RDIV24  LDD #0
        STD RTMPW
        LDB #24
        PSHS B,X
RDV1    ASL RM32+3
        ROL RM32+2
        ROL RM32+1
        ROL RTMPW+1
        ROL RTMPW
        LDD RTMPW
        BCS RDV2
        CMPD 1,S
        BLO RDV3
RDV2    SUBD 1,S
        STD RTMPW
        INC RM32+3
RDV3    DEC ,S
        BNE RDV1
        LEAS 3,S
        LDD RM32+2
        RTS

; RFPARSE: nazwa pliku z napisu Y do FCB X (wielkie litery, funkcja 152)
RFPARSE PSHS X
        LDX #RSTMP
        LDB ,Y+
RFN1    BEQ RFN3
        LDA ,Y+
        CMPA #'a'
        BLO RFN2
        CMPA #'z'
        BHI RFN2
        SUBA #32
RFN2    STA ,X+
        DECB
        BRA RFN1
RFN3    CLR ,X
        LDX #RSTMP
        STX RM32
        PULS X
        STX RM32+2
        LDX #RM32
        LDB #152
        JMP RBDOS

; RFCBCL: zeruje bajty 12-35 FCB (przed otwarciem)
RFCBCL  LDB #12
RFC1    CLR B,U
        INCB
        CMPB #36
        BLO RFC1
        RTS

; RFINIT: pozycja i dlugosc 0, pusty bufor
RFINIT  CLR FFMODE,U
        LDD #0
        STD FFPOS,U
        STA FFPOS+2,U
        STD FFEND,U
        STA FFEND+2,U
        STA FFDIRT,U
        STA FFEOF,U
        STA FFHDR,U
        STA FFCHG,U
        LDD #$FFFF
        STD FFBREC,U
        RTS

; RFOPEN: otwiera istniejacy plik; C=1 blad
RFOPEN  BSR RFCBCL
        BSR RFINIT
        TFR U,X
        LDB #15
        JSR RBDOS
        INCA
        BNE RFO1
        LDB #2
        JMP RIOE
RFO1    TFR U,X
        LDB #35
        JSR RBDOS
        LDD 34,U        ; dlugosc = liczba rekordow * 128
        STA FFEND,U
        STB FFEND+1,U
        CLR FFEND+2,U
        LSR FFEND,U
        ROR FFEND+1,U
        ROR FFEND+2,U
        ANDCC #$FE
        RTS

; RFMAKE: tworzy nowy plik (stary usuwa); C=1 blad
RFMAKE  BSR RFCBCL
        BSR RFINIT
        TFR U,X
        LDB #19
        JSR RBDOS
        BSR RFCBCL
        TFR U,X
        LDB #22
        JSR RBDOS
        INCA
        BNE RFM1
        LDB #101
        JMP RIOE
RFM1    ANDCC #$FE
        RTS

; --- procedury Pascala: X = zmienna plikowa ---

; Assign(f, nazwa): Y = napis
RASSIGN PSHS U
        TFR X,U
        CLRB
RAS1    CLR B,U
        INCB
        CMPB #FFBUF
        BLO RAS1
        TFR U,X
        JSR RFPARSE
        PULS U,PC

; Reset(f) dla pliku tekstowego
RRESETT PSHS U
        TFR X,U
        TST RIORES
        BNE RRT9
        JSR RFOPEN
        BCS RRT9
        LDA #1
        STA FFMODE,U
        LDD #1
        STD FFRSZ,U
        CLR FFLINE,U
RRT9    PULS U,PC

; Rewrite(f) dla pliku tekstowego
RREWRTT PSHS U
        TFR X,U
        TST RIORES
        BNE RWT9
        JSR RFMAKE
        BCS RWT9
        LDA #2
        STA FFMODE,U
        LDD #1
        STD FFRSZ,U
RWT9    PULS U,PC

; Append(f): plik tekstowy do dopisywania (od znaku ^Z)
RAPPEND PSHS U
        TFR X,U
        TST RIORES
        BNE RAQ9
        JSR RFOPEN
        BCS RAQ9
        LDA #2
        STA FFMODE,U
        LDD #1
        STD FFRSZ,U
        LDA FFEND,U
        ORA FFEND+1,U
        ORA FFEND+2,U
        BEQ RAQ9
        LDD FFEND+1,U   ; ostatni rekord
        SUBD #128
        STD FFPOS+1,U
        LDA FFEND,U
        SBCA #0
        STA FFPOS,U
        JSR RFLOAD
        LEAX FFBUF,U
        CLRB
RAQ1    LDA B,X
        CMPA #$1A
        BEQ RAQ2
        INCB
        CMPB #128
        BLO RAQ1
RAQ2    CLRA
        ADDD FFPOS+1,U
        STD FFPOS+1,U
        LDA FFPOS,U
        ADCA #0
        STA FFPOS,U
        STD FFEND,U     ; A = starszy, B = sredni bajt
        LDA FFPOS+2,U
        STA FFEND+2,U
RAQ9    PULS U,PC

; RFSETB: plik binarny: rozmiar rekordu D, naglowek B=Y (0/1)
RFSETB  CMPD #0
        BNE RFSB1
        LDD #128
RFSB1   STD FFRSZ,U
        LDA #3
        STA FFMODE,U
        TFR Y,D
        STB FFHDR,U
        RTS

; Reset(f[, rozmiar]) dla pliku binarnego: D = rozmiar, Y = 1 dla file of
RRESETB PSHS U
        TFR X,U
        TST RIORES
        BNE RRB9
        PSHS D,Y
        JSR RFOPEN
        PULS D,Y
        BCS RRB9
        BSR RFSETB
        TST FFHDR,U
        BEQ RRB9
        JSR RFGETB      ; naglowek: liczba skladowych (od mlodszego)
        BCS RRB5
        PSHS B
        JSR RFGETB
        PULS A
        BCS RRB5
        EXG A,B
        BRA RRB6
RRB5    LDD #0
RRB6    LDX FFRSZ,U
        JSR RMUL24
        LDD RM32+2      ; dlugosc = 4 + liczba * rozmiar
        ADDD #4
        STD FFEND+1,U
        LDA RM32+1
        ADCA #0
        STA FFEND,U
        CLR FFPOS,U
        LDD #4
        STD FFPOS+1,U
RRB9    PULS U,PC

; Rewrite(f[, rozmiar]) dla pliku binarnego: D = rozmiar, Y = 1 dla file of
RREWRTB PSHS U
        TFR X,U
        TST RIORES
        BNE RWB9
        PSHS D,Y
        JSR RFMAKE
        PULS D,Y
        BCS RWB9
        BSR RFSETB
        TST FFHDR,U
        BEQ RWB9
        LDB #4          ; pusty naglowek
RWB1    PSHS B
        CLRB
        JSR RFPUTB
        PULS B
        DECB
        BNE RWB1
RWB9    PULS U,PC

; Close(f)
RCLOSE  PSHS U
        TFR X,U
        TST RIORES
        BNE RCL9
        JSR RFCHKO
        BCS RCL9
        TST FFCHG,U
        BEQ RCL2
        TST FFHDR,U
        BEQ RCL2
        LEAX FFEND,U    ; naglowek: liczba skladowych, rozmiar
        JSR RFDIVF
        PSHS D
        CLR FFPOS,U
        CLR FFPOS+1,U
        CLR FFPOS+2,U
        LDB 1,S
        JSR RFPUTB
        LDB ,S
        JSR RFPUTB
        LDB FFRSZ+1,U
        JSR RFPUTB
        LDB FFRSZ,U
        JSR RFPUTB
        LEAS 2,S
RCL2    JSR RFFLUSH
        TFR U,X
        LDB #16
        JSR RBDOS
        CLR FFMODE,U
RCL9    PULS U,PC

; Flush(f)
RFLUSH  PSHS U
        TFR X,U
        JSR RFFLUSH
        PULS U,PC

; Erase(f)
RERASE  PSHS U
        TFR X,U
        TST RIORES
        BNE RER9X
        JSR RFCBCL
        TFR U,X
        LDB #19
        JSR RBDOS
        INCA
        BNE RER9X
        LDB #2
        JSR RIOE
RER9X   PULS U,PC

; Rename(f, nowa): Y = napis
RRENAM  PSHS U
        TFR X,U
        TST RIORES
        BNE RRN9
        LDX #RFCB2
        JSR RFPARSE
        JSR RFCBCL
        LDX #RFCB2+1
        LEAY 17,U
        BSR RRNCP
        TFR U,X
        LDB #23
        JSR RBDOS
        INCA
        BNE RRN2
        LDB #2
        JSR RIOE
        BRA RRN9
RRN2    LDX #RFCB2+1    ; zmienna plikowa ma teraz nowa nazwe
        LEAY 1,U
        BSR RRNCP
RRN9    PULS U,PC
RRNCP   LDB #11
RRN1    LDA ,X+
        STA ,Y+
        DECB
        BNE RRN1
        RTS

; Eof(f) dla pliku binarnego -> D
REOFB   PSHS U
        TFR X,U
        LDD #1
        TST FFMODE,U
        BEQ REB9
        JSR RFATEND
        BCS REB9
        LDD #0
REB9    PULS U,PC

; Eof(f) dla pliku tekstowego -> D
REOFT   PSHS U
        TFR X,U
        LDD #1
        LDA FFMODE,U
        CMPA #1
        BNE REO8
        TST FFEOF,U
        BNE REO8
        LDA FFLINE,U    ; czesc linii przeczytana przez read
        CMPA #1
        BEQ REO0
        JSR RFGETB
        BCS REO7
        CMPB #$1A
        BEQ REO6
        JSR RFUNGET
REO0    LDD #0
        BRA REO9
REO6    JSR RFUNGET
REO7    LDA #1
        STA FFEOF,U
REO8    LDD #1
REO9    PULS U,PC

; FilePos(f), FileSize(f) -> D (w rekordach)
RFPOS   PSHS U
        TFR X,U
        LEAX FFPOS,U
        BRA RFSZ1
RFSIZE  PSHS U
        TFR X,U
        LEAX FFEND,U
RFSZ1   LDD #0
        TST FFMODE,U
        BEQ RFSZ9
        JSR RFDIVF
RFSZ9   PULS U,PC

; RSEEKC: pozycja = n * rozmiar + przesuniecie; stos: 2 przes., 4 rozmiar, 6 n
RSEEKC  TST RIORES
        BNE RSKC9
        JSR RFCHKO
        BCS RSKC9
        LDD 6,S
        LDX 4,S
        JSR RMUL24
        LDD RM32+2
        ADDD 2,S
        STD FFPOS+1,U
        LDA RM32+1
        ADCA #0
        STA FFPOS,U
        CLR FFEOF,U
RSKC9    RTS

; Seek(f, n): D = n
RSEEK   PSHS U
        TFR X,U
        LDX FFRSZ,U
        PSHS D,X
        LDD #0
        TST FFHDR,U
        BEQ RSK1
        LDD #4
RSK1    PSHS D
        BSR RSEEKC
        LEAS 6,S
        PULS U,PC

; LongSeek(f, n, rozmiar, przesuniecie): stos 2 przes., 4 rozmiar, 6 n
RLSEEK  PSHS U
        TFR X,U
        LDD 8,S
        LDX 6,S
        PSHS D,X
        LDD 8,S
        PSHS D
        BSR RSEEKC
        LEAS 6,S
        PULS U,PC

; Read(f, zmienna) dla pliku typowanego: Y = zmienna, D = rozmiar
RFREAD  PSHS U
        TFR X,U
        PSHS D
        TST RIORES
        BNE RFR8
        JSR RFCHKO
        BCS RFR8
RFR1    LDD ,S
        BEQ RFR8
        SUBD #1
        STD ,S
        JSR RFGETB
        BCS RFRE
        STB ,Y+
        BRA RFR1
RFRE    LDB #100
        JSR RIOE
RFR8    LEAS 2,S
        PULS U,PC

; Write(f, zmienna) dla pliku typowanego: Y = zmienna, D = rozmiar
RFWRIT  PSHS U
        TFR X,U
        PSHS D
        TST RIORES
        BNE RFW8
        JSR RFCHKO
        BCS RFW8
RFW1    LDD ,S
        BEQ RFW8
        SUBD #1
        STD ,S
        LDB ,Y+
        JSR RFPUTB
        BRA RFW1
RFW8    LEAS 2,S
        PULS U,PC

; BlockRead(f, bufor, ile[, wynik]): Y = bufor, D = ile rekordow
;  -> D = ile rekordow przeczytano; RBLKRD0: blad 100, gdy mniej
RBLKRD0 PSHS D
        BSR RBLKRD
        CMPD ,S++
        BEQ RBK9
        TST RIORES
        BNE RBK9
        LDB #100
        JMP RIOE
RBK9    RTS
RBLKRD  PSHS U
        TFR X,U
        LDX FFRSZ,U
        JSR RIMUL
        PSHS D          ; 2 ile bajtow zostalo
        LDD #0
        PSHS D          ; 0 ile przeczytano
        TST RIORES
        BNE RBR8
        JSR RFCHKO
        BCS RBR8
RBR1    LDD 2,S
        BEQ RBR8
        JSR RFATEND
        BCS RBR8
        JSR RFLOAD
        ANDCC #$FE
        BSR RFCHUNK     ; X = bajty w buforze, RTMPW = ile naraz
        LDB RTMPW+1
RBR2    LDA ,X+
        STA ,Y+
        DECB
        BNE RBR2
        BSR RFADV
        BRA RBR1
RBR8    LDD ,S
        LDX FFRSZ,U
        JSR RUDIV
        LEAS 4,S
        PULS U,PC

; RFCHUNK: X = biezacy bajt w buforze, RTMPW = ile bajtow naraz
;  (do konca rekordu, nie wiecej niz zostalo: 4,S; przy odczycie
;  takze nie za koniec pliku - C=1 na wejsciu oznacza zapis)
RFCHUNK PSHS CC
        LDB FFPOS+2,U
        ANDB #$7F
        LEAX FFBUF,U
        ABX
        NEGB
        ADDB #128
        CLRA            ; D = 1..128
        CMPD 5,S
        BLS RFCH1
        LDD 5,S
RFCH1   STD RTMPW
        PULS CC
        BCS RFCH9
        LDD FFEND+1,U   ; odczyt: nie dalej niz koniec pliku
        SUBD FFPOS+1,U
        PSHS D
        LDA FFEND,U
        SBCA FFPOS,U
        PULS D
        BNE RFCH9
        CMPD RTMPW
        BHS RFCH9
        STD RTMPW
RFCH9   RTS

; RFADV: pozycja += RTMPW, 4,S -= RTMPW, 2,S += RTMPW
RFADV   LDD RTMPW
        ADDD FFPOS+1,U
        STD FFPOS+1,U
        BCC RFAD1
        INC FFPOS,U
RFAD1   LDD 4,S
        SUBD RTMPW
        STD 4,S
        LDD 2,S
        ADDD RTMPW
        STD 2,S
        RTS

; BlockWrite(f, bufor, ile[, wynik]): Y = bufor, D = ile rekordow -> D
RBLKWR  PSHS U
        TFR X,U
        PSHS D          ; 4 wynik
        LDX FFRSZ,U
        JSR RIMUL
        PSHS D          ; 2 ile bajtow zostalo
        LDD #0
        PSHS D          ; 0 ile zapisano
        TST RIORES
        BNE RBW7
        JSR RFCHKO
        BCS RBW7
RBW1    LDD 2,S
        BEQ RBW8
        JSR RFLOAD
        ORCC #1
        BSR RFCHUNK
        LDB RTMPW+1
RBW2    LDA ,Y+
        STA ,X+
        DECB
        BNE RBW2
        LDA #1
        STA FFDIRT,U
        STA FFCHG,U
        BSR RFADV
        JSR RFATEND     ; za koncem: plik sie wydluza
        BCC RBW1
        LDD FFPOS,U
        STD FFEND,U
        LDA FFPOS+2,U
        STA FFEND+2,U
        BRA RBW1
RBW7    CLR 4,S
        CLR 5,S
RBW8    LEAS 4,S
        PULS D,U,PC

; wejscie z pliku tekstowego: RINSW zamienia linie pliku X z buforem
; klawiatury (przed i po instrukcji read); RINF = plik albo 0
RINSW   LDD RINF
        BNE RISW1
        STX RINF
        LDA FFMODE,X
        CMPA #1
        BEQ RISW2
        PSHS X
        LDB #104
        JSR RIOE
        PULS X
        BRA RISW2
RISW1   LDD #0
        STD RINF
RISW2   LEAX FFLINE,X
        LDY #RLST
        LDD #259
        PSHS D
RISW3   LDA ,X
        LDB ,Y
        STB ,X+
        STA ,Y+
        LDD ,S
        SUBD #1
        STD ,S
        BNE RISW3
        PULS D,PC

; RFETF: linia z pliku RINF do RLBUF (bez CR LF)
RFETF   PSHS U
        TFR X,U
        LDX #RLBUF+2
        CLRB
        TST RIORES
        BNE RFE8
RFE1    PSHS B,X
        JSR RFGETB
        TFR B,A
        PULS B,X
        BCS RFE7
        CMPA #$1A
        BEQ RFE6
        CMPA #13
        BEQ RFE3
        CMPA #10
        BEQ RFE8
        CMPB #255
        BEQ RFE1        ; linia za dluga: reszta pominieta
        STA ,X+
        INCB
        BRA RFE1
RFE3    PSHS B          ; CR: pomin nastepny LF
        JSR RFGETB
        BCS RFE4
        CMPB #10
        BEQ RFE4
        JSR RFUNGET
RFE4    PULS B
        BRA RFE8
RFE6    PSHS B          ; ^Z zostaje
        JSR RFUNGET
        PULS B
RFE7    TSTB
        BNE RFE8        ; ostatnia linia bez konca linii
        LDA #1
        STA FFEOF,U
RFE8    STB RLBUF+1
        CLR RLPOS
        LDA #1
        STA RLST
        PULS U,PC

; wyjscie do pliku tekstowego (write(f, ...)): ROUTF = plik albo 0
RSETOUT STX ROUTF
        LDA FFMODE,X
        CMPA #2
        BEQ RSO9
        LDB #105
        JMP RIOE
RSO9    RTS
ROUTEND LDD #0
        STD ROUTF
        RTS

; RWRF: znak B do pliku ROUTF (z RWRCH)
RWRF    PSHS U
        TFR X,U
        TST RIORES
        BNE RWF9
        JSR RFPUTB
RWF9    PULS U,PC
