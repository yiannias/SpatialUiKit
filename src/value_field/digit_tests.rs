//! A number field's digits sit by their own middle, at a fractional offset, so
//! the figures are centred in the box at 100%, 125% and 150% of a point's
//! physical pixels, both at rest and while the field has focus (One Look,
//! 2026-12-12: "centred digits").
//!
//! The box measured here is the painted one (the last outline with a 1 point
//! stroke and no fill), and text positions are rounded to the physical pixel
//! grid the way epaint does it when it tessellates a text shape.
use super::*;
use egui::epaint::ClippedShape;
use egui::{Color32, Pos2, RawInput, Rect, Shape, Vec2};

/// Runs three frames at `ppp` and `text_pct` text scale (the last frame is
/// the one measured). `focus` gives the field focus before each frame. Returns
/// the last frame's shapes and the response rect `body` returned.
pub(super) fn settle(
    ppp: f32,
    text_pct: u16,
    focus: Option<Id>,
    mut body: impl FnMut(&mut Ui) -> Response,
) -> (Vec<ClippedShape>, Rect) {
    let ctx = egui::Context::default();
    crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(text_pct));
    ctx.set_pixels_per_point(ppp);
    let mut shapes = Vec::new();
    let mut rect = Rect::NOTHING;
    for frame in 0..3 {
        if let Some(id) = focus {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(frame as f64 * 0.05),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                ..Default::default()
            },
            |ui| {
                rect = body(ui).rect;
            },
        );
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    (shapes, rect)
}

/// The painted box: the last outline with a 1 point stroke and no fill.
pub(super) fn painted_outline(shapes: &[ClippedShape]) -> egui::epaint::RectShape {
    shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.stroke.width == 1.0 && r.fill == Color32::TRANSPARENT => {
                Some(r.clone())
            }
            _ => None,
        })
        .last()
        .expect("the field paints its outline")
}

/// Rounds `v` to the physical pixel grid, as epaint does to a text position.
fn round_px(v: f32, ppp: f32) -> f32 {
    (v * ppp).round() / ppp
}

/// The painted glyphs that pass `keep`, each as (the layout box's left and
/// right, the ink's top and bottom), in points. Text positions are rounded to
/// whole physical pixels first.
pub(super) fn glyph_boxes(
    shapes: &[ClippedShape],
    ppp: f32,
    keep: impl Fn(char) -> bool,
) -> Vec<(f32, f32, f32, f32)> {
    let mut out = Vec::new();
    for shape in shapes {
        let Shape::Text(text) = &shape.shape else {
            continue;
        };
        let origin = Pos2::new(round_px(text.pos.x, ppp), round_px(text.pos.y, ppp));
        for row in &text.galley.rows {
            for glyph in &row.glyphs {
                if !keep(glyph.chr) {
                    continue;
                }
                let left = origin.x + row.pos.x + glyph.pos.x;
                let top = origin.y + row.pos.y + glyph.pos.y + glyph.uv_rect.offset.y;
                out.push((
                    left,
                    left + glyph.advance_width,
                    top,
                    top + glyph.uv_rect.size.y,
                ));
            }
        }
    }
    out
}

/// Where the middle of the painted digits sits and the painted box's middle,
/// in points, at `ppp`, at rest or focused.
fn digit_and_box_middle(ppp: f32, focused: bool) -> (f32, f32) {
    let id = Id::unique("digit_centring_field");
    let mut value = 2.5;
    let (shapes, _) = settle(ppp, 100, focused.then_some(id), |ui| {
        NumberField::new(&mut value, 0.0..=10.0)
            .id(id)
            .decimals(3)
            .show(ui)
    });
    let digits = glyph_boxes(&shapes, ppp, |c| c.is_ascii_digit());
    assert!(!digits.is_empty(), "the field paints its digits");
    let top = digits.iter().map(|g| g.2).fold(f32::INFINITY, f32::min);
    let bottom = digits.iter().map(|g| g.3).fold(f32::NEG_INFINITY, f32::max);
    let (top_bottom_mid, box_mid) = (
        (top + bottom) / 2.0,
        painted_outline(&shapes).rect.center().y,
    );
    (top_bottom_mid, box_mid)
}

#[test]
fn the_digits_are_centred_in_the_box_at_every_scale_at_rest_and_focused() {
    for ppp in [1.0_f32, 1.25, 1.5] {
        for focused in [false, true] {
            let (digits, centre) = digit_and_box_middle(ppp, focused);
            let off_px = (digits - centre).abs() * ppp;
            assert!(
                off_px <= 0.5,
                "at {ppp} pixels per point, focused {focused}: the digits' middle is {off_px:.2} physical pixels from the box's middle"
            );
        }
    }
}

#[test]
fn the_digits_do_not_jump_when_the_field_takes_focus() {
    for ppp in [1.0_f32, 1.25, 1.5] {
        let (rest, _) = digit_and_box_middle(ppp, false);
        let (focused, _) = digit_and_box_middle(ppp, true);
        assert!(
            (rest - focused).abs() * ppp <= 0.5,
            "at {ppp}: the digits move {} px on focus",
            (rest - focused).abs() * ppp
        );
    }
}

#[test]
fn the_response_is_the_painted_box() {
    for ppp in [1.0_f32, 1.25, 1.5] {
        for focused in [false, true] {
            let id = Id::unique("digit_response_field");
            let mut value = 2.5;
            let (shapes, response_rect) = settle(ppp, 100, focused.then_some(id), |ui| {
                NumberField::new(&mut value, 0.0..=10.0)
                    .id(id)
                    .decimals(3)
                    .show(ui)
            });
            let painted = painted_outline(&shapes).rect;
            assert!(
                (response_rect.center().y - painted.center().y).abs() < 0.01
                    && (response_rect.height() - painted.height()).abs() < 0.01,
                "at {ppp}, focused {focused}: the response {response_rect:?} is not the painted box {painted:?}"
            );
        }
    }
}
