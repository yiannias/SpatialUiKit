//! `NumberField` with real events: scrubbing, custom text, and the rule that
//! one edit is reported once, however it ends (SDB TASK-846).
use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

type Tweak = for<'a> fn(NumberField<'a>) -> NumberField<'a>;

fn id() -> Id {
    Id::unique("number_under_test")
}

/// One number box in a window, with buttons around it (something to click
/// away to, and something for Tab to come from).
struct Rig {
    ctx: egui::Context,
    frame: u32,
    /// What the app holds: it applies `Done` and `Cancelled` edits, and `Live`
    /// ones when `apply_live` is on.
    app: f64,
    apply_live: bool,
    range: std::ops::RangeInclusive<f64>,
    tweak: Tweak,
    /// A widget added before the box, from this frame on.
    extra_before: bool,
    /// No explicit id: the box takes the next automatic one.
    auto_id: bool,
    /// The app changes its value by this much every frame (a live readout).
    drift: f64,
    mods: Modifiers,
    sent_mods: Modifiers,
    field: Rect,
    /// Every edit the box reported, with the number it left.
    edits: Vec<(NumberEdit, f64)>,
    /// How many frames reported `changed()`.
    changed_frames: usize,
    cursor: egui::CursorIcon,
    shapes: Vec<egui::epaint::ClippedShape>,
}

