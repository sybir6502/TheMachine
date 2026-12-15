//! Ekrany świata: tło (pokój ze ścianami w perspektywie albo plener), warstwa
//! kafelków, warstwa kolizji, drzwi, przejścia między poziomami i postacie.
//!
//! ## Geometria
//!
//! Pole gry ma [`SZER`]×[`WYS`] punktów (20×22 kafelki); dolne 24 linie ekranu
//! Maszyny zostają na pasek stanu. Punkt ma szerokość dwóch linii, więc odległości
//! „wizualne” liczymy tak: od lewej `2x`, od prawej `2(159-x)`, od góry `y`,
//! od dołu `175-y`.
//!
//! Pokój o grubości ścian `g` (w liniach) ma podłogę `x ∈ [g/2, 160-g/2)`,
//! `y ∈ [g, 176-g)`. Punkt poza podłogą należy do ściany, do której ma najbliżej
//! (przy remisie: północ, wschód, południe, zachód) – tak powstają trapezy ścian.
//! Pokój ośmiokątny ma ścięte narożniki: punkt, którego suma odległości od dwóch
//! sąsiednich krawędzi jest mniejsza niż `scięcie`, leży poza pokojem; podłoga traci
//! narożniki, w których suma odległości (od krawędzi ekranu) jest mniejsza niż
//! `scięcie + 3g/2`. Te same wzory (same porównania liczb całkowitych) zastosuje gra.

use serde::{Deserialize, Serialize};

use crate::projekt::{Grafika, Projekt};

pub const SZER: usize = 160;
pub const WYS: usize = 176;
pub const KOLUMNY: usize = SZER / 8;
pub const WIERSZE: usize = WYS / 8;

/// Znaki warstwy kafelków: `.` = pusto, kolejne znaki = pozycje w `kafelki_uzyte`.
pub const ZNAKI: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Strona {
    Polnoc,
    Wschod,
    Poludnie,
    Zachod,
}

impl Strona {
    pub const WSZYSTKIE: [Strona; 4] = [Strona::Polnoc, Strona::Wschod, Strona::Poludnie, Strona::Zachod];

    pub fn przeciwna(self) -> Strona {
        match self {
            Strona::Polnoc => Strona::Poludnie,
            Strona::Wschod => Strona::Zachod,
            Strona::Poludnie => Strona::Polnoc,
            Strona::Zachod => Strona::Wschod,
        }
    }

    /// Przesunięcie na siatce mapy (x w prawo, y w dół).
    pub fn krok(self) -> (i16, i16) {
        match self {
            Strona::Polnoc => (0, -1),
            Strona::Wschod => (1, 0),
            Strona::Poludnie => (0, 1),
            Strona::Zachod => (-1, 0),
        }
    }

    pub fn nazwa(self) -> &'static str {
        match self {
            Strona::Polnoc => "północ",
            Strona::Wschod => "wschód",
            Strona::Poludnie => "południe",
            Strona::Zachod => "zachód",
        }
    }

    /// Długość ściany (zakres współrzędnej wzdłuż niej).
    pub fn dlugosc(self) -> u8 {
        match self {
            Strona::Polnoc | Strona::Poludnie => SZER as u8,
            Strona::Wschod | Strona::Zachod => WYS as u8,
        }
    }
}

/// Kolor z opcjonalnym kafelkiem powtarzanym co 8 punktów (punkty przezroczyste
/// kafelka dostają kolor).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Wypelnienie {
    pub kolor: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kafelek: Option<String>,
}

