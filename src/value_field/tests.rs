use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

/// A field holding `text`, with a button before it so Tab has somewhere to
/// come from.
struct Fx {
    ctx: egui::Context,
    frame: u32,
    text: String,
    field: Rect,
}

impl Fx {
    fn new(text: &str) -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let mut fx = Self {
            ctx,
            frame: 0,
            text: text.to_owned(),
            field: Rect::NOTHING,
        };
        fx.run(Vec::new());
        fx.run(Vec::new());
        fx
    }

    fn run(&mut self, events: Vec<Event>) {
        self.frame += 1;
        let text = &mut self.text;
        let mut field = Rect::NOTHING;
        let mut out = self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 * 0.05),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                ..Default::default()
            },
            |ui| {
                let _ = ui.button("Before");
                field = ui
                    .add(ValueField::singleline(text).with(|e| e.id(egui::Id::unique("field"))))
                    .rect;
            },
        );
        out.textures_delta.clear();
        self.field = field;
    }

    fn press(&mut self, at: Pos2, pressed: bool) {
        self.run(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }

    fn click(&mut self, at: Pos2) {
        self.run(vec![Event::PointerMoved(at)]);
        self.press(at, true);
        self.press(at, false);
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

    fn type_text(&mut self, s: &str) {
        self.run(vec![Event::Text(s.to_owned())]);
        self.run(Vec::new());
    }

    /// The field's selection as (first, last) character indices.
    fn selection(&self) -> Option<(usize, usize)> {
        let state = egui::TextEdit::load_state(&self.ctx, egui::Id::unique("field"))?;
        let r = state.cursor.char_range()?;
        let (a, b): (usize, usize) = (r.primary.index.into(), r.secondary.index.into());
        Some((a.min(b), a.max(b)))
    }

    /// A point inside the field, `frac` of the way across its text.
    fn inside(&self, frac: f32) -> Pos2 {
        Pos2::new(
            self.field.left() + 4.0 + (self.field.width() - 8.0) * frac,
            self.field.center().y,
        )
    }
}

#[test]
fn a_click_into_an_unfocused_field_selects_its_whole_value_so_typing_replaces_it() {
    let mut fx = Fx::new("120%");
    fx.click(fx.inside(0.1));
    assert_eq!(fx.selection(), Some((0, 4)));
    fx.type_text("150");
    assert_eq!(fx.text, "150");
}

#[test]
fn a_click_in_an_already_focused_field_places_the_caret() {
    let mut fx = Fx::new("1200 mm");
    fx.click(fx.inside(0.9));
    assert_eq!(fx.selection(), Some((0, 7)));
    let at = Pos2::new(fx.field.left() + 6.0, fx.field.center().y);
    fx.click(at);
    let (a, b) = fx.selection().expect("a caret");
    assert_eq!(a, b, "a caret, not a selection");
    assert!(a < 7);
}

#[test]
fn a_double_click_selects_a_word() {
    let mut fx = Fx::new("1200 mm");
    let at = Pos2::new(fx.field.left() + 8.0, fx.field.center().y);
    // First click focuses (and selects all); the second makes a double-click.
    fx.run(vec![Event::PointerMoved(at)]);
    fx.press(at, true);
    fx.press(at, false);
    fx.press(at, true);
    fx.press(at, false);
    fx.run(Vec::new());
    assert_eq!(fx.selection(), Some((0, 4)), "the word 1200");
}

#[test]
fn tab_into_a_field_selects_its_whole_value() {
    let mut fx = Fx::new("120%");
    fx.key(Key::Tab);
    fx.key(Key::Tab);
    assert_eq!(fx.selection(), Some((0, 4)));
    fx.type_text("90");
    assert_eq!(fx.text, "90");
}

#[test]
fn a_drag_into_an_unfocused_field_still_selects_what_it_drags_over() {
    let mut fx = Fx::new("1200 mm");
    let from = Pos2::new(fx.field.left() + 6.0, fx.field.center().y);
    fx.run(vec![Event::PointerMoved(from)]);
    fx.press(from, true);
    for x in [12.0, 20.0, 26.0] {
        fx.run(vec![Event::PointerMoved(Pos2::new(
            fx.field.left() + x,
            from.y,
        ))]);
    }
    fx.press(Pos2::new(fx.field.left() + 26.0, from.y), false);
    fx.run(Vec::new());
    let (a, b) = fx.selection().expect("a selection");
    assert!(
        b > a && (a, b) != (0, 7),
        "a dragged part, not all: {a}..{b}"
    );
}
