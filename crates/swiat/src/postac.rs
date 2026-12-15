//! Postacie: wygląd (animacje z duszków) i parametry. Samo zachowanie jest
//! zaprogramowane w grze; edytor wybiera tylko jego rodzaj i liczby.

use serde::{Deserialize, Serialize};

macro_rules! wyliczenie {
    ($nazwa:ident { $($wariant:ident => $napis:literal),+ $(,)? }) => {
        #[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[serde(rename_all = "lowercase")]
        pub enum $nazwa { $($wariant),+ }

        impl $nazwa {
            pub const WSZYSTKIE: &'static [$nazwa] = &[$($nazwa::$wariant),+];

            pub fn nazwa(self) -> &'static str {
                match self { $($nazwa::$wariant => $napis),+ }
            }
        }
    };
}

wyliczenie!(Grupa {
    Bohater => "bohater",
    Mieszkaniec => "mieszkaniec",
    Wyslannik => "wysłannik demona",
    Zaczarowany => "zaczarowany mieszkaniec",
});

wyliczenie!(Zachowanie {
    Gracz => "sterowany przez gracza",
    Stoi => "stoi w miejscu",
    Spaceruje => "spaceruje losowo",
    Patroluje => "chodzi tam i z powrotem",
    Zawadza => "wchodzi w drogę",
    Kradnie => "zabiera przedmioty",
    Goni => "goni bohatera",
    Ucieka => "ucieka przed bohaterem",
    Strzela => "rzuca z daleka",
});

wyliczenie!(Stan {
    Stoi => "stoi",
    Idzie => "idzie",
    Bije => "bije",
    Rzuca => "rzuca",
    Czaruje => "czaruje",
    Trafiony => "trafiony",
    Pada => "pada",
});

wyliczenie!(Kierunek {
    Dol => "w dół",
    Gora => "w górę",
    Lewo => "w lewo",
    Prawo => "w prawo",
});

impl Kierunek {
    pub fn przeciwny_poziomo(self) -> Option<Kierunek> {
        match self {
            Kierunek::Lewo => Some(Kierunek::Prawo),
            Kierunek::Prawo => Some(Kierunek::Lewo),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Animacja {
    pub stan: Stan,
    pub kierunek: Kierunek,
    /// Nazwy duszków, po kolei.
    #[serde(default)]
    pub klatki: Vec<String>,
    /// Ile klatek obrazu (1/50 s) trwa jedna klatka animacji.
    pub tempo: u8,
    /// Zamiast własnych klatek użyj odbitych klatek przeciwnego kierunku (lewo ↔ prawo).
    #[serde(default)]
    pub odbicie: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Postac {
    pub nazwa: String,
    pub grupa: Grupa,
    pub zachowanie: Zachowanie,
    /// Szybkość w 1/16 punktu na klatkę.
    pub szybkosc: u8,
    pub energia: u8,
    /// Siła ciosu (ile energii odbiera).
    pub sila: u8,
    /// Punkty za pokonanie (u zaczarowanych: za odczarowanie).
    pub punkty: u16,
    /// Dla zaczarowanych: kim staje się postać po odczarowaniu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub po_odczarowaniu: Option<String>,
    #[serde(default)]
    pub opis: String,
    /// Właściwości dla gry, np. „boi się czarów”, „lata”.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub etykiety: Vec<String>,
    #[serde(default)]
    pub animacje: Vec<Animacja>,
}

impl Postac {
    pub fn nowa(nazwa: String, grupa: Grupa) -> Postac {
        let zachowanie = match grupa {
            Grupa::Bohater => Zachowanie::Gracz,
            Grupa::Mieszkaniec => Zachowanie::Spaceruje,
            Grupa::Wyslannik | Grupa::Zaczarowany => Zachowanie::Goni,
        };
        Postac {
            nazwa,
            grupa,
            zachowanie,
            szybkosc: 16,
            energia: 10,
            sila: 1,
            punkty: 100,
            po_odczarowaniu: None,
            opis: String::new(),
            etykiety: Vec::new(),
            animacje: Vec::new(),
        }
    }

    pub fn animacja(&self, stan: Stan, kierunek: Kierunek) -> Option<&Animacja> {
        self.animacje.iter().find(|a| a.stan == stan && a.kierunek == kierunek)
    }

    /// Klatki do pokazania: (nazwa duszka, czy odbić w poziomie).
    pub fn klatki(&self, stan: Stan, kierunek: Kierunek) -> Vec<(&str, bool)> {
        let Some(a) = self.animacja(stan, kierunek) else { return Vec::new() };
        if a.odbicie {
            if let Some(b) = a.kierunek.przeciwny_poziomo().and_then(|k| self.animacja(stan, k)) {
                if !b.odbicie {
                    return b.klatki.iter().map(|k| (k.as_str(), true)).collect();
                }
            }
            return Vec::new();
        }
        a.klatki.iter().map(|k| (k.as_str(), false)).collect()
    }

    /// Pierwsza klatka, którą można pokazać na mapie jako znak postaci.
    pub fn ikona(&self) -> Option<(&str, bool)> {
        let mut kolejnosc = vec![(Stan::Stoi, Kierunek::Dol), (Stan::Idzie, Kierunek::Dol)];
        kolejnosc.extend(self.animacje.iter().map(|a| (a.stan, a.kierunek)));
        kolejnosc.into_iter().find_map(|(s, k)| self.klatki(s, k).into_iter().next())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odbicie_bierze_klatki_z_przeciwnego_kierunku() {
        let mut p = Postac::nowa("kot".into(), Grupa::Mieszkaniec);
        p.animacje.push(Animacja {
            stan: Stan::Idzie,
            kierunek: Kierunek::Lewo,
            klatki: vec!["kot1".into(), "kot2".into()],
            tempo: 8,
            odbicie: false,
        });
        p.animacje.push(Animacja { stan: Stan::Idzie, kierunek: Kierunek::Prawo, klatki: vec![], tempo: 8, odbicie: true });
        assert_eq!(p.klatki(Stan::Idzie, Kierunek::Prawo), [("kot1", true), ("kot2", true)]);
        assert_eq!(p.ikona(), Some(("kot1", false)));
    }
}
