//! Zakładka „Mapa”: siatka ekranów na poziomach i edycja wybranego ekranu.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use eframe::egui::{
    self, Color32, ColorImage, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2,
};

use crate::app::Zmiany;
use crate::ekran::{
    obszar, Drzwi, Ekran, Ksztalt, Miejsce, Obszar, Pojawienie, Przejscie, Punkt, RodzajPrzejscia, Strona, Tlo,
    Wypelnienie, KOLUMNY, SZER, WIERSZE, WYS,
};
use crate::etykiety;
use crate::paleta;
use crate::projekt::{Projekt, Rodzaj};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tryb {
    Kafelki,
    Kolizje,
    Drzwi,
    Przejscia,
    Postacie,
    Start,
}

const KOMORKA: Vec2 = Vec2::new(64.0, 35.0);

pub struct Edytor {
    /// Numer mapy pokazywanej na siatce.
    mapa: u16,
    poziom: i8,
    nowa_etykieta: String,
    nowa_etykieta_mapy: String,
    filtr_kafelkow: Option<String>,
    wybrany: Option<Miejsce>,
    tryb: Tryb,
    kafelek: Option<String>,
    postac: Option<String>,
    rodzaj_przejscia: RodzajPrzejscia,
    szerokosc_drzwi: u8,
    /// Wysokość jednej linii ekranu w pikselach okna.
    powiekszenie: f32,
    siatka: bool,
    kreska: bool,
    wybrane_przejscie: Option<usize>,
    /// Czekamy na kliknięcie ekranu na mapie, który będzie celem przejścia.
    wskazywanie_celu: bool,
    obraz: Option<TextureHandle>,
    miniatury: HashMap<Miejsce, (u64, TextureHandle)>,
    /// Zmiany w sąsiednim ekranie zlecone z panelu właściwości (wykonywane po
    /// zapisaniu bieżącego ekranu).
    para_drzwi: Option<(Miejsce, Drzwi)>,
    przejscie_powrotne: Option<(Miejsce, Przejscie)>,
}

impl Default for Edytor {
    fn default() -> Self {
        Edytor {
            mapa: 0,
            poziom: 0,
            nowa_etykieta: String::new(),
            nowa_etykieta_mapy: String::new(),
            filtr_kafelkow: None,
            wybrany: None,
            tryb: Tryb::Kafelki,
            kafelek: None,
            postac: None,
            rodzaj_przejscia: RodzajPrzejscia::Schody,
            szerokosc_drzwi: 24,
            powiekszenie: 3.0,
            siatka: true,
            kreska: false,
            wybrane_przejscie: None,
            wskazywanie_celu: false,
            obraz: None,
            miniatury: HashMap::new(),
            para_drzwi: None,
            przejscie_powrotne: None,
        }
    }
}

fn skrot<T: serde::Serialize>(t: &T) -> u64 {
    let mut h = DefaultHasher::new();
    serde_json::to_vec(t).unwrap_or_default().hash(&mut h);
    h.finish()
}

fn do_tekstury(obraz: &[u8]) -> ColorImage {
    let piksele = obraz.iter().map(|&k| paleta::kolor(k)).collect();
    ColorImage::new([SZER, WYS], piksele)
}

