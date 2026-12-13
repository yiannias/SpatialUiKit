use super::*;
use egui::{PointerButton, RawInput};

/// A headless egui frame loop: feeds pointer and key events frame by frame.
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
    fn frame(&mut self, events: Vec<Event>, ui_fn: &mut dyn FnMut(&mut Ui)) -> egui::FullOutput {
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
    fn settle(&mut self, n: u32, ui_fn: &mut dyn FnMut(&mut Ui)) {
        for _ in 0..n {
            self.frame(Vec::new(), ui_fn);
        }
    }
    fn click(&mut self, pos: Pos2, ui_fn: &mut dyn FnMut(&mut Ui)) {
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
    fn key(&mut self, key: Key, ui_fn: &mut dyn FnMut(&mut Ui)) {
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

const NAMES: [&str; 4] = ["Solid", "Hatch", "Gradient", "None"];

fn control_at(y: f32) -> Rect {
    Rect::from_min_size(Pos2::new(40.0, y), Vec2::new(200.0, 28.0))
}

/// Shared fixture: one list dropdown at a fixed rect, selection kept in `value`.
struct Fx {
    value: usize,
    picked: Vec<usize>,
    last: Option<DropdownResponse>,
    control: Rect,
    options: Vec<&'static str>,
}

impl Fx {
    fn new(control: Rect) -> Self {
        Self {
            value: 1,
            picked: Vec::new(),
            last: None,
            control,
            options: NAMES.to_vec(),
        }
    }
    fn show(&mut self, ui: &mut Ui) {
        let out = Dropdown::new("dd")
            .options(self.options.clone())
            .selected(if self.options.is_empty() {
                None
            } else {
                Some(self.value)
            })
            .at_rect(self.control)
            .show(ui);
        if let Some(i) = out.chosen {
            self.picked.push(i);
            self.value = i;
        }
        self.last = Some(out);
    }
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

fn text_pos(out: &egui::FullOutput, label: &str) -> Pos2 {
    texts(out)
        .into_iter()
        .rev()
        .find(|(t, _)| t == label)
        .unwrap_or_else(|| panic!("{label:?} not painted"))
        .1
}

fn open(h: &mut Harness, fx: &mut Fx) {
    h.settle(3, &mut |ui| fx.show(ui));
    let c = fx.control.center();
    h.click(c, &mut |ui| fx.show(ui));
}

const MIN_BELOW: f32 = 150.0;

#[test]
fn direction_is_down_when_it_fits_below_even_if_more_room_above() {
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 1000.0));
    let control = Rect::from_min_size(Pos2::new(10.0, 600.0), Vec2::new(100.0, 30.0));
    let p = choose_direction(control, 200.0, bounds, MIN_BELOW);
    assert_eq!(p.direction, Direction::Down);
    assert_eq!(p.height, 200.0);
}

#[test]
fn direction_shrinks_and_scrolls_down_while_about_four_rows_fit_below() {
    // 180 below the control's top: not the whole 400, but more than four rows.
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 700.0));
    let control = Rect::from_min_size(Pos2::new(10.0, 520.0), Vec2::new(100.0, 30.0));
    let p = choose_direction(control, 400.0, bounds, MIN_BELOW);
    assert_eq!(
        p.direction,
        Direction::Down,
        "not flipped by the window edge"
    );
    assert_eq!(p.height, 180.0);
}

#[test]
fn direction_flips_up_only_when_fewer_than_four_rows_fit_below_and_above_has_more() {
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 700.0));
    let control = Rect::from_min_size(Pos2::new(10.0, 620.0), Vec2::new(100.0, 30.0));
    let p = choose_direction(control, 200.0, bounds, MIN_BELOW);
    assert_eq!(p.direction, Direction::Up);
    assert_eq!(p.height, 200.0);
    // Less room above than below: stays down however little there is.
    let control = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(100.0, 30.0));
    let tiny = Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 120.0));
    assert_eq!(
        choose_direction(control, 200.0, tiny, MIN_BELOW).direction,
        Direction::Down
    );
}

#[test]
fn a_taller_monitor_rect_keeps_the_list_down_where_a_window_rect_flips_it() {
    let control = Rect::from_min_size(Pos2::new(10.0, 300.0), Vec2::new(100.0, 30.0));
    let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 400.0));
    let monitor = Rect::from_min_size(Pos2::new(-100.0, -100.0), Vec2::new(1920.0, 1080.0));
    assert_eq!(
        choose_direction(control, 250.0, window, MIN_BELOW).direction,
        Direction::Up
    );
    assert_eq!(
        choose_direction(control, 250.0, monitor, MIN_BELOW).direction,
        Direction::Down
    );
}

#[test]
fn direction_scrolls_on_the_roomier_side_when_neither_fits() {
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 300.0));
    let control = Rect::from_min_size(Pos2::new(10.0, 100.0), Vec2::new(100.0, 30.0));
    let p = choose_direction(control, 900.0, bounds, MIN_BELOW);
    assert_eq!(p.direction, Direction::Down);
    assert_eq!(p.height, 200.0, "from the control's top to the bottom edge");
    let control = Rect::from_min_size(Pos2::new(10.0, 200.0), Vec2::new(100.0, 30.0));
    let p = choose_direction(control, 900.0, bounds, MIN_BELOW);
    assert_eq!(p.direction, Direction::Up);
    assert_eq!(p.height, 230.0, "from the top edge to the control's bottom");
}

#[test]
fn rounding_touches_only_the_outer_edges() {
    let r = row_rounding(5, true, false);
    assert_eq!((r.nw, r.ne, r.sw, r.se), (5, 5, 0, 0));
    let r = row_rounding(5, false, true);
    assert_eq!((r.nw, r.ne, r.sw, r.se), (0, 0, 5, 5));
}

#[test]
fn type_ahead_wraps_and_ignores_case() {
    let t = ["Alpha", "beta", "Bravo", "Charlie"];
    assert_eq!(type_ahead(&t, None, 'b'), Some(1));
    assert_eq!(type_ahead(&t, Some(1), 'B'), Some(2));
    assert_eq!(type_ahead(&t, Some(2), 'b'), Some(1));
    assert_eq!(type_ahead(&t, Some(0), 'z'), None);
}

#[test]
fn closed_dropdown_shows_the_current_value_and_no_list() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    h.settle(3, &mut |ui| fx.show(ui));
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let t: Vec<String> = texts(&out).into_iter().map(|(t, _)| t).collect();
    assert_eq!(t, vec!["Hatch".to_owned()], "only the current value: {t:?}");
    assert!(fx.last.as_ref().unwrap().popup_rect.is_none());
}

#[test]
fn open_box_is_one_box_that_starts_at_the_control_with_the_current_on_top() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    open(&mut h, &mut fx);
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let last = fx.last.as_ref().unwrap();
    let boxr = last.popup_rect.expect("open");
    assert_eq!(boxr.left(), fx.control.left(), "edges line up");
    assert_eq!(boxr.right(), fx.control.right(), "same width");
    assert_eq!(
        boxr.top(),
        fx.control.top(),
        "no gap: the box begins at the control"
    );
    // The current option is the first row, in the control's own rectangle.
    let cur = text_pos(&out, "Hatch");
    assert!(
        fx.control.contains(cur),
        "current sits in the control row: {cur:?}"
    );
    // Remaining options follow in their original order, below it.
    let ys: Vec<f32> = ["Solid", "Gradient", "None"]
        .iter()
        .map(|l| text_pos(&out, l).y)
        .collect();
    assert!(
        cur.y < ys[0] && ys[0] < ys[1] && ys[1] < ys[2],
        "{cur:?} {ys:?}"
    );
    assert!(ys[0] > fx.control.bottom(), "list is under the control row");
    assert_eq!(last.direction, Some(Direction::Down));
    // Hatch is not painted a second time as a list row.
    assert_eq!(
        texts(&out).iter().filter(|(t, _)| t == "Hatch").count(),
        2,
        "once for the closed face under the box, once for the box's own top row"
    );
}

