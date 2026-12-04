//! Formes 3D construites par programme : globe, satellites et petit personnage.

use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// Sommets entrelacés : position (3), normale (3), couleur (3).
#[derive(Default)]
pub struct Maillage {
    pub sommets: Vec<f32>,
    pub indices: Vec<u32>,
}

impl Maillage {
    fn sommet(&mut self, p: Vec3, n: Vec3, c: [f32; 3]) -> u32 {
        let i = (self.sommets.len() / 9) as u32;
        self.sommets.extend_from_slice(&[p.x, p.y, p.z, n.x, n.y, n.z, c[0], c[1], c[2]]);
        i
    }

    fn quad(&mut self, coins: [Vec3; 4], n: Vec3, c: [f32; 3]) {
        let i: Vec<u32> = coins.iter().map(|&p| self.sommet(p, n, c)).collect();
        self.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    }

    pub fn boite(&mut self, centre: Vec3, demi: Vec3, c: [f32; 3]) {
        for axe in 0..3 {
            for signe in [-1.0f32, 1.0] {
                let mut n = Vec3::ZERO;
                n[axe] = signe;
                let (mut u, mut v) = (Vec3::ZERO, Vec3::ZERO);
                u[(axe + 1) % 3] = demi[(axe + 1) % 3];
                v[(axe + 2) % 3] = demi[(axe + 2) % 3];
                let f = centre + n * demi[axe];
                self.quad([f - u - v, f + u - v, f + u + v, f - u + v], n, c);
            }
        }
    }

    pub fn cylindre(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, c: [f32; 3]) {
        const COTES: usize = 16;
        let axe = (b - a).normalize();
        let rot = Quat::from_rotation_arc(Vec3::Z, axe);
        let debut = self.sommets.len() as u32 / 9;
        for i in 0..=COTES {
            let t = i as f32 / COTES as f32 * TAU;
            let n = rot * Vec3::new(t.cos(), t.sin(), 0.0);
            self.sommet(a + n * ra, n, c);
            self.sommet(b + n * rb, n, c);
        }
        for i in 0..COTES as u32 {
            let k = debut + 2 * i;
            self.indices.extend_from_slice(&[k, k + 1, k + 3, k, k + 3, k + 2]);
        }
        for (centre, r, n) in [(a, ra, -axe), (b, rb, axe)] {
            let milieu = self.sommet(centre, n, c);
            let bord = self.sommets.len() as u32 / 9;
            for i in 0..=COTES {
                let t = i as f32 / COTES as f32 * TAU;
                self.sommet(centre + rot * Vec3::new(t.cos(), t.sin(), 0.0) * r, n, c);
            }
            for i in 0..COTES as u32 {
                self.indices.extend_from_slice(&[milieu, bord + i, bord + i + 1]);
            }
        }
    }

    pub fn sphere(&mut self, centre: Vec3, r: f32, c: [f32; 3]) {
        const N: u32 = 16;
        let debut = self.sommets.len() as u32 / 9;
        for j in 0..=N {
            let phi = PI * j as f32 / N as f32;
            for i in 0..=N {
                let t = TAU * i as f32 / N as f32;
                let n = Vec3::new(phi.sin() * t.cos(), phi.sin() * t.sin(), phi.cos());
                self.sommet(centre + n * r, n, c);
            }
        }
        for j in 0..N {
            for i in 0..N {
                let k = debut + j * (N + 1) + i;
                self.indices.extend_from_slice(&[k, k + N + 1, k + 1, k + 1, k + N + 1, k + N + 2]);
            }
        }
    }
}

/// Sphère unité pour le globe : position (3) et coordonnées de texture (2).
pub fn globe(parts_lon: u32, parts_lat: u32) -> (Vec<f32>, Vec<u32>) {
    let mut sommets = Vec::new();
    let mut indices = Vec::new();
    for j in 0..=parts_lat {
        let v = j as f32 / parts_lat as f32;
        let lat = (0.5 - v) * PI;
        for i in 0..=parts_lon {
            let u = i as f32 / parts_lon as f32;
            let lon = (u - 0.5) * TAU;
            sommets.extend_from_slice(&[
                lat.cos() * lon.cos(),
                lat.cos() * lon.sin(),
                lat.sin(),
                u,
                v,
            ]);
        }
    }
    let ligne = parts_lon + 1;
    for j in 0..parts_lat {
        for i in 0..parts_lon {
            let k = j * ligne + i;
            indices.extend_from_slice(&[k, k + ligne, k + 1, k + 1, k + ligne, k + ligne + 1]);
        }
    }
    (sommets, indices)
}

