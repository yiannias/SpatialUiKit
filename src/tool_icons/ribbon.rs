//! Ribbon pictures drawn on the 0..100 unit square: file, Draw, Modify and
//! the view commands. Copied from SDB's `icons_ribbon.rs`, so each one matches
//! the ribbon exactly.

use super::pen::Pen;

type P = (f32, f32);

/// A closed square marker, the grip or end-point handle.
fn sq(p: &Pen<'_>, c: P, half: f32) {
    p.path(
        &[
            (c.0 - half, c.1 - half),
            (c.0 + half, c.1 - half),
            (c.0 + half, c.1 + half),
            (c.0 - half, c.1 + half),
        ],
        true,
    );
}

fn rect(p: &Pen<'_>, x0: f32, y0: f32, x1: f32, y1: f32) {
    p.path(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], true);
}

/// A stadium from `a` to `b` with end radius `r`, as one closed outline.
fn pill(p: &Pen<'_>, a: P, b: P, r: f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let ang = dy.atan2(dx).to_degrees();
    let mut pts = p.arc_pts(b, r, ang - 90.0, ang + 90.0);
    pts.extend(p.arc_pts(a, r, ang + 90.0, ang + 270.0));
    p.path(&pts, true);
}

/// A smooth Catmull-Rom curve through `pts`, sampled ten steps per segment.
fn smooth(pts: &[P]) -> Vec<P> {
    let mut out = Vec::new();
    for i in 0..pts.len() - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[(i + 2).min(pts.len() - 1)];
        for k in 0..10 {
            let t = k as f32 / 10.0;
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * ((2.0 * b)
                    + (-a + c) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (-a + 3.0 * b - 3.0 * c + d) * t * t * t)
            };
            out.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    out.push(*pts.last().unwrap());
    out
}

