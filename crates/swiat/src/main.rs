//! `swiat` – edytor świata gry dla Maszyny.
//!
//! ```text
//! swiat [plik.swiat]
//! ```
//!
//! Bez argumentu edytor otwiera (lub tworzy przy pierwszym zapisie) `swiat.swiat`
//! w bieżącym katalogu.

mod app;
mod ekran;
mod etykiety;
mod grafika;
mod mapa;
mod paleta;
mod postac;
mod postacie;
mod projekt;

use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let sciezka = std::env::args_os().nth(1).map(PathBuf::from).unwrap_or_else(|| "swiat.swiat".into());
    if sciezka.to_str().is_some_and(|s| s == "-h" || s == "--help") {
        println!("swiat [plik.swiat]  – edytor świata gry dla Maszyny");
        return Ok(());
    }
    let aplikacja = match app::Aplikacja::otworz(sciezka) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("swiat: {e}");
            std::process::exit(1);
        }
    };
    let opcje = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native("swiat", opcje, Box::new(|_| Ok(Box::new(aplikacja))))
}
