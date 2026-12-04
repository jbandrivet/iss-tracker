//! La fenêtre principale.

use crate::camera::{Camera, Cible};
use crate::orbite::{self, Passage, Position, R_TERRE, Tle, rayon_sol};
use crate::reglages::{self, Reglages};
use crate::rendu::{self, Image3d, PoseIss, Scene, Texture};
use crate::reseau::{Direct, Message, Reseau};
use crate::satellites::{self, SATELLITES, Satellite};
use crate::theme::{self, BORD, FOND, FOND_SOMBRE, ORANGE_FONCE, ROUGE, TEXTE, TEXTE_DOUX, VERT};
use chrono::{DateTime, Datelike, Local, TimeDelta, Timelike, Utc};
use eframe::egui::{self, Align, Color32, Frame, Layout, Margin, RichText, Sense, Stroke, Ui, pos2, vec2};
use eframe::{egui_glow, glow};
use glam::{Mat4, Vec3};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Au-delà de cet âge, les TLE ne donnent plus une position fiable.
const AGE_TLE_MAX: f64 = 7.0;
const DIRECT_FRAIS: Duration = Duration::from_secs(5);
const ECHELLE_PERSONNAGE: f32 = 0.2;

#[derive(Clone, Copy)]
enum Genre {
    Info,
    Reussite,
    Alerte,
    Erreur,
}

struct Ligne {
    heure: String,
    texte: String,
    genre: Genre,
}

#[derive(PartialEq)]
enum Dialogue {
    Aucun,
    Position,
    APropos,
}

struct Icones {
    appli16: egui::TextureHandle,
    appli64: egui::TextureHandle,
    iss: egui::TextureHandle,
    moi: egui::TextureHandle,
    terre: egui::TextureHandle,
    actualiser: egui::TextureHandle,
    position: egui::TextureHandle,
    quitter: egui::TextureHandle,
}

fn charger_icone(ctx: &egui::Context, nom: &str, octets: &[u8]) -> egui::TextureHandle {
    let image = image::load_from_memory(octets).expect("icône embarquée").to_rgba8();
    let taille = [image.width() as usize, image.height() as usize];
    let couleur = egui::ColorImage::from_rgba_unmultiplied(taille, &image);
    ctx.load_texture(nom, couleur, egui::TextureOptions::LINEAR)
}

fn decoder_textures(ctx: egui::Context) -> Receiver<Texture> {
    let (envoi, reception) = mpsc::channel();
    std::thread::spawn(move || {
        let sources: [(usize, &[u8]); 4] = [
            (rendu::TEX_JOUR, include_bytes!("../assets/textures/terre_jour.jpg")),
            (rendu::TEX_RELIEF, include_bytes!("../assets/textures/terre_relief.png")),
            (rendu::TEX_NUAGES, include_bytes!("../assets/textures/nuages.jpg")),
            (rendu::TEX_NUIT, include_bytes!("../assets/textures/terre_nuit.jpg")),
        ];
        for (rang, octets) in sources {
            let Ok(image) = image::load_from_memory(octets) else { continue };
            let image = image.to_rgb8();
            let texture = Texture {
                rang,
                largeur: image.width() as i32,
                hauteur: image.height() as i32,
                pixels: image.into_raw(),
            };
            if envoi.send(texture).is_err() {
                return;
            }
            ctx.request_repaint();
        }
    });
    reception
}

pub struct App {
    reseau: Reseau,
    reglages: Reglages,
    /// Rang du satellite suivi dans `SATELLITES`.
    choix: usize,
    /// TLE de chaque satellite et leur provenance, dans l'ordre de `SATELLITES`.
    tles: Vec<Tle>,
    origines: Vec<String>,
    direct: Option<(Direct, Instant)>,
    passage: Option<Passage>,
    passage_cherche: bool,
    recherche_en_cours: bool,
    /// Pour chaque satellite : vrai une fois la réponse du premier téléchargement reçue.
    tle_recus: Vec<bool>,
    journal: Vec<Ligne>,
    camera: Camera,
    scene: Option<Arc<Mutex<Scene>>>,
    textures: Receiver<Texture>,
    icones: Icones,
    dialogue: Dialogue,
    champ_lat: String,
    champ_lon: String,
    champ_erreur: Option<String>,
    /// Ville trouvée par la connexion, tant que les champs n'ont pas été retouchés.
    champ_ville: String,
    copie_faite: Option<Instant>,
    dernier_temps: Instant,
    depart: Instant,
    #[cfg(feature = "essai")]
    essai: crate::essai::Essai,
}

fn sur_globe(lat: f64, lon: f64, altitude: f64) -> Vec3 {
    let (la, lo) = (lat.to_radians(), lon.to_radians());
    let r = 1.0 + altitude / R_TERRE;
    Vec3::new(
        (r * la.cos() * lo.cos()) as f32,
        (r * la.cos() * lo.sin()) as f32,
        (r * la.sin()) as f32,
    )
}

