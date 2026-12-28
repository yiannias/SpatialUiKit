//! One close X, one chevron (four directions) and one magnifier for every
//! Spatial app (SDB TASK-350, wave 3 of the glyph library). Each used to be
//! drawn several times with different strokes: four close X's (1.0 / 1.3 px
//! and a text character), seven chevrons (stroked V's at 1.3 / 1.5 px, a filled
//! triangle and font characters) and two magnifiers (1.4 px against the
//! icon library's own). They all follow the glyph standard now:
//!
//! - the box is a whole number of physical pixels, on the pixel grid;
//! - the stroke is 7.5% of the box, snapped to 0.5 px, never under 1.0 px;
//! - straight vertices are snapped so the stroke lands on whole pixels.
//!
//! Geometry is authored in a 0..100 unit square and fills the rectangle it is
//! given, so a caller sizes the glyph by the rectangle. Additive: nothing here
//! changes an existing kit item.

use egui::epaint::PathShape;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

/// The three stroke weights, in physical pixels (SDB TASK-350, wave 5): a
/// hairline for borders and window controls, the regular glyph weight, and a
/// bold weight for the canvas. A glyph computes its own weight from its box
/// ([`glyph_width`]); these are for non-glyph chrome strokes.
pub mod stroke {
    /// Borders, dividers, window controls.
    pub const THIN: f32 = 1.0;
    /// The regular glyph weight at the 18 px reference box (7.5%, snapped).
    pub const REGULAR: f32 = 1.5;
    /// Canvas overlays and markers.
    pub const BOLD: f32 = 2.0;

    /// `px` physical pixels as a logical stroke width on `painter`, so the
    /// line is exactly that many pixels wide at any display scale.
    pub fn px(painter: &egui::Painter, px: f32) -> f32 {
        px / painter.pixels_per_point()
    }
}

/// The glyph standard's stroke for a box of `side` logical points on `painter`,
/// as a logical width: 7.5% of the box in physical pixels, snapped to 0.5 px,
/// never under 1.0 px.
pub fn glyph_width(painter: &Painter, side: f32) -> f32 {
    let ppp = painter.pixels_per_point();
    let side_px = (side * ppp).round().max(1.0);
    ((side_px * 0.075 / 0.5).round() * 0.5).max(1.0) / ppp
}

/// Which way a chevron points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// A glyph's box mapped onto the pixel grid.
struct Frame<'a> {
    painter: &'a Painter,
    origin: Pos2,
    scale: f32,
    width: f32,
}

impl<'a> Frame<'a> {
    fn new(painter: &'a Painter, rect: Rect) -> Self {
        let ppp = painter.pixels_per_point();
        let side_px = (rect.width().min(rect.height()) * ppp).round().max(1.0);
        let snap = |v: f32| v.round() / ppp;
        let origin = Pos2::new(
            snap(rect.center().x * ppp - side_px / 2.0),
            snap(rect.center().y * ppp - side_px / 2.0),
        );
        let side = side_px / ppp;
        Self {
            painter,
            origin,
            scale: side / 100.0,
            width: glyph_width(painter, side),
        }
    }

    /// A unit-space point on the pixel grid, so a stroke of this width lands on
    /// whole pixels (centred on a pixel for an odd pixel width, on a boundary
    /// for an even one).
    fn at(&self, x: f32, y: f32) -> Pos2 {
        let ppp = self.painter.pixels_per_point();
        let off = if (self.width * ppp).round() as i32 % 2 == 1 {
            0.5
        } else {
            0.0
        };
        let p = Pos2::new(
            self.origin.x + x * self.scale,
            self.origin.y + y * self.scale,
        );
        let snap = |v: f32| ((v * ppp - off).round() + off) / ppp;
        Pos2::new(snap(p.x), snap(p.y))
    }

    fn line(&self, a: (f32, f32), b: (f32, f32), color: Color32) {
        self.painter.line_segment(
            [self.at(a.0, a.1), self.at(b.0, b.1)],
            Stroke::new(self.width, color),
        );
    }

