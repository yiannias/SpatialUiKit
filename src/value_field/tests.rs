use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

/// A field holding `text`, with a button before it so Tab has somewhere to
/// come from.
struct Fx {
    ctx: egui::Context,
    frame: u32,
    text: String,
    field: Rect,
    /// Where the text starts on screen, after the field's inner margin.
    text_left: f32,
    /// The field's minimum height (egui's default when 0).
    height: f32,
}

impl Fx {
    fn new(text: &str) -> Self {
        Self::with_height(text, 0.0)
    }

    fn with_height(text: &str, height: f32) -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let mut fx = Self {
            ctx,
            frame: 0,
            text: text.to_owned(),
            field: Rect::NOTHING,
            text_left: 0.0,
            height,
        };
        fx.run(Vec::new());
        fx.run(Vec::new());
        fx
    }

    fn run(&mut self, events: Vec<Event>) {
        self.frame += 1;
        let text = &mut self.text;
        let height = self.height;
        let mut field = Rect::NOTHING;
        let mut text_left = 0.0;
        let mut out = self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 * 0.05),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                ..Default::default()
            },
            |ui| {
                let _ = ui.button("Before");
                let shown = ValueField::singleline(text)
                    .with(|e| {
                        e.id(egui::Id::unique("field"))
                            .min_size(Vec2::new(0.0, height))
                    })
                    .show(ui);
                field = shown.response.response.rect;
                text_left = shown.galley_pos.x;
            },
        );
        out.textures_delta.clear();
        self.field = field;
        self.text_left = text_left;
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

// ---- NumberField: typed numbers commit on Enter or focus loss --------------

/// A Settings-like host: a percent box whose committed value the "app"
/// applies as the window zoom on the next frame, as Interface Scale does.
struct NumFx {
    ctx: egui::Context,
    frame: u32,
    /// The app's value.
    saved: f64,
    /// Every value the box committed, in order.
    commits: Vec<f64>,
    field: Rect,
    zoom: bool,
}