fn nombre(valeur: f64, decimales: usize) -> String {
    format!("{valeur:.decimales$}").replace('.', ",")
}

fn entier_espace(valeur: f64) -> String {
    let brut = format!("{:.0}", valeur.abs());
    let mut sortie = String::new();
    for (i, c) in brut.chars().enumerate() {
        if i > 0 && (brut.len() - i) % 3 == 0 {
            sortie.push('\u{202f}');
        }
        sortie.push(c);
    }
    sortie
}

fn latitude(v: f64) -> String {
    format!("{}° {}", nombre(v.abs(), 4), if v >= 0.0 { "N" } else { "S" })
}

fn longitude(v: f64) -> String {
    format!("{}° {}", nombre(v.abs(), 4), if v >= 0.0 { "E" } else { "O" })
}

fn date_courte(t: DateTime<Utc>) -> String {
    const MOIS: [&str; 12] = [
        "janv.", "févr.", "mars", "avril", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc.",
    ];
    let l = t.with_timezone(&Local);
    format!("{} {} à {:02}:{:02}", l.day(), MOIS[l.month0() as usize], l.hour(), l.minute())
}

fn compte_a_rebours(d: TimeDelta) -> String {
    let s = d.num_seconds().max(0);
    let (j, h, m, s) = (s / 86400, s / 3600 % 24, s / 60 % 60, s % 60);
    if j > 0 {
        format!("{j} j {h:02} h {m:02} min {s:02} s")
    } else {
        format!("{h:02} h {m:02} min {s:02} s")
    }
}

impl App {
    pub fn nouvelle(cc: &eframe::CreationContext<'_>) -> App {
        theme::appliquer(&cc.egui_ctx);
        let ctx = &cc.egui_ctx;
        macro_rules! icone {
            ($nom:literal) => {
                charger_icone(ctx, $nom, include_bytes!(concat!("../assets/icons/", $nom, ".png")))
            };
        }
        let icones = Icones {
            appli16: icone!("iss-tracker-32"),
            appli64: icone!("iss-tracker-128"),
            iss: icone!("iss-tracker-48"),
            moi: icone!("moi"),
            terre: icone!("terre"),
            actualiser: icone!("actualiser"),
            position: icone!("position"),
            quitter: icone!("quitter"),
        };

        let reglages = Reglages::charger();
        // Avant le premier téléchargement, on part de la dernière copie enregistrée.
        let (tles, origines) = SATELLITES
            .iter()
            .map(|s| match reglages::tle_local(s.cle).and_then(|t| Tle::lire(&t, s.norad, s.nom)) {
                Some(t) => (t, "copie locale".to_owned()),
                None => (
                    Tle::lire(s.tle_secours, s.norad, s.nom).expect("TLE de secours valide"),
                    "copie de secours".to_owned(),
                ),
            })
            .unzip();

        let mut app = App {
            reseau: Reseau::demarrer(ctx.clone()),
            choix: satellites::rang(&reglages.satellite),
            tles,
            origines,
            direct: None,
            passage: None,
            passage_cherche: false,
            recherche_en_cours: false,
            tle_recus: vec![false; SATELLITES.len()],
            journal: Vec::new(),
            camera: Camera::nouvelle(),
            scene: None,
            textures: decoder_textures(ctx.clone()),
            icones,
            dialogue: Dialogue::Aucun,
            champ_lat: String::new(),
            champ_lon: String::new(),
            champ_erreur: None,
            champ_ville: String::new(),
            copie_faite: None,
            dernier_temps: Instant::now(),
            depart: Instant::now(),
            #[cfg(feature = "essai")]
            essai: crate::essai::Essai::depuis_environnement(),
            reglages,
        };
        app.noter("Démarrage : chargement des éléments d'orbite (TLE)…", Genre::Info);

        match cc.gl.as_ref().map(|gl| Scene::nouvelle(gl)) {
            Some(Ok(scene)) => app.scene = Some(Arc::new(Mutex::new(scene))),
            Some(Err(e)) => app.noter(&format!("Affichage 3D impossible : {e}"), Genre::Erreur),
            None => app.noter("Affichage 3D impossible : pas d'OpenGL.", Genre::Erreur),
        }

        if !app.reglages.lieu_connu {
            app.reseau.chercher_lieu();
        }
        app.reseau.chercher_maj();
        app.aller_vers_moi();
        app
    }

