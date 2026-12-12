use super::*;
use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, RawInput, Shape};

const SIZE: Vec2 = Vec2::new(900.0, 600.0);

/// A small manager window: a list of three, a side of `lines` rows.
struct Window {
    ctx: egui::Context,
    time: f64,
    saved_zoom: f32,
    state: BodyState,
    footer: Footer<'static>,
    lines: usize,
    /// How much wider than its room each side row is.
    too_wide: f32,
    side_rows: Vec<Rect>,
}

impl Window {
    fn new() -> Self {
        let mut window = Self {
            ctx: egui::Context::default(),
            time: 0.0,
            saved_zoom: 1.0,
            state: BodyState::default(),
            footer: Footer::default(),
            lines: 3,
            too_wide: 0.0,
            side_rows: Vec::new(),
        };
        window.frame(Vec::new());
        window.frame(Vec::new());
        window
    }

    fn frame(&mut self, events: Vec<Event>) -> (ManagerOutput, Vec<Shape>) {
        self.frame_with(events, Modifiers::NONE)
    }

    fn frame_with(
        &mut self,
        mut events: Vec<Event>,
        keys: Modifiers,
    ) -> (ManagerOutput, Vec<Shape>) {
        events.insert(0, Event::ModifiersChanged(keys));
        self.time += 0.05;
        let ctx = self.ctx.clone();
        let mut output = ManagerOutput::default();
        self.side_rows.clear();
        let out = crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
                time: Some(self.time),
                events,
                ..Default::default()
            },
            |ui| {
                let window = ManagerWindow::new(Id::unique("test"), self.saved_zoom);
                output = window.footer(self.footer).show(ui, |ui, body| {
                    let column = ListColumn {
                        heading: "Dimension Styles",
                        search: None,
                        view: None,
                        button_rows: 1,
                    };
                    body.list(
                        ui,
                        column,
                        |ui| {
                            list_row(ui, "Default", "Current", true);
                            list_row(ui, "Interiors", "", false);
                        },
                        |ui| {
                            crate::row_button::row_button(ui, "New");
                        },
                    );
                    body.name(ui, "Default");
                    body.side(ui, |ui| {
                        let wide = ui.available_width() + self.too_wide;
                        for i in 0..self.lines {
                            let row = Vec2::new(wide, 30.0);
                            let (rect, _) = ui.allocate_exact_size(row, Sense::hover());
                            ui.painter().text(
                                rect.left_center(),
                                Align2::LEFT_CENTER,
                                format!("Setting {i}"),
                                FontId::proportional(12.0),
                                Color32::WHITE,
                            );
                            self.side_rows.push(rect);
                        }
                    });
                    self.state.clone()
                });
            },
        ));
        (output, out.shapes.into_iter().map(|s| s.shape).collect())
    }

    fn click(&mut self, at: Pos2) -> ManagerOutput {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]).0
    }

    /// Clicks the button whose caption is `label`.
    fn press(&mut self, label: &str) -> ManagerOutput {
        let (_, shapes) = self.frame(Vec::new());
        let at = text(&shapes, label).expect(label).center();
        self.click(at)
    }

    fn asking(&mut self) -> bool {
        let (_, shapes) = self.frame(Vec::new());
        text(&shapes, CLOSE_QUESTION).is_some()
    }

    fn unsaved() -> Self {
        let mut window = Self::new();
        window.state = BodyState {
            ready: true,
            unsaved: true,
            ..Default::default()
        };
        window.frame(Vec::new());
        window
    }
}

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn text(shapes: &[Shape], want: &str) -> Option<Rect> {
    shapes.iter().find_map(|s| match s {
        Shape::Text(t) if t.galley.text() == want => Some(t.galley.rect.translate(t.pos.to_vec2())),
        Shape::Vec(v) => text(v, want),
        _ => None,
    })
}

/// The outlines of the frames, by width.
fn outlines(shapes: &[Shape], width: f32) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.stroke.width == width && r.fill == Color32::TRANSPARENT => {
                Some(r.rect)
            }
            _ => None,
        })
        .collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

