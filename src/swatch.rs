//! A colour swatch for a row: 34 x 22, round 5, with the one control outline
//! (the number field's 1 point line) drawn last, so a dark or a light colour
//! reads the same edge (Chris, 2026-12-12).

use egui::{Color32, CornerRadius, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

/// The swatch's size at 100% text, in points: 34 x 22.
pub const SWATCH_SIZE: Vec2 = Vec2::new(34.0, 22.0);
/// The swatch's corner radius at 100% text, in points.
pub const SWATCH_RADIUS: u8 = 5;

/// The swatch's size for `ui`: the row control height, and the width that
/// keeps the 34 : 22 proportion, so it grows with the Text Size setting.
pub fn swatch_size(ui: &Ui) -> Vec2 {
    let font = crate::spacing::row_text_font(ui);
    let height = crate::spacing::row_control_height(ui, &font);
    Vec2::new(height * SWATCH_SIZE.x / SWATCH_SIZE.y, height)
}

/// Paints a swatch into `rect`: `color`, a rounded corner of `radius` points,
/// and the one control outline drawn last. [`color_swatch`] and the small
/// swatch in a control ([`crate::dropdown::ControlSample::swatch`]) share it.
pub fn paint_swatch(ui: &Ui, rect: egui::Rect, color: Color32, radius: f32) {
    let radius = CornerRadius::same(radius.round() as u8);
    ui.painter().rect_filled(rect, radius, color);
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, crate::sketch::control_line(ui)),
        StrokeKind::Inside,
    );
}

/// A clickable swatch filled with `color`, outlined in the control line.
pub fn color_swatch(ui: &mut Ui, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(swatch_size(ui), Sense::click());
    let scale = rect.height() / SWATCH_SIZE.y;
    paint_swatch(ui, rect, color, f32::from(SWATCH_RADIUS) * scale);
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

    /// A swatch is 34 x 22 at 100% text, and grows with the text at 150%
    /// keeping its proportion.
    #[test]
    fn the_swatch_has_the_measured_size_and_grows_with_text() {
        let measure = |scale: u16| {
            let ctx = egui::Context::default();
            crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(scale));
            let mut size = Vec2::ZERO;
            for _ in 0..2 {
                ctx.run_ui(egui::RawInput::default(), |ui| {
                    size = color_swatch(ui, Color32::BLACK).rect.size();
                })
                .drop_without_applying_deltas();
            }
            size
        };
        let base = measure(100);
        assert_eq!(base, SWATCH_SIZE);
        let big = measure(150);
        assert!(big.y > base.y, "{base:?} to {big:?}");
        assert!((big.x / big.y - 34.0 / 22.0).abs() < 0.01);
    }
}