    fn path(&self, pts: &[(f32, f32)], color: Color32) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        self.painter
            .add(Shape::line(pts, Stroke::new(self.width, color)));
    }

    /// A vertex of a path with `count` points: a few straight corners land on
    /// the pixel grid; a long point list is a curve and keeps its exact place,
    /// so an arc never goes jagged (SDB's `vertex` rule).
    fn vertex(&self, count: usize, x: f32, y: f32) -> Pos2 {
        if count <= 12 {
            self.at(x, y)
        } else {
            Pos2::new(
                self.origin.x + x * self.scale,
                self.origin.y + y * self.scale,
            )
        }
    }
}

/// The close X, filling `rect`.
pub fn close_x(painter: &Painter, rect: Rect, color: Color32) {
    let f = Frame::new(painter, rect);
    f.line((0.0, 0.0), (100.0, 100.0), color);
    f.line((100.0, 0.0), (0.0, 100.0), color);
}

/// A small filled dot centred in `rect` (an unapplied change after a tree
/// row's name; TASK-409). A drawn mark, not a font pictogram.
pub fn dot(painter: &Painter, rect: Rect, color: Color32) {
    painter.circle_filled(rect.center(), rect.width().min(rect.height()) * 0.22, color);
}

/// A check mark filling `rect` (success; the counterpart of [`close_x`]).
pub fn check(painter: &Painter, rect: Rect, color: Color32) {
    let f = Frame::new(painter, rect);
    f.path(&[(4.0, 54.0), (36.0, 86.0), (96.0, 14.0)], color);
}

/// The unit-space vertices of a chevron pointing `dir`: the standard 28 x 56
/// open "V" centred in the box (the icon library's `nav.*` keys).
pub fn chevron_points(dir: Dir) -> [(f32, f32); 3] {
    match dir {
        Dir::Left => [(62.0, 22.0), (34.0, 50.0), (62.0, 78.0)],
        Dir::Right => [(38.0, 22.0), (66.0, 50.0), (38.0, 78.0)],
        Dir::Up => [(22.0, 62.0), (50.0, 34.0), (78.0, 62.0)],
        Dir::Down => [(22.0, 38.0), (50.0, 66.0), (78.0, 38.0)],
    }
}

/// A chevron pointing `dir` in the box `rect`.
pub fn chevron(painter: &Painter, rect: Rect, dir: Dir, color: Color32) {
    let f = Frame::new(painter, rect);
    f.path(&chevron_points(dir), color);
}

pub(crate) fn chevron_vertices(painter: &Painter, rect: Rect, dir: Dir) -> [Pos2; 3] {
    let frame = Frame::new(painter, rect);
    chevron_points(dir).map(|(x, y)| frame.at(x, y))
}

/// The corner points of a side arrow whose stroke centreline fills `ink`
/// exactly: the apex is at the middle of the edge the arrow points to.
pub fn side_arrow_points(ink: Rect, dir: Dir) -> [Pos2; 3] {
    let (l, r, t, b) = (ink.left(), ink.right(), ink.top(), ink.bottom());
    let (mx, my) = (ink.center().x, ink.center().y);
    match dir {
        Dir::Right => [Pos2::new(l, t), Pos2::new(r, my), Pos2::new(l, b)],
        Dir::Left => [Pos2::new(r, t), Pos2::new(l, my), Pos2::new(r, b)],
        Dir::Down => [Pos2::new(l, t), Pos2::new(mx, b), Pos2::new(r, t)],
        Dir::Up => [Pos2::new(l, b), Pos2::new(mx, t), Pos2::new(r, b)],
    }
}

/// A side arrow (the pod's cue) drawn at its own ink size, `width` points
/// thick. Unlike [`chevron`], the stroke's centreline spans all of `ink`, so
/// a caller sizes the arrow in points (the reference is 4.5 by 8.5 at 100%).
pub fn side_arrow(painter: &Painter, ink: Rect, dir: Dir, color: Color32, width: f32) {
    let pts = side_arrow_points(ink, dir).to_vec();
    painter.add(Shape::line(pts, Stroke::new(width, color)));
}