impl Wypelnienie {
    pub fn kolor(kolor: u8) -> Wypelnienie {
        Wypelnienie { kolor, kafelek: None }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Ksztalt {
    Prostokat,
    Osmiokat,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase", tag = "rodzaj")]
pub enum Tlo {
    /// Wnętrze: ściany w perspektywie, wyjścia przez drzwi.
    Pokoj {
        ksztalt: Ksztalt,
        /// Grubość ścian w liniach (szerokość ścian bocznych to połowa w punktach).
        glebokosc: u8,
        /// Ścięcie narożników pokoju ośmiokątnego (w liniach).
        #[serde(default)]
        sciecie: u8,
        /// Ściany: północna, wschodnia, południowa, zachodnia.
        sciany: [Wypelnienie; 4],
        podloga: Wypelnienie,
        /// Kolor poza pokojem (narożniki ośmiokąta) i drzwi.
        #[serde(default)]
        kolor_drzwi: u8,
    },
    /// Na zewnątrz: sama podłoga (ulica, trawa), wyjście krawędzią ekranu.
    Plener { podloga: Wypelnienie },
}

impl Tlo {
    pub fn pokoj() -> Tlo {
        Tlo::Pokoj {
            ksztalt: Ksztalt::Prostokat,
            glebokosc: 24,
            sciecie: 48,
            sciany: [Wypelnienie::kolor(7), Wypelnienie::kolor(8), Wypelnienie::kolor(7), Wypelnienie::kolor(8)],
            podloga: Wypelnienie::kolor(6),
            kolor_drzwi: 0,
        }
    }

    pub fn plener() -> Tlo {
        Tlo::Plener { podloga: Wypelnienie::kolor(8) }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Drzwi {
    pub strona: Strona,
    /// Środek drzwi wzdłuż ściany (x dla północy i południa, y dla wschodu i zachodu).
    pub srodek: u8,
    /// Szerokość (w punktach albo liniach, zgodnie z kierunkiem ściany).
    pub szerokosc: u8,
    /// Nazwa przedmiotu-klucza, jeśli drzwi są zamknięte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub klucz: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RodzajPrzejscia {
    Schody,
    Wlaz,
    Drabina,
    Portal,
}

impl RodzajPrzejscia {
    pub const WSZYSTKIE: [RodzajPrzejscia; 4] =
        [RodzajPrzejscia::Schody, RodzajPrzejscia::Wlaz, RodzajPrzejscia::Drabina, RodzajPrzejscia::Portal];

    pub fn nazwa(self) -> &'static str {
        match self {
            RodzajPrzejscia::Schody => "schody",
            RodzajPrzejscia::Wlaz => "właz",
            RodzajPrzejscia::Drabina => "drabina",
            RodzajPrzejscia::Portal => "portal",
        }
    }
}

/// Położenie ekranu: mapa (jej numer w [`crate::projekt::Mapa`]), poziom i kratka siatki.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Miejsce {
    #[serde(default)]
    pub mapa: u16,
    pub poziom: i8,
    pub x: i8,
    pub y: i8,
}

impl Miejsce {
    pub fn obok(self, s: Strona) -> Miejsce {
        let (dx, dy) = s.krok();
        Miejsce { mapa: self.mapa, poziom: self.poziom, x: (self.x as i16 + dx) as i8, y: (self.y as i16 + dy) as i8 }
    }
}

impl std::fmt::Display for Miejsce {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "poziom {}, x {}, y {}", self.poziom, self.x, self.y)
    }
}

/// Punkt w konkretnym ekranie (np. cel przejścia, start bohatera).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Punkt {
    pub ekran: Miejsce,
    pub x: u8,
    pub y: u8,
}

/// Schody, właz, drabina albo portal: wejście w punkcie `x, y` przenosi do `cel`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Przejscie {
    pub rodzaj: RodzajPrzejscia,
    pub x: u8,
    pub y: u8,
    #[serde(default)]
    pub cel: Option<Punkt>,
}

/// Miejsce, w którym pojawia się postać; `x, y` to środek jej stóp.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Pojawienie {
    pub postac: String,
    pub x: u8,
    pub y: u8,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Ekran {
    pub miejsce: Miejsce,
    #[serde(default)]
    pub nazwa: String,
    /// Właściwości dla gry, np. „ciemny”, „bezpieczny”.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub etykiety: Vec<String>,
    pub tlo: Tlo,
    /// Kafelki użyte na ekranie; znak w `kafelki` wskazuje pozycję na tej liście.
    #[serde(default)]
    pub kafelki_uzyte: Vec<String>,
    /// [`WIERSZE`] napisów po [`KOLUMNY`] znaków.
    pub kafelki: Vec<String>,
    /// [`WIERSZE`] napisów po [`KOLUMNY`] znaków: `#` = nie da się przejść.
    pub kolizje: Vec<String>,
    #[serde(default)]
    pub drzwi: Vec<Drzwi>,
    #[serde(default)]
    pub przejscia: Vec<Przejscie>,
    #[serde(default)]
    pub postacie: Vec<Pojawienie>,
}

