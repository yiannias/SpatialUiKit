//! The two-by-two block: a label over one framed control, the mark at the
//! label's right end, no third line.

use super::tests::{circles, ctx_at, frame, press, texts, LEFT, TOP};
use super::*;
use egui::{Event, Pos2, Rect, Sense, Vec2};
use std::cell::RefCell;

type Seen = Vec<(Rect, Rect)>;

/// Four tiles, as Appearance: Color, Lineweight, Pattern, Transparency.
fn appearance(ui: &mut Ui, marks: [PropertyMark<'_>; 4], seen: &mut Seen) -> Vec<bool> {
    let s = crate::theme::current_text_scale(ui);
    let mut resets = Vec::new();
    property_tiles(ui, |ui, tiles| {
        for (label, mark) in ["Color", "Lineweight", "Pattern", "Transparency"]
            .into_iter()
            .zip(marks)
        {
            let out = tiles.tile(ui, PropertyTile::new(label).mark(mark), |ui| {
                let w = ui.available_width();
                ui.allocate_exact_size(Vec2::new(w, 22.0 * s), Sense::hover())
                    .0
            });
            seen.push((out.tile, out.inner));
            resets.push(out.reset);
        }
    });
    resets
}

const NO_MARKS: [PropertyMark<'static>; 4] = [PropertyMark::None; 4];

fn tiles_at(percent: u16, width: f32) -> Seen {
    let ctx = ctx_at(100);
    let seen = RefCell::new(Vec::new());
    let mut body = |ui: &mut Ui| {
        seen.borrow_mut().clear();
        crate::window_zoom::apply(ui, percent as f32 / 100.0);
        appearance(ui, NO_MARKS, &mut seen.borrow_mut());
    };
    frame(&ctx, width, Vec::new(), &mut body);
    frame(&ctx, width, Vec::new(), &mut body);
    seen.into_inner()
}

#[test]
fn two_by_two_at_300_wide_at_100_and_125_percent() {
    for (percent, width) in [(100, 254.0), (125, 254.0), (100, 314.0)] {
        let s = percent as f32 / 100.0;
        let seen = tiles_at(percent, width);
        assert_eq!(seen.len(), 4);
        let label = LEFT + 23.0 * s;
        let right = LEFT + width;
        let gap = 12.0 * s;
        let cell = (right - label - gap) / 2.0;
        let controls: Vec<Rect> = seen.iter().map(|(_, c)| *c).collect();
        // Left column starts on the label column, right column ends on the edge.
        assert!((controls[0].left() - label).abs() < 0.06, "{controls:?}");
        assert!((controls[1].right() - right).abs() < 0.06, "{controls:?}");
        assert!((controls[0].width() - cell).abs() < 0.06);
        assert!((controls[1].left() - controls[0].right() - gap).abs() < 0.06);
        // Pairs share a row; the second row is one tile down.
        assert_eq!(controls[0].top(), controls[1].top());
        assert_eq!(controls[2].top(), controls[3].top());
        assert!((controls[2].top() - controls[0].top() - 52.0 * s).abs() < 0.06);
        assert_eq!(controls[0].left(), controls[2].left());
        // 22 tall, 20 under the tile's top.
        assert!((controls[0].height() - 22.0 * s).abs() < 0.06);
        assert!((controls[0].top() - seen[0].0.top() - 20.0 * s).abs() < 0.06);
        assert!((seen[0].0.height() - 52.0 * s).abs() < 0.06);
    }
}

#[test]
fn a_block_is_two_tiles_tall_for_four_and_goes_to_one_column_when_narrow() {
    let tall = |percent: u16, width: f32| {
        let seen = tiles_at(percent, width);
        (
            seen.iter().map(|(t, _)| t.height()).sum::<f32>(),
            seen[1].0.left() == seen[0].0.left(),
        )
    };
    // Wide enough for two: two rows. Too narrow for two: four rows, one column.
    let (total, stacked) = tall(100, 254.0);
    assert!(!stacked && (total - 208.0).abs() < 0.2, "{total}");
    let (total, stacked) = tall(150, 254.0);
    assert!(
        stacked,
        "at 150% two controls would be under 80 points each"
    );
    assert!((total - 4.0 * 78.0).abs() < 0.5, "{total}");
    let (_, stacked) = tall(100, 150.0);
    assert!(stacked);

    // One column: a control is the whole width from the label column.
    let seen = tiles_at(100, 150.0);
    for (_, control) in &seen {
        assert!((control.left() - (LEFT + 23.0)).abs() < 0.06);
        assert!((control.right() - (LEFT + 150.0)).abs() < 0.06);
    }
}

#[test]
fn the_label_the_mark_and_the_control_follow_the_measures() {
    for percent in [100, 125, 150] {
        let s = percent as f32 / 100.0;
        let ctx = ctx_at(100);
        let seen = RefCell::new(Vec::new());
        let middle = RefCell::new(0.0);
        let mut body = |ui: &mut Ui| {
            seen.borrow_mut().clear();
            crate::window_zoom::apply(ui, s);
            let font = spacing::row_text_font(ui);
            *middle.borrow_mut() = text_centre::lowercase_middle(ui, &font);
            appearance(
                ui,
                [
                    PropertyMark::Set { reset_to: None },
                    PropertyMark::None,
                    PropertyMark::None,
                    PropertyMark::None,
                ],
                &mut seen.borrow_mut(),
            );
        };
        let first = frame(&ctx, 400.0, Vec::new(), &mut body);
        let out = frame(&ctx, 400.0, Vec::new(), &mut body);
        let _ = first;
        let (tile, control) = seen.borrow()[0];
        let dot = circles(&out);
        assert_eq!(dot.len(), 1, "only the set tile has a mark");
        // The mark is 6 in from the tile's right edge, on the label's line.
        assert!(
            (dot[0].x - (control.right() - 6.0 * s)).abs() < 0.06,
            "{dot:?}"
        );
        assert!((dot[0].y - (tile.top() + 9.0 * s)).abs() < 0.6, "{dot:?}");
        let (_, pos) = texts(&out)
            .into_iter()
            .find(|(t, _)| t == "Color")
            .expect("the label is painted");
        assert!(
            (pos.x - control.left()).abs() < 0.06,
            "the label starts on the control"
        );
        let mid = pos.y + *middle.borrow();
        assert!(
            (mid - (tile.top() + 9.0 * s)).abs() < 0.6,
            "label middle {mid}"
        );
        // No third line: nothing is painted below the control but the next tile.
        let below = texts(&out)
            .into_iter()
            .filter(|(t, p)| t != "Pattern" && t != "Transparency" && p.y > control.bottom())
            .count();
        assert_eq!(below, 0);
    }
}

/// Real pointer events: the dot becomes the arrow while the pointer is on the
/// tile, a click on it resets once, and its hint reads as a row's.
#[test]
fn the_mark_arms_on_the_tile_and_a_click_resets_once() {
    let ctx = ctx_at(100);
    let seen = RefCell::new(Vec::new());
    let resets = RefCell::new(Vec::new());
    let marks = [
        PropertyMark::None,
        PropertyMark::Set {
            reset_to: Some("0.25 mm"),
        },
        PropertyMark::None,
        PropertyMark::None,
    ];
    let mut body = |ui: &mut Ui| {
        seen.borrow_mut().clear();
        let r = appearance(ui, marks, &mut seen.borrow_mut());
        resets.borrow_mut().push(r[1]);
    };
    let first = frame(&ctx, 254.0, Vec::new(), &mut body);
    let (tile, control) = seen.borrow()[1];
    assert_eq!(circles(&first).len(), 1, "at rest the mark is a dot");
    let mark = Pos2::new(control.right() - 6.0, tile.top() + 9.0);

    let on_tile = Pos2::new(tile.center().x, tile.bottom() - 4.0);
    let hovered = frame(&ctx, 254.0, vec![Event::PointerMoved(on_tile)], &mut body);
    assert!(
        circles(&hovered).is_empty(),
        "on the tile the dot is the arrow"
    );

    frame(
        &ctx,
        254.0,
        vec![Event::PointerMoved(mark), press(mark, true)],
        &mut body,
    );
    frame(&ctx, 254.0, vec![press(mark, false)], &mut body);
    frame(&ctx, 254.0, Vec::new(), &mut body);
    let n = resets.borrow().iter().filter(|r| **r).count();
    assert_eq!(n, 1, "{:?}", resets.borrow());
    let _ = TOP;
}

fn hint_texts(percent: u16, hover: impl Fn(&Seen) -> Pos2, label: &str) -> Vec<String> {
    let ctx = ctx_at(percent);
    let delay = f64::from(ctx.global_style().interaction.tooltip_delay);
    let seen = RefCell::new(Vec::new());
    let mut all = Vec::new();
    for i in 0..5 {
        let body = |ui: &mut Ui| {
            seen.borrow_mut().clear();
            property_tiles(ui, |ui, tiles| {
                let out = tiles.tile(
                    ui,
                    PropertyTile::new(label)
                        .mark(PropertyMark::Set {
                            reset_to: Some("0.25 mm"),
                        })
                        .hint("Line thickness"),
                    |ui| {
                        let w = ui.available_width();
                        ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::hover()).0
                    },
                );
                seen.borrow_mut().push((out.tile, out.inner));
            });
        };
        let at = if i == 0 {
            // The first frame learns where things are.
            Vec::new()
        } else if i == 1 {
            vec![Event::PointerMoved(hover(&seen.borrow()))]
        } else {
            Vec::new()
        };
        let mut raw = egui::RawInput {
            time: Some(if i < 2 {
                0.0
            } else {
                delay + 0.3 * f64::from(i)
            }),
            events: at,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 800.0))),
            ..Default::default()
        };
        raw.viewport_id = egui::ViewportId::ROOT;
        let out = crate::layout_output(ctx.run_ui(raw, |ui| {
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(Rect::from_min_size(
                    Pos2::new(LEFT, TOP),
                    Vec2::new(254.0, 700.0),
                )),
                |ui| body(ui),
            );
        }));
        all = texts(&out).into_iter().map(|(t, _)| t).collect();
    }
    all
}