#[test]
fn clicking_a_row_selects_and_emits_once_and_closes() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    open(&mut h, &mut fx);
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let at = text_pos(&out, "Gradient");
    h.click(at, &mut |ui| fx.show(ui));
    assert_eq!(fx.picked, vec![2]);
    assert_eq!(fx.value, 2);
    assert!(fx.last.as_ref().unwrap().popup_rect.is_none(), "closed");
}

#[test]
fn clicking_the_current_row_closes_without_emitting() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    open(&mut h, &mut fx);
    assert!(fx.last.as_ref().unwrap().popup_rect.is_some());
    h.click(fx.control.center(), &mut |ui| fx.show(ui));
    assert!(fx.picked.is_empty());
    assert!(fx.last.as_ref().unwrap().popup_rect.is_none());
}

#[test]
fn click_outside_and_escape_close() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    open(&mut h, &mut fx);
    h.click(Pos2::new(700.0, 500.0), &mut |ui| fx.show(ui));
    assert!(
        fx.last.as_ref().unwrap().popup_rect.is_none(),
        "outside click"
    );
    assert!(fx.picked.is_empty());
    h.click(fx.control.center(), &mut |ui| fx.show(ui));
    assert!(fx.last.as_ref().unwrap().popup_rect.is_some(), "reopened");
    h.key(Key::Escape, &mut |ui| fx.show(ui));
    assert!(fx.last.as_ref().unwrap().popup_rect.is_none(), "Esc");
    assert!(fx.picked.is_empty());
}

#[test]
fn keyboard_tab_enter_arrows_enter_picks() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    h.settle(3, &mut |ui| fx.show(ui));
    h.key(Key::Tab, &mut |ui| fx.show(ui));
    assert!(
        fx.last.as_ref().unwrap().response.has_focus(),
        "Tab focuses"
    );
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    assert!(
        fx.last.as_ref().unwrap().popup_rect.is_some(),
        "Enter opens"
    );
    // The cursor starts on the current row (Hatch); two steps down: Solid, Gradient.
    h.key(Key::ArrowDown, &mut |ui| fx.show(ui));
    h.key(Key::ArrowDown, &mut |ui| fx.show(ui));
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    assert_eq!(fx.picked, vec![2], "Gradient");
    assert!(fx.last.as_ref().unwrap().popup_rect.is_none());
}

#[test]
fn keyboard_type_ahead_jumps_to_the_matching_option() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    h.settle(3, &mut |ui| fx.show(ui));
    h.key(Key::Tab, &mut |ui| fx.show(ui));
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    h.frame(vec![Event::Text("n".into())], &mut |ui| fx.show(ui));
    h.settle(1, &mut |ui| fx.show(ui));
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    assert_eq!(fx.picked, vec![3], "None");
}

#[test]
fn list_flips_up_only_when_the_window_has_no_room_below_keeping_reading_order() {
    let mut h = Harness::new();
    // Screen is 700 high; 4 rows do not fit below a control at y=640.
    let mut fx = Fx::new(control_at(640.0));
    open(&mut h, &mut fx);
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let last = fx.last.as_ref().unwrap();
    assert_eq!(last.direction, Some(Direction::Up));
    let boxr = last.popup_rect.unwrap();
    assert_eq!(
        boxr.bottom(),
        fx.control.bottom(),
        "box ends at the control"
    );
    assert!(boxr.top() >= 0.0);
    let cur = text_pos(&out, "Hatch");
    assert!(fx.control.contains(cur), "current stays in the control row");
    // Reading order, the same as a list that opens down.
    assert!(text_pos(&out, "Solid").y < text_pos(&out, "Gradient").y);
    assert!(text_pos(&out, "Gradient").y < text_pos(&out, "None").y);
    assert!(
        text_pos(&out, "None").y < cur.y,
        "the current row is the bottom row"
    );
    // Arrow Up from the current row moves to the option right above it.
    h.key(Key::ArrowUp, &mut |ui| fx.show(ui));
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    assert_eq!(
        fx.picked,
        vec![3],
        "None, the last option, sits above the control"
    );
}

#[test]
fn explicit_bounds_decide_the_direction() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(300.0));
    h.settle(3, &mut |ui| fx.show(ui));
    let tall = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 2000.0));
    let short = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 330.0));
    let dir = std::cell::Cell::new(None);
    let show = |ui: &mut Ui, b: Rect| {
        let out = Dropdown::new("b")
            .options(NAMES)
            .selected(Some(0))
            .at_rect(control_at(300.0))
            .bounds(b)
            .show(ui);
        dir.set(out.direction);
    };
    h.click(control_at(300.0).center(), &mut |ui| show(ui, tall));
    h.settle(1, &mut |ui| show(ui, tall));
    assert_eq!(dir.get(), Some(Direction::Down));
    h.settle(1, &mut |ui| show(ui, short));
    assert_eq!(dir.get(), Some(Direction::Up));
}

#[test]
fn empty_list_shows_a_message_and_emits_nothing() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    fx.options.clear();
    open(&mut h, &mut fx);
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    assert!(texts(&out).iter().any(|(t, _)| t == "No options"));
    assert!(fx.picked.is_empty());
}

#[test]
fn long_lists_scroll_after_ten_rows_and_still_open_down_where_ten_rows_fit() {
    let mut h = Harness::new();
    let many: Vec<String> = (0..60).map(|i| format!("Option {i}")).collect();
    let seen = std::cell::Cell::new((None, None));
    let mut show = |ui: &mut Ui| {
        let out = Dropdown::new("long")
            .options(many.clone())
            .selected(Some(0))
            .at_rect(control_at(300.0))
            .show(ui);
        seen.set((out.popup_rect.map(|r| r.height()), out.direction));
    };
    h.settle(3, &mut show);
    h.click(control_at(300.0).center(), &mut show);
    h.settle(1, &mut show);
    let (height, dir) = seen.get();
    // Control row + ten rows + the bottom margin, not sixty rows.
    assert!(height.unwrap() < 28.0 + 11.0 * 30.0, "{height:?}");
    assert_eq!(
        dir,
        Some(Direction::Down),
        "ten rows fit below, so it stays down"
    );
}

#[test]
fn a_list_that_fits_nowhere_scrolls_within_the_roomier_side() {
    let mut h = Harness::new();
    let many: Vec<String> = (0..60).map(|i| format!("Option {i}")).collect();
    let seen = std::cell::Cell::new(None);
    let mut show = |ui: &mut Ui| {
        let out = Dropdown::new("long2")
            .options(many.clone())
            .selected(Some(0))
            .max_popup_height(2000.0)
            .at_rect(control_at(100.0))
            .show(ui);
        seen.set(out.popup_rect.map(|r| r.height()));
    };
    h.settle(3, &mut show);
    h.click(control_at(100.0).center(), &mut show);
    h.settle(1, &mut show);
    assert!(
        seen.get().unwrap() <= 700.0 - 100.0 + 0.5,
        "{:?}",
        seen.get()
    );
}

#[test]
fn twenty_item_list_in_short_space_scrolls_to_and_chooses_its_last_item() {
    let mut h = Harness::new();
    let options: Vec<String> = (0..20).map(|i| format!("Scale {i}")).collect();
    let control = Rect::from_min_size(Pos2::new(40.0, 150.0), Vec2::new(200.0, 28.0));
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 180.0));
    let picked = std::cell::Cell::new(None);
    let mut show = |ui: &mut Ui| {
        let out = Dropdown::new("short_twenty")
            .options(options.clone())
            .selected(None)
            .at_rect(control)
            .bounds(bounds)
            .show(ui);
        if out.chosen.is_some() {
            picked.set(out.chosen);
        }
    };

    h.settle(3, &mut show);
    h.click(control.center(), &mut show);
    h.settle(1, &mut show);
    h.key(Key::End, &mut show);
    let out = h.frame(Vec::new(), &mut show);
    assert!(
        texts(&out).iter().any(|(label, _)| label == "Scale 19"),
        "keyboard navigation scrolls the last choice into the short popup"
    );
    h.key(Key::Enter, &mut show);
    assert_eq!(picked.get(), Some(19));
}

