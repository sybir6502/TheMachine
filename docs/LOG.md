# LOG – dziennik łączności krótkofalarskich

LOG to dziennik łączności (QSO) dla PS/M, napisany w Pascalu Maszyny
([PASCAL.md](PASCAL.md)). Łączności trzyma w pliku `LOG.DBF` w formacie dBASE, więc można je
też przeglądać, szukać i poprawiać programem BAZA ([BAZA.md](BAZA.md)). Eksportuje dziennik
do pliku ADIF, który czytają inne programy i serwisy (QRZ.com, LoTW, eQSL, Club Log).
Czas łączności bierze z zegara Maszyny (UTC), a częstotliwość i emisję może brać z radia
FT-817 przez CAT.

Źródło: `sw/pascal/log.pas`. Korzysta z modułów `sw/pascal/dbf.inc` i `sw/pascal/ft817.inc`.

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
Zapisano QSO nr 1: SP5XYZ 40m 7.074 FT8 -10/-12
```

W nawiasach jest wartość domyślna, którą przyjmuje sam Enter. Częstotliwość i emisja
domyślnie są takie jak w poprzedniej łączności. Pasmo LOG wylicza z częstotliwości
(od 160 m do 70 cm), a częstotliwość spoza pasm odrzuca. RST domyślnie to 59, a dla CW
i RTTY 599.

Łączność można też wpisać w jednej linii. LOG wtedy o nic nie pyta i od razu ją zapisuje:

```text
SP9ABC 14:52z> sp5gdx cw 144.050 599 579 dobry odbior
Zapisano QSO nr 2: SP5GDX 2m 144.050 CW 599/579 dobry odbior
```

Po znaku mogą być, w dowolnej kolejności: emisja (`CW`, `SSB`, `FT8`…), częstotliwość
(z kropką albo przecinkiem: `144.050`, `7,074`) i raporty (pierwszy to nadany, drugi
odebrany; także `-10` dla FT8). Pierwsze słowo, które nie jest żadnym z nich, zaczyna uwagi
– wszystko do końca linii. Czego nie podano, bierze się z wartości domyślnych: częstotliwość
i emisja z poprzedniej łączności albo z radia, raport 59 (599 dla CW i RTTY), imię, QTH
i lokator z poprzedniej łączności z tą stacją. Tak samo działa `N ZNAK dane`.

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
| `ZNAK dane` | łączność w jednej linii (wyżej) |
| `N` | nowa łączność (LOG zapyta o znak) |
| `L [nr]` | ostatnie łączności albo łączności od podanego numeru |
| `S tekst` | szukanie znaku zawierającego tekst |
| `U nr` | usunięcie łączności (oznaczenie `*`; z pliku usuwa ją `PACK` w BAZA) |
| `E` | eksport do `LOG.ADI` (ADIF) |
| `W` | statystyka: liczba łączności na każdym paśmie |
| `Z` | ustawienie daty i godziny UTC |
| `R [MHz\|emisja]` | radio przez CAT (niżej) |
| `C` | zmiana własnego znaku, lokatora i prędkości CAT |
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

## Radio przez CAT (FT-817)

LOG odczytuje z radia Yaesu FT-817 (także FT-818, FT-857, FT-897) częstotliwość i emisję,
a poleceniem `R` przestraja je. Radio łączy się z portem szeregowym AUX Maszyny. Obsługę CAT
zawiera moduł `sw/pascal/ft817.inc`, którego mogą używać też inne programy w Pascalu
([PASCAL.md](PASCAL.md)).

**Interfejs Bluetooth na PC.** Interfejs Bluetooth podłączony do gniazda ACC radia trzeba
sparować z komputerem. Widać go wtedy jako port szeregowy:

- Linux: `sudo rfcomm bind 0 AA:BB:CC:DD:EE:FF` (adres interfejsu z `bluetoothctl devices`)
  tworzy `/dev/rfcomm0`;
- Windows: po sparowaniu interfejs ma port `COMx` (Ustawienia → Bluetooth → Więcej opcji
  Bluetooth → Porty COM, port „wychodzący”).

Potem:

```bash
maszyna run --disk psm --aux /dev/rfcomm0      # Windows: --aux COM5
```

**Kabel** (przejściówka USB-UART do gniazda ACC): `--aux /dev/ttyUSB0`. **Mostek WiFi↔port
szeregowy** (np. z ESP8266/ESP8285): `--aux tcp:192.168.1.50:23`. **Bez radia:** `--aux ft817`
uruchamia symulator FT-817 (na start 14,200 MHz USB, S9).

Na Pico port AUX to UART1 (GP4, GP5, [pico/README.md](../pico/README.md#port-aux-cat-radia)).

Prędkość CAT ustawia się w LOG poleceniem `C`. Musi być taka sama jak CAT RATE w menu radia
(4800, 9600 albo 38400; FT-817: menu 14). Dla interfejsu Bluetooth decyduje prędkość
ustawiona między interfejsem a radiem. Pytanie o prędkość pojawia się tylko wtedy, gdy port
AUX jest podłączony. `0` wyłącza CAT.

Gdy radio odpowiada:

- LOG przy starcie pisze `Radio: 14.200 MHz SSB`, a znak zachęty pokazuje bieżącą
  częstotliwość i emisję: `SP9ABC 14:30z 7.074 CW> `;
- przy nowej łączności częstotliwość i emisja z radia są wartościami domyślnymi (wystarczy
  Enter);
- emisje z radia są zamieniane na nazwy do dziennika: LSB i USB na SSB, CWR na CW, WFM na FM.
  Przy DIG i PKT zostaje ostatnio wpisana emisja cyfrowa (np. FT8), a jeśli jej nie było,
  wpisuje się DIG.

| polecenie | działanie |
|---|---|
| `R` | stan radia: częstotliwość, pasmo, emisja, S-metr |
| `R 7.074` | przestrojenie radia (tylko w pasmach amatorskich) |
| `R CW` | zmiana emisji (LSB, USB, CW, CWR, AM, FM, DIG, PKT; SSB = LSB poniżej 10 MHz, wyżej USB) |

Jeśli radio nie odpowie w ciągu 0,5 s (wyłączone, zła prędkość), LOG działa dalej bez niego
i spróbuje ponownie przy następnej łączności albo poleceniu `R`. Emulator musi wtedy działać
z normalnym taktowaniem: przy `--mhz 0` czas oczekiwania na odpowiedź radia jest za krótki.
