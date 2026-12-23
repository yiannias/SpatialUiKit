//! The settings page drawn as a tree (`SettingsHost::page_as_tree`): pitch,
//! indents, elbows, the shared control column, no dividers, help under
//! controls, narrow pages, folding, marks, and scrolling. Geometry is checked
//! at 100% and 150% text, at the page widths in [`CASES`].
use super::*;
use crate::search::RowMark;
use egui::{Color32, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2};

/// Exact geometry uses 0.6 points; the heading checks, whose text is centred
/// by its own header, use this looser bound.
const HEADING_TOLERANCE: f32 = 1.5;

/// (text percent, page width). The wide page is 900 at 100%; the narrow pages
/// are 420 at 100% and 630 at 150%, plus 420 at 150% as a worst case.
const CASES: [(u16, f32); 5] = [
    (100, 900.0),
    (150, 1350.0),
    (100, 420.0),
    (150, 630.0),
    (150, 420.0),
];

const LONG: &str =
    "This label is long enough that it has to wrap onto a second line in a narrow page";

#[derive(Clone, Copy, Default)]
struct Host {
    switches: bool,
    mark: Option<&'static str>,
}

impl SettingsHost for Host {
    fn browse_path(&self, _ui: &mut egui::Ui, _current: &str) -> Option<String> {
        None
    }

    fn page_as_tree(&self) -> bool {
        true
    }

    fn toggles_as_switches(&self) -> bool {
        self.switches
    }