#[test]
fn the_mark_and_the_label_show_their_hints_on_a_real_hover() {
    let on_mark = |seen: &Seen| {
        let (tile, control) = seen[0];
        Pos2::new(control.right() - 6.0, tile.top() + 9.0)
    };
    let on_label = |seen: &Seen| {
        let (tile, control) = seen[0];
        Pos2::new(control.left() + 8.0, tile.top() + 9.0)
    };
    let all = hint_texts(100, on_mark, "Lineweight");
    assert!(
        all.iter()
            .any(|t| t.contains("0.25 mm") && t.contains("reset")),
        "{all:?}"
    );
    let all = hint_texts(100, on_label, "Lineweight");
    assert!(all.contains(&"Line thickness".to_owned()), "{all:?}");
}

#[test]
fn a_label_too_long_for_its_tile_is_cut_and_shows_in_full_in_the_hint() {
    let on_label = |seen: &Seen| {
        let (tile, control) = seen[0];
        Pos2::new(control.left() + 8.0, tile.top() + 9.0)
    };
    let name = "Transparency of the lower layer";
    let all = hint_texts(100, on_label, name);
    assert!(all.iter().any(|t| t.ends_with('…')), "{all:?}");
    assert!(all.contains(&name.to_owned()), "{all:?}");
}

