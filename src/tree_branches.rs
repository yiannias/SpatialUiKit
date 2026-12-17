//! The one rounded branch shared by every tree: where a parent's trunk turns
//! into a child row.
//!
//! Moved from SpatialDrawingBoard's `sdb_ui::tree_branches` (SDB TASK-488,
//! move-order step 1), where its trees (settings navigation, category
//! manager, sheets, symbols, file places) had drawn the connector two ways, a
//! quarter-circle bend and a square corner; Chris chose the rounded bend for
//! all of them (2026-11-28, TASK-490). It owns pure geometry and one painter
//! call: no state, and no colour of its own. Callers pass the stroke they
//! already take from the theme.

use std::f32::consts::FRAC_PI_2;

/// The polyline for one rounded branch: down the parent's trunk to `radius`
/// above the child's midline, a quarter turn, then a horizontal stub ending
/// at `child_x` (the child's label edge).
///
/// Five points interpolate the turn, so the corner is visibly a bend rather
/// than a right angle at any UI scale. A child stub shorter than the radius
/// is clamped to the end of the curve, keeping the polyline monotonic.
pub fn elbow_points(trunk_x: f32, child_y: f32, child_x: f32, radius: f32) -> Vec<egui::Pos2> {
    let radius = radius.max(0.0);
    let mut points = Vec::with_capacity(6);
    points.push(egui::pos2(trunk_x, child_y - radius));
    for k in 1..=4 {
        let angle = FRAC_PI_2 * k as f32 / 4.0;
        points.push(egui::pos2(
            trunk_x + radius - radius * angle.cos(),
            child_y - radius + radius * angle.sin(),
        ));
    }
    points.push(egui::pos2(child_x.max(trunk_x + radius), child_y));
    points
}

/// Paint one rounded branch. The trunk above and below this child belongs to
/// the caller (a row can have several children hanging off the same trunk).
pub fn paint_elbow(
    painter: &egui::Painter,
    trunk_x: f32,
    child_y: f32,
    child_x: f32,
    radius: f32,
    stroke: impl Into<egui::Stroke>,
) {
    painter.add(egui::Shape::line(
        elbow_points(trunk_x, child_y, child_x, radius),
        stroke.into(),
    ));
}

// ---- The root row's capsule ---------------------------------------------
//
// Moved from SpatialDrawingBoard's `sdb_ui::tree_style` (2026-12-16), where
// five windows (Link Manager, Settings, Symbol Editor, Library, Navigator)
// drew one capsule; the design asks for one shared part, not five.

/// Height of a root row's capsule at 100% text and 100% zoom.
pub const ROOT_ROW_HEIGHT: f32 = 20.0;
/// Corner radius of a root row's capsule at 100%.
pub const ROOT_ROW_CORNER: f32 = 4.0;
/// The capsule sits this far in from the list's frame on both sides at 100%.
pub const ROOT_ROW_INSET: f32 = 4.0;
/// Room between the capsule's line and the row's own content (arrow, count,
/// buttons) at 100%: nothing of the row may touch or cross the line.
pub const ROOT_ROW_PAD: f32 = 4.0;

/// The capsule around a tree's root row: [`ROOT_ROW_HEIGHT`] tall at `scale`,
/// corner [`ROOT_ROW_CORNER`], [`ROOT_ROW_INSET`] in from `list`'s frame on
/// both sides, centred on `row`. `scale` is the full factor the window draws
/// at: its zoom times the live text size. An unconstrained Ui can hand out an
/// infinite edge; the row's own is always finite, so it falls back to that.
pub fn root_row_capsule(list: egui::Rect, row: egui::Rect, scale: f32) -> egui::Rect {
    let f = scale.max(0.0);
    let half = ROOT_ROW_HEIGHT * f * 0.5;
    let inset = ROOT_ROW_INSET * f;
    let left = if list.left().is_finite() {
        list.left()
    } else {
        row.left()
    };
    let right = if list.right().is_finite() {
        list.right()
    } else {
        row.right()
    };
    egui::Rect::from_min_max(
        egui::pos2(left + inset, row.center().y - half),
        egui::pos2(right - inset, row.center().y + half),
    )
}

/// Paints the root capsule: one 1 point line, the non-interactive border
/// lifted a step and a half so it reads on the list's fill.
pub fn paint_root_row_capsule(ui: &egui::Ui, rect: egui::Rect, scale: f32) {
    let stroke = egui::Stroke::new(
        1.0,
        ui.visuals()
            .widgets
            .noninteractive
            .bg_stroke
            .color
            .gamma_multiply(1.5),
    );
    ui.painter().rect_stroke(
        rect,
        (ROOT_ROW_CORNER * scale.max(0.0)).round() as u8,
        stroke,
        egui::StrokeKind::Inside,
    );
}

