use super::*;
use egui::{Event, PointerButton, RawInput};
use std::cell::{Cell, RefCell};

const INTER: &[u8] = include_bytes!("../../assets/Inter.ttf");

struct Harness {
    ctx: egui::Context,
    frame: u32,
}

impl Harness {
    fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        Self { ctx, frame: 0 }
    }
    fn frame(&mut self, events: Vec<Event>, f: &mut dyn FnMut(&mut Ui)) -> egui::FullOutput {
        self.frame += 1;
        crate::layout_output(self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 / 60.0),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                ..Default::default()
            },
            f,
        ))
    }
    fn settle(&mut self, n: u32, f: &mut dyn FnMut(&mut Ui)) {
        for _ in 0..n {
            self.frame(Vec::new(), f);
        }
    }
    fn click(&mut self, pos: Pos2, f: &mut dyn FnMut(&mut Ui)) {
        self.frame(vec![Event::PointerMoved(pos)], f);
        for pressed in [true, false] {
            self.frame(
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                f,
            );
        }
        self.settle(2, f);
    }
    fn key(&mut self, key: Key, f: &mut dyn FnMut(&mut Ui)) {
        for pressed in [true, false] {
            self.frame(
                vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                f,
            );
        }
        self.settle(1, f);
    }
    fn type_text(&mut self, text: &str, f: &mut dyn FnMut(&mut Ui)) {
        self.frame(vec![Event::Text(text.to_owned())], f);
        self.settle(1, f);
    }
}

fn control() -> Rect {
    Rect::from_min_size(Pos2::new(40.0, 40.0), Vec2::new(240.0, 24.0))
}

fn texts(out: &egui::FullOutput) -> Vec<(String, Pos2)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, Pos2)>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Text(t) => out.push((
                t.galley.text().to_owned(),
                t.pos + t.galley.rect.center().to_vec2(),
            )),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &out.shapes {
        walk(&c.shape, &mut v);
    }
    v
}

/// Every painted text with the font family of its first section.
fn text_families(out: &egui::FullOutput) -> Vec<(String, egui::FontFamily)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::FontFamily)>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Text(t) => {
                let family = t
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|s| s.format.font_id.family.clone())
                    .unwrap_or(egui::FontFamily::Proportional);
                out.push((t.galley.text().to_owned(), family));
            }
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &out.shapes {
        walk(&c.shape, &mut v);
    }
    v
}

fn choices(n: usize) -> Vec<FontChoice> {
    let mut v = vec![FontChoice::special("inherit", "Each text's own")];
    v.push(FontChoice::face("Inter Doc", FontGroup::Document));
    v.push(FontChoice::face("Built One", FontGroup::BuiltIn));
    for i in 0..n {
        v.push(FontChoice::face(
            format!("System {i:03}"),
            FontGroup::System,
        ));
    }
    v
}

/// The filled pills in `out`: the shared search field's well, by its shape.
fn search_wells(out: &egui::FullOutput) -> Vec<Rect> {
    fn walk(shape: &egui::Shape, out: &mut Vec<Rect>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Rect(r)
                if r.fill != Color32::TRANSPARENT
                    && f32::from(r.corner_radius.nw) == (r.rect.height() / 2.0).round() =>
            {
                out.push(r.rect)
            }
            _ => {}
        }
    }
    let mut wells = Vec::new();
    for c in &out.shapes {
        walk(&c.shape, &mut wells);
    }
    wells
}

/// One picker over `n` system faces; records picks, builder calls and loads.
struct Fx {
    n: usize,
    current: String,
    picked: Vec<String>,
    built: Cell<usize>,
    loads: RefCell<Vec<String>>,
    last: Option<Rect>,
    search_in_list: bool,
}

impl Fx {
    fn new(n: usize) -> Self {
        Self {
            n,
            current: "Built One".to_owned(),
            picked: Vec::new(),
            built: Cell::new(0),
            loads: RefCell::new(Vec::new()),
            last: None,
            search_in_list: false,
        }
    }
    fn show(&mut self, ui: &mut Ui) {
        let loads = &self.loads;
        let load = |name: &str| -> Option<FontBytes> {
            loads.borrow_mut().push(name.to_owned());
            Some((std::borrow::Cow::Borrowed(INTER), 0))
        };
        let built = &self.built;
        let n = self.n;
        let out = FontPicker::new("fp", &load)
            .selected(&self.current, &self.current, Some(&self.current))
            .at_rect(control())
            .search_in_list(self.search_in_list)
            .choices(move || {
                built.set(built.get() + 1);
                choices(n)
            })
            .show(ui);
        self.last = out.popup_rect;
        if let Some(k) = out.chosen {
            self.current = k.clone();
            self.picked.push(k);
        }
    }
}

