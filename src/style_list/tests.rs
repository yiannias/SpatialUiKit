use super::*;
use egui::{Event, Key, Modifiers, PointerButton, RawInput};
use std::cell::RefCell;

/// A headless egui frame loop: feeds pointer and key events frame by frame.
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
    fn frame(
        &mut self,
        events: Vec<Event>,
        ui_fn: &mut dyn FnMut(&mut egui::Ui),
    ) -> egui::FullOutput {
        self.frame += 1;
        crate::layout_output(self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 / 60.0),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                ..Default::default()
            },
            ui_fn,
        ))
    }
    fn advance(&mut self, seconds: f64) {
        self.frame += (seconds * 60.0) as u32;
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
        self.settle(2, ui_fn);
    }
    fn key(&mut self, key: Key, ui_fn: &mut dyn FnMut(&mut egui::Ui)) {
        for pressed in [true, false] {
            self.frame(
                vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                ui_fn,
            );
        }
        self.settle(2, ui_fn);
    }
}

fn painted_text(output: &egui::FullOutput) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

// ---- List / Thumbnails icon switch ----------------------------------------

fn show_switch(ui: &mut egui::Ui, mode: &RefCell<StyleListMode>) {
    let sk = SketchFrame::fit(ui.max_rect(), Vec2::new(900.0, 700.0));
    view_mode_switch(
        ui,
        &sk,
        sk.rect(600.0, 40.0, 150.0, 20.0),
        &mut mode.borrow_mut(),
    );
}

fn switch_rects() -> [Rect; 2] {
    let sk = SketchFrame::fit(
        Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0)),
        Vec2::new(900.0, 700.0),
    );
    view_mode_switch_rects(&sk, sk.rect(600.0, 40.0, 150.0, 20.0))
}

/// Stroke colours of the line/rect shapes whose bounds sit inside `rect`.
fn glyph_colors(output: &egui::FullOutput, rect: Rect) -> Vec<Color32> {
    fn walk(shape: &egui::Shape, rect: Rect, out: &mut Vec<Color32>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, rect, out)),
            egui::Shape::LineSegment { points, stroke } if rect.contains(points[0]) => {
                out.push(stroke.color)
            }
            egui::Shape::Rect(r)
                if rect.contains_rect(r.rect) && r.fill == Color32::TRANSPARENT =>
            {
                out.push(r.stroke.color)
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, rect, &mut out);
    }
    out
}

#[test]
fn clicking_each_icon_switches_mode() {
    let mode = RefCell::new(StyleListMode::List);
    let mut h = Harness::new();
    let mut show = |ui: &mut egui::Ui| show_switch(ui, &mode);
    h.settle(2, &mut show);
    let [list, thumbs] = switch_rects();
    h.click(thumbs.center(), &mut show);
    assert_eq!(*mode.borrow(), StyleListMode::Thumbnails);
    h.click(thumbs.center(), &mut show);
    assert_eq!(
        *mode.borrow(),
        StyleListMode::Thumbnails,
        "re-click keeps it"
    );
    h.click(list.center(), &mut show);
    assert_eq!(*mode.borrow(), StyleListMode::List);
}

/// SDB TASK-488 step 6 (Chris, 2026-12-05, option A): the switch is the
/// choice toggle look. The chosen icon is strong text on THE BLUE chip, the
/// other the label grey.
#[test]
fn the_chosen_icon_sits_on_the_blue_chip_in_the_choice_toggle_look() {
    let dark = crate::interface_tokens::InterfaceColors::DARK;
    let chip_under = |out: &egui::FullOutput, rect: Rect| {
        out.shapes.iter().any(|c| {
            matches!(&c.shape, egui::Shape::Rect(r) if r.rect == rect.expand(1.0) && r.fill == dark.pill_active)
        })
    };
    let mode = RefCell::new(StyleListMode::List);
    let mut h = Harness::new();
    let mut show = |ui: &mut egui::Ui| show_switch(ui, &mode);
    let [list, thumbs] = switch_rects();
    h.frame(vec![Event::PointerMoved(Pos2::new(5.0, 5.0))], &mut show);
    let out = h.frame(Vec::new(), &mut show);
    assert!(glyph_colors(&out, list)
        .iter()
        .all(|c| *c == dark.text_strong));
    assert!(!glyph_colors(&out, list).is_empty());
    assert!(glyph_colors(&out, thumbs)
        .iter()
        .all(|c| *c == dark.text_label));
    assert!(!glyph_colors(&out, thumbs).is_empty());
    assert!(chip_under(&out, list) && !chip_under(&out, thumbs));

    *mode.borrow_mut() = StyleListMode::Thumbnails;
    h.frame(vec![Event::PointerMoved(Pos2::new(5.0, 5.0))], &mut show);
    let out = h.frame(Vec::new(), &mut show);
    assert!(glyph_colors(&out, list)
        .iter()
        .all(|c| *c == dark.text_label));
    assert!(glyph_colors(&out, thumbs)
        .iter()
        .all(|c| *c == dark.text_strong));
    assert!(chip_under(&out, thumbs) && !chip_under(&out, list));
}

#[test]
fn icons_show_list_and_thumbnails_tooltips() {
    let mode = RefCell::new(StyleListMode::List);
    let [list, thumbs] = switch_rects();
    for (rect, tip) in [(list, "List"), (thumbs, "Thumbnails")] {
        let mut h = Harness::new();
        let mut show = |ui: &mut egui::Ui| show_switch(ui, &mode);
        h.settle(2, &mut show);
        h.frame(vec![Event::PointerMoved(rect.center())], &mut show);
        h.advance(2.0);
        let mut seen = false;
        for _ in 0..6 {
            let out = h.frame(Vec::new(), &mut show);
            seen |= painted_text(&out).iter().any(|t| t == tip);
            h.advance(0.2);
        }
        assert!(seen, "tooltip {tip:?} not shown");
    }
}

/// 56 x 24 in all (two 26 x 20 segments inside a 2 pt pad), packed in the
/// top right of its area.
#[test]
fn the_switch_is_56_wide_and_right_aligned() {
    let sk = SketchFrame::fit(
        Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0)),
        Vec2::new(900.0, 700.0),
    );
    let area = sk.rect(600.0, 40.0, 150.0, 20.0);
    let [list, thumbs] = view_mode_switch_rects(&sk, area);
    let pad = sk.len(2.0);
    assert!((thumbs.right() + pad - area.right()).abs() < 1e-3);
    assert!((list.top() - pad - area.top()).abs() < 1e-3);
    assert!((list.right() - thumbs.left()).abs() < 1e-3);
    assert!((thumbs.right() - list.left() + 2.0 * pad - sk.len(56.0)).abs() < 1e-3);
    assert!((thumbs.width() - sk.len(26.0)).abs() < 1e-3);
    assert!((thumbs.height() - sk.len(20.0)).abs() < 1e-3);
}