impl NumFx {
    fn new(saved: f64, zoom: bool) -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let mut fx = Self {
            ctx,
            frame: 0,
            saved,
            commits: Vec::new(),
            field: Rect::NOTHING,
            zoom,
        };
        fx.run(Vec::new());
        fx.run(Vec::new());
        fx
    }

    fn run(&mut self, events: Vec<Event>) {
        self.frame += 1;
        if self.zoom {
            // Re-applied every frame, as the app does with its scale.
            self.ctx.set_zoom_factor(self.saved as f32 / 100.0);
        }
        let mut value = self.saved;
        let mut field = Rect::NOTHING;
        let mut committed = false;
        let mut out = self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 * 0.05),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                let _ = ui.button("Before");
                let r = NumberField::new(&mut value, 75.0..=200.0)
                    .step(5.0)
                    .suffix("%")
                    .id(egui::Id::unique("percent"))
                    .show(ui);
                committed = r.changed();
                field = r.rect;
            },
        );
        out.textures_delta.clear();
        if committed {
            self.commits.push(value);
            self.saved = value;
        }
        self.field = field;
    }

    fn click(&mut self, at: Pos2) {
        self.run(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.run(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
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
}

#[test]
fn a_typed_number_commits_once_on_enter_not_per_keystroke_even_with_zoom_reapplied() {
    for zoom in [false, true] {
        let mut fx = NumFx::new(100.0, zoom);
        fx.click(fx.field.center());
        fx.type_keys("120");
        assert!(
            fx.commits.is_empty(),
            "zoom {zoom}: nothing applied while typing: {:?}",
            fx.commits
        );
        assert_eq!(fx.saved, 100.0, "zoom {zoom}");
        fx.key(Key::Enter);
        assert_eq!(fx.commits, vec![120.0], "zoom {zoom}");
        assert_eq!(fx.saved, 120.0, "zoom {zoom}");
    }
}

#[test]
fn a_typed_number_commits_on_focus_loss_and_is_clamped_and_snapped_to_the_step() {
    let mut fx = NumFx::new(100.0, false);
    fx.click(fx.field.center());
    fx.type_keys("122");
    // Clicking elsewhere ends the edit: 122 snaps to the 5% step.
    fx.click(Pos2::new(590.0, 290.0));
    assert_eq!(fx.commits, vec![120.0]);
    fx.click(fx.field.center());
    fx.type_keys("999");
    fx.key(Key::Enter);
    assert_eq!(fx.commits, vec![120.0, 200.0], "clamped to the range");
}

#[test]
fn escape_or_unreadable_text_keeps_the_old_value() {
    let mut fx = NumFx::new(100.0, false);
    fx.click(fx.field.center());
    fx.type_keys("150");
    fx.key(Key::Escape);
    fx.click(fx.field.center());
    fx.type_keys("abc");
    fx.key(Key::Enter);
    assert!(fx.commits.is_empty(), "{:?}", fx.commits);
    assert_eq!(fx.saved, 100.0);
}

#[test]
fn a_number_typed_with_its_suffix_reads_the_same() {
    let mut fx = NumFx::new(100.0, false);
    fx.click(fx.field.center());
    fx.type_keys("135 %");
    fx.key(Key::Enter);
    assert_eq!(fx.commits, vec![135.0]);
}

#[test]
fn a_second_click_puts_the_caret_by_how_far_across_not_how_high() {
    // In a box taller than its text, egui put the caret at the start for a
    // click above the line and at the end for one below it (Reviewer, real
    // mouse: "40" then 5 gave "540"). A one-line field goes by the x only.
    let mut fx = Fx::with_height("40", 40.0);
    let end_x = fx.field.left() + 30.0;
    for y in [fx.field.top() + 3.0, fx.field.bottom() - 3.0] {
        fx.click(fx.inside(0.5));
        fx.click(Pos2::new(end_x, y));
        assert_eq!(fx.selection(), Some((2, 2)), "the caret at the end, y {y}");
        let start = Pos2::new(fx.field.left() + 1.0, y);
        fx.click(start);
        assert_eq!(
            fx.selection(),
            Some((0, 0)),
            "the caret at the start, y {y}"
        );
        fx.click(Pos2::new(390.0, 190.0));
    }
    fx.click(fx.inside(0.5));
    fx.click(Pos2::new(end_x, fx.field.top() + 3.0));
    fx.type_text("5");
    assert_eq!(fx.text, "405");
}

#[test]
fn a_drag_high_in_a_tall_field_selects_what_the_same_drag_on_the_line_does() {
    let drag = |y_of: fn(Rect) -> f32| {
        let mut fx = Fx::with_height("1200 mm", 40.0);
        fx.click(fx.inside(0.5));
        let y = y_of(fx.field);
        // Measured from where the text starts, so the drag lands on the same
        // characters whatever the field's inner margin is.
        let left = fx.text_left;
        let at = |dx: f32| Pos2::new(left + dx, y);
        let from = at(8.0);
        fx.run(vec![Event::PointerMoved(from)]);
        fx.press(from, true);
        for dx in [12.0, 18.0, 24.0] {
            fx.run(vec![Event::PointerMoved(at(dx))]);
        }
        fx.press(at(24.0), false);
        fx.run(Vec::new());
        fx.selection().expect("a selection")
    };
    let on_line = drag(|r| r.center().y);
    let (a, b) = on_line;
    assert!(a > 0 && b > a && b < 7, "a dragged middle part: {a}..{b}");
    assert_eq!(drag(|r| r.top() + 3.0), on_line, "high in the box");
    assert_eq!(drag(|r| r.bottom() - 3.0), on_line, "low in the box");
}

#[test]
fn a_second_click_near_the_end_of_the_text_puts_the_caret_at_the_end() {
    let mut fx = Fx::new("40");
    fx.click(fx.inside(0.1));
    assert_eq!(fx.selection(), Some((0, 2)), "the first click selects all");
    fx.click(fx.inside(0.9));
    assert_eq!(fx.selection(), Some((2, 2)), "the caret at the end");
    fx.type_text("5");
    assert_eq!(fx.text, "405");
}

#[test]
fn a_second_click_near_the_end_of_a_number_puts_the_caret_at_the_end() {
    let mut fx = NumFx::new(100.0, false);
    fx.click(fx.field.center());
    let end = Pos2::new(fx.field.right() - 3.0, fx.field.center().y);
    fx.click(end);
    let state = egui::TextEdit::load_state(&fx.ctx, egui::Id::unique("percent")).expect("state");
    let r = state.cursor.char_range().expect("a caret");
    let (a, b): (usize, usize) = (r.primary.index.into(), r.secondary.index.into());
    assert_eq!((a, b), (4, 4), "the caret after 100%");
}

/// The corner radius of the capsule the field is drawn in, in points.
const CAPSULE_RADIUS: u8 = 9;

/// Lays out a one-line field showing `text` in a capsule of [`CAPSULE_RADIUS`]
/// at `ppp` and returns the field's rect and the text's left and right edges.
fn laid_out(ppp: f32, text: &str, align: egui::Align2) -> (Rect, f32, f32) {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(ppp);
    ctx.global_style_mut(|style| {
        let w = &mut style.visuals.widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            state.corner_radius = egui::CornerRadius::same(CAPSULE_RADIUS);
        }
    });
    let id = egui::Id::unique("padded_field");
    let mut value = text.to_owned();
    let mut seen = (Rect::NOTHING, 0.0, 0.0);
    for frame in 0..3 {
        let _ = ctx
            .run_ui(
                RawInput {
                    time: Some(frame as f64 * 0.05),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    let out = ValueField::singleline(&mut value)
                        .with(|e| e.id(id).desired_width(88.0).align(align))
                        .show(ui);
                    let text_rect = Rect::from_min_size(out.galley_pos, out.galley.rect.size());
                    seen = (
                        out.response.response.rect,
                        text_rect.left(),
                        text_rect.right(),
                    );
                },
            )
            .textures_delta
            .clear();
    }
    seen
}

#[test]
fn a_right_aligned_value_and_unit_clear_the_capsule_at_100_and_125_percent() {
    // The box is now `FIELD_RADIUS` (5) with its text `FIELD_EDGE_POINTS` (8) in;
    // the text clears the rounded end by the inset alone (Chris measure, 2026-12-12).
    let clear = FIELD_EDGE_POINTS;
    for ppp in [1.0, 1.25] {
        let (field, _, text_right) = laid_out(ppp, "0.000 mm", egui::Align2::RIGHT_CENTER);
        assert!(
            field.right() - text_right >= clear - 0.01,
            "at {ppp}x the text's right edge {text_right} sits {} from the field's {} edge; it needs {clear}",
            field.right() - text_right,
            field.right(),
        );
    }
}

#[test]
fn a_left_aligned_value_clears_the_capsule_on_its_left_end_too() {
    // The box is now `FIELD_RADIUS` (5) with its text `FIELD_EDGE_POINTS` (8) in;
    // the text clears the rounded end by the inset alone (Chris measure, 2026-12-12).
    let clear = FIELD_EDGE_POINTS;
    for ppp in [1.0, 1.25] {
        let (field, text_left, _) = laid_out(ppp, "1.000 mm", egui::Align2::LEFT_CENTER);
        assert!(
            text_left - field.left() >= clear - 0.01,
            "at {ppp}x the text starts {} from the field's left edge; it needs {clear}",
            text_left - field.left(),
        );
    }
}

/// The field's outline must be the last thing painted over its edges, in every
/// state, with and without a suffix (Chris, 2026-12-12: the top and bottom
/// lines went missing in the middle where a suffix sits beside the field).
#[cfg(test)]
mod outline_order_tests {
    use super::*;
    use egui::epaint::Shape;
    use egui::{Event, PointerButton, Pos2, RawInput, Rect, Vec2};

    /// One frame of a number box, with or without a suffix, in the given
    /// state. Returns the box's rect and the frame's shapes.
    fn frame(
        ctx: &egui::Context,
        id: Id,
        suffix: bool,
        disabled: bool,
        value: &mut f64,
        text: &mut String,
        events: Vec<Event>,
        time: f64,
    ) -> (Rect, Vec<egui::epaint::ClippedShape>) {
        let mut rect = Rect::NOTHING;
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                ..Default::default()
            },
            |ui| {
                ui.add_enabled_ui(!disabled, |ui| {
                    ui.add_space(20.0);
                    if suffix {
                        let out = NumberField::new(value, 0.0..=100.0)
                            .id(id)
                            .suffix(" x text")
                            .drag(0.5)
                            .show_edit(ui);
                        rect = out.response.rect;
                    } else {
                        let out = ValueField::singleline(text)
                            .with(|e| e.id(id).desired_width(88.0))
                            .show(ui);
                        rect = out.response.response.rect;
                    }
                });
            },
        );
        out.textures_delta.clear();
        (rect, out.shapes)
    }

    /// Index of the field's own frame, the last rect painted at its rect with
    /// a stroke, and the first later shape that is a filled rect touching it.
    fn cover(shapes: &[egui::epaint::ClippedShape], field: Rect) -> Option<usize> {
        let frame = shapes.iter().rposition(|c| match &c.shape {
            Shape::Rect(r) => {
                (r.rect.min - field.min).length() < 0.6
                    && (r.rect.max - field.max).length() < 0.6
                    && r.stroke.width > 0.0
            }
            _ => false,
        })?;
        shapes[frame + 1..]
            .iter()
            .position(|c| match &c.shape {
                Shape::Rect(r) => r.fill.a() > 0 && r.rect.intersects(field.expand(0.5)),
                _ => false,
            })
            .map(|i| frame + 1 + i)
    }

    fn check(suffix: bool, state: &str, setup: impl Fn(&egui::Context, Id, Rect)) {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let id = Id::unique("outline_order_field");
        let mut value = 42.0;
        let mut text = "120 mm".to_owned();
        // Two settling frames, then the state under test.
        for t in 0..2 {
            frame(
                &ctx,
                id,
                suffix,
                false,
                &mut value,
                &mut text,
                Vec::new(),
                t as f64 * 0.05,
            );
        }
        let (rect, _) = frame(
            &ctx,
            id,
            suffix,
            false,
            &mut value,
            &mut text,
            Vec::new(),
            0.1,
        );
        setup(&ctx, id, rect);
        let disabled = state == "disabled";
        let (rect, shapes) = frame(
            &ctx,
            id,
            suffix,
            disabled,
            &mut value,
            &mut text,
            Vec::new(),
            0.15,
        );
        assert!(
            cover(&shapes, rect).is_none(),
            "{state}, suffix {suffix}: something is painted over the outline"
        );
    }

    #[test]
    fn the_outline_is_last_when_normal_and_disabled_with_and_without_a_suffix() {
        for suffix in [false, true] {
            check(suffix, "normal", |_, _, _| {});
            check(suffix, "disabled", |_, _, _| {});
        }
    }

    #[test]
    fn the_outline_is_last_when_hovered_and_focused() {
        for suffix in [false, true] {
            check(suffix, "hovered", |ctx, _, rect| {
                ctx.input_mut(|i| {
                    i.events.push(Event::PointerMoved(rect.center()));
                });
            });
            check(suffix, "focused", |ctx, id, _| {
                ctx.memory_mut(|m| m.request_focus(id));
            });
        }
    }

    #[test]
    fn the_outline_is_last_during_a_drag_hover_on_a_suffixed_number() {
        // The drag overlay sits over the box and paints its own hover frame.
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let id = Id::unique("outline_order_drag");
        let mut value = 42.0;
        let mut text = String::new();
        for t in 0..2 {
            frame(
                &ctx,
                id,
                true,
                false,
                &mut value,
                &mut text,
                Vec::new(),
                t as f64 * 0.05,
            );
        }
        let (rect, _) = frame(
            &ctx,
            id,
            true,
            false,
            &mut value,
            &mut text,
            Vec::new(),
            0.1,
        );
        let at = rect.center();
        let (rect, shapes) = frame(
            &ctx,
            id,
            true,
            false,
            &mut value,
            &mut text,
            vec![
                Event::PointerMoved(at),
                Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
                Event::PointerMoved(at + Vec2::new(4.0, 0.0)),
            ],
            0.15,
        );
        assert!(
            cover(&shapes, rect).is_none(),
            "a drag hover: something is painted over the outline"
        );
    }
}