impl Ekran {
    pub fn nowy(miejsce: Miejsce, tlo: Tlo) -> Ekran {
        Ekran {
            miejsce,
            nazwa: String::new(),
            etykiety: Vec::new(),
            tlo,
            kafelki_uzyte: Vec::new(),
            kafelki: vec![".".repeat(KOLUMNY); WIERSZE],
            kolizje: vec![".".repeat(KOLUMNY); WIERSZE],
            drzwi: Vec::new(),
            przejscia: Vec::new(),
            postacie: Vec::new(),
        }
    }

    pub fn jest_pokojem(&self) -> bool {
        matches!(self.tlo, Tlo::Pokoj { .. })
    }

    pub fn kafelek(&self, kol: usize, wiersz: usize) -> Option<&str> {
        let znak = self.kafelki[wiersz].as_bytes()[kol];
        let i = ZNAKI.iter().position(|&z| z == znak)?;
        self.kafelki_uzyte.get(i).map(String::as_str)
    }

    /// Kładzie kafelek (albo usuwa, gdy `None`). Zwraca `false`, gdy na ekranie
    /// użyto już wszystkich 62 różnych kafelków.
    pub fn ustaw_kafelek(&mut self, kol: usize, wiersz: usize, nazwa: Option<&str>) -> bool {
        let znak = match nazwa {
            None => b'.',
            Some(n) => {
                let i = match self.kafelki_uzyte.iter().position(|k| k == n) {
                    Some(i) => i,
                    None if self.kafelki_uzyte.len() < ZNAKI.len() => {
                        self.kafelki_uzyte.push(n.to_string());
                        self.kafelki_uzyte.len() - 1
                    }
                    None => return false,
                };
                ZNAKI[i]
            }
        };
        zmien_znak(&mut self.kafelki[wiersz], kol, znak);
        self.porzadkuj_kafelki();
        true
    }

    /// Usuwa z `kafelki_uzyte` pozycje, których nie ma już na ekranie.
    fn porzadkuj_kafelki(&mut self) {
        let stare = std::mem::take(&mut self.kafelki_uzyte);
        let mut nowe_znaki = vec![b'.'; stare.len()];
        for (i, nazwa) in stare.into_iter().enumerate() {
            if self.kafelki.iter().any(|w| w.as_bytes().contains(&ZNAKI[i])) {
                nowe_znaki[i] = ZNAKI[self.kafelki_uzyte.len()];
                self.kafelki_uzyte.push(nazwa);
            }
        }
        for wiersz in &mut self.kafelki {
            *wiersz = wiersz
                .bytes()
                .map(|z| match ZNAKI.iter().position(|&c| c == z) {
                    Some(i) => nowe_znaki[i] as char,
                    None => '.',
                })
                .collect();
        }
    }

    pub fn kolizja(&self, kol: usize, wiersz: usize) -> bool {
        self.kolizje[wiersz].as_bytes()[kol] == b'#'
    }

    pub fn ustaw_kolizje(&mut self, kol: usize, wiersz: usize, jest: bool) {
        zmien_znak(&mut self.kolizje[wiersz], kol, if jest { b'#' } else { b'.' });
    }

    pub fn sprawdz(&self) -> Result<(), String> {
        let blad = |opis: String| Err(format!("ekran ({}): {opis}", self.miejsce));
        for (nazwa, warstwa) in [("kafelki", &self.kafelki), ("kolizje", &self.kolizje)] {
            if warstwa.len() != WIERSZE || warstwa.iter().any(|w| w.len() != KOLUMNY) {
                return blad(format!("warstwa {nazwa} musi mieć {WIERSZE} wierszy po {KOLUMNY} znaków"));
            }
        }
        if self.kafelki_uzyte.len() > ZNAKI.len() {
            return blad("za dużo różnych kafelków".into());
        }
        if let Some(w) = self.kafelki.iter().find(|w| {
            w.bytes().any(|z| z != b'.' && ZNAKI.iter().position(|&c| c == z).is_none_or(|i| i >= self.kafelki_uzyte.len()))
        }) {
            return blad(format!("nieznany znak w wierszu kafelków „{w}”"));
        }
        if let Some(w) = self.kolizje.iter().find(|w| w.bytes().any(|z| z != b'.' && z != b'#')) {
            return blad(format!("w kolizjach dozwolone są tylko . i # („{w}”)"));
        }
        Ok(())
    }

