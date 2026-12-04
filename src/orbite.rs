//! Calcul de la position d'un satellite, de ses passages et de la position du Soleil.
//! Tout se fait ici sans réseau, à partir des éléments d'orbite (TLE).

use chrono::{DateTime, TimeDelta, Utc};

/// Rayon moyen de la Terre (km), celui de la scène 3D.
pub const R_TERRE: f64 = 6371.0;

const A_WGS84: f64 = 6378.137;
const F_WGS84: f64 = 1.0 / 298.257223563;

/// Rayon au sol dans lequel un satellite à cette altitude (km) est au-dessus de l'horizon.
pub fn rayon_sol(altitude: f64) -> f64 {
    R_TERRE * (R_TERRE / (R_TERRE + altitude.max(0.0))).acos()
}

/// Une position du satellite.
#[derive(Clone, Copy, Debug)]
pub struct Position {
    /// Degrés, positifs vers le nord.
    pub lat: f64,
    /// Degrés entre -180 et 180, positifs vers l'est.
    pub lon: f64,
    /// Kilomètres au-dessus de l'ellipsoïde.
    pub alt: f64,
    pub vitesse_kmh: f64,
    /// Coordonnées fixes par rapport à la Terre (km).
    pub ecef: [f64; 3],
}

/// Éléments d'orbite prêts à l'emploi.
pub struct Tle {
    pub texte: String,
    pub epoque: DateTime<Utc>,
    elements: sgp4::Elements,
    constantes: sgp4::Constants,
}

impl Tle {
    /// Lit le TLE du satellite n° `norad` dans un texte de deux ou trois lignes.
    pub fn lire(texte: &str, norad: u32, nom: &str) -> Option<Tle> {
        let lignes: Vec<&str> = texte.lines().map(str::trim).collect();
        let l1 = lignes.iter().find(|l| l.starts_with(&format!("1 {norad:05}")))?;
        let l2 = lignes.iter().find(|l| l.starts_with(&format!("2 {norad:05}")))?;
        let elements = sgp4::Elements::from_tle(None, l1.as_bytes(), l2.as_bytes()).ok()?;
        let constantes = sgp4::Constants::from_elements(&elements).ok()?;
        let epoque = elements.datetime.and_utc();
        Some(Tle { texte: format!("{nom}\n{l1}\n{l2}\n"), epoque, elements, constantes })
    }

    /// Durée d'un tour de la Terre, en minutes.
    pub fn periode_minutes(&self) -> f64 {
        1440.0 / self.elements.mean_motion
    }

    /// Âge des éléments en jours.
    pub fn age_jours(&self, t: DateTime<Utc>) -> f64 {
        (t - self.epoque).num_seconds() as f64 / 86400.0
    }

    /// Position du satellite à l'instant `t`.
    pub fn position(&self, t: DateTime<Utc>) -> Option<Position> {
        let minutes = self.elements.datetime_to_minutes_since_epoch(&t.naive_utc()).ok()?;
        let p = self.constantes.propagate(minutes).ok()?;
        let ecef = teme_vers_ecef(p.position, temps_sideral(t));
        let (lat, lon, alt) = geodesique(ecef);
        let v = p.velocity;
        let vitesse_kmh = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() * 3600.0;
        Some(Position { lat, lon, alt, vitesse_kmh, ecef })
    }

    /// Prochain passage au-dessus de l'horizon de l'observateur, cherché sur 10 jours.
    pub fn prochain_passage(&self, lat: f64, lon: f64, debut: DateTime<Utc>) -> Option<Passage> {
        const PAS_S: i64 = 5;
        const PAS_MAX: i64 = 10 * 86400 / PAS_S;
        let mut trouve: Option<Passage> = None;
        for i in 0..PAS_MAX {
            let t = debut + TimeDelta::seconds(i * PAS_S);
            let Some(p) = self.position(t) else { continue };
            let h = hauteur(lat, lon, p.ecef);
            match (&mut trouve, h > 0.0) {
                (None, true) => trouve = Some(Passage { debut: t, fin: t, hauteur_max: h }),
                (Some(passage), true) => {
                    passage.fin = t;
                    passage.hauteur_max = passage.hauteur_max.max(h);
                }
                (Some(_), false) => break,
                (None, false) => {}
            }
        }
        trouve
    }
}

/// Un passage du satellite au-dessus de l'observateur.
#[derive(Clone, Copy, Debug)]
pub struct Passage {
    pub debut: DateTime<Utc>,
    pub fin: DateTime<Utc>,
    /// Hauteur maximale au-dessus de l'horizon, en degrés.
    pub hauteur_max: f64,
}

