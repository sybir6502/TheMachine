//! Model danych projektu gry i jego zapis w pliku `.swiat`.
//!
//! Plik projektu to JSON czytelny dla człowieka i wygodny do porównywania w gicie:
//! każdy wiersz grafiki zapisany jest jako napis z cyfr szesnastkowych (jedna cyfra
//! = jeden punkt w kolorze 0-15), np. `"00ee0000"`.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::ekran::{Ekran, Miejsce, Punkt, Strona, Tlo};
use crate::postac::{Grupa, Postac};

/// Bieżąca wersja formatu pliku projektu (2: ekrany, postacie, start bohatera;
/// 3: osobne mapy, etykiety).
pub const WERSJA: u32 = 3;

/// Mapa: osobna siatka ekranów z poziomami (miasto, kanały, ratusz…). Ekrany
/// wskazują mapę jej numerem, więc zmiana nazwy niczego nie psuje.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Mapa {
    pub id: u16,
    pub nazwa: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub etykiety: Vec<String>,
}

/// Rozmiar kafelka (w punktach trybu 160×200).
pub const KAFELEK: usize = 8;

/// Największy duszek (szerokość i wysokość w punktach).
pub const DUSZEK_MAX: usize = 64;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Projekt {
    pub nazwa: String,
    pub wersja: u32,
    #[serde(default)]
    pub grafiki: Vec<Grafika>,
    #[serde(default)]
    pub mapy: Vec<Mapa>,
    #[serde(default)]
    pub ekrany: Vec<Ekran>,
    #[serde(default)]
    pub postacie: Vec<Postac>,
    /// Gdzie bohater zaczyna grę.
    #[serde(default)]
    pub start: Option<Punkt>,
}

impl Default for Projekt {
    fn default() -> Self {
        Projekt {
            nazwa: "Nowa gra".into(),
            wersja: WERSJA,
            grafiki: Vec::new(),
            mapy: vec![Mapa { id: 0, nazwa: "Miasto".into(), etykiety: Vec::new() }],
            ekrany: Vec::new(),
            postacie: Vec::new(),
            start: None,
        }
    }
}

impl Projekt {
    pub fn wczytaj(sciezka: &std::path::Path) -> Result<Projekt, String> {
        let tekst = std::fs::read_to_string(sciezka)
            .map_err(|e| format!("nie mogę odczytać {}: {e}", sciezka.display()))?;
        Projekt::z_tekstu(&tekst)
    }

    pub fn z_tekstu(tekst: &str) -> Result<Projekt, String> {
        let p: Projekt = serde_json::from_str(tekst).map_err(|e| format!("błędny plik projektu: {e}"))?;
        if p.wersja > WERSJA {
            return Err(format!("plik ma wersję {}, a edytor zna najwyżej {WERSJA}", p.wersja));
        }
        for g in &p.grafiki {
            g.sprawdz()?;
        }
        for e in &p.ekrany {
            e.sprawdz()?;
        }
        let mut p = p;
        p.wersja = WERSJA;
        // starsze pliki nie mają map: wszystko trafia na mapę 0; brakujące mapy dopisujemy
        if p.mapy.is_empty() {
            p.mapy.push(Mapa { id: 0, nazwa: "Miasto".into(), etykiety: Vec::new() });
        }
        let mut brakujace: Vec<u16> = p.ekrany.iter().map(|e| e.miejsce.mapa).filter(|&id| p.mapa(id).is_none()).collect();
        brakujace.dedup();
        for id in brakujace {
            if p.mapa(id).is_none() {
                p.mapy.push(Mapa { id, nazwa: format!("Mapa {id}"), etykiety: Vec::new() });
            }
        }
        Ok(p)
    }

    pub fn mapa(&self, id: u16) -> Option<&Mapa> {
        self.mapy.iter().find(|m| m.id == id)
    }