    fn sat(&self) -> &'static Satellite {
        &SATELLITES[self.choix]
    }

    fn tle(&self) -> &Tle {
        &self.tles[self.choix]
    }

    fn choisir(&mut self, rang: usize) {
        if rang == self.choix {
            return;
        }
        self.choix = rang;
        self.reglages.satellite = self.sat().cle.to_owned();
        self.reglages.enregistrer();
        self.passage = None;
        self.passage_cherche = false;
        self.noter(&format!("Satellite suivi : {}.", self.sat().titre), Genre::Info);
        self.aller_vers_iss();
    }

    fn noter(&mut self, texte: &str, genre: Genre) {
        let l = Local::now();
        self.journal.push(Ligne {
            heure: format!("{:02}:{:02}:{:02}", l.hour(), l.minute(), l.second()),
            texte: texte.to_owned(),
            genre,
        });
        if self.journal.len() > 500 {
            self.journal.remove(0);
        }
    }

    fn aller_vers_iss(&mut self) {
        self.camera.viser(Cible::Iss, -1.57, 1.15, 0.45);
    }

    fn aller_vers_moi(&mut self) {
        self.camera.viser(Cible::Moi, -1.57, 1.1, 0.75);
    }

    fn aller_vers_terre(&mut self) {
        let az = self.reglages.lon.to_radians() as f32;
        let el = self.reglages.lat.to_radians() as f32 * 0.6;
        self.camera.viser(Cible::Terre, az, el, 3.2);
    }

    fn changer_lieu(&mut self, lat: f64, lon: f64, ville: String) {
        self.reglages.lieu_connu = true;
        self.reglages.lat = lat;
        self.reglages.lon = lon;
        self.reglages.ville = ville;
        self.reglages.enregistrer();
        self.passage = None;
        self.passage_cherche = false;
    }

    fn lire_messages(&mut self) {
        while let Ok(message) = self.reseau.reception.try_recv() {
            match message {
                Message::Direct(d) => self.direct = Some((d, Instant::now())),
                Message::Tle { rang, texte, source } => self.recevoir_tle(rang, &texte, source),
                Message::TleEchec { rang, erreur } => {
                    self.tle_recus[rang] = true;
                    let nom = SATELLITES[rang].designation;
                    let age = nombre(self.tles[rang].age_jours(Utc::now()), 1);
                    self.noter(&format!("TLE de {nom} non téléchargés ({erreur})."), Genre::Erreur);
                    self.noter(
                        &format!("Calcul de la position de {nom} avec la {} (âge : {age} jours).", self.origines[rang]),
                        Genre::Alerte,
                    );
                }
                Message::Lieu { lat, lon, ville } => {
                    if self.dialogue == Dialogue::Position {
                        self.champ_lat = nombre(lat, 4);
                        self.champ_lon = nombre(lon, 4);
                        self.champ_ville = ville;
                    } else {
                        self.noter(
                            &format!("Position estimée d'après la connexion Internet : {ville}."),
                            Genre::Reussite,
                        );
                        self.changer_lieu(lat, lon, ville);
                        self.aller_vers_moi();
                    }
                }
                Message::LieuEchec(e) => {
                    self.noter(
                        &format!("Position non trouvée ({e}). Utilisez le bouton « Ma position »."),
                        Genre::Alerte,
                    );
                }
                Message::Passage { rang, passage } => self.recevoir_passage(rang, passage),
                Message::MajInstallee(v) => self.noter(
                    &format!("Version {v} installée : elle servira au prochain lancement."),
                    Genre::Reussite,
                ),
                Message::MajNonInstallee { version, raison } => self.noter(
                    &format!("Version {version} disponible, mais pas installée ({raison})."),
                    Genre::Alerte,
                ),
            }
        }
    }

    fn recevoir_tle(&mut self, rang: usize, texte: &str, source: &str) {
        self.tle_recus[rang] = true;
        let sat = &SATELLITES[rang];
        let Some(tle) = Tle::lire(texte, sat.norad, sat.nom) else { return };
        self.noter(
            &format!("TLE de {} chargés depuis {source} (du {}).", sat.designation, date_courte(tle.epoque)),
            Genre::Reussite,
        );
        reglages::garder_tle(sat.cle, &tle.texte);
        self.tles[rang] = tle;
        self.origines[rang] = source.to_owned();
        if rang == self.choix {
            self.passage_cherche = false;
        }
    }

    fn recevoir_passage(&mut self, rang: usize, p: Option<Passage>) {
        self.recherche_en_cours = false;
        // Réponse pour un satellite qu'on ne suit plus : la recherche repartira pour le bon.
        if rang != self.choix {
            return;
        }
        let de = self.sat().designation;
        match &p {
            Some(p) => {
                let texte = format!(
                    "Prochain passage de {de} : {} (hauteur maximale {}°).",
                    date_courte(p.debut),
                    nombre(p.hauteur_max, 0)
                );
                self.noter(&texte, Genre::Reussite);
            }
            None => self.noter(
                &format!("Aucun passage de {de} au-dessus de l'horizon sur les 10 prochains jours."),
                Genre::Alerte,
            ),
        }
        self.passage = p;
    }

    fn surveiller_passage(&mut self, maintenant: DateTime<Utc>) {
        if self.passage.is_some_and(|p| maintenant > p.fin) {
            self.passage = None;
            self.passage_cherche = false;
        }
        // On attend la réponse du téléchargement pour ne pas calculer sur de vieux TLE.
        if !self.passage_cherche && !self.recherche_en_cours && self.tle_recus[self.choix] {
            self.passage_cherche = true;
            self.recherche_en_cours = true;
            self.noter(&format!("Recherche du prochain passage de {} sur 10 jours…", self.sat().designation), Genre::Info);
            self.reseau.chercher_passage(self.choix, self.tle().texte.clone(), self.reglages.lat, self.reglages.lon);
        }
    }

    /// Position en direct venue d'Internet : elle n'existe que pour l'ISS.
    fn direct_frais(&self) -> Option<Direct> {
        if self.sat().norad != satellites::ISS.norad {
            return None;
        }
        self.direct.filter(|(_, t)| t.elapsed() < DIRECT_FRAIS).map(|(d, _)| d)
    }

    /// Position utilisée pour la scène : calcul local si les TLE sont récents, sinon flux direct.
    fn position_iss(&self, t: DateTime<Utc>) -> Option<Position> {
        let calcul = self.tle().position(t);
        if self.tle().age_jours(t) <= AGE_TLE_MAX {
            return calcul;
        }
        match self.direct_frais() {
            Some(d) => {
                let v = sur_globe(d.lat, d.lon, d.alt) * R_TERRE as f32;
                let ecef = [v.x as f64, v.y as f64, v.z as f64];
                Some(Position { lat: d.lat, lon: d.lon, alt: d.alt, vitesse_kmh: d.vitesse_kmh, ecef })
            }
            None => calcul,
        }
    }

    fn pose_iss(&self, p: &Position, t: DateTime<Utc>, soleil: Vec3) -> PoseIss {
        let position = sur_globe(p.lat, p.lon, p.alt);
        let haut = position.normalize();
        let suivante = self.tle().position(t + TimeDelta::seconds(5));
        let marche = suivante
            .map(|s| sur_globe(s.lat, s.lon, s.alt) - position)
            .and_then(|d| (d - haut * d.dot(haut)).try_normalize())
            .or_else(|| Vec3::Z.cross(haut).try_normalize())
            .unwrap_or(Vec3::X);
        let cote = haut.cross(marche);
        let s = self.sat().echelle;
        let corps = Mat4::from_cols(
            (marche * s).extend(0.0),
            (cote * s).extend(0.0),
            (haut * s).extend(0.0),
            position.extend(1.0),
        );
        // Les panneaux pivotent autour de la poutre pour regarder le Soleil.
        let angle = soleil.dot(marche).atan2(soleil.dot(haut));
        PoseIss {
            modele: self.choix,
            position,
            corps,
            panneaux: corps * Mat4::from_rotation_y(angle),
            angle_sol: (rayon_sol(p.alt) / R_TERRE) as f32,
        }
    }

    fn matrice_observateur(&self) -> Mat4 {
        let p = sur_globe(self.reglages.lat, self.reglages.lon, 0.0);
        let haut = p.normalize();
        let est = Vec3::Z.cross(haut).try_normalize().unwrap_or(Vec3::X);
        let nord = haut.cross(est);
        let s = ECHELLE_PERSONNAGE;
        Mat4::from_cols((est * s).extend(0.0), (nord * s).extend(0.0), (haut * s).extend(0.0), (p * 1.001).extend(1.0))
    }

    /// Un tour complet, un point toutes les 30 secondes.
    fn orbite_a_venir(&self, t: DateTime<Utc>) -> Vec<Vec3> {
        let points = (self.tle().periode_minutes() * 2.0).round() as i64;
        (0..=points)
            .filter_map(|i| self.tle().position(t + TimeDelta::seconds(i * 30)))
            .map(|p| sur_globe(p.lat, p.lon, p.alt))
            .collect()
    }

    fn copier_journal(&mut self, ctx: &egui::Context) {
        let texte: Vec<String> = self.journal.iter().map(|l| format!("[{}] {}", l.heure, l.texte)).collect();
        ctx.copy_text(texte.join("\n"));
        self.copie_faite = Some(Instant::now());
    }

    fn ouvrir_position(&mut self) {
        self.champ_lat = nombre(self.reglages.lat, 4);
        self.champ_lon = nombre(self.reglages.lon, 4);
        self.champ_erreur = None;
        self.champ_ville = self.reglages.ville.clone();
        self.dialogue = Dialogue::Position;
    }

    fn afficher_menus(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Fichier", |ui| {
                if theme::entree_menu(ui, "Ma position…", None).clicked() {
                    self.ouvrir_position();
                    ui.close();
                }
                ui.separator();
                if theme::entree_menu(ui, "Quitter", None).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Édition", |ui| {
                if theme::entree_menu(ui, "Copier le journal", None).clicked() {
                    self.copier_journal(&ctx);
                    ui.close();
                }
            });
            ui.menu_button("Affichage", |ui| {
                if theme::entree_menu(ui, &format!("Centrer sur {}", self.sat().designation), None).clicked() {
                    self.aller_vers_iss();
                    ui.close();
                }
                if theme::entree_menu(ui, "Centrer sur moi", None).clicked() {
                    self.aller_vers_moi();
                    ui.close();
                }
                if theme::entree_menu(ui, "Toute la Terre", None).clicked() {
                    self.aller_vers_terre();
                    ui.close();
                }
                ui.separator();
                let r = &mut self.reglages;
                let mut change = false;
                for (nom, valeur) in [
                    ("Nuages", &mut r.nuages),
                    ("Atmosphère", &mut r.atmosphere),
                    ("Étoiles", &mut r.etoiles),
                    ("Orbite à venir", &mut r.orbite),
                    ("Cône de visibilité", &mut r.cone),
                    ("Étiquettes", &mut r.etiquettes),
                ] {
                    if theme::entree_menu(ui, nom, Some(*valeur)).clicked() {
                        *valeur = !*valeur;
                        change = true;
                    }
                }
                if change {
                    r.enregistrer();
                    ui.close();
                }
            });
            ui.menu_button("Satellite", |ui| {
                for (rang, s) in SATELLITES.iter().enumerate() {
                    if theme::entree_menu(ui, s.titre, Some(rang == self.choix)).clicked() {
                        self.choisir(rang);
                        ui.close();
                    }
                }
            });
            ui.menu_button("Aide", |ui| {
                if theme::entree_menu(ui, "À propos", None).clicked() {
                    self.dialogue = Dialogue::APropos;
                    ui.close();
                }
            });
        });
    }

    fn afficher_outils(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let de = self.sat().designation;
            if theme::bouton_outil(ui, &self.icones.iss, &format!("Centrer sur {de}")).clicked() {
                self.aller_vers_iss();
                self.noter(&format!("Vue centrée sur {de}."), Genre::Info);
            }
            if theme::bouton_outil(ui, &self.icones.moi, "Centrer sur moi").clicked() {
                self.aller_vers_moi();
                self.noter("Vue centrée sur votre position.", Genre::Info);
            }
            if theme::bouton_outil(ui, &self.icones.terre, "Toute la Terre").clicked() {
                self.aller_vers_terre();
            }
            theme::separateur_outils(ui);
            if theme::bouton_outil(ui, &self.icones.actualiser, "Recharger les TLE").clicked() {
                self.noter("Rechargement des TLE demandé.", Genre::Info);
                self.reseau.recharger_tle();
            }
            if theme::bouton_outil(ui, &self.icones.position, "Ma position").clicked() {
                self.ouvrir_position();
            }
            theme::separateur_outils(ui);
            if theme::bouton_outil(ui, &self.icones.quitter, "Quitter").clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn afficher_donnees(&mut self, ui: &mut Ui, p: Option<Position>, soleil: [f64; 3], maintenant: DateTime<Utc>) {
        let direct = self.direct_frais();
        theme::cadre(ui, "Satellite suivi", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let largeur = (ui.available_width() - 8.0) / 3.0;
                for (rang, s) in SATELLITES.iter().enumerate() {
                    if theme::bouton_choix(ui, s.nom, rang == self.choix, largeur).clicked() {
                        self.choisir(rang);
                    }
                }
            });
        });
        ui.add_space(8.0);
        theme::cadre(ui, self.sat().titre, |ui| {
            let (lat, lon, alt, vitesse) = match (direct, p) {
                (Some(d), _) => (d.lat, d.lon, d.alt, d.vitesse_kmh),
                (None, Some(p)) => (p.lat, p.lon, p.alt, p.vitesse_kmh),
                (None, None) => (0.0, 0.0, 0.0, 0.0),
            };
            let eclairee = p.map(|p| orbite::au_soleil(p.ecef, soleil));
            tableau(ui, "donnees_iss", |ui| {
                ligne(ui, "Latitude :", latitude(lat), TEXTE);
                ligne(ui, "Longitude :", longitude(lon), TEXTE);
                ligne(ui, "Altitude :", format!("{} km", nombre(alt, 1)), TEXTE);
                ligne(ui, "Vitesse :", format!("{} km/h", entier_espace(vitesse)), TEXTE);
                let lumiere = match eclairee {
                    Some(true) => "Au soleil",
                    Some(false) => "Dans l'ombre",
                    None => "-",
                };
                ligne(ui, "Éclairage :", lumiere.to_owned(), TEXTE);
                ligne(ui, "Rayon au sol :", format!("≈ {} km", entier_espace(rayon_sol(alt))), ORANGE_FONCE);
            });
        });
        ui.add_space(8.0);
        let passage = self.passage;
        theme::cadre(ui, "Votre position", |ui| {
            tableau(ui, "donnees_moi", |ui| {
                ligne(ui, "Lieu :", self.reglages.ville.clone(), TEXTE);
                ligne(
                    ui,
                    "Coordonnées :",
                    format!("{}°, {}°", nombre(self.reglages.lat, 2), nombre(self.reglages.lon, 2)),
                    TEXTE,
                );
            });
        });
        ui.add_space(8.0);
        theme::cadre(ui, "Prochain passage", |ui| match passage {
            Some(p) => {
                tableau(ui, "donnees_passage", |ui| {
                    ligne(ui, "Début :", date_courte(p.debut), ORANGE_FONCE);
                    let duree = (p.fin - p.debut).num_seconds();
                    ligne(ui, "Durée :", format!("{} min {:02} s", duree / 60, duree % 60), TEXTE);
                    ligne(ui, "Hauteur maximale :", format!("{}°", nombre(p.hauteur_max, 0)), TEXTE);
                });
                if p.hauteur_max < 10.0 {
                    ui.label(RichText::new("Très bas sur l'horizon : difficile à voir.").color(TEXTE_DOUX));
                }
                ui.add_space(4.0);
                let attente = p.debut - maintenant;
                let texte = if attente <= TimeDelta::zero() {
                    "Passage en cours ! Observez le ciel !".to_owned()
                } else {
                    compte_a_rebours(attente)
                };
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(texte).family(theme::gras()).size(13.0).color(ORANGE_FONCE));
                });
            }
            None if self.recherche_en_cours || !self.passage_cherche || !self.tle_recus[self.choix] => {
                ui.label("Calcul en cours…");
            }
            None => {
                ui.label("Aucun passage sur les 10 prochains jours.");
            }
        });
    }

    fn afficher_journal(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Journal").family(theme::gras()).size(12.5));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let copie = self.copie_faite.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
                if theme::bouton(ui, if copie { "Copié !" } else { "Copier" }).clicked() {
                    self.copier_journal(ui.ctx());
                }
            });
        });
        let cadre = Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, BORD)).inner_margin(Margin::same(5));
        cadre.show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
                for l in &self.journal {
                    let couleur = match l.genre {
                        Genre::Info => TEXTE,
                        Genre::Reussite => VERT,
                        Genre::Alerte => ORANGE_FONCE,
                        Genre::Erreur => ROUGE,
                    };
                    ui.label(RichText::new(format!("[{}] {}", l.heure, l.texte)).monospace().color(couleur));
                }
            });
        });
    }

    fn afficher_etat(&self, ui: &mut Ui, maintenant: DateTime<Utc>) {
        let source = if self.direct_frais().is_some() {
            "Données en direct : wheretheiss.at"
        } else {
            "Position calculée sur cet ordinateur"
        };
        let age = self.tle().age_jours(maintenant);
        let tle = format!(
            "TLE de {} : {} du {} ({} j)",
            self.sat().designation,
            self.origines[self.choix],
            date_courte(self.tle().epoque),
            nombre(age, 1)
        );
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new(source).color(TEXTE_DOUX));
            ui.separator();
            let couleur = if age > AGE_TLE_MAX { ROUGE } else { TEXTE_DOUX };
            ui.label(RichText::new(tle).color(couleur));
            if age > AGE_TLE_MAX {
                ui.label(RichText::new("trop anciens !").color(ROUGE));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(14.0);
                ui.label(RichText::new(maintenant.format("%H:%M:%S UTC").to_string()).color(TEXTE_DOUX));
            });
        });
    }

    fn afficher_vue(&mut self, ui: &mut Ui, mut image: Image3d, dt: f32, sujet: Vec3) {
        let rect = ui.available_rect_before_wrap().shrink(2.0);
        let r = ui.allocate_rect(rect, Sense::drag());
        if r.dragged() {
            let d = r.drag_delta();
            self.camera.tourner(d.x, d.y, dt);
        }
        if r.hovered() {
            let (roulette, pincement) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            if roulette != 0.0 {
                self.camera.zoomer((-roulette * 0.002).exp());
            }
            if pincement != 1.0 {
                self.camera.zoomer(1.0 / pincement);
            }
        }
        let pose = self.camera.avancer(dt, sujet, !r.dragged());
        let vue = Mat4::look_at_rh(pose.oeil, pose.regard, pose.haut);
        let projection = Mat4::perspective_rh_gl(45f32.to_radians(), rect.aspect_ratio(), 0.01, 60.0);
        image.vp = projection * vue;
        image.oeil = pose.oeil;

        if let Some(scene) = self.scene.clone() {
            let img = image.clone();
            let dessin = egui_glow::CallbackFn::new(move |info, peintre| {
                let v = info.viewport_in_pixels();
                if let Ok(scene) = scene.lock() {
                    scene.dessiner(peintre.gl(), &img, v.width_px as f32, v.height_px as f32);
                }
            });
            ui.painter().with_clip_rect(rect).add(egui::PaintCallback { rect, callback: Arc::new(dessin) });
        } else {
            ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Affichage 3D indisponible (voir le journal)",
                egui::FontId::proportional(14.0),
                Color32::WHITE,
            );
        }
        theme::creux(ui, rect);

        if self.reglages.etiquettes {
            if let Some(iss) = &image.iss {
                etiquette(ui, rect, &image, iss.position, self.sat().nom);
            }
            if image.observateur.is_some() {
                let p = sur_globe(self.reglages.lat, self.reglages.lon, 0.0) * 1.05;
                etiquette(ui, rect, &image, p, "Vous");
            }
        }
    }

    fn afficher_dialogues(&mut self, ctx: &egui::Context) {
        let mut fermer = false;
        let fenetre = |id: &'static str| {
            egui::Window::new(id)
                .title_bar(false)
                .resizable(false)
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .frame(Frame::window(&ctx.global_style()).inner_margin(Margin::ZERO).corner_radius(0.0))
        };
        match self.dialogue {
            Dialogue::Aucun => {}
            Dialogue::Position => {
                fenetre("position").fixed_size(vec2(360.0, 0.0)).show(ctx, |ui| {
                    fermer |= theme::barre_dialogue(ui, "Ma position");
                    Frame::new().inner_margin(Margin::same(12)).show(ui, |ui| {
                        ui.label("Indiquez votre lieu en degrés décimaux.");
                        ui.label(RichText::new("Nord et est en positif, sud et ouest en négatif.").color(TEXTE_DOUX));
                        ui.add_space(6.0);
                        egui::Grid::new("champs").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                            ui.label("Latitude :");
                            let a = ui.add(egui::TextEdit::singleline(&mut self.champ_lat).desired_width(130.0));
                            ui.end_row();
                            ui.label("Longitude :");
                            let b = ui.add(egui::TextEdit::singleline(&mut self.champ_lon).desired_width(130.0));
                            ui.end_row();
                            if a.changed() || b.changed() {
                                self.champ_ville = "Lieu choisi".to_owned();
                            }
                        });
                        if let Some(e) = &self.champ_erreur {
                            ui.label(RichText::new(e).color(ROUGE));
                        }
                        ui.add_space(6.0);
                        if theme::bouton(ui, "Trouver d'après ma connexion Internet").clicked() {
                            self.reseau.chercher_lieu();
                        }
                        ui.add_space(10.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::bouton(ui, "Valider").clicked() {
                                fermer |= self.valider_position();
                            }
                            if theme::bouton(ui, "Annuler").clicked() {
                                fermer = true;
                            }
                        });
                    });
                });
            }
            Dialogue::APropos => {
                fenetre("a_propos").fixed_size(vec2(380.0, 0.0)).show(ctx, |ui| {
                    fermer |= theme::barre_dialogue(ui, "À propos de Suivi de l'ISS");
                    Frame::new().inner_margin(Margin::same(14)).show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.image((self.icones.appli64.id(), vec2(72.0, 72.0)));
                            ui.heading(format!("Suivi de l'ISS {VERSION}"));
                            ui.add_space(4.0);
                            ui.label("Position en direct de l'ISS, de Tiangong et de Hubble");
                            ui.label("et prochains passages au-dessus de chez vous.");
                            ui.add_space(8.0);
                            ui.label(RichText::new("Jean-Baptiste Andrivet, 2026").color(TEXTE_DOUX));
                            let credits = "Images de la Terre : NASA · Icônes : Tango · Police : DejaVu";
                            ui.label(RichText::new(credits).small().color(TEXTE_DOUX));
                            let donnees = "Données : wheretheiss.at, CelesTrak, tle.ivanstanojevic.me";
                            ui.label(RichText::new(donnees).small().color(TEXTE_DOUX));
                            ui.add_space(10.0);
                            if theme::bouton(ui, "Fermer").clicked() {
                                fermer = true;
                            }
                        });
                    });
                });
            }
        }
        if fermer {
            self.dialogue = Dialogue::Aucun;
        }
    }

    fn valider_position(&mut self) -> bool {
        let lire = |s: &str| s.trim().replace(',', ".").parse::<f64>().ok();
        match (lire(&self.champ_lat), lire(&self.champ_lon)) {
            (Some(lat), Some(lon)) if lat.abs() <= 90.0 && lon.abs() <= 180.0 => {
                self.changer_lieu(lat, lon, self.champ_ville.clone());
                self.noter(&format!("Position enregistrée : {}, {}.", latitude(lat), longitude(lon)), Genre::Reussite);
                self.aller_vers_moi();
                true
            }
            _ => {
                self.champ_erreur = Some("Latitude de -90 à 90, longitude de -180 à 180.".into());
                false
            }
        }
    }
}

