//! Dessin OpenGL de la scène. Unité : le rayon de la Terre. X vers le méridien 0, Z vers le nord.

use crate::maillage::{self, Maillage};
use eframe::glow::{self, HasContext};
use glam::{Mat4, Vec3, Vec4};

const ENTETE_GL: &str = "#version 330 core\n";
const ENTETE_GLES: &str = "#version 300 es\nprecision highp float;\n";

const SOMMETS_GLOBE: &str = r#"
layout(location=0) in vec3 aPos;
layout(location=1) in vec2 aUv;
uniform mat4 uVP;
uniform float uEchelle;
out vec3 vP;
out vec2 vUv;
void main() {
    vP = aPos * uEchelle;
    vUv = aUv;
    gl_Position = uVP * vec4(vP, 1.0);
}"#;

const PIXELS_TERRE: &str = r#"
in vec3 vP;
in vec2 vUv;
uniform sampler2D uJour;
uniform sampler2D uNuit;
uniform sampler2D uRelief;
uniform vec3 uSoleil;
uniform vec3 uOeil;
out vec4 sortie;
void main() {
    vec3 n = normalize(vP);
    vec3 est = normalize(cross(vec3(0.0, 0.0, 1.0), n) + vec3(1e-5, 0.0, 0.0));
    vec3 nord = cross(n, est);
    vec2 pas = vec2(1.0 / 2048.0, 1.0 / 1024.0);
    float h = texture(uRelief, vUv).r;
    float dEst = texture(uRelief, vUv + vec2(pas.x, 0.0)).r - texture(uRelief, vUv - vec2(pas.x, 0.0)).r;
    float dNord = texture(uRelief, vUv - vec2(0.0, pas.y)).r - texture(uRelief, vUv + vec2(0.0, pas.y)).r;
    vec3 nr = normalize(n - 1.6 * (dEst * est + dNord * nord));

    vec3 vue = normalize(uOeil - vP);
    float eclairage = dot(nr, uSoleil);
    float lisse = dot(n, uSoleil);
    float jour = smoothstep(-0.08, 0.16, lisse);

    vec3 couleur = texture(uJour, vUv).rgb * (0.03 + 1.45 * pow(max(eclairage, 0.0), 0.75));
    float eau = 1.0 - smoothstep(0.0, 0.03, h);
    vec3 reflet = reflect(-uSoleil, n);
    couleur += eau * jour * vec3(1.0, 0.93, 0.8) * 0.55 * pow(max(dot(reflet, vue), 0.0), 45.0);

    // Lueur orangée le long de la limite jour/nuit
    float crepuscule = smoothstep(-0.09, 0.0, lisse) * (1.0 - smoothstep(0.0, 0.14, lisse));
    couleur += vec3(0.085, 0.032, 0.008) * crepuscule;

    vec3 villes = texture(uNuit, vUv).rgb;
    villes *= smoothstep(0.14, 0.5, dot(villes, vec3(0.333)));
    couleur += villes * vec3(1.2, 1.0, 0.72) * (1.0 - smoothstep(-0.1, 0.03, lisse)) * 1.3;

    float bord = pow(1.0 - max(dot(n, vue), 0.0), 3.0);
    couleur += vec3(0.28, 0.5, 1.0) * bord * 0.55 * jour;
    sortie = vec4(couleur, 1.0);
}"#;

const PIXELS_NUAGES: &str = r#"
in vec3 vP;
in vec2 vUv;
uniform sampler2D uNuages;
uniform vec3 uSoleil;
uniform float uDecalage;
out vec4 sortie;
void main() {
    float a = texture(uNuages, vUv + vec2(uDecalage, 0.0)).r;
    float l = dot(normalize(vP), uSoleil);
    float jour = smoothstep(-0.1, 0.25, l);
    vec3 teinte = mix(vec3(1.0, 0.6, 0.4), vec3(1.0), smoothstep(0.0, 0.3, l));
    sortie = vec4(teinte * (0.03 + 0.97 * jour), a * (0.15 + 0.7 * jour));
}"#;

