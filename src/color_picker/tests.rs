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
fn enter_commits_the_field_and_keeps_starting_alpha() {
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
        ("New", Some(PickerResult::Picked(AZURE))),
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
            h.ctx.memory_mut(|memory| memory.request_focus(id.with(control)));
            h.frame(Vec::new(), &mut show);
        } else {
            focus_text(&mut h, control, &mut show);
        }
        h.key(Key::Enter, &mut show);
        assert_eq!(results, expected.as_slice(), "{control}");
        if control == "HSV" {
            assert!(picker.page == Page::Hsv);
        }
        if control == "Previous" {
            assert_eq!(picker.rgb(), color_rgb(SLATE));
        }
    }
}

#[test]
fn cancel_click_wins_over_enter_in_the_same_frame() {
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(AZURE);
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let pos = text_rect(&output, "Cancel").center();
    let pointer = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.frame(vec![Event::PointerMoved(pos)], &mut show);
    h.frame(vec![pointer(true)], &mut show);
    h.frame(
        vec![
            Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
            pointer(false),
        ],
        &mut show,
    );
    assert_eq!(results, [PickerResult::Cancelled]);
}

#[test]
fn enter_with_no_focused_control_applies() {
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(AZURE);
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    h.frame(Vec::new(), &mut show);
    assert!(h.ctx.memory(|memory| memory.focused()).is_none());
    h.key(Key::Enter, &mut show);
    assert_eq!(results, [PickerResult::Picked(AZURE)]);
}

#[test]
fn enter_on_a_rejected_value_keeps_the_picker_open() {
    for (label, text) in [
        ("RGB", "300, 20, 30"),
        ("RGB", "300, 20, 30, 40"),
        ("RGB", "10, 20, 30, 40"),
        ("Hex", "#12"),
        ("ACI", "0"),
    ] {
        let mut h = Harness::new(default_size());
        let mut picker = ColorPicker::new(SLATE);
        let id = picker.id.with(label);
        let mut results = Vec::new();
        let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
        h.frame(Vec::new(), &mut show);
        h.frame(Vec::new(), &mut show);
        let field = h.ctx.read_response(id).expect("value field").rect.center();
        h.click(field, PointerButton::Primary, &mut show);
        h.frame(vec![Event::Text(text.to_owned())], &mut show);
        h.key(Key::Enter, &mut show);
        assert!(results.is_empty(), "{label} accepted {text:?}");
        assert_eq!(picker.rgb(), color_rgb(SLATE));
    }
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
fn zero_starting_alpha_applies_as_opaque_with_or_without_an_edit() {
    for edit in [None, Some(AZURE)] {
        let mut h = Harness::new(default_size());
        let mut picker = ColorPicker::new(Color32::TRANSPARENT);
        if let Some(color) = edit {
            picker.edit_rgb(color_rgb(color));
        }
        let mut results = Vec::new();
        let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
        h.frame(Vec::new(), &mut show);
        click_text(&mut h, "Apply", &mut show);
        assert_eq!(
            results,
            [PickerResult::Picked(edit.unwrap_or(Color32::BLACK))]
        );
    }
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
    assert!(results[0].is_empty());
    assert_eq!(results[1], [PickerResult::Picked(AZURE)]);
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
    h.key(Key::Enter, &mut show);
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
fn page_frame_value_row_and_footer_keep_their_places_at_minimum_size() {
    let size = min_window_size();
    let mut expected: Option<[Rect; 2]> = None;
    for page in [Page::Rgb, Page::Hsv, Page::Aci, Page::Crayons] {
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
    for page in [Page::Rgb, Page::Crayons] {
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
fn a_small_window_scrolls_from_the_page_to_the_footer() {
    let size = egui::vec2(300.0, 225.0);
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    let mut h = Harness::new(size);
    crate::theme::apply_text_scale(&h.ctx, crate::theme::TextScale::new(150));
    let mut picker = ColorPicker::new(AZURE);
    picker.zoom = 1.25;
    let mut results = Vec::new();
    let mut show = |ui: &mut Ui| results.extend(picker.show(ui));
    for _ in 0..4 {
        h.frame(Vec::new(), &mut show);
    }
    let top = h.frame(vec![Event::PointerMoved(screen.center())], &mut show);
    assert!(screen.contains(text_rect(&top, "Previous").center()));
    assert!(!texts(&top)
        .iter()
        .any(|(label, rect)| *label == "Apply" && screen.contains(rect.center())));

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
    }

    let bottom = h.frame(Vec::new(), &mut show);
    let apply = text_rect(&bottom, "Apply").center();
    assert!(screen.contains(apply));
    h.click(apply, PointerButton::Primary, &mut show);
    assert_eq!(results, [PickerResult::Picked(AZURE)]);
}

#[test]
fn typed_values_parse() {
    use fields::{hex_text, parse_hex, parse_rgb};
    assert_eq!(parse_rgb("47, 120, 208"), Some([47, 120, 208]));
    assert_eq!(parse_rgb("rgb(94,181,65)"), Some([94, 181, 65]));
    assert_eq!(parse_rgb("47, 120"), None);
    assert_eq!(parse_rgb("300, 20, 30"), None);
    assert_eq!(parse_rgb("300, 20, 30, 40"), None);
    assert_eq!(parse_rgb("10, 20, 30, 40"), None);
    assert_eq!(parse_rgb("-10, 20, 30"), None);
    assert_eq!(parse_hex("#2F78D0"), Some(color_rgb(AZURE)));
    assert_eq!(parse_hex(" 2f78d0 "), Some(color_rgb(AZURE)));
    assert_eq!(parse_hex("#fa0"), Some([255, 170, 0]));
    assert_eq!(parse_hex("#2F78"), None);
    assert_eq!(parse_hex("#GGGGGG"), None);
    assert_eq!(hex_text(color_rgb(AZURE)), "#2F78D0");
    let picker = ColorPicker::new(AZURE);
    assert_eq!(picker.aci_index([255, 0, 0]), Some(1));
    assert_eq!(picker.aci_index(color_rgb(AZURE)), None);
}

#[test]
fn black_and_gray_keep_the_previous_hue() {
    let mut picker = ColorPicker::new(Color32::from_rgb(0xC2, 0x6B, 0x3F));
    let hue = picker.hsv.h;
    picker.edit_rgb([0, 0, 0]);
    assert_eq!(picker.hsv.h, hue);
    picker.edit_rgb([160, 160, 160]);
    assert_eq!(picker.hsv.h, hue);
}