// ---- The list ---------------------------------------------------------------

const KEY: &str = "rename_test";
const NAMES: [&str; 3] = ["Alpha", "Beta", "Gamma"];

/// A host's naming rule, as a callback.
fn validate_like_a_host(existing: &[String], new: &str) -> Result<(), String> {
    let lower = new.to_ascii_lowercase();
    if lower == "default" || lower == "none" {
        return Err("'Default' and 'None' are reserved names".into());
    }
    if existing.iter().any(|e| e == new) {
        return Err("A style with that name already exists".into());
    }
    Ok(())
}

/// A three-row list ("...new" last) wired to the widget.
struct Fixture {
    names: Vec<String>,
    mode: StyleListMode,
    selected: Option<usize>,
    events: Vec<ListEvent>,
    locked: Option<&'static str>,
    marked: Option<&'static str>,
    unsaved: Option<&'static str>,
}

impl Fixture {
    fn new() -> Self {
        Self {
            names: NAMES.iter().map(|n| (*n).to_owned()).collect(),
            mode: StyleListMode::List,
            selected: None,
            events: Vec::new(),
            locked: None,
            marked: None,
            unsaved: None,
        }
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        let sk = SketchFrame::fit(ui.max_rect(), Vec2::new(900.0, 700.0));
        let mut rows: Vec<ListRow<'_>> = self
            .names
            .iter()
            .map(|n| {
                let mut row = ListRow::style(n);
                if self.locked == Some(n.as_str()) {
                    row = row.locked();
                }
                if self.marked == Some(n.as_str()) {
                    row = row.marker("*");
                }
                if self.unsaved == Some(n.as_str()) {
                    row = row.unsaved(true);
                }
                row
            })
            .collect();
        rows.push(ListRow::placeholder("...new"));
        let existing = self.names.clone();
        let validate = |_: &str, n: &str| validate_like_a_host(&existing, n);
        let can_delete = |n: &str| n != "Alpha";
        let out = StyleList::new(KEY, &validate)
            .duplicate()
            .delete_if(&can_delete)
            .show(
                ui,
                &sk,
                sk.rect(40.0, 40.0, 300.0, 300.0),
                rows,
                self.selected,
                &mut self.mode,
            );
        if let Some(i) = out.selected() {
            self.selected = Some(i);
        }
        self.events.extend(out.events);
    }

    fn renamed(&self) -> Vec<(String, String)> {
        self.events
            .iter()
            .filter_map(|e| match e {
                ListEvent::RenameRequested(a, b) => Some((a.clone(), b.clone())),
                _ => None,
            })
            .collect()
    }
}

/// Centre of list row `i` in the 1:1 test frame.
fn row_pos(i: usize) -> Pos2 {
    Pos2::new(120.0, 40.0 + 30.0 + i as f32 * (24.2 + 3.0) + 12.0)
}

fn type_text(h: &mut Harness, f: &mut Fixture, text: &str) {
    h.frame(vec![Event::Text(text.to_owned())], &mut |ui| f.show(ui));
    h.settle(1, &mut |ui| f.show(ui));
}

fn edit_of(h: &Harness) -> Option<RenameEdit> {
    h.ctx
        .memory(|m| m.data.get_temp::<Option<RenameEdit>>(rename_edit_id(KEY)))
        .flatten()
}

fn renaming(name: &str) -> (Harness, Fixture) {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    h.settle(2, &mut |ui| f.show(ui));
    start_rename(&h.ctx, KEY, name);
    h.settle(3, &mut |ui| f.show(ui));
    (h, f)
}

fn double_click(h: &mut Harness, f: &mut Fixture, pos: Pos2) {
    h.click(pos, &mut |ui| f.show(ui));
    h.click(pos, &mut |ui| f.show(ui));
}

#[test]
fn double_click_on_a_row_starts_the_rename_there() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    h.settle(2, &mut |ui| f.show(ui));
    assert!(edit_of(&h).is_none());
    double_click(&mut h, &mut f, row_pos(1));
    assert_eq!(edit_of(&h).map(|e| e.original), Some("Beta".to_owned()));
}

#[test]
fn double_click_on_the_placeholder_row_does_not_rename() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    h.settle(2, &mut |ui| f.show(ui));
    double_click(&mut h, &mut f, row_pos(3));
    assert!(edit_of(&h).is_none());
}

#[test]
fn f2_renames_the_selected_row() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    h.settle(2, &mut |ui| f.show(ui));
    h.key(Key::F2, &mut |ui| f.show(ui));
    assert!(edit_of(&h).is_none(), "nothing selected, nothing to rename");
    h.click(row_pos(2), &mut |ui| f.show(ui));
    h.key(Key::F2, &mut |ui| f.show(ui));
    assert_eq!(edit_of(&h).map(|e| e.original), Some("Gamma".to_owned()));
}

fn show_list_at(ui: &mut egui::Ui, key: &str, x: f32, selected: Option<usize>) {
    let sk = SketchFrame::fit(ui.max_rect(), Vec2::new(900.0, 700.0));
    let mut mode = StyleListMode::List;
    let mut rows: Vec<ListRow<'_>> = NAMES.iter().map(|n| ListRow::style(n)).collect();
    rows.push(ListRow::placeholder("...new"));
    let validate = |_: &str, _: &str| Ok(());
    let _ = StyleList::new(key, &validate).show(
        ui,
        &sk,
        sk.rect(x, 40.0, 300.0, 300.0),
        rows,
        selected,
        &mut mode,
    );
}

fn open_edit(h: &Harness, key: &str) -> bool {
    rename_is_open(&h.ctx, key)
}