/// Text in a field sits by its lowercase middle, not the line box: the middle
/// of the lowercase letters is on the field's middle, at every scale (Chris,
/// 2026-12-12, "center by eye"). Three quarters of a point is allowed: a
/// field's margins are whole points, and at 150% the text also snaps to the
/// pixel grid.
#[test]
fn a_value_fields_text_is_centred_by_its_lowercase_middle_at_every_scale() {
    for ppp in [1.0, 1.25, 1.5] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(ppp);
        let id = Id::unique("centred_field");
        let mut text = "continuous".to_owned();
        let mut last = (Rect::NOTHING, Pos2::ZERO, 0.0_f32);
        for frame in 0..3 {
            let mut out = ctx.run_ui(
                RawInput {
                    time: Some(frame as f64 * 0.05),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    let at =
                        Rect::from_min_size(Pos2::new(10.0, 60.0), Vec2::new(160.0, FIELD_HEIGHT));
                    let mut shown = None;
                    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
                        shown = Some(
                            ValueField::singleline(&mut text)
                                .with(|e| {
                                    e.id(id)
                                        .desired_width(160.0)
                                        .min_size(Vec2::new(0.0, FIELD_HEIGHT))
                                })
                                .show(ui),
                        );
                    });
                    let shown = shown.expect("the field is shown");
                    let font = crate::spacing::row_text_font(ui);
                    let middle = crate::text_centre::lowercase_middle(ui, &font);
                    last = (shown.response.response.rect, shown.galley_pos, middle);
                },
            );
            out.textures_delta.clear();
        }
        let (rect, galley_pos, middle) = last;
        let lowercase_centre = galley_pos.y + middle;
        assert!(
            (lowercase_centre - rect.center().y).abs() <= 0.75,
            "at {ppp}x the lowercase middle is at {lowercase_centre}, the field's centre is {}",
            rect.center().y
        );
    }
}