#[test]
fn rows_are_grouped_under_plain_headings_and_a_query_drops_empty_groups() {
    let c = choices(3);
    let lower: Vec<String> = c.iter().map(|c| c.label.to_lowercase()).collect();
    let rows = build_rows(&c, &lower, "", &[]);
    assert_eq!(rows[0], Row::Choice(0), "special choices first, no heading");
    assert_eq!(rows[1], Row::Heading(Some(FontGroup::Document)));
    assert!(rows.contains(&Row::Heading(Some(FontGroup::System))));
    let rows = build_rows(&c, &lower, "SYSTEM 001", &[]);
    assert_eq!(
        rows,
        vec![Row::Heading(Some(FontGroup::System)), Row::Choice(4)],
        "case-insensitive, and groups with no match lose their heading"
    );
    // Recent faces lead (only while not searching).
    let rows = build_rows(&c, &lower, "", &["System 002".to_owned()]);
    assert_eq!(rows[1], Row::Heading(None));
    assert_eq!(rows[2], Row::Choice(5));
    assert!(
        !build_rows(&c, &lower, "sys", &["System 002".to_owned()]).contains(&Row::Heading(None))
    );
}

#[test]
fn the_highlight_skips_headings_and_stops_at_the_ends() {
    let rows = vec![
        Row::Choice(0),
        Row::Heading(None),
        Row::Choice(1),
        Row::Heading(None),
        Row::Choice(2),
    ];
    assert_eq!(step(&rows, Some(0), 1), Some(2));
    assert_eq!(step(&rows, Some(2), 1), Some(4));
    assert_eq!(step(&rows, Some(4), 5), Some(4));
    assert_eq!(step(&rows, Some(2), -9), Some(0));
    assert_eq!(step(&rows, None, -1), Some(4));
}

#[test]
fn closed_it_builds_no_list_and_opening_focuses_the_search_field() {
    let mut h = Harness::new();
    let mut fx = Fx::new(5);
    h.settle(3, &mut |ui| fx.show(ui));
    assert_eq!(fx.built.get(), 0, "no list is built while closed");
    h.click(control().center(), &mut |ui| fx.show(ui));
    assert_eq!(fx.built.get(), 1, "built once on open, not every frame");
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let t = texts(&out);
    for label in [
        "Each text's own",
        "Used in this drawing",
        "Built in",
        "Installed on this computer",
    ] {
        assert!(t.iter().any(|(s, _)| s == label), "{label} missing: {t:?}");
    }
    // Typing goes straight to the search field and filters.
    h.type_text("004", &mut |ui| fx.show(ui));
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let t = texts(&out);
    assert!(t.iter().any(|(s, _)| s == "System 004"));
    assert!(!t.iter().any(|(s, _)| s == "System 003"), "{t:?}");
    // Enter picks the (only) match.
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    assert_eq!(fx.picked, vec!["System 004".to_owned()]);
    assert!(fx.last.is_none(), "closed after the pick");
    assert_eq!(recent_faces(&h.ctx), vec!["System 004".to_owned()]);
}

#[test]
fn arrows_move_the_highlight_and_escape_closes_without_picking() {
    let mut h = Harness::new();
    let mut fx = Fx::new(5);
    h.settle(2, &mut |ui| fx.show(ui));
    h.click(control().center(), &mut |ui| fx.show(ui));
    // The highlight starts on the current choice ("Built One"); down twice
    // passes the System heading.
    h.key(Key::ArrowDown, &mut |ui| fx.show(ui));
    h.key(Key::ArrowDown, &mut |ui| fx.show(ui));
    h.key(Key::Escape, &mut |ui| fx.show(ui));
    assert!(fx.picked.is_empty());
    assert!(fx.last.is_none());
    h.click(control().center(), &mut |ui| fx.show(ui));
    h.key(Key::ArrowDown, &mut |ui| fx.show(ui));
    h.key(Key::ArrowDown, &mut |ui| fx.show(ui));
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    assert_eq!(fx.picked, vec!["System 001".to_owned()]);
}