const PIXELS_ATMOSPHERE: &str = r#"
in vec3 vP;
in vec2 vUv;
uniform vec3 uSoleil;
uniform vec3 uOeil;
uniform float uEchelle;
out vec4 sortie;
void main() {
    vec3 d = normalize(vP - uOeil);
    if (dot(normalize(vP), d) < 0.0) discard;
    vec3 proche = uOeil + d * (-dot(uOeil, d));
    float r = length(proche);
    float a = clamp((uEchelle - r) / (uEchelle - 1.0), 0.0, 1.0);
    float s = smoothstep(-0.3, 0.35, dot(normalize(proche), uSoleil));
    sortie = vec4(vec3(0.3, 0.55, 1.0) * a * a * s * 0.95, 1.0);
}"#;

const SOMMETS_OBJET: &str = r#"
layout(location=0) in vec3 aPos;
layout(location=1) in vec3 aNormale;
layout(location=2) in vec3 aCouleur;
uniform mat4 uVP;
uniform mat4 uModele;
out vec3 vP;
out vec3 vN;
out vec3 vC;
void main() {
    vec4 p = uModele * vec4(aPos, 1.0);
    vP = p.xyz;
    vN = mat3(uModele) * aNormale;
    vC = aCouleur;
    gl_Position = uVP * p;
}"#;

const PIXELS_OBJET: &str = r#"
in vec3 vP;
in vec3 vN;
in vec3 vC;
uniform vec3 uSoleil;
uniform vec3 uOeil;
out vec4 sortie;
void main() {
    vec3 n = normalize(vN);
    vec3 vue = normalize(uOeil - vP);
    if (dot(n, vue) < 0.0) n = -n;
    float d = max(dot(n, uSoleil), 0.0);
    float s = pow(max(dot(reflect(-uSoleil, n), vue), 0.0), 24.0);
    sortie = vec4(vC * (0.32 + 0.85 * d) + vec3(0.35) * s, 1.0);
}"#;

const SOMMETS_TRAIT: &str = r#"
layout(location=0) in vec4 aPos;
layout(location=1) in vec4 aCouleur;
uniform mat4 uVP;
out vec4 vC;
void main() {
    vC = aCouleur;
    gl_Position = uVP * aPos;
}"#;

const PIXELS_TRAIT: &str = r#"
in vec4 vC;
out vec4 sortie;
void main() { sortie = vC; }"#;

const SOMMETS_ETOILE: &str = r#"
layout(location=0) in vec3 aDir;
layout(location=1) in float aEclat;
uniform mat4 uVP;
out float vE;
void main() {
    vE = aEclat;
    vec4 p = uVP * vec4(aDir, 0.0);
    gl_Position = p.xyww;
    gl_PointSize = 1.0 + 2.0 * aEclat * aEclat;
}"#;

const PIXELS_ETOILE: &str = r#"
in float vE;
out vec4 sortie;
void main() {
    float d = length(gl_PointCoord - vec2(0.5));
    sortie = vec4(vec3(0.75 + 0.25 * vE), 1.0) * (1.0 - smoothstep(0.25, 0.5, d)) * (0.35 + 0.65 * vE);
}"#;

/// Tout ce qu'il faut pour dessiner une image.
#[derive(Clone)]
pub struct Image3d {
    pub vp: Mat4,
    pub oeil: Vec3,
    pub soleil: Vec3,
    pub decalage_nuages: f32,
    pub iss: Option<PoseIss>,
    pub observateur: Option<Mat4>,
    pub orbite: std::sync::Arc<Vec<Vec3>>,
    pub nuages: bool,
    pub atmosphere: bool,
    pub etoiles: bool,
    pub trace_orbite: bool,
    pub cone: bool,
}

#[derive(Clone, Copy)]
pub struct PoseIss {
    /// Rang du satellite dans `SATELLITES` : choisit la maquette.
    pub modele: usize,
    pub position: Vec3,
    pub corps: Mat4,
    pub panneaux: Mat4,
    /// Angle du cône vu du centre de la Terre, en radians.
    pub angle_sol: f32,
}

struct Programme {
    id: glow::Program,
}