const BLANC: [f32; 3] = [0.88, 0.88, 0.86];
const METAL: [f32; 3] = [0.62, 0.63, 0.66];
const OR: [f32; 3] = [0.80, 0.62, 0.20];
const RADIATEUR: [f32; 3] = [0.93, 0.93, 0.95];

/// Corps de l'ISS, en mètres. X : sens de la marche, Y : poutre, Z : zénith.
pub fn station_corps() -> Maillage {
    let mut m = Maillage::default();
    // Poutre principale
    m.boite(Vec3::ZERO, Vec3::new(2.5, 52.0, 2.5), METAL);
    for y in [-52.0f32, -26.0, 26.0, 52.0] {
        m.boite(Vec3::new(0.0, y, 0.0), Vec3::new(3.2, 1.5, 3.2), BLANC);
    }
    // Modules pressurisés en enfilade
    let axe = |x: f32| Vec3::new(x, 0.0, -6.0);
    m.cylindre(axe(-30.0), axe(-14.0), 2.1, 2.1, BLANC);
    m.cylindre(axe(-14.0), axe(-2.0), 2.2, 2.2, BLANC);
    m.cylindre(axe(-2.0), axe(10.0), 2.2, 2.2, BLANC);
    m.cylindre(axe(10.0), axe(21.0), 2.2, 2.2, BLANC);
    m.cylindre(axe(21.0), axe(29.0), 2.1, 1.3, BLANC);
    // Modules latéraux (Columbus, Kibo, Tranquility)
    m.cylindre(Vec3::new(21.0, 0.0, -6.0), Vec3::new(21.0, -9.0, -6.0), 2.2, 2.2, BLANC);
    m.cylindre(Vec3::new(21.0, 0.0, -6.0), Vec3::new(21.0, 13.0, -6.0), 2.2, 2.2, BLANC);
    m.cylindre(Vec3::new(-5.0, 0.0, -6.0), Vec3::new(-5.0, -11.0, -6.0), 2.2, 2.2, BLANC);
    // Service Zvezda et ses deux petits panneaux
    m.boite(Vec3::new(-25.0, 15.0, -6.0), Vec3::new(1.5, 13.0, 0.05), [0.12, 0.13, 0.32]);
    m.boite(Vec3::new(-25.0, -15.0, -6.0), Vec3::new(1.5, 13.0, 0.05), [0.12, 0.13, 0.32]);
    // Radiateurs
    for y in [-23.0f32, 23.0] {
        m.boite(Vec3::new(0.0, y, -11.0), Vec3::new(5.5, 4.0, 0.15), RADIATEUR);
    }
    m
}

/// Grands panneaux solaires, centrés sur l'axe Y pour tourner vers le Soleil.
pub fn station_panneaux() -> Maillage {
    let mut m = Maillage::default();
    for y in [-68.0f32, -45.0, 45.0, 68.0] {
        for signe in [-1.0f32, 1.0] {
            let centre = Vec3::new(signe * 20.0, y, 0.0);
            m.boite(centre, Vec3::new(17.0, 5.6, 0.12), OR);
            m.boite(centre, Vec3::new(17.2, 0.2, 0.2), METAL);
        }
        m.boite(Vec3::new(0.0, y, 0.0), Vec3::new(3.0, 0.3, 0.3), METAL);
    }
    m
}

const PANNEAU_BLEU: [f32; 3] = [0.14, 0.15, 0.36];
const ARGENT: [f32; 3] = [0.80, 0.80, 0.82];
const SOMBRE: [f32; 3] = [0.05, 0.05, 0.06];