    fn row_mark(&self, _ctx: &egui::Context, key: &'static str) -> Option<RowMark> {
        (self.mark == Some(key)).then(|| RowMark {
            query: "row".into(),
            current: false,
            scroll_to: false,
            hit: true,
            dim: false,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Set(bool),
    Reset,
    Other,
}

type Nodes = Vec<SettingsNode<Act, bool>>;

/// Root "General": "Display" (a toggle and a dropdown with help, a path with
/// help, a group of three fields with one long label, a custom row) and
/// "Motion". Root "Advanced": a toggle and a disabled one, both changed.
fn tree() -> Nodes {
    vec![
        SettingsNode::section(
            "general",
            "General",
            vec![
                SettingsNode::section(
                    "display",
                    "Display",
                    vec![
                        Field::toggle("sw", "Switch row", |on: &bool| *on, Act::Set)
                            .hover("Shows a help line."),
                        Field::dropdown(
                            "dd",
                            "Dropdown row",
                            |_| "Auto",
                            &["Auto", "Off"],
                            |_| Act::Other,
                        )
                        .hover("Pick one."),
                        Field::path(
                            "pa",
                            "Path row",
                            |_| "C:/x".to_string(),
                            |_| Act::Other,
                            |_| Act::Other,
                        )
                        .hover("A path."),
                        SettingsNode::group(
                            "Spacing",
                            vec![
                                Field::toggle("g1", "Group one", |_| true, Act::Set),
                                Field::toggle("g2", "Group two", |_| true, Act::Set),
                                Field::toggle("g3", LONG, |_| true, Act::Set),
                            ],
                        ),
                        SettingsNode::custom("Custom row", |ui, _, _| {
                            ui.label("Custom body");
                        }),
                    ],
                ),
                SettingsNode::section(
                    "motion",
                    "Motion",
                    vec![Field::toggle("mo", "Motion setting", |_| true, Act::Set)],
                ),
            ],
        ),
        SettingsNode::section(
            "advanced",
            "Advanced",
            vec![
                Field::toggle("ad", "Advanced setting", |on: &bool| *on, Act::Set)
                    .with_changed_row(|on: &bool| !*on, |_| Act::Reset),
                Field::toggle("dc", "Disabled changed", |_| false, Act::Set)
                    .with_changed_row(|on: &bool| !*on, |_| Act::Reset)
                    .disabled("Turn it on first."),
            ],
        ),
    ]
}

/// Two sections with one child each, a section of one field and one custom
/// row, and a pair: only the pair draws elbows and a trunk.
fn tree_small() -> Nodes {
    vec![
        SettingsNode::section(
            "solo",
            "Solo",
            vec![SettingsNode::section(
                "one",
                "One",
                vec![Field::toggle("only", "Only", |_| true, Act::Set)],
            )],
        ),
        SettingsNode::section(
            "mixed",
            "Mixed",
            vec![
                Field::toggle("first", "First", |_| true, Act::Set),
                SettingsNode::custom("Note", |ui, _, _| {
                    ui.label("Note body");
                }),
            ],
        ),
        SettingsNode::section(
            "pair",
            "Pair",
            vec![
                Field::toggle("left", "Left", |_| true, Act::Set),
                Field::toggle("right", "Right", |_| true, Act::Set),
            ],
        ),
    ]
}

/// One custom control of the app's own: an on/off switch.
fn tree_switch() -> Nodes {
    vec![SettingsNode::section(
        "s",
        "Switches",
        vec![Field::custom("sf", "Switch field", |ui, _, _| {
            let mut on = true;
            crate::off_on_switch::switch(ui, &mut on, "Switch field");
        })],
    )]
}

/// A custom row 80 tall first, then two toggles (so the first toggle branches).
fn tree_tall_custom() -> Nodes {
    vec![SettingsNode::section(
        "t",
        "Tall",
        vec![
            SettingsNode::custom("Tall custom", |ui, _, _| {
                ui.allocate_space(Vec2::new(40.0, 80.0));
            }),
            Field::toggle("after", "After tall", |_| true, Act::Set),
            Field::toggle("last", "Last tall", |_| true, Act::Set),
        ],
    )]
}

/// A control 60 tall, then a toggle.
fn tree_tall_field() -> Nodes {
    vec![SettingsNode::section(
        "t",
        "Tall",
        vec![
            Field::custom("tf", "Tall field", |ui, _, _| {
                ui.allocate_space(Vec2::new(50.0, 60.0));
            }),
            Field::toggle("after", "After tall", |_| true, Act::Set),
        ],
    )]
}

struct Fx {
    ctx: egui::Context,
    frame: u32,
    width: f32,
    host: Host,
    tree: fn() -> Nodes,
    scroll: Option<&'static str>,
    scroll_area: bool,
    shapes: Vec<Shape>,
    actions: Vec<Act>,
    rect: Rect,
    /// The vertical scroll area's content height (when `scroll_area`).
    content: f32,
    muted: Color32,
    ink: Color32,
    accent: Color32,
    /// The label font's control height, and its lowercase middle below the top.
    control_h: f32,
    lm: f32,
    /// The help font's lowercase middle below the top.
    help_lm: f32,
    percent: u16,
}

impl Fx {
    fn with(width: f32, percent: u16, dark: bool, host: Host, tree: fn() -> Nodes) -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
        ctx.set_visuals(if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        });
        let mut fx = Self {
            ctx,
            frame: 0,
            width,
            host,
            tree,
            scroll: None,
            scroll_area: false,
            shapes: Vec::new(),
            actions: Vec::new(),
            rect: Rect::NOTHING,
            content: 0.0,
            muted: Color32::PLACEHOLDER,
            ink: Color32::PLACEHOLDER,
            accent: Color32::PLACEHOLDER,
            control_h: 0.0,
            lm: 0.0,
            help_lm: 0.0,
            percent,
        };
        fx.run(Vec::new());
        fx.run(Vec::new());
        fx
    }

    fn new(width: f32, percent: u16) -> Self {
        Self::with(width, percent, true, Host::default(), tree)
    }

    fn run(&mut self, events: Vec<Event>) {
        self.frame += 1;
        let mut actions = Vec::new();
        let (host, tree, scroll, scroll_area, width) = (
            self.host,
            self.tree,
            self.scroll,
            self.scroll_area,
            self.width,
        );
        let mut rect = Rect::NOTHING;
        let mut muted = Color32::PLACEHOLDER;
        let mut ink = Color32::PLACEHOLDER;
        let mut accent = Color32::PLACEHOLDER;
        let mut content = 0.0;
        let mut control_h = 0.0;
        let mut lm = 0.0;
        let mut help_lm = 0.0;
        let mut out = self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 * 0.05),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 2000.0))),
                ..Default::default()
            },
            |ui| {
                rect = ui.available_rect_before_wrap();
                muted = crate::manager_window::muted_ink(ui);
                ink = ui.visuals().text_color();
                accent = ui.visuals().selection.bg_fill;
                let font = crate::spacing::row_text_font(ui);
                control_h = crate::spacing::row_control_height(ui, &font);
                lm = crate::text_centre::lowercase_middle(ui, &font);
                let help_s = crate::theme::current_text_scale(ui);
                help_lm = crate::text_centre::lowercase_middle(
                    ui,
                    &egui::FontId::proportional(crate::setting_rows::NOTE_SIZE * help_s),
                );
                let nodes = tree();
                if scroll_area {
                    let area = egui::ScrollArea::vertical().show(ui, |ui| {
                        render_content(ui, &false, &host, &nodes, scroll, &mut actions);
                    });
                    content = area.content_size.y;
                } else {
                    render_content(ui, &false, &host, &nodes, scroll, &mut actions);
                }
            },
        );
        out.textures_delta.clear();
        self.shapes = out.shapes.drain(..).map(|c| c.shape).collect();
        self.actions.extend(actions);
        self.rect = rect;
        self.content = content;
        self.muted = muted;
        self.ink = ink;
        self.accent = accent;
        self.control_h = control_h;
        self.lm = lm;
        self.help_lm = help_lm;
    }

    fn find_text(&self, text: &str) -> Option<&egui::epaint::TextShape> {
        find_text_shape(&self.shapes, text)
    }

    /// Where a text's galley sits: its rectangle.
    fn text(&self, text: &str) -> Rect {
        let t = self
            .find_text(text)
            .unwrap_or_else(|| panic!("text {text:?} not drawn"));
        Rect::from_min_size(t.pos, t.galley.size())
    }

    fn has_text(&self, text: &str) -> bool {
        self.find_text(text).is_some()
    }

    /// The first line's middle (the lowercase middle) of a label, as the row
    /// places it on the row's middle.
    fn middle(&self, text: &str) -> f32 {
        self.text(text).top() + self.lm
    }

    /// The text's colour as drawn.
    fn ink_of(&self, text: &str) -> Color32 {
        let t = self.find_text(text).expect("text drawn");
        t.override_text_color
            .or_else(|| t.galley.job.sections.first().map(|s| s.format.color))
            .expect("a colour")
    }

    fn font_size(&self, text: &str) -> f32 {
        let t = self.find_text(text).expect("text drawn");
        t.galley
            .job
            .sections
            .first()
            .map(|s| s.format.font_id.size)
            .expect("a font")
    }

    /// The end point of each elbow (a 6-point path).
    fn elbows(&self) -> Vec<Pos2> {
        let mut found = Vec::new();
        walk(&self.shapes, &mut |s| {
            if let Shape::Path(p) = s {
                if p.points.len() == 6 {
                    found.push(p.points[5]);
                }
            }
        });
        found
    }

    /// Vertical trunk lines: `[top, bottom]`.
    fn trunks(&self) -> Vec<[Pos2; 2]> {
        let mut found = Vec::new();
        walk(&self.shapes, &mut |s| {
            if let Shape::LineSegment { points, .. } = s {
                if points[0].x == points[1].x {
                    found.push(*points);
                }
            }
        });
        found
    }

    /// The middle of the heading whose children hang from the trunk at `x`:
    /// the trunk starts 8 below it.
    fn heading_middle_over_trunk(&self, x: f32) -> f32 {
        let trunk = self
            .trunks()
            .into_iter()
            .find(|t| approx(t[0].x, x))
            .unwrap_or_else(|| panic!("no trunk at {x}"));
        trunk[0].y - 8.0 * self.text_scale()
    }

    fn text_scale(&self) -> f32 {
        self.percent as f32 / 100.0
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

/// The first text shape with this content.
fn find_text_shape<'a>(shapes: &'a [Shape], text: &str) -> Option<&'a egui::epaint::TextShape> {
    for s in shapes {
        match s {
            Shape::Vec(v) => {
                if let Some(t) = find_text_shape(v, text) {
                    return Some(t);
                }
            }
            Shape::Text(t) if t.galley.text() == text => return Some(t),
            _ => {}
        }
    }
    None
}

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.6
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= HEADING_TOLERANCE
}

