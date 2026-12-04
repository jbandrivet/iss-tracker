//! L'apparence Ubuntu « Human » de 2008 : beige, brun et orange.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Mesh, Pos2,
    Rect, Response, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, Vec2, pos2, vec2,
};
use std::sync::Arc;

pub const FOND: Color32 = Color32::from_rgb(0xEF, 0xEB, 0xE7);
pub const FOND_SOMBRE: Color32 = Color32::from_rgb(0xE2, 0xDC, 0xD4);
pub const BORD: Color32 = Color32::from_rgb(0xA6, 0x9C, 0x91);
pub const TEXTE: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
pub const TEXTE_DOUX: Color32 = Color32::from_rgb(0x55, 0x57, 0x53);
pub const ORANGE: Color32 = Color32::from_rgb(0xE5, 0x82, 0x2E);
pub const ORANGE_FONCE: Color32 = Color32::from_rgb(0xB3, 0x5A, 0x12);
pub const BULLE: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xB5);
pub const VERT: Color32 = Color32::from_rgb(0x3E, 0x7A, 0x05);
pub const ROUGE: Color32 = Color32::from_rgb(0xCC, 0x00, 0x00);
const BRUN_CLAIR: Color32 = Color32::from_rgb(0xC4, 0x9E, 0x76);
const BRUN: Color32 = Color32::from_rgb(0xA3, 0x7B, 0x52);
const BRUN_FONCE: Color32 = Color32::from_rgb(0x7E, 0x5C, 0x3B);

pub fn gras() -> FontFamily {
    FontFamily::Name("gras".into())
}

pub fn appliquer(ctx: &egui::Context) {
    let mut polices = FontDefinitions::empty();
    for (nom, octets) in [
        ("dejavu", &include_bytes!("../assets/fonts/DejaVuSans.ttf")[..]),
        ("dejavu-gras", &include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf")[..]),
        ("dejavu-mono", &include_bytes!("../assets/fonts/DejaVuSansMono.ttf")[..]),
    ] {
        polices.font_data.insert(nom.into(), Arc::new(FontData::from_static(octets)));
    }
    polices.families.insert(FontFamily::Proportional, vec!["dejavu".into()]);
    polices.families.insert(FontFamily::Monospace, vec!["dejavu-mono".into(), "dejavu".into()]);
    polices.families.insert(gras(), vec!["dejavu-gras".into(), "dejavu".into()]);
    ctx.set_fonts(polices);

    ctx.set_theme(egui::Theme::Light);
    let mut v = egui::Visuals::light();
    v.panel_fill = FOND;
    v.window_fill = FOND;
    v.extreme_bg_color = Color32::WHITE;
    v.faint_bg_color = FOND_SOMBRE;
    v.selection.bg_fill = ORANGE;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.hyperlink_color = ORANGE_FONCE;
    v.window_stroke = Stroke::new(1.0, BRUN_FONCE);
    v.window_corner_radius = CornerRadius::same(0);
    v.menu_corner_radius = CornerRadius::same(0);
    v.window_shadow = egui::Shadow { offset: [2, 3], blur: 8, spread: 0, color: Color32::from_black_alpha(70) };
    v.popup_shadow = egui::Shadow { offset: [1, 2], blur: 4, spread: 0, color: Color32::from_black_alpha(60) };
    let w = &mut v.widgets;
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXTE);
    w.noninteractive.bg_stroke = Stroke::new(1.0, BORD);
    w.noninteractive.bg_fill = FOND;
    w.noninteractive.weak_bg_fill = FOND;
    w.noninteractive.corner_radius = CornerRadius::same(0);
    for etat in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        etat.corner_radius = CornerRadius::same(2);
        etat.expansion = 0.0;
    }
    w.inactive.fg_stroke = Stroke::new(1.0, TEXTE);
    w.inactive.bg_stroke = Stroke::new(1.0, BORD);
    w.inactive.bg_fill = Color32::WHITE;
    w.inactive.weak_bg_fill = FOND;
    w.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    w.hovered.bg_stroke = Stroke::new(1.0, ORANGE_FONCE);
    w.hovered.bg_fill = ORANGE;
    w.hovered.weak_bg_fill = ORANGE;
    w.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    w.active.bg_stroke = Stroke::new(1.0, ORANGE_FONCE);
    w.active.bg_fill = ORANGE_FONCE;
    w.active.weak_bg_fill = ORANGE_FONCE;
    w.open.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    w.open.bg_stroke = Stroke::new(1.0, ORANGE_FONCE);
    w.open.bg_fill = ORANGE;
    w.open.weak_bg_fill = ORANGE;
    ctx.set_visuals_of(egui::Theme::Light, v);

    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(10.5)),
            (TextStyle::Body, FontId::proportional(12.5)),
            (TextStyle::Button, FontId::proportional(12.5)),
            (TextStyle::Heading, FontId::new(17.0, gras())),
            (TextStyle::Monospace, FontId::monospace(11.5)),
        ]
        .into();
        s.spacing.item_spacing = vec2(6.0, 4.0);
        s.spacing.button_padding = vec2(8.0, 3.0);
        s.spacing.menu_margin = egui::Margin::same(2);
    });
}