impl Programme {
    unsafe fn nouveau(gl: &glow::Context, sommets: &str, pixels: &str) -> Result<Programme, String> {
        let entete = if gl.version().is_embedded { ENTETE_GLES } else { ENTETE_GL };
        unsafe {
            let id = gl.create_program()?;
            let mut morceaux = Vec::new();
            for (genre, source) in [(glow::VERTEX_SHADER, sommets), (glow::FRAGMENT_SHADER, pixels)] {
                let s = gl.create_shader(genre)?;
                gl.shader_source(s, &format!("{entete}{source}"));
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    return Err(gl.get_shader_info_log(s));
                }
                gl.attach_shader(id, s);
                morceaux.push(s);
            }
            gl.link_program(id);
            if !gl.get_program_link_status(id) {
                return Err(gl.get_program_info_log(id));
            }
            for s in morceaux {
                gl.detach_shader(id, s);
                gl.delete_shader(s);
            }
            Ok(Programme { id })
        }
    }

    unsafe fn activer(&self, gl: &glow::Context) {
        unsafe { gl.use_program(Some(self.id)) }
    }
    unsafe fn matrice(&self, gl: &glow::Context, nom: &str, m: &Mat4) {
        unsafe {
            let l = gl.get_uniform_location(self.id, nom);
            gl.uniform_matrix_4_f32_slice(l.as_ref(), false, &m.to_cols_array());
        }
    }
    unsafe fn vec3(&self, gl: &glow::Context, nom: &str, v: Vec3) {
        unsafe {
            let l = gl.get_uniform_location(self.id, nom);
            gl.uniform_3_f32(l.as_ref(), v.x, v.y, v.z);
        }
    }
    unsafe fn reel(&self, gl: &glow::Context, nom: &str, v: f32) {
        unsafe {
            let l = gl.get_uniform_location(self.id, nom);
            gl.uniform_1_f32(l.as_ref(), v);
        }
    }
    unsafe fn entier(&self, gl: &glow::Context, nom: &str, v: i32) {
        unsafe {
            let l = gl.get_uniform_location(self.id, nom);
            gl.uniform_1_i32(l.as_ref(), v);
        }
    }
}

struct Objet {
    vao: glow::VertexArray,
    nb: i32,
}

unsafe fn envoyer_objet(
    gl: &glow::Context,
    sommets: &[f32],
    indices: &[u32],
    attributs: &[i32],
) -> Result<Objet, String> {
    unsafe {
        let vao = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(vao));
        let vbo = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(sommets), glow::STATIC_DRAW);
        if !indices.is_empty() {
            let ebo = gl.create_buffer()?;
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                bytemuck::cast_slice(indices),
                glow::STATIC_DRAW,
            );
        }
        let pas = attributs.iter().sum::<i32>() * 4;
        let mut decalage = 0;
        for (i, &n) in attributs.iter().enumerate() {
            gl.enable_vertex_attrib_array(i as u32);
            gl.vertex_attrib_pointer_f32(i as u32, n, glow::FLOAT, false, pas, decalage);
            decalage += n * 4;
        }
        gl.bind_vertex_array(None);
        let nb = if indices.is_empty() { sommets.len() as i32 * 4 / pas } else { indices.len() as i32 };
        Ok(Objet { vao, nb })
    }
}

unsafe fn envoyer_maillage(gl: &glow::Context, m: &Maillage) -> Result<Objet, String> {
    unsafe { envoyer_objet(gl, &m.sommets, &m.indices, &[3, 3, 3]) }
}

/// Une image décodée, prête à partir vers la carte graphique.
pub struct Texture {
    pub rang: usize,
    pub largeur: i32,
    pub hauteur: i32,
    /// Trois composantes par pixel.
    pub pixels: Vec<u8>,
}

pub const TEX_JOUR: usize = 0;
pub const TEX_NUIT: usize = 1;
pub const TEX_RELIEF: usize = 2;
pub const TEX_NUAGES: usize = 3;

pub struct Scene {
    terre: Programme,
    nuages: Programme,
    atmosphere: Programme,
    objet: Programme,
    trait_: Programme,
    etoile: Programme,
    globe: Objet,
    ciel: Objet,
    /// Corps et panneaux de chaque satellite, dans l'ordre de `SATELLITES`.
    maquettes: Vec<(Objet, Objet)>,
    personnage: Objet,
    flux_vao: glow::VertexArray,
    flux_vbo: glow::Buffer,
    textures: [glow::Texture; 4],
    anisotropie: Option<f32>,
}