/// The control column's expected x for a page whose deepest label sits
/// `deepest` (at 100%) from the left: 260 in when wide, never closer than the
/// deepest label plus 80, and as far left as the right margins allow.
fn control_at(fx: &Fx, deepest: f32) -> f32 {
    let s = fx.text_scale();
    let (left, right) = (fx.rect.left(), fx.rect.right());
    let floor = left + (deepest + 80.0) * s;
    (left + 260.0 * s)
        .max(floor)
        .min(right - 280.0 * s)
        .max(floor)
        .min(right - 100.0 * s)
        .max(left)
}

/// The control column of [`tree`], whose deepest label is "Group one" at 60.
fn control_x(fx: &Fx) -> f32 {
    control_at(fx, 60.0)
}

#[test]
fn pitch_and_heading_spacing_scale_with_text() {
    for (pct, width) in CASES {
        let fx = Fx::new(width, pct);
        let s = fx.text_scale();
        let l = fx.rect.left();
        let case = format!("{pct}% at {width}");
        // A row is 30 s; help adds 15 s.
        let line = 30.0 * s;

        let pitch = fx.text("Group two").top() - fx.text("Group one").top();
        assert!(
            approx(pitch, line),
            "{case}: pitch without help {pitch} not {line}"
        );
        let pitch = fx.text("Dropdown row").top() - fx.text("Switch row").top();
        assert!(
            approx(pitch, line + 15.0 * s),
            "{case}: pitch with help {pitch}"
        );

        // Heading to first row, by the elbow: 15 s to the heading's middle
        // plus 15 s to the heading's bottom edge, plus half a line.
        let first_elbow = fx
            .elbows()
            .into_iter()
            .filter(|e| approx(e.x, l + 40.0 * s))
            .map(|e| e.y)
            .fold(f32::MAX, f32::min);
        let heading = fx.heading_middle_over_trunk(l + 24.0 * s);
        assert!(
            approx(first_elbow - heading, 15.0 * s + line / 2.0),
            "{case}: heading to first row {}",
            first_elbow - heading
        );

        // Motion is nested (4 before it, after the custom row's 4 below it);
        // Advanced is a root (8 before it).
        let custom_bottom = fx.text("Custom body").bottom();
        let motion = fx
            .elbows()
            .into_iter()
            .filter(|e| approx(e.x, l + 20.0 * s))
            .map(|e| e.y)
            .fold(f32::MIN, f32::max);
        assert!(
            approx(motion, custom_bottom + 23.0 * s),
            "{case}: Motion heading at {motion}, not 4 + 4 + 15 below the custom row"
        );
        let motion_setting = fx.middle("Motion setting");
        let advanced_child = fx
            .elbows()
            .into_iter()
            .filter(|e| approx(e.x, l + 24.0 * s))
            .map(|e| e.y)
            .fold(f32::MAX, f32::min);
        let advanced = advanced_child - 15.0 * s - line / 2.0;
        assert!(
            approx(advanced, motion_setting + line / 2.0 + 23.0 * s),
            "{case}: 8 before a root heading"
        );
    }
}

