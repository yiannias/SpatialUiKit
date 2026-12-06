//! The changed-from-default mark (SDB, Chris 2026-12-06, option A with reset
//! variant 2): a small highlight-coloured dot before a changed row's label;
//! pointing at the row, or giving the mark focus, turns it into the reset
//! arrow; a click resets. No full-width frame, no arrow at the row's end.
use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2};

struct Host;

impl SettingsHost for Host {
    fn browse_path(&self, _ui: &mut egui::Ui, _current: &str) -> Option<String> {
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Set(bool),
    Reset,
}

/// "Hover hints" is changed (off, the default is on); "Ribbon labels" is not.
fn tree() -> Vec<SettingsNode<Act, bool>> {
    vec![
        SettingsNode::section(
            "interface",
            "Interface",
            vec![
                Field::toggle("ribbon_labels", "Ribbon labels", |_| true, Act::Set),
                Field::toggle("hover_hints", "Hover hints", |on: &bool| *on, Act::Set)
                    .with_changed_row_default(|on: &bool| !*on, |_| Act::Reset, |_| "On".into()),
            ],
        ),
        SettingsNode::section(
            "drawing",
            "Drawing",
            vec![Field::toggle("snap", "Snap", |_| true, Act::Set)
                .with_changed_row(|_| false, |_| Act::Reset)],
        ),
    ]
}

struct Fx {
    ctx: egui::Context,
    frame: u32,
    shapes: Vec<Shape>,
    actions: Vec<Act>,
    color: egui::Color32,
}

impl Fx {
    fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let mut fx = Self {
            ctx,
            frame: 0,
            shapes: Vec::new(),
            actions: Vec::new(),
            color: egui::Color32::PLACEHOLDER,
        };
        fx.run(Vec::new());
        fx.run(Vec::new());
        fx
    }