impl Rig {
    fn new(app: f64, range: std::ops::RangeInclusive<f64>, tweak: Tweak) -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let mut rig = Self {
            ctx,
            frame: 0,
            app,
            apply_live: true,
            range,
            tweak,
            extra_before: false,
            auto_id: false,
            drift: 0.0,
            mods: Modifiers::NONE,
            sent_mods: Modifiers::NONE,
            field: Rect::NOTHING,
            edits: Vec::new(),
            changed_frames: 0,
            cursor: egui::CursorIcon::Default,
            shapes: Vec::new(),
        };
        rig.run(Vec::new());
        rig.run(Vec::new());
        rig
    }

    fn plain(app: f64) -> Self {
        Self::new(app, 0.0..=100.0, |f| f)
    }

    fn run(&mut self, mut events: Vec<Event>) {
        self.frame += 1;
        if self.mods != self.sent_mods {
            events.insert(0, Event::ModifiersChanged(self.mods));
            self.sent_mods = self.mods;
        }
        self.app += self.drift;
        let mut value = self.app;
        let mut field = Rect::NOTHING;
        let mut edit = NumberEdit::None;
        let mut changed = false;
        let (tweak, range, extra, auto_id) = (
            self.tweak,
            self.range.clone(),
            self.extra_before,
            self.auto_id,
        );
        let mut out = self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 * 0.05),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                let _ = ui.button("Before");
                if extra {
                    ui.label("A label that came later");
                }
                let mut f = NumberField::new(&mut value, range.clone());
                if !auto_id {
                    f = f.id(id());
                }
                let o = tweak(f).width(80.0).show_edit(ui);
                field = o.response.rect;
                edit = o.edit;
                changed = o.response.changed();
                let _ = ui.button("After");
            },
        );
        out.textures_delta.clear();
        self.cursor = out.platform_output.cursor_icon;
        self.shapes = out.shapes;
        self.field = field;
        if changed {
            self.changed_frames += 1;
        }
        match edit {
            NumberEdit::None => {}
            NumberEdit::Live => {
                self.edits.push((edit, value));
                if self.apply_live {
                    self.app = value;
                }
            }
            NumberEdit::Done | NumberEdit::Cancelled => {
                self.edits.push((edit, value));
                self.app = value;
            }
        }
    }

    fn edit_kinds(&self) -> Vec<NumberEdit> {
        self.edits.iter().map(|(e, _)| *e).collect()
    }

    fn count(&self, kind: NumberEdit) -> usize {
        self.edit_kinds().iter().filter(|e| **e == kind).count()
    }

    fn button(&mut self, at: Pos2, button: PointerButton, pressed: bool) {
        self.run(vec![Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: self.mods,
        }]);
    }

    fn hover(&mut self, at: Pos2) {
        self.run(vec![Event::PointerMoved(at)]);
    }

    fn click(&mut self, at: Pos2) {
        self.hover(at);
        self.button(at, PointerButton::Primary, true);
        self.button(at, PointerButton::Primary, false);
        self.run(Vec::new());
    }

    /// A press and release that reach the app in a single frame, as when the
    /// frame was slow.
    fn quick_click(&mut self, at: Pos2) {
        self.hover(at);
        self.run(vec![
            Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ]);
        self.run(Vec::new());
    }

    /// Press at `from`, move by each of `dxs` in its own frame, and (when
    /// `release`) let go where the pointer is.
    fn drag(&mut self, from: Pos2, dxs: &[f32], button: PointerButton, release: bool) -> Pos2 {
        self.hover(from);
        self.button(from, button, true);
        let mut at = from;
        for dx in dxs {
            at.x += dx;
            self.hover(at);
        }
        if release {
            self.button(at, button, false);
            self.run(Vec::new());
        }
        at
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.run(vec![Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.run(Vec::new());
    }

    fn type_keys(&mut self, s: &str) {
        for ch in s.chars() {
            self.run(vec![Event::Text(ch.to_string())]);
            self.run(Vec::new());
        }
    }

    fn center(&self) -> Pos2 {
        self.field.center()
    }

    fn away(&self) -> Pos2 {
        Pos2::new(480.0, 280.0)
    }

    fn focused(&self) -> bool {
        self.ctx.memory(|m| m.has_focus(id()))
    }

    fn selection(&self) -> Option<(usize, usize)> {
        let state = egui::TextEdit::load_state(&self.ctx, id())?;
        let r = state.cursor.char_range()?;
        let (a, b): (usize, usize) = (r.primary.index.into(), r.secondary.index.into());
        Some((a.min(b), a.max(b)))
    }

    /// Where the text is anchored: its left edge for text aligned left, its\n    /// right edge for text aligned right.\n    /// (The painted galley's x range starts at the negative of its width.)
    fn text_anchor(&self) -> f32 {
        fn find(shape: &egui::Shape, rect: Rect, out: &mut Option<f32>) {
            match shape {
                egui::Shape::Vec(v) => v.iter().for_each(|s| find(s, rect, out)),
                egui::Shape::Text(t) if !t.galley.text().is_empty() && rect.contains(t.pos) => {
                    *out = Some(t.pos.x);
                }
                _ => {}
            }
        }
        let mut found = None;
        for clipped in &self.shapes {
            find(&clipped.shape, self.field, &mut found);
        }
        found.expect("the box paints its text")
    }
}

// ---- Why typing failed: what the field does across frames -------------------

#[test]
fn a_click_that_wobbles_a_few_points_still_selects_the_whole_value() {
    // The cause Chris saw ("the numbers do not clear when I click in"): a
    // click that moved more than 3 points between press and release was
    // read as a drag, so the value was only partly selected and typing did
    // not replace it. egui itself calls anything up to 6 points a click.
    for wobble in [2.0_f32, 4.0, 5.5] {
        let mut rig = Rig::plain(100.0);
        let from = Pos2::new(rig.field.right() - 12.0, rig.center().y);
        rig.drag(from, &[wobble], PointerButton::Primary, true);
        assert_eq!(rig.selection(), Some((0, 3)), "a {wobble}-point wobble");
        rig.type_keys("45");
        rig.key(Key::Enter);
        assert_eq!(rig.app, 45.0, "a {wobble}-point wobble");
    }
}

#[test]
fn a_real_drag_across_an_unfocused_box_selects_what_it_covers_from_where_it_began() {
    let mut rig = Rig::plain(12345.0);
    let from = Pos2::new(rig.field.right() - 24.0, rig.center().y);
    rig.drag(from, &[4.0, 4.0, 4.0, 4.0], PointerButton::Primary, true);
    let (a, b) = rig.selection().expect("a selection");
    assert!(
        a > 0 && b > a,
        "a part from where it began, not from 0: {a}..{b}"
    );
}

#[test]
fn a_press_and_release_in_one_frame_selects_the_whole_value() {
    let mut rig = Rig::plain(100.0);
    rig.quick_click(rig.center());
    assert!(rig.focused());
    assert_eq!(rig.selection(), Some((0, 3)));
    rig.type_keys("7");
    rig.key(Key::Enter);
    assert_eq!(rig.app, 7.0);
}

#[test]
fn a_box_with_an_automatic_id_loses_focus_when_a_widget_appears_before_it() {
    // `ui.next_auto_id()` counts the widgets before the box. When one comes
    // while the box has focus, its id moves, egui sees the focused id gone and
    // drops focus, and the rest of the typing goes nowhere. This is the likely
    // cause of "I click in and cannot type" for a box that has no `.id(..)`.
    let mut rig = Rig::plain(100.0);
    rig.auto_id = true;
    rig.run(Vec::new());
    rig.click(rig.center());
    assert!(
        rig.ctx.memory(|m| m.focused()).is_some(),
        "focused by the click"
    );
    rig.type_keys("1");
    rig.extra_before = true;
    rig.run(Vec::new());
    rig.run(Vec::new());
    assert!(rig.ctx.memory(|m| m.focused()).is_none(), "focus dropped");
    rig.type_keys("2");
    rig.key(Key::Enter);
    assert!(rig.edits.is_empty(), "nothing was typed: {:?}", rig.edits);
}

#[test]
fn a_box_with_an_explicit_id_keeps_typing_when_a_widget_appears_before_it() {
    let mut rig = Rig::plain(100.0);
    rig.click(rig.center());
    rig.type_keys("1");
    rig.extra_before = true;
    rig.run(Vec::new());
    rig.run(Vec::new());
    assert!(rig.focused());
    rig.type_keys("2");
    rig.key(Key::Enter);
    assert_eq!(rig.app, 12.0);
}

#[test]
fn clicking_in_and_deleting_cursor_style_replaces_the_number() {
    let mut rig = Rig::plain(100.0);
    rig.click(rig.center());
    rig.key(Key::Backspace);
    assert_eq!(rig.selection(), Some((0, 0)), "all of it deleted");
    rig.type_keys("42");
    rig.key(Key::Enter);
    assert_eq!(rig.app, 42.0);

    // A caret placed by a second click deletes one digit at a time.
    let mut rig = Rig::plain(100.0);
    rig.click(rig.center());
    let end = Pos2::new(rig.field.right() - 3.0, rig.center().y);
    rig.click(end);
    rig.key(Key::Backspace);
    rig.key(Key::Backspace);
    rig.type_keys("5");
    rig.key(Key::Enter);
    assert_eq!(rig.app, 15.0);
}

// ---- One edit, always --------------------------------------------------------

#[test]
fn enter_tab_and_clicking_away_each_commit_once() {
    let ends: [fn(&mut Rig); 3] = [
        |rig| rig.key(Key::Enter),
        |rig| rig.key(Key::Tab),
        |rig| {
            let away = rig.away();
            rig.click(away)
        },
    ];
    for (n, end) in ends.iter().enumerate() {
        let mut rig = Rig::plain(10.0);
        rig.click(rig.center());
        rig.type_keys("33");
        assert!(rig.edits.is_empty(), "end {n}: nothing while typing");
        end(&mut rig);
        rig.run(Vec::new());
        rig.run(Vec::new());
        assert_eq!(rig.edit_kinds(), vec![NumberEdit::Done], "end {n}");
        assert_eq!(rig.changed_frames, 1, "end {n}");
        assert_eq!(rig.app, 33.0, "end {n}");
    }
}

#[test]
fn escape_restores_and_commits_nothing() {
    let mut rig = Rig::plain(10.0);
    rig.click(rig.center());
    rig.type_keys("33");
    rig.key(Key::Escape);
    rig.run(Vec::new());
    assert!(rig.edits.is_empty());
    assert_eq!(rig.app, 10.0);
    assert!(!rig.focused());
}

#[test]
fn empty_or_half_typed_text_commits_nothing() {
    for typed in ["", "-", "1e", ".", "abc", "inf", "NaN"] {
        let mut rig = Rig::plain(10.0);
        rig.click(rig.center());
        rig.key(Key::Backspace);
        rig.type_keys(typed);
        rig.key(Key::Enter);
        assert!(rig.edits.is_empty(), "{typed:?}: {:?}", rig.edits);
        assert_eq!(rig.app, 10.0, "{typed:?}");
    }
}

#[test]
fn leaving_the_box_without_typing_changes_nothing_even_when_the_shown_text_was_rounded() {
    // 2.4999 shows as 2.50; reading that back on a click away would round
    // the app's value and make a stray Undo step.
    let mut rig = Rig::new(2.4999, 0.0..=10.0, |f| f.decimals(2));
    rig.click(rig.center());
    rig.click(rig.away());
    rig.run(Vec::new());
    assert!(rig.edits.is_empty(), "{:?}", rig.edits);
    assert_eq!(rig.app, 2.4999);
}

#[test]
fn a_value_that_changes_underneath_while_typing_does_not_disturb_the_text() {
    let mut rig = Rig::plain(10.0);
    rig.click(rig.center());
    rig.type_keys("3");
    rig.drift = 1.0;
    rig.type_keys("4");
    rig.run(Vec::new());
    rig.run(Vec::new());
    rig.type_keys("5");
    rig.drift = 0.0;
    rig.key(Key::Enter);
    assert_eq!(rig.app, 100.0, "the typed 345, clamped");

    // Without typing, a click away leaves what the app moved on to.
    let mut rig = Rig::plain(10.0);
    rig.click(rig.center());
    rig.drift = 1.0;
    rig.run(Vec::new());
    rig.run(Vec::new());
    rig.drift = 0.0;
    let moved = rig.app;
    assert!(moved > 10.0);
    rig.click(rig.away());
    rig.run(Vec::new());
    assert!(rig.edits.is_empty(), "{:?}", rig.edits);
    assert_eq!(rig.app, moved);
}

#[test]
fn typing_the_same_number_again_after_the_value_moved_underneath_still_commits() {
    let mut rig = Rig::plain(10.0);
    rig.click(rig.center());
    rig.type_keys("10");
    rig.drift = 1.0;
    rig.run(Vec::new());
    rig.run(Vec::new());
    rig.drift = 0.0;
    assert!(rig.app > 10.0);
    rig.key(Key::Enter);
    assert_eq!(rig.app, 10.0);
    assert_eq!(rig.edit_kinds(), vec![NumberEdit::Done]);
}
#[test]
fn tab_from_one_box_to_the_next_commits_the_first() {
    let mut rig = Rig::plain(10.0);
    rig.click(rig.center());
    rig.type_keys("60");
    rig.key(Key::Tab);
    assert_eq!(rig.edit_kinds(), vec![NumberEdit::Done]);
    assert_eq!(rig.app, 60.0);
}

// ---- Scrubbing -----------------------------------------------------------------

fn scrub(f: NumberField<'_>) -> NumberField<'_> {
    f.drag(0.5)
}

fn scrub_rig(app: f64) -> Rig {
    Rig::new(app, 0.0..=100.0, scrub)
}

#[test]
fn dragging_an_unfocused_box_right_and_left_changes_its_number() {
    let mut rig = scrub_rig(50.0);
    let end = rig.drag(
        rig.center(),
        &[10.0, 10.0, 10.0],
        PointerButton::Primary,
        false,
    );
    assert_eq!(rig.app, 65.0, "30 points right at half a unit each");
    rig.button(end, PointerButton::Primary, false);
    rig.drag(end, &[-20.0, -20.0], PointerButton::Primary, false);
    assert_eq!(rig.app, 45.0, "40 points left");
    assert!(!rig.focused(), "scrubbing does not focus the box");
}

#[test]
fn a_drag_is_clamped_to_the_range_and_comes_back_at_once() {
    let mut rig = scrub_rig(90.0);
    let from = rig.center();
    rig.hover(from);
    rig.button(from, PointerButton::Primary, true);
    let mut at = from;
    for _ in 0..8 {
        at.x += 10.0;
        rig.hover(at);
    }
    assert_eq!(rig.app, 100.0);
    at.x -= 10.0;
    rig.hover(at);
    assert_eq!(rig.app, 95.0, "back from the end by what was dragged back");
}

#[test]
fn a_drag_reports_live_edits_and_one_done_when_the_mouse_is_released() {
    let mut rig = scrub_rig(50.0);
    rig.drag(
        rig.center(),
        &[10.0, 10.0, 10.0, 10.0],
        PointerButton::Primary,
        true,
    );
    assert!(rig.count(NumberEdit::Live) >= 2, "{:?}", rig.edit_kinds());
    assert_eq!(rig.count(NumberEdit::Done), 1, "{:?}", rig.edit_kinds());
    assert_eq!(rig.edit_kinds().last(), Some(&NumberEdit::Done));
    assert_eq!(rig.changed_frames, 1, "`changed()` once, at the end");
    assert_eq!(rig.app, 70.0);
}

#[test]
fn an_app_that_ignores_live_edits_still_gets_the_whole_drag_at_the_end() {
    let mut rig = scrub_rig(50.0);
    rig.apply_live = false;
    rig.drag(
        rig.center(),
        &[10.0, 10.0, 10.0, 10.0],
        PointerButton::Primary,
        true,
    );
    assert_eq!(rig.count(NumberEdit::Done), 1);
    assert_eq!(rig.app, 70.0);
}

#[test]
fn a_drag_that_ends_where_it_began_is_not_an_edit() {
    let mut rig = scrub_rig(50.0);
    rig.drag(rig.center(), &[20.0, -20.0], PointerButton::Primary, true);
    assert_eq!(rig.app, 50.0);
    assert_eq!(rig.count(NumberEdit::Done), 0, "{:?}", rig.edit_kinds());
    assert_eq!(rig.changed_frames, 0);
}

#[test]
fn escape_during_a_drag_restores_the_number() {
    let mut rig = scrub_rig(50.0);
    let at = rig.drag(
        rig.center(),
        &[10.0, 10.0, 10.0],
        PointerButton::Primary,
        false,
    );
    assert_eq!(rig.app, 65.0);
    rig.key(Key::Escape);
    assert_eq!(rig.app, 50.0);
    assert_eq!(
        rig.count(NumberEdit::Cancelled),
        1,
        "{:?}",
        rig.edit_kinds()
    );
    // More movement and the release change nothing.
    rig.hover(Pos2::new(at.x + 40.0, at.y));
    rig.button(at, PointerButton::Primary, false);
    rig.run(Vec::new());
    assert_eq!(rig.app, 50.0);
    assert_eq!(rig.count(NumberEdit::Done), 0, "{:?}", rig.edit_kinds());
    assert_eq!(rig.changed_frames, 0);
}

#[test]
fn only_the_left_button_scrubs() {
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        let mut rig = scrub_rig(50.0);
        rig.drag(rig.center(), &[10.0, 10.0, 10.0], button, true);
        assert_eq!(rig.app, 50.0, "{button:?}");
        assert!(rig.edits.is_empty(), "{button:?}: {:?}", rig.edits);
    }
}

#[test]
fn shift_scrubs_a_tenth_as_fast() {
    let mut rig = Rig::new(50.0, 0.0..=100.0, |f| f.drag(1.0).decimals(1));
    rig.mods = Modifiers::SHIFT;
    rig.drag(
        rig.center(),
        &[10.0, 10.0, 10.0],
        PointerButton::Primary,
        true,
    );
    assert!((rig.app - 53.0).abs() < 1e-9, "{}", rig.app);
}

#[test]
fn a_scrubbed_number_snaps_to_the_step_and_rounds_to_the_shown_decimals() {
    let mut rig = Rig::new(50.0, 0.0..=100.0, |f| f.drag(0.3).step(5.0));
    rig.drag(rig.center(), &[10.0, 10.0], PointerButton::Primary, true);
    assert_eq!(rig.app, 55.0, "6 points of drag, snapped to 5");

    let mut rig = Rig::new(1.0, 0.0..=100.0, |f| f.drag(0.013).decimals(2));
    rig.drag(
        rig.center(),
        &[10.0, 10.0, 10.0],
        PointerButton::Primary,
        true,
    );
    assert_eq!(rig.app, 1.39);
}

#[test]
fn the_cursor_is_a_resize_arrow_over_a_scrub_box_and_the_usual_over_a_plain_one() {
    let mut rig = scrub_rig(50.0);
    rig.hover(rig.center());
    rig.hover(Pos2::new(rig.center().x + 1.0, rig.center().y));
    assert_eq!(rig.cursor, egui::CursorIcon::ResizeHorizontal);

    let mut plain = Rig::plain(50.0);
    plain.hover(plain.center());
    plain.hover(Pos2::new(plain.center().x + 1.0, plain.center().y));
    assert_eq!(plain.cursor, egui::CursorIcon::Text);
}

#[test]
fn a_plain_click_on_a_scrub_box_focuses_it_and_selects_all() {
    let mut rig = scrub_rig(50.0);
    rig.click(rig.center());
    assert!(rig.focused());
    assert_eq!(rig.selection(), Some((0, 2)));
    rig.type_keys("77");
    rig.key(Key::Enter);
    assert_eq!(rig.app, 77.0);
    assert_eq!(rig.edit_kinds(), vec![NumberEdit::Done]);
}

#[test]
fn a_click_that_wobbles_is_a_click_on_a_scrub_box_not_a_drag() {
    for wobble in [2.0_f32, 4.0, 5.5] {
        let mut rig = scrub_rig(50.0);
        rig.drag(rig.center(), &[wobble], PointerButton::Primary, true);
        assert!(rig.focused(), "a {wobble}-point wobble");
        assert_eq!(rig.app, 50.0, "a {wobble}-point wobble");
        assert_eq!(rig.selection(), Some((0, 2)), "a {wobble}-point wobble");
    }
}

#[test]
fn tab_reaches_a_scrub_box_and_selects_its_value() {
    let mut rig = scrub_rig(50.0);
    rig.key(Key::Tab);
    rig.key(Key::Tab);
    assert!(rig.focused());
    assert_eq!(rig.selection(), Some((0, 2)));
    rig.type_keys("9");
    rig.key(Key::Tab);
    assert_eq!(rig.app, 9.0);
}

#[test]
fn a_drag_inside_a_focused_scrub_box_selects_text_and_does_not_scrub() {
    let mut rig = scrub_rig(12345.0);
    rig.click(rig.center());
    assert!(rig.focused());
    let from = Pos2::new(rig.field.right() - 24.0, rig.center().y);
    rig.drag(from, &[5.0, 5.0, 5.0], PointerButton::Primary, true);
    assert_eq!(rig.app, 12345.0, "untouched");
    assert!(rig.edits.is_empty(), "{:?}", rig.edits);
    assert!(rig.focused());
}

#[test]
fn a_scrub_box_keeps_its_secondary_click_for_the_caller() {
    let mut rig = scrub_rig(50.0);
    let mut secondary = false;
    let at = rig.center();
    rig.hover(at);
    for pressed in [true, false] {
        let mut value = rig.app;
        let mut out = rig.ctx.run_ui(
            RawInput {
                time: Some(rig.frame as f64 * 0.05 + 1.0),
                events: vec![Event::PointerButton {
                    pos: at,
                    button: PointerButton::Secondary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                let _ = ui.button("Before");
                let r = NumberField::new(&mut value, 0.0..=100.0)
                    .id(id())
                    .width(80.0)
                    .drag(0.5)
                    .show(ui);
                secondary |= r.secondary_clicked();
            },
        );
        out.textures_delta.clear();
        rig.frame += 1;
    }
    assert!(secondary);
}

// ---- Custom text -----------------------------------------------------------------

fn auto_text(f: NumberField<'_>) -> NumberField<'_> {
    f.formatter(|v| {
        if v == 0.0 {
            "auto".to_owned()
        } else {
            format!("{v}")
        }
    })
    .parser(|t| {
        if t.eq_ignore_ascii_case("auto") {
            Some(0.0)
        } else {
            t.parse().ok()
        }
    })
    .hint("auto")
}

#[test]
fn a_formatter_and_parser_let_a_field_read_auto_when_unset() {
    let mut rig = Rig::new(0.0, 0.0..=100.0, auto_text);
    rig.click(rig.center());
    assert_eq!(rig.selection(), Some((0, 4)), "`auto` is what is selected");
    rig.type_keys("12");
    rig.key(Key::Enter);
    assert_eq!(rig.app, 12.0);
    rig.click(rig.center());
    assert_eq!(rig.selection(), Some((0, 2)));
    rig.type_keys("Auto");
    rig.key(Key::Enter);
    assert_eq!(rig.app, 0.0);
    assert_eq!(rig.edit_kinds(), vec![NumberEdit::Done, NumberEdit::Done]);
    // Cleared, the hint shows and Enter commits nothing.
    rig.click(rig.center());
    rig.key(Key::Backspace);
    rig.key(Key::Enter);
    assert_eq!(rig.edits.len(), 2);
}

#[test]
fn a_parsers_number_is_still_clamped_and_unreadable_text_commits_nothing() {
    let mut rig = Rig::new(5.0, 0.0..=100.0, auto_text);
    rig.click(rig.center());
    rig.type_keys("250");
    rig.key(Key::Enter);
    assert_eq!(rig.app, 100.0);
    rig.click(rig.center());
    rig.type_keys("lots");
    rig.key(Key::Enter);
    assert_eq!(rig.app, 100.0);
    assert_eq!(rig.edits.len(), 1);
}

#[test]
fn a_formatter_shows_its_text_instead_of_the_number() {
    let mut v = 0.0;
    let f = NumberField::new(&mut v, 0.0..=1.0)
        .suffix("%")
        .formatter(|_| "auto".into());
    assert_eq!(f.format(0.0), "auto");
}

#[test]
fn trailing_zeros_are_trimmed_only_when_asked() {
    let mut v = 0.0;
    let plain = NumberField::new(&mut v, 0.0..=10.0).decimals(2);
    assert_eq!(plain.format(2.5), "2.50");
    let mut v = 0.0;
    let trim = NumberField::new(&mut v, 0.0..=10.0)
        .decimals(2)
        .trim_decimals(true);
    assert_eq!(trim.format(2.5), "2.5");
    assert_eq!(trim.format(3.0), "3");
    assert_eq!(trim.format(0.126), "0.13");
    assert_eq!(trim.format(10.0), "10");
    assert_eq!(trim.format(-0.001), "0");
    let mut v = 0.0;
    let whole = NumberField::new(&mut v, 0.0..=10.0).trim_decimals(true);
    assert_eq!(
        whole.format(10.0),
        "10",
        "no decimals to trim: the zero stays"
    );
}

#[test]
fn a_prefix_and_suffix_show_and_are_ignored_when_typed() {
    let mut v = 0.0;
    let f = NumberField::new(&mut v, 0.0..=1000.0)
        .prefix("$")
        .suffix(" k")
        .decimals(1);
    assert_eq!(f.format(2.5), "$2.5 k");
    for typed in ["$12.5 k", "12.5", "$12.5", " 12.5 k "] {
        assert_eq!(f.parse(typed), Some(12.5), "{typed:?}");
    }
    assert_eq!(f.parse("\u{2212}3"), Some(0.0), "a minus sign, clamped");
}

#[test]
fn the_text_sits_at_the_edge_the_box_asks_for() {
    let left = |align: Align| {
        let mut rig = Rig::new(
            5.0,
            0.0..=10.0,
            match align {
                Align::Min => |f| f.align(Align::Min),
                Align::Center => |f| f.align(Align::Center),
                Align::Max => |f| f.align(Align::Max),
            },
        );
        rig.run(Vec::new());
        rig.text_anchor() - rig.field.left()
    };
    let (l, c, r) = (left(Align::Min), left(Align::Center), left(Align::Max));
    assert!(l < c && c < r, "left {l}, center {c}, right {r}");

    // Unset, the text sits right as it always did.
    let mut rig = Rig::plain(5.0);
    rig.run(Vec::new());
    assert!((rig.text_anchor() - rig.field.left() - r).abs() < 0.5);
}

#[test]
fn a_second_click_inside_a_right_aligned_number_puts_the_caret_there() {
    // The cause of "I cannot put the cursor inside the number": the caret was
    // placed without the galley's own offset, so in a right-aligned box every
    // click landed past the end.
    let mut rig = Rig::new(12345.0, 0.0..=100_000.0, |f| f);
    rig.click(rig.center());
    let right = rig.text_anchor();
    let y = rig.center().y;
    rig.click(Pos2::new(right - 18.0, y));
    let (a, b) = rig.selection().expect("a caret");
    assert!(
        a == b && (2..=3).contains(&a),
        "the middle of 12345: {a}..{b}"
    );
    rig.type_keys("9");
    rig.key(Key::Enter);
    assert!(
        [129_345.0, 123_945.0].contains(&rig.app) || rig.app == 100_000.0,
        "{}",
        rig.app
    );

    let mut rig = Rig::new(12345.0, 0.0..=100_000.0, |f| f);
    rig.click(rig.center());
    let right = rig.text_anchor();
    // Past egui's double-click time, so this is a second click and not a double.
    for _ in 0..10 {
        rig.run(Vec::new());
    }
    rig.click(Pos2::new(right - 35.0, y));
    let (a, b) = rig.selection().expect("a caret");
    assert!(a == b && a <= 1, "the start of 12345: {a}..{b}");
}