#[test]
fn clicking_a_row_picks_it() {
    let mut h = Harness::new();
    let mut fx = Fx::new(5);
    h.settle(2, &mut |ui| fx.show(ui));
    h.click(control().center(), &mut |ui| fx.show(ui));
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let at = texts(&out)
        .into_iter()
        .find(|(s, _)| s == "System 002")
        .unwrap()
        .1;
    h.click(at, &mut |ui| fx.show(ui));
    assert_eq!(fx.picked, vec!["System 002".to_owned()]);
}

#[test]
fn only_visible_rows_load_their_faces() {
    let mut h = Harness::new();
    let mut fx = Fx::new(400);
    h.settle(2, &mut |ui| fx.show(ui));
    h.click(control().center(), &mut |ui| fx.show(ui));
    h.settle(10, &mut |ui| fx.show(ui));
    let loads = fx.loads.borrow().len();
    assert!(
        loads <= 20,
        "{loads} faces loaded for a list showing about a dozen rows"
    );
    assert!(loads >= 5, "the visible rows do load ({loads})");
}

#[test]
fn the_open_box_is_opaque_and_holds_every_painted_row() {
    let mut h = Harness::new();
    let mut fx = Fx::new(30);
    h.settle(2, &mut |ui| fx.show(ui));
    h.click(control().center(), &mut |ui| fx.show(ui));
    h.settle(30, &mut |ui| fx.show(ui));
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let popup = fx.last.expect("open");
    let mut fills = Vec::new();
    for c in &out.shapes {
        if let egui::Shape::Rect(r) = &c.shape {
            if r.rect == popup {
                fills.push(r.fill);
            }
        }
    }
    assert!(fills.iter().any(|f| f.a() == 255), "{fills:?}");
    // Every row is drawn clipped to the box (rows half scrolled out are cut
    // at its edge, never drawn over what lies beneath).
    let mut rows = 0;
    for c in &out.shapes {
        if let egui::Shape::Text(t) = &c.shape {
            if t.galley.text().starts_with("System") {
                rows += 1;
                assert!(
                    popup.expand(2.0).contains_rect(c.clip_rect),
                    "{} clipped to {:?}, box {popup:?}",
                    t.galley.text(),
                    c.clip_rect
                );
            }
        }
    }
    assert!(rows > 5);
}

#[test]
fn fitted_size_shrinks_a_wide_sample_to_its_area() {
    let ctx = egui::Context::default();
    ctx.run_ui(RawInput::default(), |_| {})
        .drop_without_applying_deltas();
    let area = Vec2::new(60.0, 40.0);
    let size = fitted_size(
        &ctx,
        "A very long sample",
        egui::FontFamily::Proportional,
        40.0,
        area,
    );
    assert!(size < 40.0);
    let w = ctx.fonts_mut(|f| {
        f.layout_no_wrap(
            "A very long sample".into(),
            FontId::proportional(size),
            Color32::WHITE,
        )
        .size()
        .x
    });
    assert!(w <= area.x + 0.5, "{w} > {}", area.x);
    assert_eq!(
        fitted_size(&ctx, "Ag", egui::FontFamily::Proportional, 12.0, area),
        12.0,
        "a sample that fits keeps its size"
    );
}

#[test]
fn home_and_end_jump_to_the_first_and_last_choice() {
    let mut h = Harness::new();
    let mut fx = Fx::new(5);
    h.settle(2, &mut |ui| fx.show(ui));
    h.click(control().center(), &mut |ui| fx.show(ui));
    h.key(Key::End, &mut |ui| fx.show(ui));
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    assert_eq!(fx.picked, vec!["System 004".to_owned()]);
    h.click(control().center(), &mut |ui| fx.show(ui));
    h.key(Key::Home, &mut |ui| fx.show(ui));
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    assert_eq!(fx.picked.last().map(String::as_str), Some("inherit"));
}

