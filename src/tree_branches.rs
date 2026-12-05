//! The one rounded branch shared by every tree: where a parent's trunk turns
//! into a child row.
//!
//! Moved from SpatialDrawingBoard's `sdb_ui::tree_branches` (SDB TASK-488,
//! move-order step 1), where its trees (settings navigation, category
//! manager, sheets, symbols, file places) had drawn the connector two ways, a
//! quarter-circle bend and a square corner; Chris chose the rounded bend for
//! all of them (2026-11-28, TASK-490). It owns pure geometry and one painter
//! call: no state, and no colour of its own. Callers pass the stroke they
//! already take from the theme.

use std::f32::consts::FRAC_PI_2;

/// The polyline for one rounded branch: down the parent's trunk to `radius`
/// above the child's midline, a quarter turn, then a horizontal stub ending
/// at `child_x` (the child's label edge).
///
/// Five points interpolate the turn, so the corner is visibly a bend rather
/// than a right angle at any UI scale. A child stub shorter than the radius
/// is clamped to the end of the curve, keeping the polyline monotonic.
pub fn elbow_points(trunk_x: f32, child_y: f32, child_x: f32, radius: f32) -> Vec<egui::Pos2> {
    let radius = radius.max(0.0);
    let mut points = Vec::with_capacity(6);
    points.push(egui::pos2(trunk_x, child_y - radius));
    for k in 1..=4 {
        let angle = FRAC_PI_2 * k as f32 / 4.0;
        points.push(egui::pos2(
            trunk_x + radius - radius * angle.cos(),
            child_y - radius + radius * angle.sin(),
        ));
    }
    points.push(egui::pos2(child_x.max(trunk_x + radius), child_y));
    points
}

/// Paint one rounded branch. The trunk above and below this child belongs to
/// the caller (a row can have several children hanging off the same trunk).
pub fn paint_elbow(
    painter: &egui::Painter,
    trunk_x: f32,
    child_y: f32,
    child_x: f32,
    radius: f32,
    stroke: impl Into<egui::Stroke>,
) {
    painter.add(egui::Shape::line(
        elbow_points(trunk_x, child_y, child_x, radius),
        stroke.into(),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elbow_points_turn_on_a_quarter_circle_and_reach_the_child() {
        let points = elbow_points(10.0, 50.0, 30.0, 5.0);
        assert_eq!(points.len(), 6);
        assert_eq!(points[0], egui::pos2(10.0, 45.0));
        assert_eq!(points.last(), Some(&egui::pos2(30.0, 50.0)));
        // The first five points lie on the quarter circle centred one radius
        // right and one radius above the child's midline.
        for point in &points[..5] {
            let distance = (point.x - 15.0).hypot(point.y - 45.0);
            assert!(
                (distance - 5.0).abs() < 0.001,
                "{point:?} is off the bend: {distance}"
            );
        }
        // No backtracking: the line only travels right and down.
        for pair in points.windows(2) {
            assert!(pair[1].x >= pair[0].x && pair[1].y >= pair[0].y);
        }
    }

    #[test]
    fn a_short_child_stub_does_not_bend_backwards() {
        let points = elbow_points(10.0, 50.0, 11.0, 5.0);
        assert_eq!(points.last(), Some(&egui::pos2(15.0, 50.0)));
        for pair in points.windows(2) {
            assert!(pair[1].x >= pair[0].x);
        }
    }
}