#[test]
fn elbows_end_where_stated_and_no_others_are_drawn() {
    for (pct, width) in CASES {
        let fx = Fx::new(width, pct);
        let s = fx.text_scale();
        let l = fx.rect.left();
        let case = format!("{pct}% at {width}");
        let elbows = fx.elbows();
        // Display 4 (the custom row takes none), General 2, Spacing 3, Advanced 2.
        assert_eq!(elbows.len(), 11, "{case}: elbow count");
        let stated = [
            (l + 40.0 * s, fx.middle("Switch row")),
            (l + 40.0 * s, fx.middle("Dropdown row")),
            (l + 40.0 * s, fx.middle("Path row")),
            (l + 36.0 * s, fx.heading_middle_over_trunk(l + 40.0 * s)),
            (l + 20.0 * s, fx.heading_middle_over_trunk(l + 24.0 * s)),
            (l + 56.0 * s, fx.middle("Group one")),
            (l + 56.0 * s, fx.middle("Group two")),
            (l + 24.0 * s, fx.middle("Advanced setting")),
            (l + 24.0 * s, fx.middle("Disabled changed")),
        ];
        for (x, y) in stated {
            assert!(
                elbows.iter().any(|e| approx(e.x, x) && approx(e.y, y)),
                "{case}: no elbow ending at ({x}, {y})"
            );
        }
        // The long label's elbow ends at the same x as its siblings.
        assert!(elbows.iter().any(|e| approx(e.x, l + 56.0 * s)));
    }
}

#[test]
fn a_single_child_or_a_field_with_a_custom_row_draws_no_branch() {
    for (pct, width) in CASES {
        let fx = Fx::with(width, pct, true, Host::default(), tree_small);
        let s = fx.text_scale();
        let case = format!("{pct}% at {width}");
        assert_eq!(fx.elbows().len(), 2, "{case}: only Pair has elbows");
        let trunks = fx.trunks();
        assert_eq!(trunks.len(), 1, "{case}: only Pair has a trunk");
        assert!(approx(trunks[0][0].x, fx.rect.left() + 8.0 * s));
    }
}

#[test]
fn no_horizontal_divider_is_drawn() {
    for (pct, width) in CASES {
        let fx = Fx::new(width, pct);
        walk(&fx.shapes, &mut |s| {
            if let Shape::LineSegment { points, .. } = s {
                assert!(
                    (points[0].y - points[1].y).abs() > 0.5,
                    "a horizontal divider was drawn: {points:?}"
                );
            }
        });
    }
}