    pub fn nazwa_mapy(&self, id: u16) -> &str {
        self.mapa(id).map_or("?", |m| m.nazwa.as_str())
    }

    /// Opis miejsca dla człowieka: „Miasto: poziom 0, x 1, y 2”.
    pub fn opis(&self, m: Miejsce) -> String {
        format!("{}: {m}", self.nazwa_mapy(m.mapa))
    }

    /// Dodaje mapę i zwraca jej numer.
    pub fn nowa_mapa(&mut self, baza: &str) -> u16 {
        let id = self.mapy.iter().map(|m| m.id + 1).max().unwrap_or(0);
        let nazwa = wolna(baza, |n| self.mapy.iter().any(|m| m.nazwa == n));
        self.mapy.push(Mapa { id, nazwa, etykiety: Vec::new() });
        id
    }

    /// Usuwa mapę z jej ekranami (i odwołaniami do nich).
    pub fn usun_mape(&mut self, id: u16) {
        let ekrany: Vec<Miejsce> = self.ekrany.iter().map(|e| e.miejsce).filter(|m| m.mapa == id).collect();
        for m in ekrany {
            self.usun_ekran(m);
        }
        self.mapy.retain(|m| m.id != id);
    }

    /// Wszystkie etykiety użyte w projekcie, alfabetycznie (podpowiedzi w edytorze).
    pub fn wszystkie_etykiety(&self) -> Vec<String> {
        let mut e: Vec<String> = self
            .grafiki
            .iter()
            .flat_map(|g| &g.etykiety)
            .chain(self.postacie.iter().flat_map(|p| &p.etykiety))
            .chain(self.ekrany.iter().flat_map(|e| &e.etykiety))
            .chain(self.mapy.iter().flat_map(|m| &m.etykiety))
            .cloned()
            .collect();
        e.sort();
        e.dedup();
        e
    }

    pub fn do_tekstu(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("projekt zawsze da się zapisać");
        s.push('\n');
        s
    }

