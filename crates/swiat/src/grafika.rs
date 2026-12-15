//! Zakładka „Grafika”: kafelki 8×8 i duszki w 16 kolorach trybu 160×200.

use eframe::egui::{self, Color32, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use crate::app::Zmiany;
use crate::etykiety;
use crate::paleta;
use crate::projekt::{Grafika, Rodzaj, DUSZEK_MAX, KAFELEK};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Narzedzie {
    Olowek,
    Wypelnianie,
    Pipeta,
}

pub struct Edytor {
    wybrana: usize,
    /// Kolory pod lewym i prawym przyciskiem myszy.
    kolory: [u8; 2],
    narzedzie: Narzedzie,
    /// Wysokość jednego punktu na płótnie w pikselach ekranu (szerokość jest dwa razy większa).
    powiekszenie: f32,
    siatka: bool,
    /// Trwa kreska (przycisk myszy wciśnięty na płótnie).
    kreska: bool,
    nowy_rozmiar: [usize; 2],
    tlo_podgladu: u8,
    nowa_etykieta: String,
    filtr: Option<String>,
}

impl Default for Edytor {
    fn default() -> Self {
        Edytor {
            wybrana: 0,
            kolory: [15, 0],
            narzedzie: Narzedzie::Olowek,
            powiekszenie: 24.0,
            siatka: true,
            kreska: false,
            nowy_rozmiar: [16, 24],
            tlo_podgladu: 2,
            nowa_etykieta: String::new(),
            filtr: None,
        }
    }
}

impl Edytor {
    pub fn ui(&mut self, ui: &mut egui::Ui, z: &mut Zmiany) {
        egui::Panel::left("lista_grafik").default_size(220.0).show(ui, |ui| self.lista(ui, z));
        egui::Panel::right("narzedzia").default_size(260.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.narzedzia(ui, z));
        });
        egui::CentralPanel::default().show(ui, |ui| {
            if self.wybrana < z.projekt().grafiki.len() {
                egui::ScrollArea::both().show(ui, |ui| self.plotno(ui, z));
            } else {
                ui.centered_and_justified(|ui| {
                    ui.heading("Dodaj kafelek albo duszka przyciskami po lewej.");
                });
            }
        });
    }

    fn lista(&mut self, ui: &mut egui::Ui, z: &mut Zmiany) {
        ui.heading("Grafiki");
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ kafelek").clicked() {
                let p = z.zmien();
                let nazwa = p.wolna_nazwa("kafelek");
                p.grafiki.push(Grafika::nowa(nazwa, Rodzaj::Kafelek, KAFELEK, KAFELEK));
                self.wybrana = p.grafiki.len() - 1;
            }
            if ui.button("+ duszek").clicked() {
                let p = z.zmien();
                let nazwa = p.wolna_nazwa("duszek");
                let [s, w] = self.nowy_rozmiar;
                p.grafiki.push(Grafika::nowa(nazwa, Rodzaj::Duszek, s, w));
                self.wybrana = p.grafiki.len() - 1;
            }
        });
        ui.horizontal(|ui| {
            ui.label("nowy duszek:");
            ui.add(egui::DragValue::new(&mut self.nowy_rozmiar[0]).range(2..=DUSZEK_MAX).speed(0.2));
            ui.label("×");
            ui.add(egui::DragValue::new(&mut self.nowy_rozmiar[1]).range(1..=DUSZEK_MAX).speed(0.2));
            self.nowy_rozmiar[0] &= !1;
        });

        let n = z.projekt().grafiki.len();
        let jest = self.wybrana < n;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(jest, egui::Button::new("Powiel")).clicked() {
                let p = z.zmien();
                let mut kopia = p.grafiki[self.wybrana].clone();
                kopia.nazwa = p.wolna_nazwa(&kopia.nazwa);
                p.grafiki.insert(self.wybrana + 1, kopia);
                self.wybrana += 1;
            }
            if ui.add_enabled(jest && self.wybrana > 0, egui::Button::new("▲")).clicked() {
                z.zmien().grafiki.swap(self.wybrana, self.wybrana - 1);
                self.wybrana -= 1;
            }
            if ui.add_enabled(jest && self.wybrana + 1 < n, egui::Button::new("▼")).clicked() {
                z.zmien().grafiki.swap(self.wybrana, self.wybrana + 1);
                self.wybrana += 1;
            }
            let uzycia = if jest { z.projekt().uzycia_grafiki(&z.projekt().grafiki[self.wybrana].nazwa) } else { Vec::new() };
            let usun = ui.add_enabled(jest && uzycia.is_empty(), egui::Button::new("Usuń"));
            let usun = if uzycia.is_empty() {
                usun
            } else {
                usun.on_disabled_hover_text(format!("grafika jest używana: {}", uzycia.join(", ")))
            };
            if usun.clicked() {
                z.zmien().grafiki.remove(self.wybrana);
                self.wybrana = self.wybrana.saturating_sub(1);
            }
        });
        ui.separator();

        let znane = z.projekt().wszystkie_etykiety();
        etykiety::filtr(ui, "grafiki", &mut self.filtr, &znane);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (i, g) in z.projekt().grafiki.iter().enumerate() {
                if !etykiety::pasuje(&self.filtr, &g.etykiety) {
                    continue;
                }
                let odp = ui.horizontal(|ui| {
                    let rozmiar = Vec2::new(g.szer() as f32 * 2.0, g.wys() as f32);
                    let (rect, _) = ui.allocate_exact_size(rozmiar.max(Vec2::splat(8.0)), Sense::hover());
                    paleta::rysuj(ui.painter(), g, rect.min, Vec2::new(2.0, 1.0), None);
                    let znak = if g.rodzaj == Rodzaj::Kafelek { "▦" } else { "☺" };
                    ui.selectable_label(i == self.wybrana, format!("{znak} {}", g.nazwa))
                });
                if odp.inner.clicked() {
                    self.wybrana = i;
                }
            }
        });
    }

    fn narzedzia(&mut self, ui: &mut egui::Ui, z: &mut Zmiany) {
        ui.heading("Kolory");
        ui.label("lewy / prawy przycisk myszy");
        ui.horizontal(|ui| {
            for k in self.kolory {
                let (r, _) = ui.allocate_exact_size(Vec2::new(48.0, 24.0), Sense::hover());
                ui.painter().rect_filled(r, 3.0, paleta::kolor(k));
                ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, Color32::GRAY), StrokeKind::Inside);
            }
        });
        egui::Grid::new("paleta").spacing([4.0, 4.0]).show(ui, |ui| {
            for k in 0..16u8 {
                let (r, odp) = ui.allocate_exact_size(Vec2::new(48.0, 24.0), Sense::click());
                ui.painter().rect_filled(r, 3.0, paleta::kolor(k));
                for (przycisk, zaznaczony) in self.kolory.iter().enumerate() {
                    if *zaznaczony == k {
                        let gruby = Stroke::new(2.0, if przycisk == 0 { Color32::WHITE } else { Color32::RED });
                        ui.painter().rect_stroke(r.shrink(przycisk as f32 * 3.0), 3.0, gruby, StrokeKind::Inside);
                    }
                }
                let odp = odp.on_hover_text(format!("{k}: {}", paleta::NAZWY[k as usize]));
                if odp.clicked() {
                    self.kolory[0] = k;
                }
                if odp.secondary_clicked() {
                    self.kolory[1] = k;
                }
                if k % 4 == 3 {
                    ui.end_row();
                }
            }
        });

        ui.separator();
        ui.heading("Narzędzie");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.narzedzie, Narzedzie::Olowek, "✏ Ołówek");
            ui.selectable_value(&mut self.narzedzie, Narzedzie::Wypelnianie, "🪣 Wypełnij");
            ui.selectable_value(&mut self.narzedzie, Narzedzie::Pipeta, "💧 Pipeta");
        });
        ui.add(egui::Slider::new(&mut self.powiekszenie, 4.0..=48.0).text("powiększenie"));
        ui.checkbox(&mut self.siatka, "siatka");

        let Some(g) = z.projekt().grafiki.get(self.wybrana) else { return };
        let (rodzaj, przezroczysty, nazwa) = (g.rodzaj, g.przezroczysty, g.nazwa.clone());
        let (szer, wys) = (g.szer(), g.wys());

        ui.separator();
        ui.heading("Grafika");
        let mut nowa_nazwa = nazwa.clone();
        ui.horizontal(|ui| {
            ui.label("nazwa:");
            ui.text_edit_singleline(&mut nowa_nazwa);
        });
        if nowa_nazwa != nazwa && !nowa_nazwa.trim().is_empty() {
            if z.projekt().grafiki.iter().any(|g| g.nazwa == nowa_nazwa) {
                ui.colored_label(Color32::LIGHT_RED, "taka nazwa już jest");
            } else {
                z.zmien().zmien_nazwe_grafiki(&nazwa, &nowa_nazwa);
            }
        }
        let znane = z.projekt().wszystkie_etykiety();
        let mut et = z.projekt().grafiki[self.wybrana].etykiety.clone();
        etykiety::edytor(ui, "grafika", &mut et, &mut self.nowa_etykieta, &znane);
        if et != z.projekt().grafiki[self.wybrana].etykiety {
            z.zmien().grafiki[self.wybrana].etykiety = et;
        }

        if rodzaj == Rodzaj::Duszek {
            let (mut s, mut w) = (szer, wys);
            ui.horizontal(|ui| {
                ui.label("rozmiar:");
                ui.add(egui::DragValue::new(&mut s).range(2..=DUSZEK_MAX).speed(0.2));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut w).range(1..=DUSZEK_MAX).speed(0.2));
            });
            s &= !1; // dwa punkty na bajt pamięci obrazu
            if (s, w) != (szer, wys) && s >= 2 {
                let tlo = przezroczysty.unwrap_or(0);
                z.zmien().grafiki[self.wybrana].zmien_rozmiar(s, w, tlo);
            }
        } else {
            ui.label("kafelek 8×8");
        }

        let mut ma_przezroczysty = przezroczysty.is_some();
        let mut kolor_przezr = przezroczysty.unwrap_or(0);
        ui.horizontal(|ui| {
            ui.checkbox(&mut ma_przezroczysty, "przezroczysty kolor");
            ui.add_enabled(ma_przezroczysty, egui::DragValue::new(&mut kolor_przezr).range(0..=15));
        });
        let nowy = ma_przezroczysty.then_some(kolor_przezr);
        if nowy != przezroczysty {
            z.zmien().grafiki[self.wybrana].przezroczysty = nowy;
        }

        ui.horizontal_wrapped(|ui| {
            if ui.button("⇆ Odbij").on_hover_text("odbij w poziomie").clicked() {
                z.zmien().grafiki[self.wybrana].odbij_poziomo();
            }
            if ui.button("⇅ Odbij").on_hover_text("odbij w pionie").clicked() {
                z.zmien().grafiki[self.wybrana].odbij_pionowo();
            }
            if ui.button("Wyczyść").on_hover_text("wypełnij prawym kolorem").clicked() {
                z.zmien().grafiki[self.wybrana].wyczysc(self.kolory[1]);
            }
        });
        ui.horizontal(|ui| {
            ui.label("przesuń:");
            for (napis, dx, dy) in [("←", -1, 0), ("→", 1, 0), ("↑", 0, -1), ("↓", 0, 1)] {
                if ui.button(napis).clicked() {
                    z.zmien().grafiki[self.wybrana].przesun(dx, dy);
                }
            }
        });

        ui.separator();
        ui.heading("Podgląd");
        ui.horizontal(|ui| {
            ui.label("tło:");
            ui.add(egui::DragValue::new(&mut self.tlo_podgladu).range(0..=15));
            ui.label(paleta::NAZWY[self.tlo_podgladu as usize]);
        });
        let g = &z.projekt().grafiki[self.wybrana];
        // kafelki pokazujemy 3×3, żeby było widać, jak się łączą
        let powtorzenia = if g.rodzaj == Rodzaj::Kafelek { 3 } else { 1 };
        for skala in [1.0, 2.0] {
            let punkt = Vec2::new(2.0 * skala, skala);
            let jeden = Vec2::new(g.szer() as f32, g.wys() as f32) * punkt;
            let (r, _) = ui.allocate_exact_size(jeden * powtorzenia as f32, Sense::hover());
            ui.painter().rect_filled(r, 0.0, paleta::kolor(self.tlo_podgladu));
            for ty in 0..powtorzenia {
                for tx in 0..powtorzenia {
                    let poz = r.min + Vec2::new(tx as f32, ty as f32) * jeden;
                    paleta::rysuj(ui.painter(), g, poz, punkt, Some(self.tlo_podgladu));
                }
            }
            ui.label(if skala == 1.0 { "jak na ekranie Maszyny (320×200)" } else { "powiększony 2×" });
        }
    }

    fn plotno(&mut self, ui: &mut egui::Ui, z: &mut Zmiany) {
        let g = &z.projekt().grafiki[self.wybrana];
        let (szer, wys) = (g.szer(), g.wys());
        let punkt = Vec2::new(2.0 * self.powiekszenie, self.powiekszenie);
        let rozmiar = Vec2::new(szer as f32, wys as f32) * punkt;
        let (odp, malarz) = ui.allocate_painter(rozmiar, Sense::click_and_drag());
        let r = odp.rect;
        paleta::rysuj(&malarz, g, r.min, punkt, None);

        if self.siatka {
            let cienka = Stroke::new(1.0, Color32::from_black_alpha(90));
            let gruba = Stroke::new(1.0, Color32::from_white_alpha(70));
            for x in 0..=szer {
                let px = r.min.x + x as f32 * punkt.x;
                let s = if x % 8 == 0 { gruba } else { cienka };
                malarz.line_segment([Pos2::new(px, r.min.y), Pos2::new(px, r.max.y)], s);
            }
            for y in 0..=wys {
                let py = r.min.y + y as f32 * punkt.y;
                let s = if y % 8 == 0 { gruba } else { cienka };
                malarz.line_segment([Pos2::new(r.min.x, py), Pos2::new(r.max.x, py)], s);
            }
        }

        let pod_kursorem = odp.hover_pos().and_then(|p| {
            let v = (p - r.min) / punkt;
            (v.x >= 0.0 && v.y >= 0.0 && (v.x as usize) < szer && (v.y as usize) < wys)
                .then_some((v.x as usize, v.y as usize))
        });
        if let Some((x, y)) = pod_kursorem {
            let k = g.punkt(x, y);
            let ramka = Rect::from_min_size(r.min + Vec2::new(x as f32, y as f32) * punkt, punkt);
            malarz.rect_stroke(ramka, 0.0, Stroke::new(2.0, Color32::YELLOW), StrokeKind::Inside);
            odp.clone().on_hover_text_at_pointer(format!("x {x}, y {y}: {k} {}", paleta::NAZWY[k as usize]));
        }

        let (lewy, prawy) = ui.input(|i| (i.pointer.button_down(PointerButton::Primary), i.pointer.button_down(PointerButton::Secondary)));
        if !lewy && !prawy {
            self.kreska = false;
            return;
        }
        if !odp.is_pointer_button_down_on() {
            return;
        }
        let Some((x, y)) = pod_kursorem else { return };
        let ktory = if lewy { 0 } else { 1 };
        let kolor = self.kolory[ktory];
        let poczatek = !self.kreska;
        self.kreska = true;
        match self.narzedzie {
            Narzedzie::Olowek => {
                if g.punkt(x, y) != kolor {
                    let p = if poczatek { z.zmien() } else { z.dalej() };
                    p.grafiki[self.wybrana].ustaw(x, y, kolor);
                }
            }
            Narzedzie::Wypelnianie if poczatek && g.punkt(x, y) != kolor => {
                z.zmien().grafiki[self.wybrana].wypelnij(x, y, kolor);
            }
            Narzedzie::Pipeta if poczatek => self.kolory[ktory] = g.punkt(x, y),
            _ => {}
        }
    }
}
