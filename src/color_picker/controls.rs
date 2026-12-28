//! Gradient controls and the ACI grid from the supplied SpatialDrawingBoard picker.

use super::{aci, rgb01_to_u8, rgb_color};

const WHITE: egui::Color32 = egui::Color32::WHITE;
const BLACK: egui::Color32 = egui::Color32::BLACK;
const NEUTRAL: egui::Color32 = egui::Color32::from_gray(150);

/// Hue is in degrees, and saturation and value range from 0 to 1.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Hsv {
    pub(super) h: f32,
    s: f32,
    v: f32,
}

impl Hsv {
    pub(super) fn to_rgb(self) -> [f32; 3] {
        hsv_to_rgb(self.h, self.s, self.v)
    }

    pub(super) fn from_rgb(rgb: [f32; 3]) -> Self {
        let [r, g, b] = rgb;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let h = if delta.abs() < 1e-6 {
            0.0
        } else if max == r {
            60.0 * (((g - b) / delta).rem_euclid(6.0))
        } else if max == g {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };
        let s = if max <= 0.0 { 0.0 } else { delta / max };
        Hsv {
            h: h.rem_euclid(360.0),
            s,
            v: max,
        }
    }

    /// `rgb` as HSV, keeping `last`'s hue where `rgb` is gray, and its
    /// saturation too where `rgb` is black: RGB says neither there.
    pub(super) fn from_rgb_after(rgb: [f32; 3], last: Option<Self>) -> Self {
        let mut hsv = Self::from_rgb(rgb);
        if let Some(last) = last {
            if hsv.s == 0.0 {
                hsv.h = last.h;
            }
            if hsv.v == 0.0 {
                hsv.s = last.s;
            }
        }
        hsv
    }
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let c = v * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r1 + m, g1 + m, b1 + m]
}

fn rgb01_to_color32(rgb: [f32; 3]) -> egui::Color32 {
    rgb_color(rgb01_to_u8(rgb))
}

/// Saturation runs left to right, and value runs upward to full brightness.
pub(super) fn sv_picker(ui: &mut egui::Ui, size: egui::Vec2, hsv: &mut Hsv) {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    if let Some(pos) = resp.interact_pointer_pos() {
        hsv.s = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        hsv.v = (1.0 - (pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    }
    if !ui.is_rect_visible(rect) {
        return;
    }
    let hue_color = rgb01_to_color32(hsv_to_rgb(hsv.h, 1.0, 1.0));
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), WHITE);
    mesh.colored_vertex(rect.right_top(), hue_color);
    mesh.colored_vertex(rect.left_bottom(), BLACK);
    mesh.colored_vertex(rect.right_bottom(), BLACK);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(
        rect,
        2.0,
        ui.visuals().window_stroke(),
        egui::StrokeKind::Outside,
    );

    let cursor = egui::pos2(
        rect.left() + hsv.s * rect.width(),
        rect.top() + (1.0 - hsv.v) * rect.height(),
    );
    paint_cursor(ui, cursor);
}

/// A horizontal hue gradient with a thin line marking the current hue.
pub(super) fn hue_bar(ui: &mut egui::Ui, size: egui::Vec2, hue: &mut f32) {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    if let Some(pos) = resp.interact_pointer_pos() {
        *hue = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0) * 360.0;
    }
    if !ui.is_rect_visible(rect) {
        return;
    }
    paint_hue_gradient(ui, rect);
    let x = rect.left() + (*hue / 360.0) * rect.width();
    ui.painter().line_segment(
        [
            egui::pos2(x, rect.top() - 1.0),
            egui::pos2(x, rect.bottom() + 1.0),
        ],
        (2.0, WHITE),
    );
    ui.painter().line_segment(
        [
            egui::pos2(x, rect.top() - 1.0),
            egui::pos2(x, rect.bottom() + 1.0),
        ],
        (0.75, BLACK),
    );
}

/// A hue sweep across the bar, drawn in twelve segments.
fn paint_hue_gradient(ui: &mut egui::Ui, rect: egui::Rect) {
    const STEPS: usize = 12;
    let mut mesh = egui::Mesh::default();
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let color = rgb01_to_color32(hsv_to_rgb(t * 360.0, 1.0, 1.0));
        let x = rect.left() + t * rect.width();
        mesh.colored_vertex(egui::pos2(x, rect.top()), color);
        mesh.colored_vertex(egui::pos2(x, rect.bottom()), color);
    }
    for i in 0..STEPS as u32 {
        let a = i * 2;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(
        rect,
        2.0,
        ui.visuals().window_stroke(),
        egui::StrokeKind::Outside,
    );
}

/// A vertical value bar, with full brightness at the top.
fn value_bar(ui: &mut egui::Ui, size: egui::Vec2, value: &mut f32, high: egui::Color32) {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    if let Some(pos) = resp.interact_pointer_pos() {
        *value = (1.0 - (pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    }
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), high);
    mesh.colored_vertex(rect.right_top(), high);
    mesh.colored_vertex(rect.left_bottom(), BLACK);
    mesh.colored_vertex(rect.right_bottom(), BLACK);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(
        rect,
        2.0,
        ui.visuals().window_stroke(),
        egui::StrokeKind::Outside,
    );

    let cursor = egui::pos2(rect.center().x, rect.top() + (1.0 - *value) * rect.height());
    paint_cursor(ui, cursor);
}

