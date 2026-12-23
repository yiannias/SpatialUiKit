//! Pictures drawn on SDB's 32-unit grid, scaled into the 0..100 unit square:
//! Modify's offset, mirror and stretch, polyline, open, sketch, the two zoom
//! pictures, and the five arc entry modes. Copied from SDB's `icons_redraw.rs`.

use super::pen::Pen;

/// One grid unit in the 0..100 square.
const K: f32 = 100.0 / 32.0;

type P = (f32, f32);

fn g(x: f32, y: f32) -> P {
    (x * K, y * K)
}

fn poly(p: &Pen<'_>, pts: &[P], closed: bool) {
    let pts: Vec<P> = pts.iter().map(|&(x, y)| g(x, y)).collect();
    p.path(&pts, closed);
}

fn rect(p: &Pen<'_>, x0: f32, y0: f32, x1: f32, y1: f32) {
    poly(p, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], true);
}

fn line(p: &Pen<'_>, a: P, b: P) {
    p.line(g(a.0, a.1), g(b.0, b.1));
}

fn circle(p: &Pen<'_>, c: P, r: f32) {
    p.circle(g(c.0, c.1), r * K);
}

/// A solid node, a point the user clicks.
fn node(p: &Pen<'_>, c: P, r: f32) {
    p.dot(g(c.0, c.1), r * K);
}

/// An arc about `c` in grid units, in the full colour.
fn arc_g(p: &Pen<'_>, c: P, r: f32, a0: f32, a1: f32) {
    p.path(&p.arc_pts(g(c.0, c.1), r * K, a0, a1), false);
}

/// A construction line in the muted tone.
fn mline(p: &Pen<'_>, a: P, b: P) {
    p.line_in(g(a.0, a.1), g(b.0, b.1), p.muted());
}

fn polar(c: P, r: f32, deg: f32) -> P {
    (
        c.0 + r * deg.to_radians().cos(),
        c.1 + r * deg.to_radians().sin(),
    )
}

/// The arc through start `s`, middle `m` and end `e`, as a solid path.
fn arc_through(p: &Pen<'_>, s: P, m: P, e: P) {
    let d = 2.0 * (s.0 * (m.1 - e.1) + m.0 * (e.1 - s.1) + e.0 * (s.1 - m.1));
    let sq = |q: P| q.0 * q.0 + q.1 * q.1;
    let ux = (sq(s) * (m.1 - e.1) + sq(m) * (e.1 - s.1) + sq(e) * (s.1 - m.1)) / d;
    let uy = (sq(s) * (e.0 - m.0) + sq(m) * (s.0 - e.0) + sq(e) * (m.0 - s.0)) / d;
    let r = (s.0 - ux).hypot(s.1 - uy);
    let ang = |q: P| (q.1 - uy).atan2(q.0 - ux).to_degrees();
    let (a0, am, a1) = (
        ang(s).rem_euclid(360.0),
        ang(m).rem_euclid(360.0),
        ang(e).rem_euclid(360.0),
    );
    let ccw = (am - a0).rem_euclid(360.0) < (a1 - a0).rem_euclid(360.0);
    let sweep = if ccw {
        (a1 - a0).rem_euclid(360.0)
    } else {
        -(a0 - a1).rem_euclid(360.0)
    };
    arc_g(p, (ux, uy), r, a0, a0 + sweep);
}

/// The arc entry sequences. Each has its own silhouette: solid dots are the
/// points you click, rings the centre, and muted lines the construction.
fn arc_seq(p: &Pen<'_>, kind: &str) {
    match kind {
        "three_point" => {
            let (s, m, e) = ((3.0, 24.0), (17.0, 10.0), (29.0, 20.0));
            arc_through(p, s, m, e);
            for q in [s, m, e] {
                node(p, q, 2.4);
            }
        }
        "start_center_end" => {
            arc_g(p, (16.0, 24.0), 13.0, 180.0, 360.0);
            mline(p, (16.0, 24.0), (3.0, 24.0));
            node(p, (3.0, 24.0), 2.4);
            node(p, (29.0, 24.0), 2.4);
            circle(p, (16.0, 24.0), 2.6);
        }
        "center_start_end" => {
            arc_g(p, (5.0, 27.0), 22.0, 270.0, 360.0);
            mline(p, (5.0, 27.0), (27.0, 27.0));
            mline(p, (5.0, 27.0), (5.0, 5.0));
            circle(p, (5.0, 27.0), 2.6);
            node(p, (27.0, 27.0), 2.4);
            node(p, (5.0, 5.0), 2.4);
        }
        "start_end_angle" => {
            let c = (16.0, 15.0);
            arc_g(p, c, 12.0, -215.0, 35.0);
            let (a, b) = (polar(c, 12.0, 35.0), polar(c, 12.0, 145.0));
            mline(p, c, a);
            mline(p, c, b);
            node(p, a, 2.4);
            node(p, b, 2.4);
        }
        _ => {
            // start_end_radius
            let c = (16.0, 34.0);
            arc_g(p, c, 20.0, 225.0, 315.0);
            let (a, b) = (polar(c, 20.0, 225.0), polar(c, 20.0, 315.0));
            mline(p, a, b);
            mline(p, polar(c, 20.0, 255.0), (10.8, 29.5));
            node(p, a, 2.4);
            node(p, b, 2.4);
        }
    }
}

