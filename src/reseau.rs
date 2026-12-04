//! Échanges avec Internet, chacun dans son propre fil pour ne jamais figer la fenêtre.

use crate::orbite::{Passage, Tle};
use chrono::Utc;
use serde::Deserialize;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

const SOURCES_TLE: [(&str, &str); 2] = [
    ("wheretheiss.at", "https://api.wheretheiss.at/v1/satellites/25544/tles?format=text"),
    ("CelesTrak", "https://celestrak.org/NORAD/elements/gp.php?CATNR=25544&FORMAT=tle"),
];
const URL_DIRECT: &str = "https://api.wheretheiss.at/v1/satellites/25544";
const URL_LIEU: &str = "https://ipwho.is/";
/// Les nouvelles versions sont publiées ici.
const URL_DERNIERE: &str = "https://api.github.com/repos/jbandrivet/iss-tracker/releases/latest";
/// Installé par le paquet : lancé par pkexec, il télécharge et installe une version donnée.
const AUTO_MAJ: &str = "/usr/libexec/iss-tracker/auto-maj";
const ACTION_AUTO_MAJ: &str = "org.isstracker.automaj";
/// Les TLE sont rechargés à chaque démarrage, puis toutes les 6 heures.
const PERIODE_TLE: Duration = Duration::from_secs(6 * 3600);

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Direct {
    #[serde(rename = "latitude")]
    pub lat: f64,
    #[serde(rename = "longitude")]
    pub lon: f64,
    #[serde(rename = "altitude")]
    pub alt: f64,
    #[serde(rename = "velocity")]
    pub vitesse_kmh: f64,
}