fn jour_julien(t: DateTime<Utc>) -> f64 {
    t.timestamp_millis() as f64 / 86_400_000.0 + 2_440_587.5
}

/// Temps sidéral de Greenwich, en radians.
fn temps_sideral(t: DateTime<Utc>) -> f64 {
    let d = jour_julien(t) - 2_451_545.0;
    let siecles = d / 36525.0;
    let degres = 280.46061837 + 360.98564736629 * d + 0.000387933 * siecles * siecles
        - siecles * siecles * siecles / 38_710_000.0;
    degres.rem_euclid(360.0).to_radians()
}

fn teme_vers_ecef(r: [f64; 3], gmst: f64) -> [f64; 3] {
    let (s, c) = gmst.sin_cos();
    [c * r[0] + s * r[1], -s * r[0] + c * r[1], r[2]]
}

/// Latitude, longitude (degrés) et altitude (km) à partir de coordonnées terrestres.
fn geodesique(r: [f64; 3]) -> (f64, f64, f64) {
    let e2 = F_WGS84 * (2.0 - F_WGS84);
    let p = r[0].hypot(r[1]);
    let mut lat = r[2].atan2(p);
    let mut alt = 0.0;
    for _ in 0..6 {
        let n = A_WGS84 / (1.0 - e2 * lat.sin().powi(2)).sqrt();
        alt = p / lat.cos() - n;
        lat = (r[2] / (p * (1.0 - e2 * n / (n + alt)))).atan();
    }
    (lat.to_degrees(), r[1].atan2(r[0]).to_degrees(), alt)
}

/// Distance au sol entre deux points (km).
#[cfg(test)]
pub fn distance_sol(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * R_TERRE * a.sqrt().atan2((1.0 - a).sqrt())
}

/// Hauteur d'un point au-dessus de l'horizon de l'observateur, en degrés.
pub fn hauteur(lat: f64, lon: f64, ecef: [f64; 3]) -> f64 {
    let (la, lo) = (lat.to_radians(), lon.to_radians());
    let vertical = [la.cos() * lo.cos(), la.cos() * lo.sin(), la.sin()];
    let e2 = F_WGS84 * (2.0 - F_WGS84);
    let n = A_WGS84 / (1.0 - e2 * la.sin().powi(2)).sqrt();
    let obs = [n * vertical[0], n * vertical[1], n * (1.0 - e2) * vertical[2]];
    let d = [ecef[0] - obs[0], ecef[1] - obs[1], ecef[2] - obs[2]];
    let norme = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    ((d[0] * vertical[0] + d[1] * vertical[1] + d[2] * vertical[2]) / norme).asin().to_degrees()
}

