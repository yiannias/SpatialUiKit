use super::*;
use egui::{Context, Event, FullOutput, Modifiers, PointerButton, RawInput, Shape};

struct Harness {
    ctx: Context,
    size: Vec2,
    time: f64,
}

impl Harness {
    fn new(size: Vec2) -> Self {
        let ctx = Context::default();
        ctx.set_pixels_per_point(1.0);
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        Self {
            ctx,
            size,
            time: 0.0,
        }
    }

    fn frame(&mut self, events: Vec<Event>, show: &mut dyn FnMut(&mut Ui)) -> FullOutput {
        self.time += 0.05;
        crate::layout_output(self.ctx.run_ui(
            RawInput {
                time: Some(self.time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                events,
                ..Default::default()
            },
            show,
        ))
    }

    fn click(
        &mut self,
        pos: Pos2,
        button: PointerButton,
        show: &mut dyn FnMut(&mut Ui),
    ) -> FullOutput {
        self.frame(vec![Event::PointerMoved(pos)], show);
        let pointer = |pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![pointer(true)], show);
        self.frame(vec![pointer(false)], show)
    }

    fn key(&mut self, key: Key, show: &mut dyn FnMut(&mut Ui)) {
        for pressed in [true, false] {
            self.frame(
                vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                show,
            );
        }
    }
}

const AZURE: Color32 = Color32::from_rgb(47, 120, 208);
const SLATE: Color32 = Color32::from_rgb(94, 98, 102);

fn default_size() -> Vec2 {
    let [width, height] = DEFAULT_WINDOW_SIZE;
    egui::vec2(width, height)
}

fn default_size_with_recent() -> Vec2 {
    let [width, height] = DEFAULT_WINDOW_SIZE_WITH_RECENT;
    egui::vec2(width, height)
}

fn shapes(output: &FullOutput) -> Vec<&Shape> {
    fn walk<'a>(shape: &'a Shape, out: &mut Vec<&'a Shape>) {
        match shape {
            Shape::Vec(children) => children.iter().for_each(|child| walk(child, out)),
            _ => out.push(shape),
        }
    }
    let mut flat = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut flat);
    }
    flat
}