    /// Obraz pola gry: [`SZER`]×[`WYS`] numerów kolorów, wiersz po wierszu.
    pub fn obraz(&self, projekt: &Projekt) -> Vec<u8> {
        let mut obraz = vec![0u8; SZER * WYS];
        let grafika = |n: &Option<String>| n.as_deref().and_then(|n| projekt.grafika(n));
        match &self.tlo {
            Tlo::Plener { podloga } => {
                let k = grafika(&podloga.kafelek);
                for y in 0..WYS {
                    for x in 0..SZER {
                        obraz[y * SZER + x] = barwa(podloga, k, x, y);
                    }
                }
            }
            Tlo::Pokoj { ksztalt, glebokosc, sciecie, sciany, podloga, kolor_drzwi } => {
                let kafelki_scian = sciany.each_ref().map(|s| grafika(&s.kafelek));
                let kafelek_podlogi = grafika(&podloga.kafelek);
                let sciecie = (*ksztalt == Ksztalt::Osmiokat).then_some(*sciecie);
                for y in 0..WYS {
                    for x in 0..SZER {
                        obraz[y * SZER + x] = match obszar(x, y, *glebokosc, sciecie) {
                            Obszar::Poza => *kolor_drzwi,
                            Obszar::Podloga => barwa(podloga, kafelek_podlogi, x, y),
                            Obszar::Sciana(s) => {
                                let wzdluz = match s {
                                    Strona::Polnoc | Strona::Poludnie => x,
                                    Strona::Wschod | Strona::Zachod => y,
                                };
                                let w_drzwiach = self.drzwi.iter().any(|d| {
                                    d.strona == s && (wzdluz as i32 - d.srodek as i32).abs() * 2 < d.szerokosc as i32
                                });
                                if w_drzwiach {
                                    *kolor_drzwi
                                } else {
                                    let i = s as usize;
                                    barwa(&sciany[i], kafelki_scian[i], x, y)
                                }
                            }
                        };
                    }
                }
            }
        }
        for wiersz in 0..WIERSZE {
            for kol in 0..KOLUMNY {
                if let Some(g) = self.kafelek(kol, wiersz).and_then(|n| projekt.grafika(n)) {
                    nanies(&mut obraz, g, kol * 8, wiersz * 8);
                }
            }
        }
        obraz
    }
}

fn zmien_znak(napis: &mut String, i: usize, znak: u8) {
    let mut bajty = std::mem::take(napis).into_bytes();
    bajty[i] = znak;
    *napis = String::from_utf8(bajty).expect("warstwy zawierają tylko znaki ASCII");
}

fn barwa(w: &Wypelnienie, kafelek: Option<&Grafika>, x: usize, y: usize) -> u8 {
    match kafelek {
        Some(g) if g.szer() > 0 && g.wys() > 0 => {
            let k = g.punkt(x % g.szer(), y % g.wys());
            if g.przezroczysty == Some(k) {
                w.kolor
            } else {
                k
            }
        }
        _ => w.kolor,
    }
}

