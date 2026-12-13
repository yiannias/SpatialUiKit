//! The box's size, corner radius, and text inset, at 100% and 150% text.
use super::digit_tests::{glyph_boxes, painted_outline, settle};
use super::*;

/// The painted width of a number field at `pct` text, with `width` if given.
fn number_box_width(pct: u16, width: Option<f32>) -> f32 {
    let id = Id::unique("number_width_field");
    let mut value = 2.5;
    let (shapes, _) = settle(1.0, pct, None, |ui| {
        let mut field = NumberField::new(&mut value, 0.0..=10.0).id(id).decimals(3);
        if let Some(width) = width {
            field = field.width(width);
        }
        field.show(ui)
    });
    painted_outline(&shapes).rect.width()
}

#[test]
fn a_number_field_is_90_wide_at_100_and_135_at_150_percent_text() {
    assert_eq!(number_box_width(100, None), 90.0);
    assert_eq!(number_box_width(150, None), 135.0);
}

#[test]
fn an_explicit_number_field_width_is_used_as_given_at_every_scale() {
    assert_eq!(number_box_width(100, Some(70.0)), 70.0);
    assert_eq!(number_box_width(150, Some(70.0)), 70.0);
}

#[test]
fn the_text_inset_scales_with_the_text() {
    for (pct, expected) in [(100_u16, 8.0_f32), (150, 12.0)] {
        // A text field: the text starts `expected` in from the box's left edge.
        let mut text = String::from("Name");
        let (shapes, _) = settle(1.0, pct, None, |ui| {
            ui.add(ValueField::singleline(&mut text).with(|e| e.desired_width(160.0)))
        });
        let painted = painted_outline(&shapes).rect;
        let glyphs = glyph_boxes(&shapes, 1.0, |c| !c.is_whitespace());
        let left = glyphs.iter().map(|g| g.0).fold(f32::INFINITY, f32::min);
        assert!(
            (left - painted.left() - expected).abs() < 0.01,
            "text field at {pct}%: text starts {} in, expected {expected}",
            left - painted.left()
        );

        // A number field: the figures end `expected` in from the right edge.
        let id = Id::unique("number_inset_field");
        let mut value = 2.5;
        let (shapes, _) = settle(1.0, pct, None, |ui| {
            NumberField::new(&mut value, 0.0..=10.0)
                .id(id)
                .decimals(3)
                .show(ui)
        });
        let painted = painted_outline(&shapes).rect;
        let glyphs = glyph_boxes(&shapes, 1.0, |c| !c.is_whitespace());
        let right = glyphs.iter().map(|g| g.1).fold(f32::NEG_INFINITY, f32::max);
        assert!(
            // The last figure's advance includes its side bearing, so the
            // layout edge reads up to a quarter point past the ink.
            (painted.right() - right - expected).abs() < 0.25,
            "number field at {pct}%: figures end {} in, expected {expected}",
            painted.right() - right
        );
    }
}

#[test]
fn the_box_corner_radius_is_5_at_100_and_scales_with_the_text() {
    for (pct, expected) in [(100_u16, 5_u8), (150, 8)] {
        let mut text = String::from("Name");
        let (shapes, _) = settle(1.0, pct, None, |ui| {
            ui.add(ValueField::singleline(&mut text).with(|e| e.desired_width(160.0)))
        });
        let outline = painted_outline(&shapes);
        assert_eq!(outline.corner_radius.nw, expected, "radius at {pct}%");
        assert_eq!(outline.corner_radius.se, expected, "radius at {pct}%");
    }
}

#[test]
fn a_multiline_field_draws_the_same_box_as_a_one_line_one() {
    for pct in [100_u16, 150] {
        let mut one = String::from("Name");
        let (shapes, _) = settle(1.0, pct, None, |ui| {
            ui.add(ValueField::singleline(&mut one).with(|e| e.desired_width(160.0)))
        });
        let single = painted_outline(&shapes);
        let single_shapes = shapes;
        let mut many = String::from("Name\nMore");
        let (shapes, _) = settle(1.0, pct, None, |ui| {
            ui.add(ValueField::multiline(&mut many).with(|e| e.desired_width(160.0)))
        });
        let multi = painted_outline(&shapes);
        assert_eq!(multi.stroke, single.stroke, "outline at {pct}%");
        assert_eq!(
            multi.corner_radius, single.corner_radius,
            "radius at {pct}%"
        );
        assert_eq!(multi.rect.width(), single.rect.width(), "width at {pct}%");
        assert_eq!(
            box_fill(&shapes, multi.rect),
            box_fill(&single_shapes, single.rect),
            "fill at {pct}%"
        );
        let glyphs = glyph_boxes(&shapes, 1.0, |c| !c.is_whitespace());
        let left = glyphs.iter().map(|g| g.0).fold(f32::INFINITY, f32::min);
        let inset = if pct == 100 { 8.0 } else { 12.0 };
        assert!(
            (left - multi.rect.left() - inset).abs() < 0.01,
            "text inset at {pct}%: {}",
            left - multi.rect.left()
        );
    }
}

/// The fill of the filled box that sits exactly on `rect`.
fn box_fill(shapes: &[egui::epaint::ClippedShape], rect: egui::Rect) -> Option<egui::Color32> {
    shapes.iter().find_map(|c| match &c.shape {
        egui::Shape::Rect(r) if r.fill.a() > 0 && r.rect == rect => Some(r.fill),
        _ => None,
    })
}