#[test]
fn the_columns_and_the_full_width_footer_sit_at_the_sheets_measures() {
    for zoom in [1.0, 1.25] {
        let window = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(1200.0, 800.0));
        let l = layout(window, zoom);
        assert_eq!(l.footer.x_range(), window.x_range(), "line to both edges");
        assert_eq!(l.footer.bottom(), window.bottom());
        assert!(near(l.footer.height(), 56.0 * zoom));
        assert!(near(l.list.left(), window.left() + 24.0 * zoom));
        assert!(near(l.list.top(), window.top() + 42.0 * zoom));
        assert!(near(l.list.width(), 248.0 * zoom));
        assert!(near(l.side.left() - l.list.right(), 14.0 * zoom));
        assert!(near(l.side.right(), window.right() - 24.0 * zoom));
        assert!(near(l.footer.top() - l.side.bottom(), 14.0 * zoom));
        assert_eq!(l.side.bottom(), l.list.bottom());
    }
}

#[test]
fn a_small_windows_list_takes_30_percent_and_never_under_180() {
    let width = |w| layout(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 500.0)), 1.0);
    assert!(near(width(700.0).list.width(), 210.0));
    assert_eq!(width(400.0).list.width(), 180.0);
    assert!(width(200.0).side.width() >= 0.0);
}

#[test]
fn the_drawn_frames_and_footer_buttons_match_the_layout() {
    let mut w = Window::new();
    let (_, shapes) = w.frame(Vec::new());
    let l = layout(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0);
    let frames = outlines(&shapes, 1.0);
    assert!(frames.contains(&l.side), "{frames:?}");
    // The list's frame stops 8 above its 22 point buttons.
    let list = Rect::from_min_max(l.list.min, l.list.max - Vec2::new(0.0, 30.0));
    assert!(frames.contains(&list), "{frames:?}");
    let buttons = outlines(&shapes, 2.0);
    assert_eq!(buttons.len(), 2, "Apply and Close");
    for b in &buttons {
        assert_eq!(b.size(), FOOTER_BUTTON);
        assert!(near(b.bottom(), SIZE.y - 12.0));
    }
    assert!(near(buttons[0].right(), SIZE.x - 24.0));
    assert!(near(buttons[0].left() - buttons[1].right(), 8.0));
    for (label, button) in [("Apply", buttons[0]), ("Close", buttons[1])] {
        let caption = text(&shapes, label).expect(label);
        assert!(near(caption.center().x, button.center().x), "{label}");
    }
}

/// Nothing sits beside or behind the bar, and it is there only when needed.
#[test]
fn the_sides_contents_keep_clear_of_the_scroll_bar_and_do_not_move() {
    let mut w = Window::new();
    w.frame(Vec::new());
    let short = w.side_rows[0];
    w.lines = 60;
    w.frame(Vec::new());
    w.frame(Vec::new());
    let long = w.side_rows[0];
    assert_eq!(short.x_range(), long.x_range());
    let l = layout(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0);
    assert!(near(l.side.right() - long.right(), 6.5 + 7.5 + 8.0));
    assert!(near(long.left() - l.side.left(), 14.0));
}

/// The bar stays inside the frame even when the contents do not fit (found in
/// the small-window picture, 2026-12-12).
#[test]
fn contents_that_are_too_wide_never_push_the_bar_out_of_the_frame() {
    let mut w = Window::new();
    w.lines = 60;
    w.too_wide = 200.0;
    // The bar grows in over a few frames.
    for _ in 0..20 {
        w.frame(Vec::new());
    }
    let (_, shapes) = w.frame(Vec::new());
    let side = layout(Rect::from_min_size(Pos2::ZERO, SIZE), 1.0).side;
    let bars: Vec<Rect> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if near(r.rect.width(), SCROLL_BAR) => Some(r.rect),
            _ => None,
        })
        .collect();
    assert_eq!(bars.len(), 2, "the side's track and grip");
    for bar in bars {
        assert!(near(side.right() - bar.right(), SCROLL_TO_FRAME), "{bar:?}");
    }
}