/// A tree's root row inside the shared capsule. `add` draws the row in a Ui
/// narrower than the list by the capsule's inset and padding on both sides,
/// and at least the capsule's height plus a point of air, so the arrow, the
/// trailing count or button, and the text all sit inside the line and the
/// capsule is never cut off at the top. `fill` paints behind the row, inside
/// the capsule (a picked row). Returns what `add` returned, the row's rect
/// (for hanging a branch), and the capsule.
pub fn root_row<R>(
    ui: &mut egui::Ui,
    scale: f32,
    fill: Option<egui::Color32>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> (R, egui::Rect, egui::Rect) {
    let f = scale.max(0.0);
    let list = ui.max_rect();
    let room = ui.available_rect_before_wrap();
    let pad = (ROOT_ROW_INSET + ROOT_ROW_PAD) * f;
    let left = if list.left().is_finite() {
        list.left()
    } else {
        room.left()
    };
    let right = if list.right().is_finite() {
        list.right()
    } else {
        room.right()
    };
    let row_room = egui::Rect::from_min_max(
        egui::pos2(left + pad, room.top()),
        egui::pos2((right - pad).max(left + pad), room.bottom()),
    );
    let shape = ui.painter().add(egui::Shape::Noop);
    let height = (ROOT_ROW_HEIGHT + 2.0) * f;
    let inner = ui.scope_builder(egui::UiBuilder::new().max_rect(row_room), |ui| {
        let tall = ui.spacing().interact_size.y.max(height);
        ui.spacing_mut().interact_size.y = tall;
        ui.set_min_height(tall);
        add(ui)
    });
    let row = inner.response.rect;
    let cap = root_row_capsule(list, row, f);
    if let Some(color) = fill {
        ui.painter().set(
            shape,
            egui::Shape::rect_filled(cap, (ROOT_ROW_CORNER * f).round() as u8, color),
        );
    }
    paint_root_row_capsule(ui, cap, f);
    (inner.inner, row, cap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elbow_points_turn_on_a_quarter_circle_and_reach_the_child() {
        let points = elbow_points(10.0, 50.0, 30.0, 5.0);
        assert_eq!(points.len(), 6);
        assert_eq!(points[0], egui::pos2(10.0, 45.0));
        assert_eq!(points.last(), Some(&egui::pos2(30.0, 50.0)));
        // The first five points lie on the quarter circle centred one radius
        // right and one radius above the child's midline.
        for point in &points[..5] {
            let distance = (point.x - 15.0).hypot(point.y - 45.0);
            assert!(
                (distance - 5.0).abs() < 0.001,
                "{point:?} is off the bend: {distance}"
            );
        }
        // No backtracking: the line only travels right and down.
        for pair in points.windows(2) {
            assert!(pair[1].x >= pair[0].x && pair[1].y >= pair[0].y);
        }
    }

    #[test]
    fn a_short_child_stub_does_not_bend_backwards() {
        let points = elbow_points(10.0, 50.0, 11.0, 5.0);
        assert_eq!(points.last(), Some(&egui::pos2(15.0, 50.0)));
        for pair in points.windows(2) {
            assert!(pair[1].x >= pair[0].x);
        }
    }

    fn frame(ctx: &egui::Context, body: &mut dyn FnMut(&mut egui::Ui)) -> egui::FullOutput {
        crate::layout_output(ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::Vec2::splat(400.0),
                )),
                ..Default::default()
            },
            |ui| body(ui),
        ))
    }

    /// The root row: the capsule is 20 tall and corner 4 at 100%, grows with
    /// the scale, sits 4 in from the list on both sides, and the row's own
    /// content sits inside its line, never on it and never cut off at the top.
    #[test]
    fn the_root_row_keeps_its_content_inside_a_20_tall_capsule() {
        for scale in [1.0_f32, 1.5] {
            let ctx = egui::Context::default();
            crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
            let mut list = egui::Rect::NOTHING;
            let mut seen = None;
            let fill = egui::Color32::from_rgb(20, 40, 60);
            let mut body = |ui: &mut egui::Ui| {
                list = ui.max_rect();
                seen = Some(root_row(ui, scale, Some(fill), |ui| {
                    ui.horizontal(|ui| {
                        let name = ui.label("Name").rect;
                        let count = ui
                            .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label("12").rect
                            })
                            .inner;
                        (name, count)
                    })
                    .inner
                }));
            };
            frame(&ctx, &mut body);
            let out = frame(&ctx, &mut body);
            let ((name, count), row, cap) = seen.unwrap();
            assert!(
                (cap.height() - ROOT_ROW_HEIGHT * scale).abs() < 0.01,
                "{scale}: {cap:?}"
            );
            assert!((cap.left() - list.left() - ROOT_ROW_INSET * scale).abs() < 0.01);
            assert!((list.right() - cap.right() - ROOT_ROW_INSET * scale).abs() < 0.01);
            assert!(row.height() >= cap.height(), "{scale}: {row:?} {cap:?}");
            for part in [name, count] {
                assert!(
                    cap.contains_rect(part),
                    "{scale}: {part:?} is not inside {cap:?}"
                );
                assert!(part.left() >= cap.left() + ROOT_ROW_PAD * scale - 0.01);
                assert!(part.right() <= cap.right() - ROOT_ROW_PAD * scale + 0.01);
            }
            let filled = out.shapes.iter().any(
                |s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == fill && r.rect == cap),
            );
            assert!(filled, "{scale}: the picked fill is inside the capsule");
        }
    }
}