/// With two lists open, F2 renames in the one the user is working in (pointer
/// over it, or last pressed in), never in both, and the keystroke is consumed.
#[test]
fn f2_only_opens_the_focused_list_and_is_consumed() {
    let mut h = Harness::new();
    let left_over_f2 = std::cell::Cell::new(true);
    let mut show = |ui: &mut egui::Ui| {
        show_list_at(ui, "mgr_a", 40.0, Some(0));
        show_list_at(ui, "mgr_b", 400.0, Some(1));
        left_over_f2.set(ui.input(|i| i.key_pressed(Key::F2)));
    };
    h.settle(2, &mut show);

    h.frame(
        vec![Event::PointerMoved(Pos2::new(350.0, 600.0))],
        &mut show,
    );
    h.key(Key::F2, &mut show);
    assert!(!open_edit(&h, "mgr_a") && !open_edit(&h, "mgr_b"));

    h.frame(
        vec![Event::PointerMoved(Pos2::new(120.0, 100.0))],
        &mut show,
    );
    h.frame(
        vec![Event::Key {
            key: Key::F2,
            physical_key: Some(Key::F2),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        &mut show,
    );
    assert!(!left_over_f2.get(), "F2 must be consumed by the list");
    assert!(open_edit(&h, "mgr_a"), "the hovered list renames");
    assert!(!open_edit(&h, "mgr_b"), "a background list does not");
}

#[test]
fn f2_follows_the_list_last_pressed_in() {
    let mut h = Harness::new();
    let mut show = |ui: &mut egui::Ui| {
        show_list_at(ui, "mgr_a", 40.0, Some(0));
        show_list_at(ui, "mgr_b", 400.0, Some(1));
    };
    h.settle(2, &mut show);
    h.click(Pos2::new(520.0, 100.0), &mut show);
    h.frame(
        vec![Event::PointerMoved(Pos2::new(350.0, 600.0))],
        &mut show,
    );
    h.key(Key::F2, &mut show);
    assert!(open_edit(&h, "mgr_b") && !open_edit(&h, "mgr_a"));

    h.key(Key::Escape, &mut show);
    assert!(!open_edit(&h, "mgr_b"));
    h.click(Pos2::new(350.0, 600.0), &mut show);
    h.key(Key::F2, &mut show);
    assert!(!open_edit(&h, "mgr_a") && !open_edit(&h, "mgr_b"));
}

#[test]
fn new_row_opens_in_rename_with_its_name_selected() {
    let (h, _f) = renaming("Beta");
    let id = rename_edit_id(KEY).with("field");
    let range = egui::TextEdit::load_state(&h.ctx, id)
        .and_then(|s| s.cursor.char_range())
        .expect("cursor state");
    let (a, b) = (range.primary.index.0, range.secondary.index.0);
    assert_eq!((a.min(b), a.max(b)), (0, 4), "whole name selected");
    assert!(h.ctx.memory(|m| m.has_focus(id)), "field has focus");
}

#[test]
fn enter_commits_the_typed_name_once() {
    let (mut h, mut f) = renaming("Alpha");
    type_text(&mut h, &mut f, "Delta");
    h.key(Key::Enter, &mut |ui| f.show(ui));
    assert_eq!(f.renamed(), vec![("Alpha".to_owned(), "Delta".to_owned())]);
    assert!(edit_of(&h).is_none());
}

#[test]
fn escape_cancels_without_a_rename() {
    let (mut h, mut f) = renaming("Alpha");
    type_text(&mut h, &mut f, "Delta");
    h.key(Key::Escape, &mut |ui| f.show(ui));
    assert!(f.renamed().is_empty());
    assert!(edit_of(&h).is_none());
}

#[test]
fn the_open_editor_owns_escape_for_one_frame() {
    let (h, _f) = renaming("Alpha");
    assert!(rename_editor_owns_escape(&h.ctx));
}

#[test]
fn clicking_another_row_commits_and_still_selects_it() {
    let (mut h, mut f) = renaming("Alpha");
    type_text(&mut h, &mut f, "Delta");
    h.click(row_pos(2), &mut |ui| f.show(ui));
    assert_eq!(f.renamed(), vec![("Alpha".to_owned(), "Delta".to_owned())]);
    assert_eq!(f.selected, Some(2), "the click still selects its row");
}

#[test]
fn unchanged_name_closes_quietly() {
    let (mut h, mut f) = renaming("Alpha");
    h.key(Key::Enter, &mut |ui| f.show(ui));
    assert!(f.renamed().is_empty());
    assert!(edit_of(&h).is_none());
}

#[test]
fn invalid_names_keep_the_editor_open_with_a_message() {
    for (typed, message) in [
        ("Beta", "A style with that name already exists"),
        ("default", "'Default' and 'None' are reserved names"),
        ("None", "'Default' and 'None' are reserved names"),
        ("   ", "A name cannot be empty"),
    ] {
        let (mut h, mut f) = renaming("Alpha");
        type_text(&mut h, &mut f, typed);
        h.key(Key::Enter, &mut |ui| f.show(ui));
        assert!(f.renamed().is_empty(), "{typed:?} must not rename");
        let edit = edit_of(&h).unwrap_or_else(|| panic!("{typed:?} closed the editor"));
        assert_eq!(edit.error.as_deref(), Some(message), "{typed:?}");
        assert_eq!(edit.text, typed, "the user's text is kept");
    }
}

#[test]
fn a_refused_name_can_be_fixed_and_committed() {
    let (mut h, mut f) = renaming("Alpha");
    type_text(&mut h, &mut f, "Beta");
    h.key(Key::Enter, &mut |ui| f.show(ui));
    assert!(edit_of(&h).is_some());
    h.frame(
        vec![Event::Key {
            key: Key::A,
            physical_key: Some(Key::A),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }],
        &mut |ui| f.show(ui),
    );
    type_text(&mut h, &mut f, "Delta");
    h.key(Key::Enter, &mut |ui| f.show(ui));
    assert_eq!(f.renamed(), vec![("Alpha".to_owned(), "Delta".to_owned())]);
}

fn right_click(h: &mut Harness, f: &mut Fixture, pos: Pos2) {
    h.frame(vec![Event::PointerMoved(pos)], &mut |ui| f.show(ui));
    for pressed in [true, false] {
        h.frame(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
            &mut |ui| f.show(ui),
        );
    }
    h.settle(2, &mut |ui| f.show(ui));
}

fn menu_state(h: &Harness) -> Option<(String, Pos2)> {
    h.ctx
        .memory(|m| {
            m.data
                .get_temp::<Option<(String, Pos2)>>(rename_menu_id(KEY))
        })
        .flatten()
}

#[test]
fn right_click_menu_offers_rename_duplicate_and_delete() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    h.settle(2, &mut |ui| f.show(ui));
    right_click(&mut h, &mut f, row_pos(1));
    let (name, at) = menu_state(&h).expect("menu open");
    assert_eq!(name, "Beta");
    // Rename is the first item, just inside the menu frame.
    h.click(at + Vec2::new(20.0, 14.0), &mut |ui| f.show(ui));
    assert_eq!(edit_of(&h).map(|e| e.original), Some("Beta".to_owned()));

    // Duplicate is the second item.
    let (mut h, mut f) = (Harness::new(), Fixture::new());
    h.settle(2, &mut |ui| f.show(ui));
    right_click(&mut h, &mut f, row_pos(0));
    let at = menu_state(&h).expect("menu open").1;
    h.click(at + Vec2::new(20.0, 38.0), &mut |ui| f.show(ui));
    assert!(f.events.contains(&ListEvent::Duplicate("Alpha".to_owned())));
}

#[test]
fn the_placeholder_row_has_no_context_menu() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    h.settle(2, &mut |ui| f.show(ui));
    right_click(&mut h, &mut f, row_pos(3));
    assert!(menu_state(&h).is_none());
}