/// Nanosi grafikę na pole gry, pomijając kolor przezroczysty i to, co wystaje.
pub fn nanies(obraz: &mut [u8], g: &Grafika, x0: usize, y0: usize) {
    for (y, wiersz) in g.wiersze.iter().enumerate() {
        for (x, &k) in wiersz.iter().enumerate() {
            let (px, py) = (x0 + x, y0 + y);
            if px < SZER && py < WYS && g.przezroczysty != Some(k) {
                obraz[py * SZER + px] = k;
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Obszar {
    Podloga,
    Sciana(Strona),
    Poza,
}

/// Do której części pokoju należy punkt (wzory opisane na początku modułu).
pub fn obszar(x: usize, y: usize, glebokosc: u8, sciecie: Option<u8>) -> Obszar {
    let g = glebokosc as i32;
    let (x, y) = (x as i32, y as i32);
    let od = [y, 2 * (SZER as i32 - 1 - x), WYS as i32 - 1 - y, 2 * x]; // N, E, S, W
    let narozniki = [od[0] + od[3], od[0] + od[1], od[2] + od[1], od[2] + od[3]];
    if let Some(c) = sciecie {
        if narozniki.iter().any(|&n| n < c as i32) {
            return Obszar::Poza;
        }
    }
    let w_podlodze = x >= g / 2 && x < SZER as i32 - g / 2 && y >= g && y < WYS as i32 - g;
    let sciete = sciecie.is_some_and(|c| narozniki.iter().any(|&n| n < c as i32 + 3 * g / 2));
    if w_podlodze && !sciete {
        return Obszar::Podloga;
    }
    let mut najblizej = 0;
    for i in 1..4 {
        if od[i] < od[najblizej] {
            najblizej = i;
        }
    }
    Obszar::Sciana(Strona::WSZYSTKIE[najblizej])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projekt::Rodzaj;

    #[test]
    fn sciany_prostokatnego_pokoju_to_trapezy() {
        let g = 24;
        assert_eq!(obszar(80, 88, g, None), Obszar::Podloga);
        assert_eq!(obszar(80, 0, g, None), Obszar::Sciana(Strona::Polnoc));
        assert_eq!(obszar(80, 175, g, None), Obszar::Sciana(Strona::Poludnie));
        assert_eq!(obszar(0, 88, g, None), Obszar::Sciana(Strona::Zachod));
        assert_eq!(obszar(159, 88, g, None), Obszar::Sciana(Strona::Wschod));
        // przekątna narożnika: punkt (5, 12) ma 10 od lewej i 12 od góry
        assert_eq!(obszar(5, 12, g, None), Obszar::Sciana(Strona::Zachod));
        assert_eq!(obszar(7, 12, g, None), Obszar::Sciana(Strona::Polnoc));
        // granica podłogi
        assert_eq!(obszar(12, 24, g, None), Obszar::Podloga);
        assert_eq!(obszar(11, 24, g, None), Obszar::Sciana(Strona::Zachod));
    }

    #[test]
    fn osmiokat_ma_sciete_narozniki() {
        assert_eq!(obszar(0, 0, 24, Some(48)), Obszar::Poza);
        assert_eq!(obszar(80, 0, 24, Some(48)), Obszar::Sciana(Strona::Polnoc));
        // róg podłogi prostokąta jest w ośmiokącie ścianą
        assert_eq!(obszar(12, 24, 24, None), Obszar::Podloga);
        assert_ne!(obszar(12, 24, 24, Some(48)), Obszar::Podloga);
    }

    #[test]
    fn drzwi_i_kafelki_na_obrazie() {
        let mut p = Projekt::default();
        let mut k = Grafika::nowa("skrzynia".into(), Rodzaj::Kafelek, 8, 8);
        k.wyczysc(14);
        p.grafiki.push(k);
        let mut e = Ekran::nowy(Miejsce { mapa: 0, poziom: 0, x: 0, y: 0 }, Tlo::pokoj());
        e.drzwi.push(Drzwi { strona: Strona::Polnoc, srodek: 80, szerokosc: 24, klucz: None });
        assert!(e.ustaw_kafelek(10, 11, Some("skrzynia")));
        let obraz = e.obraz(&p);
        assert_eq!(obraz[2 * SZER + 80], 0, "drzwi");
        assert_eq!(obraz[2 * SZER + 40], 7, "ściana północna");
        assert_eq!(obraz[90 * SZER + 84], 14, "kafelek");
        assert_eq!(obraz[90 * SZER + 60], 6, "podłoga");
    }

    #[test]
    fn warstwa_kafelkow_sama_sie_porzadkuje() {
        let mut e = Ekran::nowy(Miejsce { mapa: 0, poziom: 0, x: 0, y: 0 }, Tlo::plener());
        e.ustaw_kafelek(0, 0, Some("a"));
        e.ustaw_kafelek(1, 0, Some("b"));
        e.ustaw_kafelek(0, 0, None);
        assert_eq!(e.kafelki_uzyte, ["b"]);
        assert_eq!(&e.kafelki[0][..3], ".0.");
        assert_eq!(e.kafelek(1, 0), Some("b"));
        e.sprawdz().unwrap();
    }
}