#[test]
fn the_first_frame_matches_the_second() {
    let ctx = ctx_at(100);
    let seen = RefCell::new(Vec::new());
    let mut body = |ui: &mut Ui| {
        seen.borrow_mut().clear();
        crate::window_zoom::apply(ui, 1.25);
        appearance(ui, NO_MARKS, &mut seen.borrow_mut());
    };
    let first = frame(&ctx, 254.0, Vec::new(), &mut body);
    let first_rects = seen.borrow().clone();
    let second = frame(&ctx, 254.0, Vec::new(), &mut body);
    assert_eq!(first_rects, *seen.borrow());
    assert_eq!(first.shapes.len(), second.shapes.len());
}

#[test]
fn a_tall_control_makes_its_whole_row_taller_and_keeps_the_room_around_it() {
    let ctx = ctx_at(100);
    let seen = RefCell::new(Vec::new());
    let mut body = |ui: &mut Ui| {
        seen.borrow_mut().clear();
        property_tiles(ui, |ui, tiles| {
            for (i, label) in ["One", "Two", "Three"].into_iter().enumerate() {
                let h = if i == 1 { 60.0 } else { 22.0 };
                let out = tiles.tile(ui, PropertyTile::new(label), |ui| {
                    let w = ui.available_width();
                    ui.allocate_exact_size(Vec2::new(w, h), Sense::hover()).0
                });
                seen.borrow_mut().push((out.tile, out.inner));
            }
        });
    };
    for _ in 0..3 {
        frame(&ctx, 254.0, Vec::new(), &mut body);
    }
    let seen = seen.borrow();
    // The first row holds both One and Two, so both are as tall as Two needs.
    assert!((seen[0].0.height() - 90.0).abs() < 0.6, "{:?}", seen[0]);
    assert_eq!(seen[0].0.top(), seen[1].0.top());
    assert!((seen[2].0.top() - seen[0].0.top() - seen[0].0.height()).abs() < 0.6);
}

