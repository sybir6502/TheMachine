# Architektura Maszyny 6809

*English version: [en/ARCHITECTURE.md](en/ARCHITECTURE.md)*

## Warstwy

```text
┌───────────────────────────── platforma (host / MCU) ─────────────────────────────┐
│  RAM: &mut [u8]   ROM: &[u8]   impl Terminal   impl Storage       pętla run()     │
└──────────────────────────────────────┬────────────────────────────────────────────┘
                                       │
┌──────────────────────────── maszyna-core (no_std) ────────────────────────────────┐
│  Machine { cpu: Cpu, sys: System }                                                │
│     Cpu ── Bus::read/write ──> System: MMU + ROM + I/O                            │
│                                  ├─ TerminalPort<T>   ($FF10)                     │
│                                  ├─ DiskController<S> ($FF20, 4 napędy, DMA)      │
│                                  ├─ Timer 50 Hz       ($FF30)                     │
│                                  ├─ Video             ($FF40, obraz w stronie RAM)│
│                                  ├─ Psg (AY-3-8912)   ($FF60, próbki dla platformy)│
│                                  ├─ Nvram             ($FF52, pamięć ustawień)    │
│                                  ├─ AuxPort           ($FF54, przez impl AuxLink) │
│                                  ├─ NetController     ($FF70, przez impl NetLink) │
│                                  └─ NesCard (PPU, APU, pady NES; gdy SYSCTL b1)   │
└───────────────────────────────────────────────────────────────────────────────────┘
```

`Machine::run(cykle)` wykonuje rozkazy do wyczerpania przydziału albo do zatrzymania
(`StopReason::Exit` po zapisie do `$FF01`, `IllegalOpcode` przy nieznanym kodzie).
Platforma odpowiada za tempo: host zasypia między porcjami po 10 ms, by utrzymać zadane MHz.

## Mapa pamięci

Pełny opis z rejestrami wszystkich urządzeń i podziałem pamięci przez monitor,
BASIC i programy jest w [MAPA_PAMIECI.md](MAPA_PAMIECI.md). Poniżej skrót.

Przestrzeń CPU (64 KB) to 4 okna po 16 KB. Każde okno pokazuje dowolną stronę
fizycznego RAM wskazaną w rejestrze MMU.

| adresy CPU | zawartość |
|---|---|
| `$0000-$3FFF` | okno 0 → strona `MMU[0]` (po resecie 0) |
| `$4000-$7FFF` | okno 1 → strona `MMU[1]` (po resecie 1) |
| `$8000-$BFFF` | okno 2 → strona `MMU[2]` (po resecie 2) |
| `$C000-$FFFF` | okno 3 → strona `MMU[3]` (po resecie 3) |
| `$E000-$FFFF` | ROM 8 KB, gdy `SYSCTL.b0=1`; zapisy trafiają do RAM pod spodem |
| `$FF00-$FF7F` | rejestry I/O (zawsze, przesłaniają ROM i RAM) |

Liczba stron = RAM / 16 KB: 256 KB = 16 stron, 512 KB = 32, 1 MB = 64.
Numer strony jest brany modulo liczba stron.

Po wyłączeniu ROM (`SYSCTL=0`) cały obszar `$E000-$FFFF` (poza I/O) jest RAM-em.
Krótszy ROM (opcja `--rom`, np. dawny 4 KB) jest umieszczany tak, by kończył się na `$FFFF`.
Program musi wtedy sam umieścić wektory przerwań pod `$FFF0-$FFFF`.

### Rejestry I/O