#[test]
fn the_control_announces_its_label_and_current_choice() {
    let mut h = Harness::new();
    h.ctx.enable_accesskit();
    let mut fx = Fx::new(3);
    h.settle(2, &mut |ui| fx.show(ui));
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let update = out
        .platform_output
        .accesskit_update
        .expect("accesskit is on");
    let names: Vec<String> = update
        .nodes
        .iter()
        .filter_map(|(_, n)| n.label().map(str::to_owned))
        .collect();
    assert!(names.iter().any(|n| n == "Typeface"), "{names:?}");
    let values: Vec<String> = update
        .nodes
        .iter()
        .filter_map(|(_, n)| n.value().map(str::to_owned))
        .collect();
    assert!(values.iter().any(|v| v == "Built One"), "{values:?}");
}

/// The filter row is the shared search field (TASK-488.10 follow-up): with a
/// query typed and the field holding focus, the picker still reads Up, Down,
/// Page Up, Page Down, Home, End, Enter and Escape before the field does, so
/// the keys drive the list and never edit or clear the query.
#[test]
fn the_list_keys_drive_the_list_while_the_search_field_has_focus() {
    let mut h = Harness::new();
    let mut fx = Fx::new(30);
    h.settle(2, &mut |ui| fx.show(ui));
    h.click(control().center(), &mut |ui| fx.show(ui));
    h.type_text("System 0", &mut |ui| fx.show(ui));
    let focused = h.ctx.memory(|m| m.focused());
    assert!(focused.is_some(), "the search field holds focus");
    let shown = |h: &mut Harness, fx: &mut Fx| texts(&h.frame(Vec::new(), &mut |ui| fx.show(ui)));
    let t = shown(&mut h, &mut fx);
    assert!(t.iter().any(|(s, _)| s == "System 000"), "{t:?}");
    assert!(
        !t.iter().any(|(s, _)| s == "Each text's own"),
        "filtered: {t:?}"
    );

    // Each list key moves the highlight; the field keeps focus and its text.
    for key in [
        Key::ArrowDown,
        Key::ArrowUp,
        Key::PageDown,
        Key::PageUp,
        Key::End,
        Key::Home,
    ] {
        h.key(key, &mut |ui| fx.show(ui));
        assert_eq!(h.ctx.memory(|m| m.focused()), focused, "{key:?} kept focus");
        let t = shown(&mut h, &mut fx);
        assert!(
            t.iter().any(|(s, _)| s == "System 0"),
            "{key:?} left the query alone: {t:?}"
        );
        assert!(
            fx.picked.is_empty() && fx.last.is_some(),
            "{key:?} picked nothing"
        );
    }
    // Home sits on the first match; Down, Down, Page Down, Page Up, Up land
    // back on the second.
    for key in [
        Key::ArrowDown,
        Key::ArrowDown,
        Key::PageDown,
        Key::PageUp,
        Key::ArrowUp,
    ] {
        h.key(key, &mut |ui| fx.show(ui));
    }
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    assert_eq!(
        fx.picked,
        vec!["System 001".to_owned()],
        "Enter picks the highlight"
    );
    assert!(fx.last.is_none(), "closed after the pick");

    // Escape closes the list in one press (the field does not take it to
    // clear the query first), and picks nothing.
    h.click(control().center(), &mut |ui| fx.show(ui));
    h.type_text("System 01", &mut |ui| fx.show(ui));
    h.key(Key::Escape, &mut |ui| fx.show(ui));
    assert!(fx.last.is_none(), "one Escape closes the list");
    assert_eq!(fx.picked.len(), 1);
}

/// The box starts at the search row when it is inside the list: no empty
/// strip the height of the control above it (the fault TW3 point 6 saw, 24
/// points). Opening up, it ends at the search row instead.
#[test]
fn the_open_box_meets_the_search_row_above_and_below_the_control() {
    let control = Rect::from_min_size(Pos2::new(10.0, 100.0), Vec2::new(200.0, 22.0));
    // Down: the search is the first row under the control.
    let search = Rect::from_min_size(Pos2::new(10.0, 122.0), Vec2::new(200.0, 22.0));
    let full = Rect::from_min_max(control.min, Pos2::new(210.0, 260.0));
    let boxed = open_box(control, full, search, true);
    assert_eq!(boxed.top(), search.top(), "no strip above the search");
    assert_eq!(boxed.bottom(), full.bottom());
    // Up: the search is the last row above it.
    let search = Rect::from_min_size(Pos2::new(10.0, 78.0), Vec2::new(200.0, 22.0));
    let full = Rect::from_min_max(Pos2::new(10.0, 0.0), Pos2::new(210.0, 122.0));
    let boxed = open_box(control, full, search, true);
    assert_eq!(boxed.bottom(), search.bottom(), "no strip below the search");
    assert_eq!(boxed.top(), full.top());
    // With the search on the control's own row, the box keeps its height.
    let full = Rect::from_min_max(control.min, Pos2::new(210.0, 260.0));
    assert_eq!(open_box(control, full, control, false), full);
}