/// Transparency fits whole in a 300 wide panel at 125% (the study's picture
/// shows it), as long as the tile has no mark to leave room for.
#[test]
fn a_label_without_a_mark_uses_the_tile_s_whole_width() {
    let ctx = ctx_at(100);
    let mut body = |ui: &mut Ui| {
        crate::window_zoom::apply(ui, 1.25);
        appearance(ui, NO_MARKS, &mut Vec::new());
    };
    frame(&ctx, 254.0, Vec::new(), &mut body);
    let out = frame(&ctx, 254.0, Vec::new(), &mut body);
    let names: Vec<String> = texts(&out).into_iter().map(|(t, _)| t).collect();
    assert!(names.contains(&"Transparency".to_owned()), "{names:?}");
}

/// The panel zoom (Ctrl+wheel) scales the 22 point control with the text, so
/// the tile is 52 times the zoom, the control 22 times it, and the label's
/// middle stays 22 times the zoom above the control's centre.
#[test]
fn a_zoomed_panel_scales_the_whole_tile() {
    for zoom in [1.0_f32, 1.25, 1.5] {
        let ctx = ctx_at(100);
        let seen = RefCell::new(Vec::new());
        let mut body = |ui: &mut Ui| {
            seen.borrow_mut().clear();
            crate::window_zoom::apply(ui, zoom);
            property_tiles(ui, |ui, tiles| {
                let out = tiles.tile(ui, PropertyTile::new("Lineweight"), |ui| {
                    let w = ui.available_width();
                    crate::dropdown::Dropdown::new(("zoomed", zoom.to_bits()))
                        .selected_text("0.50 mm")
                        .width(w)
                        .truncate()
                        .show(ui);
                });
                seen.borrow_mut().push((out.tile, out.control));
            });
        };
        frame(&ctx, 400.0, Vec::new(), &mut body);
        frame(&ctx, 400.0, Vec::new(), &mut body);
        let (tile, control) = seen.borrow()[0];
        assert!(
            (control.height() - 22.0 * zoom).abs() < 0.06,
            "{zoom}: {control:?}"
        );
        assert!(
            (tile.height() - 52.0 * zoom).abs() < 0.06,
            "{zoom}: {tile:?}"
        );
        assert!(
            (control.center().y - tile.top() - 31.0 * zoom).abs() < 0.06,
            "{zoom}: {tile:?} {control:?}"
        );
    }
}