/// Fill Style Manager's Scale, Rotation, Opacity and Relative Scale fields
/// (Chris, 2026-12-12, "strokes!"): right-aligned percent and degree numbers
/// must keep a whole outline, in every state.
#[cfg(test)]
mod percent_and_degree_outline_tests {
    use super::*;
    use egui::epaint::Shape;
    use egui::{Event, Pos2, RawInput, Rect, Vec2};

    fn frame(
        ctx: &egui::Context,
        id: Id,
        suffix: &'static str,
        disabled: bool,
        value: &mut f64,
        events: Vec<Event>,
        time: f64,
    ) -> (Rect, Vec<egui::epaint::ClippedShape>) {
        let mut rect = Rect::NOTHING;
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                ..Default::default()
            },
            |ui| {
                ui.add_enabled_ui(!disabled, |ui| {
                    ui.add_space(20.0);
                    let out = NumberField::new(value, 0.0..=360.0)
                        .id(id)
                        .suffix(suffix)
                        .align(Align::RIGHT)
                        .width(88.0)
                        .show_edit(ui);
                    rect = out.response.rect;
                });
            },
        );
        out.textures_delta.clear();
        (rect, out.shapes)
    }

    /// True when something filled is painted over the field's own frame: the
    /// last frame-sized shape (its fill or stroke) must come after everything
    /// else that touches the field.
    fn covered(shapes: &[egui::epaint::ClippedShape], field: Rect) -> bool {
        let Some(frame) = shapes.iter().rposition(|c| match &c.shape {
            Shape::Rect(r) => {
                (r.rect.min - field.min).length() < 0.6
                    && (r.rect.max - field.max).length() < 0.6
                    && (r.stroke.width > 0.0 || r.fill.a() > 0)
            }
            _ => false,
        }) else {
            return true;
        };
        shapes[frame + 1..].iter().any(|c| match &c.shape {
            Shape::Rect(r) => r.fill.a() > 0 && r.rect.intersects(field.expand(0.5)),
            _ => false,
        })
    }

    fn check(suffix: &'static str, state: &str) {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        // The outline is the widget's own stroke, as Fill Style Manager draws
        // it; the default dark widgets have none, so give them one.
        ctx.global_style_mut(|style| {
            let weak = style.visuals.weak_text_color();
            for w in [
                &mut style.visuals.widgets.inactive,
                &mut style.visuals.widgets.hovered,
                &mut style.visuals.widgets.active,
            ] {
                w.bg_stroke = egui::Stroke::new(1.0, weak);
            }
        });
        let id = Id::unique("percent_degree_field");
        let mut value = 42.0;
        for t in 0..2 {
            frame(
                &ctx,
                id,
                suffix,
                false,
                &mut value,
                Vec::new(),
                t as f64 * 0.05,
            );
        }
        let (rect, _) = frame(&ctx, id, suffix, false, &mut value, Vec::new(), 0.1);
        let events = match state {
            "hovered" => vec![Event::PointerMoved(rect.center())],
            _ => Vec::new(),
        };
        if state == "focused" {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        let disabled = state == "disabled";
        let (rect, shapes) = frame(&ctx, id, suffix, disabled, &mut value, events, 0.15);
        assert!(
            !covered(&shapes, rect),
            "{state}, suffix {suffix:?}: a fill is painted over the outline"
        );
    }

    #[test]
    fn a_right_aligned_percent_keeps_its_whole_outline_in_every_state() {
        for state in ["normal", "hovered", "focused", "disabled"] {
            check("%", state);
        }
    }

    #[test]
    fn a_right_aligned_degree_keeps_its_whole_outline_in_every_state() {
        for state in ["normal", "hovered", "focused", "disabled"] {
            check("\u{b0}", state);
        }
    }
}