/// The real picker: with the search inside the list, the opened box's top is
/// the control's bottom, so the first row in it is the search.
#[test]
fn the_search_inside_the_list_leaves_no_empty_strip_in_the_real_picker() {
    let mut h = Harness::new();
    let mut fx = Fx::new(5);
    fx.search_in_list = true;
    h.settle(2, &mut |ui| fx.show(ui));
    h.click(control().center(), &mut |ui| fx.show(ui));
    h.settle(2, &mut |ui| fx.show(ui));
    let _ = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let boxed = fx.last.expect("open");
    assert!(
        (boxed.top() - control().bottom()).abs() < 0.01,
        "box {boxed:?} starts at the control's bottom {:?}",
        control().bottom()
    );
    let wells = search_wells(&h.frame(Vec::new(), &mut |ui| fx.show(ui)));
    let search = wells
        .iter()
        .find(|r| (r.width() - (320.0 - 2.0 * FIELD_INSET)).abs() < 0.01)
        .expect("the search well");
    assert!(
        (search.top() - 2.0 - boxed.top()).abs() < 0.01,
        "search {search:?} is the box's first row {boxed:?}"
    );
}

/// The filter row draws the shared search field inset 4 px across and 2 px
/// down the control's own row, so the row keeps its height and place.
#[test]
fn the_search_field_sits_inset_in_the_control_row() {
    let mut h = Harness::new();
    let mut fx = Fx::new(5);
    h.settle(2, &mut |ui| fx.show(ui));
    h.click(control().center(), &mut |ui| fx.show(ui));
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let wells = search_wells(&out);
    let want = Rect::from_min_size(control().min, Vec2::new(320.0, control().height()))
        .shrink2(Vec2::new(FIELD_INSET, 2.0));
    assert!(
        wells
            .iter()
            .any(|r| (r.min - want.min).length() < 0.01 && (r.max - want.max).length() < 0.01),
        "want {want:?}, wells {wells:?}"
    );
}

/// The search row can be drawn inside the opened list, under the control row,
/// as the approved mock shows; the field still filters where it sits.
#[test]
fn the_search_row_can_sit_inside_the_opened_list() {
    let mut h = Harness::new();
    let mut fx = Fx::new(5);
    fx.search_in_list = true;
    h.settle(2, &mut |ui| fx.show(ui));
    h.click(control().center(), &mut |ui| fx.show(ui));
    h.settle(2, &mut |ui| fx.show(ui));
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let wells = search_wells(&out);
    let want = Rect::from_min_size(
        Pos2::new(control().left() + FIELD_INSET, control().bottom() + 2.0),
        Vec2::new(320.0 - 2.0 * FIELD_INSET, control().height() - 4.0),
    );
    assert!(
        wells
            .iter()
            .any(|r| (r.min - want.min).length() < 0.01 && (r.max - want.max).length() < 0.01),
        "want {want:?}, wells {wells:?}"
    );
    h.type_text("004", &mut |ui| fx.show(ui));
    let t = texts(&h.frame(Vec::new(), &mut |ui| fx.show(ui)));
    assert!(t.iter().any(|(s, _)| s == "System 004"), "{t:?}");
    assert!(!t.iter().any(|(s, _)| s == "System 003"), "{t:?}");
}