#[test]
fn selected_item_is_visible_when_a_long_list_opens_upward() {
    let mut h = Harness::new();
    let options: Vec<String> = (0..20).map(|i| format!("Scale {i}")).collect();
    let control = Rect::from_min_size(Pos2::new(40.0, 150.0), Vec2::new(200.0, 28.0));
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 180.0));
    let popup = std::cell::Cell::new(None);
    let mut show = |ui: &mut Ui| {
        let out = Dropdown::new("selected_upward")
            .options(options.clone())
            .selected(Some(19))
            .at_rect(control)
            .bounds(bounds)
            .show(ui);
        popup.set(out.popup_rect);
    };

    h.settle(3, &mut show);
    h.click(control.center(), &mut show);
    let out = h.frame(Vec::new(), &mut show);

    let selected = text_pos(&out, "Scale 19");
    assert!(
        control.contains(selected),
        "selected choice stays visible in the control row"
    );
    let popup = popup.get().expect("list is open");
    assert!(popup.top() >= bounds.top() && popup.bottom() <= bounds.bottom());
}

#[test]
fn grid_layout_emits_the_clicked_tile_and_highlights_the_current() {
    let mut h = Harness::new();
    let picked = std::cell::RefCell::new(Vec::new());
    let thumbs = std::cell::RefCell::new(Vec::new());
    let mut show = |ui: &mut Ui| {
        let mut d = Dropdown::new("grid")
            .selected_text("Type: Brick")
            .selected(Some(1))
            .at_rect(control_at(40.0))
            .grid(3, Vec2::new(80.0, 64.0));
        for name in ["Default", "Brick", "Concrete", "Stone"] {
            let thumbs = &thumbs;
            d = d.option(DropdownOption::new(name).with_thumb(move |_ui, r| {
                thumbs.borrow_mut().push((name, r));
            }));
        }
        if let Some(i) = d.show(ui).chosen {
            picked.borrow_mut().push(i);
        }
    };
    h.settle(3, &mut show);
    h.click(control_at(40.0).center(), &mut show);
    thumbs.borrow_mut().clear();
    h.settle(1, &mut show);
    let t = thumbs.borrow().clone();
    let r = |n: &str| t.iter().rev().find(|(x, _)| *x == n).unwrap().1;
    assert_eq!(
        r("Default").width(),
        80.0 - 6.0,
        "thumbnail fills the tile width less its inset"
    );
    assert!(
        r("Brick").left() > r("Default").left(),
        "same row, next column"
    );
    assert_eq!(r("Brick").top(), r("Default").top());
    assert!(
        r("Stone").top() > r("Default").top(),
        "fourth tile wraps to row two"
    );
    assert!(
        r("Default").top() > control_at(40.0).bottom(),
        "tiles are under the control row"
    );
    h.click(r("Concrete").center(), &mut show);
    assert_eq!(*picked.borrow(), vec![2]);
}

#[test]
fn grid_keyboard_moves_by_column_and_row() {
    let mut h = Harness::new();
    let picked = std::cell::RefCell::new(Vec::new());
    let mut show = |ui: &mut Ui| {
        let out = Dropdown::new("grid")
            .options(["a", "b", "c", "d"])
            .selected(Some(0))
            .at_rect(control_at(40.0))
            .grid(2, Vec2::new(60.0, 40.0))
            .show(ui);
        if let Some(i) = out.chosen {
            picked.borrow_mut().push(i);
        }
    };
    h.settle(3, &mut show);
    h.key(Key::Tab, &mut show);
    h.key(Key::Enter, &mut show);
    h.key(Key::ArrowDown, &mut show); // no cursor yet -> first tile (a)
    h.key(Key::ArrowDown, &mut show); // a -> c
    h.key(Key::ArrowRight, &mut show); // c -> d
    h.key(Key::Enter, &mut show);
    assert_eq!(*picked.borrow(), vec![3]);
}

#[test]
fn control_and_rows_announce_themselves_to_accessibility() {
    let mut h = Harness::new();
    h.ctx.enable_accesskit();
    let mut fx = Fx::new(control_at(40.0));
    open(&mut h, &mut fx);
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let update = out.platform_output.accesskit_update.expect("accesskit on");
    let labelled: Vec<(egui::accesskit::Role, String)> = update
        .nodes
        .iter()
        .filter_map(|(_, n)| n.label().map(|l| (n.role(), l.to_owned())))
        .collect();
    assert!(
        labelled
            .iter()
            .any(|(r, l)| *r == egui::accesskit::Role::ComboBox && l == "Hatch"),
        "{labelled:?}"
    );
    for name in ["Solid", "Gradient", "None"] {
        assert!(
            labelled.iter().any(|(_, l)| l == name),
            "row {name}: {labelled:?}"
        );
    }
}

#[test]
fn style_derives_monochrome_colours_from_visuals_and_palette() {
    let v = egui::Visuals::dark();
    let s = DropdownStyle::from_visuals(&v);
    assert_ne!(s.selected_fill, s.box_fill, "current is distinguishable");
    assert_ne!(s.hover_fill, s.selected_fill);
    for c in [s.selected_fill, s.hover_fill] {
        // grey: channels within a few steps of each other
        let [r, g, b, _] = c.to_array();
        assert!(r.abs_diff(g) < 12 && g.abs_diff(b) < 12, "{c:?}");
    }
    let p = ThemePalette::dark();
    let s2 = DropdownStyle::from_palette(&p, &v);
    assert_eq!(s2.box_fill, p.surface.background.color32().unwrap());
    assert_eq!(s2.border, p.control.cap_border.color32().unwrap());
}

/// SDB TASK-384: the dark well look now comes from the interface tokens;
/// the built-in dark tokens give exactly the old hard-coded values.
#[test]
fn dark_well_style_from_the_default_tokens_is_unchanged() {
    let v = egui::Visuals::dark();
    let s = DropdownStyle::from_visuals(&v);
    assert_eq!(s.control_fill, Color32::from_rgb(0x14, 0x14, 0x18));
    assert_eq!(s.control_fill_hovered, Color32::from_rgb(0x1A, 0x1A, 0x1F));
    assert_eq!(s.border_strong, Color32::from_white_alpha(36));
    assert_eq!(s.text, Color32::from_rgb(0xDC, 0xDC, 0xE0));
    let d = crate::interface_tokens::InterfaceColors::dark_default();
    assert_eq!(DropdownStyle::from_visuals_with(&v, Some(&d)), s);
    let light = egui::Visuals::light();
    assert_eq!(
        DropdownStyle::from_visuals(&light),
        DropdownStyle::from_visuals_with(&light, None)
    );
}

/// Every filled rect in the frame, in paint order, with its layer.
fn filled_rects(out: &egui::FullOutput) -> Vec<(Rect, Color32)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(Rect, Color32)>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Rect(r) => out.push((r.rect, r.fill)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &out.shapes {
        walk(&c.shape, &mut v);
    }
    v
}

