//! Les satellites que l'on peut suivre.

pub struct Satellite {
    /// Nom du fichier de la copie locale des TLE et valeur gardée dans les réglages.
    pub cle: &'static str,
    /// Nom court : étiquette, menus, journal.
    pub nom: &'static str,
    /// Nom dans une phrase : « Centrer sur l'ISS », « passage de Hubble ».
    pub designation: &'static str,
    /// Titre du cadre des données.
    pub titre: &'static str,
    /// Numéro de catalogue NORAD.
    pub norad: u32,
    /// Agrandissement de la maquette 3D (mètres vers rayons terrestres), pour qu'on le voie.
    pub echelle: f32,
    /// TLE de secours, utilisé seulement sans réseau ni copie locale.
    pub tle_secours: &'static str,
}

pub const ISS: Satellite = Satellite {
    cle: "iss",
    nom: "ISS",
    designation: "l'ISS",
    titre: "Station spatiale internationale",
    norad: 25544,
    echelle: 0.0007,
    tle_secours: "ISS (ZARYA)
1 25544U 98067A   26309.85320381  .00006629  00000+0  12749-3 0  9998
2 25544  51.6327 319.0560 0007195 352.5747   7.5134 15.49194530593711",
};

pub const TIANGONG: Satellite = Satellite {
    cle: "tiangong",
    nom: "Tiangong",
    designation: "Tiangong",
    titre: "Station chinoise Tiangong",
    norad: 48274,
    echelle: 0.0013,
    tle_secours: "CSS (TIANHE)
1 48274U 21035A   26336.16761173  .00014622  00000+0  17984-3 0  9994
2 48274  41.4710  21.1219 0008952 336.0403  24.0018 15.59913831319400",
};

pub const HUBBLE: Satellite = Satellite {
    cle: "hubble",
    nom: "Hubble",
    designation: "Hubble",
    titre: "Télescope spatial Hubble",
    norad: 20580,
    echelle: 0.0035,
    tle_secours: "HST
1 20580U 90037B   26337.23081484  .00005512  00000+0  16335-3 0  9998
2 20580  28.4752   3.7080 0001959 218.0980 141.9478 15.32486539814514",
};

/// Les maquettes de `rendu::Scene` sont rangées dans le même ordre.
pub const SATELLITES: [Satellite; 3] = [ISS, TIANGONG, HUBBLE];

/// Rang du satellite d'après sa clé ; l'ISS si la clé est inconnue.
pub fn rang(cle: &str) -> usize {
    SATELLITES.iter().position(|s| s.cle == cle).unwrap_or(0)
}