fn texts(output: &FullOutput) -> Vec<(&str, Rect)> {
    shapes(output)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Text(text) => Some((
                text.galley.text(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect()
}

fn text_rect(output: &FullOutput, label: &str) -> Rect {
    texts(output)
        .into_iter()
        .find(|(text, _)| *text == label)
        .unwrap_or_else(|| {
            panic!("Missing {label:?} in {:?}", texts(output));
        })
        .1
}

fn click_text(h: &mut Harness, label: &str, show: &mut dyn FnMut(&mut Ui)) -> FullOutput {
    let output = h.frame(Vec::new(), show);
    h.click(
        text_rect(&output, label).center(),
        PointerButton::Primary,
        show,
    )
}

fn focus_text(h: &mut Harness, label: &str, show: &mut dyn FnMut(&mut Ui)) {
    for _ in 0..20 {
        h.key(Key::Tab, show);
        let output = h.frame(Vec::new(), show);
        let center = text_rect(&output, label).center();
        let focus = h.ctx.memory(|memory| memory.focused());
        if focus
            .and_then(|id| h.ctx.read_response(id))
            .is_some_and(|response| response.interact_rect.contains(center))
        {
            return;
        }
    }
    panic!("Tab did not focus {label:?}");
}

fn filled_rect(output: &FullOutput, color: Color32, max_width: f32) -> Rect {
    shapes(output)
        .into_iter()
        .find_map(|shape| match shape {
            Shape::Rect(rect) if rect.fill == color && rect.rect.width() <= max_width => {
                Some(rect.rect)
            }
            _ => None,
        })
        .expect("a rectangle with the requested color")
}

#[test]
fn apply_returns_the_edited_color() {
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(SLATE);
    let field = picker.id.with("Hex");
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    h.frame(Vec::new(), &mut show);
    let hex = h.ctx.read_response(field).expect("Hex field").rect.center();
    h.click(hex, PointerButton::Primary, &mut show);
    h.frame(vec![Event::Text("#2F78D0".to_owned())], &mut show);
    click_text(&mut h, "Apply", &mut show);
    assert_eq!(results, [PickerResult::Picked(AZURE)]);
}

#[test]
fn live_color_matches_apply_and_the_same_picker_can_apply_again() {
    let mut h = Harness::new(default_size());
    let start = Color32::from_rgba_unmultiplied(10, 20, 30, 128);
    let mut picker = ColorPicker::new(start);
    let hex = picker.id.with("Hex");
    assert_eq!(picker.color(), start);

    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    h.frame(Vec::new(), &mut show);
    let field = h.ctx.read_response(hex).expect("Hex field").rect.center();
    h.click(field, PointerButton::Primary, &mut show);
    h.frame(vec![Event::Text("#2F78D0".to_owned())], &mut show);
    click_text(&mut h, "HSV", &mut show);
    let edited = Color32::from_rgba_unmultiplied(47, 120, 208, 128);
    assert_eq!(picker.color(), edited);
    assert!(results.is_empty());

    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    click_text(&mut h, "Apply", &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let previous = filled_rect(&output, rgb_color(color_rgb(start)), 240.0);
    h.click(previous.center(), PointerButton::Primary, &mut show);
    click_text(&mut h, "Apply", &mut show);

    assert_eq!(
        results,
        [PickerResult::Picked(edited), PickerResult::Picked(start)]
    );
}

#[test]
fn reopening_an_aci_pick_keeps_its_index_and_applies() {
    let red = Color32::from_rgb(255, 0, 0);
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(SLATE);
    picker.page = PickerTab::Aci;
    // 10 is pure red too, so exact matching would pick 1 instead.
    picker.edit_aci(10);
    picker.set_start(red);
    assert_eq!(picker.aci, Some(10), "reopen keeps the ACI index for red");

    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    h.frame(Vec::new(), &mut show);
    click_text(&mut h, "Apply", &mut show);
    assert_eq!(results, [PickerResult::Picked(red)]);
}

#[test]
fn a_color_changed_another_way_drops_the_stale_aci_index() {
    let blue = Color32::from_rgb(0, 0, 255);
    for path in ["rgb", "hsv"] {
        let mut h = Harness::new(default_size());
        let mut picker = ColorPicker::new(SLATE);
        picker.page = PickerTab::Aci;
        picker.edit_aci(1);
        match path {
            "rgb" => picker.edit_rgb([0, 0, 255]),
            _ => picker.hsv = Hsv::from_rgb(rgb_as_f32([0, 0, 255])),
        }
        picker.page = PickerTab::Aci;

        let mut results = Vec::new();
        let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
        h.frame(Vec::new(), &mut show);
        h.frame(Vec::new(), &mut show);
        click_text(&mut h, "Apply", &mut show);
        assert_eq!(results, [PickerResult::Picked(blue)], "{path} edit");
        assert_eq!(picker.aci, Some(5), "{path} edit: blue is ACI 5 exactly");
    }
}

#[test]
fn set_start_replaces_both_colors_and_discards_unfinished_values() {
    for (label, typed) in [("RGB", "47, 120, 208"), ("Hex", "#2F78D0"), ("ACI", "1")] {
        let mut h = Harness::new(egui::vec2(620.0, 640.0));
        let mut picker = ColorPicker::new(SLATE);
        picker.page = PickerTab::Hsv;
        picker.zoom = 1.25;
        picker.edit_aci(5);
        let field = picker.id.with(label);
        let mut show = |ui: &mut Ui| {
            picker.show(ui);
        };
        h.frame(Vec::new(), &mut show);
        h.frame(Vec::new(), &mut show);
        let at = h
            .ctx
            .read_response(field)
            .expect("value field")
            .rect
            .center();
        h.click(at, PointerButton::Primary, &mut show);
        h.frame(vec![Event::Text(typed.to_owned())], &mut show);
        assert!(h.ctx.memory(|memory| memory.has_focus(field)));
        assert_eq!(picker.color(), Color32::BLUE);

        let start = Color32::from_rgba_unmultiplied(72, 48, 24, 128);
        picker.set_start(start);
        assert_eq!(picker.start, start);
        assert_eq!(picker.color(), start);
        assert!(picker.page == PickerTab::Hsv);
        assert_eq!(picker.zoom, 1.25);
        assert_eq!(picker.aci, None);

        let mut results = Vec::new();
        let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
        let output = h.frame(Vec::new(), &mut show);
        assert!(!h.ctx.memory(|memory| memory.has_focus(field)));
        text_rect(&output, &fields::hex_text(color_rgb(start)));
        let swatch_fill = rgb_color(color_rgb(start));
        assert_eq!(
            shapes(&output)
                .into_iter()
                .filter(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == swatch_fill))
                .count(),
            2
        );
        click_text(&mut h, "Apply", &mut show);
        assert_eq!(results, [PickerResult::Picked(start)]);
    }
}

#[test]
fn zero_alpha_is_kept_and_its_rgb_is_reported() {
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::from_rgba_unmultiplied([94, 98, 102, 0]);
    let mut outputs = Vec::new();
    let mut show = |ui: &mut Ui| {
        outputs.push(picker.show_with(ui, &PickerOptions::default()));
    };
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    // Previous shows the RGB, opaque.
    filled_rect(&output, SLATE, 240.0);
    click_text(&mut h, "Apply", &mut show);
    let out = *outputs
        .iter()
        .find(|o| o.result.is_some())
        .expect("applied");
    assert_eq!(out.result, Some(PickerResult::Picked(Color32::TRANSPARENT)));
    assert_eq!(out.rgba, Some([94, 98, 102, 0]));
    picker.set_start(Color32::TRANSPARENT);
    assert_eq!(picker.color(), Color32::TRANSPARENT);
}

#[test]
fn enter_commits_a_field_without_applying_and_apply_keeps_the_alpha() {
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(Color32::from_rgba_unmultiplied(10, 20, 30, 128));
    let field = picker.id.with("RGB");
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    h.frame(Vec::new(), &mut show);
    let rgb = h.ctx.read_response(field).expect("RGB field").rect.center();
    h.click(rgb, PointerButton::Primary, &mut show);
    h.frame(vec![Event::Text("47, 120, 208".to_owned())], &mut show);
    h.key(Key::Enter, &mut show);
    click_text(&mut h, "Apply", &mut show);
    assert_eq!(
        results,
        [PickerResult::Picked(Color32::from_rgba_unmultiplied(
            47, 120, 208, 128
        ))]
    );
}

#[test]
fn enter_only_activates_the_focused_control() {
    for (control, expected) in [
        ("Cancel", Some(PickerResult::Cancelled)),
        ("HSV", None),
        ("Previous", None),
        ("New", None),
        ("Apply", Some(PickerResult::Picked(AZURE))),
    ] {
        let mut h = Harness::new(default_size());
        let mut picker = ColorPicker::new(SLATE);
        picker.edit_rgb(color_rgb(AZURE));
        let id = picker.id;
        let mut results = Vec::new();
        let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
        h.frame(Vec::new(), &mut show);
        if matches!(control, "Previous" | "New") {
            // The captions sit above the focusable swatches.
            h.ctx
                .memory_mut(|memory| memory.request_focus(id.with(control)));
            h.frame(Vec::new(), &mut show);
        } else {
            focus_text(&mut h, control, &mut show);
        }
        h.key(Key::Enter, &mut show);
        assert_eq!(results, expected.as_slice(), "{control}");
        if control == "HSV" {
            assert!(picker.page == PickerTab::Hsv);
        }
        if control == "Previous" {
            assert_eq!(picker.rgb(), color_rgb(SLATE));
        }
    }
}

#[test]
fn enter_with_no_focused_control_does_nothing() {
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(AZURE);
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    assert!(h.ctx.memory(|memory| memory.focused()).is_none());
    h.key(Key::Enter, &mut show);
    assert!(results.is_empty());
}

#[test]
fn apply_without_an_edit_keeps_the_exact_start_color() {
    let start = Color32::from_rgba_unmultiplied(47, 120, 208, 128);
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(start);
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    click_text(&mut h, "Apply", &mut show);
    assert_eq!(results, [PickerResult::Picked(start)]);
}

#[test]
fn cancel_button_and_escape_discard_the_edit() {
    for button in [true, false] {
        let mut h = Harness::new(default_size());
        let mut picker = ColorPicker::new(SLATE);
        picker.edit_rgb(color_rgb(AZURE));
        let mut results = Vec::new();
        let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
        h.frame(Vec::new(), &mut show);
        if button {
            click_text(&mut h, "Cancel", &mut show);
        } else {
            h.key(Key::Escape, &mut show);
        }
        assert_eq!(results, [PickerResult::Cancelled]);
    }
}

#[test]
fn escape_closes_the_swatch_menu_first() {
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(SLATE);
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let swatch = filled_rect(&output, SLATE, 240.0);
    h.click(swatch.center(), PointerButton::Secondary, &mut show);
    let output = h.frame(Vec::new(), &mut show);
    text_rect(&output, "Copy RGB Values");
    h.key(Key::Escape, &mut show);
    let output = h.frame(Vec::new(), &mut show);
    assert!(texts(&output)
        .iter()
        .all(|(text, _)| *text != "Copy RGB Values"));
    h.key(Key::Escape, &mut show);
    assert_eq!(
        results,
        [PickerResult::Cancelled],
        "only the second Escape cancels"
    );
}

#[test]
fn open_host_dropdown_gets_escape_before_the_picker() {
    use crate::dropdown::Dropdown;

    let mut h = Harness::new(default_size() + egui::vec2(0.0, 100.0));
    let mut picker = ColorPicker::new(SLATE);
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| {
        Dropdown::new("host menu")
            .options(["One", "Two"])
            .selected(Some(0))
            .show(ui);
        results.extend(picker.show(ui));
    };
    h.frame(Vec::new(), &mut show);
    click_text(&mut h, "One", &mut show);
    assert!(crate::dropdown::dropdown_owns_escape(&h.ctx));
    h.key(Key::Escape, &mut show);
    h.frame(Vec::new(), &mut show);
    h.frame(Vec::new(), &mut show);
    assert!(!crate::dropdown::dropdown_owns_escape(&h.ctx));
    // Click Previous to return focus to the picker, then Escape can cancel it.
    let output = h.frame(Vec::new(), &mut show);
    let previous = filled_rect(&output, SLATE, 240.0);
    h.click(previous.center(), PointerButton::Primary, &mut show);
    h.key(Key::Escape, &mut show);
    assert_eq!(results, [PickerResult::Cancelled]);
}

#[test]
fn two_pickers_keep_their_fields_and_shortcuts_independent() {
    let size = default_size();
    let mut h = Harness::new(egui::vec2(size.x * 2.0 + 20.0, size.y));
    let mut first = ColorPicker::new(SLATE);
    let mut second = ColorPicker::new(Color32::YELLOW);
    let second_hex = second.id.with("Hex");
    let mut results = [Vec::new(), Vec::new()];
    let mut show = |ui: &mut Ui| {
        for (i, picker) in [&mut first, &mut second].into_iter().enumerate() {
            let rect = Rect::from_min_size(egui::pos2(i as f32 * (size.x + 20.0), 0.0), size);
            let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
            results[i].extend(picker.show(&mut child));
        }
    };
    h.frame(Vec::new(), &mut show);
    h.frame(Vec::new(), &mut show);
    let at = h
        .ctx
        .read_response(second_hex)
        .expect("second Hex field")
        .rect
        .center();
    h.click(at, PointerButton::Primary, &mut show);
    h.frame(vec![Event::Text("#2F78D0".to_owned())], &mut show);
    h.key(Key::Enter, &mut show);
    h.key(Key::Escape, &mut show);
    assert!(results[0].is_empty());
    assert_eq!(results[1], [PickerResult::Cancelled]);
    assert_eq!(first.rgb(), color_rgb(SLATE));
    assert_eq!(second.rgb(), color_rgb(AZURE));
}

#[test]
fn previous_and_new_share_copy_and_new_accepts_paste() {
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(SLATE);
    picker.edit_rgb(color_rgb(AZURE));
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let previous = filled_rect(&output, SLATE, 240.0).center();
    let new = filled_rect(&output, AZURE, 240.0).center();
    h.click(previous, PointerButton::Secondary, &mut show);
    let output = h.frame(Vec::new(), &mut show);
    assert!(texts(&output)
        .iter()
        .all(|(text, _)| *text != "Paste RGB Values"));
    let copied = click_text(&mut h, "Copy RGB Values", &mut show);
    assert!(copied.platform_output.commands.iter().any(|command| {
        matches!(command, egui::OutputCommand::CopyText(text) if text == "94, 98, 102")
    }));
    h.click(new, PointerButton::Secondary, &mut show);
    let output = h.frame(Vec::new(), &mut show);
    text_rect(&output, "Copy RGB Values");
    text_rect(&output, "Paste RGB Values");
    h.key(Key::Escape, &mut show);
    h.click(new, PointerButton::Primary, &mut show);
    h.frame(vec![Event::Paste("12, 34, 56".to_owned())], &mut show);
    click_text(&mut h, "Apply", &mut show);
    assert_eq!(
        results,
        [PickerResult::Picked(Color32::from_rgb(12, 34, 56))]
    );
}

#[test]
fn palette_pick_applies_the_resolved_color() {
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(SLATE);
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    click_text(&mut h, "ACI", &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let blue = filled_rect(&output, Color32::BLUE, 100.0);
    h.click(blue.center(), PointerButton::Primary, &mut show);
    click_text(&mut h, "Apply", &mut show);
    assert_eq!(results, [PickerResult::Picked(Color32::BLUE)]);
}

#[test]
fn the_crayon_pick_is_named_and_applies() {
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(Color32::from_rgb(1, 2, 3));
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    click_text(&mut h, "Crayon", &mut show);
    let output = h.frame(Vec::new(), &mut show);
    text_rect(&output, "No crayon picked");
    let (_, lip) = texts(&output)
        .into_iter()
        .find(|(text, _)| text.ends_with(" crayons"))
        .unwrap();
    h.click(
        lip.center() - egui::vec2(0.0, 24.0),
        PointerButton::Primary,
        &mut show,
    );
    let output = h.frame(Vec::new(), &mut show);
    text_rect(&output, "crayon");
    click_text(&mut h, "Apply", &mut show);
    let [PickerResult::Picked(color)] = results.as_slice() else {
        panic!("Expected a crayon color, got {results:?}");
    };
    text_rect(
        &output,
        crayon_box::name_of(*color).expect("the picked crayon has a name"),
    );
}

#[test]
fn recent_row_keeps_nine_centered_slots_below_the_values() {
    let mut h = Harness::new(default_size_with_recent());
    let mut picker = ColorPicker::new(SLATE);
    let colors: [Color32; 10] = std::array::from_fn(|index| Color32::from_rgb(20, index as u8, 42));
    for recent in [&colors[..], &colors[..2], &colors[..0]] {
        let mut show = |ui: &mut Ui| {
            picker.show_with_recent(ui, recent);
        };
        h.frame(Vec::new(), &mut show);
        let output = h.frame(Vec::new(), &mut show);
        let heading = text_rect(&output, "Recent Colors");
        assert!(text_rect(&output, "Hex").bottom() < heading.top());
        assert!(texts(&output)
            .iter()
            .all(|(text, _)| *text != "Saved Colors"));
        let slots: Vec<_> = shapes(&output)
            .into_iter()
            .filter_map(|shape| match shape {
                Shape::Rect(rect)
                    if rect.stroke.width > 0.0
                        && rect.rect.size() == crate::swatch::SWATCH_SIZE
                        && rect.rect.top() >= heading.bottom() =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect();
        assert_eq!(slots.len(), 9);
        assert_eq!((slots[0].left() + slots[8].right()) / 2.0, h.size.x / 2.0);
        assert!(slots[8].bottom() < h.size.y - manager_window::FOOTER_HEIGHT);
        for (i, rect) in slots.iter().enumerate() {
            assert_eq!(rect.left() - slots[0].left(), i as f32 * 42.0);
            assert_eq!(rect.top(), slots[0].top());
            let fill = recent.get(i).copied().unwrap_or(Color32::TRANSPARENT);
            assert!(shapes(&output).into_iter().any(|shape| {
                matches!(shape, Shape::Rect(r) if r.rect == *rect && r.fill == fill)
            }));
        }
    }
}

#[test]
fn recent_and_plain_sizes_leave_the_same_pick_area() {
    let frame = |size, recent| {
        let mut h = Harness::new(size);
        let mut picker = ColorPicker::new(SLATE);
        let mut show = |ui: &mut Ui| {
            if recent {
                picker.show_with_recent(ui, &[AZURE]);
            } else {
                picker.show(ui);
            }
        };
        h.frame(Vec::new(), &mut show);
        let output = h.frame(Vec::new(), &mut show);
        assert_eq!(
            texts(&output)
                .iter()
                .any(|(text, _)| *text == "Recent Colors"),
            recent
        );
        if !recent {
            assert!(!shapes(&output).into_iter().any(|shape| {
                matches!(shape, Shape::Rect(rect) if rect.rect.size() == crate::swatch::SWATCH_SIZE)
            }));
        }
        shapes(&output)
            .into_iter()
            .find_map(|shape| match shape {
                Shape::Rect(rect)
                    if rect.rect.width() > 400.0
                        && rect.corner_radius.nw == manager_window::FRAME_RADIUS as u8
                        && rect.stroke.width > 0.0 =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .expect("picker page outline")
    };
    let (plain, recent) = (frame(default_size(), false), frame(default_size_with_recent(), true));
    // Window sizes are whole points and the rows are not, so allow a fraction.
    assert!(
        (plain.top() - recent.top()).abs() < 0.5
            && (plain.bottom() - recent.bottom()).abs() < 0.5,
        "{plain:?} and {recent:?}"
    );
    let (plain, recent) = (frame(min_window_size(), false), frame(min_window_size_with_recent(), true));
    // Window sizes are whole points and the rows are not, so allow a fraction.
    assert!(
        (plain.top() - recent.top()).abs() < 0.5
            && (plain.bottom() - recent.bottom()).abs() < 0.5,
        "{plain:?} and {recent:?}"
    );
}

#[test]
fn a_recent_click_updates_the_draft_and_only_switches_away_from_aci() {
    for (page, next) in [
        (PickerTab::Aci, PickerTab::Rgb),
        (PickerTab::Hsv, PickerTab::Hsv),
    ] {
        let mut h = Harness::new(default_size_with_recent());
        let start = Color32::from_rgba_unmultiplied(10, 20, 30, 128);
        let mut picker = ColorPicker::new(start);
        picker.page = page;
        let recent = [SLATE, AZURE];
        let mut results = Vec::new();
        let mut show = |ui: &mut Ui| results.extend(picker.show_with_recent(ui, &recent));
        h.frame(Vec::new(), &mut show);
        let output = h.frame(Vec::new(), &mut show);
        let swatch = filled_rect(&output, AZURE, 34.0);
        h.click(swatch.center(), PointerButton::Primary, &mut show);
        let expected = Color32::from_rgba_unmultiplied(47, 120, 208, 128);
        assert_eq!(picker.color(), expected);
        assert!(picker.page == next);
        assert_eq!(picker.start, start);
        assert!(results.is_empty());
        assert_eq!(recent, [SLATE, AZURE]);

        let mut show = |ui: &mut Ui| results.extend(picker.show_with_recent(ui, &recent));
        click_text(&mut h, "Apply", &mut show);
        assert_eq!(results, [PickerResult::Picked(expected)]);
    }
}

#[test]
fn recent_swatch_has_no_hint_and_no_menu() {
    let mut h = Harness::new(default_size_with_recent());
    let mut picker = ColorPicker::new(SLATE);
    let mut show = |ui: &mut Ui| {
        picker.show_with_recent(ui, &[AZURE]);
    };
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let swatch = filled_rect(&output, AZURE, 34.0).center();
    h.frame(vec![Event::PointerMoved(swatch)], &mut show);
    h.time += f64::from(h.ctx.global_style().interaction.tooltip_delay) + 0.2;
    h.frame(Vec::new(), &mut show);
    let hint = h.frame(Vec::new(), &mut show);
    assert!(texts(&hint)
        .iter()
        .all(|(text, _)| !text.starts_with("47, 120, 208\n")));
    h.click(swatch, PointerButton::Secondary, &mut show);
    let menu = h.frame(Vec::new(), &mut show);
    assert!(texts(&menu)
        .iter()
        .all(|(text, _)| *text != "Copy RGB Values"));
}

#[test]
fn page_frame_value_row_and_footer_keep_their_places_at_minimum_size() {
    let size = min_window_size();
    let mut expected: Option<[Rect; 2]> = None;
    for page in [
        PickerTab::Rgb,
        PickerTab::Hsv,
        PickerTab::Aci,
        PickerTab::Crayon,
    ] {
        let mut h = Harness::new(size);
        let mut picker = ColorPicker::new(AZURE);
        picker.page = page;
        let mut show = |ui: &mut Ui| {
            picker.show(ui);
        };
        h.frame(Vec::new(), &mut show);
        let output = h.frame(Vec::new(), &mut show);
        let previous = text_rect(&output, "Previous");
        let frame = shapes(&output)
            .into_iter()
            .find_map(|shape| match shape {
                Shape::Rect(r)
                    if r.corner_radius.nw == manager_window::FRAME_RADIUS as u8
                        && r.stroke.width > 0.0 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("picker page outline");
        assert!((frame.left() - manager_window::MARGIN).abs() < 0.5);
        assert!((frame.right() - (size.x - manager_window::MARGIN)).abs() < 0.5);
        assert!((previous.left() - frame.left() - FRAME_MARGIN).abs() < 6.0);
        let hex = text_rect(&output, "Hex");
        let cancel = text_rect(&output, "Cancel");
        let apply = text_rect(&output, "Apply");
        assert!(hex.top() > frame.bottom());
        assert!(cancel.right() < apply.left());
        assert!((cancel.center().y - apply.center().y).abs() < 0.5);
        let expected_x = size.x - manager_window::MARGIN - manager_window::FOOTER_BUTTON.x / 2.0;
        assert!((apply.center().x - expected_x).abs() < 0.5);
        let separator_y = size.y - manager_window::FOOTER_HEIGHT;
        assert!(shapes(&output).into_iter().any(|shape| {
            matches!(shape, Shape::LineSegment { points: [a, b], .. }
                if (a.y - separator_y).abs() < 0.5 && (b.x - a.x - size.x).abs() < 0.5)
        }));
        if let Some([old_hex, old_apply]) = expected {
            assert!((old_hex.min - hex.min).length() < 0.5);
            assert!((old_apply.min - apply.min).length() < 0.5);
        }
        expected = Some([hex, apply]);
    }
}

#[test]
fn a_zoomed_window_keeps_every_field_inside() {
    for page in [PickerTab::Rgb, PickerTab::Crayon] {
        let size = egui::vec2(DEFAULT_WINDOW_SIZE[0], 650.0);
        let mut h = Harness::new(size);
        let mut picker = ColorPicker::new(AZURE);
        picker.page = page;
        picker.zoom = 1.25;
        let fields = ["RGB", "Hex", "ACI"].map(|label| picker.id.with(label));
        let mut show = |ui: &mut Ui| {
            picker.show(ui);
        };
        h.frame(Vec::new(), &mut show);
        h.frame(Vec::new(), &mut show);
        for field in fields {
            let rect = h
                .ctx
                .read_response(field)
                .expect("value field stays visible")
                .rect;
            assert!(
                rect.right() <= size.x
                    && rect.bottom() <= size.y - manager_window::FOOTER_HEIGHT * 1.25
            );
        }
    }
}

#[test]
fn a_small_window_scrolls_the_body_above_a_fixed_footer() {
    let size = egui::vec2(300.0, 225.0);
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    let mut h = Harness::new(size);
    crate::theme::apply_text_scale(&h.ctx, crate::theme::TextScale::new(150));
    let mut picker = ColorPicker::new(AZURE);
    picker.zoom = 1.25;
    let aci = picker.id.with("ACI");
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    for _ in 0..4 {
        h.frame(Vec::new(), &mut show);
    }
    let top = h.frame(vec![Event::PointerMoved(screen.center())], &mut show);
    assert!(screen.contains(text_rect(&top, "Apply").center()));
    assert!(!texts(&top)
        .iter()
        .any(|(label, rect)| *label == "Hex" && screen.contains(rect.center())));

    for delta in [egui::vec2(0.0, -2000.0), egui::vec2(-2000.0, 0.0)] {
        h.frame(
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            }],
            &mut show,
        );
        for _ in 0..8 {
            h.frame(Vec::new(), &mut show);
        }
        if delta.y != 0.0 {
            // The value row's last line, above the footer.
            let field = h.ctx.read_response(aci).expect("ACI field").interact_rect;
            assert!(
                field.is_positive() && screen.contains_rect(field),
                "{field:?}"
            );
        }
    }

    let bottom = h.frame(Vec::new(), &mut show);
    // Apply has not moved.
    let apply = text_rect(&bottom, "Apply").center();
    assert_eq!(apply, text_rect(&top, "Apply").center());
    h.click(apply, PointerButton::Primary, &mut show);
    assert_eq!(results, [PickerResult::Picked(AZURE)]);
}

#[test]
fn typed_values_parse() {
    use fields::{hex_text, parse_hex, parse_rgb};
    assert_eq!(parse_rgb("47, 120, 208"), Some([47, 120, 208]));
    assert_eq!(parse_rgb("rgb(94,181,65)"), Some([94, 181, 65]));
    assert_eq!(parse_rgb("47 120 208 255"), Some([47, 120, 208]));
    assert_eq!(parse_rgb("47, 120"), None);
    assert_eq!(parse_rgb("300, 20, 30"), None);
    assert_eq!(parse_hex("#2F78D0"), Some(color_rgb(AZURE)));
    assert_eq!(parse_hex(" 2f78d0 "), Some(color_rgb(AZURE)));
    assert_eq!(parse_hex("#fa0"), Some([255, 170, 0]));
    assert_eq!(parse_hex("#2F78"), None);
    assert_eq!(parse_hex("#GGGGGG"), None);
    assert_eq!(hex_text(color_rgb(AZURE)), "#2F78D0");
    assert_eq!(exact_aci([255, 0, 0]), Some(1));
    assert_eq!(exact_aci(color_rgb(AZURE)), None);
}

mod host;

/// The outline of the page frame under the tabs.
fn frame_outline(output: &FullOutput) -> Rect {
    shapes(output)
        .into_iter()
        .find_map(|shape| match shape {
            Shape::Rect(r)
                if r.corner_radius.nw == manager_window::FRAME_RADIUS as u8
                    && r.stroke.width > 0.0 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("picker page outline")
}

/// The top edge of every swatch-sized rectangle: the Recent and Saved slots.
fn swatch_tops(output: &FullOutput) -> Vec<f32> {
    shapes(output)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Rect(r) if r.rect.size() == crate::swatch::SWATCH_SIZE => Some(r.rect.top()),
            _ => None,
        })
        .collect()
}

/// The highest of `tops` at or below `y`.
fn first_top_below(tops: &[f32], y: f32) -> f32 {
    tops.iter()
        .copied()
        .filter(|top| *top >= y)
        .fold(f32::INFINITY, f32::min)
}

/// The rows under the tabs keep the original page's spacing: the item
/// spacing egui puts between rows, the 6 point page gap before the value row
/// and before Recent Colors, 2 points above each strip's swatches, and 10
/// points from Recent Colors to Saved Colors. Each caption is as tall as its
/// own label, so no height is assumed.
#[test]
fn rows_below_the_tabs_follow_the_original_spacing() {
    let mut h = Harness::new(egui::vec2(480.0, 637.0));
    let mut picker = ColorPicker::new(SLATE);
    let options = PickerOptions::default()
        .status("Linked -- ACI 5")
        .linked(true)
        .recent(&[])
        .saved(&[]);
    let mut show = |ui: &mut Ui| {
        picker.show_with(ui, &options);
    };
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let space = h.ctx.global_style().spacing.item_spacing.y;

    let status = text_rect(&output, "Linked -- ACI 5");
    let tab = text_rect(&output, "RGB");
    let tab_height = tab.height() + 12.0;
    let tab_top = tab.center().y - tab_height / 2.0;
    assert!(
        (tab_top - (status.bottom() + space)).abs() < 0.5,
        "tabs at {tab_top} below {status:?}"
    );

    let frame = frame_outline(&output);
    assert!(
        (frame.top() - (tab_top + tab_height + space)).abs() < 0.5,
        "frame at {frame:?} under the tabs at {tab_top}"
    );

    let value = h
        .ctx
        .read_response(picker.id.with("RGB"))
        .expect("RGB field")
        .rect;
    assert!(
        (value.top() - (frame.bottom() + space + ROW_GAP)).abs() < 0.5,
        "value row at {value:?} under {frame:?}"
    );
    assert!(
        (value.height() - crate::spacing::ROW_CONTROL_HEIGHT).abs() < 0.5,
        "value row is {value:?}"
    );

    let recent = text_rect(&output, "Recent Colors");
    assert!(
        (recent.top() - (value.bottom() + space + ROW_GAP)).abs() < 0.5,
        "Recent Colors at {recent:?} under {value:?}"
    );
    let tops = swatch_tops(&output);
    let recent_top = first_top_below(&tops, recent.bottom());
    assert!(
        (recent_top - (recent.bottom() + space + 2.0)).abs() < 0.5,
        "Recent swatches at {recent_top} under {recent:?}"
    );

    let saved = text_rect(&output, "Saved Colors");
    let recent_bottom = recent_top + crate::swatch::SWATCH_SIZE.y;
    assert!(
        (saved.top() - (recent_bottom + space + STRIP_GAP)).abs() < 0.5,
        "Saved Colors at {saved:?} under the Recent row ending {recent_bottom}"
    );
    let saved_top = first_top_below(&tops, saved.bottom());
    assert!(
        (saved_top - (saved.bottom() + space + 2.0)).abs() < 0.5,
        "Saved swatches at {saved_top} under {saved:?}"
    );
}

/// At 125% in the default full window, the page fits the width and needs no
/// scroll area, the Recent row keeps all nine slots, and nothing runs past the
/// right edge. The tab row keeps its size at every zoom, as the original did.
#[test]
fn the_default_full_window_at_125_percent_fits_without_a_scroll() {
    let [width, height] = DEFAULT_FULL_WINDOW_SIZE;
    let size = egui::vec2(width, height);
    let mut h = Harness::new(size);
    let mut picker = ColorPicker::new(SLATE);
    picker.set_zoom(1.25);
    let recent = [AZURE, SLATE, AZURE, SLATE, AZURE, SLATE, AZURE, SLATE, AZURE];
    let saved = [SavedColor {
        color: SLATE,
        pinned: false,
    }; 12];
    let options = PickerOptions::default()
        .status("Linked -- ACI 5")
        .linked(true)
        .recent(&recent)
        .saved(&saved);
    let mut show = |ui: &mut Ui| {
        picker.show_with(ui, &options);
    };
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);


    for (label, rect) in texts(&output) {
        assert!(
            rect.right() <= width + 0.5,
            "{label:?} runs past the right edge: {rect:?}"
        );
    }
    let slot_size = crate::swatch::SWATCH_SIZE * 1.25;
    let slots: Vec<Rect> = shapes(&output)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Rect(r) if (r.rect.size() - slot_size).length() < 0.5 => Some(r.rect),
            _ => None,
        })
        .collect();
    assert!(
        slots.iter().all(|rect| rect.right() <= width + 0.5),
        "a swatch runs past the right edge: {slots:?}"
    );
    // Each swatch paints more than one rectangle, so count distinct left edges.
    let first_row = slots.iter().map(|rect| rect.top()).fold(f32::INFINITY, f32::min);
    let mut lefts: Vec<f32> = slots
        .iter()
        .filter(|rect| (rect.top() - first_row).abs() < 0.5)
        .map(|rect| rect.left())
        .collect();
    lefts.sort_by(f32::total_cmp);
    lefts.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    assert_eq!(lefts.len(), 9, "Recent Colors keeps nine slots");
}

/// The open tab's own fill covers its bottom edge where it joins the page, so
/// no line shows there, as in the original attached tab.
#[test]
fn the_open_tab_has_no_line_where_it_joins_the_page() {
    let mut h = Harness::new(egui::vec2(480.0, 637.0));
    let mut picker = ColorPicker::new(SLATE);
    let mut show = |ui: &mut Ui| {
        picker.show(ui);
    };
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let tab = text_rect(&output, "RGB");
    let tab_bottom = tab.center().y + (tab.height() + 12.0) / 2.0;
    let fill = h.ctx.global_style().visuals.extreme_bg_color;
    let seam = shapes(&output)
        .into_iter()
        .find_map(|shape| match shape {
            Shape::Rect(r) if r.fill == fill && r.rect.height() <= 3.0 => Some(r.rect),
            _ => None,
        })
        .expect("a seam in the open tab's fill");
    assert!(
        (seam.bottom() - (tab_bottom + 2.0)).abs() < 0.5,
        "seam {seam:?} against the tab bottom {tab_bottom}"
    );
}

/// The Crayon name line is centered in its row less the spacing under it, as
/// the original's name row was, so the text does not sit a point low.
#[test]
fn the_crayon_name_is_centered_in_its_row_above_the_values() {
    let mut h = Harness::new(egui::vec2(480.0, 637.0));
    let mut picker = ColorPicker::new(SLATE);
    picker.preset(PickerTab::Crayon, SLATE);
    let mut show = |ui: &mut Ui| {
        picker.show(ui);
    };
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let space = h.ctx.global_style().spacing.item_spacing.y;
    let frame = frame_outline(&output);
    let name = text_rect(&output, "Slate");
    let row_top = frame.bottom() + space + ROW_GAP;
    let centre = row_top + (NAME_ROW_H - space) / 2.0;
    assert!(
        (name.center().y - centre).abs() < 0.5,
        "name centred at {} not {centre}",
        name.center().y
    );
}


/// Bottoms of every swatch-sized rectangle at `zoom`.
fn swatch_bottoms(output: &FullOutput, zoom: f32) -> Vec<f32> {
    let size = crate::swatch::SWATCH_SIZE * zoom;
    shapes(output)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Rect(r) if (r.rect.size() - size).length() < 0.6 => Some(r.rect.bottom()),
            _ => None,
        })
        .collect()
}

/// No line is left visible where the open tab joins the page: the tab's
/// bottom edge and the frame's top edge are each painted over, under the
/// open tab, at several points across it. Probes that find no later fill
/// fail the test.
#[test]
fn no_line_is_left_at_the_open_tab_join() {
    let mut h = Harness::new(egui::vec2(480.0, 637.0));
    let mut picker = ColorPicker::new(SLATE);
    let mut show = |ui: &mut Ui| {
        picker.show(ui);
    };
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let tab = text_rect(&output, "RGB");
    let tab_bottom = tab.center().y + (tab.height() + 12.0) / 2.0;
    let frame = frame_outline(&output);
    let fill = h.ctx.global_style().visuals.extreme_bg_color;
    let all = shapes(&output);
    let tab_line = all
        .iter()
        .position(|s| {
            matches!(s, Shape::Rect(r) if r.stroke.width > 0.0 && r.fill == fill
                && (r.rect.bottom() - tab_bottom).abs() < 0.5)
        })
        .expect("the open tab's outline");
    let frame_line = all
        .iter()
        .position(|s| matches!(s, Shape::Rect(r) if r.rect == frame && r.stroke.width > 0.0))
        .expect("the page frame's outline");
    for x in [tab.left() + 2.0, tab.center().x, tab.right() - 2.0] {
        for (y, line) in [(tab_bottom + 0.5, tab_line), (frame.top() + 0.5, frame_line)] {
            let probe = Pos2::new(x, y);
            let covered = all[line + 1..].iter().any(|s| {
                matches!(s, Shape::Rect(r) if r.fill.a() > 0 && r.rect.contains(probe))
            });
            assert!(covered, "a line is left visible at {probe:?}");
        }
    }
}

/// At every zoom and window in the matrix, every supplied swatch sits above
/// the footer. A window too short for that scrolls, and scrolling to the end
/// brings the last row to the footer's top. The default window never scrolls,
/// and nothing runs past its right edge.
#[test]
fn every_swatch_clears_the_footer_or_scrolls_to_it() {
    let [dw, dh] = DEFAULT_FULL_WINDOW_SIZE;
    let windows = [
        ("default", egui::vec2(dw, dh)),
        ("full minimum", full_min_window_size()),
        ("plain minimum", min_window_size()),
    ];
    let recent = [AZURE; 9];
    let saved = [SavedColor {
        color: SLATE,
        pinned: false,
    }; 20];
    for (name, size) in windows {
        for zoom in [0.8f32, 0.9, 1.0, 1.1, 1.25] {
            let mut h = Harness::new(size);
            let mut picker = ColorPicker::new(SLATE);
            picker.set_zoom(zoom);
            let options = PickerOptions::default()
                .status("Linked -- ACI 5")
                .linked(true)
                .recent(&recent)
                .saved(&saved);
            let mut show = |ui: &mut Ui| {
                picker.show_with(ui, &options);
            };
            h.frame(Vec::new(), &mut show);
            let output = h.frame(Vec::new(), &mut show);
            let footer_top = size.y - manager_window::FOOTER_HEIGHT * zoom;
            let lowest = |output: &FullOutput| {
                swatch_bottoms(output, zoom)
                    .into_iter()
                    .fold(f32::MIN, f32::max)
            };
            let before = lowest(&output);
            let case = format!("{name} at {zoom}");
            if name == "default" {
                for (label, rect) in texts(&output) {
                    assert!(rect.right() <= size.x + 0.5, "{case}: {label:?} at {rect:?}");
                }
            }
            if before <= footer_top + 0.5 {
                continue;
            }
            assert_ne!(name, "default", "{case}: the default window scrolled");
            // The body must scroll: wheel to the end, then the last row is at the footer.
            let pointer = Pos2::new(size.x / 2.0, footer_top / 2.0);
            h.frame(vec![Event::PointerMoved(pointer)], &mut show);
            for _ in 0..4 {
                h.frame(
                    vec![Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -5000.0),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                        modifiers: Modifiers::NONE,
                    }],
                    &mut show,
                );
                for _ in 0..8 {
                    h.frame(Vec::new(), &mut show);
                }
            }
            let end = h.frame(Vec::new(), &mut show);
            let last = lowest(&end);
            assert!(
                last <= footer_top + 0.5 && footer_top - last < 1.5,
                "{case}: scrolled to the end, the last row ends at {last}, footer at {footer_top}"
            );
        }
    }
}



/// Sends a wheel movement of `delta` over the picker, after a pointer move onto it.
fn wheel<F: FnMut(&mut Ui)>(h: &mut Harness, show: &mut F, delta: egui::Vec2) {
    let at = Pos2::new(120.0, 120.0);
    h.frame(vec![Event::PointerMoved(at)], show);
    for _ in 0..4 {
        h.frame(
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: delta * 1000.0,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            }],
            show,
        );
        for _ in 0..8 {
            h.frame(Vec::new(), show);
        }
    }
}