    pub fn zapisz(&self, sciezka: &std::path::Path) -> Result<(), String> {
        // najpierw do pliku tymczasowego, żeby awaria w trakcie nie zniszczyła projektu
        let tmp = sciezka.with_extension("swiat.tmp");
        let katalog = sciezka.parent().filter(|k| !k.as_os_str().is_empty());
        katalog
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::write(&tmp, self.do_tekstu()))
            .and_then(|_| std::fs::rename(&tmp, sciezka))
            .map_err(|e| format!("nie mogę zapisać {}: {e}", sciezka.display()))
    }

    /// Nazwa, której jeszcze nie ma wśród grafik: `baza`, `baza 2`, `baza 3`…
    pub fn wolna_nazwa(&self, baza: &str) -> String {
        wolna(baza, |n| self.grafiki.iter().any(|g| g.nazwa == n))
    }

    /// Jak [`Projekt::wolna_nazwa`], dla postaci.
    pub fn wolna_nazwa_postaci(&self, baza: &str) -> String {
        wolna(baza, |n| self.postacie.iter().any(|p| p.nazwa == n))
    }

    pub fn grafika(&self, nazwa: &str) -> Option<&Grafika> {
        self.grafiki.iter().find(|g| g.nazwa == nazwa)
    }

    pub fn postac(&self, nazwa: &str) -> Option<&Postac> {
        self.postacie.iter().find(|p| p.nazwa == nazwa)
    }

    pub fn ekran(&self, m: Miejsce) -> Option<&Ekran> {
        self.ekrany.iter().find(|e| e.miejsce == m)
    }

    pub fn ekran_mut(&mut self, m: Miejsce) -> Option<&mut Ekran> {
        self.ekrany.iter_mut().find(|e| e.miejsce == m)
    }

    /// Gdzie użyto grafiki (opisy miejsc); pusta lista = można ją usunąć.
    pub fn uzycia_grafiki(&self, nazwa: &str) -> Vec<String> {
        let mut u = Vec::new();
        for e in &self.ekrany {
            let w_tle = match &e.tlo {
                Tlo::Plener { podloga } => podloga.kafelek.as_deref() == Some(nazwa),
                Tlo::Pokoj { sciany, podloga, .. } => {
                    std::iter::once(podloga).chain(sciany).any(|w| w.kafelek.as_deref() == Some(nazwa))
                }
            };
            if w_tle || e.kafelki_uzyte.iter().any(|k| k == nazwa) {
                u.push(format!("ekran {}", self.opis(e.miejsce)));
            }
        }
        for p in &self.postacie {
            if p.animacje.iter().any(|a| a.klatki.iter().any(|k| k == nazwa)) {
                u.push(format!("postać {}", p.nazwa));
            }
        }
        u
    }

    /// Zmienia nazwę grafiki razem ze wszystkimi odwołaniami do niej.
    pub fn zmien_nazwe_grafiki(&mut self, stara: &str, nowa: &str) {
        let popraw = |n: &mut String| {
            if n == stara {
                *n = nowa.to_string();
            }
        };
        for g in &mut self.grafiki {
            popraw(&mut g.nazwa);
        }
        for e in &mut self.ekrany {
            match &mut e.tlo {
                Tlo::Plener { podloga } => podloga.kafelek.iter_mut().for_each(popraw),
                Tlo::Pokoj { sciany, podloga, .. } => {
                    for w in std::iter::once(podloga).chain(sciany.iter_mut()) {
                        w.kafelek.iter_mut().for_each(popraw);
                    }
                }
            }
            e.kafelki_uzyte.iter_mut().for_each(popraw);
        }
        for p in &mut self.postacie {
            for a in &mut p.animacje {
                a.klatki.iter_mut().for_each(popraw);
            }
        }
    }

    /// Zmienia nazwę postaci razem z miejscami jej pojawiania się.
    pub fn zmien_nazwe_postaci(&mut self, stara: &str, nowa: &str) {
        for p in &mut self.postacie {
            if p.nazwa == stara {
                p.nazwa = nowa.to_string();
            }
            if p.po_odczarowaniu.as_deref() == Some(stara) {
                p.po_odczarowaniu = Some(nowa.to_string());
            }
        }
        for e in &mut self.ekrany {
            for poj in &mut e.postacie {
                if poj.postac == stara {
                    poj.postac = nowa.to_string();
                }
            }
        }
    }

    /// Usuwa postać i wszystkie miejsca jej pojawiania się.
    pub fn usun_postac(&mut self, nazwa: &str) {
        self.postacie.retain(|p| p.nazwa != nazwa);
        for p in &mut self.postacie {
            if p.po_odczarowaniu.as_deref() == Some(nazwa) {
                p.po_odczarowaniu = None;
            }
        }
        for e in &mut self.ekrany {
            e.postacie.retain(|poj| poj.postac != nazwa);
        }
    }

    /// Usuwa ekran i odwołania do niego (cele przejść, start bohatera).
    pub fn usun_ekran(&mut self, m: Miejsce) {
        self.ekrany.retain(|e| e.miejsce != m);
        for e in &mut self.ekrany {
            for p in &mut e.przejscia {
                if p.cel.is_some_and(|c| c.ekran == m) {
                    p.cel = None;
                }
            }
        }
        if self.start.is_some_and(|s| s.ekran == m) {
            self.start = None;
        }
    }

    /// Problemy w świecie: rzeczy, które gra źle obsłuży albo gracz nie przejdzie.
    pub fn problemy(&self) -> Vec<(Option<Miejsce>, String)> {
        let mut wynik = Vec::new();
        match self.start {
            None => wynik.push((None, "nie ustawiono startu bohatera".to_string())),
            Some(s) if self.ekran(s.ekran).is_none() => {
                wynik.push((None, "start bohatera wskazuje nieistniejący ekran".to_string()))
            }
            _ => {}
        }
        if !self.postacie.iter().any(|p| p.grupa == Grupa::Bohater) {
            wynik.push((None, "nie ma postaci z grupy „bohater”".to_string()));
        }
        for e in &self.ekrany {
            let m = Some(e.miejsce);
            let mut problem = |opis: String| wynik.push((m, opis));
            for d in &e.drzwi {
                let tam = e.miejsce.obok(d.strona);
                match self.ekran(tam) {
                    None => problem(format!("drzwi ({}) prowadzą donikąd", d.strona.nazwa())),
                    Some(s) if s.jest_pokojem() => {
                        let para = s.drzwi.iter().any(|o| o.strona == d.strona.przeciwna() && o.srodek == d.srodek);
                        if !para {
                            problem(format!(
                                "drzwi ({}, {}) nie mają pary po drugiej stronie",
                                d.strona.nazwa(),
                                d.srodek
                            ));
                        }
                    }
                    Some(_) => {}
                }
            }
            if !e.jest_pokojem() {
                for s in Strona::WSZYSTKIE {
                    if self.ekran(e.miejsce.obok(s)).is_none() && krawedz_otwarta(e, s) {
                        problem(format!("krawędź ({}) jest otwarta, a obok nie ma ekranu", s.nazwa()));
                    }
                }
            }
            for p in &e.przejscia {
                match p.cel {
                    None => problem(format!("{} bez celu", p.rodzaj.nazwa())),
                    Some(c) if self.ekran(c.ekran).is_none() => {
                        problem(format!("{} prowadzi do nieistniejącego ekranu", p.rodzaj.nazwa()))
                    }
                    _ => {}
                }
            }
            for poj in &e.postacie {
                if self.postac(&poj.postac).is_none() {
                    problem(format!("nieznana postać „{}”", poj.postac));
                }
            }
            for k in &e.kafelki_uzyte {
                if self.grafika(k).is_none() {
                    problem(format!("brak kafelka „{k}”"));
                }
            }
        }
        for p in &self.postacie {
            for a in &p.animacje {
                for k in &a.klatki {
                    if self.grafika(k).is_none() {
                        wynik.push((None, format!("postać {}: brak duszka „{k}”", p.nazwa)));
                    }
                }
            }
            if let Some(o) = &p.po_odczarowaniu {
                if self.postac(o).is_none() {
                    wynik.push((None, format!("postać {}: po odczarowaniu nieznana postać „{o}”", p.nazwa)));
                }
            }
        }
        wynik
    }
}

