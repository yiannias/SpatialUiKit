//! The shared held-text draft (`draft_text`) behind `NumberField` and a
//! commit-on-enter Settings text row (SDB TASK-846): typed text is a draft
//! while the box has focus and is sent once on Enter, Tab, or a click away;
//! Escape sends nothing and the old value shows again.
use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2};

fn id() -> Id {
    Id::unique("draft_under_test")
}

struct Fx {
    ctx: egui::Context,
    frame: u32,
    /// The app's value for the box under test (a commit applies at once).
    saved: String,
    /// Every draft end reported, in order.
    ends: Vec<DraftEdit>,
    /// The box under test.
    field: Rect,
    /// Every text painted this frame, with where.
    texts: Vec<(String, Rect)>,
    /// Do not draw the box (a closed window, another page).
    hidden: bool,
    /// A second box: its own id and the value it shows.
    second: Option<(Id, String)>,
}

impl Fx {
    fn new(saved: &str) -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let mut fx = Self {
            ctx,
            frame: 0,
            saved: saved.to_owned(),
            ends: Vec::new(),
            field: Rect::NOTHING,
            texts: Vec::new(),
            hidden: false,
            second: None,
        };
        fx.run(Vec::new());
        fx.run(Vec::new());
        fx
    }

    fn run(&mut self, events: Vec<Event>) {
        self.frame += 1;
        let saved = self.saved.clone();
        let hidden = self.hidden;
        let second = self.second.clone();
        let id = id();
        let mut field = Rect::NOTHING;
        let mut ends = Vec::new();
        let mut out = self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 * 0.05),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                if !hidden {
                    let (response, edit) = draft_text(ui, id, &saved, 120.0, None, None);
                    field = response.rect;
                    ends.push(edit);
                }
                if let Some((other_id, value)) = &second {
                    let _ = draft_text(ui, *other_id, value, 120.0, None, None);
                }
            },
        );
        out.textures_delta.clear();
        self.field = field;
        self.texts = painted(&out.shapes);
        for end in ends {
            if let DraftEdit::Commit(text) = &end {
                self.saved = text.clone();
            }
            self.ends.push(end);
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

    fn hover(&mut self, at: Pos2) {
        self.run(vec![Event::PointerMoved(at)]);
    }

    fn click(&mut self, at: Pos2) {
        self.hover(at);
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

    fn center(&self) -> Pos2 {
        self.field.center()
    }

    fn away(&self) -> Pos2 {
        Pos2::new(480.0, 280.0)
    }

    /// The text painted inside the box under test this frame.
    fn shown(&self) -> String {
        self.texts
            .iter()
            .filter(|(_, rect)| self.field.intersects(*rect))
            .map(|(text, _)| text.clone())
            .collect()
    }

    fn commits(&self) -> Vec<String> {
        self.ends
            .iter()
            .filter_map(|end| match end {
                DraftEdit::Commit(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn cancels(&self) -> usize {
        self.ends
            .iter()
            .filter(|end| **end == DraftEdit::Cancel)
            .count()
    }

    fn selection(&self) -> Option<(usize, usize)> {
        let state = egui::TextEdit::load_state(&self.ctx, id())?;
        let r = state.cursor.char_range()?;
        let (a, b): (usize, usize) = (r.primary.index.into(), r.secondary.index.into());
        Some((a.min(b), a.max(b)))
    }
}

fn painted(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
    fn walk(shape: &Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            Shape::Text(text) => out.push((
                text.galley.text().to_owned(),
                Rect::from_min_size(text.pos, text.galley.size()),
            )),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

// ---- One commit, however the edit ends --------------------------------------

#[test]
fn enter_tab_and_clicking_away_each_commit_once() {
    let ends: [fn(&mut Fx); 3] = [
        |fx| fx.key(Key::Enter),
        |fx| fx.key(Key::Tab),
        |fx| {
            let away = fx.away();
            fx.click(away);
        },
    ];
    for (n, end) in ends.iter().enumerate() {
        let mut fx = Fx::new("20");
        fx.click(fx.center());
        fx.type_keys("50");
        assert!(
            fx.ends.iter().all(|end| *end == DraftEdit::None),
            "end {n}: nothing sent while typing: {:?}",
            fx.ends
        );
        end(&mut fx);
        fx.run(Vec::new());
        assert_eq!(fx.commits(), vec!["50".to_owned()], "end {n}");
        assert_eq!(fx.saved, "50", "end {n}");
    }
}

#[test]
fn leaving_the_box_without_typing_commits_nothing() {
    let mut fx = Fx::new("20");
    fx.click(fx.center());
    let away = fx.away();
    fx.click(away);
    fx.run(Vec::new());
    assert!(
        fx.ends.iter().all(|end| *end == DraftEdit::None),
        "{:?}",
        fx.ends
    );
    assert_eq!(fx.saved, "20");
}

#[test]
fn escape_sends_nothing_and_shows_the_old_value_again() {
    let mut fx = Fx::new("20");
    fx.click(fx.center());
    fx.type_keys("50");
    assert_eq!(fx.shown(), "50");
    fx.key(Key::Escape);
    fx.run(Vec::new());
    assert!(fx.commits().is_empty(), "{:?}", fx.ends);
    assert_eq!(fx.cancels(), 1);
    assert_eq!(fx.saved, "20");
    assert_eq!(fx.shown(), "20");
}

// ---- The draft is a real text box -------------------------------------------

#[test]
fn a_click_selects_the_whole_value_and_the_keys_edit_only_the_draft() {
    // Backspace deletes the selection, then typing replaces it.
    let mut fx = Fx::new("20");
    fx.click(fx.center());
    assert_eq!(fx.selection(), Some((0, 2)));
    fx.key(Key::Backspace);
    fx.type_keys("30");
    assert_eq!(fx.shown(), "30");
    assert_eq!(fx.saved, "20", "the app value waits for the commit");
    fx.key(Key::Enter);
    assert_eq!(fx.saved, "30");

    // The left arrow collapses the selection to its start; Delete deletes
    // the character there.
    let mut fx = Fx::new("20");
    fx.click(fx.center());
    fx.key(Key::ArrowLeft);
    fx.key(Key::Delete);
    fx.type_keys("5");
    assert_eq!(fx.shown(), "50");
    fx.key(Key::Enter);
    assert_eq!(fx.saved, "50");

    // The right arrow collapses it to the end; Backspace deletes the last.
    let mut fx = Fx::new("20");
    fx.click(fx.center());
    fx.key(Key::ArrowRight);
    fx.key(Key::Backspace);
    fx.type_keys("5");
    assert_eq!(fx.shown(), "25");
    fx.key(Key::Enter);
    assert_eq!(fx.saved, "25");
}

// ---- The value and the draft stay apart -------------------------------------

#[test]
fn a_value_changed_elsewhere_shows_when_unfocused_and_leaves_a_draft_alone() {
    let mut fx = Fx::new("20");
    fx.saved = "80".to_owned();
    fx.run(Vec::new());
    assert_eq!(fx.shown(), "80", "an unfocused box shows the new value");

    fx.click(fx.center());
    fx.type_keys("7");
    fx.saved = "90".to_owned();
    fx.run(Vec::new());
    assert_eq!(fx.shown(), "7", "a focused box keeps its draft");
    fx.key(Key::Enter);
    assert_eq!(fx.commits(), vec!["7".to_owned()]);
}

#[test]
fn a_draft_is_dropped_without_a_commit_when_its_box_closes_or_changes_page() {
    let mut fx = Fx::new("20");
    fx.click(fx.center());
    fx.type_keys("50");
    assert_eq!(fx.shown(), "50");
    fx.hidden = true; // the window closed / the page changed
    fx.run(Vec::new());
    fx.hidden = false; // back
    fx.run(Vec::new());
    assert!(fx.commits().is_empty(), "nothing sent late: {:?}", fx.ends);
    assert_eq!(fx.saved, "20");
    assert_eq!(fx.shown(), "20", "the draft is gone, the value shows");
}

#[test]
fn two_boxes_with_their_own_ids_never_share_a_draft() {
    let other = Id::unique("draft_other");
    let mut fx = Fx::new("20");
    fx.second = Some((other, "30".to_owned()));
    fx.run(Vec::new());
    fx.click(fx.center());
    fx.type_keys("55");
    let texts: Vec<&str> = fx.texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(texts.contains(&"55"), "{texts:?}");
    assert!(
        texts.contains(&"30"),
        "the other box keeps its own text: {texts:?}"
    );
    fx.key(Key::Enter);
    assert_eq!(fx.commits(), vec!["55".to_owned()]);
    assert_eq!(fx.saved, "55");
}