impl Edytor {
    pub fn ui(&mut self, ui: &mut egui::Ui, z: &mut Zmiany) {
        egui::Panel::left("mapa_swiata").default_size(330.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.mapa(ui, z));
        });
        egui::Panel::right("wlasciwosci_ekranu").default_size(320.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.wlasciwosci(ui, z));
        });
        egui::CentralPanel::default().show(ui, |ui| {
            let Some(m) = self.wybrany.filter(|&m| z.projekt().ekran(m).is_some()) else {
                ui.centered_and_justified(|ui| {
                    ui.heading("Wybierz ekran na mapie po lewej albo kliknij pustą kratkę, żeby go utworzyć.");
                });
                return;
            };
            ui.horizontal(|ui| {
                for (t, napis) in [
                    (Tryb::Kafelki, "Kafelki"),
                    (Tryb::Kolizje, "Kolizje"),
                    (Tryb::Drzwi, "Drzwi"),
                    (Tryb::Przejscia, "Przejścia"),
                    (Tryb::Postacie, "Postacie"),
                    (Tryb::Start, "Start bohatera"),
                ] {
                    ui.selectable_value(&mut self.tryb, t, napis);
                }
                ui.separator();
                ui.add(egui::Slider::new(&mut self.powiekszenie, 1.0..=6.0).text("powiększenie"));
                ui.checkbox(&mut self.siatka, "siatka");
            });
            ui.label(match self.tryb {
                Tryb::Kafelki => "Lewy przycisk kładzie wybrany kafelek, prawy go usuwa.",
                Tryb::Kolizje => "Lewy przycisk zaznacza miejsca, przez które nie da się przejść, prawy je zwalnia.",
                Tryb::Drzwi => "Kliknij ścianę pokoju, żeby dodać drzwi; prawy przycisk usuwa drzwi.",
                Tryb::Przejscia => "Kliknij, żeby dodać przejście albo wybrać istniejące; prawy przycisk usuwa.",
                Tryb::Postacie => "Kliknij, żeby postawić wybraną postać (punkt = jej stopy); prawy przycisk usuwa.",
                Tryb::Start => "Kliknij miejsce, w którym bohater zaczyna grę.",
            });
            egui::ScrollArea::both().show(ui, |ui| self.plotno(ui, z, m));
        });
    }

    // ---------------------------------------------------------------- mapa

    fn mapa(&mut self, ui: &mut egui::Ui, z: &mut Zmiany) {
        self.wybor_mapy(ui, z);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("poziom:");
            if ui.button("▼").on_hover_text("niżej (piwnice, kanały)").clicked() {
                self.poziom = self.poziom.saturating_sub(1);
            }
            ui.strong(format!("{:+}", self.poziom));
            if ui.button("▲").on_hover_text("wyżej (piętra, dachy)").clicked() {
                self.poziom = self.poziom.saturating_add(1);
            }
            let ile = z.projekt().ekrany.iter().filter(|e| e.miejsce.mapa == self.mapa && e.miejsce.poziom == self.poziom).count();
            ui.label(format!("{ile} ekranów"));
        });
        if self.wskazywanie_celu {
            ui.colored_label(Color32::YELLOW, "Kliknij ekran, do którego prowadzi przejście.");
            if ui.button("Anuluj wskazywanie").clicked() {
                self.wskazywanie_celu = false;
            }
        }

        let projekt = z.projekt();
        let na_poziomie: Vec<&Ekran> =
            projekt.ekrany.iter().filter(|e| e.miejsce.mapa == self.mapa && e.miejsce.poziom == self.poziom).collect();
        let (mut x0, mut x1, mut y0, mut y1) = (-2i16, 2i16, -2i16, 2i16);
        for e in &na_poziomie {
            x0 = x0.min(e.miejsce.x as i16 - 1);
            x1 = x1.max(e.miejsce.x as i16 + 1);
            y0 = y0.min(e.miejsce.y as i16 - 1);
            y1 = y1.max(e.miejsce.y as i16 + 1);
        }
        let kolumny = (x1 - x0 + 1) as f32;
        let wiersze = (y1 - y0 + 1) as f32;
        let (odp, malarz) = ui.allocate_painter(Vec2::new(kolumny, wiersze) * KOMORKA, Sense::click());
        let r = odp.rect;
        malarz.rect_filled(r, 0.0, Color32::from_gray(25));

        let grafiki = skrot(&projekt.grafiki);
        let komorka = |x: i16, y: i16| {
            Rect::from_min_size(r.min + Vec2::new((x - x0) as f32, (y - y0) as f32) * KOMORKA, KOMORKA).shrink(2.0)
        };
        for y in y0..=y1 {
            for x in x0..=x1 {
                malarz.rect_stroke(komorka(x, y), 0.0, Stroke::new(1.0, Color32::from_gray(50)), StrokeKind::Inside);
            }
        }
        for e in &na_poziomie {
            let h = skrot(e) ^ grafiki;
            let tex = match self.miniatury.get(&e.miejsce) {
                Some((s, t)) if *s == h => t.clone(),
                _ => {
                    let t = ui.ctx().load_texture(
                        format!("mini {:?}", e.miejsce),
                        do_tekstury(&e.obraz(projekt)),
                        TextureOptions::NEAREST,
                    );
                    self.miniatury.insert(e.miejsce, (h, t.clone()));
                    t
                }
            };
            let k = komorka(e.miejsce.x as i16, e.miejsce.y as i16);
            malarz.image(tex.id(), k, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            // drzwi i otwarte krawędzie jako żółte łączniki z sąsiadem
            for s in Strona::WSZYSTKIE {
                let polaczone = projekt.ekran(e.miejsce.obok(s)).is_some()
                    && (e.drzwi.iter().any(|d| d.strona == s) || !e.jest_pokojem());
                if polaczone {
                    let c = k.center();
                    let (dx, dy) = s.krok();
                    let p = c + Vec2::new(dx as f32 * k.width() / 2.0, dy as f32 * k.height() / 2.0);
                    malarz.circle_filled(p, 3.0, Color32::YELLOW);
                }
            }
            if !e.przejscia.is_empty() {
                malarz.text(k.right_top() + Vec2::new(-3.0, 1.0), egui::Align2::RIGHT_TOP, "⇅", egui::FontId::proportional(12.0), Color32::LIGHT_BLUE);
            }
            if projekt.start.is_some_and(|s| s.ekran == e.miejsce) {
                malarz.text(k.left_top() + Vec2::new(3.0, 1.0), egui::Align2::LEFT_TOP, "S", egui::FontId::proportional(12.0), Color32::GREEN);
            }
        }
        if let Some(w) = self.wybrany.filter(|w| w.mapa == self.mapa && w.poziom == self.poziom) {
            malarz.rect_stroke(komorka(w.x as i16, w.y as i16).expand(2.0), 0.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
        }

        let pod = odp.hover_pos().map(|p| {
            let v = (p - r.min) / KOMORKA;
            Miejsce { mapa: self.mapa, poziom: self.poziom, x: (v.x.floor() as i16 + x0) as i8, y: (v.y.floor() as i16 + y0) as i8 }
        });
        if let Some(m) = pod {
            let opis = match projekt.ekran(m) {
                Some(e) if !e.nazwa.is_empty() => format!("{} ({m})", e.nazwa),
                Some(_) => format!("{m}"),
                None => format!("{m}: pusto, kliknij, żeby utworzyć"),
            };
            odp.clone().on_hover_text_at_pointer(opis);
        }
        if odp.clicked() {
            if let Some(m) = pod {
                if self.wskazywanie_celu {
                    if projekt.ekran(m).is_some() {
                        self.ustaw_cel(z, m);
                    }
                } else {
                    self.wybrany = Some(m);
                    self.wybrane_przejscie = None;
                }
            }
        }

        ui.separator();
        ui.heading("Problemy");
        let problemy = z.projekt().problemy();
        if problemy.is_empty() {
            ui.colored_label(Color32::LIGHT_GREEN, "brak");
        }
        for (m, opis) in problemy {
            let napis = match m {
                Some(m) => format!("({}) {opis}", z.projekt().opis(m)),
                None => opis,
            };
            if ui.link(napis).clicked() {
                if let Some(m) = m {
                    self.mapa = m.mapa;
                    self.poziom = m.poziom;
                    self.wybrany = Some(m);
                }
            }
        }
    }

    /// Lista map: wybór, dodawanie, nazwa, etykiety, usuwanie.
    fn wybor_mapy(&mut self, ui: &mut egui::Ui, z: &mut Zmiany) {
        if z.projekt().mapa(self.mapa).is_none() {
            self.mapa = z.projekt().mapy.first().map_or(0, |m| m.id);
        }
        ui.horizontal(|ui| {
            ui.heading("Mapa");
            let mapy: Vec<(u16, String)> = z.projekt().mapy.iter().map(|m| (m.id, m.nazwa.clone())).collect();
            let przed = self.mapa;
            egui::ComboBox::from_id_salt("wybor_mapy")
                .selected_text(z.projekt().nazwa_mapy(self.mapa).to_string())
                .show_ui(ui, |ui| {
                    for (id, nazwa) in mapy {
                        ui.selectable_value(&mut self.mapa, id, nazwa);
                    }
                });
            if ui.button("+ mapa").clicked() {
                self.mapa = z.zmien().nowa_mapa("Nowa mapa");
            }
            if self.mapa != przed {
                self.poziom = 0;
            }
        });
        let Some(mapa) = z.projekt().mapa(self.mapa).cloned() else { return };
        let mut nowa = mapa.clone();
        ui.horizontal(|ui| {
            ui.label("nazwa:");
            ui.text_edit_singleline(&mut nowa.nazwa);
        });
        let znane = z.projekt().wszystkie_etykiety();
        etykiety::edytor(ui, "mapa", &mut nowa.etykiety, &mut self.nowa_etykieta_mapy, &znane);
        let zajeta = z.projekt().mapy.iter().any(|m| m.id != mapa.id && m.nazwa == nowa.nazwa);
        if zajeta {
            ui.colored_label(Color32::LIGHT_RED, "taka nazwa mapy już jest");
        } else if nowa != mapa && !nowa.nazwa.trim().is_empty() {
            if let Some(m) = z.zmien().mapy.iter_mut().find(|m| m.id == mapa.id) {
                *m = nowa;
            }
        }
        let ekranow = z.projekt().ekrany.iter().filter(|e| e.miejsce.mapa == mapa.id).count();
        let mozna = z.projekt().mapy.len() > 1;
        let usun = ui
            .add_enabled(mozna, egui::Button::new("Usuń mapę"))
            .on_hover_text(format!("usuwa mapę razem z jej ekranami ({ekranow}); Ctrl+Z cofa"))
            .on_disabled_hover_text("projekt musi mieć choć jedną mapę");
        if usun.clicked() {
            z.zmien().usun_mape(mapa.id);
            if self.wybrany.is_some_and(|w| w.mapa == mapa.id) {
                self.wybrany = None;
            }
        }
    }

    fn ustaw_cel(&mut self, z: &mut Zmiany, cel: Miejsce) {
        self.wskazywanie_celu = false;
        let (Some(m), Some(i)) = (self.wybrany, self.wybrane_przejscie) else { return };
        if let Some(p) = z.zmien().ekran_mut(m).and_then(|e| e.przejscia.get_mut(i)) {
            p.cel = Some(Punkt { ekran: cel, x: p.x, y: p.y });
        }
        self.mapa = m.mapa;
        self.poziom = m.poziom;
    }

    // ---------------------------------------------------------- właściwości

    fn wlasciwosci(&mut self, ui: &mut egui::Ui, z: &mut Zmiany) {
        let Some(m) = self.wybrany else {
            ui.label("Nie wybrano ekranu.");
            return;
        };
        ui.heading(format!("Ekran ({})", z.projekt().opis(m)));
        let Some(stary) = z.projekt().ekran(m).cloned() else {
            ui.label("Tu nie ma jeszcze ekranu.");
            ui.horizontal(|ui| {
                if ui.button("Utwórz pokój").clicked() {
                    z.zmien().ekrany.push(Ekran::nowy(m, Tlo::pokoj()));
                }
                if ui.button("Utwórz plener").clicked() {
                    z.zmien().ekrany.push(Ekran::nowy(m, Tlo::plener()));
                }
            });
            return;
        };
        let mut e = stary.clone();
        let kafelki: Vec<String> =
            z.projekt().grafiki.iter().filter(|g| g.rodzaj == Rodzaj::Kafelek).map(|g| g.nazwa.clone()).collect();

        ui.horizontal(|ui| {
            ui.label("nazwa:");
            ui.text_edit_singleline(&mut e.nazwa);
        });
        let znane = z.projekt().wszystkie_etykiety();
        etykiety::edytor(ui, "ekran", &mut e.etykiety, &mut self.nowa_etykieta, &znane);
        ui.horizontal(|ui| {
            ui.label("rodzaj:");
            let pokoj = e.jest_pokojem();
            if ui.selectable_label(pokoj, "pokój").clicked() && !pokoj {
                e.tlo = Tlo::pokoj();
            }
            if ui.selectable_label(!pokoj, "plener").clicked() && pokoj {
                e.tlo = Tlo::plener();
            }
        });
        match &mut e.tlo {
            Tlo::Plener { podloga } => wypelnienie(ui, "podłoga", podloga, &kafelki),
            Tlo::Pokoj { ksztalt, glebokosc, sciecie, sciany, podloga, kolor_drzwi } => {
                ui.horizontal(|ui| {
                    ui.label("kształt:");
                    ui.selectable_value(ksztalt, Ksztalt::Prostokat, "prostokąt");
                    ui.selectable_value(ksztalt, Ksztalt::Osmiokat, "ośmiokąt");
                });
                ui.add(egui::Slider::new(glebokosc, 8..=64).step_by(2.0).text("grubość ścian"));
                if *ksztalt == Ksztalt::Osmiokat {
                    ui.add(egui::Slider::new(sciecie, 8..=120).step_by(2.0).text("ścięcie narożników"));
                }
                for (s, w) in Strona::WSZYSTKIE.iter().zip(sciany.iter_mut()) {
                    wypelnienie(ui, &format!("ściana: {}", s.nazwa()), w, &kafelki);
                }
                wypelnienie(ui, "podłoga", podloga, &kafelki);
                ui.horizontal(|ui| {
                    ui.label("drzwi i narożniki:");
                    wybor_koloru(ui, "kolor_drzwi", kolor_drzwi);
                });
            }
        }
        if !e.jest_pokojem() {
            e.drzwi.clear();
        }

        ui.separator();
        match self.tryb {
            Tryb::Kafelki => self.paleta_kafelkow(ui, z.projekt()),
            Tryb::Kolizje => {
                if ui.button("Zaznacz kolizje pod wszystkimi kafelkami").clicked() {
                    for w in 0..WIERSZE {
                        for k in 0..KOLUMNY {
                            if e.kafelek(k, w).is_some() {
                                e.ustaw_kolizje(k, w, true);
                            }
                        }
                    }
                }
                if ui.button("Wyczyść kolizje").clicked() {
                    e.kolizje = vec![".".repeat(KOLUMNY); WIERSZE];
                }
            }
            Tryb::Drzwi => self.lista_drzwi(ui, z, &mut e),
            Tryb::Przejscia => self.lista_przejsc(ui, z.projekt(), &mut e),
            Tryb::Postacie => {
                let nazwy: Vec<String> = z.projekt().postacie.iter().map(|p| p.nazwa.clone()).collect();
                if nazwy.is_empty() {
                    ui.label("Najpierw utwórz postacie w zakładce „Postacie”.");
                }
                egui::ComboBox::from_label("postać do postawienia")
                    .selected_text(self.postac.clone().unwrap_or_else(|| "(wybierz)".into()))
                    .show_ui(ui, |ui| {
                        for n in nazwy {
                            ui.selectable_value(&mut self.postac, Some(n.clone()), n);
                        }
                    });
                ui.label("Na tym ekranie:");
                let mut usun = None;
                for (i, p) in e.postacie.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{} ({}, {})", p.postac, p.x, p.y));
                        if ui.small_button("✖").clicked() {
                            usun = Some(i);
                        }
                    });
                }
                if let Some(i) = usun {
                    e.postacie.remove(i);
                }
            }
            Tryb::Start => match z.projekt().start {
                Some(s) => {
                    ui.label(format!("Start: {} ({}, {})", s.ekran, s.x, s.y));
                }
                None => {
                    ui.label("Start nie jest ustawiony.");
                }
            },
        }

        ui.separator();
        let mut usun = false;
        ui.horizontal(|ui| {
            usun = ui.button("Usuń ekran").clicked();
        });

        if usun {
            z.zmien().usun_ekran(m);
        } else if e != stary {
            if let Some(cel) = z.zmien().ekran_mut(m) {
                *cel = e;
            }
        }
        if let Some((tam, d)) = self.para_drzwi.take() {
            if let Some(s) = z.zmien().ekran_mut(tam) {
                s.drzwi.push(d);
            }
        }
        if let Some((tam, p)) = self.przejscie_powrotne.take() {
            if let Some(s) = z.zmien().ekran_mut(tam) {
                s.przejscia.push(p);
            }
        }
    }

    fn paleta_kafelkow(&mut self, ui: &mut egui::Ui, p: &Projekt) {
        ui.label("Kafelek do kładzenia:");
        etykiety::filtr(ui, "kafelki_mapy", &mut self.filtr_kafelkow, &p.wszystkie_etykiety());
        let kafelki: Vec<_> = p
            .grafiki
            .iter()
            .filter(|g| g.rodzaj == Rodzaj::Kafelek && etykiety::pasuje(&self.filtr_kafelkow, &g.etykiety))
            .collect();
        if kafelki.is_empty() {
            ui.label("Brak kafelków – narysuj je w zakładce „Grafika”.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for g in kafelki {
                let (r, odp) = ui.allocate_exact_size(Vec2::new(40.0, 20.0), Sense::click());
                paleta::rysuj(ui.painter(), g, r.min + Vec2::new(4.0, 2.0), Vec2::new(4.0, 2.0), None);
                let wybrany = self.kafelek.as_deref() == Some(g.nazwa.as_str());
                let kolor = if wybrany { Color32::WHITE } else { Color32::from_gray(60) };
                ui.painter().rect_stroke(r, 2.0, Stroke::new(if wybrany { 2.0 } else { 1.0 }, kolor), StrokeKind::Inside);
                if odp.on_hover_text(&g.nazwa).clicked() {
                    self.kafelek = Some(g.nazwa.clone());
                }
            }
        });
    }

    fn lista_drzwi(&mut self, ui: &mut egui::Ui, z: &Zmiany, e: &mut Ekran) {
        if !e.jest_pokojem() {
            ui.label("Plener nie ma drzwi: wychodzi się krawędzią ekranu (tam, gdzie nie ma kolizji).");
            return;
        }
        ui.add(egui::Slider::new(&mut self.szerokosc_drzwi, 8..=64).step_by(2.0).text("szerokość nowych drzwi"));
        let mut usun = None;
        let mut dodaj_u_sasiada = None;
        for (i, d) in e.drzwi.iter_mut().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.strong(d.strona.nazwa());
                    ui.add(egui::DragValue::new(&mut d.srodek).range(0..=d.strona.dlugosc() - 1).prefix("środek "));
                    ui.add(egui::DragValue::new(&mut d.szerokosc).range(4..=96).prefix("szer. "));
                    if ui.small_button("✖").clicked() {
                        usun = Some(i);
                    }
                });
                let mut klucz = d.klucz.clone().unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label("klucz:");
                    ui.add(egui::TextEdit::singleline(&mut klucz).hint_text("(otwarte)").desired_width(120.0));
                });
                d.klucz = (!klucz.trim().is_empty()).then_some(klucz);
                let tam = e.miejsce.obok(d.strona);
                match z.projekt().ekran(tam) {
                    None => {
                        ui.colored_label(Color32::LIGHT_RED, "obok nie ma ekranu");
                    }
                    Some(s) if s.jest_pokojem()
                        && !s.drzwi.iter().any(|o| o.strona == d.strona.przeciwna() && o.srodek == d.srodek) =>
                    {
                        if ui.button("Dodaj pasujące drzwi u sąsiada").clicked() {
                            dodaj_u_sasiada = Some((tam, d.clone()));
                        }
                    }
                    Some(_) => {
                        ui.colored_label(Color32::LIGHT_GREEN, "połączone");
                    }
                }
            });
        }
        if let Some(i) = usun {
            e.drzwi.remove(i);
        }
        // zmiana innego ekranu: zapisujemy w nim od razu, ten ekran zapisze się po powrocie
        if let Some((tam, d)) = dodaj_u_sasiada {
            self.para_drzwi = Some((tam, Drzwi { strona: d.strona.przeciwna(), ..d }));
        }
    }

    fn lista_przejsc(&mut self, ui: &mut egui::Ui, p: &Projekt, e: &mut Ekran) {
        egui::ComboBox::from_label("rodzaj nowego przejścia")
            .selected_text(self.rodzaj_przejscia.nazwa())
            .show_ui(ui, |ui| {
                for r in RodzajPrzejscia::WSZYSTKIE {
                    ui.selectable_value(&mut self.rodzaj_przejscia, r, r.nazwa());
                }
            });
        let mut usun = None;
        for (i, prz) in e.przejscia.iter_mut().enumerate() {
            let wybrane = self.wybrane_przejscie == Some(i);
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    if ui.selectable_label(wybrane, format!("{} ({}, {})", prz.rodzaj.nazwa(), prz.x, prz.y)).clicked() {
                        self.wybrane_przejscie = Some(i);
                    }
                    if ui.small_button("✖").clicked() {
                        usun = Some(i);
                    }
                });
                if !wybrane {
                    return;
                }
                egui::ComboBox::from_id_salt(("rodzaj", i)).selected_text(prz.rodzaj.nazwa()).show_ui(ui, |ui| {
                    for r in RodzajPrzejscia::WSZYSTKIE {
                        ui.selectable_value(&mut prz.rodzaj, r, r.nazwa());
                    }
                });
                match &mut prz.cel {
                    Some(c) => {
                        let ok = p.ekran(c.ekran).is_some();
                        ui.colored_label(if ok { Color32::LIGHT_GREEN } else { Color32::LIGHT_RED }, format!("cel: {}", p.opis(c.ekran)));
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut c.x).range(0..=SZER as u8 - 1).prefix("x "));
                            ui.add(egui::DragValue::new(&mut c.y).range(0..=WYS as u8 - 1).prefix("y "));
                        });
                    }
                    None => {
                        ui.colored_label(Color32::LIGHT_RED, "bez celu");
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("Wskaż cel na mapie").clicked() {
                        self.wskazywanie_celu = true;
                    }
                    if let Some(c) = prz.cel {
                        if ui.button("Dodaj przejście powrotne").on_hover_text("w miejscu celu, prowadzące tutaj").clicked() {
                            self.przejscie_powrotne = Some((
                                c.ekran,
                                Przejscie {
                                    rodzaj: prz.rodzaj,
                                    x: c.x,
                                    y: c.y,
                                    cel: Some(Punkt { ekran: e.miejsce, x: prz.x, y: prz.y }),
                                },
                            ));
                        }
                    }
                });
            });
        }
        if let Some(i) = usun {
            e.przejscia.remove(i);
            self.wybrane_przejscie = None;
        }
    }

    // --------------------------------------------------------------- płótno

    fn plotno(&mut self, ui: &mut egui::Ui, z: &mut Zmiany, m: Miejsce) {
        let projekt = z.projekt();
        let e = projekt.ekran(m).expect("sprawdzone wyżej");
        let obraz = do_tekstury(&e.obraz(projekt));
        match &mut self.obraz {
            Some(t) => t.set(obraz, TextureOptions::NEAREST),
            None => self.obraz = Some(ui.ctx().load_texture("ekran", obraz, TextureOptions::NEAREST)),
        }
        let linia = self.powiekszenie;
        let punkt = Vec2::new(2.0 * linia, linia);
        let (odp, malarz) = ui.allocate_painter(Vec2::new(SZER as f32, WYS as f32) * punkt, Sense::click_and_drag());
        let r = odp.rect;
        let tex = self.obraz.as_ref().unwrap();
        malarz.image(tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        let na_ekran = |x: f32, y: f32| r.min + Vec2::new(x, y) * punkt;

        if self.siatka && matches!(self.tryb, Tryb::Kafelki | Tryb::Kolizje) {
            let s = Stroke::new(1.0, Color32::from_white_alpha(25));
            for k in 0..=KOLUMNY {
                let x = (k * 8) as f32;
                malarz.line_segment([na_ekran(x, 0.0), na_ekran(x, WYS as f32)], s);
            }
            for w in 0..=WIERSZE {
                let y = (w * 8) as f32;
                malarz.line_segment([na_ekran(0.0, y), na_ekran(SZER as f32, y)], s);
            }
        }
        let komorka = |k: usize, w: usize| Rect::from_min_size(na_ekran((k * 8) as f32, (w * 8) as f32), punkt * 8.0);
        if self.tryb == Tryb::Kolizje || self.siatka {
            for w in 0..WIERSZE {
                for k in 0..KOLUMNY {
                    if e.kolizja(k, w) {
                        let c = komorka(k, w);
                        malarz.rect_filled(c, 0.0, Color32::from_rgba_unmultiplied(255, 0, 0, if self.tryb == Tryb::Kolizje { 90 } else { 35 }));
                    }
                }
            }
        }
        if self.tryb == Tryb::Drzwi {
            for d in &e.drzwi {
                let pol = d.szerokosc as f32 / 2.0;
                let s = d.srodek as f32;
                let g = match e.tlo {
                    Tlo::Pokoj { glebokosc, .. } => glebokosc as f32,
                    Tlo::Plener { .. } => 0.0,
                };
                let obszar = match d.strona {
                    Strona::Polnoc => Rect::from_min_max(na_ekran(s - pol, 0.0), na_ekran(s + pol, g)),
                    Strona::Poludnie => Rect::from_min_max(na_ekran(s - pol, WYS as f32 - g), na_ekran(s + pol, WYS as f32)),
                    Strona::Zachod => Rect::from_min_max(na_ekran(0.0, s - pol), na_ekran(g / 2.0, s + pol)),
                    Strona::Wschod => Rect::from_min_max(na_ekran(SZER as f32 - g / 2.0, s - pol), na_ekran(SZER as f32, s + pol)),
                };
                malarz.rect_stroke(obszar, 0.0, Stroke::new(2.0, Color32::YELLOW), StrokeKind::Outside);
            }
        }
        for (i, p) in e.przejscia.iter().enumerate() {
            let c = Rect::from_center_size(na_ekran(p.x as f32, p.y as f32), punkt * 8.0);
            let kolor = if self.wybrane_przejscie == Some(i) { Color32::WHITE } else { Color32::LIGHT_BLUE };
            malarz.rect_stroke(c, 2.0, Stroke::new(2.0, kolor), StrokeKind::Outside);
            malarz.text(c.center(), egui::Align2::CENTER_CENTER, &p.rodzaj.nazwa()[..1], egui::FontId::monospace(linia * 6.0), kolor);
        }
        for poj in &e.postacie {
            postac_na_plotnie(&malarz, projekt, &poj.postac, na_ekran(poj.x as f32, poj.y as f32), punkt, Color32::from_rgb(255, 160, 60));
        }
        if let Some(s) = projekt.start.filter(|s| s.ekran == m) {
            let bohater = projekt.postacie.iter().find(|p| p.grupa == crate::postac::Grupa::Bohater).map(|p| p.nazwa.clone());
            postac_na_plotnie(&malarz, projekt, bohater.as_deref().unwrap_or("START"), na_ekran(s.x as f32, s.y as f32), punkt, Color32::GREEN);
        }

        let pod = odp.hover_pos().map(|p| (p - r.min) / punkt).filter(|v| {
            v.x >= 0.0 && v.y >= 0.0 && (v.x as usize) < SZER && (v.y as usize) < WYS
        });
        if let Some(v) = pod {
            odp.clone().on_hover_text_at_pointer(format!("x {}, y {}", v.x as usize, v.y as usize));
        }

        let (lewy, prawy) = ui.input(|i| (i.pointer.button_down(PointerButton::Primary), i.pointer.button_down(PointerButton::Secondary)));
        if !lewy && !prawy {
            self.kreska = false;
            return;
        }
        let Some(v) = pod else { return };
        if !odp.is_pointer_button_down_on() {
            return;
        }
        let poczatek = !self.kreska;
        self.kreska = true;
        let (x, y) = (v.x as usize, v.y as usize);
        let (k, w) = (x / 8, y / 8);
        match self.tryb {
            Tryb::Kafelki => {
                let nowy = if lewy { self.kafelek.clone() } else { None };
                if lewy && nowy.is_none() {
                    return;
                }
                if e.kafelek(k, w) != nowy.as_deref() {
                    let p = if poczatek { z.zmien() } else { z.dalej() };
                    p.ekran_mut(m).unwrap().ustaw_kafelek(k, w, nowy.as_deref());
                }
            }
            Tryb::Kolizje => {
                if e.kolizja(k, w) != lewy {
                    let p = if poczatek { z.zmien() } else { z.dalej() };
                    p.ekran_mut(m).unwrap().ustaw_kolizje(k, w, lewy);
                }
            }
            _ if !poczatek => {}
            Tryb::Drzwi => {
                let Tlo::Pokoj { glebokosc, ksztalt, sciecie, .. } = e.tlo else { return };
                let sciecie = (ksztalt == Ksztalt::Osmiokat).then_some(sciecie);
                let Obszar::Sciana(s) = obszar(x, y, glebokosc, sciecie) else { return };
                let wzdluz = if matches!(s, Strona::Polnoc | Strona::Poludnie) { x } else { y } as i32;
                let trafione = e.drzwi.iter().position(|d| d.strona == s && (wzdluz - d.srodek as i32).abs() * 2 < d.szerokosc as i32);
                let ekran = z.zmien().ekran_mut(m).unwrap();
                match (trafione, prawy) {
                    (Some(i), true) => {
                        ekran.drzwi.remove(i);
                    }
                    (None, false) => ekran.drzwi.push(Drzwi { strona: s, srodek: wzdluz as u8, szerokosc: self.szerokosc_drzwi, klucz: None }),
                    _ => {}
                }
            }
            Tryb::Przejscia => {
                let blisko = e.przejscia.iter().position(|p| (p.x as i32 - x as i32).abs() <= 4 && (p.y as i32 - y as i32).abs() <= 8);
                match (blisko, prawy) {
                    (Some(i), true) => {
                        z.zmien().ekran_mut(m).unwrap().przejscia.remove(i);
                        self.wybrane_przejscie = None;
                    }
                    (Some(i), false) => self.wybrane_przejscie = Some(i),
                    (None, false) => {
                        let ekran = z.zmien().ekran_mut(m).unwrap();
                        ekran.przejscia.push(Przejscie { rodzaj: self.rodzaj_przejscia, x: x as u8, y: y as u8, cel: None });
                        self.wybrane_przejscie = Some(ekran.przejscia.len() - 1);
                    }
                    (None, true) => {}
                }
            }
            Tryb::Postacie => {
                if prawy {
                    let blisko = e.postacie.iter().enumerate().min_by_key(|(_, p)| {
                        (p.x as i32 - x as i32).pow(2) * 4 + (p.y as i32 - y as i32).pow(2)
                    });
                    if let Some((i, _)) = blisko {
                        z.zmien().ekran_mut(m).unwrap().postacie.remove(i);
                    }
                } else if let Some(n) = self.postac.clone() {
                    z.zmien().ekran_mut(m).unwrap().postacie.push(Pojawienie { postac: n, x: x as u8, y: y as u8 });
                }
            }
            Tryb::Start => {
                if lewy {
                    z.zmien().start = Some(Punkt { ekran: m, x: x as u8, y: y as u8 });
                }
            }
        }
    }
}