/// The zoom pair's shared magnifier body.
fn magnifier_body(p: &Pen<'_>) {
    circle(p, (12.5, 12.5), 11.0);
    line(p, (20.5, 20.5), (29.0, 29.0));
}

/// Zoom Extents: a whole-drawing outline in the lens.
fn zoom_extents(p: &Pen<'_>) {
    magnifier_body(p);
    rect(p, 8.0, 8.0, 17.0, 17.0);
}

/// Zoom Window: open corner brackets, a window you drag out.
fn zoom_window(p: &Pen<'_>) {
    magnifier_body(p);
    let (x0, y0, x1, y1, a) = (6.5, 6.5, 18.5, 18.5, 4.0);
    for (sx, sy, dx, dy) in [
        (x0, y0, 1.0, 1.0),
        (x1, y0, -1.0, 1.0),
        (x0, y1, 1.0, -1.0),
        (x1, y1, -1.0, -1.0),
    ] {
        poly(p, &[(sx + a * dx, sy), (sx, sy), (sx, sy + a * dy)], false);
    }
}

/// Sketch: a pencil above a wavy scribble.
fn sketch(p: &Pen<'_>) {
    poly(
        p,
        &[
            (6.0, 27.0),
            (8.0, 20.0),
            (21.0, 7.0),
            (25.0, 11.0),
            (12.0, 24.0),
        ],
        true,
    );
    line(p, (8.0, 20.0), (12.0, 24.0));
    poly(
        p,
        &[
            (3.0, 29.0),
            (9.0, 27.0),
            (15.0, 29.0),
            (21.0, 27.0),
            (28.0, 29.0),
        ],
        false,
    );
}

/// Draws the grid picture for `key`. Returns false when this file has no such key.
pub(super) fn draw(p: &Pen<'_>, key: &str) -> bool {
    match key {
        // Offset: the outer L sits up and left of the inner one, so their
        // free ends share one baseline and one edge.
        "offset" => {
            poly(p, &[(3.0, 29.0), (3.0, 3.0), (29.0, 3.0)], false);
            poly(p, &[(10.0, 29.0), (10.0, 10.0), (29.0, 10.0)], false);
        }
        "mirror" => {
            line(p, (16.0, 3.0), (16.0, 29.0));
            poly(p, &[(12.0, 8.0), (12.0, 26.0), (3.0, 26.0)], true);
            poly(p, &[(20.0, 8.0), (20.0, 26.0), (29.0, 26.0)], true);
        }
        "stretch" => {
            rect(p, 4.0, 9.0, 18.0, 23.0);
            line(p, (18.0, 16.0), (29.0, 16.0));
            poly(p, &[(25.0, 12.0), (29.0, 16.0), (25.0, 20.0)], false);
        }
        "arc.three_point" => arc_seq(p, "three_point"),
        "arc.start_center_end" => arc_seq(p, "start_center_end"),
        "arc.center_start_end" => arc_seq(p, "center_start_end"),
        "arc.start_end_angle" => arc_seq(p, "start_end_angle"),
        "arc.start_end_radius" => arc_seq(p, "start_end_radius"),
        // Polyline: a straight run, a quarter turn, a rise, three solid nodes.
        "polyline" => {
            line(p, (3.0, 26.0), (13.0, 26.0));
            arc_g(p, (13.0, 16.0), 10.0, 90.0, 0.0);
            line(p, (23.0, 16.0), (23.0, 5.0));
            for q in [(3.0, 26.0), (13.0, 26.0), (23.0, 5.0)] {
                node(p, q, 2.4);
            }
        }
        // Open: an open folder, with a closed front flap.
        "file.open" => {
            poly(
                p,
                &[
                    (2.0, 29.0),
                    (2.0, 4.0),
                    (12.0, 4.0),
                    (15.0, 8.0),
                    (30.0, 8.0),
                    (30.0, 14.0),
                ],
                false,
            );
            poly(
                p,
                &[(2.0, 29.0), (8.0, 14.0), (30.0, 14.0), (26.0, 29.0)],
                true,
            );
        }
        "zoom_extents" => zoom_extents(p),
        "zoom_window" => zoom_window(p),
        "sketch" => sketch(p),
        _ => return false,
    }
    true
}