/// Every closed control outlines itself in the one control line (a dropdown's,
/// a field's); the font picker's own border colour was fainter or absent.
#[test]
fn the_closed_picker_has_the_one_control_outline_in_every_theme() {
    use crate::setting_rows::tests::{every_theme, themed};
    for (name, palette) in every_theme() {
        let ctx = themed(&palette);
        let mut fx = Fx::new(3);
        let mut last = None;
        for frame in 0..4 {
            last = Some(crate::layout_output(ctx.run_ui(
                RawInput {
                    time: Some(f64::from(frame) / 60.0),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                    ..Default::default()
                },
                |ui| fx.show(ui),
            )));
        }
        let want = {
            let mut line = None;
            let _ = ctx.run_ui(RawInput::default(), |ui| {
                line = Some(crate::sketch::control_line(ui))
            });
            line.unwrap()
        };
        fn outlines(shape: &egui::Shape, rect: Rect, found: &mut Vec<egui::Color32>) {
            match shape {
                egui::Shape::Vec(v) => v.iter().for_each(|s| outlines(s, rect, found)),
                egui::Shape::Rect(r) if r.rect == rect && r.stroke.width == 1.0 => {
                    found.push(r.stroke.color)
                }
                _ => {}
            }
        }
        let mut found = Vec::new();
        for s in &last.unwrap().shapes {
            outlines(&s.shape, control(), &mut found);
        }
        assert_eq!(
            found.last().copied(),
            Some(want),
            "{name}: the outline colour"
        );
    }
}

/// Allocated in the layout, the closed picker is as tall as every other row
/// control (a field, a dropdown, a row button).
#[test]
fn the_closed_picker_is_one_row_control_tall() {
    for percent in [100_u16, 150] {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
        let load = |_: &str| -> Option<FontBytes> { None };
        let (mut height, mut want) = (0.0, 0.0);
        for frame in 0..3 {
            let _ = crate::layout_output(ctx.run_ui(
                RawInput {
                    time: Some(f64::from(frame) / 60.0),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                    ..Default::default()
                },
                |ui| {
                    let out = FontPicker::new("fp", &load)
                        .selected("a", "A", None)
                        .width(200.0)
                        .choices(|| choices(1))
                        .show(ui);
                    height = out.response.rect.height();
                    want =
                        crate::spacing::row_control_height(ui, &crate::spacing::row_text_font(ui));
                },
            ));
        }
        assert_eq!(height, want, "{percent}%");
    }
}

/// K1: a face's own name is drawn in that face only when the face is bound in
/// this context and can write every letter of the name; a symbol face (whose
/// name holds a character it lacks) and a face that was never loaded fall back
/// to the interface font. The requested size is kept.
#[test]
fn a_name_is_drawn_in_its_own_face_only_when_it_can_write_it() {
    let mut h = Harness::new();
    h.settle(3, &mut |ui| {
        let load = |_: &str| -> Option<FontBytes> { Some((std::borrow::Cow::Borrowed(INTER), 0)) };
        let _ = runtime_fonts::face(ui.ctx(), "Inter", load);
        let _ = runtime_fonts::face(ui.ctx(), "Symbols \u{6f22}", load);
    });
    let (mut text, mut symbol, mut missing) = (None, None, None);
    h.frame(Vec::new(), &mut |ui| {
        text = Some(runtime_fonts::name_in_own_face(ui.ctx(), "Inter", 14.0));
        symbol = Some(runtime_fonts::name_in_own_face(
            ui.ctx(),
            "Symbols \u{6f22}",
            14.0,
        ));
        missing = Some(runtime_fonts::name_in_own_face(ui.ctx(), "Nowhere", 14.0));
    });
    let text = text.unwrap();
    assert_eq!(text.family, egui::FontFamily::Name("Inter".into()));
    assert_eq!(text.size, 14.0);
    assert_eq!(
        symbol.unwrap().family,
        egui::FontFamily::Proportional,
        "a face that cannot write its name"
    );
    assert_eq!(
        missing.unwrap().family,
        egui::FontFamily::Proportional,
        "a face not bound here"
    );
}