/// Draws the ribbon picture for `key`. Returns false when this file has no such key.
pub(super) fn draw(p: &Pen<'_>, key: &str) -> bool {
    match key {
        "arc" => {
            let c = (88.0, 88.0);
            p.arc(c, 72.0, 187.0, 263.0);
            p.circle((16.0, 88.0), 8.0);
            p.circle((88.0, 16.0), 8.0);
        }
        "array_rect" => {
            rect(p, 14.0, 14.0, 37.0, 36.0);
            rect(p, 52.0, 10.0, 88.0, 42.0);
            rect(p, 14.0, 52.0, 46.0, 86.0);
            rect(p, 52.0, 48.0, 88.0, 86.0);
        }
        "break" => {
            p.path(
                &[
                    (88.0, 10.0),
                    (88.0, 42.0),
                    (52.0, 78.0),
                    (30.0, 72.0),
                    (36.0, 56.0),
                ],
                true,
            );
            p.line((64.0, 46.0), (50.0, 60.0));
            p.line((10.0, 92.0), (28.0, 92.0));
            p.line((46.0, 92.0), (92.0, 92.0));
        }
        "circle" => {
            p.circle((50.0, 50.0), 44.0);
            p.circle((50.0, 50.0), 6.0);
            p.line((54.0, 54.0), (74.0, 74.0));
            p.circle((80.0, 80.0), 7.0);
        }
        "copy" => {
            p.circle((26.0, 26.0), 15.0);
            p.path(&[(50.0, 20.0), (76.0, 20.0), (76.0, 34.0)], false);
            p.path(&[(68.0, 34.0), (84.0, 34.0), (76.0, 46.0)], true);
            p.circle((64.0, 72.0), 15.0);
            p.circle((78.0, 80.0), 15.0);
        }
        "dot" => {
            p.dot((34.0, 38.0), 9.0);
            p.dot((72.0, 54.0), 9.0);
            p.dot((48.0, 80.0), 9.0);
        }
        "ellipse" => {
            // The end point is left off: a closed path returns to its first
            // point on its own, and a repeated point made a spike at the right end.
            let pts: Vec<P> = (0..48)
                .map(|i| {
                    let t = (i as f32 / 48.0) * std::f32::consts::TAU;
                    (50.0 + 42.0 * t.cos(), 52.0 + 28.0 * t.sin())
                })
                .collect();
            p.path(&pts, true);
            sq(p, (50.0, 24.0), 4.5);
            sq(p, (92.0, 58.0), 4.5);
        }
        "extend" => {
            pill(p, (8.0, 52.0), (28.0, 52.0), 4.0);
            sq(p, (44.0, 52.0), 3.5);
            sq(p, (58.0, 52.0), 3.5);
            pill(p, (78.0, 22.0), (68.0, 84.0), 4.0);
        }
        "trim" => {
            pill(p, (8.0, 52.0), (28.0, 52.0), 4.0);
            pill(p, (56.0, 22.0), (46.0, 84.0), 4.0);
            sq(p, (74.0, 52.0), 3.5);
            sq(p, (88.0, 52.0), 3.5);
        }
        "file.new" => {
            p.path(
                &[
                    (48.0, 96.0),
                    (14.0, 96.0),
                    (14.0, 4.0),
                    (54.0, 4.0),
                    (86.0, 30.0),
                    (86.0, 42.0),
                ],
                false,
            );
            p.path(&[(54.0, 4.0), (54.0, 30.0), (86.0, 30.0)], false);
            p.line((62.0, 72.0), (96.0, 72.0));
            p.line((79.0, 55.0), (79.0, 89.0));
        }
        "file.save" => {
            p.path(
                &[
                    (14.0, 10.0),
                    (72.0, 10.0),
                    (90.0, 28.0),
                    (90.0, 90.0),
                    (14.0, 90.0),
                ],
                true,
            );
            p.path(&[(28.0, 10.0), (28.0, 26.0), (46.0, 26.0)], false);
            p.path(
                &[(28.0, 90.0), (28.0, 58.0), (76.0, 58.0), (76.0, 90.0)],
                false,
            );
        }
        "fillet" => {
            p.path(&[(92.0, 92.0), (22.0, 92.0), (22.0, 52.0)], false);
            p.arc((52.0, 52.0), 30.0, 180.0, 270.0);
            p.path(&[(52.0, 22.0), (92.0, 22.0), (92.0, 92.0)], false);
            p.arc((60.0, 60.0), 54.0, 186.0, 262.0);
        }
        "line" => {
            sq(p, (10.0, 90.0), 6.0);
            sq(p, (90.0, 10.0), 6.0);
            p.line((15.0, 85.0), (85.0, 15.0));
        }
        "move" => {
            rect(p, 42.0, 42.0, 58.0, 58.0);
            p.path(
                &[
                    (50.0, 6.0),
                    (62.0, 20.0),
                    (55.0, 20.0),
                    (55.0, 35.0),
                    (45.0, 35.0),
                    (45.0, 20.0),
                    (38.0, 20.0),
                ],
                true,
            );
            p.path(
                &[
                    (50.0, 94.0),
                    (62.0, 80.0),
                    (55.0, 80.0),
                    (55.0, 65.0),
                    (45.0, 65.0),
                    (45.0, 80.0),
                    (38.0, 80.0),
                ],
                true,
            );
            p.path(
                &[
                    (6.0, 50.0),
                    (20.0, 38.0),
                    (20.0, 45.0),
                    (35.0, 45.0),
                    (35.0, 55.0),
                    (20.0, 55.0),
                    (20.0, 62.0),
                ],
                true,
            );
            p.path(
                &[
                    (94.0, 50.0),
                    (80.0, 38.0),
                    (80.0, 45.0),
                    (65.0, 45.0),
                    (65.0, 55.0),
                    (80.0, 55.0),
                    (80.0, 62.0),
                ],
                true,
            );
        }
        "rectangle" => {
            rect(p, 12.0, 14.0, 88.0, 72.0);
            sq(p, (88.0, 14.0), 5.0);
            sq(p, (12.0, 72.0), 5.0);
        }
        "rotate" => {
            p.arc((50.0, 58.0), 36.0, -60.0, 240.0);
            p.path(&[(24.0, 14.0), (46.0, 28.0), (24.0, 44.0)], true);
        }
        "spline" => {
            let curve = smooth(&[(12.0, 88.0), (26.0, 26.0), (72.0, 80.0), (92.0, 12.0)]);
            p.path(&curve, false);
            sq(p, (12.0, 88.0), 5.0);
            sq(p, (26.0, 26.0), 5.0);
            sq(p, (72.0, 80.0), 5.0);
            sq(p, (92.0, 12.0), 5.0);
        }
        _ => return false,
    }
    true
}