#[test]
fn heading_and_label_x_step_in_by_depth() {
    for (pct, width) in CASES {
        let fx = Fx::new(width, pct);
        let s = fx.text_scale();
        let l = fx.rect.left();
        let case = format!("{pct}% at {width}");
        // Trunks start under each heading's arrow: depth 0, 1, 2.
        for x in [8.0, 24.0, 40.0] {
            assert!(
                fx.trunks().iter().any(|t| approx(t[0].x, l + x * s)),
                "{case}: no trunk at {x}"
            );
        }
        assert!(
            approx(fx.text("Motion setting").left(), l + 44.0 * s),
            "{case}"
        );
        assert!(approx(fx.text("Switch row").left(), l + 44.0 * s), "{case}");
        assert!(approx(fx.text("Group one").left(), l + 60.0 * s), "{case}");
        assert!(
            approx(fx.text("Custom body").left(), l + 44.0 * s),
            "{case}"
        );
    }
}

/// The painted boxes and dots whose centre is inside a row's control band
/// and whose left is at or right of the column: their lefts.
fn painted_lefts(fx: &Fx, middle: f32, half: f32, col: f32) -> Vec<f32> {
    let mut lefts = Vec::new();
    let inside = |y: f32| (y - middle).abs() <= half;
    walk(&fx.shapes, &mut |s| match s {
        Shape::Rect(r) if inside(r.rect.center().y) && r.rect.left() >= col - 1.5 => {
            lefts.push(r.rect.left());
        }
        Shape::Circle(c) if inside(c.center.y) && c.center.x - c.radius >= col - 1.5 => {
            lefts.push(c.center.x - c.radius);
        }
        _ => {}
    });
    lefts
}

#[test]
fn every_painted_control_starts_on_the_one_column() {
    for (pct, width) in CASES {
        let fx = Fx::new(width, pct);
        let col = control_x(&fx);
        let case = format!("{pct}% at {width}");
        // Two root sections, depth 1 and depth 2 (the group).
        for label in [
            "Switch row",
            "Dropdown row",
            "Path row",
            "Group one",
            "Advanced setting",
            "Disabled changed",
            "Motion setting",
        ] {
            let lefts = painted_lefts(&fx, fx.middle(label), fx.control_h / 2.0, col);
            assert!(!lefts.is_empty(), "{case}: nothing painted for {label}");
            let left = lefts.iter().copied().fold(f32::MAX, f32::min);
            assert!(
                approx(left, col),
                "{case}: {label} control at {left} not {col}"
            );
        }
        // The text boxes: the dropdown and the path field keep their frames at the column.
        for label in ["Dropdown row", "Path row"] {
            let lefts = painted_lefts(&fx, fx.middle(label), fx.control_h / 2.0, col);
            assert!(
                lefts.iter().any(|x| approx(*x, col)),
                "{case}: {label} frame not on the column"
            );
        }
    }
}

#[test]
fn a_switch_track_is_centred_on_the_row_middle_and_its_control_box() {
    for (pct, width) in CASES {
        let host = Host {
            switches: true,
            mark: None,
        };
        let fx = Fx::with(width, pct, true, host, tree_switch);
        // The deepest label is the switch's own, under a root heading: 28 in.
        let col = control_at(&fx, 28.0);
        let case = format!("{pct}% at {width}");
        let middle = fx.middle("Switch field");
        // The track: a 16-ish rectangle at the control column.
        let mut tracks = Vec::new();
        walk(&fx.shapes, &mut |s| {
            if let Shape::Rect(r) = s {
                let h = r.rect.height();
                if h > 12.0 * fx_scale(pct)
                    && h < 20.0 * fx_scale(pct)
                    && r.rect.left() >= col - 1.5
                    && (r.rect.center().y - middle).abs() <= fx.control_h / 2.0
                {
                    tracks.push(r.rect);
                }
            }
        });
        assert_eq!(tracks.len(), 1, "{case}: track rects {tracks:?}");
        let track = tracks[0];
        assert!(
            approx(track.left(), col),
            "{case}: track at {} not {col}",
            track.left()
        );
        assert!(
            approx(track.center().y, middle),
            "{case}: track centre {} not the row middle {middle}",
            track.center().y
        );
    }
}

fn fx_scale(percent: u16) -> f32 {
    percent as f32 / 100.0
}

#[test]
fn every_control_shares_one_column_at_the_spec_x() {
    for (pct, width) in CASES {
        let fx = Fx::new(width, pct);
        let control = control_x(&fx);
        let case = format!("{pct}% at {width}");
        for help in ["Shows a help line.", "Pick one.", "A path."] {
            assert!(
                approx(fx.text(help).left(), control),
                "{case}: {help} at {} not {control}",
                fx.text(help).left()
            );
        }
        // The dropdown's and the path's values sit inside the same column.
        assert!(
            fx.text("Auto").left() >= control,
            "{case}: dropdown outside column"
        );
        assert!(
            fx.text("C:/x").left() >= control,
            "{case}: path outside column"
        );
    }
}

