# LOG – dziennik łączności krótkofalarskich

LOG to dziennik łączności (QSO) dla PS/M, napisany w Pascalu Maszyny
([PASCAL.md](PASCAL.md)). Łączności trzyma w pliku `LOG.DBF` w formacie dBASE, więc można je
też przeglądać, szukać i poprawiać programem BAZA ([BAZA.md](BAZA.md)). Eksportuje dziennik
do pliku ADIF, który czytają inne programy i serwisy (QRZ.com, LoTW, eQSL, Club Log).
Czas łączności bierze z zegara Maszyny (UTC).

Źródło: `sw/pascal/log.pas`. Korzysta z modułu `sw/pascal/dbf.inc`.

## Uruchomienie

Na PC:

```bash
maszyna fs put psm sw/pascal/log.pas      # kompiluje i kopiuje na dysk jako LOG.COM
maszyna run --disk psm                    # w monitorze: B, potem A>LOG
```

Na Pico program jest na wbudowanym dysku `BAZA`: w monitorze `B BAZA`, potem `A>LOG`.

Przy pierwszym uruchomieniu LOG pyta o znak i lokator stacji (zapisuje je w `LOG.CFG`)
i zakłada pusty `LOG.DBF`. Na PC zegar Maszyny jest ustawiony z zegara komputera. Na Pico po
włączeniu zegar nie jest ustawiony, więc LOG najpierw pyta o datę i godzinę UTC
(`2026-12-06 14:30`).

## Praca z dziennikiem

Znak zachęty pokazuje własny znak i godzinę UTC:

```text
SP9ABC 14:30z> sp5xyz
Czestotliwosc MHz [14.200]: 7.074
Emisja (SSB, CW, FM, FT8...) [SSB]: ft8
RST nadany [59]: -10
RST odebrany [59]: -12
Imie: Jan
QTH: Warszawa
Lokator: KO02
Uwagi:
Zapisano QSO nr 1: SP5XYZ 40m FT8
```

W nawiasach jest wartość domyślna, którą przyjmuje sam Enter. Częstotliwość i emisja
domyślnie są takie jak w poprzedniej łączności. Pasmo LOG wylicza z częstotliwości
(od 160 m do 70 cm), a częstotliwość spoza pasm odrzuca. RST domyślnie to 59, a dla CW
i RTTY 599.

Jeśli ze stacją była już łączność, LOG to pokazuje i podpowiada imię, QTH i lokator
z ostatniego QSO:

```text
SP9ABC 14:41z> sp5xyz
Juz bylo 1 QSO z SP5XYZ, ostatnie:
   1 06.12 14:30 SP5XYZ       40m       7.074 FT8    -10 -12 Jan
```

| polecenie | działanie |
|---|---|
| `ZNAK` (3 znaki i więcej) | nowa łączność z tym znakiem |
| `N` | nowa łączność (LOG zapyta o znak) |
| `L [nr]` | ostatnie łączności albo łączności od podanego numeru |
| `S tekst` | szukanie znaku zawierającego tekst |
| `U nr` | usunięcie łączności (oznaczenie `*`; z pliku usuwa ją `PACK` w BAZA) |
| `E` | eksport do `LOG.ADI` (ADIF) |
| `W` | statystyka: liczba łączności na każdym paśmie |
| `Z` | ustawienie daty i godziny UTC |
| `C` | zmiana własnego znaku i lokatora |
| `K`, `Q` | koniec |
| `?`, `H`, `P` | pomoc |

Każda łączność trafia na dysk od razu po wpisaniu.

## Plik LOG.DBF

| pole | typ | zawartość |
|---|---|---|
| `DATA` | D 8 | data UTC (`RRRRMMDD`) |
| `CZAS` | C 4 | godzina UTC (`GGMM`) |
| `ZNAK` | C 12 | znak korespondenta |
| `PASMO` | C 5 | pasmo (`20m`, `70cm`) |
| `MHZ` | N 10.5 | częstotliwość w MHz |
| `EMISJA` | C 6 | emisja (`SSB`, `CW`, `FT8`…) |
| `RST_N`, `RST_O` | C 3 | raport nadany i odebrany |
| `IMIE` | C 12 | imię operatora |
| `QTH` | C 20 | miejscowość |
| `LOKATOR` | C 6 | lokator (QTH locator) |
| `UWAGI` | C 30 | uwagi |

Przykład w BAZA:

```text
A>BAZA
. USE LOG
. LIST ZNAK, PASMO, EMISJA FOR PASMO = "40m"
. LIST ZNAK, DATA FOR EMISJA = "CW"
```

## Eksport ADIF

`E` zapisuje wszystkie nieusunięte łączności do `LOG.ADI` (ADIF 3.1.4). Emisje `USB` i `LSB`
zapisuje jako `MODE` `SSB` z `SUBMODE`, a `CWR` jako `CW`. Do każdej łączności dopisuje
`STATION_CALLSIGN` i `MY_GRIDSQUARE` z konfiguracji. Plik przenosi się na PC przez
`maszyna fs get psm LOG.ADI`.

## Ograniczenia

- Dziennik mieści do 32767 łączności. Sprawdzanie powtórzeń jest szybkie dla pierwszych
  3000. Dalsze łączności LOG porównuje, czytając rekordy z dysku, co trwa dłużej.
- Pliki `LOG.DBF`, `LOG.CFG` i `LOG.ADI` leżą na bieżącym dysku.

## Plany

Następny etap to sterowanie radiem przez CAT (na początek Yaesu FT-817): odczyt
częstotliwości i emisji z radia przy wpisywaniu łączności, przestrajanie z dziennika. Maszyna
dostanie port szeregowy. Na PC emulator połączy go przez TCP z mostkiem WiFi↔port szeregowy
(moduł ESP8285 przy gnieździe ACC radia) albo z portem szeregowym komputera. Na Pico port
będzie wyprowadzony na UART.