#[test]
fn a_locked_row_reports_the_denied_rename_instead_of_opening_an_editor() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    f.locked = Some("Beta");
    h.settle(2, &mut |ui| f.show(ui));
    double_click(&mut h, &mut f, row_pos(1));
    assert!(edit_of(&h).is_none());
    assert!(f.events.contains(&ListEvent::RenameDenied(1)));
    // F2 on the selected locked row does the same.
    f.events.clear();
    h.key(Key::F2, &mut |ui| f.show(ui));
    assert!(f.events.contains(&ListEvent::RenameDenied(1)));
}

#[test]
fn a_marker_shows_after_the_name_but_never_in_the_name() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    f.marked = Some("Beta");
    h.settle(2, &mut |ui| f.show(ui));
    let out = h.frame(Vec::new(), &mut |ui| f.show(ui));
    assert!(painted_text(&out).iter().any(|t| t == "Beta *"));
    double_click(&mut h, &mut f, row_pos(1));
    assert_eq!(edit_of(&h).map(|e| e.original), Some("Beta".to_owned()));
}

/// Every filled circle in `output` as `(center, radius, fill)`.
fn circles(output: &egui::FullOutput) -> Vec<(Pos2, f32, Color32)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(Pos2, f32, Color32)>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Circle(c) => out.push((c.center, c.radius, c.fill)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// The reference changed dot painted at `at` in the same frame, as
/// `(radius, fill)`: the dot SDB already paints for a changed field.
fn reference_dot(output: &egui::FullOutput, at: Pos2) -> (f32, Color32) {
    circles(output)
        .into_iter()
        .find(|(c, _, _)| *c == at)
        .map(|(_, r, fill)| (r, fill))
        .expect("the reference changed dot")
}

#[test]
fn an_unsaved_row_gets_the_changed_dot_after_its_name_and_no_other_row_does() {
    let at = Pos2::new(850.0, 650.0);
    let mut h = Harness::new();
    let mut f = Fixture::new();
    f.unsaved = Some("Beta");
    let show = |ui: &mut egui::Ui, f: &mut Fixture| {
        f.show(ui);
        crate::settings::paint_changed_dot(ui, at);
    };
    h.settle(2, &mut |ui| show(ui, &mut f));
    let out = h.frame(Vec::new(), &mut |ui| show(ui, &mut f));
    // The reference dot is the kit changed mark at rest.
    let (radius, fill) = reference_dot(&out, at);
    let dots: Vec<_> = circles(&out)
        .into_iter()
        .filter(|(c, _, _)| *c != at)
        .collect();
    assert_eq!(dots.len(), 1, "only the unsaved row gets a dot: {dots:?}");
    let (center, dot_radius, dot_fill) = dots[0];
    assert_eq!(
        (dot_radius, dot_fill),
        (radius, fill),
        "the shared dot matches the changed dot exactly"
    );
    assert!(
        (center.y - row_pos(1).y).abs() < 2.0,
        "the dot sits on Beta's row: {center:?}"
    );
    assert!(
        center.x > 50.0 && center.x < 150.0,
        "the dot sits after the name, not at the row's end: {center:?}"
    );

    // Additive: a host that never asks for the dot sees exactly today's list.
    let mut h = Harness::new();
    let mut f = Fixture::new();
    h.settle(2, &mut |ui| show(ui, &mut f));
    let out = h.frame(Vec::new(), &mut |ui| show(ui, &mut f));
    let dots: Vec<_> = circles(&out)
        .into_iter()
        .filter(|(c, _, _)| *c != at)
        .collect();
    assert!(dots.is_empty(), "no dot without unsaved(true): {dots:?}");
    assert!(painted_text(&out).iter().any(|t| t == "Beta"));
}

#[test]
fn an_unsaved_dot_shows_its_hint_on_hover() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    f.unsaved = Some("Beta");
    h.settle(2, &mut |ui| f.show(ui));
    let out = h.frame(Vec::new(), &mut |ui| f.show(ui));
    let center = circles(&out)[0].0;
    h.frame(vec![Event::PointerMoved(center)], &mut |ui| f.show(ui));
    h.advance(2.0);
    let mut seen = false;
    for _ in 0..6 {
        let out = h.frame(Vec::new(), &mut |ui| f.show(ui));
        seen |= painted_text(&out).iter().any(|t| t == UNSAVED_HINT);
        h.advance(0.2);
    }
    assert!(seen, "hovering the dot shows {UNSAVED_HINT:?}");
    assert!(crate::tooltips::enabled(&h.ctx), "hints stay on by default");
}

/// Every text painted while the pointer rests at `at` long enough for a
/// hint to show.
fn hint_texts_at(h: &mut Harness, at: Pos2, show: &mut dyn FnMut(&mut egui::Ui)) -> Vec<String> {
    h.frame(vec![Event::PointerMoved(at)], show);
    h.advance(2.0);
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..6 {
        let out = h.frame(Vec::new(), show);
        for t in painted_text(&out) {
            if !seen.contains(&t) {
                seen.push(t);
            }
        }
        h.advance(0.2);
    }
    seen
}

/// A name long enough to be cut off in either list path.
const CUT_OFF: &str = "AVeryLongStyleNameThatIsCutOffInThisList";

/// The unsaved dot's centre, and a check that the name next to it is cut off.
fn cut_off_dot(h: &mut Harness, show: &mut dyn FnMut(&mut egui::Ui)) -> Pos2 {
    h.settle(2, show);
    let out = h.frame(Vec::new(), show);
    let texts = painted_text(&out);
    assert!(
        texts.iter().any(|t| t.contains('…')) && !texts.iter().any(|t| t == CUT_OFF),
        "the name is cut off at rest: {texts:?}"
    );
    circles(&out)
        .first()
        .map(|(center, _, _)| *center)
        .expect("the unsaved row's dot")
}