/// K2: `labels_in_own_face` draws each row's name in the face it names, and
/// only when that face is usable and can write the name; off (the default),
/// rows keep the caller's font.
#[test]
fn row_labels_can_be_drawn_in_their_own_faces() {
    let load = |name: &str| -> Option<FontBytes> {
        (name == "Inter").then(|| (std::borrow::Cow::Borrowed(INTER), 0))
    };
    let mono = FontId::monospace(14.0);
    let choices = || {
        vec![
            FontChoice::face("Inter", FontGroup::System),
            FontChoice::face("Nowhere", FontGroup::System),
        ]
    };
    // Off (the default): the row's name stays in the caller's font.
    let mut h = Harness::new();
    let mut plain = |ui: &mut Ui| {
        let _ = FontPicker::new("fp-plain", &load)
            .selected("Inter", "Current", Some("Inter"))
            .at_rect(control())
            .font(mono.clone())
            .choices(choices)
            .show(ui);
    };
    h.settle(2, &mut plain);
    h.click(control().center(), &mut plain);
    h.settle(6, &mut plain);
    let t = text_families(&h.frame(Vec::new(), &mut plain));
    assert!(
        t.iter()
            .any(|(s, f)| s == "Inter" && *f == egui::FontFamily::Monospace),
        "{t:?}"
    );

    // On: the name is drawn in its face; a face that cannot be loaded falls
    // back to the interface font.
    let mut h = Harness::new();
    let mut own = |ui: &mut Ui| {
        let _ = FontPicker::new("fp-own", &load)
            .selected("Inter", "Current", Some("Inter"))
            .at_rect(control())
            .font(mono.clone())
            .labels_in_own_face(true)
            .choices(choices)
            .show(ui);
    };
    h.settle(2, &mut own);
    h.click(control().center(), &mut own);
    h.settle(6, &mut own);
    let t = text_families(&h.frame(Vec::new(), &mut own));
    let family = |name: &str| t.iter().find(|(s, _)| s == name).map(|(_, f)| f.clone());
    assert_eq!(
        family("Inter"),
        Some(egui::FontFamily::Name("Inter".into())),
        "{t:?}"
    );
    assert_eq!(
        family("Nowhere"),
        Some(egui::FontFamily::Proportional),
        "{t:?}"
    );
}

/// K3: the wheel scrolls the open list, and its bar is the solid one:
/// always drawn, 7.5 wide, in the theme's grip ink.
#[test]
fn the_open_list_scrolls_with_the_wheel_and_has_the_solid_bar() {
    let mut h = Harness::new();
    let mut fx = Fx::new(60);
    h.settle(2, &mut |ui| fx.show(ui));
    h.click(control().center(), &mut |ui| fx.show(ui));
    h.settle(4, &mut |ui| fx.show(ui));
    // The pointer over the list, so the wheel goes to it.
    h.frame(
        vec![Event::PointerMoved(
            control().center() + Vec2::new(0.0, 80.0),
        )],
        &mut |ui| fx.show(ui),
    );
    let row_y = |h: &mut Harness, fx: &mut Fx| {
        texts(&h.frame(Vec::new(), &mut |ui| fx.show(ui)))
            .into_iter()
            .find(|(s, _)| s == "System 005")
            .map(|(_, p)| p.y)
    };
    let before = row_y(&mut h, &mut fx).expect("row 5 visible");
    h.frame(
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: Vec2::new(0.0, -1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        }],
        &mut |ui| fx.show(ui),
    );
    h.settle(8, &mut |ui| fx.show(ui));
    let after = row_y(&mut h, &mut fx).expect("row 5 still visible");
    assert!(
        after < before - 10.0,
        "the wheel moved the list: {before} -> {after}"
    );

    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let popup = fx.last.expect("open");
    let mut fills = Vec::new();
    fn walk(shape: &egui::Shape, out: &mut Vec<(Rect, Color32)>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Rect(r) if r.fill != Color32::TRANSPARENT => out.push((r.rect, r.fill)),
            _ => {}
        }
    }
    for c in &out.shapes {
        walk(&c.shape, &mut fills);
    }
    // Solid: an always-drawn, opaque bar the full width (a floating bar is a
    // sliver and only shows its background while hovered).
    let bar = fills
        .iter()
        .find(|(r, f)| {
            f.a() == 255
                && r.width() >= 7.0
                && r.width() <= 8.5
                && (r.right() - popup.right()).abs() < 0.5
        })
        .map(|(r, _)| *r)
        .unwrap_or_else(|| panic!("no solid bar: {fills:?}"));
    assert!(
        fills
            .iter()
            .any(|(r, f)| f.a() == 255 && *r != bar && bar.contains_rect(*r)),
        "no handle inside the bar: {fills:?}"
    );
}

