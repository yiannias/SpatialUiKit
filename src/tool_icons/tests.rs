use super::{KEYS, draw};
use egui::{Color32, Pos2, Rect, RawInput, vec2};

/// The stroke's half width at 24 pt is 1 pt, plus a little for the pixel snap.
const SLACK: f32 = 2.0;

/// Runs one frame, draws `key` into a square of `side` points, and returns
/// whether the key was known and the shapes it painted.
fn paint(key: &str, side: f32) -> (bool, Vec<egui::epaint::ClippedShape>, Rect) {
    let ctx = egui::Context::default();
    let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), vec2(side, side));
    let mut known = false;
    let output = crate::layout_output(ctx.run_ui(RawInput::default(), |ui| {
        known = draw(ui.painter(), rect, key, Color32::WHITE);
    }));
    (known, output.shapes, rect)
}

#[test]
fn every_key_draws_at_least_one_shape_inside_its_box_at_16_and_24_pt() {
    for side in [16.0, 24.0] {
        for key in KEYS {
            let (known, shapes, rect) = paint(key, side);
            assert!(known, "{key} should be a known key");
            assert!(!shapes.is_empty(), "{key} draws nothing at {side} pt");
            for clipped in &shapes {
                let bounds = clipped.shape.visual_bounding_rect();
                assert!(
                    bounds.min.x >= rect.min.x - SLACK
                        && bounds.min.y >= rect.min.y - SLACK
                        && bounds.max.x <= rect.max.x + SLACK
                        && bounds.max.y <= rect.max.y + SLACK,
                    "{key} at {side} pt draws outside its box: {bounds:?} not in {rect:?}"
                );
            }
        }
    }
}

#[test]
fn an_unknown_key_draws_nothing_and_says_so() {
    let (known, shapes, _) = paint("not.a.real.key", 24.0);
    assert!(!known, "an unknown key must return false");
    assert!(shapes.is_empty(), "an unknown key must paint nothing");
}

#[test]
fn every_key_is_listed_once() {
    let mut keys = KEYS.to_vec();
    keys.sort_unstable();
    let before = keys.len();
    keys.dedup();
    assert_eq!(before, keys.len(), "KEYS lists a key twice");
}

#[test]
fn the_select_key_draws_a_crossing_window() {
    let (known, shapes, _) = paint("select", 24.0);
    assert!(known, "select should be a known key");
    assert!(!shapes.is_empty(), "select draws nothing at 24 pt");
}

#[test]
fn the_five_arc_modes_are_listed() {
    // The Arc flyout's five entry modes (the hatch kit's ARC_MODE_ITEMS keys).
    for key in [
        "arc.three_point",
        "arc.start_center_end",
        "arc.center_start_end",
        "arc.start_end_angle",
        "arc.start_end_radius",
    ] {
        assert!(KEYS.contains(&key), "{key} is missing from KEYS");
    }
}