fn tableau(ui: &mut Ui, id: &str, contenu: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id).num_columns(2).spacing(vec2(10.0, 3.0)).show(ui, contenu);
}

fn ligne(ui: &mut Ui, nom: &str, valeur: String, couleur: Color32) {
    ui.label(RichText::new(nom).color(TEXTE_DOUX));
    ui.label(RichText::new(valeur).family(theme::gras()).size(12.0).color(couleur));
    ui.end_row();
}

/// Petite infobulle jaune accrochée à un point de la scène, cachée derrière la Terre.
fn etiquette(ui: &Ui, rect: egui::Rect, image: &Image3d, p: Vec3, texte: &str) {
    let d = p - image.oeil;
    let t = (-image.oeil.dot(d) / d.length_squared()).clamp(0.0, 1.0);
    if (image.oeil + d * t).length() < 0.995 {
        return;
    }
    let c = image.vp * p.extend(1.0);
    if c.w <= 0.0 {
        return;
    }
    let x = rect.center().x + c.x / c.w * rect.width() / 2.0;
    let y = rect.center().y - c.y / c.w * rect.height() / 2.0;
    let point = pos2(x, y);
    if !rect.contains(point) {
        return;
    }
    let peintre = ui.painter().with_clip_rect(rect);
    let galee = peintre.layout_no_wrap(texte.to_owned(), egui::FontId::proportional(11.0), Color32::BLACK);
    let boite = egui::Rect::from_min_size(point + vec2(14.0, -24.0), galee.size() + vec2(8.0, 4.0));
    peintre.line_segment([point, boite.left_bottom()], Stroke::new(1.0, theme::BULLE));
    peintre.rect_filled(boite, 0.0, theme::BULLE);
    peintre.rect_stroke(boite, 0.0, Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Inside);
    peintre.galley(boite.min + vec2(4.0, 2.0), galee, Color32::BLACK);
}

