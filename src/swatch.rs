//! A colour swatch for a row: 34 x 22, round 5, with the one control outline
//! (the number field's 1 point line) drawn last, so a dark or a light colour
//! reads the same edge (Chris, 2026-12-12).

use egui::{Color32, CornerRadius, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

/// The swatch's size, in points.
pub const SWATCH_SIZE: Vec2 = Vec2::new(34.0, 22.0);
/// The swatch's corner radius, in points.
pub const SWATCH_RADIUS: u8 = 5;

/// A clickable swatch filled with `color`, outlined in the control line.
pub fn color_swatch(ui: &mut Ui, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(SWATCH_SIZE, Sense::click());
    let radius = CornerRadius::same(SWATCH_RADIUS);
    ui.painter().rect_filled(rect, radius, color);
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, crate::sketch::colors(ui).field_border),
        StrokeKind::Inside,
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The outline is the last thing painted, so the fill can never cover it.
    #[test]
    fn the_outline_is_drawn_last_over_the_fill() {
        let ctx = egui::Context::default();
        let out = crate::layout_output(ctx.run_ui(egui::RawInput::default(), |ui| {
            color_swatch(ui, Color32::RED);
        }));
        let last = out.shapes.last().expect("a shape was painted");
        let egui::Shape::Rect(rect) = &last.shape else {
            panic!("the last shape is not the outline: {:?}", last.shape);
        };
        assert_eq!(rect.stroke.width, 1.0);
        assert_eq!(rect.fill, Color32::TRANSPARENT);
        assert_eq!(rect.corner_radius, CornerRadius::same(SWATCH_RADIUS));
    }

    /// A swatch is the fixed 34 x 22 size, whatever its colour.
    #[test]
    fn the_swatch_has_the_fixed_size() {
        let ctx = egui::Context::default();
        let mut size = Vec2::ZERO;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            size = color_swatch(ui, Color32::BLACK).rect.size();
        })
        .drop_without_applying_deltas();
        assert_eq!(size, SWATCH_SIZE);
    }
}
