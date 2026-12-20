//! The default button frame: a 1 point highlight around the button that Enter
//! answers, when another button in the dialog is the blue accent action.
//! The caller marks the Enter target; this only draws the frame.

use egui::{CornerRadius, Response, Stroke, StrokeKind, Ui};

/// Paints the default frame around `response`: a 1 point line in the
/// selection colour, drawn just outside the button's edge.
pub fn paint_default_frame(ui: &Ui, response: &Response) {
    let colour = ui.visuals().selection.stroke.color;
    ui.painter().rect_stroke(
        response.rect.expand(0.5),
        CornerRadius::same(5),
        Stroke::new(1.0, colour),
        StrokeKind::Inside,
    );
}

/// Adds `button`, then paints the default frame around it. Returns the
/// button's response, so a click or hover works as for a plain button.
pub fn default_button(ui: &mut Ui, button: egui::Button<'_>) -> Response {
    let response = ui.add(button);
    paint_default_frame(ui, &response);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, Sense, Vec2};

    /// The frame is one 1 point rect stroke in the selection colour, with no
    /// fill, and it contains the button's rect.
    #[test]
    fn paint_default_frame_adds_one_selection_coloured_stroke() {
        let ctx = egui::Context::default();
        let mut rect_ok = None;
        let out = crate::layout_output(ctx.run_ui(egui::RawInput::default(), |ui| {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(80.0, 24.0), Sense::hover());
            assert_eq!(response.rect, rect);
            let selection = ui.visuals().selection.stroke.color;
            paint_default_frame(ui, &response);
            rect_ok = Some((response.rect, selection));
        }));
        let (button_rect, selection) = rect_ok.expect("the ui ran");
        assert_eq!(out.shapes.len(), 1, "{:?}", out.shapes);
        let egui::Shape::Rect(rect) = &out.shapes[0].shape else {
            panic!("the shape is not a rect: {:?}", out.shapes[0].shape);
        };
        assert_eq!(rect.stroke.width, 1.0);
        assert_eq!(rect.stroke.color, selection);
        assert_eq!(rect.fill, Color32::TRANSPARENT);
        assert!(rect.rect.contains_rect(button_rect), "{:?} / {:?}", rect.rect, button_rect);
    }

    /// The button keeps its size and response; the frame does not change layout.
    #[test]
    fn default_button_has_the_same_rect_as_a_plain_button() {
        let measure = |framed: bool| {
            let ctx = egui::Context::default();
            let mut rect = None;
            for _ in 0..2 {
                let _ = crate::layout_output(ctx.run_ui(egui::RawInput::default(), |ui| {
                    let button = egui::Button::new("Apply and Remember");
                    let response = if framed {
                        default_button(ui, button)
                    } else {
                        ui.add(button)
                    };
                    rect = Some(response.rect);
                }));
            }
            rect.expect("the ui ran")
        };
        assert_eq!(measure(true), measure(false));
    }
}
