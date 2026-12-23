use super::*;
use crate::glyphs::{self, Mark};
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use std::cell::RefCell;

/// A headless egui frame loop: feeds pointer events frame by frame.
struct Harness {
    ctx: egui::Context,
    frame: u32,
}

impl Harness {
    fn new() -> Self {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        ctx.set_pixels_per_point(1.0);
        Self { ctx, frame: 0 }
    }
    fn frame(&mut self, events: Vec<Event>, ui_fn: &mut dyn FnMut(&mut egui::Ui)) {
        self.frame += 1;
        let _ = crate::layout_output(self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 / 60.0),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                ..Default::default()
            },
            ui_fn,
        ));
    }
    fn settle(&mut self, n: u32, ui_fn: &mut dyn FnMut(&mut egui::Ui)) {
        for _ in 0..n {
            self.frame(Vec::new(), ui_fn);
        }
    }
    fn click(&mut self, pos: Pos2, ui_fn: &mut dyn FnMut(&mut egui::Ui)) {
        self.frame(vec![Event::PointerMoved(pos)], ui_fn);
        for pressed in [true, false] {
            self.frame(
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                ui_fn,
            );
        }
        self.frame(Vec::new(), ui_fn);
    }
}

fn close(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
}

/// The one open arc in `marks` with 25 samples (the shackle or an eye's arc).
fn arc_points(marks: &[Mark]) -> Vec<(f32, f32)> {
    marks
        .iter()
        .find_map(|m| match m {
            Mark::Path { points, closed: false } if points.len() == 25 => Some(points.clone()),
            _ => None,
        })
        .expect("an arc with 25 samples")
}

// ---- Measures and helpers ----------------------------------------------

#[test]
fn a_row_is_thirty_points_times_the_scale() {
    assert_eq!(row_height(1.0), 30.0);
    assert_eq!(row_height(1.5), 45.0);
}

#[test]
fn a_name_shrinks_to_fit_with_a_nine_point_floor() {
    assert_eq!(fit_font_size(13.0, 100.0, 200.0), 13.0);
    assert!((fit_font_size(13.0, 130.0, 100.0) - 10.0).abs() < 1e-3);
    assert_eq!(fit_font_size(13.0, 200.0, 100.0), 9.0);
}

#[test]
fn a_capsule_wraps_the_toggle_and_runs_to_the_right_edge() {
    let row = Rect::from_min_max(Pos2::new(20.0, 10.0), Pos2::new(200.0, 40.0));
    let toggle = Rect::from_min_max(Pos2::new(4.0, 12.0), Pos2::new(16.0, 28.0));
    let c = capsule_rect(row, Some(toggle), 220.0);
    assert_eq!((c.left(), c.right()), (4.0, 220.0));
    assert_eq!((c.top(), c.bottom()), (9.0, 41.0));
    let plain = capsule_rect(row, None, 100.0);
    assert_eq!((plain.left(), plain.right()), (20.0, 200.0));
}

// ---- Glyph geometry (SDB's approved shapes, in the 0..100 box) ----------

#[test]
fn the_padlock_is_sdb_group_lock() {
    let marks = glyphs::padlock_marks();
    assert!(marks.contains(&Mark::Path {
        points: vec![(22.0, 52.0), (78.0, 52.0), (78.0, 88.0), (22.0, 88.0)],
        closed: true,
    }));
    assert!(marks.contains(&Mark::Dot { c: (50.0, 70.0), r: 7.0 }));
    let arc = arc_points(&marks);
    assert!(close(arc[0], (30.0, 44.0)) && close(arc[24], (70.0, 44.0)));
    assert!(close(arc[12], (50.0, 24.0)), "the shackle rises to the top");
}

#[test]
fn the_inherited_padlock_is_dashed_with_no_keyhole() {
    let marks = glyphs::padlock_inherited_marks();
    let dashed = marks.iter().filter(|m| matches!(m, Mark::Dashed { .. })).count();
    assert_eq!(dashed, 4, "the body is four dashed edges");
    assert!(!marks.iter().any(|m| matches!(m, Mark::Dot { .. })));
    assert!(close(arc_points(&marks)[0], (30.0, 44.0)));
}

#[test]
fn the_eye_has_two_lids_and_a_ring_pupil() {
    let marks = glyphs::eye_marks();
    let lids: Vec<_> = marks
        .iter()
        .filter_map(|m| match m {
            Mark::Path { points, closed: false } if points.len() == 13 => Some(points),
            _ => None,
        })
        .collect();
    assert_eq!(lids.len(), 2, "an upper and a lower lid");
    let k = 100.0 / 32.0;
    assert!(close(lids[0][0], (3.0 * k, 16.0 * k)), "the lids meet at the left corner");
    assert!(marks.contains(&Mark::Ring { c: (16.0 * k, 16.0 * k), r: 4.0 * k }));
}