unsafe fn nouvelle_texture(gl: &glow::Context, couleur: [u8; 3]) -> Result<glow::Texture, String> {
    unsafe {
        let t = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGB8 as i32,
            1,
            1,
            0,
            glow::RGB,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&couleur)),
        );
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        Ok(t)
    }
}

fn ciel_aleatoire() -> Vec<f32> {
    // Petit générateur fixe : le ciel reste le même d'un lancement à l'autre.
    let mut etat: u32 = 0x1234_5678;
    let mut hasard = move || {
        etat ^= etat << 13;
        etat ^= etat >> 17;
        etat ^= etat << 5;
        etat as f32 / u32::MAX as f32
    };
    let mut v = Vec::with_capacity(2400 * 4);
    for _ in 0..2400 {
        let z = hasard() * 2.0 - 1.0;
        let t = hasard() * std::f32::consts::TAU;
        let r = (1.0 - z * z).sqrt();
        let eclat = hasard().powi(4);
        v.extend_from_slice(&[r * t.cos(), r * t.sin(), z, eclat]);
    }
    v
}

impl Scene {
    pub fn nouvelle(gl: &glow::Context) -> Result<Scene, String> {
        unsafe {
            let (sommets, indices) = maillage::globe(256, 128);
            let flux_vao = gl.create_vertex_array()?;
            let flux_vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(flux_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(flux_vbo));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 4, glow::FLOAT, false, 32, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, 32, 16);
            gl.bind_vertex_array(None);

            let anisotropie = gl
                .supported_extensions()
                .contains("GL_EXT_texture_filter_anisotropic")
                .then(|| gl.get_parameter_f32(glow::MAX_TEXTURE_MAX_ANISOTROPY_EXT).min(8.0));

            Ok(Scene {
                terre: Programme::nouveau(gl, SOMMETS_GLOBE, PIXELS_TERRE)?,
                nuages: Programme::nouveau(gl, SOMMETS_GLOBE, PIXELS_NUAGES)?,
                atmosphere: Programme::nouveau(gl, SOMMETS_GLOBE, PIXELS_ATMOSPHERE)?,
                objet: Programme::nouveau(gl, SOMMETS_OBJET, PIXELS_OBJET)?,
                trait_: Programme::nouveau(gl, SOMMETS_TRAIT, PIXELS_TRAIT)?,
                etoile: Programme::nouveau(gl, SOMMETS_ETOILE, PIXELS_ETOILE)?,
                globe: envoyer_objet(gl, &sommets, &indices, &[3, 2])?,
                ciel: envoyer_objet(gl, &ciel_aleatoire(), &[], &[3, 1])?,
                maquettes: vec![
                    (
                        envoyer_maillage(gl, &maillage::station_corps())?,
                        envoyer_maillage(gl, &maillage::station_panneaux())?,
                    ),
                    (
                        envoyer_maillage(gl, &maillage::tiangong_corps())?,
                        envoyer_maillage(gl, &maillage::tiangong_panneaux())?,
                    ),
                    (
                        envoyer_maillage(gl, &maillage::hubble_corps())?,
                        envoyer_maillage(gl, &maillage::hubble_panneaux())?,
                    ),
                ],
                personnage: envoyer_maillage(gl, &maillage::personnage())?,
                flux_vao,
                flux_vbo,
                textures: [
                    nouvelle_texture(gl, [14, 32, 70])?,
                    nouvelle_texture(gl, [0, 0, 0])?,
                    nouvelle_texture(gl, [0, 0, 0])?,
                    nouvelle_texture(gl, [0, 0, 0])?,
                ],
                anisotropie,
            })
        }
    }

    pub fn recevoir_texture(&mut self, gl: &glow::Context, t: &Texture) {
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.textures[t.rang]));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGB8 as i32,
                t.largeur,
                t.hauteur,
                0,
                glow::RGB,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&t.pixels)),
            );
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR_MIPMAP_LINEAR as i32,
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            if let Some(a) = self.anisotropie {
                gl.tex_parameter_f32(glow::TEXTURE_2D, glow::TEXTURE_MAX_ANISOTROPY_EXT, a);
            }
        }
    }

    unsafe fn tracer_globe(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_vertex_array(Some(self.globe.vao));
            gl.draw_elements(glow::TRIANGLES, self.globe.nb, glow::UNSIGNED_INT, 0);
        }
    }

    unsafe fn tracer_flux(&self, gl: &glow::Context, mode: u32, sommets: &[f32]) {
        if sommets.is_empty() {
            return;
        }
        unsafe {
            gl.bind_vertex_array(Some(self.flux_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.flux_vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(sommets), glow::STREAM_DRAW);
            gl.draw_arrays(mode, 0, sommets.len() as i32 / 8);
        }
    }

    /// Dessine l'image dans le cadre courant (fenêtre et découpe déjà réglées par l'appelant).
    pub fn dessiner(&self, gl: &glow::Context, img: &Image3d, largeur: f32, hauteur: f32) {
        unsafe {
            gl.clear_color(0.004, 0.008, 0.024, 1.0);
            gl.depth_mask(true);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);

            if img.etoiles {
                if !gl.version().is_embedded {
                    gl.enable(glow::PROGRAM_POINT_SIZE);
                }
                gl.depth_mask(false);
                gl.blend_func(glow::ONE, glow::ONE);
                self.etoile.activer(gl);
                self.etoile.matrice(gl, "uVP", &img.vp);
                gl.bind_vertex_array(Some(self.ciel.vao));
                gl.draw_arrays(glow::POINTS, 0, self.ciel.nb);
                gl.depth_mask(true);
            }

            gl.disable(glow::BLEND);
            self.terre.activer(gl);
            self.terre.matrice(gl, "uVP", &img.vp);
            self.terre.reel(gl, "uEchelle", 1.0);
            self.terre.vec3(gl, "uSoleil", img.soleil);
            self.terre.vec3(gl, "uOeil", img.oeil);
            for (unite, (texture, nom)) in
                [(TEX_JOUR, "uJour"), (TEX_NUIT, "uNuit"), (TEX_RELIEF, "uRelief")].into_iter().enumerate()
            {
                gl.active_texture(glow::TEXTURE0 + unite as u32);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.textures[texture]));
                self.terre.entier(gl, nom, unite as i32);
            }
            self.tracer_globe(gl);

            gl.enable(glow::BLEND);
            gl.depth_mask(false);
            if img.atmosphere {
                gl.blend_func(glow::ONE, glow::ONE);
                self.atmosphere.activer(gl);
                self.atmosphere.matrice(gl, "uVP", &img.vp);
                self.atmosphere.reel(gl, "uEchelle", 1.07);
                self.atmosphere.vec3(gl, "uSoleil", img.soleil);
                self.atmosphere.vec3(gl, "uOeil", img.oeil);
                self.tracer_globe(gl);
            }
            if img.nuages {
                gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                self.nuages.activer(gl);
                self.nuages.matrice(gl, "uVP", &img.vp);
                self.nuages.reel(gl, "uEchelle", 1.006);
                self.nuages.vec3(gl, "uSoleil", img.soleil);
                self.nuages.reel(gl, "uDecalage", img.decalage_nuages);
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.textures[TEX_NUAGES]));
                self.nuages.entier(gl, "uNuages", 0);
                self.tracer_globe(gl);
            }
            gl.depth_mask(true);
            gl.disable(glow::BLEND);

            self.objet.activer(gl);
            self.objet.matrice(gl, "uVP", &img.vp);
            self.objet.vec3(gl, "uSoleil", img.soleil);
            self.objet.vec3(gl, "uOeil", img.oeil);
            if let Some(iss) = &img.iss
                && let Some((corps, panneaux)) = self.maquettes.get(iss.modele)
            {
                for (o, m) in [(corps, &iss.corps), (panneaux, &iss.panneaux)] {
                    self.objet.matrice(gl, "uModele", m);
                    gl.bind_vertex_array(Some(o.vao));
                    gl.draw_elements(glow::TRIANGLES, o.nb, glow::UNSIGNED_INT, 0);
                }
            }
            if let Some(m) = &img.observateur {
                self.objet.matrice(gl, "uModele", m);
                gl.bind_vertex_array(Some(self.personnage.vao));
                gl.draw_elements(glow::TRIANGLES, self.personnage.nb, glow::UNSIGNED_INT, 0);
            }

            gl.enable(glow::BLEND);
            gl.depth_mask(false);
            self.trait_.activer(gl);
            let taille = (largeur, hauteur);

            gl.blend_func(glow::SRC_ALPHA, glow::ONE);
            self.trait_.matrice(gl, "uVP", &Mat4::IDENTITY);
            if img.trace_orbite {
                let n = img.orbite.len().max(1) as f32;
                let points: Vec<(Vec3, [f32; 4])> = img
                    .orbite
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (*p, [1.0, 0.23, 0.19, 0.95 - 0.6 * i as f32 / n]))
                    .collect();
                self.tracer_flux(gl, glow::TRIANGLE_STRIP, &ruban(&points, &img.vp, taille, 2.2));
            }
            if let Some(iss) = &img.iss {
                let sol = iss.position.normalize() * 1.002;
                let rouge = [1.0, 0.1, 0.1, 0.7];
                let points = [(iss.position, rouge), (sol, rouge)];
                self.tracer_flux(gl, glow::TRIANGLE_STRIP, &ruban(&points, &img.vp, taille, 1.6));
                if img.cone {
                    let bord = cercle_sol(iss);
                    let contour: Vec<(Vec3, [f32; 4])> =
                        bord.iter().map(|p| (*p, [1.0, 0.25, 0.15, 0.85])).collect();
                    self.tracer_flux(gl, glow::TRIANGLE_STRIP, &ruban(&contour, &img.vp, taille, 1.8));

                    self.trait_.matrice(gl, "uVP", &img.vp);
                    let mut toile = Vec::with_capacity(bord.len() * 16);
                    for p in &bord {
                        pousser(&mut toile, *p, [1.0, 0.12, 0.12, 0.22]);
                        pousser(&mut toile, iss.position, [1.0, 0.12, 0.12, 0.05]);
                    }
                    self.tracer_flux(gl, glow::TRIANGLE_STRIP, &toile);
                }
            }
            gl.depth_mask(true);
            gl.disable(glow::DEPTH_TEST);
            gl.bind_vertex_array(None);
        }
    }
}