/// Postać na płótnie: jej pierwsza klatka postawiona stopami w punkcie `stopy`,
/// a gdy nie ma klatek – kółko z nazwą.
fn postac_na_plotnie(malarz: &egui::Painter, p: &Projekt, nazwa: &str, stopy: Pos2, punkt: Vec2, kolor: Color32) {
    let ikona = p.postac(nazwa).and_then(|post| post.ikona()).and_then(|(k, odb)| Some((p.grafika(k)?, odb)));
    match ikona {
        Some((g, odbij)) => {
            let rozmiar = Vec2::new(g.szer() as f32, g.wys() as f32) * punkt;
            let lewy_gorny = stopy - Vec2::new(rozmiar.x / 2.0, rozmiar.y);
            paleta::rysuj_odbite(malarz, g, lewy_gorny, punkt, odbij);
            malarz.rect_stroke(Rect::from_min_size(lewy_gorny, rozmiar), 0.0, Stroke::new(1.0, kolor.gamma_multiply(0.6)), StrokeKind::Outside);
        }
        None => {
            malarz.circle_stroke(stopy, punkt.y * 4.0, Stroke::new(2.0, kolor));
        }
    }
    malarz.circle_filled(stopy, 3.0, kolor);
    malarz.text(stopy + Vec2::new(0.0, 4.0), egui::Align2::CENTER_TOP, nazwa, egui::FontId::proportional(11.0), kolor);
}