| adres | R/W | znaczenie |
|---|---|---|
| `$FF00` | R/W | SYSCTL: b0 = ROM włączony |
| `$FF01` | W | EXIT: zatrzymanie emulatora z kodem = zapisana wartość |
| `$FF02` | R | identyfikator `'M'` |
| `$FF03` | R | liczba stron RAM (0 = 256) |
| `$FF08-$FF0B` | R/W | MMU: strona dla okien 0-3 |
| `$FF10` | R | terminal, status: b0 = znak odebrany, b1 = nadajnik wolny, b7 = IRQ |
| `$FF11` | R/W | terminal, dane |
| `$FF12` | R/W | terminal, sterowanie: b0 = IRQ przy odbiorze znaku |
| `$FF20` | R/W | dysk: zapis = rozkaz, odczyt = status (b7 nośnik w wybranym napędzie, b6 błąd, b0 dane w buforze) |
| `$FF21-$FF23` | R/W | dysk: LBA (24 bity, big-endian) |
| `$FF24` | R/W | dysk: port danych bufora (PIO) |
| `$FF25-$FF26` | R/W | dysk: adres DMA (adres CPU, tłumaczony przez MMU) |
| `$FF27-$FF29` | R | dysk: pojemność wybranego napędu w sektorach |
| `$FF2A` | R/W | dysk: wybrany napęd 0-3 |
| `$FF2B` | R | dysk: kod błędu ostatniej operacji (0 = brak) |
| `$FF30` | R/W | zegar: zapis b0 = IRQ włączone; odczyt b7 = tyknięcie (odczyt kasuje) |
| `$FF31` | R | zegar: licznik tyknięć mod 256 |
| `$FF32-$FF3A` | R/W | zegar czasu rzeczywistego (data i godzina UTC), patrz [MAPA_PAMIECI.md](MAPA_PAMIECI.md#zegar-czasu-rzeczywistego) |
| `$FF40-$FF4C` | | karta graficzna, patrz niżej |
| `$FF60` | R/W | dźwięk: numer rejestru układu zgodnego z AY-3-8912 (0-15) |
| `$FF61` | R/W | dźwięk: zawartość wybranego rejestru |
| `$FF70-$FF7C` | R/W | kontroler sieci (UDP), patrz [SIEC.md](SIEC.md) |
| `$FF50` | R | stan klawiszy do gier: b0 ←, b1 →, b2 ↑, b3 ↓, b4 spacja (1 = wciśnięty teraz) |
| `$FF52-$FF53` | R/W | pamięć ustawień (64 B, nieulotna): numer bajtu, wartość; patrz [SIEC.md](SIEC.md) |
| `$FF54-$FF56` | R/W | port szeregowy AUX: status, dane, prędkość; patrz [MAPA_PAMIECI.md](MAPA_PAMIECI.md#port-szeregowy-aux) |

Rozkazy sektorowe (dotyczą wybranego napędu): `$00` zeruj wskaźnik bufora i błąd,
`$01` czytaj do bufora, `$02` zapisz bufor, `$03` czytaj przez DMA, `$04` zapisz przez DMA.
Operacje są natychmiastowe. Po sukcesie LBA rośnie o 1, a adres DMA o 512,
więc kolejne sektory czyta się, powtarzając sam rozkaz.

Rozkazy biblioteki dysków wymieniają z programem 64-bajtowy rekord pod adresem DMA:

| bajty | pole |
|---|---|
| 0-15 | nazwa dysku (ASCII, zakończona 0) |
| 16-47 | etykieta (ASCII, zakończona 0) |
| 48-50 | rozmiar w sektorach (big-endian) |
| 51 | napęd, do którego dysk jest podłączony (`$FF` = żaden) |

| rozkaz | działanie |
|---|---|
| `$10` | wypełnij rekord opisem dysku nr LBA w bibliotece (kolejność alfabetyczna; błąd 1 = koniec listy) |
| `$11` | utwórz dysk: nazwa, rozmiar (parzysta liczba sektorów) i etykieta z rekordu |
| `$12` | usuń dysk o nazwie z rekordu |
| `$13` | podłącz dysk o nazwie z rekordu do wybranego napędu |
| `$14` | odłącz wybrany napęd |
| `$15` | wypełnij rekord opisem dysku w wybranym napędzie |
| `$16` | ustaw etykietę (z rekordu) dysku w wybranym napędzie |

Kody błędów (`$FF2B`): 1 nie ma takiego dysku, 2 dysk już istnieje, 3 dysk podłączony,
4 niepoprawna nazwa, rozmiar lub sektor, 5 błąd wejścia/wyjścia, 6 operacja niedostępna,
7 napęd pusty.

**Etykieta** jest zapisana w samym obrazie: sektor 0, bajty `$10-$2F` (zakończona 0).
Nie koliduje z nagłówkiem dysku startowego (bajty 0-7). Program, który nadpisze
cały sektor 0, kasuje też etykietę.

### Karta graficzna

Obraz to jedna strona RAM (16 KB, domyślnie strona 4), a program rysuje, zapisując
do niej bajty, np. po włączeniu jej w okno MMU. Obszar obrazu ma 320×200 punktów
i otacza go ramka.

| tryb | układ strony obrazu |
|---|---|
| 0 wyłączony | – (widać tylko ramkę) |
| 1 tekst 40×25 | `$0000` 1000 kodów znaków (wiersz po 40), `$0400` 1000 atrybutów: b0-3 kolor znaku, b4-7 tło; znak ≥ 128 rysowany w negatywie |
| 2 grafika 320×200, 4 kolory | 80 bajtów na linię, 2 bity na punkt (b7-6 to punkt lewy), kolory przez PAL0-3 |
| 3 grafika 160×200, 16 kolorów | 80 bajtów na linię, 4 bity na punkt (b7-4 to punkt lewy), punkt podwojony w poziomie |

| adres | R/W | znaczenie |
|---|---|---|
| `$FF40` | R/W | tryb 0-3 |
| `$FF41` | R/W | strona RAM z obrazem |
| `$FF42` | R/W | kolor ramki 0-15 |
| `$FF43` | R/W | b0 = przerwanie IRQ na początku każdej klatki |
| `$FF44` | R | b7 = nowa klatka (odczyt kasuje) |
| `$FF45` | R | licznik klatek (50 na sekundę) |
| `$FF46-$FF49` | R/W | PAL0-PAL3: kolory 0-15 dla trybu 2 |
| `$FF4A-$FF4B` | R/W | kursor tekstowy: kolumna, wiersz |
| `$FF4C` | R/W | b0 = kursor widoczny (miga) |

Paleta 16 kolorów jest stała (`PALETTE_RGB` w `devices/video.rs`); znaki rysuje
czcionka 8×8 z biblioteki `font8x8` (licencja MIT).

Platforma wyświetla obraz przez `System::render_line(y, &mut [u8; 320])`, które daje
numery kolorów jednej linii. Na PC tak buduje się klatkę okna (`maszyna run --video`,
biblioteka minifb) i zrzut PNG (`--png PLIK`). Na Pico 2 ta sama funkcja może karmić
wyjście HDMI linia po linii, np. na drugim rdzeniu, bez kopii całego obrazu.

### Dźwięk

Generator zgodny z AY-3-8912: 3 kanały tonowe, szum (17-bitowy rejestr przesuwny),
obwiednia z 16 kształtami i mikser, z tymi samymi 16 rejestrami co oryginał.
Program wybiera rejestr pod `$FF60` i zapisuje lub czyta go pod `$FF61`.

| rejestr | znaczenie |
|---|---|
| 0-1, 2-3, 4-5 | okres tonu kanałów A, B, C (12 bitów; młodszy bajt, potem b0-3 starszego) |
| 6 | okres szumu (5 bitów) |
| 7 | mikser: b0-2 ton A/B/C wyłączony, b3-5 szum A/B/C wyłączony (1 = wyłączony) |
| 8-10 | głośność A, B, C: b0-3 poziom, b4 = według obwiedni |
| 11-12 | okres obwiedni (16 bitów) |
| 13 | kształt obwiedni; zapis uruchamia ją od początku |
| 14-15 | porty wejścia/wyjścia (tylko pamiętają wartość) |

Układ taktuje zegar Maszyny (2 MHz), więc ton ma częstotliwość 125 000 / okres Hz.
Głośność ma 16 poziomów co ok. 3 dB. Jak w oryginale, kanał z wyłączonym tonem
i szumem daje stałe napięcie; filtr górnoprzepustowy na wyjściu usuwa składową stałą.

Rdzeń liczy próbki sam, w rytmie emulowanego czasu, a zapis rejestru działa
od właściwej próbki. Platforma ustawia częstotliwość próbkowania
(`sys.sound.set_sample_rate`; 0 = wyłączony, bez kosztu) i odbiera próbki
(`sys.sound.read_samples`). Na PC `run --sound` wysyła je do `pacat`, `pw-cat`
lub `aplay`, bez zależności od bibliotek ALSA przy kompilacji, a `--wav PLIK`
nagrywa je do pliku. Na Pico 2 te same próbki mogą trafić do PWM lub
przetwornika I²S.

### Karta NES

Opcjonalna karta rozszerzeń (`devices::nes`, cecha `nes`) z układem obrazu zgodnym
z PPU 2C02, dźwięku zgodnym z APU 2A03, dwoma portami padów NES i zegarem wirtualnym
NES. Włącza ją bit 1 rejestru `SYSCTL`; wtedy zajmuje `$FE00-$FEFF` (port czasu)
i `$FF80-$FFBF` (rejestry). Służy grom NES przetłumaczonym na kod 6809 przez
`maszyna nes translate` – opis, rejestry i wyniki porównań w [NES.md](NES.md). Na PC okno
`--video` pokazuje wtedy obraz NES 256×240, klawiatura działa jak pad, a dźwięk APU trafia
do `--sound`/`--wav`.

### Stan klawiszy

Terminal przekazuje tylko znaki, a do gier potrzebna jest informacja, czy klawisz
jest wciśnięty właśnie teraz. Rejestr `$FF50` podaje ją dla strzałek i spacji.
Ustawia go platforma przez pole `System::keys`. Na PC robi to okno `--video`,
gdy ma fokus; na Pico 2 może to robić klawiatura USB. Bez okna rejestr ma wartość 0,
a programy (np. `sw/cegielki.asm`) mogą wtedy korzystać ze znaków z terminala.

Przerwania: terminal, zegar i karta graficzna zgłaszają **IRQ** (linia poziomowa). **NMI**
zgłasza klawisz Ctrl+B (przerwanie programu, patrz niżej). FIRQ jest dostępne w API rdzenia
(`Cpu::set_firq`) dla przyszłych urządzeń.

## Monitor w ROM

Układ RAM w stronie 0 (okno 0 nie powinno być przełączane, bo jest tam stos):

| adresy | przeznaczenie |
|---|---|
| `$0000-$00FF` | wolne (strona bezpośrednia programów) |
| `$0100-$010B` | wektory przerwań w RAM: SWI3, SWI2, FIRQ, IRQ, SWI, NMI |
| `$0110-$01FF` | zmienne monitora |
| `$0200-$02FF` | bufor linii |
| `$0300-$04FF` | bufor sektora |
| `$0500-$07FF` | stos systemowy (szczyt `$0800`) |
| `$0800-…` | programy (zalecany adres `$1000`) |

Polecenie `N [nr [siec]]` ustawia numer stacji (dziesiętnie, 1-254; 0 wyłącza sieć) i nazwę
sieci w pamięci ustawień; samo `N` je pokazuje. Opis sieci: [SIEC.md](SIEC.md).

Polecenie `U adres [ile]` to deasembler: tłumaczy bajty od podanego adresu na rozkazy 6809
(wszystkie strony kodów i tryby adresowania; skoki z adresem docelowym). Wynik jest
w składni assemblera Maszyny. Gdzie assembler wybrałby krótszą formę, deasembler
dodaje wymuszenie `<`/`>`, więc tekst składa się w te same bajty. Nieznane kody
i nieudokumentowane tryby indeksowe są oznaczane `???`. Program nie odróżnia kodu
od danych: o tym decyduje adres podany przez użytkownika.

Wektory w ROM wykonują `JMP [wektor_w_RAM]`, więc program podmienia obsługę przerwania,
wpisując adres pod np. `$0106` (IRQ), jak w `sw/timer.asm`. Domyślnie SWI wypisuje rejestry
i wraca do monitora, co służy jako punkt przerwania; NMI (Ctrl+B) zatrzymuje program.

### Przerwanie programu (Ctrl+B) i kontynuacja (C)

**Ctrl+B** (w terminalu lub w oknie; w oknie także klawisz Pause) wywołuje przerwanie NMI.
Działa zawsze, nawet gdy program się zawiesił albo nie czyta klawiatury. Monitor wypisuje
rejestry z miejsca przerwania i czeka na polecenia:

```text
STOP CC=D0 A=20 B=00 DP=00 X=1234 Y=2000 U=0000 PC=200A S=07FA
> U 200A
```

Ramka z rejestrami zostaje na stosie programu, a monitor pracuje dalej na stosie **poniżej**
niej, więc nie niszczy programowi stosu. Można oglądać i zmieniać pamięć (`D`, `U`, `E`, `M`),
a **`C`** wznawia program dokładnie w miejscu przerwania, ze wszystkimi rejestrami. Na czas
postoju monitor wycisza dźwięk i przywraca go przy `C`. Tak samo działa pułapka `SWI`
(wtedy `C` wznawia program za rozkazem `SWI`). `C` bez wcześniejszego przerwania daje `?`.

Ograniczenie: jeśli program przełączył okno 0 (strona z wektorami i stosem monitora)
albo wyłączył ROM, NMI trafi w jego własne wektory i monitor się nie odezwie.

### Przewijanie strzałkami

Po poleceniu `D` lub `U` strzałki **w dół** i **w górę** na pustej linii przewijają wydruk
o jedną linię (16 bajtów lub jeden rozkaz). Linia pojawia się w miejscu znaku zachęty,
a zachęta przesuwa się pod nią. Terminal nie potrafi przewinąć ekranu wstecz, więc przy
strzałce w górę kolejne linie są wypisywane pod spodem, „od tyłu”.

Cofanie w `U` jest trudniejsze, bo rozkazy 6809 mają od 1 do 5 bajtów. Monitor pamięta
16 ostatnio pokazanych rozkazów, więc wraca po nich dokładnie. Dalej zgaduje: deasembluje
od 16, 15, … bajtów wcześniej i wybiera pierwszy start, którego rozkazy (bez nieznanych
kodów) kończą się dokładnie na bieżącym. W kodzie trafia, w danych granice są umowne.


### API (tablica skoków)

| adres | nazwa | działanie |
|---|---|---|
| `$F000` | WARM | powrót do monitora |
| `$F003` | GETC | czekaj na znak → A |
| `$F006` | PUTC | wyślij znak z A |
| `$F009` | PUTS | wypisz napis z X (zakończony 0) |
| `$F00C` | PUTHEX | A szesnastkowo |
| `$F00F` | CRLF | nowa linia |
| `$F012` | CHKC | C=1 i A=znak, jeśli jakiś czeka |
| `$F015` | DREAD | sektor D (LBA) → pamięć od X; C=1 błąd |
| `$F018` | DWRITE | pamięć od X → sektor D; C=1 błąd |
| `$F01B` | GETLINE | linia do bufora X, maks. B znaków → B=długość |
| `$F01E` | PUTHEX4 | D szesnastkowo |

### Dysk startowy

Sektor 0: `"M9"`, adres ładowania (2 B), adres startu (2 B), liczba sektorów programu (2 B),
wszystko big-endian. Program zajmuje sektory od LBA 1. Polecenie `B` ładuje go
i wywołuje; `RTS` programu wraca do monitora. `B NAZWA` najpierw podłącza dysk o tej nazwie
z biblioteki do napędu 0 (zamiast tego, który tam był), np. `B PSM` uruchamia PS/M z dysku
`PSM`; gdy dysku nie ma albo jest w innym napędzie – `Nie ma takiego dysku albo jest w innym
napedzie`. Obraz tworzy `maszyna mkdisk --boot`.

## Biblioteka dysków

Na hoście biblioteka to katalog z plikami `NAZWA.img`. Domyślnie jest to `./dyski`;
zmienia go zmienna `MASZYNA_DYSKI` lub opcja `--lib KATALOG`. Katalog tworzy się sam.

```bash
maszyna disk create basic --boot sw/basic.asm --label "MASZYNA BASIC"
```
```bash
maszyna disk create dane --size 512 --label "Moje dane"
```
```bash
maszyna disk list
```
```bash
maszyna run --disk basic --mount 1=dane
```

`--disk` (napęd 0) i `--mount N=…` przyjmują nazwę z biblioteki albo ścieżkę do dowolnego
pliku obrazu. Z wnętrza Maszyny biblioteką zarządzają rozkazy `$10-$16`, w BASIC-u
polecenia `DISKS`, `DRIVES`, `MKDISK`, `RMDISK`, `MOUNT`, `UNMOUNT`, `LABEL`.

W rdzeniu (`no_std`) pamięć masową opisuje cecha `Storage`: sektory dla napędów 0-3
oraz opcjonalna metoda `library()`. Każde `BlockDevice` (np. `RamDisk`) jest automatycznie
jednonapędowym `Storage` bez biblioteki. Na mikrokontrolerze bibliotekę można zbudować
np. z plików na karcie SD.

## Assembler

Składnia w stylu Motoroli. Etykiety zaczynają się od pierwszej kolumny lub kończą `:`,
komentarze `;`. Liczby: `$FF`, `%1010`, `'A'`, a `*` oznacza bieżący adres.
Dyrektywy: `ORG EQU FCB FDB FCC RMB FILL SETDP INCLUDE END`.
Assembler sam wybiera najkrótszy tryb (bezpośredni, przesunięcie 5/8/16 bit),
o ile wartość jest znana w 1. przebiegu. Wymuszenie: `<` (krótki) lub `>` (długi).
Skoki krótkie (`Bxx`) i długie (`LBxx`) wybiera programista.

## Przenoszenie na mikrokontroler

Gotowe firmware dla Raspberry Pi Pico (RP2040) jest w katalogu [`pico/`](../pico/README.md):
terminal przez USB i UART, 128 KB RAM, biblioteka dysków we flashu.
Bibliotekę zapewnia `maszyna_core::FlashLibrary` – implementacja `Storage` na pamięci flash
NOR (bloki 4 KB, dwie kopie katalogu, pamięć podręczna jednego bloku); platforma dostarcza
tylko `impl Flash` (odczyt, skasowanie i zapis bloku), więc ta sama biblioteka posłuży Pico 2.

`maszyna-core` nie zależy od `std` ani alokatora. Kompilacja dla Cortex-M0+ (RP2040)
jest sprawdzana poleceniem `cargo build -p maszyna-core --target thumbv6m-none-eabi`.
Firmware musi dostarczyć:

```rust
static mut RAM: [u8; 128 * 1024] = [0; 128 * 1024];
static ROM: &[u8] = include_bytes!("monitor.bin"); // obraz ROM z budowania hosta

struct Uart(/* HAL UART lub USB CDC */);
impl maszyna_core::Terminal for Uart {
    fn poll(&mut self) -> Option<u8> { /* odczyt nieblokujący */ }
    fn put(&mut self, b: u8) { /* zapis */ }
}
// Dysk: maszyna_core::RamDisk na obrazie w RAM/flash albo własny BlockDevice / Storage na karcie SD (SPI).
// Sieć (opcjonalnie): impl maszyna_core::NetLink na UDP z Wi-Fi (Pico 2 W) i m.sys.net.attach(..).
// Pamięć ustawień: m.sys.nvram.load(..) przy starcie, zapis do flasha, gdy m.sys.nvram.take_dirty().

let mut m = maszyna_core::Machine::new(unsafe { &mut RAM }, ROM, Uart(..), disk, 2_000_000);
loop {
    m.run(20_000);            // ~10 ms przy 2 MHz
    // opcjonalnie: czekaj na timer sprzętowy, by trzymać tempo
}
```

**Pamięć RAM a wybór układu:**

| układ | SRAM | realny RAM Maszyny |
|---|---|---|
| RP2040 | 264 KB | 128 KB (8 stron); 256 KB wymaga zewnętrznego PSRAM |
| RP2350 | 520 KB | 256-384 KB |
| ESP32-S3 + PSRAM | 512 KB + 2-8 MB | 512 KB i więcej |

Na RP2040 wymóg „co najmniej 256 KB” spełnia się więc z PSRAM na SPI/QSPI. Trzeba wtedy
zaimplementować wariant `System` czytający strony przez pamięć podręczną, bo dzisiejszy
`System` zakłada RAM jako zwykły wycinek `&mut [u8]`. Bez PSRAM najprościej użyć RP2350.

## Ograniczenia prototypu / dalsze kroki

* Liczba cykli zgodna z tabelami MC6809 (nie są emulowane cykle magistrali „martwe”).
* Nieudokumentowane kody 6809 zatrzymują CPU zamiast naśladować krzem.
* Brak systemu plików: programy BASIC zajmują stałe sloty. Kolejny krok to prosty własny FS
  albo port FLEX lub OS-9 (Level II wymaga MMU, więc potrzebne byłoby dopasowanie).
* Brak firmware dla konkretnej płytki: rdzeń jest gotowy, potrzebny jest crate z HAL
  (rp235x-hal / embassy-rp) i sterownikiem UART/USB oraz karty SD.
