//! Réglages et copie locale des TLE, gardés entre deux lancements.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    /// Faux tant que l'utilisateur n'a pas de lieu enregistré.
    pub lieu_connu: bool,
    pub lat: f64,
    pub lon: f64,
    pub ville: String,
    pub nuages: bool,
    pub atmosphere: bool,
    pub etoiles: bool,
    pub orbite: bool,
    pub cone: bool,
    pub etiquettes: bool,
    /// Clé du satellite suivi (voir `satellites`).
    pub satellite: String,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages {
            lieu_connu: false,
            lat: 48.85,
            lon: 2.35,
            ville: "Paris (par défaut)".into(),
            nuages: true,
            atmosphere: true,
            etoiles: true,
            orbite: true,
            cone: true,
            etiquettes: true,
            satellite: "iss".into(),
        }
    }
}

fn dossier(variable: &str, secours: &str) -> Option<PathBuf> {
    let base = std::env::var_os(variable)
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(secours)))?;
    Some(base.join("iss-tracker"))
}

fn fichier_reglages() -> Option<PathBuf> {
    Some(dossier("XDG_CONFIG_HOME", ".config")?.join("reglages.json"))
}

fn fichier_tle(cle: &str) -> Option<PathBuf> {
    Some(dossier("XDG_CACHE_HOME", ".cache")?.join(format!("{cle}.tle")))
}

fn ecrire(chemin: Option<PathBuf>, contenu: &str) {
    if let Some(chemin) = chemin {
        if let Some(parent) = chemin.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(chemin, contenu);
    }
}

impl Reglages {
    pub fn charger() -> Reglages {
        fichier_reglages()
            .and_then(|f| fs::read_to_string(f).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn enregistrer(&self) {
        if let Ok(texte) = serde_json::to_string_pretty(self) {
            ecrire(fichier_reglages(), &texte);
        }
    }
}

pub fn tle_local(cle: &str) -> Option<String> {
    fs::read_to_string(fichier_tle(cle)?).ok()
}

pub fn garder_tle(cle: &str, texte: &str) {
    ecrire(fichier_tle(cle), texte);
}
