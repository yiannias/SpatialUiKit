//! A dashed or dotted rounded outline frame, the look of the Link Lists
//! Proposed and Unlinked rows, shared so no panel copies it.
//!
//! The outline is drawn on a loop that holds a whole number of dashes or dots,
//! so it closes without a seam, and it starts at the same point every time, so
//! the phase is fixed (no animation, no time dependence).

use egui::{Color32, InnerResponse, Margin, Painter, Rect, Shape, Stroke, Ui};

/// How an outline is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlineStyle {
    /// Short strokes with gaps between them.
    Dashed,
    /// Small dots spaced along the outline.
    Dotted,
}

/// Dash length in points at 100%.
pub const DASH_LEN: f32 = 4.0;
/// Gap between dashes in points at 100%.
pub const DASH_GAP: f32 = 3.0;
/// Target distance between dot centres in points at 100%.
pub const DOT_SPACING: f32 = 3.5;
/// Dot radius in points at 100%.
pub const DOT_RADIUS: f32 = 0.75;

/// Corner radius of the outline `outlined` paints.
const OUTLINE_ROUNDING: u8 = 4;

/// Paints a rounded outline of `rect` in `style`, using `stroke.color` and,
/// for dashes, `stroke.width`. The stroke is centred on the outline, which sits
/// inside `rect` so the marks stay within it.
pub fn paint_outline(
    painter: &Painter,
    rect: Rect,
    rounding: u8,
    style: OutlineStyle,
    stroke: Stroke,
) {
    painter.extend(outline_shapes(rect, rounding, style, stroke));
}

/// Lays `add` out in a frame with a small inner margin, then paints the outline
/// round the frame in `color` (1.0 point stroke). The outline paints after the
/// content size is known, so it fits the content.
pub fn outlined<R>(
    ui: &mut Ui,
    style: OutlineStyle,
    color: Color32,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let slot = ui.painter().add(Shape::Noop);
    let inner = egui::Frame::new()
        .inner_margin(Margin::symmetric(4, 2))
        .show(ui, add);
    let stroke = Stroke::new(1.0, color);
    let shapes = outline_shapes(inner.response.rect, OUTLINE_ROUNDING, style, stroke);
    ui.painter().set(slot, Shape::Vec(shapes));
    inner
}

/// The shapes of an outline of `rect`, ready to paint.
fn outline_shapes(rect: Rect, rounding: u8, style: OutlineStyle, stroke: Stroke) -> Vec<Shape> {
    match style {
        OutlineStyle::Dashed => {
            let outline = crate::link_lists::paint::rounded_outline(
                rect.shrink(stroke.width / 2.0),
                f32::from(rounding),
            );
            let period = DASH_LEN + DASH_GAP;
            let len = polyline_length(&outline);
            let factor = if len > 0.0 {
                let n = (len / period).round().max(1.0);
                len / (n * period)
            } else {
                1.0
            };
            dashed_polyline(&outline, stroke, DASH_LEN * factor, DASH_GAP * factor)
        }
        OutlineStyle::Dotted => {
            let outline =
                crate::link_lists::paint::rounded_outline(rect.shrink(DOT_RADIUS), f32::from(rounding));
            let len = polyline_length(&outline);
            let spacing = if len > 0.0 {
                len / (len / DOT_SPACING).round().max(1.0)
            } else {
                DOT_SPACING
            };
            Shape::dotted_line(&outline, stroke.color, spacing, DOT_RADIUS)
        }
    }
}

/// A dashed line through `points` (an open polyline), with dashes `dash`
/// points long and `gap` points apart, in `stroke`. Callers pass their own
/// lengths; the kit's outline passes the scaled [`DASH_LEN`] and [`DASH_GAP`].
/// The one place the kit draws a dashed line.
pub fn dashed_polyline(points: &[egui::Pos2], stroke: Stroke, dash: f32, gap: f32) -> Vec<Shape> {
    Shape::dashed_line(points, stroke, dash, gap)
}

