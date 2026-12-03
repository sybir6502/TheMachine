# Sieć Maszyn (projekt)

*English version: [en/NETWORK.md](en/NETWORK.md)*

Prosta sieć kilku Maszyn w domu, wzorowana na Econecie z BBC Micro: każda Maszyna
ma numer stacji, wiadomości trafiają do „portów” na stacji docelowej, a pierwszą
usługą jest serwer plików. Zamiast kabla i własnego protokołu elektrycznego używamy
domowej sieci (Wi-Fi lub LAN) i pakietów UDP.

Stan prac:

| etap | zakres | stan |
|---|---|---|
| 1 | pamięć ustawień, numer stacji i nazwa sieci, polecenie `N` | **gotowe** |
| 2 | kontroler sieci, transport UDP, ogłoszenia, potwierdzenia, polecenia BASIC-a, program `czat.bas` | **gotowe** |
| 3 | serwer dysków: `SERWER.COM` i dyski sieciowe E:, F: w systemie PS/M ([SYSTEM.md](SYSTEM.md#6-sieć-serwer-sektorów)) | **gotowe** |
| 4 | operacje bezpośrednie z zatwierdzaniem | planowane |
| 5 | dalsze polecenia sieciowe w BASIC-u (np. dyski sieciowe) | planowane |
| 6 | Pico 2 W: ten sam protokół przez Wi-Fi | gdy będzie sprzęt |

Założenia:

* **Zasięg:** sieć domowa. Maszyny w jednej sieci IP widzą się nawzajem.
* **Uruchomienie na PC:** `maszyna run` zawsze podłącza sieć (UDP, port 6809); działa ona,
  gdy Maszyna ma numer stacji. Kilka Maszyn może działać na jednym komputerze, każda
  z własnym plikiem ustawień:

  ```bash
  maszyna run --disk basic --nvram stacja1.nvram --station 1 --net DOM
  maszyna run --disk basic --nvram stacja2.nvram --station 2 --net DOM
  ```

  Opcje: `--net-port N` zmienia port (wszystkie Maszyny sieci muszą mieć ten sam),
  `--net-bcast ADRES` – adres rozgłoszeń (domyślnie `255.255.255.255`; gdy komputer
  nie jest podłączony do żadnej sieci, na jednym komputerze działa `127.255.255.255`).
  Jeśli w Ubuntu włączona jest zapora (`ufw`), trzeba wpuścić UDP z sieci domowej,
  np. `sudo ufw allow from 192.168.0.0/16 proto udp`.
* **Ochrona:** wystarczy nazwa sieci. Pakiety z inną nazwą są ignorowane. To chroni przed
  pomyłką, a nie przed włamaniem.
* **Numery stacji jak w Econecie:** 1-254 to stacje, 255 oznacza „wszyscy”, 0 – brak numeru
  (sieć wyłączona). Umownie **254 to serwer plików**.
* **Operacje bezpośrednie** (odczyt i zapis cudzej pamięci, uruchomienie kodu) wymagają
  zgody na Maszynie, do której przychodzi prośba.
* **Dysk sieciowy:** wielu czyta, jeden pisze.

## 1. Pamięć ustawień (gotowe)

W Econecie numer stacji ustawiało się zworkami na płycie. Maszyna ma do tego 64 bajty
pamięci nieulotnej, które trwają po restarcie i wyłączeniu.

| bajty | zawartość |
|---|---|
| 0-1 | znacznik `NV` (program nie może go zmienić) |
| 2 | numer stacji 1-254; 0 = sieć wyłączona |
| 3-18 | nazwa sieci, do 16 znaków ASCII, uzupełniona zerami |
| 19 | zgoda na operacje bezpośrednie: 0 nie, 1 tak (każda wymaga zatwierdzenia) |
| 20-63 | zapas |

Rejestry:

| adres | R/W | znaczenie |
|---|---|---|
| `$FF52` | R/W | numer bajtu 0-63 |
| `$FF53` | R/W | wartość bajtu; po każdym odczycie i zapisie numer rośnie o 1 |

Przykład: odczyt numeru stacji w asemblerze.

```asm
        LDA #2
        STA $FF52       ; bajt 2
        LDB $FF53       ; B = numer stacji
```

**Gdzie trwa zawartość:**

* na PC w pliku, domyślnie `maszyna.nvram` w katalogu biblioteki dysków
  (`./dyski` lub `$MASZYNA_DYSKI`); inny plik wskazuje `--nvram PLIK`;
* na Pico 2 we fragmencie pamięci flash (zapis z opóźnieniem, żeby nie zużywać flasha).

Kilka Maszyn uruchomionych na jednym komputerze musi mieć **osobne pliki**, inaczej
miałyby ten sam numer:

```bash
maszyna run --nvram stacja1.nvram
maszyna run --nvram serwer.nvram
```

**Ustawianie numeru:**

* w monitorze: `N 5 DOM` – stacja 5 w sieci DOM (numer dziesiętnie, nazwa wielkimi literami);
  `N 7` zmienia tylko numer, `N 0` wyłącza sieć, samo `N` pokazuje ustawienia;
* z linii poleceń: `maszyna run --station 5 --net DOM` (zapisuje do pliku, kolejne
  uruchomienia pamiętają);
* z programu: przez rejestry `$FF52-$FF53`.

Monitor pokazuje ustawienia przy starcie i w poleceniu `I`:

```text
MASZYNA 6809  monitor v0.1
RAM: 512 KB
Dysk: brak
Stacja: 5, siec DOM
>
```

## 2. Pakiet w sieci (UDP, port 6809) – gotowe

| pole | rozmiar | znaczenie |
|---|---|---|
| znacznik i wersja | 4 B | `M9N` + wersja; obce pakiety od razu odpadają |
| nazwa sieci | 16 B | inna nazwa = pakiet ignorowany |
| nadawca, odbiorca | 1 + 1 B | numery stacji |
| port | 1 B | usługa na stacji docelowej |
| rodzaj | 1 B | dane, potwierdzenie, odmowa (z powodem), ogłoszenie stacji |
| numer kolejny | 2 B | do wykrywania powtórzeń |
| długość + dane | 2 B + do 512 B | treść (np. jeden sektor) |

Rodzaje pakietów: 1 dane, 2 potwierdzenie, 3 odmowa (powód w danych: 1 = port zamknięty),
4 „witajcie” (ogłoszenie przy starcie; inne stacje odpowiadają), 5 „jestem” (odpowiedź
i ogłoszenie co 30 s). Ogłoszenia niosą losowy identyfikator Maszyny (4 B).

Na PC każda Maszyna ma dwa gniazda UDP: wspólny port 6809 (z `SO_REUSEADDR`, więc słucha
na nim kilka Maszyn naraz) odbiera rozgłoszenia, a własne gniazdo na losowym porcie
wysyła wszystko i odbiera pakiety skierowane do tej stacji.

* **Ogłoszenia:** stacja ogłasza się przy starcie (oraz po zmianie numeru lub nazwy sieci)
  i co 30 s komunikatem do wszystkich (rozgłoszenie UDP); kto usłyszy ogłoszenie startowe,
  odpowiada od razu, więc nowa stacja zna sieć po chwili. Każda Maszyna trzyma tabelę
  „numer stacji → adres IP i port”. Stacja, która milczy ponad 95 s, znika z tabeli.
* **Konflikt numerów:** gdy dwie Maszyny mają ten sam numer (rozpoznają się po
  identyfikatorze), obie wyłączają sieć i ustawiają bit konfliktu. Zmiana numeru
  (`N`, `STATION`) lub rozkaz 6 włącza sieć z powrotem.
* **Potwierdzenia:** pakiet z danymi musi dostać potwierdzenie albo odmowę w ok. 200 ms.
  Inaczej kontroler powtarza go do 3 razy i dopiero wtedy zgłasza „stacja nie odpowiada”.
  Numer kolejny pozwala odbiorcy pominąć powtórzony pakiet, który już przyjął.

## 3. Kontroler sieci (`$FF70-$FF7C`) – gotowe

| adres | R/W | znaczenie |
|---|---|---|
| `$FF70` | R | status: b7 wysyłanie trwa, b6 czeka pakiet, b5 sieć włączona, b4 konflikt numerów |
| `$FF70` | W | rozkaz (tabela niżej) |
| `$FF71` | R | wynik ostatniego rozkazu (tabela niżej) |
| `$FF72` | R/W | stacja docelowa (255 = wszyscy) |
| `$FF73` | R/W | port (1-255) |
| `$FF74-$FF75` | R/W | adres danych w pamięci (DMA, przez MMU) |
| `$FF76-$FF77` | R/W | długość danych do wysłania (do 512); po odbiorze – długość odebranych |
| `$FF78` | R | nadawca odebranego pakietu |
| `$FF79` | R | port odebranego pakietu |
| `$FF7A` | R/W | b0 = przerwanie IRQ, gdy czeka pakiet |
| `$FF7B` | R | numer własnej stacji (0 = sieć wyłączona lub konflikt) |
| `$FF7C` | R | liczba czekających pakietów (kontroler mieści 4) |

| rozkaz | działanie |
|---|---|
| 1 | wyślij `$FF76` bajtów spod `$FF74` do stacji `$FF72`, port `$FF73`; czekaj, aż b7 statusu zgaśnie |
| 2 | odbierz najstarszy pakiet pod `$FF74`; ustawia `$FF76`, `$FF78`, `$FF79` |
| 3 / 4 | otwórz / zamknij port `$FF73` |
| 5 | zapisz pod `$FF74` tabelę stacji: 32 B, bit n = stacja n jest w sieci (z własną) |
| 6 | ogłoś się na nowo (kasuje konflikt numerów) |
| 7 | zamknij wszystkie porty |

| wynik | znaczenie |
|---|---|
| 0 | udało się |
| 1 | stacja nie odpowiada (brak potwierdzenia po 4 próbach co 200 ms) |
| 2 | odmowa: port u odbiorcy zamknięty |
| 3 | nie ma takiej stacji w sieci |
| 4 | sieć wyłączona |
| 5 | złe argumenty (port 0, długość ponad 512, wysyłanie do siebie) |
| 6 | brak pakietu do odebrania |
| 7 | poprzednie wysyłanie jeszcze trwa |

Wiadomości do wszystkich (stacja 255) nie są potwierdzane. Gdy skrzynka odbiorcza jest
pełna, odbiorca nie potwierdza pakietu, więc nadawca go powtórzy. Powtórzony pakiet
(ten sam numer kolejny) jest potwierdzany ponownie, ale nie trafia drugi raz do skrzynki.
Reset Maszyny zamyka porty i opróżnia skrzynkę.

Umowa co do portów: 1-127 dla programów użytkownika (czat używa portu 1),
od 128 usługi systemowe: 128 – serwer plików, 129 – operacje bezpośrednie,
130 – odpowiedzi serwera dysków dla klienta PS/M.

Przykład w asemblerze (stałe z `sw/rom.inc`): wysłanie 6 bajtów spod `$2000` do stacji 2,
port 7.

```asm
        LDD #$0207
        STD NDST        ; stacja 2, port 7
        LDD #$2000
        STD NDMA
        LDD #6
        STD NLEN
        LDA #1
        STA NSTAT       ; wyslij
WAIT    LDA NSTAT
        BMI WAIT        ; b7 = jeszcze czeka na potwierdzenie
        LDA NRES        ; 0 = doszlo
```

## 3a. Sieć w BASIC-u – gotowe

Polecenia `STATION`, `STATIONS`, `NETOPEN`, `NETCLOSE`, `NETSEND` oraz funkcje `NET(n)`,
`NET$` i `INKEY$` opisuje [BASIC.md](BASIC.md#sieć). Program `sw/czat.bas` to czat:
wiadomości od innych pojawiają się w trakcie pisania własnej.

## 4. Serwer dysków – gotowe (w systemie PS/M)

**Serwer** to Maszyna (stacja 254) z programem `SERWER.COM` pod systemem PS/M. Udostępnia
dyski ze swojej biblioteki, obsługuje prośby „podłącz” (tylko odczyt albo z zapisem),
„odłącz”, „czytaj sektor” i „zapisz sektor”, pilnuje zasady **„wielu czyta, jeden pisze”**
(druga stacja dostaje dysk tylko do odczytu i dowiaduje się, która stacja pisze) i wypisuje
dziennik podłączeń.

**Klient** pod PS/M podłącza dysk serwera jako napęd E: lub F: poleceniem
`NET E: 254 DANE`; BIOS systemu zamienia odczyt i zapis sektorów na prośby do serwera.
Wszystkie programy PS/M (`DIR`, `PIP`, `STAT`, `BASIC.COM`…) działają więc na dysku
sieciowym bez zmian. Opis i protokół: [SYSTEM.md](SYSTEM.md#6-sieć-serwer-sektorów).

Dysk sieciowy poza PS/M (w monitorze i w BASIC-u uruchomionym z ROM-u) wymagałby obsługi
w kontrolerze dysku i zmiany procedur `DREAD`/`DWRITE` w ROM-ie – to zostaje na etap 5.

## 5. Operacje bezpośrednie z zatwierdzaniem

* **Operacje:** odczyt bloku pamięci, zapis bloku pamięci, uruchomienie kodu pod adresem,
  podgląd ekranu.
* **Domyślnie wyłączone.** Działają tylko wtedy, gdy w pamięci ustawień Maszyny docelowej
  włączono zgodę (bajt 19).
* **Zatwierdza kontroler,** a nie program, więc prośbę da się przyjąć bez względu na to,
  co jest uruchomione (gra, arkusz, BASIC). Okno Maszyny docelowej (na Pico – ekran)
  pokazuje komunikat nałożony na obraz:

  ```text
  Stacja 5 chce ZAPISAC 200 B od $1000. Zezwolic? T - raz, N - nie, Z - do konca sesji
  ```

  Bez odpowiedzi przez 30 s prośba jest odrzucana, a nadawca dostaje „odmowa”.
* **Każda operacja trafia do dziennika** na Maszynie docelowej.

## 6. Testy

Każdy etap kończy się testami automatycznymi. Kilka Maszyn da się uruchomić w jednym
procesie testowym i sprawdzić, że naprawdę wymieniają dane przez UDP.