fn melange(a: Color32, b: Color32, t: f32) -> Color32 {
    let c = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(c(a.r(), b.r()), c(a.g(), b.g()), c(a.b(), b.b()))
}

/// Remplit un rectangle à coins arrondis d'un dégradé vertical.
pub fn degrade(ui: &Ui, rect: Rect, arrets: &[(f32, Color32)], rayon: f32) {
    let mut m = Mesh::default();
    let lignes = (rect.height().ceil() as usize).max(2);
    for i in 0..=lignes {
        let t = i as f32 / lignes as f32;
        let y = rect.top() + t * rect.height();
        let depuis_bord = (y - rect.top()).min(rect.bottom() - y);
        let retrait = if depuis_bord < rayon {
            let d = rayon - depuis_bord;
            rayon - (rayon * rayon - d * d).max(0.0).sqrt()
        } else {
            0.0
        };
        let k = arrets.iter().rposition(|a| a.0 <= t).unwrap_or(0).min(arrets.len().saturating_sub(2));
        let (a, b) = (arrets[k], arrets[k + 1]);
        let c = melange(a.1, b.1, ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0));
        m.colored_vertex(pos2(rect.left() + retrait, y), c);
        m.colored_vertex(pos2(rect.right() - retrait, y), c);
        if i > 0 {
            let n = (i * 2) as u32;
            m.add_triangle(n - 2, n - 1, n);
            m.add_triangle(n - 1, n + 1, n);
        }
    }
    ui.painter().add(Shape::mesh(m));
}

fn dessiner_bouton(ui: &Ui, rect: Rect, r: &Response) {
    let (haut, milieu, bas) = if r.is_pointer_button_down_on() {
        (Color32::from_rgb(0xD0, 0xC8, 0xBE), Color32::from_rgb(0xDA, 0xD3, 0xCA), Color32::from_rgb(0xE4, 0xDE, 0xD6))
    } else if r.hovered() {
        (Color32::WHITE, Color32::from_rgb(0xFB, 0xF7, 0xF2), Color32::from_rgb(0xF4, 0xE6, 0xD6))
    } else {
        (Color32::from_rgb(0xFF, 0xFD, 0xFB), Color32::from_rgb(0xF6, 0xF2, 0xEE), Color32::from_rgb(0xE6, 0xE0, 0xD9))
    };
    degrade(ui, rect, &[(0.0, haut), (0.5, milieu), (1.0, bas)], 3.0);
    let trait_ = if r.hovered() { Stroke::new(1.0, ORANGE) } else { Stroke::new(1.0, BORD) };
    ui.painter().rect_stroke(rect, 3.0, trait_, StrokeKind::Inside);
}

/// Bouton classique en relief.
pub fn bouton(ui: &mut Ui, texte: &str) -> Response {
    let police = FontId::proportional(12.5);
    let galee = ui.painter().layout_no_wrap(texte.to_owned(), police, TEXTE);
    let taille = vec2((galee.size().x + 22.0).max(76.0), 25.0);
    let (rect, r) = ui.allocate_exact_size(taille, Sense::click());
    if ui.is_rect_visible(rect) {
        dessiner_bouton(ui, rect, &r);
        let p = rect.center() - galee.size() / 2.0;
        ui.painter().galley(p, galee, TEXTE);
    }
    r
}

/// Bouton d'un groupe où un seul est choisi : enfoncé et en gras quand il est choisi.
pub fn bouton_choix(ui: &mut Ui, texte: &str, choisi: bool, largeur: f32) -> Response {
    let police = if choisi { FontId::new(12.5, gras()) } else { FontId::proportional(12.5) };
    let galee = ui.painter().layout_no_wrap(texte.to_owned(), police, TEXTE);
    let (rect, r) = ui.allocate_exact_size(vec2(largeur, 25.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if choisi {
            let (haut, bas) = (Color32::from_rgb(0xD0, 0xC8, 0xBE), Color32::from_rgb(0xE4, 0xDE, 0xD6));
            degrade(ui, rect, &[(0.0, haut), (1.0, bas)], 3.0);
            ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, ORANGE_FONCE), StrokeKind::Inside);
        } else {
            dessiner_bouton(ui, rect, &r);
        }
        let p = rect.center() - galee.size() / 2.0;
        ui.painter().galley(p, galee, TEXTE);
    }
    r
}

