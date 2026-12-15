//! Zakładka „Postacie”: lista postaci, ich parametry i animacje z duszków.

use eframe::egui::{self, Color32, Sense, Vec2};

use crate::app::Zmiany;
use crate::etykiety;
use crate::mapa::wybor_koloru;
use crate::paleta;
use crate::postac::{Animacja, Grupa, Kierunek, Postac, Stan, Zachowanie};
use crate::projekt::{Projekt, Rodzaj};

pub struct Edytor {
    wybrana: usize,
    grupa_nowej: Grupa,
    stan: Stan,
    kierunek: Kierunek,
    tlo: u8,
    /// Wielkość punktu w podglądzie (wysokość w pikselach okna).
    skala: f32,
    nowa_etykieta: String,
    filtr: Option<String>,
}

impl Default for Edytor {
    fn default() -> Self {
        Edytor { wybrana: 0, grupa_nowej: Grupa::Mieszkaniec, stan: Stan::Stoi, kierunek: Kierunek::Dol, tlo: 2, skala: 4.0, nowa_etykieta: String::new(), filtr: None }
    }
}

impl Edytor {
    pub fn ui(&mut self, ui: &mut egui::Ui, z: &mut Zmiany) {
        egui::Panel::left("lista_postaci").default_size(230.0).show(ui, |ui| self.lista(ui, z));
        egui::Panel::right("podglad_postaci").default_size(300.0).show(ui, |ui| self.podglad(ui, z.projekt()));
        egui::CentralPanel::default().show(ui, |ui| {
            if self.wybrana < z.projekt().postacie.len() {
                egui::ScrollArea::vertical().show(ui, |ui| self.wlasciwosci(ui, z));
            } else {
                ui.centered_and_justified(|ui| {
                    ui.heading("Dodaj postać przyciskiem po lewej.");
                });
            }
        });
    }