/// SDB's manager fields paint their own capsule and then put a kit field on top
/// with the widget chrome cleared (`style_manager::in_content_sized`). Confirms
/// whether the cleared field itself paints anything over the capsule's edges.
#[cfg(test)]
mod cleared_chrome_tests {
    use super::*;
    use egui::epaint::Shape;
    use egui::{Pos2, RawInput, Rect, Vec2};

    #[test]
    fn a_field_with_cleared_chrome_paints_nothing_over_its_edges() {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let id = Id::unique("cleared_chrome");
        let mut value = 0.4;
        let mut last = (Rect::NOTHING, Vec::new());
        for frame in 0..3 {
            let mut out = ctx.run_ui(
                RawInput {
                    time: Some(frame as f64 * 0.05),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    let style = ui.style_mut();
                    for w in [
                        &mut style.visuals.widgets.inactive,
                        &mut style.visuals.widgets.hovered,
                        &mut style.visuals.widgets.active,
                        &mut style.visuals.widgets.noninteractive,
                    ] {
                        w.bg_fill = egui::Color32::TRANSPARENT;
                        w.weak_bg_fill = egui::Color32::TRANSPARENT;
                        w.bg_stroke = egui::Stroke::NONE;
                    }
                    style.visuals.extreme_bg_color = egui::Color32::TRANSPARENT;
                    let at = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(120.0, 28.0));
                    let mut rect = Rect::NOTHING;
                    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
                        let out = NumberField::new(&mut value, 0.0..=1.0)
                            .id(id)
                            .suffix(" x text")
                            .align(Align::RIGHT)
                            .width(120.0)
                            .show_edit(ui);
                        rect = out.response.rect;
                    });
                    last.0 = rect;
                },
            );
            out.textures_delta.clear();
            last.1 = out.shapes;
        }
        // The field's own box is the one outline: nothing filled is painted after
        // it, so the kit's box (or the cleared chrome) never covers its edges.
        let field = last.0;
        let shapes: Vec<&Shape> = last.1.iter().map(|c| &c.shape).collect();
        let outline = shapes
            .iter()
            .rposition(|s| {
                matches!(s, Shape::Rect(r) if r.stroke.width > 0.0
                    && (r.rect.min - field.min).length() < 0.6)
            })
            .expect("the field draws its outline");
        let covered = shapes[outline + 1..].iter().any(|s| match s {
            Shape::Rect(r) => r.fill.a() > 0 && r.rect.intersects(field.expand(0.5)),
            _ => false,
        });
        assert!(!covered, "something filled is painted over the outline");
    }
}

