//! Suivi de l'ISS : globe 3D, position en direct et prochains passages.

mod app;
mod camera;
#[cfg(feature = "essai")]
mod essai;
mod maillage;
mod orbite;
mod reglages;
mod rendu;
mod reseau;
mod satellites;
mod theme;

use eframe::egui;

fn options(multi_echantillons: u16) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Suivi de l'ISS")
            .with_app_id("iss-tracker")
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([860.0, 600.0])
            .with_decorations(false)
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/iss-tracker-256.png"))
                    .unwrap_or_default(),
            ),
        depth_buffer: 24,
        multisampling: multi_echantillons,
        ..Default::default()
    }
}

fn main() -> eframe::Result {
    let lancer = |n| {
        eframe::run_native(
            "iss-tracker",
            options(n),
            Box::new(|cc| Ok(Box::new(app::App::nouvelle(cc)))),
        )
    };
    // Certaines cartes graphiques refusent le lissage des bords : on réessaie sans.
    lancer(4).or_else(|e| {
        eprintln!("Lissage indisponible ({e}), nouvel essai sans.");
        lancer(0)
    })
}