pub enum Message {
    Direct(Direct),
    Tle { texte: String, source: &'static str },
    TleEchec(String),
    Lieu { lat: f64, lon: f64, ville: String },
    LieuEchec(String),
    Passage(Option<Passage>),
    /// Nouvelle version installée : elle servira au prochain lancement.
    MajInstallee(String),
    /// Nouvelle version trouvée mais pas installée (pas de droit, ou échec).
    MajNonInstallee { version: String, raison: String },
}

/// Vrai si la version `a` (« 1.2.0 ») est plus récente que `b`.
pub fn plus_recente(a: &str, b: &str) -> bool {
    let lire = |v: &str| -> Vec<u64> { v.split('.').map(|x| x.parse().unwrap_or(0)).collect() };
    let (mut a, mut b) = (lire(a), lire(b));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

fn version_valide(v: &str) -> bool {
    !v.is_empty() && !v.starts_with('.') && v.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// Polkit permet-il la mise à jour sans mot de passe (personne assise devant l'écran) ?
fn auto_maj_permise() -> bool {
    Command::new("pkcheck")
        .args(["--action-id", ACTION_AUTO_MAJ, "--process", &std::process::id().to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn installer_maj(version: &str) -> Result<(), String> {
    let sortie = Command::new("pkexec")
        .args([AUTO_MAJ, version])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if sortie.status.success() {
        return Ok(());
    }
    let erreur = String::from_utf8_lossy(&sortie.stderr);
    Err(erreur.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("échec").trim().to_owned())
}

/// Point d'accès aux fils de travail.
pub struct Reseau {
    pub reception: Receiver<Message>,
    envoi: Sender<Message>,
    demande_tle: Sender<()>,
    ctx: eframe::egui::Context,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .user_agent(concat!("iss-tracker/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn lire_texte(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    agent
        .get(url)
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())
}

fn telecharger_tle(agent: &ureq::Agent) -> Result<(String, &'static str), String> {
    let mut erreurs = Vec::new();
    for (nom, url) in SOURCES_TLE {
        match lire_texte(agent, url) {
            Ok(texte) if Tle::lire(&texte).is_some() => return Ok((texte, nom)),
            Ok(_) => erreurs.push(format!("{nom} : réponse illisible")),
            Err(e) => erreurs.push(format!("{nom} : {e}")),
        }
    }
    Err(erreurs.join(" ; "))
}

impl Reseau {
    /// Démarre les fils. Le premier téléchargement des TLE part tout de suite.
    pub fn demarrer(ctx: eframe::egui::Context) -> Reseau {
        let (envoi, reception) = mpsc::channel();
        let (demande_tle, attente_tle) = mpsc::channel::<()>();

        let sortie = envoi.clone();
        let c = ctx.clone();
        thread::spawn(move || {
            let agent = agent();
            loop {
                let message = match telecharger_tle(&agent) {
                    Ok((texte, source)) => Message::Tle { texte, source },
                    Err(e) => Message::TleEchec(e),
                };
                if sortie.send(message).is_err() {
                    return;
                }
                c.request_repaint();
                match attente_tle.recv_timeout(PERIODE_TLE) {
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    _ => {}
                }
            }
        });

        let sortie = envoi.clone();
        thread::spawn(move || {
            let agent = agent();
            loop {
                let lu = lire_texte(&agent, URL_DIRECT)
                    .ok()
                    .and_then(|t| serde_json::from_str::<Direct>(&t).ok());
                if let Some(direct) = lu
                    && sortie.send(Message::Direct(direct)).is_err()
                {
                    return;
                }
                thread::sleep(Duration::from_secs(1));
            }
        });

        Reseau { reception, envoi, demande_tle, ctx }
    }

    pub fn recharger_tle(&self) {
        let _ = self.demande_tle.send(());
    }

    /// Estime le lieu de l'utilisateur d'après son adresse Internet (précision : la ville).
    pub fn chercher_lieu(&self) {
        #[derive(Deserialize)]
        struct Reponse {
            success: bool,
            latitude: Option<f64>,
            longitude: Option<f64>,
            city: Option<String>,
        }
        let sortie = self.envoi.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let lu = lire_texte(&agent(), URL_LIEU).and_then(|t| {
                serde_json::from_str::<Reponse>(&t).map_err(|e| e.to_string())
            });
            let message = match lu {
                Ok(Reponse { success: true, latitude: Some(lat), longitude: Some(lon), city }) => {
                    Message::Lieu { lat, lon, ville: city.unwrap_or_default() }
                }
                Ok(_) => Message::LieuEchec("réponse incomplète".into()),
                Err(e) => Message::LieuEchec(e),
            };
            let _ = sortie.send(message);
            ctx.request_repaint();
        });
    }

    /// Au démarrage : si GitHub a une version plus récente, l'installe en silence.
    /// Rien n'est fait quand l'appli est lancée depuis les sources, ni en version d'essai.
    pub fn chercher_maj(&self) {
        #[derive(Deserialize)]
        struct Reponse {
            tag_name: String,
        }
        if cfg!(feature = "essai") || !Path::new(AUTO_MAJ).exists() {
            return;
        }
        let sortie = self.envoi.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let Ok(texte) = lire_texte(&agent(), URL_DERNIERE) else { return };
            let Ok(reponse) = serde_json::from_str::<Reponse>(&texte) else { return };
            let version = reponse.tag_name.trim_start_matches('v').to_owned();
            if !version_valide(&version) || !plus_recente(&version, env!("CARGO_PKG_VERSION")) {
                return;
            }
            let message = if !auto_maj_permise() {
                Message::MajNonInstallee { version, raison: "droits refusés".into() }
            } else {
                match installer_maj(&version) {
                    Ok(()) => Message::MajInstallee(version),
                    Err(raison) => Message::MajNonInstallee { version, raison },
                }
            };
            let _ = sortie.send(message);
            ctx.request_repaint();
        });
    }

    /// Cherche le prochain passage en tâche de fond.
    pub fn chercher_passage(&self, tle: String, lat: f64, lon: f64) {
        let sortie = self.envoi.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let passage = Tle::lire(&tle).and_then(|t| t.prochain_passage(lat, lon, Utc::now()));
            let _ = sortie.send(Message::Passage(passage));
            ctx.request_repaint();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparaison_des_versions() {
        assert!(plus_recente("1.1.0", "1.0.0"));
        assert!(plus_recente("1.10.0", "1.9.3"));
        assert!(plus_recente("2", "1.9.9"));
        assert!(!plus_recente("1.0.0", "1.0.0"));
        assert!(!plus_recente("1.0", "1.0.0"));
        assert!(!plus_recente("0.9.9", "1.0.0"));
    }

    #[test]
    fn versions_refusees() {
        assert!(version_valide("1.2.0"));
        assert!(!version_valide(""));
        assert!(!version_valide("1.2.0;rm"));
        assert!(!version_valide("-1"));
        assert!(!version_valide(".1"));
    }
}