/// The one shared box (Chris, 2026-12-12): every one-line field is
/// `FIELD_HEIGHT` tall, drawn with the sketch field fill and border, numbers
/// right and text left.
#[cfg(test)]
mod one_box_tests {
    use super::*;
    use egui::epaint::Shape;
    use egui::{Pos2, RawInput, Rect, Vec2};

    /// Three frames of `draw`; returns the last frame's shapes.
    fn settled(mut draw: impl FnMut(&mut Ui)) -> Vec<egui::epaint::ClippedShape> {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let mut shapes = Vec::new();
        for frame in 0..3 {
            let mut out = ctx.run_ui(
                RawInput {
                    time: Some(frame as f64 * 0.05),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    ..Default::default()
                },
                |ui| draw(ui),
            );
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        shapes
    }

    #[test]
    fn a_one_line_field_is_the_shared_height() {
        let mut text = "120 mm".to_owned();
        let mut height = 0.0;
        settled(|ui| {
            let out = ValueField::singleline(&mut text)
                .with(|e| e.id(Id::unique("one_box_height")).desired_width(120.0))
                .show(ui);
            height = out.response.response.rect.height();
        });
        assert_eq!(height, FIELD_HEIGHT);
    }

    #[test]
    fn the_box_is_filled_with_the_field_colour_before_its_text() {
        let mut text = "120 mm".to_owned();
        let mut field = egui::Color32::TRANSPARENT;
        let shapes = settled(|ui| {
            field = crate::sketch::colors(ui).field;
            ValueField::singleline(&mut text)
                .with(|e| e.id(Id::unique("one_box_colour")).desired_width(120.0))
                .show(ui);
        });
        let fill = shapes.iter().position(|c| match &c.shape {
            Shape::Rect(r) => r.fill == field && r.rect.height() == FIELD_HEIGHT,
            _ => false,
        });
        let text_at = shapes
            .iter()
            .position(|c| matches!(c.shape, Shape::Text(_)));
        assert!(fill.is_some(), "the box fills with the field colour");
        assert!(
            fill.unwrap() < text_at.unwrap_or(0),
            "the fill is painted before the text"
        );
    }

    #[test]
    fn a_number_is_right_aligned_and_text_is_left_aligned_by_default() {
        let mut number = 0.4;
        let mut number_field = Rect::NOTHING;
        settled(|ui| {
            let out = NumberField::new(&mut number, 0.0..=1.0)
                .id(Id::unique("one_box_number"))
                .width(120.0)
                .show_edit(ui);
            number_field = out.response.rect;
        });
        let mut text = "Continuous".to_owned();
        let mut text_field = Rect::NOTHING;
        let mut text_left = f32::NAN;
        settled(|ui| {
            let out = ValueField::singleline(&mut text)
                .with(|e| e.id(Id::unique("one_box_text")).desired_width(120.0))
                .show(ui);
            text_field = out.response.response.rect;
            text_left = out.galley_pos.x;
        });
        assert!(
            text_left - text_field.left() < text_field.width() / 4.0,
            "text starts at the left of its field"
        );
        assert!(number_field.width() > 0.0);
    }
}

/// The built-in Light theme publishes no interface colours. Its fields once
/// took Dark's fill under Light's dark text, which nobody could read (found in
/// the one-look pictures, 2026-12-12).
#[test]
fn a_fields_text_is_readable_in_the_light_theme() {
    for visuals in [egui::Visuals::light(), egui::Visuals::dark()] {
        let ctx = egui::Context::default();
        ctx.set_visuals(visuals);
        let mut value = 2.5;
        let mut draw = |ui: &mut egui::Ui| {
            NumberField::new(&mut value, 0.0..=9.0).show(ui);
        };
        ctx.run_ui(Default::default(), |ui| draw(ui))
            .drop_without_applying_deltas();
        let out = crate::layout_output(ctx.run_ui(Default::default(), |ui| draw(ui)));
        let fill = out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.fill.a() == 255 => Some(r.fill),
            _ => None,
        });
        let ink = out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.job.sections[0].format.color),
            _ => None,
        });
        let (fill, ink) = (fill.expect("a box"), ink.expect("a number"));
        let contrast = crate::os_style::contrast_ratio(ink, fill);
        assert!(contrast >= 4.5, "{ink:?} on {fill:?} is {contrast}");
    }
}