/// Bouton de barre d'outils : icône au-dessus du texte, sans relief tant qu'on ne le survole pas.
pub fn bouton_outil(ui: &mut Ui, icone: &egui::TextureHandle, texte: &str) -> Response {
    let police = FontId::proportional(11.0);
    let galee = ui.painter().layout_no_wrap(texte.to_owned(), police, TEXTE);
    let taille = vec2((galee.size().x + 14.0).max(58.0), 47.0);
    let (rect, r) = ui.allocate_exact_size(taille, Sense::click());
    if ui.is_rect_visible(rect) {
        if r.hovered() || r.is_pointer_button_down_on() {
            dessiner_bouton(ui, rect, &r);
        }
        let image = Rect::from_center_size(pos2(rect.center().x, rect.top() + 17.0), Vec2::splat(24.0));
        ui.painter().image(
            icone.id(),
            image,
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let p = pos2(rect.center().x - galee.size().x / 2.0, rect.top() + 31.0);
        ui.painter().galley(p, galee, TEXTE);
    }
    r
}

/// Trait de séparation vertical de barre d'outils.
pub fn separateur_outils(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(7.0, 40.0), Sense::hover());
    let x = rect.center().x.round();
    ui.painter().vline(x, rect.y_range(), Stroke::new(1.0, BORD));
    ui.painter().vline(x + 1.0, rect.y_range(), Stroke::new(1.0, Color32::WHITE));
}

const LARGEUR_MENU: f32 = 215.0;

/// Ligne de menu : orange au survol, coche éventuelle.
pub fn entree_menu(ui: &mut Ui, texte: &str, coche: Option<bool>) -> Response {
    ui.set_width(LARGEUR_MENU);
    let (rect, r) = ui.allocate_exact_size(vec2(LARGEUR_MENU, 23.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let couleur = if r.hovered() { Color32::WHITE } else { TEXTE };
        if r.hovered() {
            ui.painter().rect_filled(rect, 0.0, ORANGE);
        }
        if coche == Some(true) {
            ui.painter().text(
                pos2(rect.left() + 12.0, rect.center().y),
                Align2::CENTER_CENTER,
                "✓",
                FontId::new(13.0, gras()),
                couleur,
            );
        }
        ui.painter().text(
            pos2(rect.left() + 26.0, rect.center().y),
            Align2::LEFT_CENTER,
            texte,
            FontId::proportional(12.5),
            couleur,
        );
    }
    r
}

/// Cadre à titre gras, façon GtkFrame.
pub fn cadre<R>(ui: &mut Ui, titre: &str, contenu: impl FnOnce(&mut Ui) -> R) -> R {
    ui.label(egui::RichText::new(titre).family(gras()).size(12.5).color(TEXTE));
    let cadre = egui::Frame::new()
        .fill(FOND)
        .stroke(Stroke::new(1.0, BORD))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::symmetric(10, 8));
    cadre.show(ui, |ui| {
        ui.set_width(ui.available_width());
        contenu(ui)
    })
    .inner
}

/// Creux à fond blanc ou noir, façon champ de saisie GTK.
pub fn creux(ui: &Ui, rect: Rect) {
    ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, BORD), StrokeKind::Outside);
    let p = ui.painter();
    p.hline(rect.x_range(), rect.top() - 2.0, Stroke::new(1.0, FOND_SOMBRE));
    p.hline(rect.x_range(), rect.bottom() + 2.0, Stroke::new(1.0, Color32::WHITE));
}

#[derive(Clone, Copy, PartialEq)]
pub enum Bouton {
    Reduire,
    Agrandir,
    Fermer,
}

fn bouton_fenetre(ui: &mut Ui, rect: Rect, genre: Bouton) -> bool {
    let id = ui.scope_id().with(("bouton_fenetre", genre as u8));
    let r = ui.interact(rect, id, Sense::click());
    let (haut, bas) = match (genre, r.hovered()) {
        (Bouton::Fermer, false) => (Color32::from_rgb(0xF0, 0xA0, 0x5E), Color32::from_rgb(0xD0, 0x6A, 0x1C)),
        (Bouton::Fermer, true) => (Color32::from_rgb(0xFF, 0xB8, 0x78), Color32::from_rgb(0xE8, 0x7E, 0x2C)),
        (_, false) => (BRUN_CLAIR, BRUN),
        (_, true) => (Color32::from_rgb(0xDC, 0xBC, 0x98), BRUN_CLAIR),
    };
    degrade(ui, rect, &[(0.0, haut), (1.0, bas)], 3.0);
    let p = ui.painter();
    p.rect_stroke(rect, 3.0, Stroke::new(1.0, BRUN_FONCE), StrokeKind::Inside);
    let c = rect.center();
    let t = Stroke::new(2.0, Color32::WHITE);
    match genre {
        Bouton::Reduire => {
            p.line_segment([pos2(c.x - 4.0, c.y + 4.0), pos2(c.x + 4.0, c.y + 4.0)], t);
        }
        Bouton::Agrandir => {
            let carre = Rect::from_center_size(c, Vec2::splat(9.0));
            p.rect_stroke(carre, 0.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Middle);
        }
        Bouton::Fermer => {
            p.line_segment([pos2(c.x - 4.0, c.y - 4.0), pos2(c.x + 4.0, c.y + 4.0)], t);
            p.line_segment([pos2(c.x + 4.0, c.y - 4.0), pos2(c.x - 4.0, c.y + 4.0)], t);
        }
    }
    r.clicked()
}

