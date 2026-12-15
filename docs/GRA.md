# Gra przygodowo-akcyjna dla Maszyny – koncepcja

Dokument roboczy. Zapisujemy w nim decyzje i otwarte pytania; kod powstaje dopiero
po ustaleniu koncepcji, nawigacji i scenariusza.

Plan prac: koncepcja → nawigacja → scenariusz, broń, punkty, punkty zapisu → kod →
(opcjonalnie) gra przez sieć.

## Ustalone

### Grafika i widok
- Tryb **160×200, 16 kolorów**.
- **Widok z góry**; ściany pomieszczeń rysowane perspektywicznie (trapezy zbiegające się
  ku środkowi), dzięki czemu pokój wygląda jak pudełko oglądane z góry.
- Gra toczy się **zarówno w pomieszczeniach, jak i na zewnątrz** (ulice, podwórka itd.).
- **Nawigacja ekran po ekranie**: przejście do sąsiedniego ekranu bez przewijania obrazu,
  tło ekranu rysowane raz przy wejściu, co klatkę tylko postacie i pociski.
- Inspiracją jest wyłącznie sposób przedstawienia (konwencja gatunku). Świat, postacie,
  przeciwnicy i grafika są nasze.

### Bohater: miejski czarodziej
- **Czary** rzucane na odległość.
- **Walka wręcz**: pięści i **kij**.
- **Rzucanie znalezionymi przedmiotami**: puszki, kamienie, butelki.

### Cel gry
Dotrzeć na **Czarodziejską Polanę** i rzucić tam czar, który oddali **mrocznego demona**
o potężnych mocach, zanim zawładnie on miastem i jego mieszkańcami.

### Przeciwnicy i przeszkody
1. **Mieszkańcy**: przeszkadzają celowo albo niechcący.
2. **Wysłannicy demona**.
3. **Mieszkańcy pod urokiem demona**.

## Propozycje do omówienia

### Rodzaje ekranów
- *Na zewnątrz*: ulice, podwórka, skwery, park. Zamiast ścian pomieszczenia brzegiem
  ekranu są fasady domów, płoty i mury, rysowane tą samą perspektywą. Przejście na sąsiedni
  ekran następuje przez krawędź ekranu.
- *Wewnątrz*: klatki schodowe, piwnice, sklepy, mieszkania, kanały. Przejścia prowadzą
  przez drzwi w ścianach.
- *Przejścia między poziomami*: schody, włazy do kanałów, drabiny na dach. Dają kolejne
  piętra świata bez zmiany widoku.

### Walka
| sposób | zasięg | siła | ograniczenie |
|---|---|---|---|
| pięści | styk | mała | brak |
| kij | krótki | średnia | może się złamać i trzeba znaleźć nowy? |
| rzut przedmiotem | daleki | zależna od przedmiotu | jednorazowy; butelka rozbija się na szkło, które rani również bohatera |
| czar | daleki | duża | zużywa manę, która powoli się odnawia |

### Mieszkańcy pod urokiem
Zaczarowanych mieszkańców nie należy zabijać, tylko **odczarować** czarem. Odczarowany
mieszkaniec daje punkty, a czasem pomoc (przedmiot, wskazówkę, otwarte drzwi). Uderzenie
go odbiera punkty. Gracz musi więc wybierać między szybką walką a oszczędzaniem many.

### Mieszkańcy przeszkadzający niechcący
Przechodnie zastawiający drogę, rowerzysta, dozorca zamiatający podwórko, pies. Nie są
wrogami, ale mogą zepchnąć bohatera, przewrócić go albo zabrać mu z ziemi przedmiot.

## Otwarte pytania
- Czy czar na Polanie wymaga zebrania składników lub części zaklęcia rozrzuconych po
  mieście (to wyznacza scenariusz i nawigację)?
- Ile czarów ma bohater: jeden rodzaj, czy kilka (np. pocisk, odczarowanie, tarcza)
  zdobywanych w trakcie gry?
- Jak wygląda miasto: jedno fikcyjne czy wzorowane na prawdziwym, jaka epoka?
- Upływ czasu: czy demon przejmuje miasto stopniowo (więcej zaczarowanych mieszkańców
  z każdą minutą)?
- Życia i energia bohatera, ekran stanu (pasek na dole czy z boku).

## Edytor świata `swiat`