fn pousser(v: &mut Vec<f32>, p: Vec3, c: [f32; 4]) {
    v.extend_from_slice(&[p.x, p.y, p.z, 1.0]);
    v.extend_from_slice(&c);
}

/// Cercle au sol du rayon de visibilité du satellite.
fn cercle_sol(iss: &PoseIss) -> Vec<Vec3> {
    let haut = iss.position.normalize();
    let est = Vec3::Z.cross(haut).try_normalize().unwrap_or(Vec3::X);
    let nord = haut.cross(est);
    let (s, c) = iss.angle_sol.sin_cos();
    (0..=96)
        .map(|i| {
            let t = i as f32 / 96.0 * std::f32::consts::TAU;
            (haut * c + (est * t.cos() + nord * t.sin()) * s) * 1.003
        })
        .collect()
}

/// Transforme une ligne en bande d'épaisseur constante à l'écran, en coordonnées de découpe.
fn ruban(points: &[(Vec3, [f32; 4])], vp: &Mat4, taille: (f32, f32), epaisseur: f32) -> Vec<f32> {
    let clips: Vec<Vec4> = points.iter().map(|(p, _)| *vp * p.extend(1.0)).collect();
    let mut sortie = Vec::with_capacity(points.len() * 16);
    let ecran = |c: Vec4| glam::Vec2::new(c.x / c.w * taille.0, c.y / c.w * taille.1);
    for i in 0..clips.len() {
        let c = clips[i];
        if c.w <= 0.01 {
            continue;
        }
        let a = clips[i.saturating_sub(1)];
        let b = clips[(i + 1).min(clips.len() - 1)];
        if a.w <= 0.01 || b.w <= 0.01 {
            continue;
        }
        let d = (ecran(b) - ecran(a)).try_normalize().unwrap_or(glam::Vec2::X);
        let n = glam::Vec2::new(-d.y, d.x);
        let dx = n.x * epaisseur / taille.0 * c.w;
        let dy = n.y * epaisseur / taille.1 * c.w;
        for signe in [1.0f32, -1.0] {
            sortie.extend_from_slice(&[c.x + signe * dx, c.y + signe * dy, c.z, c.w]);
            sortie.extend_from_slice(&points[i].1);
        }
    }
    sortie
}