fn fond_titre(ui: &Ui, rect: Rect) {
    degrade(
        ui,
        rect,
        &[(0.0, BRUN_CLAIR), (0.45, BRUN), (1.0, BRUN_FONCE)],
        0.0,
    );
    ui.painter().hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, Color32::from_rgb(0xDC, 0xBE, 0x9C)));
}

fn texte_titre(ui: &Ui, pos: Pos2, titre: &str) {
    let police = FontId::new(12.5, gras());
    let ombre = pos + vec2(1.0, 1.0);
    ui.painter().text(ombre, Align2::LEFT_CENTER, titre, police.clone(), Color32::from_rgb(0x4A, 0x34, 0x20));
    ui.painter().text(pos, Align2::LEFT_CENTER, titre, police, Color32::WHITE);
}

/// Barre de titre de la fenêtre principale.
pub fn barre_titre(ui: &mut Ui, icone: &egui::TextureHandle, titre: &str, bloquer_glisser: bool) {
    let ctx = ui.ctx().clone();
    let rect = ui.max_rect();
    fond_titre(ui, rect);
    ui.painter().image(
        icone.id(),
        Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), Vec2::splat(16.0)),
        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    texte_titre(ui, pos2(rect.left() + 29.0, rect.center().y), titre);

    let taille = Vec2::new(22.0, 19.0);
    let boutons_x = rect.right() - 3.0 * 25.0 - 6.0;
    let glisser = Rect::from_min_max(rect.min, pos2(boutons_x, rect.bottom()));
    let r = ui.interact(glisser, ui.scope_id().with("glisser_fenetre"), Sense::click_and_drag());
    let agrandie = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if r.double_clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!agrandie));
    } else if r.is_pointer_button_down_on() && !bloquer_glisser {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }

    for (i, genre) in [Bouton::Reduire, Bouton::Agrandir, Bouton::Fermer].into_iter().enumerate() {
        let x = boutons_x + 3.0 + i as f32 * 25.0;
        let b = Rect::from_min_size(pos2(x, rect.center().y - taille.y / 2.0), taille);
        if bouton_fenetre(ui, b, genre) {
            ctx.send_viewport_cmd(match genre {
                Bouton::Reduire => egui::ViewportCommand::Minimized(true),
                Bouton::Agrandir => egui::ViewportCommand::Maximized(!agrandie),
                Bouton::Fermer => egui::ViewportCommand::Close,
            });
        }
    }
}

/// Barre de titre d'une boîte de dialogue. Renvoie vrai si on clique sur la croix.
pub fn barre_dialogue(ui: &mut Ui, titre: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    fond_titre(ui, rect);
    texte_titre(ui, pos2(rect.left() + 8.0, rect.center().y), titre);
    let b = Rect::from_min_size(pos2(rect.right() - 24.0, rect.top() + 3.0), vec2(20.0, 18.0));
    bouton_fenetre(ui, b, Bouton::Fermer)
}

/// Permet de redimensionner une fenêtre sans bordure système. Renvoie vrai si la souris est sur un bord.
pub fn bords_fenetre(ctx: &egui::Context) -> bool {
    use egui::{CursorIcon as C, ResizeDirection as R};
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return false;
    }
    let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return false };
    let f = ctx.content_rect();
    const M: f32 = 5.0;
    let (g, d) = (p.x < f.left() + M, p.x > f.right() - M);
    let (h, b) = (p.y < f.top() + M, p.y > f.bottom() - M);
    let (dir, curseur) = match (g, d, h, b) {
        (true, _, true, _) => (R::NorthWest, C::ResizeNorthWest),
        (_, true, true, _) => (R::NorthEast, C::ResizeNorthEast),
        (true, _, _, true) => (R::SouthWest, C::ResizeSouthWest),
        (_, true, _, true) => (R::SouthEast, C::ResizeSouthEast),
        (true, ..) => (R::West, C::ResizeWest),
        (_, true, ..) => (R::East, C::ResizeEast),
        (_, _, true, _) => (R::North, C::ResizeNorth),
        (_, _, _, true) => (R::South, C::ResizeSouth),
        _ => return false,
    };
    ctx.set_cursor_icon(curseur);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
    true
}