/// K4: a row whose name had to be shortened carries the full name as its
/// hover hint, through the shared hint switch (nothing while hints are off).
#[test]
fn a_truncated_row_carries_the_full_label_as_its_hint() {
    let long = "A very long face name that will not fit in a row";
    let mut h = Harness::new();
    let mut show = |ui: &mut Ui| {
        let load = |_: &str| -> Option<FontBytes> { Some((std::borrow::Cow::Borrowed(INTER), 0)) };
        let _ = FontPicker::new("fp-hint", &load)
            .at_rect(control())
            .choices(|| vec![FontChoice::face(long, FontGroup::System)])
            .show(ui);
    };
    h.settle(2, &mut show);
    h.click(control().center(), &mut show);
    h.settle(2, &mut show);
    let row_y = texts(&h.frame(Vec::new(), &mut show))
        .into_iter()
        .find(|(s, _)| s.starts_with("A very long"))
        .map(|(_, p)| p.y)
        .expect("the row is drawn");
    h.frame(
        vec![Event::PointerMoved(Pos2::new(100.0, row_y))],
        &mut show,
    );
    crate::tooltips::set_enabled(&h.ctx, false);
    h.settle(45, &mut show);
    let t = texts(&h.frame(Vec::new(), &mut show));
    assert!(!t.iter().any(|(s, _)| s == long), "hints off: {t:?}");
    crate::tooltips::set_enabled(&h.ctx, true);
    h.frame(
        vec![Event::PointerMoved(Pos2::new(101.0, row_y))],
        &mut show,
    );
    h.settle(45, &mut show);
    let t = texts(&h.frame(Vec::new(), &mut show));
    assert!(t.iter().any(|(s, _)| s == long), "hints on: {t:?}");
}

/// K5: the More row is listed last, under no heading of its own.
#[test]
fn more_is_listed_last_without_a_heading() {
    let mut c = choices(2);
    c.push(FontChoice {
        key: "more".to_owned(),
        label: "More typefaces...".to_owned(),
        face: None,
        group: FontGroup::More,
    });
    let lower: Vec<String> = c.iter().map(|c| c.label.to_lowercase()).collect();
    let rows = build_rows(&c, &lower, "", &[]);
    assert_eq!(rows.last(), Some(&Row::Choice(c.len() - 1)));
    assert_eq!(FontGroup::More.heading(), None);
    assert!(
        !rows
            .iter()
            .any(|r| *r == Row::Heading(Some(FontGroup::More))),
        "{rows:?}"
    );
    let n = rows.len();
    assert!(
        matches!(rows[n - 2], Row::Choice(i) if c[i].group == FontGroup::System),
        "{rows:?}"
    );
}

/// K5: the separator line is painted above the More row, inside the list.
#[test]
fn the_more_row_is_drawn_after_a_separator_line() {
    let mut h = Harness::new();
    let mut show = |ui: &mut Ui| {
        let load = |_: &str| -> Option<FontBytes> { Some((std::borrow::Cow::Borrowed(INTER), 0)) };
        let _ = FontPicker::new("fp-more", &load)
            .at_rect(control())
            .choices(|| {
                vec![
                    FontChoice::face("Inter", FontGroup::System),
                    FontChoice {
                        key: "more".to_owned(),
                        label: "More typefaces...".to_owned(),
                        face: None,
                        group: FontGroup::More,
                    },
                ]
            })
            .show(ui);
    };
    h.settle(2, &mut show);
    h.click(control().center(), &mut show);
    h.settle(4, &mut show);
    let out = h.frame(Vec::new(), &mut show);
    let rows: Vec<(String, Pos2)> = texts(&out)
        .into_iter()
        .filter(|(_, p)| p.y > control().bottom())
        .collect();
    let y_of = |name: &str| rows.iter().find(|(s, _)| s == name).map(|(_, p)| p.y);
    let more = y_of("More typefaces...").expect("the More row");
    let inter = y_of("Inter").expect("the face row");
    assert!(more > inter, "More is the last row: {rows:?}");
    let mut lines = Vec::new();
    fn walk(shape: &egui::Shape, out: &mut Vec<[Pos2; 2]>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::LineSegment { points, .. } => out.push(*points),
            _ => {}
        }
    }
    for c in &out.shapes {
        walk(&c.shape, &mut lines);
    }
    assert!(
        lines.iter().any(|[a, b]| {
            (a.y - b.y).abs() < 0.01
                && a.y < more
                && a.y > more - 30.0
                && a.x.min(b.x) >= control().left() - 2.0
        }),
        "no separator above More: {lines:?} (More at y {more})"
    );
}
