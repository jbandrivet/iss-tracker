//! Caméra qui tourne autour de la Terre, de l'ISS ou de l'observateur.

use glam::Vec3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cible {
    Terre,
    Iss,
    Moi,
}

#[derive(Clone, Copy)]
pub struct Pose {
    pub oeil: Vec3,
    pub regard: Vec3,
    pub haut: Vec3,
}

const RAYON_MINI: f32 = 1.03;
const DUREE_BASCULE: f32 = 1.1;

pub struct Camera {
    pub cible: Cible,
    az: f32,
    el: f32,
    dist: f32,
    vitesse: (f32, f32),
    depart: Option<(Pose, f32)>,
    derniere: Pose,
}

impl Camera {
    pub fn nouvelle() -> Camera {
        let derniere = Pose { oeil: Vec3::new(3.4, 0.0, 0.6), regard: Vec3::ZERO, haut: Vec3::Z };
        Camera { cible: Cible::Terre, az: 0.0, el: 0.2, dist: 3.4, vitesse: (0.0, 0.0), depart: None, derniere }
    }

    fn limites(&self) -> (f32, f32) {
        match self.cible {
            Cible::Terre => (1.05, 8.0),
            Cible::Moi => (0.3, 6.0),
            Cible::Iss => (0.09, 6.0),
        }
    }

    /// Change de sujet avec un mouvement doux.
    pub fn viser(&mut self, cible: Cible, az: f32, el: f32, dist: f32) {
        self.depart = Some((self.derniere, 0.0));
        self.cible = cible;
        self.az = az;
        self.el = el;
        self.dist = dist;
        self.vitesse = (0.0, 0.0);
    }

    /// Glissement de la souris, en points d'écran.
    pub fn tourner(&mut self, dx: f32, dy: f32, dt: f32) {
        let proche = match self.cible {
            Cible::Terre => ((self.dist - 1.0) / 2.0).clamp(0.05, 1.0),
            _ => 1.0,
        };
        let (a, e) = (-dx * 0.006 * proche, dy * 0.006 * proche);
        self.az += a;
        self.el += e;
        self.vitesse = (a / dt.max(0.001), e / dt.max(0.001));
    }

    pub fn zoomer(&mut self, facteur: f32) {
        let (mini, maxi) = self.limites();
        // Sur la Terre, le zoom agit sur l'altitude pour rester précis près du sol.
        self.dist = match self.cible {
            Cible::Terre => (1.0 + (self.dist - 1.0) * facteur).clamp(mini, maxi),
            _ => (self.dist * facteur).clamp(mini, maxi),
        };
    }

    /// Avance d'une image et donne la pose du moment. `sujet` est le point visé.
    pub fn avancer(&mut self, dt: f32, sujet: Vec3, relache: bool) -> Pose {
        if relache {
            self.az += self.vitesse.0 * dt;
            self.el += self.vitesse.1 * dt;
            let frein = (-dt * 5.0).exp();
            self.vitesse.0 *= frein;
            self.vitesse.1 *= frein;
        }
        self.el = match self.cible {
            Cible::Terre => self.el.clamp(-1.5, 1.5),
            _ => self.el.clamp(-0.2, 1.5),
        };

        let ideale = self.pose_ideale(sujet);
        let pose = match &mut self.depart {
            Some((debut, t)) => {
                *t += dt / DUREE_BASCULE;
                let s = t.clamp(0.0, 1.0);
                let s = s * s * (3.0 - 2.0 * s);
                let (ra, rb) = (debut.oeil.length(), ideale.oeil.length());
                let dir = debut.oeil.normalize().lerp(ideale.oeil.normalize(), s).normalize();
                let p = Pose {
                    oeil: dir * (ra + (rb - ra) * s),
                    regard: debut.regard.lerp(ideale.regard, s),
                    haut: debut.haut.lerp(ideale.haut, s).normalize(),
                };
                if *t >= 1.0 {
                    self.depart = None;
                }
                p
            }
            None => ideale,
        };
        self.derniere = pose;
        pose
    }

    fn pose_ideale(&self, sujet: Vec3) -> Pose {
        let (e1, e2, e3, regard) = match self.cible {
            Cible::Terre => (Vec3::X, Vec3::Y, Vec3::Z, Vec3::ZERO),
            _ => {
                let haut = sujet.normalize();
                let est = Vec3::Z.cross(haut).try_normalize().unwrap_or(Vec3::X);
                (est, haut.cross(est), haut, sujet)
            }
        };
        let (sa, ca) = self.az.sin_cos();
        let (se, ce) = self.el.sin_cos();
        let mut oeil = regard + (e1 * (ce * ca) + e2 * (ce * sa) + e3 * se) * self.dist;
        if oeil.length() < RAYON_MINI {
            oeil = oeil.normalize() * RAYON_MINI;
        }
        Pose { oeil, regard, haut: e3 }
    }
}
