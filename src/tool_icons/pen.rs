//! The drawing surface for the tool pictures. A picture is authored on a 0..100
//! unit square and mapped into the caller's rect. It follows the glyph standard:
//! the box is a whole number of physical pixels and sits on the pixel grid, and
//! the stroke is 7.5% of the box, snapped to half a pixel, never under one pixel.
//!
//! Copied from SDB's `icons.rs` (`Pen`), with only the methods the pictures use.

use egui::{Color32, Pos2, Rect, Shape, Stroke, epaint::PathShape};

pub(super) struct Pen<'a> {
    pub(super) painter: &'a egui::Painter,
    /// The top-left corner of the largest centred square inside the rect.
    origin: Pos2,
    scale: f32,
    pub(super) color: Color32,
    width: f32,
}

impl<'a> Pen<'a> {
    /// Fits the 0..100 square into the largest whole-pixel square centred in `rect`.
    pub(super) fn new(painter: &'a egui::Painter, rect: Rect, color: Color32) -> Self {
        let ppp = painter.pixels_per_point();
        let side_px = (rect.width().min(rect.height()) * ppp).round().max(1.0);
        let size = side_px / ppp;
        let snap = |v: f32| v.round() / ppp;
        let origin = Pos2::new(
            snap(rect.center().x * ppp - side_px / 2.0),
            snap(rect.center().y * ppp - side_px / 2.0),
        );
        let width_px = ((side_px * 0.075 / 0.5).round() * 0.5).max(1.0);
        Self {
            painter,
            origin,
            scale: size / 100.0,
            color,
            width: width_px / ppp,
        }
    }

    /// The context tone: existing geometry and construction lines (65% alpha).
    pub(super) fn muted(&self) -> Color32 {
        self.color.gamma_multiply(0.65)
    }

    pub(super) fn at(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(
            self.origin.x + x * self.scale,
            self.origin.y + y * self.scale,
        )
    }

    pub(super) fn line(&self, a: (f32, f32), b: (f32, f32)) {
        self.line_in(a, b, self.color);
    }

    /// A straight segment, with its endpoints on the pixel grid.
    pub(super) fn line_in(&self, a: (f32, f32), b: (f32, f32), color: Color32) {
        self.painter.line_segment(
            [self.crisp(a.0, a.1), self.crisp(b.0, b.1)],
            Stroke::new(self.width, color),
        );
    }

    pub(super) fn path(&self, pts: &[(f32, f32)], closed: bool) {
        self.path_in(pts, closed, self.color);
    }

    pub(super) fn path_in(&self, pts: &[(f32, f32)], closed: bool, color: Color32) {
        let n = pts.len();
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.vertex(n, x, y)).collect();
        let stroke = Stroke::new(self.width, color);
        let shape = if closed {
            PathShape::closed_line(pts, stroke)
        } else {
            PathShape::line(pts, stroke)
        };
        self.painter.add(Shape::Path(shape));
    }

    /// A few vertices are straight corners and land on the pixel grid. A long
    /// point list is a curve and keeps its exact position, so a circle stays round.
    fn vertex(&self, count: usize, x: f32, y: f32) -> Pos2 {
        if count <= 12 {
            self.crisp(x, y)
        } else {
            self.at(x, y)
        }
    }

    pub(super) fn fill(&self, pts: &[(f32, f32)], color: Color32) {
        let n = pts.len();
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.vertex(n, x, y)).collect();
        self.painter.add(Shape::Path(PathShape::convex_polygon(
            pts,
            color,
            Stroke::NONE,
        )));
    }

    pub(super) fn circle(&self, c: (f32, f32), r: f32) {
        self.painter.circle_stroke(
            self.crisp(c.0, c.1),
            r * self.scale,
            Stroke::new(self.width, self.color),
        );
    }

    /// A solid node, the point a user clicks.
    pub(super) fn dot(&self, c: (f32, f32), r: f32) {
        self.painter
            .circle_filled(self.crisp(c.0, c.1), r * self.scale, self.color);
    }

    /// Arc points from `a0` to `a1` in degrees, clockwise from east on screen.
    pub(super) fn arc_pts(&self, c: (f32, f32), r: f32, a0: f32, a1: f32) -> Vec<(f32, f32)> {
        let steps = 24;
        (0..=steps)
            .map(|i| {
                let t = a0 + (a1 - a0) * (i as f32 / steps as f32);
                let rad = t.to_radians();
                (c.0 + r * rad.cos(), c.1 + r * rad.sin())
            })
            .collect()
    }

    pub(super) fn arc(&self, c: (f32, f32), r: f32, a0: f32, a1: f32) {
        self.path(&self.arc_pts(c, r, a0, a1), false);
    }

    /// A solid arrowhead at `tip`, pointing away from `from`.
    fn head(&self, tip: (f32, f32), from: (f32, f32), size: f32) {
        let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        let (ux, uy) = (dx / len, dy / len);
        let (px, py) = (-uy, ux);
        let base = (tip.0 - ux * size, tip.1 - uy * size);
        let half = size * 0.42;
        self.fill(
            &[
                tip,
                (base.0 + px * half, base.1 + py * half),
                (base.0 - px * half, base.1 - py * half),
            ],
            self.color,
        );
    }

    /// A line with an arrowhead at `b`.
    pub(super) fn arrow(&self, a: (f32, f32), b: (f32, f32), size: f32) {
        self.line(a, b);
        self.head(b, a, size);
    }

    /// [`Pen::at`], snapped so a stroke of this pen's width lands on whole
    /// pixels: centred on a pixel for an odd pixel width, on a pixel edge for an
    /// even one. Unsnapped, a 1.7 px line blurs across three pixels.
    fn crisp(&self, x: f32, y: f32) -> Pos2 {
        let ppp = self.painter.pixels_per_point();
        let off = if (self.width * ppp).round() as i32 % 2 == 1 {
            0.5
        } else {
            0.0
        };
        let p = self.at(x, y);
        let snap = |v: f32| ((v * ppp - off).round() + off) / ppp;
        Pos2::new(snap(p.x), snap(p.y))
    }
}