/// A window narrower than the reflow width measured before any scrollbar
/// scrolls sideways, and its page reaches the right edge.
#[test]
fn a_narrow_window_scrolls_sideways_to_the_right_edge() {
    let size = egui::vec2(340.0, 560.0);
    let mut h = Harness::new(size);
    let mut picker = ColorPicker::new(SLATE);
    let mut show = |ui: &mut Ui| {
        picker.show(ui);
    };
    h.frame(Vec::new(), &mut show);
    let before = frame_outline(&h.frame(Vec::new(), &mut show));
    assert!(before.right() > size.x, "the page should start cut off: {before:?}");
    wheel(&mut h, &mut show, egui::vec2(-1.0, 0.0));
    let after = frame_outline(&h.frame(Vec::new(), &mut show));
    assert!(
        after.right() <= size.x + 0.5 && after.left() < before.left(),
        "sideways scroll did not reach the right edge: {before:?} to {after:?}"
    );
}

/// The full minimum at 125% fits its width without a scrollbar, so a
/// sideways wheel movement moves nothing.
#[test]
fn the_full_minimum_at_125_percent_has_no_horizontal_bar() {
    let mut h = Harness::new(full_min_window_size());
    let mut picker = ColorPicker::new(SLATE);
    picker.set_zoom(1.25);
    let recent = [AZURE; 9];
    let saved = [SavedColor { color: SLATE, pinned: false }; 20];
    let options = PickerOptions::default()
        .status("Linked -- ACI 5")
        .linked(true)
        .recent(&recent)
        .saved(&saved);
    let mut show = |ui: &mut Ui| {
        picker.show_with(ui, &options);
    };
    h.frame(Vec::new(), &mut show);
    let page = |output: &FullOutput| {
        shapes(output)
            .into_iter()
            .find_map(|shape| match shape {
                Shape::Rect(r) if r.rect.width() > 400.0 && r.stroke.width > 0.0 => Some(r.rect),
                _ => None,
            })
            .expect("picker page outline")
    };
    let before = page(&h.frame(Vec::new(), &mut show));
    wheel(&mut h, &mut show, egui::vec2(-1.0, 0.0));
    let after = page(&h.frame(Vec::new(), &mut show));
    // Hovering shows the vertical bar, which narrows the page on the right, so
    // only the left and top edges are compared: a sideways wheel must not move them.
    assert!(
        (before.left() - after.left()).abs() < 0.5 && (before.top() - after.top()).abs() < 0.5,
        "a sideways wheel moved the page: {before:?} to {after:?}"
    );
}