/// Direction du Soleil vue du centre de la Terre, repère fixe à la Terre (vecteur unité).
pub fn direction_soleil(t: DateTime<Utc>) -> [f64; 3] {
    let n = jour_julien(t) - 2_451_545.0;
    let l = (280.460 + 0.9856474 * n).rem_euclid(360.0);
    let g = (357.528 + 0.9856003 * n).rem_euclid(360.0).to_radians();
    let lambda = (l + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
    let eps = (23.439 - 0.0000004 * n).to_radians();
    let dir = [lambda.cos(), eps.cos() * lambda.sin(), eps.sin() * lambda.sin()];
    teme_vers_ecef(dir, temps_sideral(t))
}

/// Vrai si le point (km, repère terrestre) est éclairé par le Soleil.
pub fn au_soleil(ecef: [f64; 3], soleil: [f64; 3]) -> bool {
    let projection = ecef[0] * soleil[0] + ecef[1] * soleil[1] + ecef[2] * soleil[2];
    let carre = ecef[0] * ecef[0] + ecef[1] * ecef[1] + ecef[2] * ecef[2];
    projection > 0.0 || (carre - projection * projection).sqrt() > R_TERRE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::satellites::{HUBBLE, ISS, SATELLITES, TIANGONG};
    use chrono::TimeZone;

    fn secours(s: &crate::satellites::Satellite) -> Tle {
        Tle::lire(s.tle_secours, s.norad, s.nom).unwrap()
    }

    fn instant_mesure() -> DateTime<Utc> {
        Utc.timestamp_opt(1_793_978_848, 0).unwrap()
    }

    /// Valeurs renvoyées par api.wheretheiss.at pour ce TLE à cet instant.
    #[test]
    fn position_conforme_a_la_mesure() {
        let tle = secours(&ISS);
        let p = tle.position(instant_mesure()).unwrap();
        assert!((p.lat - 51.6239).abs() < 0.1, "lat {}", p.lat);
        assert!((p.lon - 133.6299).abs() < 0.3, "lon {}", p.lon);
        assert!((p.alt - 425.78).abs() < 4.0, "alt {}", p.alt);
        assert!((p.vitesse_kmh - 27583.0).abs() < 150.0, "v {}", p.vitesse_kmh);
    }

    #[test]
    fn soleil_conforme_a_la_mesure() {
        let s = direction_soleil(instant_mesure());
        let lat = s[2].asin().to_degrees();
        let lon = s[1].atan2(s[0]).to_degrees().rem_euclid(360.0);
        assert!((lat - -16.107).abs() < 0.1, "lat {lat}");
        assert!((lon - 304.038).abs() < 0.3, "lon {lon}");
    }

    #[test]
    fn distance_paris_lyon() {
        let d = distance_sol(48.85, 2.35, 45.76, 4.84);
        assert!((d - 392.0).abs() < 5.0, "{d}");
    }

    #[test]
    fn passage_coherent() {
        let tle = secours(&ISS);
        let t = instant_mesure();
        let p = tle.prochain_passage(48.85, 2.35, t).expect("un passage en 10 jours");
        assert!(p.fin > p.debut);
        assert!((p.fin - p.debut).num_minutes() <= 12);
        assert!(p.hauteur_max > 0.0 && p.hauteur_max <= 90.0, "{}", p.hauteur_max);
        // Au milieu du passage, l'ISS est bien dans le rayon de visibilité.
        let milieu = p.debut + (p.fin - p.debut) / 2;
        let m = tle.position(milieu).unwrap();
        assert!(distance_sol(48.85, 2.35, m.lat, m.lon) < rayon_sol(m.alt));
    }

    #[test]
    fn ombre_de_la_terre() {
        let soleil = [1.0, 0.0, 0.0];
        assert!(au_soleil([6800.0, 0.0, 0.0], soleil));
        assert!(!au_soleil([-6800.0, 0.0, 0.0], soleil));
        assert!(au_soleil([-1000.0, 6800.0, 0.0], soleil));
    }

    #[test]
    fn tle_invalide_refuse() {
        assert!(Tle::lire("{\"name\":\"iss\"}", 25544, "ISS").is_none());
        // Le TLE d'un autre satellite n'est pas pris pour celui de l'ISS.
        assert!(Tle::lire(TIANGONG.tle_secours, 25544, "ISS").is_none());
    }

    #[test]
    fn rayon_sol_selon_altitude() {
        assert!((rayon_sol(420.0) - 2254.0).abs() < 10.0);
        assert!(rayon_sol(530.0) > rayon_sol(380.0));
        assert_eq!(rayon_sol(0.0), 0.0);
    }

    /// Altitude, inclinaison (latitude la plus haute sur un tour) et période de chaque satellite.
    #[test]
    fn orbites_des_trois_satellites() {
        for (s, alt, incl, periode) in [(&ISS, 420.0, 51.6, 92.9), (&TIANGONG, 385.0, 41.5, 92.3), (&HUBBLE, 500.0, 28.5, 94.0)]
        {
            let tle = secours(s);
            let t0 = tle.epoque;
            let mut lat_max: f64 = 0.0;
            for i in 0..200 {
                let p = tle.position(t0 + TimeDelta::seconds(i * 30)).unwrap();
                assert!((p.alt - alt).abs() < 40.0, "{} : altitude {}", s.nom, p.alt);
                lat_max = lat_max.max(p.lat.abs());
            }
            assert!((lat_max - incl).abs() < 0.6, "{} : latitude max {lat_max}", s.nom);
            assert!((tle.periode_minutes() - periode).abs() < 1.5, "{} : période {}", s.nom, tle.periode_minutes());
        }
        assert_eq!(SATELLITES.len(), 3);
    }

    /// Hubble ne monte jamais haut depuis la France : 28,5° d'inclinaison seulement.
    #[test]
    fn hubble_bas_sur_l_horizon_en_france() {
        let tle = secours(&HUBBLE);
        let t = tle.epoque;
        let p = tle.prochain_passage(45.77, 4.88, t).expect("Lyon : bas sur l'horizon sud, mais visible");
        assert!(p.hauteur_max > 0.0 && p.hauteur_max < 8.0, "{}", p.hauteur_max);
        assert!(tle.prochain_passage(52.5, 13.4, t).is_none(), "Berlin : jamais au-dessus de l'horizon");
    }
}
