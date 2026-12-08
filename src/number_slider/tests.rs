use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

fn slider_id() -> Id {
    Id::unique("number_slider_under_test")
}

fn box_id() -> Id {
    Id::unique("number_slider_box_under_test")
}

/// A percent slider in a window, driven with real events. The "app" applies
/// only finished edits, as Settings does for Interface Scale, which re-zooms
/// the window.
struct Rig {
    ctx: egui::Context,
    frame: u32,
    app: f64,
    zoom: bool,
    box_drag: bool,
    track: Rect,
    edits: Vec<(NumberEdit, f64)>,
    changed_frames: usize,
}

impl Rig {
    fn new(app: f64, zoom: bool) -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let mut rig = Self {
            ctx,
            frame: 0,
            app,
            zoom,
            box_drag: false,
            track: Rect::NOTHING,
            edits: Vec::new(),
            changed_frames: 0,
        };
        rig.run(Vec::new());
        rig.run(Vec::new());
        rig
    }

    fn run(&mut self, events: Vec<Event>) {
        self.frame += 1;
        if self.zoom {
            self.ctx.set_zoom_factor(self.app as f32 / 100.0);
        }
        let mut value = self.app;
        let (mut track, mut edit, mut changed) = (Rect::NOTHING, NumberEdit::None, false);
        let box_drag = self.box_drag;
        let mut out = self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 * 0.05),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(700.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                let _ = ui.button("Before");
                let mut slider = NumberSlider::new(&mut value, 75.0..=200.0)
                    .step(5.0)
                    .suffix("%")
                    .slider_width(200.0)
                    .id(slider_id())
                    .box_id(box_id());
                if box_drag {
                    slider = slider.field(|f| f.drag(1.0));
                }
                let o = slider.show_edit(ui);
                track = o.response.rect;
                edit = o.edit;
                changed = o.response.changed();
            },
        );
        out.textures_delta.clear();
        self.track = track;
        if changed {
            self.changed_frames += 1;
        }
        if matches!(edit, NumberEdit::Done | NumberEdit::Cancelled) {
            self.app = value;
        }
        if edit != NumberEdit::None {
            self.edits.push((edit, value));
        }
    }

    fn kinds(&self) -> Vec<NumberEdit> {
        self.edits.iter().map(|(e, _)| *e).collect()
    }

    fn count(&self, kind: NumberEdit) -> usize {
        self.kinds().iter().filter(|e| **e == kind).count()
    }

    fn button(&mut self, at: Pos2, pressed: bool) {
        self.run(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }

    fn click(&mut self, at: Pos2) {
        self.run(vec![Event::PointerMoved(at)]);
        self.button(at, true);
        self.button(at, false);
        self.run(Vec::new());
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

    fn value_box(&self) -> Rect {
        self.ctx
            .read_response(box_id())
            .expect("the number box")
            .rect
    }

    /// A point on the track `frac` of the way along it.
    fn on_track(&self, frac: f32) -> Pos2 {
        let box_left = self.value_box().left();
        let (l, r) = (
            self.track.left() + 10.0,
            box_left.min(self.track.right()) - 10.0,
        );
        Pos2::new(l + (r - l) * frac, self.track.center().y)
    }

    /// Press on the track and move along it in steps, one frame each.
    fn drag_track(&mut self, from: f32, to: f32, steps: u32, release: bool) -> Pos2 {
        let start = self.on_track(from);
        let end = self.on_track(to);
        self.run(vec![Event::PointerMoved(start)]);
        self.button(start, true);
        let mut at = start;
        for n in 1..=steps {
            at = start + (end - start) * (n as f32 / steps as f32);
            self.run(vec![Event::PointerMoved(at)]);
        }
        if release {
            self.button(at, false);
            self.run(Vec::new());
        }
        at
    }
}

#[test]
fn typing_120_into_the_box_applies_it_once_on_enter_even_with_the_zoom_reapplied() {
    for zoom in [false, true] {
        let mut rig = Rig::new(100.0, zoom);
        rig.click(rig.value_box().center());
        rig.type_keys("120");
        assert!(rig.edits.is_empty(), "zoom {zoom}: nothing while typing");
        rig.key(Key::Enter);
        assert_eq!(rig.kinds(), vec![NumberEdit::Done], "zoom {zoom}");
        assert_eq!(rig.app, 120.0, "zoom {zoom}");
        assert_eq!(rig.changed_frames, 1, "zoom {zoom}");
    }
}

#[test]
fn a_typed_number_snaps_to_the_step_and_clamps_to_the_range() {
    let mut rig = Rig::new(100.0, false);
    rig.click(rig.value_box().center());
    rig.type_keys("122");
    rig.key(Key::Tab);
    assert_eq!(rig.app, 120.0);
    rig.click(rig.value_box().center());
    rig.type_keys("999");
    rig.key(Key::Enter);
    assert_eq!(rig.app, 200.0);
    rig.click(rig.value_box().center());
    rig.type_keys("5");
    rig.key(Key::Enter);
    assert_eq!(rig.app, 75.0);
    assert_eq!(rig.count(NumberEdit::Done), 3);
}

#[test]
fn a_click_on_the_track_is_one_done_edit() {
    let mut rig = Rig::new(100.0, false);
    let at = rig.on_track(0.8);
    rig.click(at);
    assert_eq!(rig.count(NumberEdit::Done), 1, "{:?}", rig.kinds());
    assert_eq!(rig.changed_frames, 1);
    assert!(rig.app > 150.0 && rig.app <= 200.0, "{}", rig.app);
    assert_eq!(rig.app % 5.0, 0.0, "on the step");
}

#[test]
fn a_drag_on_the_track_is_live_until_the_mouse_is_released_then_one_done() {
    let mut rig = Rig::new(100.0, true);
    let before = rig.app;
    rig.drag_track(0.2, 0.9, 8, false);
    assert_eq!(rig.app, before, "the app has applied nothing yet");
    assert!(rig.count(NumberEdit::Live) >= 4, "{:?}", rig.kinds());
    assert_eq!(rig.count(NumberEdit::Done), 0, "{:?}", rig.kinds());
    let live: Vec<f64> = rig.edits.iter().map(|(_, v)| *v).collect();
    assert!(
        live.windows(2).all(|w| w[1] >= w[0]),
        "the number follows the pointer along: {live:?}"
    );
    let last = *live.last().unwrap();
    let at = rig.on_track(0.9);
    rig.button(at, false);
    rig.run(Vec::new());
    assert_eq!(rig.count(NumberEdit::Done), 1, "{:?}", rig.kinds());
    assert_eq!(rig.edits.last().map(|(e, _)| *e), Some(NumberEdit::Done));
    assert_eq!(rig.changed_frames, 1);
    assert!((rig.app - last).abs() <= 5.0, "{} vs {last}", rig.app);
    assert!(rig.app > 150.0);
}

#[test]
fn the_box_shows_the_dragged_number_while_the_app_has_applied_nothing() {
    let mut rig = Rig::new(100.0, false);
    rig.drag_track(0.2, 0.9, 6, false);
    let (_, live) = *rig.edits.last().expect("a live edit");
    assert!(live > 100.0, "{live}");
    // The box is unfocused, so it draws from the value the slider holds.
    let held: Option<Held> = rig
        .ctx
        .data(|d| d.get_temp(Id::unique(("spatial_ui_kit_number_slider", slider_id()))));
    assert_eq!(held.map(|h| h.now), Some(live));
}

#[test]
fn escape_during_a_drag_puts_the_old_number_back_with_no_done() {
    let mut rig = Rig::new(100.0, false);
    let at = rig.drag_track(0.2, 0.9, 6, false);
    assert!(rig.count(NumberEdit::Live) > 0);
    rig.key(Key::Escape);
    assert_eq!(rig.count(NumberEdit::Cancelled), 1, "{:?}", rig.kinds());
    assert_eq!(rig.app, 100.0);
    rig.run(vec![Event::PointerMoved(at + Vec2::new(-30.0, 0.0))]);
    rig.button(at, false);
    rig.run(Vec::new());
    assert_eq!(rig.count(NumberEdit::Done), 0, "{:?}", rig.kinds());
    assert_eq!(rig.changed_frames, 0);
    assert_eq!(rig.app, 100.0);
}

#[test]
fn arrow_keys_on_the_track_are_one_done_edit_each() {
    let mut rig = Rig::new(100.0, false);
    // Tab to the track: the button before it, then the track.
    rig.key(Key::Tab);
    rig.key(Key::Tab);
    let after_click = rig.app;
    let dones = rig.count(NumberEdit::Done);
    rig.key(Key::ArrowRight);
    assert_eq!(rig.count(NumberEdit::Done), dones + 1, "{:?}", rig.kinds());
    assert_eq!(rig.app, after_click + 5.0);
    rig.key(Key::ArrowLeft);
    rig.key(Key::ArrowLeft);
    assert_eq!(rig.count(NumberEdit::Done), dones + 3, "{:?}", rig.kinds());
    assert_eq!(rig.app, after_click - 5.0);
}

#[test]
fn the_box_can_scrub_when_asked() {
    let mut rig = Rig::new(100.0, false);
    rig.box_drag = true;
    rig.run(Vec::new());
    let from = rig.value_box().center();
    rig.run(vec![Event::PointerMoved(from)]);
    rig.button(from, true);
    let mut at = from;
    for _ in 0..3 {
        at.x += 10.0;
        rig.run(vec![Event::PointerMoved(at)]);
    }
    rig.button(at, false);
    rig.run(Vec::new());
    assert_eq!(rig.count(NumberEdit::Done), 1, "{:?}", rig.kinds());
    assert!(rig.count(NumberEdit::Live) >= 2, "{:?}", rig.kinds());
    assert_eq!(rig.app, 130.0);
}