    fn lista(&mut self, ui: &mut egui::Ui, z: &mut Zmiany) {
        ui.heading("Postacie");
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("grupa_nowej").selected_text(self.grupa_nowej.nazwa()).show_ui(ui, |ui| {
                for &g in Grupa::WSZYSTKIE {
                    ui.selectable_value(&mut self.grupa_nowej, g, g.nazwa());
                }
            });
            if ui.button("+ postać").clicked() {
                let p = z.zmien();
                let nazwa = p.wolna_nazwa_postaci(self.grupa_nowej.nazwa());
                p.postacie.push(Postac::nowa(nazwa, self.grupa_nowej));
                self.wybrana = p.postacie.len() - 1;
            }
        });
        let n = z.projekt().postacie.len();
        let jest = self.wybrana < n;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(jest, egui::Button::new("Powiel")).clicked() {
                let p = z.zmien();
                let mut kopia = p.postacie[self.wybrana].clone();
                kopia.nazwa = p.wolna_nazwa_postaci(&kopia.nazwa);
                p.postacie.insert(self.wybrana + 1, kopia);
                self.wybrana += 1;
            }
            if ui.add_enabled(jest && self.wybrana > 0, egui::Button::new("▲")).clicked() {
                z.zmien().postacie.swap(self.wybrana, self.wybrana - 1);
                self.wybrana -= 1;
            }
            if ui.add_enabled(jest && self.wybrana + 1 < n, egui::Button::new("▼")).clicked() {
                z.zmien().postacie.swap(self.wybrana, self.wybrana + 1);
                self.wybrana += 1;
            }
            if ui.add_enabled(jest, egui::Button::new("Usuń")).on_hover_text("usuwa też jej miejsca na mapie").clicked() {
                let nazwa = z.projekt().postacie[self.wybrana].nazwa.clone();
                z.zmien().usun_postac(&nazwa);
                self.wybrana = self.wybrana.saturating_sub(1);
            }
        });
        ui.separator();
        let znane = z.projekt().wszystkie_etykiety();
        etykiety::filtr(ui, "postacie", &mut self.filtr, &znane);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for &grupa in Grupa::WSZYSTKIE {
                let w_grupie: Vec<(usize, &Postac)> = z
                    .projekt()
                    .postacie
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.grupa == grupa && etykiety::pasuje(&self.filtr, &p.etykiety))
                    .collect();
                if w_grupie.is_empty() {
                    continue;
                }
                ui.label(egui::RichText::new(grupa.nazwa()).small().weak());
                for (i, p) in w_grupie {
                    let ile = z.projekt().ekrany.iter().map(|e| e.postacie.iter().filter(|q| q.postac == p.nazwa).count()).sum::<usize>();
                    let napis = if ile > 0 { format!("{} ({ile}× na mapie)", p.nazwa) } else { p.nazwa.clone() };
                    if ui.selectable_label(i == self.wybrana, napis).clicked() {
                        self.wybrana = i;
                    }
                }
            }
        });
    }

    fn wlasciwosci(&mut self, ui: &mut egui::Ui, z: &mut Zmiany) {
        let stara = z.projekt().postacie[self.wybrana].clone();
        let mut p = stara.clone();

        ui.heading("Postać");
        let mut nazwa = p.nazwa.clone();
        ui.horizontal(|ui| {
            ui.label("nazwa:");
            ui.text_edit_singleline(&mut nazwa);
        });
        let nowa_nazwa = (nazwa != p.nazwa && !nazwa.trim().is_empty()).then_some(nazwa);
        if let Some(n) = &nowa_nazwa {
            if z.projekt().postac(n).is_some() {
                ui.colored_label(Color32::LIGHT_RED, "taka nazwa już jest");
            }
        }

        egui::Grid::new("parametry").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("grupa:");
            egui::ComboBox::from_id_salt("grupa").selected_text(p.grupa.nazwa()).show_ui(ui, |ui| {
                for &g in Grupa::WSZYSTKIE {
                    ui.selectable_value(&mut p.grupa, g, g.nazwa());
                }
            });
            ui.end_row();
            ui.label("zachowanie:");
            egui::ComboBox::from_id_salt("zachowanie").selected_text(p.zachowanie.nazwa()).show_ui(ui, |ui| {
                for &zach in Zachowanie::WSZYSTKIE {
                    ui.selectable_value(&mut p.zachowanie, zach, zach.nazwa());
                }
            });
            ui.end_row();
            ui.label("szybkość:");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut p.szybkosc).range(0..=64));
                ui.label(format!("= {:.1} punktu na sekundę", p.szybkosc as f32 / 16.0 * 50.0));
            });
            ui.end_row();
            ui.label("energia:");
            ui.add(egui::DragValue::new(&mut p.energia).range(1..=255));
            ui.end_row();
            ui.label("siła ciosu:");
            ui.add(egui::DragValue::new(&mut p.sila).range(0..=255));
            ui.end_row();
            ui.label(if p.grupa == Grupa::Zaczarowany { "punkty za odczarowanie:" } else { "punkty za pokonanie:" });
            ui.add(egui::DragValue::new(&mut p.punkty).range(0..=9999));
            ui.end_row();
            if p.grupa == Grupa::Zaczarowany {
                ui.label("po odczarowaniu:");
                let mieszkancy: Vec<String> = z
                    .projekt()
                    .postacie
                    .iter()
                    .filter(|q| q.grupa == Grupa::Mieszkaniec)
                    .map(|q| q.nazwa.clone())
                    .collect();
                egui::ComboBox::from_id_salt("po_odczarowaniu")
                    .selected_text(p.po_odczarowaniu.clone().unwrap_or_else(|| "(znika)".into()))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut p.po_odczarowaniu, None, "(znika)");
                        for m in mieszkancy {
                            ui.selectable_value(&mut p.po_odczarowaniu, Some(m.clone()), m);
                        }
                    });
                ui.end_row();
            }
        });
        if p.grupa != Grupa::Zaczarowany {
            p.po_odczarowaniu = None;
        }
        let znane = z.projekt().wszystkie_etykiety();
        etykiety::edytor(ui, "postac", &mut p.etykiety, &mut self.nowa_etykieta, &znane);
        ui.label("opis (dla nas, gra go nie używa):");
        ui.add(egui::TextEdit::multiline(&mut p.opis).desired_rows(3).desired_width(f32::INFINITY));

        ui.separator();
        ui.heading("Animacje");
        ui.label("Wybierz stan i kierunek; liczba to klatki animacji, ⇆ – odbicie przeciwnego kierunku.");
        egui::Grid::new("animacje").striped(true).show(ui, |ui| {
            ui.label("");
            for &k in Kierunek::WSZYSTKIE {
                ui.strong(k.nazwa());
            }
            ui.end_row();
            for &s in Stan::WSZYSTKIE {
                ui.label(s.nazwa());
                for &k in Kierunek::WSZYSTKIE {
                    let napis = match p.animacja(s, k) {
                        None => "–".to_string(),
                        Some(a) if a.odbicie => "⇆".to_string(),
                        Some(a) => format!("{}", a.klatki.len()),
                    };
                    if ui.selectable_label(self.stan == s && self.kierunek == k, napis).clicked() {
                        self.stan = s;
                        self.kierunek = k;
                    }
                }
                ui.end_row();
            }
        });

        ui.separator();
        self.animacja(ui, z.projekt(), &mut p);

        if p != stara || nowa_nazwa.is_some() {
            let projekt = z.zmien();
            if let Some(n) = nowa_nazwa.filter(|n| projekt.postac(n).is_none()) {
                projekt.zmien_nazwe_postaci(&stara.nazwa, &n);
                p.nazwa = n;
            }
            projekt.postacie[self.wybrana] = p;
        }
    }

    fn animacja(&mut self, ui: &mut egui::Ui, projekt: &Projekt, p: &mut Postac) {
        let (s, k) = (self.stan, self.kierunek);
        ui.strong(format!("{} – {}", s.nazwa(), k.nazwa()));
        let Some(i) = p.animacje.iter().position(|a| a.stan == s && a.kierunek == k) else {
            ui.horizontal(|ui| {
                if ui.button("Utwórz animację").clicked() {
                    p.animacje.push(Animacja { stan: s, kierunek: k, klatki: Vec::new(), tempo: 8, odbicie: false });
                }
                if k.przeciwny_poziomo().is_some()
                    && ui.button("Utwórz jako odbicie").on_hover_text("użyj odbitych klatek przeciwnego kierunku").clicked()
                {
                    p.animacje.push(Animacja { stan: s, kierunek: k, klatki: Vec::new(), tempo: 8, odbicie: true });
                }
            });
            return;
        };
        let a = &mut p.animacje[i];
        let mut usun_animacje = false;
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut a.tempo).range(1..=50).prefix("tempo: ").suffix(" klatek obrazu"));
            if k.przeciwny_poziomo().is_some() {
                ui.checkbox(&mut a.odbicie, "odbicie przeciwnego kierunku");
            }
            usun_animacje = ui.button("Usuń animację").clicked();
        });
        if !a.odbicie {
            let mut zamien = None;
            let mut usun = None;
            ui.horizontal_wrapped(|ui| {
                for (j, nazwa) in a.klatki.iter().enumerate() {
                    ui.vertical(|ui| {
                        miniatura(ui, projekt, nazwa, false, 3.0);
                        ui.horizontal(|ui| {
                            if ui.small_button("◀").clicked() && j > 0 {
                                zamien = Some((j, j - 1));
                            }
                            if ui.small_button("✖").clicked() {
                                usun = Some(j);
                            }
                            if ui.small_button("▶").clicked() && j + 1 < a.klatki.len() {
                                zamien = Some((j, j + 1));
                            }
                        });
                    });
                }
            });
            if let Some((x, y)) = zamien {
                a.klatki.swap(x, y);
            }
            if let Some(j) = usun {
                a.klatki.remove(j);
            }
            let duszki: Vec<&str> =
                projekt.grafiki.iter().filter(|g| g.rodzaj == Rodzaj::Duszek).map(|g| g.nazwa.as_str()).collect();
            if duszki.is_empty() {
                ui.label("Brak duszków – narysuj je w zakładce „Grafika”.");
            }
            let mut dodaj = None;
            egui::ComboBox::from_id_salt("dodaj_klatke").selected_text("+ dodaj klatkę").show_ui(ui, |ui| {
                for d in duszki {
                    if ui.selectable_label(false, d).clicked() {
                        dodaj = Some(d.to_string());
                    }
                }
            });
            a.klatki.extend(dodaj);
        }
        if usun_animacje {
            p.animacje.remove(i);
        }
    }

    fn podglad(&mut self, ui: &mut egui::Ui, projekt: &Projekt) {
        ui.heading("Podgląd");
        let Some(p) = projekt.postacie.get(self.wybrana) else { return };
        ui.horizontal(|ui| {
            ui.label("tło:");
            wybor_koloru(ui, "tlo_postaci", &mut self.tlo);
        });
        ui.add(egui::Slider::new(&mut self.skala, 1.0..=8.0).text("powiększenie"));
        let czas = ui.input(|i| i.time);
        ui.ctx().request_repaint();

        ui.label(format!("{} – {}", self.stan.nazwa(), self.kierunek.nazwa()));
        animowana(ui, projekt, p, self.stan, self.kierunek, czas, self.skala, self.tlo);

        ui.separator();
        ui.label(format!("{} we wszystkich kierunkach (1:1)", self.stan.nazwa()));
        ui.horizontal(|ui| {
            for &k in Kierunek::WSZYSTKIE {
                animowana(ui, projekt, p, self.stan, k, czas, 1.0, self.tlo);
            }
        });
    }
}