impl eframe::App for App {
    #[cfg(feature = "essai")]
    fn raw_input_hook(&mut self, ctx: &egui::Context, entree: &mut egui::RawInput) {
        self.essai.injecter(ctx, entree);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let maintenant = Utc::now();
        let instant = Instant::now();
        let dt = (instant - self.dernier_temps).as_secs_f32().min(0.1);
        self.dernier_temps = instant;

        self.lire_messages();
        self.surveiller_passage(maintenant);
        if let (Ok(texture), Some(gl), Some(scene)) = (self.textures.try_recv(), frame.gl(), &self.scene)
            && let Ok(mut scene) = scene.lock()
        {
            scene.recevoir_texture(gl as &glow::Context, &texture);
        }

        let sur_bord = theme::bords_fenetre(&ctx);
        let position = self.position_iss(maintenant);
        let soleil_d = orbite::direction_soleil(maintenant);
        let soleil = Vec3::new(soleil_d[0] as f32, soleil_d[1] as f32, soleil_d[2] as f32);
        let iss = position.as_ref().map(|p| self.pose_iss(p, maintenant, soleil));
        let image = Image3d {
            vp: Mat4::IDENTITY,
            oeil: Vec3::ZERO,
            soleil,
            decalage_nuages: self.depart.elapsed().as_secs_f32() * 0.00035,
            iss,
            observateur: Some(self.matrice_observateur()),
            orbite: Arc::new(self.orbite_a_venir(maintenant)),
            nuages: self.reglages.nuages,
            atmosphere: self.reglages.atmosphere,
            etoiles: self.reglages.etoiles,
            trace_orbite: self.reglages.orbite,
            cone: self.reglages.cone,
        };
        let sujet = match self.camera.cible {
            Cible::Iss => iss.map(|i| i.position).unwrap_or(Vec3::X),
            _ => sur_globe(self.reglages.lat, self.reglages.lon, 0.0),
        };

        egui::Panel::top("titre").exact_size(26.0).frame(Frame::new()).show(ui, |ui| {
            theme::barre_titre(ui, &self.icones.appli16, "Suivi de l'ISS", sur_bord);
        });
        egui::Panel::top("menus")
            .frame(Frame::new().fill(FOND).inner_margin(Margin::symmetric(4, 2)))
            .show(ui, |ui| self.afficher_menus(ui));
        egui::Panel::top("outils")
            .frame(Frame::new().fill(FOND).inner_margin(Margin::symmetric(4, 2)).stroke(Stroke::NONE))
            .show(ui, |ui| self.afficher_outils(ui));
        egui::Panel::bottom("etat")
            .exact_size(24.0)
            .frame(Frame::new().fill(FOND_SOMBRE).inner_margin(Margin::symmetric(8, 2)))
            .show(ui, |ui| self.afficher_etat(ui, maintenant));
        egui::Panel::bottom("journal")
            .exact_size(138.0)
            .resizable(false)
            .frame(Frame::new().fill(FOND).inner_margin(Margin::symmetric(8, 6)))
            .show(ui, |ui| self.afficher_journal(ui));
        egui::Panel::left("donnees")
            .exact_size(290.0)
            .resizable(false)
            .frame(Frame::new().fill(FOND).inner_margin(Margin::symmetric(8, 6)))
            .show(ui, |ui| self.afficher_donnees(ui, position, soleil_d, maintenant));
        egui::CentralPanel::default()
            .frame(Frame::new().fill(FOND).inner_margin(Margin::symmetric(4, 6)))
            .show(ui, |ui| self.afficher_vue(ui, image, dt, sujet));

        self.afficher_dialogues(&ctx);

        // Liseré de la fenêtre, puisqu'elle n'a pas de bordure système.
        let bord = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("liseré"));
        ctx.layer_painter(bord).rect_stroke(
            ctx.content_rect(),
            0.0,
            Stroke::new(1.0, Color32::from_rgb(0x5E, 0x46, 0x30)),
            egui::StrokeKind::Inside,
        );

        ctx.request_repaint_after(Duration::from_millis(33));
    }
}