    fn run(&mut self, events: Vec<Event>) {
        self.frame += 1;
        let mut actions = Vec::new();
        let mut color = egui::Color32::PLACEHOLDER;
        let mut out = self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 * 0.05),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0))),
                ..Default::default()
            },
            |ui| {
                color = changed_mark_color(ui);
                render_content(ui, &false, &Host, &tree(), None, &mut actions)
            },
        );
        out.textures_delta.clear();
        self.shapes = out.shapes.into_iter().map(|c| c.shape).collect();
        self.actions.extend(actions);
        self.color = color;
    }

    /// The mark colour, as the last frame drew it.
    fn color(&self) -> egui::Color32 {
        self.color
    }

    /// Where a label's text starts.
    fn label(&self, text: &str) -> Rect {
        self.shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text(t) if t.galley.text() == text => {
                    Some(Rect::from_min_size(t.pos, t.galley.size()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("label {text:?}"))
    }

    fn dots(&self) -> Vec<Pos2> {
        let color = self.color();
        let mut found = Vec::new();
        walk(&self.shapes, &mut |s| {
            if let Shape::Circle(c) = s {
                if c.fill == color {
                    found.push(c.center);
                }
            }
        });
        found
    }

    /// Points of lines drawn in the mark colour (the reset arrow).
    fn arrow_points(&self) -> Vec<Pos2> {
        let color = self.color();
        let mut found = Vec::new();
        walk(&self.shapes, &mut |s| match s {
            Shape::Path(p) if p.stroke.color == egui::epaint::ColorMode::Solid(color) => {
                found.extend(p.points.iter().copied())
            }
            Shape::LineSegment { points, stroke } if stroke.color == color => {
                found.extend(points.iter().copied())
            }
            _ => {}
        });
        found
    }

    fn hover(&mut self, at: Pos2) {
        self.run(vec![Event::PointerMoved(at)]);
        self.run(Vec::new());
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

fn walk(shapes: &[Shape], f: &mut impl FnMut(&Shape)) {
    for s in shapes {
        if let Shape::Vec(v) = s {
            walk(v, f);
        } else {
            f(s);
        }
    }
}

#[test]
fn a_changed_row_has_one_dot_just_before_its_label_and_no_frame() {
    let fx = Fx::new();
    let label = fx.label("Hover hints");
    let dots = fx.dots();
    assert_eq!(dots.len(), 1, "one dot, on the changed row only: {dots:?}");
    let dot = dots[0];
    assert!(dot.x < label.left(), "before the label: {dot:?} {label:?}");
    assert!(
        label.left() - dot.x < 20.0,
        "just before it: {dot:?} {label:?}"
    );
    assert!(
        (dot.y - label.center().y).abs() < 2.0,
        "on the label's line: {dot:?} {label:?}"
    );
    assert!(fx.arrow_points().is_empty(), "no arrow at rest");
    let frame = fx.ctx.global_style().visuals.selection.stroke.color;
    let mut frames = 0;
    walk(&fx.shapes, &mut |s| {
        if let Shape::Rect(r) = s {
            if r.stroke.color == frame && r.stroke.width > 0.0 && r.rect.width() > 300.0 {
                frames += 1;
            }
        }
    });
    assert_eq!(frames, 0, "no full-width changed-row frame");
}

#[test]
fn pointing_at_the_row_turns_the_dot_into_the_reset_arrow_and_a_click_resets() {
    let mut fx = Fx::new();
    let label = fx.label("Hover hints");
    let dot = fx.dots()[0];
    // Point at the row's label (not the mark itself).
    fx.hover(label.center());
    assert!(fx.dots().is_empty(), "the dot gives way to the arrow");
    let arrow = fx.arrow_points();
    assert!(!arrow.is_empty(), "the reset arrow shows");
    assert!(
        arrow.iter().all(|p| p.distance(dot) < 10.0),
        "the arrow sits where the dot was: {arrow:?} around {dot:?}"
    );
    assert!(fx.actions.is_empty());
    fx.click(dot);
    assert_eq!(fx.actions, vec![Act::Reset]);
}

#[test]
fn pointing_at_another_row_keeps_the_dot() {
    let mut fx = Fx::new();
    let other = fx.label("Ribbon labels");
    fx.hover(other.center());
    assert_eq!(fx.dots().len(), 1);
    assert!(fx.arrow_points().is_empty());
}

#[test]
fn the_mark_takes_keyboard_focus_shows_the_arrow_and_resets_on_enter() {
    let mut fx = Fx::new();
    fx.ctx
        .memory_mut(|m| m.request_focus(changed_mark_id("hover_hints")));
    fx.run(Vec::new());
    fx.run(Vec::new());
    assert!(fx.dots().is_empty(), "focused: the arrow");
    assert!(!fx.arrow_points().is_empty());
    fx.key(Key::Enter);
    assert_eq!(fx.actions, vec![Act::Reset]);
}

#[test]
fn the_hint_names_the_default_and_says_a_click_resets() {
    assert_eq!(
        changed_mark_hint(Some("100%")),
        "Changed from default (100%). Click to reset."
    );
    assert_eq!(
        changed_mark_hint(None),
        "Changed from default. Click to reset."
    );
}

#[test]
fn a_page_with_a_change_is_known_and_marked_in_the_kit_page_list() {
    let tree = tree();
    assert!(section_has_changes(&tree[0], &false));
    assert!(!section_has_changes(&tree[0], &true));
    assert!(!section_has_changes(&tree[1], &false));

    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.0);
    let mut color = egui::Color32::PLACEHOLDER;
    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 400.0))),
            ..Default::default()
        },
        |ui| {
            color = changed_mark_color(ui);
            render_nav_with_changes(ui, &tree, "", &false);
        },
    );
    out.textures_delta.clear();
    let shapes: Vec<Shape> = out.shapes.into_iter().map(|c| c.shape).collect();
    let mut dots = Vec::new();
    let mut rows = Vec::new();
    walk(&shapes, &mut |s| match s {
        Shape::Circle(c) if c.fill == color => dots.push(c.center),
        Shape::Text(t) => rows.push((t.galley.text().to_owned(), t.pos.y, t.galley.size().y)),
        _ => {}
    });
    assert_eq!(dots.len(), 1, "one page has a change: {dots:?}");
    let (_, y, h) = rows
        .iter()
        .find(|(t, ..)| t == "Interface")
        .expect("the Interface row");
    assert!(
        dots[0].y > *y && dots[0].y < y + h,
        "the dot is on the Interface row: {dots:?} {rows:?}"
    );
}