#[test]
fn a_switch_control_is_centred_on_the_row_middle() {
    for (pct, width) in CASES {
        let host = Host {
            switches: true,
            mark: None,
        };
        let fx = Fx::with(width, pct, true, host, tree_switch);
        let case = format!("{pct}% at {width}");
        let middle = fx.middle("Switch field");
        // The knob is painted on the switch's own middle.
        let mut knobs = Vec::new();
        walk(&fx.shapes, &mut |s| {
            if let Shape::Circle(c) = s {
                knobs.push(c.center.y);
            }
        });
        assert!(
            knobs.iter().any(|y| approx(*y, middle)),
            "{case}: switch knob at {knobs:?}, row middle {middle}"
        );
    }
}

#[test]
fn help_and_labels_use_the_right_size_and_inks_in_dark_and_light() {
    for dark in [true, false] {
        for (pct, width) in CASES {
            let fx = Fx::with(width, pct, dark, Host::default(), tree);
            let s = fx.text_scale();
            let case = format!("dark {dark}, {pct}% at {width}");
            assert!(
                approx(fx.font_size("Shows a help line."), 11.0 * s),
                "{case}: help size"
            );
            assert_eq!(
                fx.ink_of("Shows a help line."),
                fx.muted,
                "{case}: help ink"
            );
            assert_eq!(fx.ink_of("Switch row"), fx.muted, "{case}: label ink");
            assert_eq!(fx.ink_of("Display"), fx.ink, "{case}: nested heading ink");
            // Help's first line is 7.2 s under the control box's bottom.
            let box_bottom = fx.middle("Switch row") + fx.control_h / 2.0;
            let help_middle = fx.text("Shows a help line.").top() + fx.help_lm;
            assert!(
                approx(help_middle - box_bottom, 7.2 * s),
                "{case}: help middle {} under the control box, not {}",
                help_middle - box_bottom,
                7.2 * s
            );
        }
    }
}

#[test]
fn a_disabled_rows_hint_is_muted_and_its_dot_sends_nothing() {
    let mut fx = Fx::new(900.0, 100);
    assert_eq!(fx.ink_of("Turn it on first."), fx.muted);
    let control = fx.rect.left() + 260.0;
    let row = fx.middle("Disabled changed");
    fx.click(Pos2::new(control - 8.0, row));
    assert!(
        !fx.actions.contains(&Act::Reset),
        "a disabled row's changed dot reset it"
    );
}

#[test]
fn a_changed_mark_resets_an_enabled_row() {
    let mut fx = Fx::new(900.0, 100);
    let row = fx.middle("Advanced setting");
    let control = fx.rect.left() + 260.0;
    fx.click(Pos2::new(control - 8.0, row));
    assert!(
        fx.actions.contains(&Act::Reset),
        "changed mark did not reset"
    );
}

#[test]
fn a_long_label_wraps_clear_of_the_control() {
    for (pct, width) in CASES {
        let fx = Fx::new(width, pct);
        let s = fx.text_scale();
        let case = format!("{pct}% at {width}");
        let control = control_x(&fx);
        let label = fx.text(LONG);
        assert!(
            label.right() <= control - 16.0 * s + 0.6,
            "{case}: label reaches {} past the column {control}",
            label.right()
        );
        assert!(
            label.height() > 1.5 * fx.text("Group one").height(),
            "{case}: label did not wrap"
        );
        assert!(
            fx.text("Custom body").top() > label.bottom(),
            "{case}: next row starts above the wrapped label"
        );
    }
}

#[test]
fn no_text_passes_the_right_edge_in_a_narrow_page() {
    for (pct, width) in CASES {
        let fx = Fx::new(width, pct);
        let right = fx.rect.right();
        let mut worst = f32::MIN;
        walk(&fx.shapes, &mut |s| {
            if let Shape::Text(t) = s {
                worst = worst.max(t.pos.x + t.galley.size().x);
            }
        });
        assert!(
            worst <= right + 0.6,
            "{pct}% at {width}: text reaches {worst}, past {right}"
        );
    }
}