/// The Crayon box's count lip, the band under the box, sits inside the page
/// and above the footer at the review's cases: the box shrinks to fit
/// rather than being cut off top and bottom.
#[test]
fn the_crayon_box_fits_its_page_near_the_pick_floor() {
    let cases = [
        (DEFAULT_FULL_WINDOW_SIZE, 1.25f32),
        (DEFAULT_FULL_WINDOW_SIZE, 1.5),
        ([480.0, 447.0], 1.0),
    ];
    for ([w, h], zoom) in cases {
        let size = egui::vec2(w, h);
        let mut h_ = Harness::new(size);
        let mut picker = ColorPicker::new(SLATE);
        picker.preset(PickerTab::Crayon, SLATE);
        picker.set_zoom(zoom);
        let recent = [AZURE; 9];
        let saved = [SavedColor { color: SLATE, pinned: false }; 20];
        let options = PickerOptions::default()
            .status("Linked -- ACI 5")
            .recent(&recent)
            .saved(&saved);
        let mut show = |ui: &mut Ui| {
            picker.show_with(ui, &options);
        };
        h_.frame(Vec::new(), &mut show);
        let output = h_.frame(Vec::new(), &mut show);
        let case = format!("{w} x {h} at {zoom}");
        let page = shapes(&output)
            .into_iter()
            .find_map(|shape| match shape {
                Shape::Rect(r) if r.rect.width() > 400.0 && r.stroke.width > 0.0 => Some(r.rect),
                _ => None,
            })
            .expect("picker page outline");
        let footer_top = size.y - manager_window::FOOTER_HEIGHT * zoom;
        let (_, count) = texts(&output)
            .into_iter()
            .find(|(text, _)| text.ends_with(" crayons"))
            .unwrap_or_else(|| panic!("{case}: no crayon count"));
        // The lip is the framed band that holds the count text.
        let lip = shapes(&output)
            .into_iter()
            .filter_map(|shape| match shape {
                Shape::Rect(r)
                    if r.stroke.width > 0.0 && r.rect.contains(count.center()) =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .min_by(|a, b| a.area().total_cmp(&b.area()))
            .unwrap_or_else(|| panic!("{case}: no lip around the count"));
        assert!(
            lip.top() >= page.top() && lip.bottom() <= page.bottom(),
            "{case}: the lip {lip:?} is outside the page {page:?}"
        );
        assert!(
            lip.bottom() <= footer_top + 0.5,
            "{case}: the lip {lip:?} runs under the footer at {footer_top}"
        );
    }
}

#[test]
fn a_color_only_reopen_uses_the_exact_palette_entry_or_none() {
    let mut picker = ColorPicker::new(SLATE);
    picker.page = PickerTab::Aci;
    picker.set_start(Color32::from_rgb(255, 0, 0));
    assert_eq!(picker.aci, Some(1));
    picker.set_start(Color32::from_rgb(255, 255, 255));
    assert_eq!(picker.aci, Some(7), "duplicate white resolves to the lowest index");
    picker.set_start(AZURE);
    assert_eq!(picker.aci, None, "a color with no exact palette entry stays unset");
}
