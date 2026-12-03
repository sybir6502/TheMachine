; =====================================================================
;  PS/M - stale dla programow (.COM, ladowane od $1000)
; =====================================================================
;  Wywolanie systemu:  LDB #numer / LDX #adres (lub LDA #bajt) / JSR BDOS
;  Wynik w A (liczby 16-bitowe w D); Y i U zachowane.

BOOT    EQU $C000       ; zimny start systemu
WBOOT   EQU $C003       ; goracy start (powrot do A>)
BDOS    EQU $C006       ; wywolania systemowe

TPA     EQU $1000       ; poczatek obszaru programow
TPATOP  EQU $C000       ; koniec obszaru programow (pierwszy bajt za nim)
FCB1    EQU $005C       ; pierwszy argument jako FCB
FCB2    EQU $006C       ; drugi argument (16 bajtow)
TBUF    EQU $0080       ; argumenty: [dlugosc][tekst][0]; domyslny bufor DMA

; numery funkcji (jak w CP/M 2.2)
P_TERM  EQU 0           ; goracy start
C_READ  EQU 1           ; znak z klawiatury z echem -> A
C_WRITE EQU 2           ; znak z A na ekran
C_RAWIO EQU 6           ; A=$FF: znak bez czekania (0 = brak); A=$FE: stan; inne: wypisz
C_PRINT EQU 9           ; napis spod X zakonczony '$'
C_LINE  EQU 10          ; linia z klawiatury do bufora X: [maks][ile][znaki]
C_STAT  EQU 11          ; A=$FF jesli czeka znak
S_VER   EQU 12          ; wersja -> A=$10
DRV_RST EQU 13          ; zeruj dyski (DMA = $0080)
DRV_SET EQU 14          ; wybierz dysk A (0-3)
F_OPEN  EQU 15          ; otworz plik (X=FCB) -> A=0 / $FF
F_CLOSE EQU 16          ; zamknij plik
F_FIRST EQU 17          ; szukaj pierwszego -> wpis katalogu (32 B) w DMA
F_NEXT  EQU 18          ; szukaj nastepnego
F_DEL   EQU 19          ; usun pliki
F_READ  EQU 20          ; czytaj rekord 128 B do DMA -> A=0 / 1 koniec
F_WRITE EQU 21          ; zapisz rekord -> A=0 / 1 katalog pelny / 2 dysk pelny
F_MAKE  EQU 22          ; utworz plik -> A=0 / $FF
F_REN   EQU 23          ; zmien nazwe (nowa w bajtach 17-27 FCB)
DRV_LOG EQU 24          ; zalogowane dyski -> D
DRV_GET EQU 25          ; biezacy dysk -> A
F_DMA   EQU 26          ; adres DMA = X
F_ATTR  EQU 30          ; ustaw atrybuty (bit 7 bajtow 9 i 10)
F_RREAD EQU 33          ; czytaj rekord swobodnie (numer w bajtach 33-35)
F_RWRIT EQU 34          ; zapisz rekord swobodnie
F_SIZE  EQU 35          ; rozmiar pliku w rekordach -> bajty 33-35
F_RANDR EQU 36          ; numer biezacego rekordu -> bajty 33-35

; pola FCB (36 bajtow)
FCB_DR  EQU 0           ; dysk: 0 biezacy, 1-4 = A-D
FCB_NM  EQU 1           ; nazwa (8 znakow, spacje)
FCB_TY  EQU 9           ; typ (3 znaki)
FCB_EX  EQU 12          ; numer czesci
FCB_S1  EQU 13
FCB_S2  EQU 14
FCB_RC  EQU 15          ; rekordy w czesci
FCB_AL  EQU 16          ; numery blokow
FCB_CR  EQU 32          ; biezacy rekord
FCB_R   EQU 33          ; rekord swobodny (3 bajty, od starszego)
FCBSIZE EQU 36

; funkcje z CP/M 3
F_FREE  EQU 46          ; wolne miejsce na dysku A: DMA = [wolne rekordy 3 B][blokow 2 B], D = wolne KB
F_PARSE EQU 152         ; nazwa pliku: X -> [adres tekstu][adres FCB]; D = adres za nazwa

; funkcje PS/M
F_NET   EQU 200         ; dysk sieciowy: X -> [dysk 4-5][stacja][b0 zapis][nazwa 16][odpowiedz 4]
F_NETT  EQU 201         ; D = adres tablicy dyskow sieciowych
C_BRK   EQU 202         ; A=$FF, gdy wcisnieto Esc lub Ctrl+C (inne znaki zostaja)