#[test]
fn a_tall_custom_row_pushes_the_next_row_down() {
    for (pct, width) in CASES {
        let fx = Fx::with(width, pct, true, Host::default(), tree_tall_custom);
        let s = fx.text_scale();
        let line = 30.0 * s;
        // From the heading's middle: 15 to its bottom, 4 clear, the 80 row,
        // 4 clear, then the toggle's half line.
        let heading = fx.heading_middle_over_trunk(fx.rect.left() + 8.0 * s);
        let after = fx
            .elbows()
            .into_iter()
            .map(|e| e.y)
            .fold(f32::MAX, f32::min);
        let expected = 23.0 * s + 80.0 + line / 2.0;
        assert!(
            approx(after - heading, expected),
            "{pct}% at {width}: gap {} not {expected}",
            after - heading
        );
    }
}

#[test]
fn a_tall_control_makes_its_row_taller() {
    for (pct, width) in CASES {
        let fx = Fx::with(width, pct, true, Host::default(), tree_tall_field);
        let s = fx.text_scale();
        let gap = fx.middle("After tall") - fx.middle("Tall field");
        assert!(gap > 45.0 * s, "{pct}% at {width}: pitch {gap} not taller");
    }
}

const HELP_ONE: &str = "Short help.";
const HELP_TWO: &str =
    "A help line that is long enough to wrap onto a second line on a narrow page.";
const HELP_THREE: &str = "A help line that is long enough to wrap onto a second line on a narrow page, and then keeps going so that it needs a third line to finish.";

/// A toggle with one-line help, then a toggle to measure the gap to.
fn tree_help_one() -> Nodes {
    help_tree(HELP_ONE, false)
}

fn tree_help_two() -> Nodes {
    help_tree(HELP_TWO, false)
}

fn tree_help_three() -> Nodes {
    help_tree(HELP_THREE, false)
}

/// A 60-tall control with one-line help, then a toggle.
fn tree_help_tall() -> Nodes {
    help_tree(HELP_ONE, true)
}

fn help_tree(help: &'static str, tall: bool) -> Nodes {
    let first = if tall {
        Field::custom("hf", "Help row", |ui, _, _| {
            ui.allocate_space(Vec2::new(50.0, 60.0));
        })
        .hover(help)
    } else {
        Field::toggle("hf", "Help row", |_| true, Act::Set).hover(help)
    };
    vec![SettingsNode::section(
        "t",
        "Help",
        vec![
            first,
            Field::toggle("after", "After row", |_| true, Act::Set),
        ],
    )]
}

#[test]
fn every_help_line_count_leaves_the_same_gap_to_the_next_row() {
    let cases: [(&str, fn() -> Nodes, &str); 4] = [
        ("one line", tree_help_one, HELP_ONE),
        ("two lines", tree_help_two, HELP_TWO),
        ("three lines", tree_help_three, HELP_THREE),
        ("tall control", tree_help_tall, HELP_ONE),
    ];
    for (pct, width) in CASES {
        let mut reference: Option<f32> = None;
        for (name, tree_fn, help) in cases {
            let fx = Fx::with(width, pct, true, Host::default(), tree_fn);
            let gap = fx.text("After row").top() - fx.text(help).bottom();
            let want = *reference.get_or_insert(gap);
            assert!(
                approx(gap, want),
                "{pct}% at {width}: {name} gap {gap} not {want}"
            );
        }
    }
}

#[test]
fn a_one_line_help_row_is_exactly_45_points() {
    for (pct, width) in CASES {
        let fx = Fx::with(width, pct, true, Host::default(), tree_help_one);
        let s = fx.text_scale();
        let pitch = fx.text("After row").top() - fx.text("Help row").top();
        assert!(approx(pitch, 45.0 * s), "{pct}% at {width}: pitch {pitch}");
    }
}

#[test]
fn clicking_a_section_heading_folds_and_unfolds_it() {
    let mut fx = Fx::new(900.0, 100);
    assert!(fx.has_text("Switch row"));
    let heading = fx.text("Display").center();
    fx.click(heading);
    assert!(!fx.has_text("Switch row"), "folded section still drawn");
    let heading = fx.text("Display").center();
    fx.click(heading);
    assert!(fx.has_text("Switch row"), "unfolded section not drawn");
}

#[test]
fn clicking_a_group_heading_folds_and_unfolds_it() {
    let mut fx = Fx::new(900.0, 100);
    assert!(fx.has_text("Group one"));
    let heading = fx.text("Spacing").center();
    fx.click(heading);
    assert!(!fx.has_text("Group one"), "folded group still drawn");
    let heading = fx.text("Spacing").center();
    fx.click(heading);
    assert!(fx.has_text("Group one"), "unfolded group not drawn");
}

