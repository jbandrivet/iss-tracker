//! Échanges avec Internet, chacun dans son propre fil pour ne jamais figer la fenêtre.

use crate::orbite::{Passage, Tle};
use crate::satellites::SATELLITES;
use chrono::Utc;
use serde::Deserialize;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

/// Sources des TLE, essayées dans l'ordre. wheretheiss.at ne connaît que l'ISS.
#[derive(Clone, Copy, PartialEq)]
enum SourceTle {
    WhereTheIss,
    CelesTrak,
    Ivanstanojevic,
}

impl SourceTle {
    fn nom(self) -> &'static str {
        match self {
            SourceTle::WhereTheIss => "wheretheiss.at",
            SourceTle::CelesTrak => "CelesTrak",
            SourceTle::Ivanstanojevic => "tle.ivanstanojevic.me",
        }
    }

    fn adresse(self, norad: u32) -> String {
        match self {
            SourceTle::WhereTheIss => format!("https://api.wheretheiss.at/v1/satellites/{norad}/tles?format=text"),
            SourceTle::CelesTrak => format!("https://celestrak.org/NORAD/elements/gp.php?CATNR={norad}&FORMAT=tle"),
            SourceTle::Ivanstanojevic => format!("https://tle.ivanstanojevic.me/api/tle/{norad}"),
        }
    }

    /// Ramène la réponse au texte habituel de trois lignes.
    fn texte(self, reponse: String) -> Option<String> {
        if self != SourceTle::Ivanstanojevic {
            return Some(reponse);
        }
        #[derive(Deserialize)]
        struct Json {
            name: String,
            line1: String,
            line2: String,
        }
        let j: Json = serde_json::from_str(&reponse).ok()?;
        Some(format!("{}\n{}\n{}\n", j.name, j.line1, j.line2))
    }
}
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
    /// TLE du satellite n° `rang` de `SATELLITES`.
    Tle { rang: usize, texte: String, source: &'static str },
    TleEchec { rang: usize, erreur: String },
    Lieu { lat: f64, lon: f64, ville: String },
    LieuEchec(String),
    Passage { rang: usize, passage: Option<Passage> },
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
    agent_patient(8)
}

/// Un site qui ne décroche pas en 4 secondes est abandonné ; une réponse lente est attendue.
fn agent_patient(secondes: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(4)))
        .timeout_global(Some(Duration::from_secs(secondes)))
        .user_agent(concat!("iss-tracker/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn lire_texte(agent: &ureq::Agent, url: &str) -> Result<String, ureq::Error> {
    agent.get(url).call()?.body_mut().read_to_string()
}

/// Essaie les sources une à une.
fn telecharger_tle(agent: &ureq::Agent, rang: usize) -> Result<(String, &'static str), String> {
    let sat = &SATELLITES[rang];
    let mut sources = vec![SourceTle::CelesTrak, SourceTle::Ivanstanojevic];
    if sat.norad == 25544 {
        sources.insert(0, SourceTle::WhereTheIss);
    }
    let mut erreurs = Vec::new();
    for source in sources {
        let nom = source.nom();
        match lire_texte(agent, &source.adresse(sat.norad)) {
            Ok(reponse) => match source.texte(reponse) {
                Some(texte) if Tle::lire(&texte, sat.norad, sat.nom).is_some() => return Ok((texte, nom)),
                _ => erreurs.push(format!("{nom} : réponse illisible")),
            },
            Err(e) => erreurs.push(format!("{nom} : {e}")),
        }
    }
    Err(erreurs.join(" ; "))
}

impl Reseau {
    /// Démarre les fils. Le premier téléchargement des TLE (tous les satellites) part tout de suite.
    pub fn demarrer(ctx: eframe::egui::Context) -> Reseau {
        let (envoi, reception) = mpsc::channel();
        let (demande_tle, attente_tle) = mpsc::channel::<()>();

        let sortie = envoi.clone();
        let c = ctx.clone();
        thread::spawn(move || {
            let agent = agent_patient(20);
            loop {
                // Les satellites en même temps : un site lent pour l'un ne retarde pas les autres.
                let fini = thread::scope(|groupe| {
                    let fils: Vec<_> = (0..SATELLITES.len())
                        .map(|rang| {
                            let (agent, sortie, c) = (&agent, sortie.clone(), c.clone());
                            groupe.spawn(move || {
                                let message = match telecharger_tle(agent, rang) {
                                    Ok((texte, source)) => Message::Tle { rang, texte, source },
                                    Err(erreur) => Message::TleEchec { rang, erreur },
                                };
                                let coupe = sortie.send(message).is_err();
                                c.request_repaint();
                                coupe
                            })
                        })
                        .collect();
                    fils.into_iter().any(|f| f.join().unwrap_or(true))
                });
                if fini {
                    return;
                }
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
            let lu = lire_texte(&agent(), URL_LIEU).map_err(|e| e.to_string()).and_then(|t| {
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
    pub fn chercher_passage(&self, rang: usize, tle: String, lat: f64, lon: f64) {
        let sortie = self.envoi.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let sat = &SATELLITES[rang];
            let passage = Tle::lire(&tle, sat.norad, sat.nom).and_then(|t| t.prochain_passage(lat, lon, Utc::now()));
            let _ = sortie.send(Message::Passage { rang, passage });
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