/// Regression (Text Style Manager, 2026-10-19): a dropdown inside a row whose
/// local visuals make widget chrome transparent -- how SDB's managers embed a
/// `DragValue` in a field frame -- drew its open list with a transparent box, so
/// the rows beneath showed through. The list must paint an opaque box under
/// its rows, and the closed control keeps its theme fill, wherever it sits.
#[test]
fn the_open_list_has_an_opaque_box_even_inside_transparent_chrome() {
    let mut h = Harness::new();
    let control = control_at(40.0);
    let mut show = |ui: &mut Ui| {
        ui.scope(|ui| {
            let v = &mut ui.style_mut().visuals;
            v.extreme_bg_color = Color32::TRANSPARENT;
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
            ] {
                w.bg_fill = Color32::TRANSPARENT;
                w.weak_bg_fill = Color32::TRANSPARENT;
            }
            let _ = Dropdown::new("transparent_row")
                .options(NAMES.to_vec())
                .selected(Some(0))
                .at_rect(control)
                .show(ui);
        });
    };
    h.settle(3, &mut show);
    let closed = h.frame(Vec::new(), &mut show);
    assert!(
        filled_rects(&closed)
            .iter()
            .any(|(r, fill)| *r == control && fill.a() == 255),
        "the closed control keeps the theme's opaque fill: {:?}",
        filled_rects(&closed)
    );
    h.click(control.center(), &mut show);
    // Past the popup's fade-in, which multiplies everything in it by its opacity.
    h.settle(30, &mut show);
    let out = h.frame(Vec::new(), &mut show);
    let rects = filled_rects(&out);
    let (box_rect, fill) = rects
        .iter()
        .find(|(r, _)| r.min == control.min && r.height() > control.height() * 2.0)
        .copied()
        .expect("the open list paints its box");
    assert_eq!(fill.a(), 255, "the box is opaque: {fill:?} {rects:?}");
    // Every option's text sits inside that box.
    for name in &NAMES[1..] {
        let p = text_pos(&out, name);
        assert!(box_rect.contains(p), "{name} at {p:?} outside {box_rect:?}");
    }
}

#[test]
fn opaque_keeps_opaque_colours_and_fills_in_transparent_ones() {
    assert_eq!(opaque(Color32::RED), Color32::RED);
    assert_eq!(opaque(Color32::TRANSPARENT).a(), 255);
    assert_eq!(
        opaque(Color32::from_rgba_unmultiplied(40, 40, 40, 128)).a(),
        255
    );
}

#[test]
fn show_items_returns_the_chosen_item_and_marks_the_current() {
    let mut h = Harness::new();
    let picked = std::cell::RefCell::new(Vec::new());
    let mut show = |ui: &mut Ui| {
        let got = Dropdown::new("items").at_rect(control_at(40.0)).show_items(
            ui,
            [10_u32, 20, 30],
            |v| format!("{v} mm"),
            |v| *v == 20,
        );
        if let Some(v) = got {
            picked.borrow_mut().push(v);
        }
    };
    h.settle(3, &mut show);
    h.click(control_at(40.0).center(), &mut show);
    let out = h.frame(Vec::new(), &mut show);
    assert!(
        control_at(40.0).contains(text_pos(&out, "20 mm")),
        "the current item is the top row"
    );
    h.click(text_pos(&out, "30 mm"), &mut show);
    assert_eq!(*picked.borrow(), vec![30]);
}

#[test]
fn show_value_edits_in_place_and_reports_the_change() {
    let mut h = Harness::new();
    let mut value = 20_u32;
    let mut changes = 0;
    let mut show = |ui: &mut Ui| {
        if Dropdown::new("val").at_rect(control_at(40.0)).show_value(
            ui,
            &mut value,
            [10_u32, 20, 30],
            |v| format!("{v} mm"),
        ) {
            changes += 1;
        }
    };
    h.settle(3, &mut show);
    h.click(control_at(40.0).center(), &mut show);
    let out = h.frame(Vec::new(), &mut show);
    h.click(text_pos(&out, "10 mm"), &mut show);
    assert_eq!((value, changes), (10, 1));
}

#[test]
fn heading_rows_are_shown_but_never_selected() {
    let mut h = Harness::new();
    let picked = std::cell::RefCell::new(Vec::new());
    let mut show = |ui: &mut Ui| {
        let out = Dropdown::new("sec")
            .at_rect(control_at(40.0))
            .option("Continuous")
            .option(DropdownOption::heading("Other"))
            .option("Gearwheel")
            .selected(Some(0))
            .show(ui);
        if let Some(i) = out.chosen {
            picked.borrow_mut().push(i);
        }
    };
    h.settle(3, &mut show);
    h.click(control_at(40.0).center(), &mut show);
    let out = h.frame(Vec::new(), &mut show);
    h.click(text_pos(&out, "Other"), &mut show);
    assert!(picked.borrow().is_empty(), "a heading is not a choice");
    h.key(Key::ArrowDown, &mut show);
    h.key(Key::Enter, &mut show);
    assert_eq!(*picked.borrow(), vec![2], "the keyboard skips the heading");
}

#[test]
fn an_open_dropdown_owns_escape_for_handlers_that_run_before_it_draws() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    let sibling = std::cell::Cell::new(0);
    let mut show = |ui: &mut Ui| {
        // A sibling Escape handler that runs before the dropdown (global
        // cancel, window close) and respects the stamp.
        if ui.input(|i| i.key_pressed(Key::Escape)) && !dropdown_owns_escape(ui.ctx()) {
            sibling.set(sibling.get() + 1);
        }
        fx.show(ui);
    };
    h.settle(3, &mut show);
    h.click(control_at(40.0).center(), &mut show);
    h.settle(1, &mut show);
    h.key(Key::Escape, &mut show);
    assert_eq!(sibling.get(), 0, "Esc closed the dropdown, nothing else");
    // Next Esc (dropdown closed) reaches the sibling.
    h.key(Key::Escape, &mut show);
    assert_eq!(sibling.get(), 1);
}

#[test]
fn keys_do_nothing_once_focus_has_moved_away_and_the_list_closes() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    let mut show = |ui: &mut Ui| {
        fx.show(ui);
        ui.put(
            Rect::from_min_size(Pos2::new(40.0, 400.0), Vec2::new(60.0, 20.0)),
            egui::Button::new("next"),
        );
    };
    h.settle(3, &mut show);
    h.key(Key::Tab, &mut show);
    h.key(Key::Enter, &mut show);
    h.key(Key::Tab, &mut show); // focus moves to the button
    drop(show);
    assert!(
        fx.last.as_ref().unwrap().popup_rect.is_none(),
        "closed on focus loss"
    );
    assert!(fx.picked.is_empty());
}

#[test]
fn a_stale_cursor_after_the_options_shrink_does_not_panic_or_emit() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    h.settle(3, &mut |ui| fx.show(ui));
    h.key(Key::Tab, &mut |ui| fx.show(ui));
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    h.key(Key::End, &mut |ui| fx.show(ui)); // cursor on the last option (3)
    fx.options.truncate(2);
    fx.value = 0;
    h.key(Key::Enter, &mut |ui| fx.show(ui));
    assert!(fx.picked.iter().all(|&i| i < 2), "{:?}", fx.picked);
}

#[test]
fn a_stale_cursor_in_a_grid_is_dropped_too() {
    let mut h = Harness::new();
    let n = std::cell::Cell::new(4usize);
    let picked = std::cell::RefCell::new(Vec::new());
    let mut show = |ui: &mut Ui| {
        let opts: Vec<String> = (0..n.get()).map(|i| format!("t{i}")).collect();
        let out = Dropdown::new("g")
            .options(opts)
            .at_rect(control_at(40.0))
            .grid(2, Vec2::new(60.0, 40.0))
            .show(ui);
        if let Some(i) = out.chosen {
            picked.borrow_mut().push(i);
        }
    };
    h.settle(3, &mut show);
    h.key(Key::Tab, &mut show);
    h.key(Key::Enter, &mut show);
    h.key(Key::End, &mut show);
    n.set(2);
    h.key(Key::Enter, &mut show);
    assert!(picked.borrow().iter().all(|&i| i < 2));
}

#[test]
fn lazy_options_are_built_only_while_open() {
    let mut h = Harness::new();
    let built = std::cell::Cell::new(0);
    let picked = std::cell::RefCell::new(Vec::new());
    let mut show = |ui: &mut Ui| {
        let (_, got) = Dropdown::new("lazy")
            .selected_text("b")
            .at_rect(control_at(40.0))
            .show_items_lazy(
                ui,
                || {
                    built.set(built.get() + 1);
                    vec!["a", "b", "c"]
                },
                |s| s.to_string(),
                |s| *s == "b",
            );
        if let Some(v) = got {
            picked.borrow_mut().push(v);
        }
    };
    h.settle(5, &mut show);
    assert_eq!(built.get(), 0, "closed: nothing built");
    h.click(control_at(40.0).center(), &mut show);
    let out = h.frame(Vec::new(), &mut show);
    assert!(built.get() > 0);
    let c = text_pos(&out, "c");
    h.click(c, &mut show);
    assert_eq!(*picked.borrow(), vec!["c"]);
    let after = built.get();
    h.settle(4, &mut show);
    assert_eq!(built.get(), after, "closed again: no more building");
}