#[test]
fn a_cut_off_unsaved_rows_dot_hides_its_name_hint_in_the_plain_list() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    f.names = vec![CUT_OFF.to_owned()];
    f.unsaved = Some(CUT_OFF);
    let mut show = |ui: &mut egui::Ui| f.show(ui);
    let dot = cut_off_dot(&mut h, &mut show);

    // Off the dot first, so the name's hint is the open one: egui keeps an
    // open tooltip until its widget stands down, which is exactly what the
    // guard is for when the pointer travels from the name onto the dot.
    let off_dot = hint_texts_at(&mut h, Pos2::new(70.0, dot.y), &mut show);
    assert!(
        off_dot.iter().any(|t| t == CUT_OFF),
        "off the dot the name's own hint shows: {off_dot:?}"
    );
    assert!(
        !off_dot.iter().any(|t| t == UNSAVED_HINT),
        "off the dot no dot hint shows: {off_dot:?}"
    );

    let on_dot = hint_texts_at(&mut h, dot, &mut show);
    assert!(
        on_dot.iter().any(|t| t == UNSAVED_HINT),
        "on the dot its hint takes over: {on_dot:?}"
    );
    assert!(
        !on_dot.iter().any(|t| t == CUT_OFF),
        "on the dot the name's hint stands down: {on_dot:?}"
    );
}

#[test]
fn a_cut_off_unsaved_rows_dot_hides_its_name_hint_with_wide_samples() {
    let mut h = Harness::new();
    let mut show = |ui: &mut egui::Ui| {
        let sk = SketchFrame::fit(ui.max_rect(), Vec2::new(900.0, 700.0));
        let frame = Rect::from_min_size(Pos2::new(20.0, 40.0), Vec2::new(360.0, 400.0));
        let validate = |_: &str, _: &str| Ok(());
        let rows = vec![ListRow::style(CUT_OFF).unsaved(true)];
        let mut mode = StyleListMode::List;
        StyleList::new("wide_unsaved_dot_test", &validate)
            .wide_samples()
            .show(ui, &sk, frame, rows, None, &mut mode);
    };
    let dot = cut_off_dot(&mut h, &mut show);

    // Off the dot first, so the name's hint is the open one: egui keeps an
    // open tooltip until its widget stands down, which is exactly what the
    // guard is for when the pointer travels from the name onto the dot.
    let off_dot = hint_texts_at(&mut h, Pos2::new(48.0, dot.y), &mut show);
    assert!(
        off_dot.iter().any(|t| t == CUT_OFF),
        "off the dot the name's own hint shows: {off_dot:?}"
    );
    assert!(
        !off_dot.iter().any(|t| t == UNSAVED_HINT),
        "off the dot no dot hint shows: {off_dot:?}"
    );

    let on_dot = hint_texts_at(&mut h, dot, &mut show);
    assert!(
        on_dot.iter().any(|t| t == UNSAVED_HINT),
        "on the dot its hint takes over: {on_dot:?}"
    );
    assert!(
        !on_dot.iter().any(|t| t == CUT_OFF),
        "on the dot the name's hint stands down: {on_dot:?}"
    );
}

#[test]
fn an_unsaved_tile_gets_the_dot_after_its_name() {
    let at = Pos2::new(850.0, 650.0);
    let mut h = Harness::new();
    let mut f = Fixture::new();
    f.mode = StyleListMode::Thumbnails;
    f.unsaved = Some("Beta");
    let show = |ui: &mut egui::Ui, f: &mut Fixture| {
        f.show(ui);
        crate::settings::paint_changed_dot(ui, at);
    };
    h.settle(3, &mut |ui| show(ui, &mut f));
    let out = h.frame(Vec::new(), &mut |ui| show(ui, &mut f));
    let (radius, fill) = reference_dot(&out, at);
    let dots: Vec<_> = circles(&out)
        .into_iter()
        .filter(|(c, _, _)| *c != at)
        .collect();
    assert_eq!(dots.len(), 1, "the unsaved tile's dot: {dots:?}");
    let (center, dot_radius, dot_fill) = dots[0];
    assert_eq!(
        (dot_radius, dot_fill),
        (radius, fill),
        "the tile dot matches the changed dot exactly"
    );
    assert!(
        center.y > 150.0 && center.x > 120.0,
        "after Beta's name under its tile: {center:?}"
    );
}

#[test]
fn a_pending_rename_waits_for_its_row_without_taking_over() {
    let (mut h, mut f) = (Harness::new(), Fixture::new());
    f.mode = StyleListMode::Thumbnails;
    h.settle(2, &mut |ui| f.show(ui));
    start_rename(&h.ctx, KEY, "Zeta");
    h.settle(3, &mut |ui| f.show(ui));
    assert_eq!(f.mode, StyleListMode::Thumbnails, "list left as it was");
    f.mode = StyleListMode::List;
    h.click(row_pos(2), &mut |ui| f.show(ui));
    h.key(Key::F2, &mut |ui| f.show(ui));
    assert_eq!(edit_of(&h).map(|e| e.original), Some("Gamma".to_owned()));

    let (mut h, mut f) = (Harness::new(), Fixture::new());
    f.mode = StyleListMode::Thumbnails;
    h.settle(2, &mut |ui| f.show(ui));
    start_rename(&h.ctx, KEY, "Zeta");
    h.settle(2, &mut |ui| f.show(ui));
    f.names.push("Zeta".to_owned());
    h.settle(3, &mut |ui| f.show(ui));
    assert_eq!(f.mode, StyleListMode::Thumbnails);
    assert_eq!(edit_of(&h).map(|e| e.original), Some("Zeta".to_owned()));
}

#[test]
fn a_pending_rename_whose_entry_never_appears_expires_by_time() {
    let (mut h, mut f) = (Harness::new(), Fixture::new());
    h.settle(2, &mut |ui| f.show(ui));
    start_rename(&h.ctx, KEY, "Zeta");
    h.settle(2, &mut |ui| f.show(ui));
    assert!(edit_of(&h).is_some(), "still within the grace period");
    h.advance(3.0);
    h.settle(1, &mut |ui| f.show(ui));
    assert!(edit_of(&h).is_none(), "expired");
    f.names.push("Zeta".to_owned());
    h.settle(3, &mut |ui| f.show(ui));
    assert!(
        edit_of(&h).is_none(),
        "no editor on a later entry of that name"
    );
}