/// Corps de Tiangong, en mètres : Tianhe dans le sens de la marche (X),
/// Wentian et Mengtian en travers (Y), Shenzhou amarré à l'avant.
pub fn tiangong_corps() -> Maillage {
    let mut m = Maillage::default();
    let x = |v: f32| Vec3::new(v, 0.0, 0.0);
    let y = |v: f32| Vec3::new(0.0, v, 0.0);
    // Nœud d'amarrage et Tianhe
    m.sphere(Vec3::ZERO, 1.4, BLANC);
    m.cylindre(x(-1.2), x(-5.5), 1.4, 1.4, BLANC);
    m.cylindre(x(-5.5), x(-16.0), 2.1, 2.1, BLANC);
    m.cylindre(x(-16.0), x(-17.5), 2.1, 1.3, METAL);
    // Petits panneaux de Tianhe
    for signe in [-1.0f32, 1.0] {
        m.boite(Vec3::new(-12.0, signe * 8.0, 0.0), Vec3::new(1.4, 5.8, 0.05), PANNEAU_BLEU);
    }
    // Shenzhou
    m.cylindre(x(1.2), x(3.0), 1.1, 1.3, BLANC);
    m.cylindre(x(3.0), x(8.5), 1.3, 1.3, METAL);
    // Wentian et Mengtian, avec le mât des grands panneaux au bout
    for signe in [-1.0f32, 1.0] {
        m.cylindre(y(signe * 1.2), y(signe * 18.5), 2.1, 2.1, BLANC);
        m.boite(y(signe * 19.3), Vec3::new(1.5, 0.8, 0.8), METAL);
    }
    m
}

/// Les quatre grandes ailes de Wentian et Mengtian, sur l'axe Y.
pub fn tiangong_panneaux() -> Maillage {
    let mut m = Maillage::default();
    for y in [-19.3f32, 19.3] {
        for signe in [-1.0f32, 1.0] {
            let centre = Vec3::new(signe * 14.5, y, 0.0);
            m.boite(centre, Vec3::new(12.0, 2.0, 0.08), OR);
            m.boite(centre, Vec3::new(12.2, 0.15, 0.15), METAL);
        }
    }
    m
}

/// Corps de Hubble, en mètres : le tube dans le sens de la marche (X), ouverture à l'avant.
pub fn hubble_corps() -> Maillage {
    let mut m = Maillage::default();
    let x = |v: f32| Vec3::new(v, 0.0, 0.0);
    m.cylindre(x(-6.6), x(-0.6), 2.15, 2.15, ARGENT);
    m.cylindre(x(-0.6), x(6.6), 1.55, 1.55, ARGENT);
    m.cylindre(x(6.6), x(6.65), 1.4, 1.4, SOMBRE);
    // Porte de l'ouverture, entrouverte
    m.boite(Vec3::new(7.4, 0.0, 1.9), Vec3::new(1.0, 1.5, 0.05), METAL);
    // Antennes de part et d'autre
    for signe in [-1.0f32, 1.0] {
        let pied = Vec3::new(1.0, 0.0, signe * 1.5);
        let bout = Vec3::new(1.0, 0.0, signe * 4.3);
        m.cylindre(pied, bout, 0.06, 0.06, METAL);
        m.cylindre(bout, bout + Vec3::new(0.0, 0.0, signe * 0.25), 0.7, 0.2, BLANC);
    }
    m
}

/// Les deux panneaux de Hubble, sur l'axe Y.
pub fn hubble_panneaux() -> Maillage {
    let mut m = Maillage::default();
    for signe in [-1.0f32, 1.0] {
        m.boite(Vec3::new(0.0, signe * 3.8, 0.0), Vec3::new(0.08, 2.3, 0.08), METAL);
        m.boite(Vec3::new(0.0, signe * 6.0, 0.0), Vec3::new(1.3, 3.6, 0.05), PANNEAU_BLEU);
    }
    m
}

/// Le petit personnage de l'observateur, debout sur l'axe Z. Hauteur : 0,28.
pub fn personnage() -> Maillage {
    const BLEU: [f32; 3] = [0.0, 0.72, 1.0];
    let mut m = Maillage::default();
    let p = |x: f32, z: f32| Vec3::new(x, 0.0, z);
    m.sphere(p(0.0, 0.24), 0.04, BLEU);
    m.cylindre(p(0.0, 0.09), p(0.0, 0.21), 0.015, 0.025, BLEU);
    m.cylindre(p(-0.03, 0.20), p(-0.06, 0.10), 0.008, 0.008, BLEU);
    m.cylindre(p(0.03, 0.20), p(0.06, 0.10), 0.008, 0.008, BLEU);
    m.cylindre(p(-0.015, 0.10), p(-0.015, 0.0), 0.010, 0.008, BLEU);
    m.cylindre(p(0.015, 0.10), p(0.015, 0.0), 0.010, 0.008, BLEU);
    m
}