/// The length of an open polyline: the sum of its segment lengths.
fn polyline_length(points: &[egui::Pos2]) -> f32 {
    points.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, RawInput};

    const RED: Color32 = Color32::RED;

    fn shapes_of(rect: Rect, style: OutlineStyle) -> Vec<Shape> {
        let ctx = egui::Context::default();
        let out = crate::layout_output(ctx.run_ui(RawInput::default(), |ui| {
            paint_outline(ui.painter(), rect, 4, style, Stroke::new(1.0, RED));
        }));
        out.shapes.into_iter().map(|c| c.shape).collect()
    }

    fn contains(outer: Rect, inner: Rect) -> bool {
        let tol = 0.6;
        outer.min.x - tol <= inner.min.x
            && outer.min.y - tol <= inner.min.y
            && inner.max.x <= outer.max.x + tol
            && inner.max.y <= outer.max.y + tol
    }

    #[test]
    fn a_dashed_outline_paints_line_segments_inside_the_rect() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(100.0, 20.0));
        let shapes = shapes_of(rect, OutlineStyle::Dashed);
        let segments: Vec<&Shape> = shapes
            .iter()
            .filter(|s| matches!(s, Shape::LineSegment { .. }))
            .collect();
        assert!(!segments.is_empty(), "no dashes painted");
        for s in &shapes {
            let b = s.visual_bounding_rect();
            assert!(contains(rect, b), "{b:?} outside {rect:?}");
        }
    }

    #[test]
    fn a_dotted_outline_paints_only_circles_with_centres_inside_the_rect() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(100.0, 20.0));
        let shapes = shapes_of(rect, OutlineStyle::Dotted);
        assert!(!shapes.is_empty(), "no dots painted");
        for s in &shapes {
            let Shape::Circle(c) = s else {
                panic!("not a circle: {s:?}");
            };
            assert!(rect.contains(c.center), "centre {:?} outside {rect:?}", c.center);
        }
    }

    #[test]
    fn dashed_polyline_paints_dashes_of_the_given_length_along_the_line() {
        let shapes = dashed_polyline(
            &[Pos2::new(0.0, 0.0), Pos2::new(70.0, 0.0)],
            Stroke::new(1.0, RED),
            4.0,
            3.0,
        );
        let dashes: Vec<f32> = shapes
            .iter()
            .map(|s| match s {
                Shape::LineSegment { points, .. } => (points[1] - points[0]).length(),
                other => panic!("not a dash: {other:?}"),
            })
            .collect();
        assert!(dashes.len() >= 2, "expected several dashes, got {}", dashes.len());
        assert!(dashes.iter().all(|len| *len <= 4.0 + 1e-3), "a dash is too long: {dashes:?}");
    }

    #[test]
    fn painting_twice_gives_identical_shapes() {
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(100.0, 20.0));
        for style in [OutlineStyle::Dashed, OutlineStyle::Dotted] {
            let a = format!("{:?}", shapes_of(rect, style));
            let b = format!("{:?}", shapes_of(rect, style));
            assert_eq!(a, b, "{style:?} is not deterministic");
        }
    }

    #[test]
    fn outlined_returns_the_content_response_and_the_outline_covers_it() {
        let ctx = egui::Context::default();
        let mut content = Rect::NOTHING;
        let out = crate::layout_output(ctx.run_ui(RawInput::default(), |ui| {
            let inner = outlined(ui, OutlineStyle::Dashed, RED, |ui| ui.label("Proposed row"));
            content = inner.inner.rect;
            assert!(contains(inner.response.rect, content));
        }));
        let mut bounds = Rect::NOTHING;
        for c in &out.shapes {
            let parts = match &c.shape {
                Shape::Vec(v) => v.clone(),
                other => vec![other.clone()],
            };
            for s in parts {
                if let Shape::LineSegment { stroke, .. } = &s {
                    if stroke.color == RED {
                        bounds = bounds.union(s.visual_bounding_rect());
                    }
                }
            }
        }
        assert!(bounds.is_positive(), "no outline painted");
        assert!(contains(bounds, content), "outline {bounds:?} does not cover {content:?}");
    }
}