#[test]
fn a_rename_in_thumbnail_mode_keeps_the_view_and_edits_the_tile_label() {
    let (mut h, mut f) = (Harness::new(), Fixture::new());
    f.mode = StyleListMode::Thumbnails;
    h.settle(2, &mut |ui| f.show(ui));
    start_rename(&h.ctx, KEY, "Alpha");
    let out = h.frame(Vec::new(), &mut |ui| f.show(ui));
    assert_eq!(f.mode, StyleListMode::Thumbnails);
    assert_eq!(edit_of(&h).map(|e| e.original), Some("Alpha".to_owned()));
    assert!(painted_text(&out).iter().any(|text| text == "Alpha"));
    assert!(!f
        .events
        .iter()
        .any(|event| matches!(event, ListEvent::ViewModeChanged(StyleListMode::List))));
}

#[test]
fn thumbnail_rows_center_incomplete_rows_and_use_the_larger_swatches() {
    let sk = SketchFrame {
        origin: Pos2::ZERO,
        scale: 1.0,
    };
    let layout = style_list_thumbnail_layout(&sk, 320.0);
    assert_eq!(layout.per_row, 3);
    assert_eq!(layout.swatch, 80.0);
    let band = Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, layout.cell.y));
    let first = style_list_thumbnail_cell(band, layout.cell, 0, 2);
    let second = style_list_thumbnail_cell(band, layout.cell, 1, 2);
    assert_eq!(first.left(), 56.0);
    assert_eq!(second.left(), 160.0);
}

#[test]
fn a_rename_the_command_refused_reopens_with_a_message() {
    let (mut h, mut f) = renaming("Alpha");
    type_text(&mut h, &mut f, "Delta");
    h.key(Key::Enter, &mut |ui| f.show(ui));
    assert_eq!(f.renamed(), vec![("Alpha".to_owned(), "Delta".to_owned())]);
    assert!(edit_of(&h).is_none());
    h.advance(5.0);
    h.settle(2, &mut |ui| f.show(ui));
    assert!(edit_of(&h).is_none(), "a slow command is not a refusal yet");
    h.advance(6.0);
    h.settle(2, &mut |ui| f.show(ui));
    let edit = edit_of(&h).expect("editor reopened");
    assert_eq!(edit.error.as_deref(), Some("The rename was refused"));
    assert_eq!(
        (edit.original.as_str(), edit.text.as_str()),
        ("Alpha", "Delta")
    );
    assert!(f
        .events
        .contains(&ListEvent::RenameRefused("Alpha".into(), "Delta".into())));
}

#[test]
fn a_rename_that_took_effect_is_not_reported_as_refused() {
    let (mut h, mut f) = renaming("Alpha");
    type_text(&mut h, &mut f, "Delta");
    h.key(Key::Enter, &mut |ui| f.show(ui));
    f.names[0] = "Delta".to_owned();
    h.advance(1.5);
    h.settle(3, &mut |ui| f.show(ui));
    assert!(edit_of(&h).is_none());
    assert!(!f
        .events
        .iter()
        .any(|e| matches!(e, ListEvent::RenameRefused(..))));
}

#[test]
fn the_switch_in_the_list_header_changes_the_mode_and_reports_it() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    h.settle(2, &mut |ui| f.show(ui));
    let sk = SketchFrame::fit(
        Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0)),
        Vec2::new(900.0, 700.0),
    );
    let area = view_mode_switch_area(&sk, sk.rect(40.0, 40.0, 300.0, 300.0));
    let [_, thumbs] = view_mode_switch_rects(&sk, area);
    h.click(thumbs.center(), &mut |ui| f.show(ui));
    assert_eq!(f.mode, StyleListMode::Thumbnails);
    assert!(f
        .events
        .contains(&ListEvent::ViewModeChanged(StyleListMode::Thumbnails)));
}

#[test]
fn save_status_uses_the_ok_and_warning_colours() {
    let v = egui::Visuals::dark();
    assert_eq!(SaveStatus::Saved.color(&v), crate::theme::ok_color(&v));
    assert_eq!(
        SaveStatus::Unsaved.color(&v),
        crate::theme::warning_color(&v)
    );
    assert_eq!(SaveStatus::Saved.text(), "Saved");
    assert!(SaveStatus::Unsaved.text().starts_with("Unsaved changes"));
}

#[test]
fn the_copy_button_label_is_short() {
    assert_eq!(COPY_BUTTON_LABEL, "Copy");
}

#[test]
fn cancel_rename_closes_an_open_editor() {
    let (h, _f) = renaming("Alpha");
    assert!(rename_is_open(&h.ctx, KEY));
    cancel_rename(&h.ctx, KEY);
    assert!(!rename_is_open(&h.ctx, KEY));
}

#[test]
fn a_slow_command_that_finally_renames_is_never_reported_refused() {
    let (mut h, mut f) = renaming("Alpha");
    type_text(&mut h, &mut f, "Delta");
    h.key(Key::Enter, &mut |ui| f.show(ui));
    // The main window takes 4 s to run the command.
    h.advance(4.0);
    h.settle(2, &mut |ui| f.show(ui));
    f.names[0] = "Delta".to_owned();
    h.settle(3, &mut |ui| f.show(ui));
    h.advance(12.0);
    h.settle(3, &mut |ui| f.show(ui));
    assert!(!f
        .events
        .iter()
        .any(|e| matches!(e, ListEvent::RenameRefused(..))));
    assert!(edit_of(&h).is_none());
}

#[test]
fn an_open_menu_owns_escape_and_reports_itself_open() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    h.settle(2, &mut |ui| f.show(ui));
    assert!(!menu_is_open(&h.ctx, KEY));
    right_click(&mut h, &mut f, row_pos(1));
    assert!(menu_is_open(&h.ctx, KEY));
    assert!(rename_editor_owns_escape(&h.ctx));
    h.key(Key::Escape, &mut |ui| f.show(ui));
    assert!(!menu_is_open(&h.ctx, KEY));
}

#[test]
fn a_claimed_escape_is_owned_for_one_frame() {
    let h = Harness::new();
    assert!(!rename_editor_owns_escape(&h.ctx));
    claim_escape(&h.ctx);
    assert!(rename_editor_owns_escape(&h.ctx));
}