#[test]
fn the_slashed_eye_is_sdb_category_hidden() {
    let marks = glyphs::eye_slashed_marks();
    assert_eq!(arc_points(&marks).len(), 25);
    assert!(marks.contains(&Mark::Dot { c: (50.0, 50.0), r: 11.0 }));
    assert!(marks.contains(&Mark::Path {
        points: vec![(18.0, 86.0), (82.0, 14.0)],
        closed: false,
    }));
}

#[test]
fn a_plane_is_a_diamond_with_its_normal() {
    let marks = glyphs::plane_marks();
    assert!(marks.contains(&Mark::Path {
        points: vec![(50.0, 20.0), (82.0, 40.0), (50.0, 60.0), (18.0, 40.0)],
        closed: true,
    }));
    assert!(marks.contains(&Mark::Path {
        points: vec![(50.0, 60.0), (50.0, 82.0)],
        closed: false,
    }));
}

#[test]
fn a_three_d_only_plane_is_the_same_diamond_dashed() {
    let marks = glyphs::plane_dashed_marks();
    let dashed = marks.iter().filter(|m| matches!(m, Mark::Dashed { .. })).count();
    assert_eq!(dashed, 5, "four diamond edges and the normal");
    assert!(!marks.iter().any(|m| matches!(m, Mark::Path { closed: true, .. })));
}

// ---- Row behaviour (egui frames) ----------------------------------------

#[derive(Default)]
struct Seen {
    row_clicked: bool,
    lock_clicked: bool,
    hide_clicked: bool,
    lock_centre: Option<Pos2>,
    row_centre: Option<Pos2>,
}

fn row_with_buttons(ui: &mut egui::Ui, seen: &RefCell<Seen>, lock_enabled: bool) {
    let out = list_row(
        ui,
        ListRow {
            id: egui::Id::NULL.with("list_rows_test_row"),
            name: "Plane 1",
            glyph: Some(glyphs::plane),
            active: true,
            muted: false,
            note: None,
            accent: egui::Color32::LIGHT_BLUE,
            faint: egui::Color32::GRAY,
            scale: 1.0,
            lock: Some(StateCell { enabled: lock_enabled, glyph: Some(glyphs::padlock) }),
            hide: Some(StateCell { enabled: true, glyph: None }),
            card_menu: false,
        },
    );
    let mut s = seen.borrow_mut();
    s.row_clicked |= out.clicked;
    s.lock_clicked |= out.lock_clicked;
    s.hide_clicked |= out.hide_clicked;
    s.lock_centre = out.lock.as_ref().map(|r| r.rect.center());
    s.row_centre = Some(out.row.rect.center());
}

fn clear_clicks(seen: &RefCell<Seen>) {
    let mut s = seen.borrow_mut();
    s.row_clicked = false;
    s.lock_clicked = false;
    s.hide_clicked = false;
}

#[test]
fn a_click_on_the_lock_is_not_a_row_click() {
    let mut h = Harness::new();
    let seen = RefCell::new(Seen::default());
    let mut ui_fn = |ui: &mut egui::Ui| row_with_buttons(ui, &seen, true);
    h.settle(2, &mut ui_fn);
    clear_clicks(&seen);
    let lock_at = seen.borrow().lock_centre.expect("the lock is laid out");
    h.click(lock_at, &mut ui_fn);
    let s = seen.borrow();
    assert!(s.lock_clicked, "the lock reports its own click");
    assert!(!s.row_clicked, "a lock click is not a row click");
}

#[test]
fn a_click_on_the_name_is_a_row_click_only() {
    let mut h = Harness::new();
    let seen = RefCell::new(Seen::default());
    let mut ui_fn = |ui: &mut egui::Ui| row_with_buttons(ui, &seen, true);
    h.settle(2, &mut ui_fn);
    clear_clicks(&seen);
    let at = seen.borrow().row_centre.expect("the row is laid out");
    h.click(Pos2::new(at.x - 60.0, at.y), &mut ui_fn);
    let s = seen.borrow();
    assert!(s.row_clicked);
    assert!(!s.lock_clicked && !s.hide_clicked);
}

#[test]
fn a_disabled_lock_takes_no_click() {
    let mut h = Harness::new();
    let seen = RefCell::new(Seen::default());
    let mut ui_fn = |ui: &mut egui::Ui| row_with_buttons(ui, &seen, false);
    h.settle(2, &mut ui_fn);
    clear_clicks(&seen);
    let lock_at = seen.borrow().lock_centre.expect("the lock is laid out");
    h.click(lock_at, &mut ui_fn);
    assert!(!seen.borrow().lock_clicked);
}