/// The magnifier's lens centre, radius and handle in the 0..100 unit square;
/// the icon library's zoom family shares them, so every magnifier is one shape.
pub const MAGNIFIER_LENS: ((f32, f32), f32) = ((44.0, 42.0), 26.0);
/// The magnifier's handle, from the lens to the corner.
pub const MAGNIFIER_HANDLE: ((f32, f32), (f32, f32)) = ((63.0, 61.0), (86.0, 84.0));

/// A magnifier filling `rect`: the lens upper-left, the handle to the lower-right.
pub fn magnifier(painter: &Painter, rect: Rect, color: Color32) {
    let f = Frame::new(painter, rect);
    let ((cx, cy), r) = MAGNIFIER_LENS;
    let c = f.at(cx, cy);
    painter.circle_stroke(c, r * f.scale, Stroke::new(f.width, color));
    f.line(MAGNIFIER_HANDLE.0, MAGNIFIER_HANDLE.1, color);
}

/// The "As-Is" marker: twelve small filled dots evenly spaced on a circle of
/// `radius`, starting at the top. Each dot has radius `radius * 0.16`, at
/// least 0.6.
pub fn dotted_ring(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let dot = (radius * 0.16).max(0.6);
    for k in 0..12 {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / 12.0;
        let p = Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin());
        painter.circle_filled(p, dot, color);
    }
}

/// Made on import: ten filled dots of `radius * 0.124` on a ring of `radius *
/// 0.76`, the first at 3 o'clock and then every 36 degrees, around a centre
/// dot of `radius * 0.18`. The Designer's approved shape.
pub fn made_on_import(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    for k in 0..10 {
        let a = k as f32 * std::f32::consts::TAU / 10.0;
        let p = Pos2::new(
            center.x + radius * 0.76 * a.cos(),
            center.y + radius * 0.76 * a.sin(),
        );
        painter.circle_filled(p, radius * 0.124, color);
    }
    painter.circle_filled(center, radius * 0.18, color);
}

/// The two dot centres of a link: `radius * 0.6` either side of `center`.
fn link_ends(center: Pos2, radius: f32) -> (Pos2, Pos2) {
    (
        Pos2::new(center.x - radius * 0.6, center.y),
        Pos2::new(center.x + radius * 0.6, center.y),
    )
}

/// A filled dot of `radius * 0.26` at `p`, the end of a link.
fn link_node(painter: &Painter, p: Pos2, radius: f32, color: Color32) {
    painter.circle_filled(p, radius * 0.26, color);
}

/// Link: two filled dots joined by a straight line at the glyph weight. The
/// dots sit `radius * 0.6` either side of `center`. The Designer's approved
/// shape. The line ends under the dots, so it needs no caps.
pub fn link(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let stroke = Stroke::new(glyph_width(painter, radius * 2.0), color);
    let (a, b) = link_ends(center, radius);
    painter.line_segment([a, b], stroke);
    link_node(painter, a, radius, color);
    link_node(painter, b, radius, color);
}