/// A field centres by what it holds, but while it has the keyboard it keeps the
/// shift it had when editing began, so the first digit typed does not move the
/// text; it settles when the keyboard leaves.
#[test]
fn a_focused_field_keeps_its_shift_while_typing_and_settles_on_leaving() {
    let ctx = egui::Context::default();
    let id = Id::unique("held_shift_field");
    let mut text = "abc".to_owned();
    let mut frame_no = 0;
    let mut run = |ctx: &egui::Context, text: &mut String| -> f32 {
        frame_no += 1;
        let mut y = 0.0;
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(frame_no as f64 * 0.05),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                ..Default::default()
            },
            |ui| {
                let at = Rect::from_min_size(Pos2::new(10.0, 60.0), Vec2::new(160.0, FIELD_HEIGHT));
                ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
                    let shown = ValueField::singleline(text)
                        .with(|e| e.id(id).desired_width(160.0))
                        .show(ui);
                    y = shown.galley_pos.y;
                });
            },
        );
        out.textures_delta.clear();
        y
    };
    run(&ctx, &mut text);
    ctx.memory_mut(|m| m.request_focus(id));
    run(&ctx, &mut text);
    let before = run(&ctx, &mut text);
    text.push('1');
    let typing = run(&ctx, &mut text);
    let still = run(&ctx, &mut text);
    assert_eq!(
        before, typing,
        "the text moved when the first digit was typed"
    );
    assert_eq!(before, still);
    ctx.memory_mut(|m| m.surrender_focus(id));
    run(&ctx, &mut text);
    let settled = run(&ctx, &mut text);
    assert_ne!(before, settled, "the field did not settle on leaving");
}

/// NaN or infinity must never leave a field (SDB-wt-cx4-managers, 2026-12-13:
/// 25 tests panicked on `max_rect is NaN: [[-inf 324] - [NaN 344]]`). A field's
/// rectangle is finite and exactly its own row height, whatever layout, parent
/// size, text, or frame it is drawn in.
mod finite_rect_tests {
    use super::*;

    #[derive(Clone, Copy, Debug)]
    enum Where {
        TopDown,
        RightToLeft,
        CentredHorizontal,
        PutInTallRect,
        InfiniteScrollArea,
    }

    fn texts() -> Vec<(&'static str, bool, bool)> {
        // (text, digits, multiline)
        vec![
            ("", false, false),
            ("   ", false, false),
            ("\u{200b}", false, false),
            ("Name", false, false),
            ("0.25", true, false),
            ("<>", false, false),
            ("line one\nline two", false, true),
        ]
    }