/// Hue runs across the field, with full saturation at the top.
fn hue_sat_field(ui: &mut egui::Ui, size: egui::Vec2, hsv: &mut Hsv) {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    if let Some(pos) = resp.interact_pointer_pos() {
        hsv.h = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0) * 360.0;
        hsv.s = (1.0 - (pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    }
    if !ui.is_rect_visible(rect) {
        return;
    }
    const STEPS: usize = 24;
    let mut mesh = egui::Mesh::default();
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let x = rect.left() + t * rect.width();
        let hue_color = rgb01_to_color32(hsv_to_rgb(t * 360.0, 1.0, 1.0));
        mesh.colored_vertex(egui::pos2(x, rect.top()), hue_color);
        mesh.colored_vertex(egui::pos2(x, rect.bottom()), NEUTRAL);
    }
    for i in 0..STEPS as u32 {
        let a = i * 2;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(
        rect,
        2.0,
        ui.visuals().window_stroke(),
        egui::StrokeKind::Outside,
    );

    let cursor = egui::pos2(
        rect.left() + (hsv.h / 360.0) * rect.width(),
        rect.top() + (1.0 - hsv.s) * rect.height(),
    );
    paint_cursor(ui, cursor);
}

/// The hue/saturation field and the vertical Value bar share a row.
pub(super) fn hsv_main(ui: &mut egui::Ui, size: egui::Vec2, hsv: &mut Hsv) {
    let slider_w = 28.0;
    let spacing = 8.0;
    let field_w = (size.x - slider_w - spacing).max(60.0);
    ui.horizontal(|ui| {
        // The explicit gap and bar already account for the entire row width.
        ui.spacing_mut().item_spacing.x = 0.0;
        hue_sat_field(ui, egui::vec2(field_w, size.y), hsv);
        ui.add_space(spacing);
        let full_color = rgb01_to_color32(hsv_to_rgb(hsv.h, hsv.s, 1.0));
        value_bar(ui, egui::vec2(slider_w, size.y), &mut hsv.v, full_color);
    });
}

/// One row of a `aci_cell_grid` call -- a rectangle of cells, each an ACI
/// index computed by `index_at(col, row)`, stretched to fill `size`.
/// Shared by all three sections `aci_grid` lays out (the standard-colors
/// row, the main hue/shade grid, and the grays row) so their hit-testing
/// and paint logic doesn't triplicate.
fn aci_cell_grid(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    cols: usize,
    rows: usize,
    selected: Option<u8>,
    index_at: impl Fn(usize, usize) -> u8,
) -> Option<u8> {
    const SPACING: f32 = 2.0;
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return None;
    }
    let cell_w = ((rect.width() - SPACING * (cols as f32 - 1.0).max(0.0)) / cols as f32).max(2.0);
    let cell_h = ((rect.height() - SPACING * (rows as f32 - 1.0).max(0.0)) / rows as f32).max(2.0);
    let hover_pos = ui.ctx().input(|i| i.pointer.hover_pos());

    let mut picked = None;
    for row in 0..rows {
        for col in 0..cols {
            let aci = index_at(col, row);
            let Some((r, g, b)) = aci::aci_to_rgb(aci) else {
                continue;
            };
            let x = rect.left() + col as f32 * (cell_w + SPACING);
            let y = rect.top() + row as f32 * (cell_h + SPACING);
            let cell_rect = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(cell_w, cell_h));
            ui.painter()
                .rect_filled(cell_rect, 1.0, rgb_color([r, g, b]));
            if selected == Some(aci) {
                ui.painter()
                    .rect_stroke(cell_rect, 1.0, (1.5, WHITE), egui::StrokeKind::Outside);
            } else if resp.hovered() && hover_pos.is_some_and(|p| cell_rect.contains(p)) {
                ui.painter().rect_stroke(
                    cell_rect,
                    1.0,
                    (1.0, ui.visuals().strong_text_color()),
                    egui::StrokeKind::Outside,
                );
            }
            if resp.clicked()
                && resp
                    .interact_pointer_pos()
                    .is_some_and(|p| cell_rect.contains(p))
            {
                picked = Some(aci);
            }
        }
    }
    picked
}

/// Three bands follow the ACI palette's layout: 1 to 9, a 24-column by
/// 10-row hue and shade grid (10 to 249), and the six grays (250 to 255).
pub(super) fn aci_grid(ui: &mut egui::Ui, size: egui::Vec2, selected: Option<u8>) -> Option<u8> {
    let spacing = 6.0;
    let standard_h = 26.0;
    let grays_h = 20.0;
    let main_h = (size.y - standard_h - grays_h - spacing * 2.0).max(40.0);

    let standard_pick = aci_cell_grid(
        ui,
        egui::vec2(size.x, standard_h),
        9,
        1,
        selected,
        |col, _row| (col + 1) as u8,
    );
    ui.add_space(spacing);
    let main_pick = aci_cell_grid(
        ui,
        egui::vec2(size.x, main_h),
        24,
        10,
        selected,
        |col, row| (10 + col * 10 + row) as u8,
    );
    ui.add_space(spacing);
    let grays_pick = aci_cell_grid(
        ui,
        egui::vec2(size.x, grays_h),
        6,
        1,
        selected,
        |col, _row| (250 + col) as u8,
    );

    standard_pick.or(main_pick).or(grays_pick)
}

fn paint_cursor(ui: &egui::Ui, cursor: egui::Pos2) {
    ui.painter().circle_stroke(cursor, 4.0, (1.5, WHITE));
    ui.painter().circle_stroke(cursor, 4.0, (0.75, BLACK));
}
