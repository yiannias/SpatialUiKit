//! Commit-on-enter text rows (SDB TASK-846, part 4): typed text is a draft
//! until Enter, Tab, or a click away, and a plain text row still applies
//! every keystroke.
use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2};

struct Host;

impl SettingsHost for Host {
    fn browse_path(&self, _ui: &mut egui::Ui, _current: &str) -> Option<String> {
        None
    }
}

type Values = std::collections::HashMap<&'static str, String>;

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Set(&'static str, String),
}

fn row(commit: bool) -> SettingsNode<Act, Values> {
    let node = Field::text(
        "settings.name",
        "Name",
        |values: &Values| values.get("settings.name").cloned().unwrap_or_default(),
        |text| Act::Set("settings.name", text),
    );
    if commit {
        node.commit_on_enter()
    } else {
        node
    }
}

fn tree(commit: bool) -> Vec<SettingsNode<Act, Values>> {
    vec![SettingsNode::section(
        "general",
        "General",
        vec![row(commit)],
    )]
}

fn two_rows() -> Vec<SettingsNode<Act, Values>> {
    vec![SettingsNode::section(
        "general",
        "General",
        vec![
            Field::text(
                "settings.name",
                "Name",
                |values: &Values| values.get("settings.name").cloned().unwrap_or_default(),
                |text| Act::Set("settings.name", text),
            )
            .commit_on_enter(),
            Field::text(
                "settings.title",
                "Title",
                |values: &Values| values.get("settings.title").cloned().unwrap_or_default(),
                |text| Act::Set("settings.title", text),
            )
            .commit_on_enter(),
        ],
    )]
}

struct Fx {
    ctx: egui::Context,
    frame: u32,
    values: Values,
    commit: bool,
    /// Which page is drawn: the text page (true) or an empty one.
    page: bool,
    /// Whether the settings window is open at all.
    open: bool,
    /// Draw the page inside an egui window, so it can be closed.
    in_window: bool,
    /// The page has two text rows instead of one.
    two_rows: bool,
    actions: Vec<Act>,
    shapes: Vec<Shape>,
}