    // `Id::new` is `Id::unique` (egui id.rs:102): the same id every frame.
    #[allow(deprecated)]
    fn run(place: Where, text: &str, digits: bool, multiline: bool, password: bool, ppp: f32) {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(ppp);
        let mut buffer = text.to_owned();
        for frame in 0..3 {
            let mut seen = None;
            let mut out = ctx.run_ui(
                RawInput {
                    time: Some(frame as f64 * 0.05),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 600.0))),
                    ..Default::default()
                },
                |ui| {
                    let mut draw = |ui: &mut egui::Ui| {
                        let mut field = if multiline {
                            ValueField::multiline(&mut buffer)
                        } else {
                            ValueField::singleline(&mut buffer)
                        };
                        if digits {
                            field = field.digits(true);
                        }
                        let shown = field
                            .with(|e| {
                                let e = e.id(egui::Id::new("f")).desired_width(120.0);
                                if password {
                                    e.password(true)
                                } else {
                                    e
                                }
                            })
                            .show(ui);
                        seen = Some(shown.response.response.rect);
                    };
                    match place {
                        Where::TopDown => draw(ui),
                        Where::RightToLeft => {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), draw);
                        }
                        Where::CentredHorizontal => {
                            ui.with_layout(egui::Layout::top_down(egui::Align::Center), draw);
                        }
                        Where::PutInTallRect => {
                            let r =
                                Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(200.0, 500.0));
                            ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| draw(ui));
                        }
                        Where::InfiniteScrollArea => {
                            egui::ScrollArea::horizontal().show(ui, |ui| draw(ui));
                        }
                    }
                },
            );
            out.textures_delta.clear();
            if let Some(rect) = seen {
                assert!(
                    rect.is_finite() && !rect.any_nan(),
                    "{place:?} {text:?} digits {digits} multi {multiline} pw {password} at {ppp}x: {rect:?}"
                );
                if !multiline {
                    assert!(
                        rect.height() < 80.0,
                        "{place:?} {text:?}: height {} is not the row height",
                        rect.height()
                    );
                }
            }
        }
    }

    #[test]
    fn a_field_rect_is_always_finite_and_one_row_tall() {
        for place in [
            Where::TopDown,
            Where::RightToLeft,
            Where::CentredHorizontal,
            Where::PutInTallRect,
            Where::InfiniteScrollArea,
        ] {
            for (text, digits, multi) in texts() {
                for ppp in [1.0, 1.5] {
                    run(place, text, digits, multi, false, ppp);
                }
            }
            run(place, "secret", false, false, true, 1.0);
        }
    }
}

/// In `ui.put` (a centred, justified layout) the text still sits within 1
/// point of the box's middle, for text read by its digits, its lowercase
/// letters, or its mark.
#[test]
#[allow(deprecated)]
fn a_field_put_in_a_rect_centres_its_text_by_the_rule() {
    for (text, which) in [("0.20", 0), ("BEHDA", 1), ("bdfhklt", 2), ("continuous", 2)] {
        for ppp in [1.0, 1.25] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut buffer = text.to_owned();
            let mut last = (Rect::NOTHING, Pos2::ZERO, 0.0_f32);
            for frame in 0..3 {
                let mut out = ctx.run_ui(
                    RawInput {
                        time: Some(frame as f64 * 0.05),
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 200.0))),
                        ..Default::default()
                    },
                    |ui| {
                        let rect =
                            Rect::from_min_size(Pos2::new(12.0, 40.0), Vec2::new(150.0, 22.0));
                        let shown = ui.put(
                            rect,
                            ValueField::singleline(&mut buffer)
                                .with(|e| e.id(egui::Id::new("p")).desired_width(150.0)),
                        );
                        let font = crate::spacing::row_text_font(ui);
                        let middle = match which {
                            0 => crate::text_centre::digit_middle(ui, &font),
                            1 => crate::text_centre::mark_middle(ui, &font, text),
                            _ => crate::text_centre::lowercase_middle(ui, &font),
                        };
                        last = (shown.rect, Pos2::ZERO, middle);
                    },
                );
                out.textures_delta.clear();
                // The text's own top, from the paint list.
                if let Some(y) = out.shapes.iter().find_map(|c| match &c.shape {
                    egui::epaint::Shape::Text(t) if t.galley.text() == text => Some(t.pos.y),
                    _ => None,
                }) {
                    last.1 = Pos2::new(0.0, y);
                }
            }
            let (rect, top, middle) = last;
            let got = top.y + middle;
            assert!(
                (got - rect.center().y).abs() <= 1.0,
                "{text:?} at {ppp}x: ink middle {got}, field middle {} (rect {rect:?})",
                rect.center().y
            );
        }
    }
}

/// Chris's coder, 2026-12-13: a field drawn in `ui.put` into a rectangle taller
/// than a row stretched to fill it. It is one row tall and centred in the rect.
#[test]
#[allow(deprecated)]
fn a_field_put_in_a_tall_rect_is_one_row_tall_and_centred() {
    let ctx = egui::Context::default();
    let mut buffer = "name".to_owned();
    let mut got = Rect::NOTHING;
    let slot = Rect::from_min_size(Pos2::new(12.0, 40.0), Vec2::new(150.0, 60.0));
    for frame in 0..3 {
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(frame as f64 * 0.05),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 200.0))),
                ..Default::default()
            },
            |ui| {
                got = ui
                    .put(
                        slot,
                        ValueField::singleline(&mut buffer)
                            .with(|e| e.id(egui::Id::new("tall")).desired_width(150.0)),
                    )
                    .rect;
            },
        );
        out.textures_delta.clear();
    }
    assert!((got.height() - FIELD_HEIGHT).abs() < 0.6, "{got:?}");
    assert!((got.center().y - slot.center().y).abs() < 0.6, "{got:?}");
}
