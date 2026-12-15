//! Okno edytora: zakładki, plik projektu, cofanie zmian.

use std::path::PathBuf;

use eframe::egui::{self, Key, Modifiers, ViewportCommand};

use crate::{grafika, mapa, postacie};
use crate::projekt::Projekt;

/// Ile kroków wstecz pamięta cofanie.
const HISTORIA_MAX: usize = 200;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Zakladka {
    Grafika,
    Mapa,
    Obiekty,
    Postacie,
}

/// Dostęp modułów edytora do projektu: każda zmiana trafia do historii cofania.
pub struct Zmiany<'a> {
    projekt: &'a mut Projekt,
    cofnij: &'a mut Vec<Projekt>,
    ponow: &'a mut Vec<Projekt>,
    zmieniony: &'a mut bool,
}

impl Zmiany<'_> {
    pub fn projekt(&self) -> &Projekt {
        self.projekt
    }

    /// Początek nowej zmiany: zapamiętuje stan sprzed niej, żeby dało się ją cofnąć.
    pub fn zmien(&mut self) -> &mut Projekt {
        self.cofnij.push(self.projekt.clone());
        if self.cofnij.len() > HISTORIA_MAX {
            self.cofnij.remove(0);
        }
        self.ponow.clear();
        *self.zmieniony = true;
        self.projekt
    }

    /// Ciąg dalszy zmiany rozpoczętej przez [`Zmiany::zmien`] (np. kolejne punkty
    /// jednej kreski), bez nowego kroku w historii.
    pub fn dalej(&mut self) -> &mut Projekt {
        *self.zmieniony = true;
        self.projekt
    }
}

pub struct Aplikacja {
    sciezka: PathBuf,
    projekt: Projekt,
    zmieniony: bool,
    cofnij: Vec<Projekt>,
    ponow: Vec<Projekt>,
    zakladka: Zakladka,
    grafika: grafika::Edytor,
    mapa: mapa::Edytor,
    postacie: postacie::Edytor,
    komunikat: String,
    pytanie_o_zapis: bool,
    mozna_zamknac: bool,
}

impl Aplikacja {
    pub fn otworz(sciezka: PathBuf) -> Result<Aplikacja, String> {
        let (projekt, komunikat) = if sciezka.exists() {
            (Projekt::wczytaj(&sciezka)?, format!("Wczytano {}", sciezka.display()))
        } else {
            (Projekt::default(), format!("Nowy projekt; Ctrl+S zapisze go w {}", sciezka.display()))
        };
        Ok(Aplikacja {
            sciezka,
            projekt,
            zmieniony: false,
            cofnij: Vec::new(),
            ponow: Vec::new(),
            zakladka: Zakladka::Grafika,
            grafika: grafika::Edytor::default(),
            mapa: mapa::Edytor::default(),
            postacie: postacie::Edytor::default(),
            komunikat,
            pytanie_o_zapis: false,
            mozna_zamknac: false,
        })
    }

    fn zapisz(&mut self) -> bool {
        match self.projekt.zapisz(&self.sciezka) {
            Ok(()) => {
                self.zmieniony = false;
                self.komunikat = format!("Zapisano {}", self.sciezka.display());
                true
            }
            Err(e) => {
                self.komunikat = e;
                false
            }
        }
    }

    fn cofnij(&mut self) {
        if let Some(p) = self.cofnij.pop() {
            self.ponow.push(std::mem::replace(&mut self.projekt, p));
            self.zmieniony = true;
        }
    }

    fn ponow(&mut self) {
        if let Some(p) = self.ponow.pop() {
            self.cofnij.push(std::mem::replace(&mut self.projekt, p));
            self.zmieniony = true;
        }
    }

    fn skroty(&mut self, ctx: &egui::Context) {
        let ctrl_shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let (zapis, ponow, cofnij) = ctx.input_mut(|i| {
            let zapis = i.consume_key(Modifiers::COMMAND, Key::S);
            let ponow = i.consume_key(ctrl_shift, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y);
            let cofnij = i.consume_key(Modifiers::COMMAND, Key::Z);
            (zapis, ponow, cofnij)
        });
        if zapis {
            self.zapisz();
        }
        if ponow {
            self.ponow();
        } else if cofnij {
            self.cofnij();
        }
    }

    /// Przy zamykaniu okna z niezapisanymi zmianami pyta, co z nimi zrobić.
    fn zamykanie(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.zmieniony && !self.mozna_zamknac {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pytanie_o_zapis = true;
        }
        if !self.pytanie_o_zapis {
            return;
        }
        egui::Window::new("Niezapisane zmiany")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!("Zapisać zmiany w {}?", self.sciezka.display()));
                ui.horizontal(|ui| {
                    let mut zamknij = false;
                    if ui.button("Zapisz i zakończ").clicked() && self.zapisz() {
                        zamknij = true;
                    }
                    if ui.button("Zakończ bez zapisu").clicked() {
                        zamknij = true;
                    }
                    if ui.button("Anuluj").clicked() {
                        self.pytanie_o_zapis = false;
                    }
                    if zamknij {
                        self.mozna_zamknac = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                });
            });
    }
}

impl eframe::App for Aplikacja {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.skroty(&ctx);

        let tytul = format!(
            "swiat – {}{}",
            self.sciezka.display(),
            if self.zmieniony { " *" } else { "" }
        );
        ctx.send_viewport_cmd(ViewportCommand::Title(tytul));

        egui::Panel::top("zakladki").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(&self.projekt.nazwa);
                ui.separator();
                for (z, nazwa) in [
                    (Zakladka::Grafika, "Grafika"),
                    (Zakladka::Mapa, "Mapa"),
                    (Zakladka::Obiekty, "Obiekty"),
                    (Zakladka::Postacie, "Postacie"),
                ] {
                    ui.selectable_value(&mut self.zakladka, z, nazwa);
                }
                ui.separator();
                if ui.button("Zapisz").on_hover_text("Ctrl+S").clicked() {
                    self.zapisz();
                }
                let cofnij = ui.add_enabled(!self.cofnij.is_empty(), egui::Button::new("Cofnij"));
                if cofnij.on_hover_text("Ctrl+Z").clicked() {
                    self.cofnij();
                }
                let ponow = ui.add_enabled(!self.ponow.is_empty(), egui::Button::new("Ponów"));
                if ponow.on_hover_text("Ctrl+Y").clicked() {
                    self.ponow();
                }
            });
        });

        egui::Panel::bottom("stan").show(ui, |ui| {
            ui.label(&self.komunikat);
        });

        let mut zmiany = Zmiany {
            projekt: &mut self.projekt,
            cofnij: &mut self.cofnij,
            ponow: &mut self.ponow,
            zmieniony: &mut self.zmieniony,
        };
        match self.zakladka {
            Zakladka::Grafika => self.grafika.ui(ui, &mut zmiany),
            Zakladka::Mapa => self.mapa.ui(ui, &mut zmiany),
            Zakladka::Postacie => self.postacie.ui(ui, &mut zmiany),
            Zakladka::Obiekty => {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.centered_and_justified(|ui| {
                        ui.heading("Ta zakładka powstanie w kolejnym etapie.");
                    });
                });
            }
        }

        self.zamykanie(&ctx);
    }
}
