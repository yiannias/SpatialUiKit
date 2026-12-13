//! Two slips against the approved Properties pictures: a row outside a
//! foldable group keeps its label at the panel's left edge, and the reset
//! arrow never reaches past the right edge of the control under it.

use super::tests::{circles, ctx_at, frame, texts, LEFT};
use super::*;
use egui::{Event, Pos2, Sense, Shape as S, Vec2};
use std::cell::RefCell;

#[test]
fn an_edge_label_starts_at_the_panels_left_edge_and_its_control_stays_in_the_column() {
    for percent in [100, 125] {
        let s = percent as f32 / 100.0;
        let ctx = ctx_at(percent);
        let control = RefCell::new(Rect::NOTHING);
        let mut body = |ui: &mut Ui| {
            let out = PropertyRow::new("Category")
                .label_at_edge(true)
                .show(ui, |ui| {
                    ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 22.0 * s),
                        Sense::hover(),
                    )
                    .0
                });
            *control.borrow_mut() = out.control;
            PropertyRow::new("Plain").show(ui, |_| ());
        };
        frame(&ctx, 254.0, Vec::new(), &mut body);
        let out = frame(&ctx, 254.0, Vec::new(), &mut body);
        let at = |name: &str| {
            texts(&out)
                .into_iter()
                .find(|(t, _)| t == name)
                .expect("the label is painted")
                .1
        };
        assert!(
            (at("Category").x - LEFT).abs() < 0.06,
            "{percent}%: edge label at {}",
            at("Category").x
        );
        assert!(
            (at("Plain").x - (LEFT + 23.0 * s)).abs() < 0.06,
            "{percent}%: an ordinary label stays in the label column"
        );
        let cols_control = control.borrow().left() - LEFT;
        assert!(
            (cols_control - (0.43 * 254.0_f32).max(108.0 * s)).abs() < 0.06,
            "{percent}%: the control starts at {cols_control}"
        );
    }
}

/// The painted reset arrow's right end, stroke included, and the dot's centre.
fn arrow_reach(out: &egui::FullOutput) -> Option<f32> {
    fn walk(shape: &S, reach: &mut Option<f32>) {
        match shape {
            S::Path(p) => {
                for pt in &p.points {
                    let r = pt.x + p.stroke.width / 2.0;
                    *reach = Some(reach.map_or(r, |m: f32| m.max(r)));
                }
            }
            S::Vec(v) => v.iter().for_each(|s| walk(s, reach)),
            _ => {}
        }
    }
    let mut reach = None;
    for s in &out.shapes {
        walk(&s.shape, &mut reach);
    }
    reach
}

#[test]
fn the_reset_arrow_does_not_pass_the_control_s_right_edge_and_the_dot_stays_put() {
    for percent in [100, 125, 150] {
        for width in [254.0, 314.0] {
            let s = percent as f32 / 100.0;
            let ctx = ctx_at(100);
            let seen = RefCell::new(Vec::new());
            let mut body = |ui: &mut Ui| {
                seen.borrow_mut().clear();
                crate::window_zoom::apply(ui, s);
                let s = crate::theme::current_text_scale(ui);
                property_tiles(ui, |ui, tiles| {
                    for label in ["Color", "Lineweight"] {
                        let out = tiles.tile(
                            ui,
                            PropertyTile::new(label).mark(PropertyMark::Set { reset_to: None }),
                            |ui| {
                                ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 22.0 * s),
                                    Sense::hover(),
                                )
                            },
                        );
                        seen.borrow_mut().push((out.tile, out.control));
                    }
                });
            };
            let rest = frame(&ctx, width, Vec::new(), &mut body);
            frame(&ctx, width, Vec::new(), &mut body);
            let rest = {
                let _ = rest;
                frame(&ctx, width, Vec::new(), &mut body)
            };
            let dots = circles(&rest);
            let (tile, control) = seen.borrow()[1];
            let dot_x = control.right() - 6.0 * s;
            assert!(
                dots.iter().any(|d| (d.x - dot_x).abs() < 0.06),
                "{percent}% {width}: the dot moved, {dots:?} vs {dot_x}"
            );
            let on_tile = Pos2::new(tile.center().x, tile.bottom() - 4.0);
            let hot = frame(&ctx, width, vec![Event::PointerMoved(on_tile)], &mut body);
            let reach = arrow_reach(&hot).expect("an arrow is painted");
            assert!(
                reach <= control.right() + 0.01,
                "{percent}% {width}: the arrow reaches {reach}, the control ends at {}",
                control.right()
            );
        }
    }
}
