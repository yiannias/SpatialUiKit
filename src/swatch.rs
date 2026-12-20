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

/// The gap between a swatch and its text, in points.
const SWATCH_TEXT_GAP: f32 = 6.0;

/// A clickable swatch with `text` beside it (the pen table's colour cell).
/// The text is body size and truncates rather than wrapping. The returned
/// response covers the swatch and the text together.
pub fn color_swatch_with_text(ui: &mut Ui, color: Color32, text: &str) -> Response {
    let swatch = swatch_size(ui);
    let inner = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SWATCH_TEXT_GAP;
        let (rect, _) = ui.allocate_exact_size(swatch, Sense::hover());
        let scale = rect.height() / SWATCH_SIZE.y;
        paint_swatch(ui, rect, color, f32::from(SWATCH_RADIUS) * scale);
        ui.add(egui::Label::new(text).truncate());
    });
    inner.response.interact(Sense::click())
}

/// The colour as "R, G, B" (alpha ignored), for example "255, 128, 0".
pub fn rgb_text(color: Color32) -> String {
    format!("{}, {}, {}", color.r(), color.g(), color.b())
}

/// The AutoCAD colour name for ACI indices 1 to 9; `None` for any other index.
pub fn aci_name(index: u8) -> Option<&'static str> {
    match index {
        1 => Some("Red"),
        2 => Some("Yellow"),
        3 => Some("Green"),
        4 => Some("Cyan"),
        5 => Some("Blue"),
        6 => Some("Magenta"),
        7 => Some("White"),
        8 => Some("Dark Gray"),
        9 => Some("Light Gray"),
        _ => None,
    }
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

    #[test]
    fn rgb_text_reads_r_g_b_and_ignores_alpha() {
        assert_eq!(rgb_text(Color32::from_rgb(255, 128, 0)), "255, 128, 0");
        assert_eq!(rgb_text(Color32::from_rgba_unmultiplied(0, 0, 0, 40)), "0, 0, 0");
    }

    #[test]
    fn aci_names_cover_one_to_nine_only() {
        let names = [
            "Red",
            "Yellow",
            "Green",
            "Cyan",
            "Blue",
            "Magenta",
            "White",
            "Dark Gray",
            "Light Gray",
        ];
        for (i, name) in names.iter().enumerate() {
            assert_eq!(aci_name(i as u8 + 1), Some(*name));
        }
        assert_eq!(aci_name(0), None);
        assert_eq!(aci_name(10), None);
        assert_eq!(aci_name(255), None);
    }

    /// The response covers the swatch and the text beside it.
    #[test]
    fn the_response_is_at_least_swatch_plus_text_wide() {
        let text = "Layer 0 name";
        let (swatch_w, text_w, total_w) = {
            let ctx = egui::Context::default();
            let mut out = (0.0, 0.0, 0.0);
            for _ in 0..2 {
                ctx.run_ui(egui::RawInput::default(), |ui| {
                    let swatch_w = swatch_size(ui).x;
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    let text_w = ui
                        .painter()
                        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
                        .size()
                        .x;
                    let total_w = color_swatch_with_text(ui, Color32::RED, text).rect.width();
                    out = (swatch_w, text_w, total_w);
                })
                .drop_without_applying_deltas();
            }
            out
        };
        assert!(total_w >= swatch_w + SWATCH_TEXT_GAP + text_w - 0.01, "{total_w} vs {swatch_w} + {text_w}");
    }

    /// The outline is the last shape of the swatch part: it comes right
    /// after the swatch fill, before the text.
    #[test]
    fn the_outline_stays_last_for_the_swatch_part() {
        let ctx = egui::Context::default();
        let out = crate::layout_output(ctx.run_ui(egui::RawInput::default(), |ui| {
            color_swatch_with_text(ui, Color32::RED, "Red");
        }));
        let fill_index = out
            .shapes
            .iter()
            .position(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == Color32::RED))
            .expect("the swatch fill was painted");
        let egui::Shape::Rect(outline) = &out.shapes[fill_index + 1].shape else {
            panic!("the shape after the fill is not the outline");
        };
        assert_eq!(outline.stroke.width, 1.0);
        assert_eq!(outline.fill, Color32::TRANSPARENT);
    }
}
