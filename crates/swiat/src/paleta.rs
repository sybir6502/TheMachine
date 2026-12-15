//! Kolory Maszyny i rysowanie grafik w oknie edytora.

use eframe::egui::{Color32, Painter, Pos2, Rect, Vec2};
use maszyna_core::devices::video::PALETTE_RGB;

use crate::projekt::Grafika;

pub const NAZWY: [&str; 16] = [
    "czarny", "granatowy", "zielony", "morski", "czerwony", "fioletowy", "brązowy", "jasnoszary",
    "ciemnoszary", "niebieski", "jasnozielony", "błękitny", "jasnoczerwony", "różowy", "żółty", "biały",
];

pub fn kolor(k: u8) -> Color32 {
    let rgb = PALETTE_RGB[(k & 15) as usize];
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Rysuje grafikę od punktu `lewy_gorny`; jeden punkt Maszyny ma `punkt` pikseli ekranu
/// (szerokość jest dwa razy większa niż wysokość, jak w trybie 160×200).
/// Kolor przezroczysty pokazuje szachownica, chyba że `tlo` podaje kolor pod spodem.
pub fn rysuj(p: &Painter, g: &Grafika, lewy_gorny: Pos2, punkt: Vec2, tlo: Option<u8>) {
    rysuj_ex(p, g, lewy_gorny, punkt, tlo, false);
}

/// Grafika na tle (kolor przezroczysty pominięty), opcjonalnie odbita w poziomie.
pub fn rysuj_odbite(p: &Painter, g: &Grafika, lewy_gorny: Pos2, punkt: Vec2, odbij: bool) {
    for (y, wiersz) in g.wiersze.iter().enumerate() {
        for (x, &k) in wiersz.iter().enumerate() {
            if g.przezroczysty == Some(k) {
                continue;
            }
            let x = if odbij { g.szer() - 1 - x } else { x };
            let r = Rect::from_min_size(lewy_gorny + Vec2::new(x as f32 * punkt.x, y as f32 * punkt.y), punkt);
            p.rect_filled(r, 0.0, kolor(k));
        }
    }
}

fn rysuj_ex(p: &Painter, g: &Grafika, lewy_gorny: Pos2, punkt: Vec2, tlo: Option<u8>, odbij: bool) {
    for (y, wiersz) in g.wiersze.iter().enumerate() {
        for (x, &k) in wiersz.iter().enumerate() {
            let x = if odbij { g.szer() - 1 - x } else { x };
            let r = Rect::from_min_size(lewy_gorny + Vec2::new(x as f32 * punkt.x, y as f32 * punkt.y), punkt);
            if g.przezroczysty == Some(k) {
                match tlo {
                    Some(t) => {
                        p.rect_filled(r, 0.0, kolor(t));
                    }
                    None => szachownica(p, r),
                }
            } else {
                p.rect_filled(r, 0.0, kolor(k));
            }
        }
    }
}

fn szachownica(p: &Painter, r: Rect) {
    let (jasny, ciemny) = (Color32::from_gray(110), Color32::from_gray(70));
    p.rect_filled(r, 0.0, ciemny);
    let pol = r.size() / 2.0;
    p.rect_filled(Rect::from_min_size(r.min, pol), 0.0, jasny);
    p.rect_filled(Rect::from_min_size(r.min + pol, pol), 0.0, jasny);
}
