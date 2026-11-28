# Architektura Maszyny 6809

## Warstwy

```text
┌───────────────────────────── platforma (host / MCU) ─────────────────────────────┐
│  RAM: &mut [u8]   ROM: &[u8]   impl Terminal   impl BlockDevice   pętla run()     │
└──────────────────────────────────────┬────────────────────────────────────────────┘
                                       │
┌──────────────────────────── maszyna-core (no_std) ────────────────────────────────┐
│  Machine { cpu: Cpu, sys: System }                                                │
│     Cpu ── Bus::read/write ──> System: MMU + ROM + I/O                            │
│                                  ├─ TerminalPort<T>   ($FF10)                     │
│                                  ├─ DiskController<D> ($FF20, DMA przez MMU)      │
│                                  └─ Timer 50 Hz       ($FF30)                     │
└───────────────────────────────────────────────────────────────────────────────────┘
```

`Machine::run(cykle)` wykonuje rozkazy do wyczerpania przydziału albo do zatrzymania
(`StopReason::Exit` po zapisie do `$FF01`, `IllegalOpcode` przy nieznanym kodzie).
Platforma odpowiada za tempo: host zasypia między porcjami po 10 ms, by utrzymać zadane MHz.

## Mapa pamięci

Przestrzeń CPU (64 KB) to 4 okna po 16 KB. Każde okno pokazuje dowolną stronę
fizycznego RAM wskazaną w rejestrze MMU.

| adresy CPU | zawartość |
|---|---|
| `$0000-$3FFF` | okno 0 → strona `MMU[0]` (po resecie 0) |
| `$4000-$7FFF` | okno 1 → strona `MMU[1]` (po resecie 1) |
| `$8000-$BFFF` | okno 2 → strona `MMU[2]` (po resecie 2) |
| `$C000-$FFFF` | okno 3 → strona `MMU[3]` (po resecie 3) |
| `$F000-$FFFF` | ROM 4 KB, gdy `SYSCTL.b0=1`; zapisy trafiają do RAM pod spodem |
| `$FF00-$FF7F` | rejestry I/O (zawsze, przesłaniają ROM i RAM) |

Liczba stron = RAM / 16 KB: 256 KB = 16 stron, 512 KB = 32, 1 MB = 64.
Numer strony jest brany modulo liczba stron.

Po wyłączeniu ROM (`SYSCTL=0`) cały obszar `$F000-$FFFF` (poza I/O) jest RAM-em.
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
| `$FF20` | R/W | dysk: zapis = rozkaz, odczyt = status (b7 nośnik, b6 błąd, b0 dane w buforze) |
| `$FF21-$FF23` | R/W | dysk: LBA (24 bity, big-endian) |
| `$FF24` | R/W | dysk: port danych bufora (PIO) |
| `$FF25-$FF26` | R/W | dysk: adres DMA (adres CPU, tłumaczony przez MMU) |
| `$FF27-$FF29` | R | dysk: pojemność w sektorach |
| `$FF30` | R/W | zegar: zapis b0 = IRQ włączone; odczyt b7 = tyknięcie (odczyt kasuje) |
| `$FF31` | R | zegar: licznik tyknięć mod 256 |

Rozkazy dysku: `$00` zeruj wskaźnik bufora, `$01` czytaj do bufora, `$02` zapisz bufor,
`$03` czytaj przez DMA, `$04` zapisz przez DMA. Operacje są natychmiastowe.
Po sukcesie LBA rośnie o 1, a adres DMA o 512, więc kolejne sektory czyta się,
powtarzając sam rozkaz.

Przerwania: terminal i zegar zgłaszają **IRQ** (linia poziomowa). FIRQ i NMI są
dostępne w API rdzenia (`Cpu::set_firq`, `Cpu::nmi`) dla przyszłych urządzeń.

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

Wektory w ROM wykonują `JMP [wektor_w_RAM]`, więc program podmienia obsługę przerwania,
wpisując adres pod np. `$0106` (IRQ), jak w `sw/timer.asm`. Domyślnie SWI wypisuje rejestry
i wraca do monitora, co służy jako punkt przerwania.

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
i wywołuje; `RTS` programu wraca do monitora. Obraz tworzy `maszyna mkdisk --boot`.

## Assembler

Składnia w stylu Motoroli. Etykiety zaczynają się od pierwszej kolumny lub kończą `:`,
komentarze `;`. Liczby: `$FF`, `%1010`, `'A'`, a `*` oznacza bieżący adres.
Dyrektywy: `ORG EQU FCB FDB FCC RMB FILL SETDP INCLUDE END`.
Assembler sam wybiera najkrótszy tryb (bezpośredni, przesunięcie 5/8/16 bit),
o ile wartość jest znana w 1. przebiegu. Wymuszenie: `<` (krótki) lub `>` (długi).
Skoki krótkie (`Bxx`) i długie (`LBxx`) wybiera programista.

## Przenoszenie na mikrokontroler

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
// Dysk: maszyna_core::RamDisk na obrazie w RAM/flash albo własny BlockDevice na karcie SD (SPI).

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
* Jeden dysk. Kolejny krok to rejestr wyboru napędu i system plików,
  np. prosty własny FS albo port FLEX lub OS-9 (Level II wymaga MMU, więc potrzebne byłoby dopasowanie).
* Brak firmware dla konkretnej płytki: rdzeń jest gotowy, potrzebny jest crate z HAL
  (rp235x-hal / embassy-rp) i sterownikiem UART/USB oraz karty SD.
