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
| 2 | kontroler sieci, transport UDP, ogłoszenia, potwierdzenia, program „czat” | planowane |
| 3 | serwer plików: program SERWER, dysk sieciowy u klienta | planowane |
| 4 | operacje bezpośrednie z zatwierdzaniem | planowane |
| 5 | polecenia sieciowe w BASIC-u | planowane |
| 6 | Pico 2 W: ten sam protokół przez Wi-Fi | gdy będzie sprzęt |

Założenia:

* **Zasięg:** sieć domowa. Maszyny w jednej sieci IP widzą się nawzajem.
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

## 2. Pakiet w sieci (UDP, port 6809)

| pole | rozmiar | znaczenie |
|---|---|---|
| znacznik i wersja | 4 B | `M9N` + wersja; obce pakiety od razu odpadają |
| nazwa sieci | 16 B | inna nazwa = pakiet ignorowany |
| nadawca, odbiorca | 1 + 1 B | numery stacji |
| port | 1 B | usługa na stacji docelowej |
| rodzaj | 1 B | dane, potwierdzenie, odmowa (z powodem), ogłoszenie stacji |
| numer kolejny | 2 B | do wykrywania powtórzeń |
| długość + dane | 2 B + do 512 B | treść (np. jeden sektor) |

* **Ogłoszenia:** stacja ogłasza się przy starcie i co ok. 30 s komunikatem do wszystkich
  (rozgłoszenie UDP). Każda Maszyna trzyma tabelę „numer stacji → adres IP”. Gdy dwie
  Maszyny mają ten sam numer, obie wyłączają sieć z komunikatem.
* **Potwierdzenia:** pakiet z danymi musi dostać potwierdzenie albo odmowę w ok. 200 ms.
  Inaczej kontroler powtarza go do 3 razy i dopiero wtedy zgłasza „stacja nie odpowiada”.
  Numer kolejny pozwala odbiorcy pominąć powtórzony pakiet, który już przyjął.

## 3. Kontroler sieci (`$FF70-$FF7F`)

* **Rejestry:** numer własnej stacji (kopia z pamięci ustawień); stacja docelowa, port,
  adres danych (DMA) i długość; rozkaz; status (gotowy / zajęty / pakiet czeka) i kod
  wyniku; nadawca i długość odebranego pakietu; włączenie przerwania IRQ.
* **Rozkazy:** wyślij, otwórz port (z buforem na odbiór), zamknij port, odczytaj tabelę stacji.
* **Porty:** 1-127 dla programów użytkownika, od 128 usługi systemowe:
  128 – serwer plików, 129 – operacje bezpośrednie.

Wysyłanie trwa milisekundy, a nie chwilę jak przy dysku, więc kontroler ma **bit „zajęty”**:
program czeka na wynik albo na przerwanie.

Pierwszy test etapu: program „czat”, który wysyła wpisane linie do wybranej stacji
i wypisuje to, co przychodzi.

## 4. Serwer plików: dysk sieciowy

**Serwer** to Maszyna (stacja 254) z programem **SERWER** w asemblerze:

* udostępnia dyski ze swojej biblioteki;
* obsługuje prośby: lista dysków, podłącz (tylko odczyt albo z zapisem), odłącz,
  czytaj sektor, zapisz sektor;
* pilnuje zasady **„wielu czyta, jeden pisze”**: drugą prośbę o zapis odrzuca z powodem
  „dysk zajęty do zapisu przez stację 7”;
* na ekranie pokazuje dziennik: kto jest podłączony i kto co czyta lub zapisuje.

**Klient** podłącza dysk serwera jako swój napęd, np. „napęd 2 = dysk DANE ze stacji 254”.
Robi to kontroler dysku: zwykłe rozkazy sektorowe na takim napędzie zamienia na prośby
do serwera. Dzięki temu monitor, BASIC, gra i arkusz działają przez sieć bez zmian:
`B` startuje program z serwera, a `SAVE`/`LOAD` i zapis arkusza trafiają na serwer.

Potrzebna jest mała zmiana w ROM: procedury czytania i zapisu sektora (`DREAD`, `DWRITE`)
muszą zaczekać, aż dysk przestanie być „zajęty”. Dziś zakładają, że operacja kończy się
natychmiast. W ROM zostało na to 44 bajty.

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