#[test]
fn wide_samples_paint_beside_the_name_and_rows_stay_clickable() {
    let sample = RefCell::new(None::<Rect>);
    let clicked = RefCell::new(None::<usize>);
    let wide = RefCell::new(true);
    let mut show = |ui: &mut egui::Ui| {
        let sk = SketchFrame::fit(ui.max_rect(), Vec2::new(900.0, 700.0));
        let frame = Rect::from_min_size(Pos2::new(20.0, 40.0), Vec2::new(360.0, 400.0));
        let validate = |_: &str, _: &str| Ok(());
        let rows = vec![
            ListRow::style("Hidden").with_thumbnail(|_, r| *sample.borrow_mut() = Some(r)),
            ListRow::style("Center"),
        ];
        let mut mode = StyleListMode::List;
        let mut list = StyleList::new("wide", &validate);
        if *wide.borrow() {
            list = list.wide_samples();
        }
        let out = list.show(ui, &sk, frame, rows, Some(0), &mut mode);
        if let Some(i) = out.selected() {
            *clicked.borrow_mut() = Some(i);
        }
    };
    let mut h = Harness::new();
    h.settle(3, &mut show);
    let r = sample.borrow().expect("the sample is painted in List mode");
    assert!(r.width() > 2.0 * r.height(), "a wide rect: {r:?}");
    assert!(r.left() > 180.0 && r.right() < 380.0, "at the right: {r:?}");
    // The second row, one row and the item spacing further down.
    h.click(Pos2::new(60.0, r.center().y + r.height() / 0.8), &mut show);
    assert_eq!(*clicked.borrow(), Some(1));
    // Without the option, List mode paints no sample, as before.
    *wide.borrow_mut() = false;
    *sample.borrow_mut() = None;
    h.settle(2, &mut show);
    assert!(sample.borrow().is_none());
}

/// The Library Manager's three views (Chris 2026-12-05): 82 x 28, three
/// 26-wide segments with the extra height, Details' chip under its segment,
/// and a click on List picks it.
#[test]
fn the_three_view_switch_is_82_wide_and_picks_a_view() {
    let views = [
        ViewChoice::List,
        ViewChoice::Thumbnails,
        ViewChoice::Details,
    ];
    let rect = Rect::from_min_size(Pos2::new(100.0, 40.0), Vec2::new(82.0, 28.0));
    assert_eq!(
        crate::choice_toggle::icon_choice_toggle_size(3, 1.0).x,
        82.0
    );
    let segments = crate::choice_toggle::icon_choice_segments(rect, 3);
    assert!((segments[2].width() - 26.0).abs() < 1e-3);
    assert!((segments[2].height() - 24.0).abs() < 1e-3);
    let view = RefCell::new(ViewChoice::Details);
    let mut h = Harness::new();
    let mut show = |ui: &mut egui::Ui| {
        view_choice_switch_at(
            ui,
            rect,
            egui::Id::unique("three_view_test"),
            &mut view.borrow_mut(),
            &views,
        );
    };
    h.settle(2, &mut show);
    let out = h.frame(Vec::new(), &mut show);
    let blue = crate::interface_tokens::InterfaceColors::DARK.pill_active;
    assert!(out.shapes.iter().any(|c| matches!(
        &c.shape,
        egui::Shape::Rect(r) if r.rect == segments[2].expand(1.0) && r.fill == blue
    )));
    h.click(segments[0].center(), &mut show);
    assert_eq!(*view.borrow(), ViewChoice::List);
}

#[test]
fn the_footer_close_is_a_120_by_34_button() {
    let mut harness = Harness::new();
    crate::theme::apply_text_scale(&harness.ctx, crate::theme::TextScale::new(100));
    let mut size = None;
    for _ in 0..2 {
        let _ = harness.frame(Vec::new(), &mut |ui| {
            size = Some(close_button(ui).rect.size());
        });
    }
    assert_eq!(size, Some(Vec2::new(120.0, 34.0)));
}

/// The footer Close at 100% and 150% text: 120 by 34 and then 180 by 51, with
/// the 2 point outline (radius 6, then 9) painted last and inside the button.
#[test]
fn the_footer_close_scales_its_size_outline_and_radius_with_the_text() {
    for (pct, size, radius) in [
        (100_u16, Vec2::new(120.0, 34.0), 6_u8),
        (150, Vec2::new(180.0, 51.0), 9),
    ] {
        let harness = Harness::new();
        crate::theme::apply_text_scale(&harness.ctx, crate::theme::TextScale::new(pct));
        let mut rect = egui::Rect::NOTHING;
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let mut out = harness.ctx.run_ui(
                RawInput {
                    time: Some(0.1),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(400.0, 200.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    rect = close_button(ui).rect;
                },
            );
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        assert!(
            (rect.size() - size).length() < 0.1,
            "at {pct}%: the footer Close is {:?}",
            rect.size()
        );
        let outline = match shapes.last().map(|c| &c.shape) {
            Some(egui::Shape::Rect(r)) => r.clone(),
            _ => panic!("at {pct}%: the outline is not the last shape"),
        };
        assert_eq!(outline.stroke.width, 2.0, "at {pct}%: a 2 point outline");
        assert_eq!(outline.corner_radius.nw, radius, "at {pct}%: the radius");
        assert!(
            rect.contains_rect(outline.rect.shrink(1.0)),
            "at {pct}%: the outline is inside the button"
        );
    }
}

/// The Close caption sits in the middle of its button in a top-down column and
/// in a left-to-right row (in a column it used to hug the left edge).
#[test]
fn the_close_caption_is_centred_in_any_layout() {
    fn caption(shapes: &[egui::epaint::ClippedShape]) -> Option<Pos2> {
        fn find(shape: &egui::Shape) -> Option<Pos2> {
            match shape {
                egui::Shape::Text(t) if t.galley.text() == "Close" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                egui::Shape::Vec(v) => v.iter().find_map(find),
                _ => None,
            }
        }
        shapes.iter().find_map(|s| find(&s.shape))
    }
    for vertical in [true, false] {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let (mut button, mut centre) = (egui::Rect::NOTHING, None);
        for _ in 0..2 {
            let mut out = ctx.run_ui(
                RawInput {
                    time: Some(0.1),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(400.0, 200.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let mut draw = |ui: &mut egui::Ui| button = close_button(ui).rect;
                    if vertical {
                        ui.vertical(|ui| draw(ui));
                    } else {
                        ui.horizontal(|ui| draw(ui));
                    }
                },
            );
            centre = caption(&out.shapes);
            out.textures_delta.clear();
        }
        let centre = centre.expect("the caption is painted");
        assert!(
            (centre - button.center()).length() < 1.0,
            "vertical {vertical}: caption {centre:?}, button {:?}",
            button.center()
        );
    }
}

#[test]
fn the_sketch_list_takes_the_arrows_once_pressed_in_and_skips_the_placeholder() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    h.settle(2, &mut |ui| f.show(ui));
    h.key(Key::ArrowDown, &mut |ui| f.show(ui));
    assert_eq!(f.selected, None, "nobody pressed in the list yet");
    h.click(row_pos(0), &mut |ui| f.show(ui));
    assert_eq!(f.selected, Some(0));
    h.key(Key::ArrowDown, &mut |ui| f.show(ui));
    assert_eq!(f.selected, Some(1));
    h.key(Key::End, &mut |ui| f.show(ui));
    assert_eq!(f.selected, Some(2), "the ...new row is never picked");
    h.key(Key::ArrowDown, &mut |ui| f.show(ui));
    assert_eq!(f.selected, Some(2));
    h.key(Key::Home, &mut |ui| f.show(ui));
    assert_eq!(f.selected, Some(0));
    f.events.clear();
    h.key(Key::Enter, &mut |ui| f.show(ui));
    assert!(f.events.is_empty(), "Enter starts nothing: {:?}", f.events);
}

#[test]
fn a_text_box_with_the_keyboard_keeps_the_arrows() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    let mut text = "abc".to_owned();
    let mut show = |ui: &mut egui::Ui, f: &mut Fixture| {
        f.show(ui);
        let mut area = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(
            Pos2::new(500.0, 100.0),
            Vec2::new(200.0, 30.0),
        )));
        area.add(egui::TextEdit::singleline(&mut text).id(egui::Id::unique("beside")));
    };
    h.settle(2, &mut |ui| show(ui, &mut f));
    h.click(row_pos(0), &mut |ui| show(ui, &mut f));
    // The box takes the focus without a press, so the list still has the
    // last press: only the box's own claim on the keys stops the list.
    h.ctx
        .memory_mut(|m| m.request_focus(egui::Id::unique("beside")));
    h.settle(2, &mut |ui| show(ui, &mut f));
    assert!(h.ctx.memory(|m| m.has_focus(egui::Id::unique("beside"))));
    h.key(Key::ArrowDown, &mut |ui| show(ui, &mut f));
    h.key(Key::End, &mut |ui| show(ui, &mut f));
    assert_eq!(f.selected, Some(0), "the text box owns the keys");
}