#[test]
fn a_disabled_dropdown_does_not_open() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    let mut show = |ui: &mut Ui| {
        ui.add_enabled_ui(false, |ui| fx.show(ui));
    };
    h.settle(3, &mut show);
    h.click(control_at(40.0).center(), &mut show);
    drop(show);
    assert!(fx.last.as_ref().unwrap().popup_rect.is_none());
}

#[test]
fn the_list_grows_to_the_longest_option_and_the_control_stays_narrow() {
    let mut h = Harness::new();
    let mut rect = None;
    let mut show = |ui: &mut Ui| {
        let out = Dropdown::new("wide")
            .options(["Short", "Concrete (stipple, large aggregate pattern)"])
            .selected(Some(0))
            .at_rect(control_at(40.0))
            .show(ui);
        rect = out.popup_rect;
    };
    h.settle(3, &mut show);
    h.click(control_at(40.0).center(), &mut show);
    h.settle(1, &mut show);
    assert!(rect.unwrap().width() > 250.0, "{rect:?}");
    assert_eq!(rect.unwrap().left(), control_at(40.0).left());
}

#[test]
fn an_open_list_closes_when_its_control_stops_being_drawn() {
    let mut h = Harness::new();
    let mut fx = Fx::new(control_at(40.0));
    open(&mut h, &mut fx);
    assert!(fx.last.as_ref().unwrap().popup_rect.is_some());
    h.settle(4, &mut |_ui| {}); // the panel is closed
    h.settle(2, &mut |ui| fx.show(ui));
    assert!(fx.last.as_ref().unwrap().popup_rect.is_none());
}

// ---- Paint record: the option list paints exactly as before the custom body
// was added (Properties pod menus, 2026-12-05). A Category-shaped dropdown
// (lazy options, indents, width 90, "Multiple" in italics) in every state.
// Re-recorded once (Coder-4's hit-target fix, 2026-12-05): with the box a
// hover target, the list's scrollbar track shades in while the pointer is
// over the box; nothing else changed.

fn record_shape(shape: &egui::Shape, out: &mut Vec<String>) {
    use egui::Shape;
    let c = |c: Color32| format!("#{:02X}{:02X}{:02X}{:02X}", c.r(), c.g(), c.b(), c.a());
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| record_shape(s, out)),
        Shape::Noop => {}
        Shape::Rect(r) => out.push(format!(
            "rect {:?} r{:?} fill {} stroke {} {}",
            r.rect,
            r.corner_radius,
            c(r.fill),
            r.stroke.width,
            c(r.stroke.color)
        )),
        Shape::Text(t) => out.push(format!(
            "text {:?} at {:?} {} {}",
            t.galley.text(),
            t.pos,
            c(t.fallback_color),
            t.galley
                .job
                .sections
                .first()
                .map_or(false, |s| s.format.italics)
        )),
        Shape::LineSegment { points, stroke } => out.push(format!(
            "line {points:?} {} {}",
            stroke.width,
            c(stroke.color)
        )),
        Shape::Path(p) => out.push(format!(
            "path {:?} closed {} fill {} stroke {} {}",
            p.points,
            p.closed,
            c(p.fill),
            p.stroke.width,
            format!("{:?}", p.stroke.color)
        )),
        Shape::Circle(ci) => out.push(format!(
            "circle {:?} {} fill {} stroke {} {}",
            ci.center,
            ci.radius,
            c(ci.fill),
            ci.stroke.width,
            c(ci.stroke.color)
        )),
        other => out.push(format!("other {other:?}")),
    }
}

fn record(out: &egui::FullOutput) -> String {
    let mut v = Vec::new();
    for c in &out.shapes {
        v.push(format!("clip {:?}", c.clip_rect));
        record_shape(&c.shape, &mut v);
    }
    v.join("\n")
}

const CATEGORIES: [(&str, usize); 6] = [
    ("None", 0),
    ("Walls", 0),
    ("Exterior", 1),
    ("Interior", 1),
    ("Doors", 0),
    ("Furniture with a very long name", 0),
];

struct CategoryFx {
    current: &'static str,
    mixed: bool,
    control: Rect,
    picked: Vec<usize>,
}

impl CategoryFx {
    fn show(&mut self, ui: &mut Ui) {
        let mut child = ui.new_child(UiBuilder::new().max_rect(self.control));
        let current = self.current;
        let mixed = self.mixed;
        let dd = Dropdown::new("category_record")
            .selected_text(if mixed { "Multiple" } else { current })
            .italic_text(mixed)
            .width(90.0)
            .lazy_options(move || {
                let options = CATEGORIES
                    .iter()
                    .map(|&(n, d)| DropdownOption::new(n).indent(d as f32 * 12.0))
                    .collect();
                let selected = if mixed {
                    None
                } else {
                    CATEGORIES.iter().position(|&(n, _)| n == current)
                };
                (options, selected)
            });
        if let Some(i) = dd.show(&mut child).chosen {
            self.picked.push(i);
        }
    }
}

