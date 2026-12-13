use super::*;
use egui::{Event, Id, PointerButton, RawInput, Shape as S};
use std::cell::RefCell;

pub(super) const TOP: f32 = 10.0;
pub(super) const LEFT: f32 = 10.0;

pub(super) fn ctx_at(percent: u16) -> egui::Context {
    let ctx = egui::Context::default();
    crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
    ctx
}

/// One frame with contents `width` wide, starting at (LEFT, TOP).
pub(super) fn frame(
    ctx: &egui::Context,
    width: f32,
    events: Vec<Event>,
    body: &mut dyn FnMut(&mut Ui),
) -> egui::FullOutput {
    crate::layout_output(ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 800.0))),
            events,
            ..Default::default()
        },
        |ui| {
            ui.scope_builder(
                UiBuilder::new().max_rect(Rect::from_min_size(
                    Pos2::new(LEFT, TOP),
                    Vec2::new(width, 700.0),
                )),
                |ui| body(ui),
            );
        },
    ))
}

pub(super) fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

pub(super) fn circles(out: &egui::FullOutput) -> Vec<Pos2> {
    fn walk(shape: &S, found: &mut Vec<Pos2>) {
        match shape {
            S::Circle(c) => found.push(c.center),
            S::Vec(v) => v.iter().for_each(|s| walk(s, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for s in &out.shapes {
        walk(&s.shape, &mut found);
    }
    found
}

/// The elbow branches (six-point paths) and the trunk segments among the shapes.
fn branches(out: &egui::FullOutput) -> (usize, usize) {
    fn walk(shape: &S, elbows: &mut usize, trunks: &mut usize) {
        match shape {
            S::LineSegment { points, .. } if points[0].x == points[1].x => *trunks += 1,
            S::Path(p) if p.points.len() == 6 => *elbows += 1,
            S::Vec(v) => v.iter().for_each(|s| walk(s, elbows, trunks)),
            _ => {}
        }
    }
    let (mut elbows, mut trunks) = (0, 0);
    for s in &out.shapes {
        walk(&s.shape, &mut elbows, &mut trunks);
    }
    (elbows, trunks)
}

/// The text of the label painted at `label_x`, with its top-left position.
pub(super) fn texts(out: &egui::FullOutput) -> Vec<(String, Pos2)> {
    fn walk(shape: &S, found: &mut Vec<(String, Pos2)>) {
        match shape {
            S::Text(t) => found.push((t.galley.text().to_owned(), t.pos)),
            S::Vec(v) => v.iter().for_each(|s| walk(s, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for s in &out.shapes {
        walk(&s.shape, &mut found);
    }
    found
}

pub(super) fn control_height(s: f32) -> f32 {
    22.0 * s
}

#[test]
fn the_control_column_starts_at_43_percent_and_never_under_108_points() {
    let cases = [
        (100, 254.0, 109.2),
        (100, 314.0, 135.0),
        (125, 254.0, 135.0),
    ];
    for (percent, width, expected) in cases {
        let ctx = ctx_at(percent);
        let mut found = None;
        let mut body = |ui: &mut Ui| found = Some(PropertyColumns::for_ui(ui));
        frame(&ctx, width, Vec::new(), &mut body);
        let cols = found.expect("the frame ran");
        let offset = cols.control - cols.left;
        assert!(
            (offset - expected).abs() < 0.06,
            "{percent}% at {width} wide: {offset}"
        );
        assert!((cols.right - cols.left - width).abs() < 0.01);
        assert!(
            cols.mark < cols.label
                && cols.label < cols.nested_label
                && cols.nested_label < cols.control
        );
    }
}

#[test]
fn a_full_width_control_starts_and_ends_on_the_column_in_every_row() {
    for percent in [100, 125, 150] {
        for width in [180.0, 254.0, 314.0] {
            let s = percent as f32 / 100.0;
            let ctx = ctx_at(percent);
            let mut found = Vec::new();
            let mut body = |ui: &mut Ui| {
                found.clear();
                let cols = PropertyColumns::for_ui(ui);
                for label in ["Units", "Leader for moved text", "Text rotation"] {
                    let out = PropertyRow::new(label).show(ui, |ui| {
                        let w = ui.available_width();
                        ui.allocate_exact_size(Vec2::new(w, control_height(s)), Sense::hover())
                            .0
                    });
                    found.push((cols.control, cols.right, out.inner));
                }
                for label in ["Precision", "Rounding"] {
                    let out = PropertyRow::new(label).nested(true).show(ui, |ui| {
                        let w = ui.available_width();
                        ui.allocate_exact_size(Vec2::new(w, control_height(s)), Sense::hover())
                            .0
                    });
                    found.push((cols.control, cols.right, out.inner));
                }
            };
            frame(&ctx, width, Vec::new(), &mut body);
            assert_eq!(found.len(), 5);
            for (control, right, rect) in &found {
                assert!(
                    (rect.left() - control).abs() < 0.05 && (rect.right() - right).abs() < 0.05,
                    "{percent}% {width}: {rect:?} is not {control}..{right}"
                );
            }
        }
    }
}

#[test]
fn a_long_label_wraps_to_two_lines_and_a_short_one_does_not() {
    for width in [254.0, 314.0] {
        let ctx = ctx_at(100);
        let mut heights = Vec::new();
        let mut body = |ui: &mut Ui| {
            heights.clear();
            for label in ["Leader for moved text", "Units"] {
                let out = PropertyRow::new(label).show(ui, |_| ());
                heights.push(out.row.height());
            }
        };
        frame(&ctx, width, Vec::new(), &mut body);
        assert_eq!(heights, vec![40.0, 30.0], "at {width} wide");
    }
}

#[test]
fn a_word_too_long_for_the_room_is_cut_with_an_ellipsis() {
    let ctx = ctx_at(100);
    let mut row_heights = Vec::new();
    let mut body = |ui: &mut Ui| {
        row_heights.clear();
        let out =
            PropertyRow::new("Pneumonoultramicroscopicsilicovolcanoconiosis").show(ui, |_| ());
        row_heights.push(out.row.height());
    };
    let out = frame(&ctx, 254.0, Vec::new(), &mut body);
    assert_eq!(row_heights, vec![30.0]);
    let has_ellipsis = texts(&out).iter().any(|(t, _)| t.ends_with('…'));
    assert!(has_ellipsis, "{:?}", texts(&out));
}

#[test]
fn label_mark_and_control_share_one_centre_line() {
    for (percent, width) in [(100, 254.0), (100, 314.0), (125, 254.0)] {
        let ctx = ctx_at(percent);
        let s = percent as f32 / 100.0;
        let mut rows = Vec::new();
        let mut middle = 0.0;
        let mut body = |ui: &mut Ui| {
            rows.clear();
            let font = spacing::row_text_font(ui);
            middle = text_centre::lowercase_middle(ui, &font);
            let out = PropertyRow::new("Units")
                .mark(PropertyMark::Set { reset_to: None })
                .show(ui, |ui| {
                    let w = ui.available_width();
                    ui.allocate_exact_size(Vec2::new(w, control_height(s)), Sense::hover())
                        .0
                });
            rows.push((out.row, out.control));
        };
        let out = frame(&ctx, width, Vec::new(), &mut body);
        let (row, control) = rows[0];
        let centre = row.center().y;
        assert!((control.center().y - centre).abs() < 0.6);
        let dot = circles(&out);
        assert_eq!(dot.len(), 1);
        assert!(
            (dot[0].y - centre).abs() < 0.6,
            "mark {} row {centre}",
            dot[0].y
        );
        // A one-line label's lowercase middle sits on the row's centre line.
        let (_, pos) = texts(&out)
            .into_iter()
            .find(|(t, _)| t == "Units")
            .expect("the label is painted");
        assert!(
            (pos.y + middle - centre).abs() < 0.6,
            "label {} row {centre}",
            pos.y + middle
        );
    }
}

#[test]
fn the_mark_is_on_the_same_centre_for_plain_and_nested_rows() {
    let ctx = ctx_at(100);
    let mut cols_seen = None;
    let mut body = |ui: &mut Ui| {
        cols_seen = Some(PropertyColumns::for_ui(ui));
        PropertyRow::new("Plain")
            .mark(PropertyMark::Set { reset_to: None })
            .show(ui, |_| ());
        nested_rows(ui, |ui, rows| {
            rows.row(
                ui,
                PropertyRow::new("Nested").mark(PropertyMark::Set { reset_to: None }),
                |_| (),
            );
        });
    };
    let out = frame(&ctx, 254.0, Vec::new(), &mut body);
    let cols = cols_seen.expect("the frame ran");
    let dots = circles(&out);
    assert_eq!(dots.len(), 2);
    for dot in dots {
        assert!((dot.x - cols.mark).abs() < 0.01);
    }
}

#[test]
fn the_dot_becomes_the_arrow_on_hover_and_a_click_resets_once() {
    let ctx = ctx_at(100);
    let log: RefCell<Vec<(Rect, bool)>> = RefCell::new(Vec::new());
    let mut body = |ui: &mut Ui| {
        let out = PropertyRow::new("Text size")
            .mark(PropertyMark::Set {
                reset_to: Some("12"),
            })
            .show(ui, |_| ());
        log.borrow_mut().push((out.row, out.reset));
    };
    let first = frame(&ctx, 254.0, Vec::new(), &mut body);
    let row = log.borrow()[0].0;
    let mark = Pos2::new(LEFT + MARK_X, row.center().y);
    assert_eq!(circles(&first).len(), 1, "at rest the mark is a dot");

    let on_row = Pos2::new(row.right() - 30.0, row.center().y);
    let hovered = frame(&ctx, 254.0, vec![Event::PointerMoved(on_row)], &mut body);
    assert!(
        circles(&hovered).is_empty(),
        "on the row the dot is the arrow"
    );

    frame(
        &ctx,
        254.0,
        vec![Event::PointerMoved(mark), press(mark, true)],
        &mut body,
    );
    frame(&ctx, 254.0, vec![press(mark, false)], &mut body);
    frame(&ctx, 254.0, Vec::new(), &mut body);
    let resets: Vec<bool> = log.borrow().iter().map(|(_, r)| *r).collect();
    assert_eq!(resets.iter().filter(|r| **r).count(), 1, "{resets:?}");
}

#[test]
fn a_locked_mark_is_a_still_dot_and_never_resets() {
    let ctx = ctx_at(100);
    let log: RefCell<Vec<(Rect, bool)>> = RefCell::new(Vec::new());
    let mut body = |ui: &mut Ui| {
        let out = PropertyRow::new("Locked")
            .mark(PropertyMark::Locked)
            .show(ui, |_| ());
        log.borrow_mut().push((out.row, out.reset));
    };
    let first = frame(&ctx, 254.0, Vec::new(), &mut body);
    let row = log.borrow()[0].0;
    let mark = Pos2::new(LEFT + MARK_X, row.center().y);
    assert_eq!(circles(&first).len(), 1);
    frame(
        &ctx,
        254.0,
        vec![Event::PointerMoved(mark), press(mark, true)],
        &mut body,
    );
    frame(&ctx, 254.0, vec![press(mark, false)], &mut body);
    assert!(log.borrow().iter().all(|(_, r)| !r));
}

#[test]
fn two_nested_rows_draw_branches_and_one_draws_none() {
    for (count, expected) in [(2, 2), (1, 0)] {
        let ctx = ctx_at(100);
        let mut body = |ui: &mut Ui| {
            PropertyRow::new("Units").show(ui, |_| ());
            nested_rows(ui, |ui, rows| {
                for label in ["Precision", "Rounding"].iter().take(count) {
                    rows.row(ui, PropertyRow::new(label), |_| ());
                }
            });
        };
        let out = frame(&ctx, 254.0, Vec::new(), &mut body);
        let (elbows, trunks) = branches(&out);
        assert_eq!(elbows, expected, "{count} nested rows");
        assert_eq!(trunks, if expected == 0 { 0 } else { 1 });
    }
}

#[test]
fn a_heading_toggles_by_click_and_by_enter() {
    let ctx = ctx_at(100);
    let id = Id::unique("properties_heading_test");
    let opens: RefCell<Vec<bool>> = RefCell::new(Vec::new());
    let mut body = |ui: &mut Ui| {
        opens
            .borrow_mut()
            .push(property_heading(ui, id, "Dimension", false));
    };
    frame(&ctx, 254.0, Vec::new(), &mut body);
    // The heading row: 6 points of space, then a 30 point row.
    let centre = Pos2::new(LEFT + 100.0, TOP + 6.0 + 15.0);
    frame(
        &ctx,
        254.0,
        vec![Event::PointerMoved(centre), press(centre, true)],
        &mut body,
    );
    frame(&ctx, 254.0, vec![press(centre, false)], &mut body);
    assert_eq!(opens.borrow().last(), Some(&true), "{opens:?}");

    ctx.memory_mut(|m| m.request_focus(id));
    frame(&ctx, 254.0, vec![key(Key::Enter)], &mut body);
    assert_eq!(opens.borrow().last(), Some(&false), "{opens:?}");
}

#[test]
fn the_first_frame_matches_the_second() {
    let ctx = ctx_at(125);
    let shown: RefCell<Vec<Rect>> = RefCell::new(Vec::new());
    let mut body = |ui: &mut Ui| {
        shown.borrow_mut().clear();
        property_heading(ui, Id::unique("first_frame_heading"), "Text", true);
        let a = PropertyRow::new("Leader for moved text")
            .mark(PropertyMark::Set {
                reset_to: Some("None"),
            })
            .show(ui, |ui| {
                let w = ui.available_width();
                ui.allocate_exact_size(Vec2::new(w, control_height(1.25)), Sense::hover())
                    .0
            });
        shown.borrow_mut().push(a.row);
        shown.borrow_mut().push(a.control);
        nested_rows(ui, |ui, rows| {
            let b = rows.row(ui, PropertyRow::new("Precision"), |_| ());
            shown.borrow_mut().push(b.row);
            let c = rows.row(ui, PropertyRow::new("Rounding"), |_| ());
            shown.borrow_mut().push(c.row);
        });
    };
    let first = frame(&ctx, 254.0, Vec::new(), &mut body);
    let first_rects = shown.borrow().clone();
    let second = frame(&ctx, 254.0, Vec::new(), &mut body);
    assert_eq!(first_rects, *shown.borrow());
    assert_eq!(first.shapes.len(), second.shapes.len());
    assert_eq!(texts(&first).len(), texts(&second).len());
}

/// The trunk hangs 27 points into the contents, wherever the panel is.
#[test]
fn the_branch_line_follows_the_panel() {
    let ctx = ctx_at(100);
    let mut body = |ui: &mut Ui| {
        PropertyRow::new("Units").show(ui, |_| ());
        nested_rows(ui, |ui, rows| {
            rows.row(ui, PropertyRow::new("Precision"), |_| ());
            rows.row(ui, PropertyRow::new("Rounding"), |_| ());
        });
    };
    let out = frame(&ctx, 254.0, Vec::new(), &mut body);
    let mut trunks = Vec::new();
    fn walk(shape: &S, trunks: &mut Vec<f32>) {
        match shape {
            S::LineSegment { points, .. } if points[0].x == points[1].x => trunks.push(points[0].x),
            S::Vec(v) => v.iter().for_each(|s| walk(s, trunks)),
            _ => {}
        }
    }
    out.shapes.iter().for_each(|s| walk(&s.shape, &mut trunks));
    assert_eq!(trunks, vec![LEFT + 27.0]);
}

/// A control taller than 22 keeps 4 points above and below, as 22 does in 30.
#[test]
fn a_tall_control_keeps_its_room_above_and_below() {
    let ctx = ctx_at(100);
    let row = RefCell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let out = PropertyRow::new("Note").show(ui, |ui| {
            ui.allocate_exact_size(Vec2::new(50.0, 60.0), Sense::hover());
        });
        *row.borrow_mut() = out.row;
    };
    frame(&ctx, 254.0, Vec::new(), &mut body);
    frame(&ctx, 254.0, Vec::new(), &mut body);
    assert!((row.borrow().height() - 68.0).abs() < 0.6, "{row:?}");
}

/// The heading's title is centred by its lowercase middle, like every label
/// and field, not by its line box (which puts it low): its middle is on the
/// fold arrow's centre line.
#[test]
fn a_heading_title_is_centred_by_its_lowercase_middle() {
    for percent in [100, 125, 150] {
        let ctx = ctx_at(percent);
        let s = percent as f32 / 100.0;
        let mut middle = 0.0;
        let mut centre = 0.0;
        let mut body = |ui: &mut Ui| {
            let font = egui::FontId::proportional(TITLE_SIZE * s);
            middle = text_centre::lowercase_middle(ui, &font);
            centre = ui.cursor().top() + (HEADING_GAP + ROW_HEIGHT / 2.0) * s;
            property_heading(ui, Id::unique("centred_heading"), "Appearance", true);
        };
        frame(&ctx, 254.0, Vec::new(), &mut body);
        let out = frame(&ctx, 254.0, Vec::new(), &mut body);
        let (_, pos) = texts(&out)
            .into_iter()
            .find(|(t, _)| t == "Appearance")
            .expect("the title is painted");
        assert!(
            (pos.y + middle - centre).abs() < 0.6,
            "{percent}%: title middle {} row centre {centre}",
            pos.y + middle
        );
    }
}

/// The trunk starts 6 points above the bottom of the parent's row: 9 under
/// the label's middle in a 30 point row (as drawn in the study), and still
/// clear of the second line of a two-line label.
#[test]
fn the_trunk_starts_6_points_above_the_parents_bottom() {
    for (label, percent) in [
        ("Units", 100),
        ("Leader for moved text", 100),
        ("Units", 125),
    ] {
        let s = percent as f32 / 100.0;
        let ctx = ctx_at(percent);
        let parent = RefCell::new(Rect::NOTHING);
        let mut body = |ui: &mut Ui| {
            let out = PropertyRow::new(label).show(ui, |_| ());
            *parent.borrow_mut() = out.row;
            nested_rows(ui, |ui, rows| {
                rows.row(ui, PropertyRow::new("Precision"), |_| ());
                rows.row(ui, PropertyRow::new("Rounding"), |_| ());
            });
        };
        let out = frame(&ctx, 254.0, Vec::new(), &mut body);
        let mut tops = Vec::new();
        fn walk(shape: &S, tops: &mut Vec<f32>) {
            match shape {
                S::LineSegment { points, .. } if points[0].x == points[1].x => {
                    tops.push(points[0].y.min(points[1].y))
                }
                S::Vec(v) => v.iter().for_each(|s| walk(s, tops)),
                _ => {}
            }
        }
        out.shapes.iter().for_each(|s| walk(&s.shape, &mut tops));
        assert_eq!(tops.len(), 1);
        let row = *parent.borrow();
        assert!(
            (row.bottom() - tops[0] - 6.0 * s).abs() < 0.06,
            "{label} at {percent}%: row bottom {} trunk top {}",
            row.bottom(),
            tops[0]
        );
    }
}