/// Unlinked: the [`link`] shape with a slash through it. The link line stops
/// `1.6` stroke widths either side of where the slash crosses the centre line,
/// so the slash reads clear. The Designer's approved shape.
pub fn unlinked(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let width = glyph_width(painter, radius * 2.0);
    let stroke = Stroke::new(width, color);
    let (a, b) = link_ends(center, radius);

    // The slash runs from unit (34, 80) to (66, 20) in the 100 unit box.
    let boxed = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    let unit = |x: f32, y: f32| {
        Pos2::new(
            boxed.min.x + x / 100.0 * boxed.width(),
            boxed.min.y + y / 100.0 * boxed.height(),
        )
    };
    let (s0, s1) = (unit(34.0, 80.0), unit(66.0, 20.0));

    // Where the slash crosses the centre line.
    let t = (center.y - s0.y) / (s1.y - s0.y);
    let cross_x = s0.x + t * (s1.x - s0.x);
    let gap = 1.2 * width;

    painter.line_segment([a, Pos2::new(cross_x - gap, center.y)], stroke);
    painter.line_segment([Pos2::new(cross_x + gap, center.y), b], stroke);
    painter.line_segment([s0, s1], stroke);
    // Round ends on the slash.
    painter.circle_filled(s0, width / 2.0, color);
    painter.circle_filled(s1, width / 2.0, color);
    link_node(painter, a, radius, color);
    link_node(painter, b, radius, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painter(ppp: f32) -> (egui::Context, Painter) {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(ppp);
        // The scale applies from the first frame on.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .drop_without_applying_deltas();
        let painter = ctx.layer_painter(egui::LayerId::background());
        (ctx, painter)
    }

    /// 7.5% of the box, snapped to 0.5 px, floor 1.0 px (physical).
    #[test]
    fn the_stroke_follows_the_glyph_standard() {
        for (ppp, side, expect_px) in [
            (1.0, 18.0, 1.5),
            (1.0, 10.0, 1.0),
            (1.0, 24.0, 2.0),
            (1.25, 18.0, 1.5),
            (1.5, 18.0, 2.0),
            (2.0, 18.0, 2.5),
        ] {
            let (_ctx, p) = painter(ppp);
            let w = glyph_width(&p, side) * ppp;
            assert!((w - expect_px).abs() < 1e-4, "ppp {ppp} side {side}: {w}");
        }
    }

    #[test]
    fn a_chevron_stays_inside_its_box_in_every_direction() {
        for dir in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
            for (x, y) in chevron_points(dir) {
                assert!((0.0..=100.0).contains(&x) && (0.0..=100.0).contains(&y));
            }
        }
        assert_eq!(chevron_points(Dir::Left)[1].0, 34.0);
    }

    /// The pod arrow's ink is 4.5 wide and 8.5 tall at 100% text: the
    /// points of the stroke fill that box exactly, whatever the box's place.
    #[test]
    fn the_side_arrow_ink_is_4_5_by_8_5_at_full_text() {
        let ink = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(4.5, 8.5));
        for dir in [Dir::Right, Dir::Left] {
            let pts = side_arrow_points(ink, dir);
            let xs = pts.map(|p| p.x);
            let ys = pts.map(|p| p.y);
            let w = xs.iter().cloned().fold(f32::MIN, f32::max)
                - xs.iter().cloned().fold(f32::MAX, f32::min);
            let h = ys.iter().cloned().fold(f32::MIN, f32::max)
                - ys.iter().cloned().fold(f32::MAX, f32::min);
            assert!(
                (w - 4.5).abs() < 1e-5 && (h - 8.5).abs() < 1e-5,
                "{dir:?}: {w} x {h}"
            );
        }
    }

    #[test]
    fn the_helpers_draw() {
        let (ctx, p) = painter(1.0);
        let rect = Rect::from_min_size(Pos2::new(3.3, 4.7), egui::vec2(18.0, 18.0));
        ctx.run_ui(egui::RawInput::default(), |_| {
            close_x(&p, rect, Color32::WHITE);
            chevron(&p, rect, Dir::Right, Color32::WHITE);
            magnifier(&p, rect, Color32::WHITE);
        })
        .drop_without_applying_deltas();
    }
}

#[cfg(test)]
mod ring_and_link_tests {
    use super::*;
    use egui::{RawInput, Rect, Vec2};

    fn paint(f: fn(&Painter, Pos2, f32, Color32), center: Pos2, radius: f32) -> Vec<Shape> {
        let ctx = egui::Context::default();
        let out = crate::layout_output(ctx.run_ui(RawInput::default(), |ui| {
            f(ui.painter(), center, radius, Color32::RED);
        }));
        out.shapes.into_iter().map(|c| c.shape).collect()
    }

