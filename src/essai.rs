//! Vérifications : rejoue des gestes scriptés et prend des captures.
//!
//! ISS_SCENARIO="2 clic 100 40; 3 capture /tmp/a.png; 4 glisse 500 300 700 300; 5 fin"
//! Chaque étape : instant en secondes, puis action.

use eframe::egui::{self, Event, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, pos2, vec2};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

enum Geste {
    Evenement(Event),
    Capture(String),
    Fin,
}

pub struct Essai {
    debut: Instant,
    etapes: VecDeque<(f32, Vec<String>)>,
    file: VecDeque<Geste>,
}

fn appui(p: Pos2, enfonce: bool) -> Geste {
    Geste::Evenement(Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed: enfonce,
        modifiers: Modifiers::NONE,
    })
}

fn vers(p: Pos2) -> Geste {
    Geste::Evenement(Event::PointerMoved(p))
}

impl Essai {
    pub fn depuis_environnement() -> Essai {
        let texte = std::env::var("ISS_SCENARIO").unwrap_or_default();
        let etapes = texte
            .split(';')
            .filter_map(|e| {
                let mots: Vec<String> = e.split_whitespace().map(str::to_owned).collect();
                Some((mots.first()?.parse().ok()?, mots[1..].to_vec()))
            })
            .collect();
        Essai { debut: Instant::now(), etapes, file: VecDeque::new() }
    }

    fn preparer(&mut self, mots: &[String]) {
        let n = |i: usize| mots[i].parse::<f32>().expect("nombre");
        match mots[0].as_str() {
            "clic" => {
                let p = pos2(n(1), n(2));
                self.file.extend([vers(p), vers(p), appui(p, true), appui(p, false), vers(p)]);
            }
            "survol" => self.file.push_back(vers(pos2(n(1), n(2)))),
            "glisse" => {
                let (a, b) = (pos2(n(1), n(2)), pos2(n(3), n(4)));
                self.file.extend([vers(a), vers(a), appui(a, true)]);
                for i in 1..=20 {
                    self.file.push_back(vers(a + (b - a) * (i as f32 / 20.0)));
                }
                self.file.push_back(appui(b, false));
            }
            "roulette" => {
                let p = pos2(n(1), n(2));
                self.file.push_back(vers(p));
                for _ in 0..10 {
                    self.file.push_back(Geste::Evenement(Event::MouseWheel {
                        unit: MouseWheelUnit::Point,
                        delta: vec2(0.0, n(3)),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                        modifiers: Modifiers::NONE,
                    }));
                }
            }
            "texte" => {
                self.file.push_back(Geste::Evenement(Event::Text(mots[1].clone())));
            }
            "capture" => self.file.push_back(Geste::Capture(mots[1].clone())),
            "fin" => self.file.push_back(Geste::Fin),
            autre => panic!("action inconnue : {autre}"),
        }
    }

    /// Un geste par image, comme une vraie souris.
    pub fn injecter(&mut self, ctx: &egui::Context, entree: &mut RawInput) {
        let t = self.debut.elapsed().as_secs_f32();
        while self.etapes.front().is_some_and(|e| e.0 <= t) {
            if let Some((_, mots)) = self.etapes.pop_front() {
                self.preparer(&mots);
            }
        }
        match self.file.pop_front() {
            Some(Geste::Evenement(e)) => entree.events.push(e),
            Some(Geste::Capture(chemin)) => {
                let rappel = egui::ScreenshotCallback::new(move |img: Arc<egui::ColorImage>| {
                    let octets: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                    let [l, h] = img.size;
                    image::save_buffer(&chemin, &octets, l as u32, h as u32, image::ColorType::Rgba8)
                        .expect("capture");
                });
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(rappel));
            }
            Some(Geste::Fin) => std::process::exit(0),
            None => {}
        }
        if !self.etapes.is_empty() || !self.file.is_empty() {
            ctx.request_repaint();
        }
    }
}