#[test]
fn scroll_to_unfolds_the_section_and_its_groups() {
    let mut fx = Fx::new(900.0, 100);
    let spacing = fx.text("Spacing").center();
    fx.click(spacing);
    let display = fx.text("Display").center();
    fx.click(display);
    assert!(!fx.has_text("Switch row"), "section did not fold");
    fx.scroll = Some("display");
    fx.run(Vec::new());
    assert!(
        fx.has_text("Switch row"),
        "scroll_to left the section folded"
    );
    assert!(fx.has_text("Group one"), "scroll_to left the group folded");
}

#[test]
fn a_row_mark_paints_a_band_behind_the_row() {
    let host = Host {
        switches: false,
        mark: Some("sw"),
    };
    let fx = Fx::with(900.0, 100, true, host, tree);
    let label_x = fx.rect.left() + 44.0;
    let mut bands = Vec::new();
    walk(&fx.shapes, &mut |s| {
        if let Shape::Rect(r) = s {
            if r.fill == fx.accent {
                bands.push(r.rect);
            }
        }
    });
    assert!(
        bands.iter().any(|r| approx(r.left(), label_x - 6.0)),
        "no band at {} among {bands:?}",
        label_x - 6.0
    );
}

#[test]
fn a_scroll_area_measures_the_sum_of_the_rows() {
    let mut fx = Fx::new(900.0, 100);
    fx.scroll_area = true;
    fx.run(Vec::new());
    // The last row is the disabled one: its label's middle, 15 up to its top,
    // then 45 tall with its help line.
    let expected = fx.middle("Disabled changed") + 15.0 - fx.rect.top() + 15.0;
    assert!(
        near(fx.content, expected),
        "content {} not the rows' {expected}",
        fx.content
    );
}

/// Sets the help settle on a built fixture, then lays the page out twice more
/// so the new value is what gets measured.
fn with_help_settle(fx: &mut Fx, points: f32) {
    set_help_settle(&fx.ctx, points);
    fx.run(Vec::new());
    fx.run(Vec::new());
}

#[test]
fn help_settle_moves_the_help_middle_below_the_control() {
    for (pct, width) in CASES {
        let mut fx = Fx::with(width, pct, true, Host::default(), tree);
        with_help_settle(&mut fx, 12.0);
        let s = fx.text_scale();
        let box_bottom = fx.middle("Switch row") + fx.control_h / 2.0;
        let help_middle = fx.text("Shows a help line.").top() + fx.help_lm;
        assert!(
            approx(help_middle - box_bottom, 12.0 * s),
            "{pct}% at {width}: help middle {} under the control box, not {}",
            help_middle - box_bottom,
            12.0 * s
        );
    }
}

#[test]
fn raised_help_settle_keeps_the_gap_under_the_help() {
    for (pct, width) in CASES {
        let default = Fx::with(width, pct, true, Host::default(), tree_help_one);
        let gap_default = default.text("After row").top() - default.text(HELP_ONE).bottom();
        let mut raised = Fx::with(width, pct, true, Host::default(), tree_help_one);
        with_help_settle(&mut raised, 12.0);
        let gap_raised = raised.text("After row").top() - raised.text(HELP_ONE).bottom();
        assert!(
            approx(gap_raised, gap_default),
            "{pct}% at {width}: gap under help {gap_raised} not {gap_default}"
        );
    }
}

#[test]
fn raised_help_settle_grows_a_help_row_pitch_by_the_difference() {
    for (pct, width) in CASES {
        let s = fx_scale(pct);
        let mut fx = Fx::with(width, pct, true, Host::default(), tree_help_one);
        with_help_settle(&mut fx, 12.0);
        let pitch = fx.text("After row").top() - fx.text("Help row").top();
        assert!(
            approx(pitch, 45.0 * s + 4.8 * s),
            "{pct}% at {width}: pitch {pitch} not {}",
            49.8 * s
        );
    }
}

#[test]
fn help_settle_is_clamped_to_zero_through_forty() {
    let mut high = Fx::with(900.0, 100, true, Host::default(), tree);
    with_help_settle(&mut high, 99.0);
    let box_bottom = high.middle("Switch row") + high.control_h / 2.0;
    let help_middle = high.text("Shows a help line.").top() + high.help_lm;
    assert!(approx(help_middle - box_bottom, 40.0), "high clamp");
    let mut low = Fx::with(900.0, 100, true, Host::default(), tree);
    with_help_settle(&mut low, -5.0);
    let box_bottom = low.middle("Switch row") + low.control_h / 2.0;
    let help_middle = low.text("Shows a help line.").top() + low.help_lm;
    assert!(approx(help_middle - box_bottom, 0.0), "low clamp");
}