    fn check_inside_box(f: fn(&Painter, Pos2, f32, Color32)) {
        let center = Pos2::new(50.0, 50.0);
        // The ring's dots reach 1.16 x radius, so the box holds up to radius 6.25.
        let radius = 6.0;
        let bx = Rect::from_center_size(center, Vec2::splat(radius * 2.0 + 2.0));
        let shapes = paint(f, center, radius);
        assert!(!shapes.is_empty(), "nothing painted");
        for s in &shapes {
            let b = s.visual_bounding_rect();
            assert!(
                b.min.x >= bx.min.x && b.min.y >= bx.min.y && b.max.x <= bx.max.x && b.max.y <= bx.max.y,
                "{b:?} outside {bx:?}"
            );
        }
    }

    #[test]
    fn every_glyph_paints_inside_its_box() {
        check_inside_box(dotted_ring);
        check_inside_box(made_on_import);
        check_inside_box(link);
    }

    #[test]
    fn dotted_ring_paints_exactly_twelve_circles() {
        let shapes = paint(dotted_ring, Pos2::new(50.0, 50.0), 8.0);
        assert_eq!(shapes.len(), 12);
        assert!(shapes.iter().all(|s| matches!(s, Shape::Circle(_))));
    }

    /// The three new glyphs at the 16 px reference size (radius 8), each inside
    /// a box 2 px larger than the glyph on every side.
    fn check_inside_small_box(f: fn(&Painter, Pos2, f32, Color32)) {
        let center = Pos2::new(50.0, 50.0);
        let radius = 8.0;
        let bx = Rect::from_center_size(center, Vec2::splat(radius * 2.0 + 2.0));
        let shapes = paint(f, center, radius);
        assert!(!shapes.is_empty(), "nothing painted");
        for s in &shapes {
            let b = s.visual_bounding_rect();
            assert!(
                b.min.x >= bx.min.x && b.min.y >= bx.min.y && b.max.x <= bx.max.x && b.max.y <= bx.max.y,
                "{b:?} outside {bx:?}"
            );
        }
    }

    #[test]
    fn the_new_glyphs_paint_inside_a_two_pixel_margin() {
        check_inside_small_box(made_on_import);
        check_inside_small_box(link);
        check_inside_small_box(unlinked);
    }

    #[test]
    fn made_on_import_paints_exactly_eleven_circles() {
        let shapes = paint(made_on_import, Pos2::new(50.0, 50.0), 8.0);
        assert_eq!(shapes.len(), 11);
        assert!(shapes.iter().all(|s| matches!(s, Shape::Circle(_))));
    }

    #[test]
    fn link_paints_two_dots_and_one_line() {
        let shapes = paint(link, Pos2::new(50.0, 50.0), 8.0);
        let circles = shapes.iter().filter(|s| matches!(s, Shape::Circle(_))).count();
        let lines = shapes.iter().filter(|s| matches!(s, Shape::LineSegment { .. })).count();
        assert_eq!(circles, 2);
        assert_eq!(lines, 1);
        assert_eq!(shapes.len(), 3);
    }

    #[test]
    fn unlinked_paints_two_dots_two_pieces_and_a_capped_slash() {
        let shapes = paint(unlinked, Pos2::new(50.0, 50.0), 8.0);
        let circles = shapes.iter().filter(|s| matches!(s, Shape::Circle(_))).count();
        let segs: Vec<_> = shapes
            .iter()
            .filter_map(|s| match s {
                Shape::LineSegment { points, .. } => Some(*points),
                _ => None,
            })
            .collect();
        assert_eq!(circles, 4, "two dots and two round slash ends");
        assert_eq!(segs.len(), 3, "two link pieces and one slash");
        // The link pieces lie on the centre line; the slash does not.
        let level = segs.iter().filter(|p| (p[0].y - 50.0).abs() < 1e-3 && (p[1].y - 50.0).abs() < 1e-3).count();
        assert_eq!(level, 2);
    }
}

// ---- Row and state glyphs (SDB One Look, 2026-12-12) ---------------------
//
// The padlock, the eye and the construction plane, drawn from SDB's approved
// geometry (`sdb_ui_shared::icons`: group.lock, category.lock_inherited,
// category.hidden, plane.construction, plane.construction.3d) and its eye
// (`icons_redraw`: show). Each glyph is first a list of marks in the 0..100
// box, so a test can check the shape without a painter; the painters below
// draw those marks with the glyph standard's stroke.