/// Animacja odtwarzana w tempie gry (50 klatek obrazu na sekundę).
#[allow(clippy::too_many_arguments)]
fn animowana(ui: &mut egui::Ui, projekt: &Projekt, p: &Postac, s: Stan, k: Kierunek, czas: f64, skala: f32, tlo: u8) {
    let klatki = p.klatki(s, k);
    let tempo = p.animacja(s, k).map_or(8, |a| if a.odbicie { k.przeciwny_poziomo().and_then(|o| p.animacja(s, o)).map_or(8, |o| o.tempo) } else { a.tempo });
    let najwieksza = klatki
        .iter()
        .filter_map(|(n, _)| projekt.grafika(n))
        .fold(Vec2::splat(8.0), |m, g| m.max(Vec2::new(g.szer() as f32, g.wys() as f32)));
    let punkt = Vec2::new(2.0 * skala, skala);
    let (r, _) = ui.allocate_exact_size(najwieksza * punkt + Vec2::splat(4.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, paleta::kolor(tlo));
    if klatki.is_empty() {
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "–", egui::FontId::proportional(12.0), Color32::GRAY);
        return;
    }
    let nr = (czas * 50.0 / tempo.max(1) as f64) as usize % klatki.len();
    let (nazwa, odbij) = klatki[nr];
    if let Some(g) = projekt.grafika(nazwa) {
        // stopy na środku dołu pola, jak w grze
        let rozmiar = Vec2::new(g.szer() as f32, g.wys() as f32) * punkt;
        let lewy_gorny = egui::pos2(r.center().x - rozmiar.x / 2.0, r.max.y - 2.0 - rozmiar.y);
        paleta::rysuj_odbite(ui.painter(), g, lewy_gorny, punkt, odbij);
    }
}

fn miniatura(ui: &mut egui::Ui, projekt: &Projekt, nazwa: &str, odbij: bool, skala: f32) {
    let punkt = Vec2::new(2.0 * skala, skala);
    match projekt.grafika(nazwa) {
        Some(g) => {
            let (r, odp) = ui.allocate_exact_size(Vec2::new(g.szer() as f32, g.wys() as f32) * punkt, Sense::hover());
            ui.painter().rect_filled(r, 0.0, Color32::from_gray(40));
            paleta::rysuj_odbite(ui.painter(), g, r.min, punkt, odbij);
            odp.on_hover_text(nazwa);
        }
        None => {
            ui.colored_label(Color32::LIGHT_RED, format!("brak „{nazwa}”"));
        }
    }
}
