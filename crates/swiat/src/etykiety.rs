//! Edycja etykiet: właściwości dla gry przypisane grafikom, postaciom, ekranom i mapom.

use eframe::egui::{self, Color32};

/// Porządkuje etykietę: małe litery, pojedyncze spacje.
pub fn normalizuj(e: &str) -> String {
    e.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Lista etykiet jako „żetony” z ✖, pole do wpisania nowej i podpowiedzi
/// z etykiet już użytych w projekcie. `nowa` to tekst wpisywany w polu
/// (przechowywany przez wywołującego między klatkami).
pub fn edytor(ui: &mut egui::Ui, id: &str, etykiety: &mut Vec<String>, nowa: &mut String, znane: &[String]) {
    ui.horizontal_wrapped(|ui| {
        ui.label("etykiety:");
        let mut usun = None;
        for (i, e) in etykiety.iter().enumerate() {
            let zeton = egui::Button::new(egui::RichText::new(format!("{e} ✖")).color(Color32::BLACK))
                .fill(Color32::from_rgb(170, 200, 255))
                .small();
            if ui.add(zeton).on_hover_text("usuń etykietę").clicked() {
                usun = Some(i);
            }
        }
        if let Some(i) = usun {
            etykiety.remove(i);
        }
        if etykiety.is_empty() {
            ui.weak("(brak)");
        }
    });
    let mut dodaj = None;
    ui.horizontal(|ui| {
        let pole = ui.add(egui::TextEdit::singleline(nowa).hint_text("nowa etykieta").desired_width(120.0));
        if pole.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            dodaj = Some(nowa.clone());
            pole.request_focus();
        }
        if ui.button("Dodaj").clicked() {
            dodaj = Some(nowa.clone());
        }
        let podpowiedzi: Vec<&String> = znane.iter().filter(|z| !etykiety.contains(z)).collect();
        if !podpowiedzi.is_empty() {
            egui::ComboBox::from_id_salt((id, "znane")).selected_text("użyte…").width(90.0).show_ui(ui, |ui| {
                for z in podpowiedzi {
                    if ui.selectable_label(false, z).clicked() {
                        dodaj = Some(z.clone());
                    }
                }
            });
        }
    });
    if let Some(e) = dodaj.map(|e| normalizuj(&e)).filter(|e| !e.is_empty()) {
        if !etykiety.contains(&e) {
            etykiety.push(e);
        }
        nowa.clear();
    }
}

/// Wybór etykiety do filtrowania listy; `None` = wszystkie.
pub fn filtr(ui: &mut egui::Ui, id: &str, wybrana: &mut Option<String>, znane: &[String]) {
    if znane.is_empty() {
        *wybrana = None;
        return;
    }
    ui.horizontal(|ui| {
        ui.label("filtr:");
        egui::ComboBox::from_id_salt((id, "filtr"))
            .selected_text(wybrana.clone().unwrap_or_else(|| "(wszystkie)".into()))
            .show_ui(ui, |ui| {
                ui.selectable_value(wybrana, None, "(wszystkie)");
                for z in znane {
                    ui.selectable_value(wybrana, Some(z.clone()), z);
                }
            });
    });
}

/// Czy rzecz o etykietach `etykiety` przechodzi przez filtr.
pub fn pasuje(filtr: &Option<String>, etykiety: &[String]) -> bool {
    filtr.as_ref().is_none_or(|f| etykiety.contains(f))
}

#[cfg(test)]
mod tests {
    #[test]
    fn normalizacja() {
        assert_eq!(super::normalizuj("  Boi  się   Czarów "), "boi się czarów");
    }
}
