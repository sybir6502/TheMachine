; Adresy API monitora ROM (tablica skokow od $F000)
WARM    EQU $F000       ; powrot do monitora
GETC    EQU $F003       ; czekaj na znak -> A
PUTC    EQU $F006       ; wyslij znak z A
PUTS    EQU $F009       ; wypisz napis z X (zakonczony 0)
PUTHEX  EQU $F00C       ; wypisz A szesnastkowo
CRLF    EQU $F00F       ; nowa linia
CHKC    EQU $F012       ; C=1 i A=znak, jesli jakis czeka
DREAD   EQU $F015       ; czytaj sektor: D=LBA, X=adres; C=1 blad
DWRITE  EQU $F018       ; zapisz sektor: D=LBA, X=adres; C=1 blad
GETLINE EQU $F01B       ; czytaj linie: X=bufor, B=maks -> B=dlugosc
PUTHEX4 EQU $F01E       ; wypisz D szesnastkowo

; Rejestry I/O
SYSCTL  EQU $FF00
EXITREG EQU $FF01
RAMPGS  EQU $FF03
MMU     EQU $FF08       ; MMU+0..3 = strona dla okien $0000/$4000/$8000/$C000
TIMER   EQU $FF30
TICKS   EQU $FF31
DCMD    EQU $FF20       ; dysk: rozkaz / status
DLBA    EQU $FF21       ; dysk: LBA (3 bajty)
DDMA    EQU $FF25       ; dysk: adres DMA (2 bajty)
DSIZE   EQU $FF27       ; dysk: pojemnosc wybranego napedu (3 bajty)
DSEL    EQU $FF2A       ; dysk: wybor napedu 0-3
DERR    EQU $FF2B       ; dysk: kod bledu ostatniej operacji
VMODE   EQU $FF40       ; wideo: tryb 0-3
VPAGE   EQU $FF41       ; wideo: strona RAM z obrazem
VBORDER EQU $FF42       ; wideo: kolor ramki
VCTRL   EQU $FF43       ; wideo: b0 = IRQ co klatke
VSTAT   EQU $FF44       ; wideo: b7 = nowa klatka (odczyt kasuje)
VFRAMES EQU $FF45       ; wideo: licznik klatek
VPAL    EQU $FF46       ; wideo: PAL0-3 (kolory trybu 2)
VCURX   EQU $FF4A       ; wideo: kursor - kolumna
VCURY   EQU $FF4B       ; wideo: kursor - wiersz
VCURON  EQU $FF4C       ; wideo: b0 = kursor widoczny
KEYS    EQU $FF50       ; stan klawiszy: b0 lewo, b1 prawo, b2 gora, b3 dol, b4 spacja
NVADR   EQU $FF52       ; pamiec ustawien: numer bajtu 0-63
NVDAT   EQU $FF53       ;  wartosc bajtu (numer + 1 po kazdym dostepie)
NV_STN  EQU 2           ;  bajt: numer stacji (0 = siec wylaczona)
NV_NET  EQU 3           ;  bajty 3-18: nazwa sieci
PSGSEL  EQU $FF60       ; dzwiek (AY-3-8912): numer rejestru 0-15
PSGDAT  EQU $FF61       ; dzwiek: wartosc wybranego rejestru
NSTAT   EQU $FF70       ; siec: odczyt b7 wysylanie trwa, b6 pakiet czeka, b5 siec wlaczona,
                        ;  b4 konflikt numerow; zapis = rozkaz: 1 wyslij, 2 odbierz,
                        ;  3 otworz port, 4 zamknij port, 5 tabela stacji, 6 oglos sie, 7 zamknij porty
NRES    EQU $FF71       ; siec: wynik (0 ok, 1 brak odpowiedzi, 2 odmowa, 3 nieznana stacja,
                        ;  4 siec wylaczona, 5 zle argumenty, 6 brak pakietu, 7 zajety)
NDST    EQU $FF72       ; siec: stacja docelowa (255 = wszyscy)
NPORT   EQU $FF73       ; siec: port 1-255
NDMA    EQU $FF74       ; siec: adres danych (2 bajty)
NLEN    EQU $FF76       ; siec: dlugosc danych (2 bajty, do 512)
NRXSRC  EQU $FF78       ; siec: nadawca odebranego pakietu
NRXPRT  EQU $FF79       ; siec: port odebranego pakietu
NCTRL   EQU $FF7A       ; siec: b0 = IRQ, gdy czeka pakiet
NMYST   EQU $FF7B       ; siec: numer wlasnej stacji (0 = siec wylaczona)
NINCNT  EQU $FF7C       ; siec: liczba czekajacych pakietow