/// One stroke of a glyph, in the 0..100 unit box.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Mark {
    /// A polyline through `points`; `closed` joins the last point to the first.
    Path { points: Vec<(f32, f32)>, closed: bool },
    /// One straight edge drawn as dashes, in the muted tone (65% of the ink).
    Dashed { a: (f32, f32), b: (f32, f32) },
    /// A filled dot of radius `r`.
    Dot { c: (f32, f32), r: f32 },
    /// A circle outline of radius `r`.
    Ring { c: (f32, f32), r: f32 },
}

/// Samples per arc: the same count SDB uses (25 points, 24 steps).
const ARC_STEPS: usize = 24;

/// The points of an arc about `c` from `a0` to `a1` degrees, measured
/// clockwise from east (y grows downward, so it reads clockwise on screen).
fn arc_points(c: (f32, f32), r: f32, a0: f32, a1: f32) -> Vec<(f32, f32)> {
    (0..=ARC_STEPS)
        .map(|i| {
            let t = a0 + (a1 - a0) * (i as f32 / ARC_STEPS as f32);
            let rad = t.to_radians();
            (c.0 + r * rad.cos(), c.1 + r * rad.sin())
        })
        .collect()
}

fn open(points: Vec<(f32, f32)>) -> Mark {
    Mark::Path { points, closed: false }
}

fn closed(points: Vec<(f32, f32)>) -> Mark {
    Mark::Path { points, closed: true }
}

/// The closed padlock (SDB `group.lock`): a shackle over a body with a keyhole.
pub(crate) fn padlock_marks() -> Vec<Mark> {
    vec![
        open(arc_points((50.0, 44.0), 20.0, 180.0, 360.0)),
        open(vec![(30.0, 44.0), (30.0, 52.0)]),
        open(vec![(70.0, 44.0), (70.0, 52.0)]),
        closed(vec![(22.0, 52.0), (78.0, 52.0), (78.0, 88.0), (22.0, 88.0)]),
        Mark::Dot { c: (50.0, 70.0), r: 7.0 },
    ]
}

/// The padlock held by a parent category (SDB `category.lock_inherited`): the
/// same shackle, the body dashed with no keyhole, so the state reads by shape.
pub(crate) fn padlock_inherited_marks() -> Vec<Mark> {
    vec![
        open(arc_points((50.0, 44.0), 20.0, 180.0, 360.0)),
        open(vec![(30.0, 44.0), (30.0, 52.0)]),
        open(vec![(70.0, 44.0), (70.0, 52.0)]),
        Mark::Dashed { a: (22.0, 52.0), b: (78.0, 52.0) },
        Mark::Dashed { a: (78.0, 52.0), b: (78.0, 88.0) },
        Mark::Dashed { a: (78.0, 88.0), b: (22.0, 88.0) },
        Mark::Dashed { a: (22.0, 88.0), b: (22.0, 52.0) },
    ]
}

/// The open eye (SDB `show`): two almond lids meeting at the corners and a
/// ring pupil. The grid is SDB's 32-unit master grid, scaled to 0..100.
pub(crate) fn eye_marks() -> Vec<Mark> {
    const K: f32 = 100.0 / 32.0;
    let lid = |sign: f32| -> Vec<(f32, f32)> {
        (0..=12)
            .map(|i| {
                let t = i as f32 / 12.0;
                let x = 3.0 + 26.0 * t;
                let y = 16.0 + sign * 9.0 * (std::f32::consts::PI * t).sin();
                (x * K, y * K)
            })
            .collect()
    };
    vec![
        open(lid(-1.0)),
        open(lid(1.0)),
        Mark::Ring { c: (16.0 * K, 16.0 * K), r: 4.0 * K },
    ]
}