#[test]
fn thumbnails_in_the_sketch_list_move_with_left_and_right() {
    let mut h = Harness::new();
    let mut f = Fixture::new();
    f.mode = StyleListMode::Thumbnails;
    h.settle(2, &mut |ui| f.show(ui));
    f.selected = Some(0);
    // A press anywhere in the list gives it the keyboard.
    h.click(Pos2::new(300.0, 300.0), &mut |ui| f.show(ui));
    f.selected = Some(0);
    h.key(Key::ArrowRight, &mut |ui| f.show(ui));
    assert_eq!(f.selected, Some(1));
    h.key(Key::ArrowLeft, &mut |ui| f.show(ui));
    assert_eq!(f.selected, Some(0));
}

// ---- Three-stop switch: List, Thumbnails, Thumbnails with Names ------------

/// The card title row's switch: 82 x 20, with its three stops in order.
fn three_stop_rect() -> Rect {
    Rect::from_min_size(Pos2::new(100.0, 40.0), three_stop_switch_size(1.0))
}

#[test]
fn the_three_stop_switch_is_20_high_and_82_wide() {
    let size = three_stop_switch_size(1.0);
    assert_eq!(size, Vec2::new(82.0, 20.0));
    assert_eq!(THREE_STOP_SWITCH_HEIGHT, 20.0);
    assert_eq!(three_stop_switch_size(2.0), Vec2::new(164.0, 40.0));
    let segments = crate::choice_toggle::icon_choice_segments(three_stop_rect(), 3);
    assert_eq!(segments.len(), 3);
    for seg in &segments {
        assert!(three_stop_rect().contains_rect(*seg));
    }
}

#[test]
fn the_three_stops_are_in_picture_order_with_their_hints() {
    assert_eq!(ThreeStop::default(), ThreeStop::List);
    assert_eq!(ThreeStop::List.hint(), "List");
    assert_eq!(ThreeStop::Thumbnails.hint(), "Thumbnails");
    assert_eq!(ThreeStop::ThumbnailsWithNames.hint(), "Thumbnails with Names");
}

#[test]
fn clicking_each_three_stop_returns_that_stop() {
    let mode = RefCell::new(ThreeStop::List);
    let rect = three_stop_rect();
    let segments = crate::choice_toggle::icon_choice_segments(rect, 3);
    let mut h = Harness::new();
    let mut show = |ui: &mut egui::Ui| {
        view_three_stop_switch_at(
            ui,
            rect,
            egui::Id::unique("three_stop_click_test"),
            &mut mode.borrow_mut(),
        );
    };
    h.settle(2, &mut show);
    h.click(segments[2].center(), &mut show);
    assert_eq!(*mode.borrow(), ThreeStop::ThumbnailsWithNames);
    h.click(segments[1].center(), &mut show);
    assert_eq!(*mode.borrow(), ThreeStop::Thumbnails);
    h.click(segments[0].center(), &mut show);
    assert_eq!(*mode.borrow(), ThreeStop::List);
}

#[test]
fn the_names_picture_paints_inside_its_stop() {
    let mode = RefCell::new(ThreeStop::ThumbnailsWithNames);
    let rect = three_stop_rect();
    let segments = crate::choice_toggle::icon_choice_segments(rect, 3);
    let mut h = Harness::new();
    let mut show = |ui: &mut egui::Ui| {
        view_three_stop_switch_at(
            ui,
            rect,
            egui::Id::unique("three_stop_paint_test"),
            &mut mode.borrow_mut(),
        );
    };
    h.settle(2, &mut show);
    let out = h.frame(Vec::new(), &mut show);
    // Two sheets (rectangles) and two lines under them, all inside stop 3.
    let inside = glyph_colors(&out, segments[2]);
    assert!(inside.len() >= 4, "names picture paints {} shapes", inside.len());
    // Stop 2's picture is a different, simpler glyph.
    let plain = glyph_colors(&out, segments[1]);
    assert!(plain.len() >= 4);
}

#[test]
fn the_existing_switches_are_unchanged() {
    // The two-stop switch keeps its 56 x 24 size and its two stops.
    assert_eq!(crate::choice_toggle::icon_choice_toggle_size(2, 1.0), Vec2::new(56.0, 24.0));
    let sk = SketchFrame::fit(
        Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0)),
        Vec2::new(900.0, 700.0),
    );
    let [list, thumbs] = view_mode_switch_rects(&sk, sk.rect(600.0, 40.0, 150.0, 20.0));
    assert!((thumbs.width() - sk.len(26.0)).abs() < 1e-3);
    assert!((list.height() - sk.len(20.0)).abs() < 1e-3);
    // The old enum keeps its two modes; the Details view keeps its hint.
    assert_eq!(ViewChoice::Details.hint(), "Details");
    assert_eq!(ViewChoice::Thumbnails.hint(), "Thumbnails");
}