impl Fx {
    fn new(commit: bool) -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let mut values = Values::new();
        values.insert("settings.name", "20".to_owned());
        values.insert("settings.title", "30".to_owned());
        let mut fx = Self {
            ctx,
            frame: 0,
            values,
            commit,
            page: true,
            open: true,
            in_window: false,
            two_rows: false,
            actions: Vec::new(),
            shapes: Vec::new(),
        };
        for _ in 0..3 {
            fx.run(Vec::new());
        }
        fx
    }

    fn run(&mut self, events: Vec<Event>) {
        self.frame += 1;
        let values = self.values.clone();
        let commit = self.commit;
        let page = self.page;
        let open = self.open;
        let in_window = self.in_window;
        let tree = if page {
            if self.two_rows {
                two_rows()
            } else {
                tree(commit)
            }
        } else {
            Vec::new()
        };
        let mut actions = Vec::new();
        let mut out = self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 * 0.05),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0))),
                ..Default::default()
            },
            |ui| {
                if !open {
                    return;
                }
                let mut draw = |ui: &mut egui::Ui| {
                    render_content(ui, &values, &Host, &tree, None, &mut actions);
                };
                if in_window {
                    egui::Window::new("Settings").show(ui.ctx(), |ui| draw(ui));
                } else {
                    draw(ui);
                }
            },
        );
        out.textures_delta.clear();
        self.shapes = out
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        for action in actions {
            match &action {
                Act::Set(key, value) => {
                    self.values.insert(key, value.clone());
                }
            }
            self.actions.push(action);
        }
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

    /// Clicks the box showing `text`.
    fn click_box(&mut self, text: &str) {
        let at = self.text_rect(text).center();
        self.click(at);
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

    fn texts(&self) -> Vec<(&str, Rect)> {
        fn walk<'a>(shape: &'a Shape, out: &mut Vec<(&'a str, Rect)>) {
            match shape {
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
                Shape::Text(text) => out.push((
                    text.galley.text(),
                    Rect::from_min_size(text.pos, text.galley.size()),
                )),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for shape in &self.shapes {
            walk(shape, &mut out);
        }
        out
    }

    fn text_rect(&self, text: &str) -> Rect {
        self.texts()
            .iter()
            .find(|(shown, _)| *shown == text)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("{text:?} is drawn: {:?}", self.texts()))
    }

    fn has_text(&self, text: &str) -> bool {
        self.texts().iter().any(|(shown, _)| *shown == text)
    }
}

// ---- The two modes -----------------------------------------------------------

#[test]
fn an_ordinary_text_row_still_applies_every_keystroke() {
    let mut fx = Fx::new(false);
    fx.click_box("20");
    fx.type_keys("50");
    assert_eq!(
        fx.actions,
        vec![
            Act::Set("settings.name", "5".to_owned()),
            Act::Set("settings.name", "50".to_owned()),
        ]
    );
    assert_eq!(fx.values["settings.name"], "50");
}

#[test]
fn a_commit_text_row_applies_once_when_the_edit_ends() {
    let ends: [fn(&mut Fx); 3] = [
        |fx| fx.key(Key::Enter),
        |fx| fx.key(Key::Tab),
        |fx| fx.click(Pos2::new(890.0, 590.0)),
    ];
    for (n, end) in ends.iter().enumerate() {
        let mut fx = Fx::new(true);
        fx.click_box("20");
        fx.type_keys("50");
        assert!(
            fx.actions.is_empty(),
            "end {n}: nothing while typing: {:?}",
            fx.actions
        );
        end(&mut fx);
        fx.run(Vec::new());
        assert_eq!(
            fx.actions,
            vec![Act::Set("settings.name", "50".to_owned())],
            "end {n}"
        );
        assert_eq!(fx.values["settings.name"], "50", "end {n}");
    }
}

#[test]
fn a_commit_text_row_applies_nothing_when_the_text_did_not_change() {
    let mut fx = Fx::new(true);
    fx.click_box("20");
    fx.click(Pos2::new(890.0, 590.0));
    fx.run(Vec::new());
    assert!(fx.actions.is_empty(), "{:?}", fx.actions);
    assert_eq!(fx.values["settings.name"], "20");
}

#[test]
fn escape_sends_nothing_and_the_old_value_shows_again() {
    let mut fx = Fx::new(true);
    fx.click_box("20");
    fx.type_keys("50");
    assert!(fx.has_text("50"));
    fx.key(Key::Escape);
    fx.run(Vec::new());
    assert!(fx.actions.is_empty(), "{:?}", fx.actions);
    assert_eq!(fx.values["settings.name"], "20");
    assert!(fx.has_text("20"), "{:?}", fx.texts());
}

#[test]
fn a_value_changed_elsewhere_shows_as_soon_as_the_box_is_not_focused() {
    let mut fx = Fx::new(true);
    fx.values.insert("settings.name", "80".to_owned());
    fx.run(Vec::new());
    assert!(fx.has_text("80"), "{:?}", fx.texts());
}

// ---- Losing the box mid-edit --------------------------------------------------

#[test]
fn a_page_change_mid_edit_drops_the_draft_and_sends_nothing() {
    let mut fx = Fx::new(true);
    fx.click_box("20");
    fx.type_keys("50");
    fx.page = false;
    fx.run(Vec::new());
    fx.run(Vec::new());
    fx.page = true;
    fx.run(Vec::new());
    fx.run(Vec::new());
    assert!(fx.actions.is_empty(), "nothing sent late: {:?}", fx.actions);
    assert_eq!(fx.values["settings.name"], "20");
    assert!(fx.has_text("20"), "{:?}", fx.texts());
    assert!(!fx.has_text("50"), "the draft is gone: {:?}", fx.texts());
}

#[test]
fn closing_the_window_mid_edit_drops_the_draft_and_sends_nothing() {
    let mut fx = Fx::new(true);
    fx.in_window = true;
    for _ in 0..3 {
        fx.run(Vec::new());
    }
    fx.click_box("20");
    fx.type_keys("50");
    fx.open = false;
    fx.run(Vec::new());
    fx.run(Vec::new());
    fx.open = true;
    for _ in 0..3 {
        fx.run(Vec::new());
    }
    assert!(fx.actions.is_empty(), "nothing sent late: {:?}", fx.actions);
    assert_eq!(fx.values["settings.name"], "20");
    assert!(fx.has_text("20"), "{:?}", fx.texts());
    assert!(!fx.has_text("50"), "the draft is gone: {:?}", fx.texts());
}

// ---- Ids ---------------------------------------------------------------------

#[test]
fn two_commit_rows_keep_their_own_drafts() {
    let mut fx = Fx::new(true);
    fx.two_rows = true;
    for _ in 0..3 {
        fx.run(Vec::new());
    }
    fx.click_box("20");
    fx.type_keys("55");
    assert!(fx.has_text("55"), "{:?}", fx.texts());
    assert!(
        fx.has_text("30"),
        "the other row is untouched: {:?}",
        fx.texts()
    );
    fx.key(Key::Enter);
    fx.run(Vec::new());
    assert_eq!(fx.actions, vec![Act::Set("settings.name", "55".to_owned())]);
    assert_eq!(fx.values["settings.title"], "30");
}

#[test]
fn a_fields_box_id_is_stable_and_differs_by_window() {
    let ctx = egui::Context::default();
    let mut ids = Vec::new();
    ctx.run_ui(Default::default(), |ui| {
        let first = text_commit_id(ui, "settings.name");
        let again = text_commit_id(ui, "settings.name");
        assert_eq!(first, again, "stable for one field in one window");
        ui.push_id("window-a", |ui| {
            ids.push(text_commit_id(ui, "settings.name"))
        });
        ui.push_id("window-b", |ui| {
            ids.push(text_commit_id(ui, "settings.name"))
        });
    })
    .drop_without_applying_deltas();
    assert_ne!(ids[0], ids[1], "two windows never share a draft");
}