/// The eye with a slash (SDB `category.hidden`): two lens arcs, a filled pupil
/// and a slash from corner to corner.
pub(crate) fn eye_slashed_marks() -> Vec<Mark> {
    vec![
        open(arc_points((50.0, 78.0), 46.0, 217.5, 322.5)),
        open(arc_points((50.0, 22.0), 46.0, 37.5, 142.5)),
        Mark::Dot { c: (50.0, 50.0), r: 11.0 },
        open(vec![(18.0, 86.0), (82.0, 14.0)]),
    ]
}

/// A construction plane (SDB `plane.construction`): a diamond with its normal.
pub(crate) fn plane_marks() -> Vec<Mark> {
    vec![
        closed(vec![(50.0, 20.0), (82.0, 40.0), (50.0, 60.0), (18.0, 40.0)]),
        open(vec![(50.0, 60.0), (50.0, 82.0)]),
    ]
}

/// A 3D only construction plane (SDB `plane.construction.3d`): the same
/// diamond and normal, dashed, so the state reads by form.
pub(crate) fn plane_dashed_marks() -> Vec<Mark> {
    vec![
        Mark::Dashed { a: (50.0, 20.0), b: (82.0, 40.0) },
        Mark::Dashed { a: (82.0, 40.0), b: (50.0, 60.0) },
        Mark::Dashed { a: (50.0, 60.0), b: (18.0, 40.0) },
        Mark::Dashed { a: (18.0, 40.0), b: (50.0, 20.0) },
        Mark::Dashed { a: (50.0, 60.0), b: (50.0, 82.0) },
    ]
}

/// Draws `marks` into `rect` in `color`, at the glyph standard's stroke.
fn paint_marks(painter: &Painter, rect: Rect, color: Color32, marks: &[Mark]) {
    let f = Frame::new(painter, rect);
    let muted = color.gamma_multiply(0.65);
    let stroke = Stroke::new(f.width, color);
    for mark in marks {
        match mark {
            Mark::Path { points, closed } => {
                let n = points.len();
                let pts: Vec<Pos2> = points.iter().map(|&(x, y)| f.vertex(n, x, y)).collect();
                let shape = if *closed {
                    PathShape::closed_line(pts, stroke)
                } else {
                    PathShape::line(pts, stroke)
                };
                painter.add(Shape::Path(shape));
            }
            Mark::Dashed { a, b } => {
                let ends = [f.at(a.0, a.1), f.at(b.0, b.1)];
                let dash = 3.0 * f.scale;
                painter.extend(crate::outline::dashed_polyline(
                    &ends,
                    Stroke::new(f.width, muted),
                    dash,
                    dash,
                ));
            }
            Mark::Dot { c, r } => {
                painter.circle_filled(f.at(c.0, c.1), r * f.scale, color);
            }
            Mark::Ring { c, r } => {
                painter.circle_stroke(f.at(c.0, c.1), r * f.scale, stroke);
            }
        }
    }
}

/// The closed padlock filling `rect`.
pub fn padlock(painter: &Painter, rect: Rect, color: Color32) {
    paint_marks(painter, rect, color, &padlock_marks());
}

/// The padlock held by a parent category, filling `rect`: dashed body, no keyhole.
pub fn padlock_inherited(painter: &Painter, rect: Rect, color: Color32) {
    paint_marks(painter, rect, color, &padlock_inherited_marks());
}

/// The open eye filling `rect` (SDB's Show).
pub fn eye(painter: &Painter, rect: Rect, color: Color32) {
    paint_marks(painter, rect, color, &eye_marks());
}

/// The eye with a slash filling `rect` (SDB's hidden category).
pub fn eye_slashed(painter: &Painter, rect: Rect, color: Color32) {
    paint_marks(painter, rect, color, &eye_slashed_marks());
}

/// A construction plane filling `rect`: a diamond with its normal.
pub fn plane(painter: &Painter, rect: Rect, color: Color32) {
    paint_marks(painter, rect, color, &plane_marks());
}

/// A 3D only construction plane filling `rect`: the dashed diamond.
pub fn plane_dashed(painter: &Painter, rect: Rect, color: Color32) {
    paint_marks(painter, rect, color, &plane_dashed_marks());
}
