//! The shared row button (Chris, 2026-12-12, item 18): a push button that sits
//! in a row beside fields and dropdowns. It is `ROW_CONTROL_HEIGHT` tall, sets
//! its label in the shared row text size, centres the label by its lowercase
//! middle (see `text_centre`), and keeps real padding at each side. Footer
//! buttons are a separate, taller control.

use egui::{Color32, FontId, Response, Sense, Ui, Vec2};

/// Padding between the button's edge and its label, per side, in points.
pub const ROW_BUTTON_SIDE_PAD: f32 = 10.0;

/// The button's size for `label`: the shared row height, and the label's width
/// plus the padding on both sides (never narrower than that).
pub fn row_button_size(ui: &Ui, label: &str) -> Vec2 {
    let font = row_button_font();
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::WHITE)
        .size()
        .x;
    Vec2::new(
        text_w + 2.0 * ROW_BUTTON_SIDE_PAD,
        crate::spacing::ROW_CONTROL_HEIGHT,
    )
}

/// The label font: the shared row text size.
pub fn row_button_font() -> FontId {
    FontId::proportional(crate::spacing::ROW_CONTROL_TEXT_SIZE)
}

/// A row button labelled `label`. Its response is `clicked()` on a click, and
/// it takes no clicks while disabled.
pub fn row_button(ui: &mut Ui, label: &str) -> Response {
    let size = row_button_size(ui, label);
    let sense = if ui.is_enabled() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let state = if !ui.is_enabled() {
            &visuals.widgets.noninteractive
        } else if response.is_pointer_button_down_on() {
            &visuals.widgets.active
        } else if response.hovered() {
            &visuals.widgets.hovered
        } else {
            &visuals.widgets.inactive
        };
        let radius = state.corner_radius;
        ui.painter().rect(
            rect,
            radius,
            state.weak_bg_fill,
            state.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let ink = if ui.is_enabled() {
            state.fg_stroke.color
        } else {
            visuals.weak_text_color()
        };
        let font = row_button_font();
        let galley = ui
            .painter()
            .layout_no_wrap(label.to_owned(), font.clone(), ink);
        // The lowercase middle, not the line box, sits on the button's middle.
        let top = crate::text_centre::line_top_for_lowercase_middle(ui, &font, rect.center().y);
        let left = rect.center().x - galley.size().x / 2.0;
        ui.painter().galley(egui::pos2(left, top), galley, ink);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, RawInput, Rect};

    /// One settled frame of a row button at `ppp`, returning the button's rect
    /// and the text's top and the frame's shapes.
    fn frame(ppp: f32, label: &str, enabled: bool) -> (Rect, Vec<egui::epaint::ClippedShape>) {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(ppp);
        let mut rect = Rect::NOTHING;
        let mut shapes = Vec::new();
        for frame in 0..3 {
            let mut out = ctx.run_ui(
                RawInput {
                    time: Some(frame as f64 * 0.05),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        rect = row_button(ui, label).rect;
                    });
                },
            );
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        (rect, shapes)
    }

    #[test]
    fn a_row_button_is_the_shared_row_height_with_padding_each_side() {
        let (rect, _) = frame(1.0, "Apply", true);
        assert_eq!(rect.height(), crate::spacing::ROW_CONTROL_HEIGHT);
        let text_w = {
            let ctx = egui::Context::default();
            let mut w = 0.0;
            let mut out = ctx.run_ui(RawInput::default(), |ui| {
                w = ui
                    .painter()
                    .layout_no_wrap("Apply".to_owned(), row_button_font(), Color32::WHITE)
                    .size()
                    .x;
            });
            out.textures_delta.clear();
            w
        };
        assert!(
            rect.width() >= text_w + 2.0 * ROW_BUTTON_SIDE_PAD - 0.01,
            "the label keeps its padding each side"
        );
        assert!(ROW_BUTTON_SIDE_PAD >= 10.0);
    }

    #[test]
    fn a_row_button_centres_its_lowercase_middle_at_every_scale() {
        for ppp in [1.0, 1.25, 1.5] {
            let (rect, shapes) = frame(ppp, "continuous", true);
            let text = shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::epaint::Shape::Text(t) => Some(t.pos.y),
                    _ => None,
                })
                .expect("the label is painted");
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut middle = 0.0;
            let mut out = ctx.run_ui(RawInput::default(), |ui| {
                middle = crate::text_centre::lowercase_middle(ui, &row_button_font());
            });
            out.textures_delta.clear();
            assert!(
                (text + middle - rect.center().y).abs() <= 0.75,
                "at {ppp}x the lowercase middle is off the centre"
            );
        }
    }

    #[test]
    fn a_disabled_row_button_takes_no_clicks() {
        let ctx = egui::Context::default();
        let mut sensed = true;
        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            ui.add_enabled_ui(false, |ui| {
                sensed = row_button(ui, "Apply").clicked();
            });
        });
        out.textures_delta.clear();
        assert!(!sensed);
    }
}