/// Kolor z palety Maszyny do wyboru z listy.
pub fn wybor_koloru(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, k: &mut u8) {
    egui::ComboBox::from_id_salt(id)
        .width(130.0)
        .selected_text(egui::RichText::new(format!("■ {}", paleta::NAZWY[*k as usize])).color(paleta::kolor(*k)))
        .show_ui(ui, |ui| {
            for i in 0..16u8 {
                let napis = egui::RichText::new(format!("■ {i} {}", paleta::NAZWY[i as usize])).color(paleta::kolor(i));
                ui.selectable_value(k, i, napis);
            }
        });
}

fn wypelnienie(ui: &mut egui::Ui, nazwa: &str, w: &mut Wypelnienie, kafelki: &[String]) {
    ui.horizontal(|ui| {
        ui.label(format!("{nazwa}:"));
        wybor_koloru(ui, (nazwa, "kolor"), &mut w.kolor);
        egui::ComboBox::from_id_salt((nazwa, "kafelek"))
            .width(100.0)
            .selected_text(w.kafelek.clone().unwrap_or_else(|| "(bez kafelka)".into()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut w.kafelek, None, "(bez kafelka)");
                for k in kafelki {
                    ui.selectable_value(&mut w.kafelek, Some(k.clone()), k);
                }
            });
    });
}
