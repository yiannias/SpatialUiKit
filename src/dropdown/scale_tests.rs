//! The closed control at 100% and 150% text: the corner radius (5 at 100%),
//! the value's text 8 points in from the left, and the arrow's centre 11
//! points in from the right, all scaled with the text. The arrow is drawn on
//! the pixel grid, so its centre may sit half a pixel off its exact mark.
use super::*;
use egui::epaint::{ClippedShape, Shape};
use egui::{Pos2, RawInput};

/// The closed control's rect and its painted shapes, after settled frames at
/// `pct` text and 1 pixel per point.
fn closed(pct: u16) -> (Rect, Vec<ClippedShape>) {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.0);
    crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(pct));
    let mut control = Rect::NOTHING;
    let mut shapes = Vec::new();
    for frame in 0..4 {
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(frame as f64 * 0.05),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                let r = Dropdown::new("scale_probe")
                    .options(["Alpha", "Beta"])
                    .selected(Some(0))
                    .width(160.0)
                    .show(ui);
                control = r.response.rect;
            },
        );
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    (control, shapes)
}

/// The control's outline: the last rect drawn at the control's edges.
fn outline(control: Rect, shapes: &[ClippedShape]) -> egui::epaint::RectShape {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r)
                if (r.rect.min - control.min).length() < 0.5
                    && (r.rect.max - control.max).length() < 0.5 =>
            {
                Some(r.clone())
            }
            _ => None,
        })
        .last()
        .expect("the control paints its outline")
}

#[test]
fn the_closed_control_scales_its_radius_text_inset_and_arrow_with_the_text() {
    for (pct, radius, inset, arrow_in) in [(100_u16, 5_u8, 8.0_f32, 11.0_f32), (150, 8, 12.0, 16.5)]
    {
        let (control, shapes) = closed(pct);
        let outline = outline(control, &shapes);
        assert_eq!(outline.corner_radius.nw, radius, "radius at {pct}%");

        let text_left = shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.text() == "Alpha" => Some(t.pos.x),
                _ => None,
            })
            .expect("the value is painted");
        assert!(
            (text_left - control.left() - inset).abs() < 0.01,
            "at {pct}%: the value starts {} in, expected {inset}",
            text_left - control.left()
        );

        let arrow_x: Vec<f32> = shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Path(p) if p.points.len() == 3 && p.points[0].x > control.center().x => {
                    Some(p.points.iter().map(|q| q.x).sum::<f32>() / 3.0)
                }
                _ => None,
            })
            .collect();
        assert_eq!(arrow_x.len(), 1, "one arrow at {pct}%");
        assert!(
            (control.right() - arrow_x[0] - arrow_in).abs() <= 0.5,
            "at {pct}%: the arrow centre is {} in from the right, expected {arrow_in}",
            control.right() - arrow_x[0]
        );
    }
}