Narzędzie na PC w Ruście (`crates/swiat`, interfejs egui). Gra na Maszynie pisana jest
w asemblerze 6809 i tylko czyta dane przygotowane edytorem.

```bash
cargo run --release -p swiat -- sw/gra/swiat.swiat
```

Projekt to jeden plik `.swiat` (JSON; wiersze grafik jako cyfry szesnastkowe, po jednej
na punkt), czytelny i wygodny do porównywania w gicie. Eksport do zwartej postaci
binarnej dla gry dojdzie, gdy ustalimy format ekranów.

### Pole gry i geometria pokoju
Pole gry ma 160×176 punktów (20×22 kafelki), dolne 24 linie to pasek stanu. Ściany
pokoju liczone są wzorami z liczb całkowitych opisanymi w `crates/swiat/src/ekran.rs`
(punkt należy do ściany, do której ma najbliżej, licząc szerokość punktu jako dwie
linie); gra użyje tych samych wzorów. Położenie postaci to środek jej stóp.

### Mapy
Projekt ma kilka map (np. Miasto, Kanały, Ratusz, Polana); każda to osobna siatka ekranów
z poziomami. Ekran wskazuje mapę numerem (`miejsce.mapa`), więc zmiana nazwy mapy niczego
nie psuje. Przejścia (schody, właz, drabina, portal) prowadzą do dowolnego ekranu na
dowolnej mapie: w trybie „Przejścia” wybierasz przejście, „Wskaż cel na mapie”, przełączasz
mapę na liście i klikasz ekran. Pliki sprzed wersji 3 trafiają na mapę „Miasto”.

### Etykiety
Grafiki (kafelki i duszki), postacie, ekrany i mapy mogą mieć etykiety – właściwości
czytane przez grę, np. kafelek „woda”, „śliskie”, „twarde”, postać „boi się czarów”,
ekran „ciemny”. Etykiety są zapisywane małymi literami; edytor podpowiada etykiety już
użyte w projekcie, a listy grafik, postaci i paleta kafelków na mapie dają się po nich
filtrować. Znaczenie poszczególnych etykiet ustalimy razem z kodem gry.

### Moduły (kolejność prac)
1. **Grafika** – gotowe: kafelki 8×8 i duszki (szerokość parzysta, do 64×64) w 16 kolorach
   trybu 160×200, z punktami podwojonymi w poziomie jak na ekranie Maszyny. Ołówek,
   wypełnianie, pipeta (lewy i prawy przycisk myszy mają osobne kolory), odbicia,
   przesuwanie z zawijaniem, kolor przezroczysty, podgląd w skali 1:1 i kafelka 3×3,
   cofanie (Ctrl+Z / Ctrl+Y), zapis (Ctrl+S), pytanie o zapis przy zamykaniu.
2. **Mapa** – gotowe: siatka ekranów na poziomach (▲▼ zmienia poziom) z miniaturami;
   ekran to *pokój* (ściany w perspektywie: prostokąt albo ośmiokąt, grubość, kolor lub
   kafelek każdej ściany i podłogi) albo *plener* (sama podłoga, wyjście krawędzią).
   Na wierzchu warstwa kafelków 20×22 i warstwa kolizji. Drzwi klikane na ścianie
   (z przyciskiem „dodaj pasujące drzwi u sąsiada”), przejścia (schody, właz, drabina,
   portal) z celem wskazywanym na mapie i przejściem powrotnym, miejsca postaci, start
   bohatera. Lista problemów świata (drzwi donikąd, otwarte krawędzie bez sąsiada,
   przejścia bez celu, brakujące grafiki i postacie).
3. **Obiekty** – przedmioty i elementy bez własnej logiki: meble, przeszkody, broń do
   podniesienia, klucze, punkty zapisu, składniki czaru; rozmieszczanie na ekranach.
4. **Postacie** – gotowe: grupa (bohater, mieszkaniec, wysłannik demona, zaczarowany
   mieszkaniec), zachowanie z listy zaprogramowanej w grze, szybkość (1/16 punktu na
   klatkę), energia, siła, punkty, „po odczarowaniu staje się…”; animacje dla 7 stanów
   × 4 kierunków z duszków, tempo, odbicie lewo↔prawo, podgląd odtwarzany w 50 kl./s.
5. **Eksport i próba** – zapis danych na dysk gry i uruchomienie Maszyny na wybranym
   ekranie; sprawdzanie świata (czy da się dojść na Polanę, przejścia bez drugiej strony,
   rozmiar danych).