#[test]
fn a_clean_window_closes_at_once_and_apply_waits_until_ready() {
    let mut w = Window::new();
    assert!(!w.press("Apply").primary, "nothing to apply");
    let out = w.press("Close");
    assert!(out.close && !out.discard);
    let mut w = Window::unsaved();
    assert!(w.press("Apply").primary);
}

#[test]
fn closing_with_unsaved_edits_asks_and_each_answer_works() {
    let mut w = Window::unsaved();
    assert!(!w.press("Close").close);
    assert!(w.asking());
    assert!(!w.press("Apply").primary, "the window behind is blocked");
    assert!(!w.press(CLOSE_KEEP).close);
    assert!(!w.asking());
    w.press("Close");
    let out = w.press(CLOSE_DISCARD);
    assert!(out.close && out.discard);
}

#[test]
fn enter_and_esc_both_keep_the_edits() {
    for answer in [Key::Enter, Key::Escape] {
        let mut w = Window::unsaved();
        w.press("Close");
        assert!(w.asking());
        let (out, _) = w.frame(vec![key(answer, Modifiers::NONE)]);
        assert!(!out.close, "{answer:?}");
        assert!(!w.asking(), "{answer:?}");
    }
}

#[test]
fn the_windows_own_x_asks_only_when_something_is_unsaved() {
    let mut w = Window::new();
    assert!(request_close(&w.ctx));
    assert!(!w.asking());
    let mut w = Window::unsaved();
    assert!(!request_close(&w.ctx));
    assert!(w.asking());
}

/// A Cancel drops the draft on purpose, so it does not ask; the X still does.
#[test]
fn a_cancel_does_not_ask() {
    let mut w = Window::unsaved();
    w.footer = Footer {
        close: "Cancel",
        ask_on_close: false,
        ..Default::default()
    };
    let out = w.press("Cancel");
    assert!(out.close && out.discard);
}

#[test]
fn ctrl_plus_minus_zero_and_wheel_zoom_the_window_under_the_pointer() {
    let mut w = Window::new();
    let ctrl = Modifiers::COMMAND | Modifiers::CTRL;
    let plus = vec![key(Key::Plus, ctrl)];
    let (out, _) = w.frame_with(plus.clone(), ctrl);
    assert_eq!(out.zoom, None, "the pointer is elsewhere");
    w.frame(vec![Event::PointerMoved(Pos2::new(400.0, 300.0))]);
    let (out, _) = w.frame_with(plus, ctrl);
    assert_eq!(out.zoom, Some(1.1));
    assert!(
        window_zoom::claimed(&w.ctx),
        "the drawing must not zoom too"
    );
    // The save has not come back yet, and it does not snap back.
    assert_eq!(w.frame(Vec::new()).0.zoom, Some(1.1));
    w.saved_zoom = 1.1;
    let (out, shapes) = w.frame(Vec::new());
    assert_eq!(out.zoom, None);
    assert!(text(&shapes, &zoom_text(1.1)).is_some());
    let buttons = outlines(&shapes, 2.0 * 1.1);
    assert!(near(buttons[0].width(), 132.0), "{buttons:?}");
    let (out, _) = w.frame_with(vec![key(Key::Num0, ctrl)], ctrl);
    assert_eq!(out.zoom, Some(1.0));
    let wheel = Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: Vec2::new(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: ctrl,
    };
    w.saved_zoom = 1.0;
    w.frame(Vec::new());
    let mut largest = 1.0f32;
    for _ in 0..10 {
        let (out, _) = w.frame_with(vec![wheel.clone()], ctrl);
        largest = largest.max(out.zoom.unwrap_or(1.0));
    }
    assert!(largest > 1.0, "the wheel zooms");
}

#[test]
fn a_list_row_is_picked_from_the_keyboard() {
    let mut w = Window::new();
    // The first row takes the first Tab; Down moves to the next.
    w.frame(vec![key(Key::Tab, Modifiers::NONE)]);
    let first = w.ctx.memory(|m| m.focused());
    w.frame(vec![key(Key::ArrowDown, Modifiers::NONE)]);
    w.frame(Vec::new());
    let second = w.ctx.memory(|m| m.focused());
    assert!(first.is_some() && second.is_some() && first != second);
}