/// Czy przez krawędź ekranu plenerowego da się wyjść (choć jedna komórka bez kolizji).
fn krawedz_otwarta(e: &Ekran, s: Strona) -> bool {
    use crate::ekran::{KOLUMNY, WIERSZE};
    match s {
        Strona::Polnoc => (0..KOLUMNY).any(|k| !e.kolizja(k, 0)),
        Strona::Poludnie => (0..KOLUMNY).any(|k| !e.kolizja(k, WIERSZE - 1)),
        Strona::Zachod => (0..WIERSZE).any(|w| !e.kolizja(0, w)),
        Strona::Wschod => (0..WIERSZE).any(|w| !e.kolizja(KOLUMNY - 1, w)),
    }
}

fn wolna(baza: &str, zajeta: impl Fn(&str) -> bool) -> String {
    if !zajeta(baza) {
        return baza.to_string();
    }
    (2..).map(|i| format!("{baza} {i}")).find(|n| !zajeta(n)).unwrap()
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Rodzaj {
    /// 8×8 punktów, element tła (ściany, fasady, podłogi).
    Kafelek,
    /// Dowolny rozmiar (szerokość parzysta), rysowany na tle: postacie, przedmioty, pociski.
    Duszek,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Grafika {
    pub nazwa: String,
    pub rodzaj: Rodzaj,
    /// Kolor, który przy rysowaniu na tle jest przezroczysty.
    #[serde(default)]
    pub przezroczysty: Option<u8>,
    /// Właściwości dla gry, np. „woda”, „śliskie”, „twarde”.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub etykiety: Vec<String>,
    #[serde(serialize_with = "zapisz_wiersze", deserialize_with = "wczytaj_wiersze")]
    pub wiersze: Vec<Vec<u8>>,
}

impl Grafika {
    pub fn nowa(nazwa: String, rodzaj: Rodzaj, szer: usize, wys: usize) -> Grafika {
        let przezroczysty = if rodzaj == Rodzaj::Duszek { Some(0) } else { None };
        Grafika { nazwa, rodzaj, przezroczysty, etykiety: Vec::new(), wiersze: vec![vec![0; szer]; wys] }
    }

    pub fn szer(&self) -> usize {
        self.wiersze.first().map_or(0, |w| w.len())
    }

    pub fn wys(&self) -> usize {
        self.wiersze.len()
    }

    pub fn punkt(&self, x: usize, y: usize) -> u8 {
        self.wiersze[y][x]
    }

    pub fn ustaw(&mut self, x: usize, y: usize, kolor: u8) {
        if y < self.wys() && x < self.szer() {
            self.wiersze[y][x] = kolor & 15;
        }
    }

    /// Wypełnia obszar jednego koloru (sąsiedztwo czterech kierunków).
    pub fn wypelnij(&mut self, x: usize, y: usize, kolor: u8) {
        let stary = self.punkt(x, y);
        let kolor = kolor & 15;
        if stary == kolor {
            return;
        }
        let mut stos = vec![(x, y)];
        while let Some((x, y)) = stos.pop() {
            if self.wiersze[y][x] != stary {
                continue;
            }
            self.wiersze[y][x] = kolor;
            if x > 0 {
                stos.push((x - 1, y));
            }
            if y > 0 {
                stos.push((x, y - 1));
            }
            if x + 1 < self.szer() {
                stos.push((x + 1, y));
            }
            if y + 1 < self.wys() {
                stos.push((x, y + 1));
            }
        }
    }

    pub fn odbij_poziomo(&mut self) {
        self.wiersze.iter_mut().for_each(|w| w.reverse());
    }

    pub fn odbij_pionowo(&mut self) {
        self.wiersze.reverse();
    }

    /// Przesuwa obraz z zawijaniem (to, co wyjdzie z jednej strony, wraca z drugiej).
    pub fn przesun(&mut self, dx: isize, dy: isize) {
        let (s, w) = (self.szer() as isize, self.wys() as isize);
        if s == 0 || w == 0 {
            return;
        }
        for wiersz in &mut self.wiersze {
            wiersz.rotate_right(dx.rem_euclid(s) as usize);
        }
        self.wiersze.rotate_right(dy.rem_euclid(w) as usize);
    }

    /// Zmienia rozmiar, zachowując lewy górny róg; nowe punkty dostają kolor `tlo`.
    pub fn zmien_rozmiar(&mut self, szer: usize, wys: usize, tlo: u8) {
        for wiersz in &mut self.wiersze {
            wiersz.resize(szer, tlo);
        }
        self.wiersze.resize(wys, vec![tlo; szer]);
    }

    pub fn wyczysc(&mut self, kolor: u8) {
        self.wiersze.iter_mut().for_each(|w| w.fill(kolor & 15));
    }

    fn sprawdz(&self) -> Result<(), String> {
        let (s, w) = (self.szer(), self.wys());
        let blad = |opis: &str| Err(format!("grafika „{}”: {opis}", self.nazwa));
        if self.wiersze.iter().any(|r| r.len() != s) {
            return blad("wiersze mają różną długość");
        }
        match self.rodzaj {
            Rodzaj::Kafelek if (s, w) != (KAFELEK, KAFELEK) => blad("kafelek musi mieć 8×8 punktów"),
            Rodzaj::Duszek if s == 0 || w == 0 || s > DUSZEK_MAX || w > DUSZEK_MAX => {
                blad("duszek musi mieć od 1 do 64 punktów w każdym kierunku")
            }
            // dwa punkty na bajt w pamięci obrazu Maszyny
            Rodzaj::Duszek if s % 2 != 0 => blad("szerokość duszka musi być parzysta"),
            _ if self.przezroczysty.is_some_and(|k| k > 15) => blad("kolor przezroczysty spoza 0-15"),
            _ => Ok(()),
        }
    }
}

fn zapisz_wiersze<S: Serializer>(wiersze: &[Vec<u8>], s: S) -> Result<S::Ok, S::Error> {
    let teksty: Vec<String> = wiersze
        .iter()
        .map(|w| w.iter().map(|&k| char::from_digit(k as u32 & 15, 16).unwrap()).collect())
        .collect();
    teksty.serialize(s)
}

fn wczytaj_wiersze<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Vec<u8>>, D::Error> {
    let teksty = Vec::<String>::deserialize(d)?;
    teksty
        .iter()
        .map(|t| {
            t.chars()
                .map(|c| c.to_digit(16).map(|k| k as u8))
                .collect::<Option<Vec<u8>>>()
                .ok_or_else(|| serde::de::Error::custom(format!("wiersz grafiki „{t}” ma znak spoza 0-9a-f")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn przyklad() -> Projekt {
        let mut g = Grafika::nowa("cegła".into(), Rodzaj::Kafelek, 8, 8);
        g.ustaw(0, 0, 4);
        g.ustaw(7, 7, 15);
        let mut d = Grafika::nowa("czarodziej".into(), Rodzaj::Duszek, 12, 20);
        d.ustaw(5, 3, 14);
        Projekt { grafiki: vec![g, d], ..Projekt::default() }
    }

    #[test]
    fn zapis_i_odczyt_daja_to_samo() {
        let p = przyklad();
        let tekst = p.do_tekstu();
        assert!(tekst.contains("\"40000000\""), "wiersz zapisany szesnastkowo:\n{tekst}");
        assert!(tekst.contains("\"0000000f\""));
        assert_eq!(Projekt::z_tekstu(&tekst).unwrap(), p);
    }

    #[test]
    fn odrzuca_bledne_grafiki() {
        let mut p = przyklad();
        p.grafiki[1].zmien_rozmiar(11, 20, 0);
        assert!(Projekt::z_tekstu(&p.do_tekstu()).unwrap_err().contains("parzysta"));
        let mut p = przyklad();
        p.grafiki[0].zmien_rozmiar(8, 7, 0);
        assert!(Projekt::z_tekstu(&p.do_tekstu()).unwrap_err().contains("8×8"));
        let tekst = przyklad().do_tekstu().replace("40000000", "4000000g");
        assert!(Projekt::z_tekstu(&tekst).is_err());
    }

    #[test]
    fn wypelnianie_zatrzymuje_sie_na_innym_kolorze() {
        let mut g = Grafika::nowa("t".into(), Rodzaj::Kafelek, 8, 8);
        for y in 0..8 {
            g.ustaw(3, y, 1); // pionowa kreska dzieli kafelek
        }
        g.wypelnij(0, 0, 2);
        assert_eq!(g.punkt(2, 5), 2);
        assert_eq!(g.punkt(3, 5), 1);
        assert_eq!(g.punkt(4, 5), 0);
    }

    #[test]
    fn przesuwanie_zawija_i_odbicia() {
        let mut g = Grafika::nowa("t".into(), Rodzaj::Duszek, 4, 2);
        g.ustaw(3, 1, 9);
        g.przesun(1, 1);
        assert_eq!(g.punkt(0, 0), 9);
        g.przesun(-1, -1);
        assert_eq!(g.punkt(3, 1), 9);
        g.odbij_poziomo();
        assert_eq!(g.punkt(0, 1), 9);
        g.odbij_pionowo();
        assert_eq!(g.punkt(0, 0), 9);
    }

    #[test]
    fn zmiana_nazwy_grafiki_poprawia_odwolania() {
        use crate::ekran::{Ekran, Miejsce, Tlo};
        let mut p = przyklad();
        let mut e = Ekran::nowy(Miejsce { mapa: 0, poziom: 0, x: 0, y: 0 }, Tlo::pokoj());
        e.ustaw_kafelek(3, 3, Some("cegła"));
        p.ekrany.push(e);
        assert_eq!(p.uzycia_grafiki("cegła").len(), 1);
        p.zmien_nazwe_grafiki("cegła", "mur");
        assert_eq!(p.ekrany[0].kafelek(3, 3), Some("mur"));
        assert!(p.uzycia_grafiki("cegła").is_empty());
        assert_eq!(Projekt::z_tekstu(&p.do_tekstu()).unwrap(), p);
    }

    #[test]
    fn problemy_swiata() {
        use crate::ekran::{Drzwi, Ekran, Miejsce, Strona, Tlo};
        let mut p = Projekt::default();
        let a = Miejsce { mapa: 0, poziom: 0, x: 0, y: 0 };
        let mut e = Ekran::nowy(a, Tlo::pokoj());
        e.drzwi.push(Drzwi { strona: Strona::Wschod, srodek: 88, szerokosc: 24, klucz: None });
        p.ekrany.push(e);
        let opisy: Vec<String> = p.problemy().into_iter().map(|(_, o)| o).collect();
        assert!(opisy.iter().any(|o| o.contains("donikąd")), "{opisy:?}");
        assert!(opisy.iter().any(|o| o.contains("startu")));
        let mut b = Ekran::nowy(a.obok(Strona::Wschod), Tlo::pokoj());
        b.drzwi.push(Drzwi { strona: Strona::Zachod, srodek: 88, szerokosc: 24, klucz: None });
        p.ekrany.push(b);
        assert!(!p.problemy().iter().any(|(_, o)| o.contains("drzwi")));
    }

    #[test]
    fn stary_plik_trafia_na_mape_miasto() {
        let mut p = Projekt::default();
        p.mapy.clear();
        p.ekrany.push(crate::ekran::Ekran::nowy(
            crate::ekran::Miejsce { mapa: 0, poziom: 0, x: 1, y: 0 },
            crate::ekran::Tlo::plener(),
        ));
        let tekst = p.do_tekstu().replace("\"mapa\": 0,", "");
        let q = Projekt::z_tekstu(&tekst).unwrap();
        assert_eq!(q.mapy.len(), 1);
        assert_eq!(q.opis(q.ekrany[0].miejsce), "Miasto: poziom 0, x 1, y 0");
    }

    #[test]
    fn nowa_i_usunieta_mapa() {
        let mut p = Projekt::default();
        let id = p.nowa_mapa("Kanały");
        assert_eq!(id, 1);
        p.ekrany.push(crate::ekran::Ekran::nowy(
            crate::ekran::Miejsce { mapa: id, poziom: -1, x: 0, y: 0 },
            crate::ekran::Tlo::pokoj(),
        ));
        p.grafiki.push(Grafika::nowa("woda".into(), Rodzaj::Kafelek, 8, 8));
        p.grafiki[0].etykiety.push("mokre".into());
        assert_eq!(p.wszystkie_etykiety(), ["mokre"]);
        p.usun_mape(id);
        assert!(p.ekrany.is_empty());
        assert_eq!(p.mapy.len(), 1);
    }

    #[test]
    fn wolne_nazwy() {
        let p = przyklad();
        assert_eq!(p.wolna_nazwa("cegła"), "cegła 2");
        assert_eq!(p.wolna_nazwa("dach"), "dach");
    }
}