fn category_record_all() -> String {
    let mut s = String::new();
    for dark in [true, false] {
        for (mixed, y) in [(false, 40.0), (true, 40.0), (false, 640.0)] {
            let mut h = Harness::new();
            h.ctx.set_visuals(if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
            let mut fx = CategoryFx {
                current: "Walls",
                mixed,
                control: Rect::from_min_size(Pos2::new(40.0, y), Vec2::new(90.0, 22.0)),
                picked: Vec::new(),
            };
            let name = format!("dark {dark} mixed {mixed} y {y}");
            let mut show = |ui: &mut Ui| fx.show(ui);
            h.settle(3, &mut show);
            let out = h.frame(Vec::new(), &mut show);
            s += &format!("== {name} closed\n{}\n", record(&out));
            let c = Pos2::new(80.0, y + 11.0);
            h.frame(vec![Event::PointerMoved(c)], &mut show);
            let out = h.frame(Vec::new(), &mut show);
            s += &format!("== {name} closed hover\n{}\n", record(&out));
            h.click(c, &mut show);
            let out = h.frame(Vec::new(), &mut show);
            s += &format!("== {name} open\n{}\n", record(&out));
            let row = if y > 300.0 { y - 30.0 } else { y + 34.0 };
            h.frame(vec![Event::PointerMoved(Pos2::new(80.0, row))], &mut show);
            let out = h.frame(Vec::new(), &mut show);
            s += &format!("== {name} open row hover\n{}\n", record(&out));
            h.key(Key::ArrowDown, &mut show);
            let out = h.frame(Vec::new(), &mut show);
            s += &format!("== {name} open key cursor\n{}\n", record(&out));
            h.key(Key::Escape, &mut show);
            let out = h.frame(Vec::new(), &mut show);
            s += &format!("== {name} after escape\n{}\n", record(&out));
            drop(show);
            assert!(fx.picked.is_empty());
        }
    }
    s
}

#[test]
fn the_category_dropdown_paints_exactly_what_it_painted_before_the_custom_body() {
    let got = category_record_all();
    let want = include_str!("category_paint_record.txt");
    if got.replace("\r\n", "\n") != want.replace("\r\n", "\n") {
        let path = std::env::temp_dir().join("category_paint_record.got.txt");
        std::fs::write(&path, &got).ok();
        panic!(
            "the Category dropdown paints differently; got written to {}",
            path.display()
        );
    }
}

// ---- Custom body (the Properties pod menus, 2026-12-05) ----------------------

/// A Color-pod-shaped box: two swatch buttons, a slider, a hint line and a
/// "Default" button that closes it.
struct CustomFx {
    control: Rect,
    built: u32,
    picked: Vec<&'static str>,
    slider: f32,
    last: Option<DropdownResponse>,
}

impl CustomFx {
    fn new(control: Rect) -> Self {
        Self {
            control,
            built: 0,
            picked: Vec::new(),
            slider: 0.0,
            last: None,
        }
    }
    fn show(&mut self, ui: &mut Ui) {
        let built = &mut self.built;
        let picked = &mut self.picked;
        let slider = &mut self.slider;
        let out = Dropdown::new("pod")
            .selected_text("ByLayer")
            .at_rect(self.control)
            .custom_body(120.0, |ui, body| {
                *built += 1;
                for name in ["Red", "Blue"] {
                    if ui.button(name).clicked() {
                        picked.push(name);
                    }
                }
                ui.add(egui::Slider::new(slider, 0.0..=100.0));
                ui.label("Hint line");
                if ui.button("Default").clicked() {
                    picked.push("Default");
                    body.close();
                }
            })
            .show(ui);
        self.last = Some(out);
    }
}

fn custom_open(h: &mut Harness, fx: &mut CustomFx) {
    h.settle(3, &mut |ui| fx.show(ui));
    let c = fx.control.center();
    h.click(c, &mut |ui| fx.show(ui));
}

#[test]
fn a_custom_body_opens_as_one_box_below_the_field_at_its_width() {
    let mut h = Harness::new();
    let mut fx = CustomFx::new(control_at(40.0));
    h.settle(3, &mut |ui| fx.show(ui));
    assert_eq!(fx.built, 0, "the body is not drawn while closed");
    custom_open(&mut h, &mut fx);
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let last = fx.last.as_ref().unwrap();
    let r = last.popup_rect.expect("open");
    assert_eq!(last.direction, Some(Direction::Down));
    assert_eq!(r.min, fx.control.min, "the box starts at the field");
    assert_eq!(r.width(), fx.control.width(), "as wide as the field");
    assert_eq!(r.height(), 28.0 + 120.0 + 1.0, "field row, body, edge");
    for label in ["ByLayer", "Red", "Blue", "Hint line", "Default"] {
        let p = text_pos(&out, label);
        assert!(r.contains(p), "{label} inside the box at {p:?}");
    }
    assert!(
        text_pos(&out, "Red").y > fx.control.bottom(),
        "the body hangs below the field row"
    );
    assert!(!texts(&out).iter().any(|(t, _)| t == "No options"));
}

#[test]
fn a_custom_body_keeps_its_widgets_live_and_closes_on_escape_outside_or_close() {
    let mut h = Harness::new();
    let mut fx = CustomFx::new(control_at(40.0));
    custom_open(&mut h, &mut fx);
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    // A click on a swatch reaches it and the box stays open.
    let red = text_pos(&out, "Red");
    h.click(red, &mut |ui| fx.show(ui));
    assert_eq!(fx.picked, vec!["Red"]);
    assert!(fx.last.as_ref().unwrap().popup_rect.is_some(), "still open");
    // Arrow keys belong to the body (a focused slider), not to the box.
    h.key(Key::ArrowDown, &mut |ui| fx.show(ui));
    assert!(fx.last.as_ref().unwrap().popup_rect.is_some());
    // Escape closes.
    h.key(Key::Escape, &mut |ui| fx.show(ui));
    assert!(
        fx.last.as_ref().unwrap().popup_rect.is_none(),
        "Escape closes"
    );
    // A press outside closes.
    custom_open(&mut h, &mut fx);
    assert!(fx.last.as_ref().unwrap().popup_rect.is_some());
    h.click(Pos2::new(700.0, 600.0), &mut |ui| fx.show(ui));
    assert!(
        fx.last.as_ref().unwrap().popup_rect.is_none(),
        "outside closes"
    );
    // The body closes it itself.
    custom_open(&mut h, &mut fx);
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let default = text_pos(&out, "Default");
    h.click(default, &mut |ui| fx.show(ui));
    assert_eq!(fx.picked, vec!["Red", "Default"]);
    assert!(
        fx.last.as_ref().unwrap().popup_rect.is_none(),
        "close() closes"
    );
    // Clicking the field row closes too, as in every dropdown.
    custom_open(&mut h, &mut fx);
    h.click(fx.control.center(), &mut |ui| fx.show(ui));
    assert!(fx.last.as_ref().unwrap().popup_rect.is_none());
}

#[test]
fn a_custom_body_drags_its_slider() {
    let mut h = Harness::new();
    let mut fx = CustomFx::new(control_at(40.0));
    custom_open(&mut h, &mut fx);
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    // The slider sits between "Blue" and "Hint line"; drag along its rail.
    let y = (text_pos(&out, "Blue").y + text_pos(&out, "Hint line").y) / 2.0;
    let (from, to) = (
        Pos2::new(fx.control.left() + 12.0, y),
        Pos2::new(fx.control.left() + 90.0, y),
    );
    let mut show = |ui: &mut Ui| fx.show(ui);
    h.frame(vec![Event::PointerMoved(from)], &mut show);
    h.frame(
        vec![Event::PointerButton {
            pos: from,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
        &mut show,
    );
    h.frame(vec![Event::PointerMoved(to)], &mut show);
    h.frame(
        vec![Event::PointerButton {
            pos: to,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        &mut show,
    );
    drop(show);
    assert!(fx.slider > 0.0, "the slider moved: {}", fx.slider);
    assert!(fx.last.as_ref().unwrap().popup_rect.is_some(), "still open");
}

#[test]
fn a_custom_body_flips_up_like_a_list_when_there_is_no_room_below() {
    let mut h = Harness::new();
    let mut fx = CustomFx::new(control_at(640.0));
    custom_open(&mut h, &mut fx);
    let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
    let last = fx.last.as_ref().unwrap();
    let r = last.popup_rect.expect("open");
    assert_eq!(last.direction, Some(Direction::Up));
    assert_eq!(r.max, fx.control.max, "the box ends at the field");
    assert!(text_pos(&out, "Red").y < fx.control.top());
    assert!(
        dropdown_owns_escape(&h.ctx),
        "Escape belongs to the open box"
    );
}

// ---- The open box is a hit target (Coder-4, 2026-12-05) ----------------------
// The box's Area must cover the whole box, so `layer_id_at` over it is the
// box's own layer (the wheel then scrolls the box, not the page behind it).

fn box_layer_and_scroll(long: bool, custom: bool) -> (Option<egui::LayerId>, Option<f32>) {
    let mut h = Harness::new();
    let names: Vec<String> = (0..40).map(|i| format!("Option {i:02}")).collect();
    let control = control_at(40.0);
    let mut popup = None;
    let mut show = |ui: &mut Ui| {
        // A page behind the box, as Properties is behind a pod menu.
        egui::ScrollArea::vertical()
            .id_salt("page")
            .show(ui, |ui| ui.allocate_space(Vec2::new(800.0, 2000.0)));
        let dd = Dropdown::new("hit").at_rect(control).selected_text("Pick");
        let dd = if custom {
            dd.custom_body(if long { 1200.0 } else { 120.0 }, |ui, _| {
                for n in 0..40 {
                    ui.label(format!("Row {n:02}"));
                }
            })
        } else {
            dd.options(
                names
                    .iter()
                    .map(String::as_str)
                    .take(if long { 40 } else { 4 }),
            )
        };
        popup = dd.show(ui).popup_rect;
    };
    h.settle(3, &mut show);
    h.click(control.center(), &mut show);
    h.frame(Vec::new(), &mut show);
    drop(show);
    let r = popup.expect("open");
    let probe = Pos2::new(r.center().x, r.bottom() - 20.0);
    let layer = h.ctx.layer_id_at(probe);
    (layer, Some(r.height()))
}

/// The wheel over a long open box scrolls the box's rows, for an option list
/// and a custom body.
#[test]
fn the_wheel_over_a_long_open_box_scrolls_the_box() {
    for custom in [false, true] {
        let mut h = Harness::new();
        let names: Vec<String> = (0..40).map(|i| format!("Option {i:02}")).collect();
        let control = control_at(40.0);
        let popup = std::cell::Cell::new(None);
        let mut show = |ui: &mut Ui| {
            egui::ScrollArea::vertical()
                .id_salt("page")
                .show(ui, |ui| ui.allocate_space(Vec2::new(800.0, 2000.0)));
            let dd = Dropdown::new("wheel")
                .at_rect(control)
                .selected_text("Pick");
            let dd = if custom {
                dd.custom_body(1200.0, |ui, _| {
                    for n in 0..40 {
                        ui.label(format!("Option {n:02}"));
                    }
                })
            } else {
                dd.options(names.iter().map(String::as_str))
            };
            popup.set(dd.show(ui).popup_rect);
        };
        h.settle(3, &mut show);
        h.click(control.center(), &mut show);
        let before = text_pos(&h.frame(Vec::new(), &mut show), "Option 05");
        let r = popup.get().expect("open");
        let over = Pos2::new(r.center().x, r.bottom() - 40.0);
        h.frame(vec![Event::PointerMoved(over)], &mut show);
        for _ in 0..3 {
            h.frame(
                vec![Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -120.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: Modifiers::NONE,
                    source: egui::MouseWheelSource::Wheel,
                }],
                &mut show,
            );
        }
        h.settle(30, &mut show);
        let out = h.frame(Vec::new(), &mut show);
        let after = texts(&out)
            .into_iter()
            .rev()
            .find(|(t, _)| t == "Option 05")
            .map(|(_, p)| p);
        assert!(
            after.is_none_or(|p| p.y < before.y - 1.0),
            "custom {custom}: the rows moved up ({before:?} -> {after:?})"
        );
    }
}

#[test]
fn the_open_box_is_the_layer_under_the_pointer_for_options_and_custom_bodies() {
    for custom in [false, true] {
        for long in [false, true] {
            let (layer, _) = box_layer_and_scroll(long, custom);
            let layer = layer.expect("something under the pointer");
            assert_eq!(
                layer.order,
                egui::Order::Foreground,
                "custom {custom} long {long}: the box's layer, not the page ({layer:?})"
            );
        }
    }
}

// ---- face: the caller paints the control row (Properties pods) -------------

fn shapes_of(out: &egui::FullOutput) -> Vec<String> {
    let mut v = Vec::new();
    for c in &out.shapes {
        record_shape(&c.shape, &mut v);
    }
    v
}

struct FaceFx {
    own: bool,
    custom: bool,
    calls: std::rc::Rc<std::cell::RefCell<Vec<(Rect, bool)>>>,
    last: Option<DropdownResponse>,
}

impl FaceFx {
    fn new(own: bool, custom: bool) -> Self {
        Self {
            own,
            custom,
            calls: Default::default(),
            last: None,
        }
    }
    fn show(&mut self, ui: &mut Ui) {
        let mut dd = Dropdown::new("face")
            .at_rect(control_at(40.0))
            .selected_text("Lineweight");
        if self.own {
            let calls = self.calls.clone();
            dd = dd.face(move |ui, rect, open| {
                calls.borrow_mut().push((rect, open));
                ui.painter().text(
                    rect.left_center(),
                    Align2::LEFT_CENTER,
                    if open { "Caller open" } else { "Caller closed" },
                    FontId::proportional(12.0),
                    Color32::RED,
                );
            });
        }
        let dd = if self.custom {
            dd.custom_body(60.0, |ui, _| {
                ui.label("Body");
            })
        } else {
            dd.options(["Thin", "Medium", "Thick"]).selected(None)
        };
        self.last = Some(dd.show(ui));
    }
}

/// Texts painted inside `rect`.
fn texts_in(out: &egui::FullOutput, rect: Rect) -> Vec<String> {
    texts(out)
        .into_iter()
        .filter(|(_, p)| rect.contains(*p))
        .map(|(t, _)| t)
        .collect()
}

#[test]
fn face_closed_paints_only_the_kits_frame_and_the_callers_contents() {
    for custom in [false, true] {
        let mut h = Harness::new();
        let mut fx = FaceFx::new(true, custom);
        h.settle(3, &mut |ui| fx.show(ui));
        let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
        let shown: Vec<String> = texts(&out).into_iter().map(|(t, _)| t).collect();
        assert_eq!(shown, vec!["Caller closed"]);
        // The kit's fill and outline, the caller's text: no thumbnail, no arrow.
        let shapes = shapes_of(&out);
        assert!(
            !shapes.iter().any(|s| s.starts_with("path")),
            "no arrow: {shapes:?}"
        );
        assert_eq!(shapes.len(), 3, "{shapes:?}");
        assert_eq!(
            fx.calls.borrow().last().copied(),
            Some((control_at(40.0), false))
        );
    }
}

#[test]
fn face_open_header_holds_only_the_callers_contents() {
    for custom in [false, true] {
        let mut h = Harness::new();
        let mut fx = FaceFx::new(true, custom);
        h.settle(3, &mut |ui| fx.show(ui));
        h.click(control_at(40.0).center(), &mut |ui| fx.show(ui));
        let out = h.frame(Vec::new(), &mut |ui| fx.show(ui));
        let header = control_at(40.0);
        let in_header = texts_in(&out, header);
        assert_eq!(
            in_header.last().map(String::as_str),
            Some("Caller open"),
            "custom {custom}: {in_header:?}"
        );
        assert!(
            !in_header.iter().any(|t| t == "Lineweight"),
            "no kit title: {in_header:?}"
        );
        let boxed: Vec<String> = out
            .shapes
            .iter()
            .filter(|c| c.clip_rect.width() < 900.0)
            .flat_map(|c| {
                let mut v = Vec::new();
                record_shape(&c.shape, &mut v);
                v
            })
            .collect();
        assert!(
            !boxed.iter().any(|s| s.starts_with("path")),
            "no arrow: {boxed:?}"
        );
        assert!(fx.calls.borrow().contains(&(header, true)), "called open");
    }
}

#[test]
fn face_opens_and_closes_exactly_as_before() {
    for custom in [false, true] {
        let mut runs = Vec::new();
        for own in [false, true] {
            let mut h = Harness::new();
            let mut fx = FaceFx::new(own, custom);
            h.settle(3, &mut |ui| fx.show(ui));
            h.click(control_at(40.0).center(), &mut |ui| fx.show(ui));
            let rect = fx.last.as_ref().unwrap().popup_rect.expect("opens");
            // Clicking the top row closes it.
            h.click(control_at(40.0).center(), &mut |ui| fx.show(ui));
            let closed_by_row = fx.last.as_ref().unwrap().popup_rect.is_none();
            h.click(control_at(40.0).center(), &mut |ui| fx.show(ui));
            h.key(Key::Escape, &mut |ui| fx.show(ui));
            let closed_by_esc = fx.last.as_ref().unwrap().popup_rect.is_none();
            runs.push((rect, closed_by_row, closed_by_esc));
        }
        assert_eq!(runs[0], runs[1], "custom {custom}");
        assert!(runs[0].1 && runs[0].2);
    }
}

// ---- popups sit above the surface that opened them (Codex-3, 2026-12-06) --

#[derive(Clone, Copy, Debug, PartialEq)]
enum Host {
    /// A plain page (a docked panel's body).
    Panel,
    /// A dialog window at `Layer::Modal` (SDB's `window_confirm::dialog_window`).
    Modal,
    /// The page of a second native window (its own viewport id).
    Viewport,
}

/// Opens a dropdown hosted in `host`, then clicks its "Hatch" row. Returns
/// the layer under that row while the list was open, the host's own layer,
/// and the option chosen.
fn open_and_pick(host: Host) -> (Option<egui::LayerId>, egui::LayerId, Option<usize>) {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.0);
    let viewport = match host {
        Host::Viewport => egui::ViewportId::from_hash_of("second window"),
        _ => egui::ViewportId::ROOT,
    };
    let mut frame = 0u32;
    let mut run = |events: Vec<Event>,
                   control: &mut Option<Rect>,
                   host_layer: &mut Option<egui::LayerId>,
                   chosen: &mut Option<usize>|
     -> egui::FullOutput {
        frame += 1;
        let mut input = RawInput {
            time: Some(frame as f64 / 60.0),
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
            viewport_id: viewport,
            ..Default::default()
        };
        input.viewports.insert(viewport, Default::default());
        let mut body = |ui: &mut Ui| {
            *host_layer = Some(ui.layer_id());
            let r = Dropdown::new("host").width(200.0).options(NAMES).show(ui);
            *control = Some(r.response.rect);
            if r.chosen.is_some() {
                *chosen = r.chosen;
            }
        };
        let out = ctx.run_ui(input, |ui| match host {
            Host::Panel | Host::Viewport => {
                egui::CentralPanel::default().show(ui, |ui| body(ui));
            }
            Host::Modal => {
                // A page under the dialog, as the drawing is under SDB's.
                ui.allocate_space(ui.available_size());
                egui::Window::new("Change internal units")
                    .order(crate::layers::Layer::Modal.order())
                    .fixed_pos(Pos2::new(100.0, 80.0))
                    .fixed_size(Vec2::new(400.0, 300.0))
                    .collapsible(false)
                    .show(ui.ctx(), |ui| body(ui));
            }
        });
        crate::layout_output(out)
    };
    let (mut control, mut host_layer, mut chosen) = (None, None, None);
    for _ in 0..3 {
        run(Vec::new(), &mut control, &mut host_layer, &mut chosen);
    }
    let at = control.expect("drawn").center();
    let click = |pos: Pos2, pressed: bool| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    run(
        vec![Event::PointerMoved(at)],
        &mut control,
        &mut host_layer,
        &mut chosen,
    );
    run(
        vec![click(at, true)],
        &mut control,
        &mut host_layer,
        &mut chosen,
    );
    run(
        vec![click(at, false)],
        &mut control,
        &mut host_layer,
        &mut chosen,
    );
    let out = run(Vec::new(), &mut control, &mut host_layer, &mut chosen);
    let row = texts(&out)
        .into_iter()
        .find(|(t, _)| t == "Hatch")
        .map(|(_, p)| p)
        .expect("the list is drawn");
    let layer = ctx.layer_id_at(row);
    run(
        vec![Event::PointerMoved(row)],
        &mut control,
        &mut host_layer,
        &mut chosen,
    );
    run(
        vec![click(row, true)],
        &mut control,
        &mut host_layer,
        &mut chosen,
    );
    run(
        vec![click(row, false)],
        &mut control,
        &mut host_layer,
        &mut chosen,
    );
    (layer, host_layer.expect("drawn"), chosen)
}

#[test]
fn a_dropdown_in_a_modal_dialog_opens_above_it_and_its_row_is_clickable() {
    let (layer, host, chosen) = open_and_pick(Host::Modal);
    let layer = layer.expect("something under the row");
    assert_eq!(host.order, crate::layers::Layer::Modal.order());
    assert_ne!(layer, host, "the row is the list's, not the dialog's");
    assert!(layer.order >= host.order, "{layer:?} under {host:?}");
    assert_eq!(chosen, Some(1));
}

#[test]
fn a_dropdown_in_a_plain_panel_or_a_second_window_opens_and_its_row_is_clickable() {
    for host in [Host::Panel, Host::Viewport] {
        let (layer, page, chosen) = open_and_pick(host);
        let layer = layer.expect("something under the row");
        assert_eq!(layer.order, egui::Order::Foreground, "{host:?}");
        assert_ne!(layer, page, "{host:?}");
        assert_eq!(chosen, Some(1), "{host:?}");
    }
}

/// Codex-3 / Reviewer 2026-12-06: in SDB's "Change internal units" dialog the
/// open list showed the dialog's labels through its rows. Paints the dialog
/// (a question, the dropdown, a label under it), opens the list, and returns
/// the shapes in paint order.
fn dialog_with_open_list() -> (Vec<String>, Rect) {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.0);
    ctx.set_visuals(egui::Visuals::dark());
    let mut frame = 0u32;
    let mut control = Rect::NOTHING;
    let mut popup = None;
    let mut run = |events: Vec<Event>, control: &mut Rect, popup: &mut Option<Rect>| {
        frame += 1;
        let out = ctx.run_ui(
            RawInput {
                time: Some(frame as f64 / 60.0),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                ..Default::default()
            },
            |ui| {
                ui.allocate_space(ui.available_size());
                egui::Window::new("Change internal units")
                    .order(crate::layers::Layer::Modal.order())
                    .fixed_pos(Pos2::new(100.0, 80.0))
                    .collapsible(false)
                    .resizable(false)
                    .show(ui.ctx(), |ui| {
                        ui.label("Choose the new project unit.");
                        let r = Dropdown::new("units").options(NAMES).show(ui);
                        *control = r.response.rect;
                        *popup = r.popup_rect;
                        ui.label("UNDER THE LIST");
                        ui.label("ALSO UNDER");
                    });
            },
        );
        crate::layout_output(out)
    };
    for _ in 0..3 {
        run(Vec::new(), &mut control, &mut popup);
    }
    let at = control.center();
    let click = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    run(vec![Event::PointerMoved(at)], &mut control, &mut popup);
    run(vec![click(true)], &mut control, &mut popup);
    run(vec![click(false)], &mut control, &mut popup);
    // The first frame the list is painted (egui sizes a new area on the
    // frame it opens): what a screenshot right after the click shows.
    let out = run(Vec::new(), &mut control, &mut popup);
    let mut v = Vec::new();
    for c in &out.shapes {
        record_shape(&c.shape, &mut v);
    }
    (v, popup.expect("open"))
}

#[test]
fn a_list_open_in_a_dialog_is_painted_after_everything_in_the_dialog() {
    let (shapes, popup) = dialog_with_open_list();
    let last_dialog_text = shapes
        .iter()
        .rposition(|s| s.contains("UNDER THE LIST") || s.contains("ALSO UNDER"))
        .expect("the dialog's labels");
    let first_row = shapes
        .iter()
        .position(|s| s.contains("\"Hatch\""))
        .expect("the list's rows");
    assert!(
        first_row > last_dialog_text,
        "the dialog's labels are painted over the list (popup {popup:?}):\n{}",
        shapes.join("\n")
    );
}

#[test]
fn a_list_open_in_a_dialog_is_opaque_from_its_first_frame() {
    let (shapes, popup) = dialog_with_open_list();
    let fill = shapes
        .iter()
        .find(|s| s.starts_with(&format!("rect {popup:?}")) && !s.contains("fill #00000000"))
        .expect("the list's box fill");
    assert!(
        fill.contains("FF stroke"),
        "the box is painted solid, not fading in: {fill}"
    );
    let row = shapes
        .iter()
        .find(|s| s.contains("\"Hatch\""))
        .expect("a row");
    assert!(row.contains("FF false"), "the row text is solid: {row}");
}

/// Chris's pictures, 2026-12-13: dropdown text sat about 2 points too high at
/// Text Size 150%. Its lowercase middle lands within 1 pixel of the control's
/// middle at every Text Size.
#[test]
fn dropdown_text_is_within_a_pixel_of_the_middle_at_every_text_size() {
    for percent in [100_u16, 125, 150] {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
        let control = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(200.0, 40.0));
        let mut fx = Fx::new(control);
        let mut found = None;
        for frame in 0..4 {
            let mut middle = 0.0;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    time: Some(frame as f64 * 0.05),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
                    ..Default::default()
                },
                |ui| {
                    fx.show(ui);
                    let font = crate::spacing::row_text_font(ui);
                    middle = crate::text_centre::lowercase_middle(ui, &font);
                },
            );
            out.textures_delta.clear();
            let drawn: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.text() == NAMES[1] => Some(t.pos.y),
                    _ => None,
                })
                .collect();
            if let Some(&y) = drawn.first() {
                found = Some((y, middle));
            }
        }
        let (top, middle) = found.expect("the face text is painted");
        let got = top + middle;
        assert!(
            (got - control.center().y).abs() <= 1.0,
            "at {percent}% the lowercase middle is at {got}, the control's middle is {} (control {control:?})",
            control.center().y
        );
    }
}
