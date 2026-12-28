use super::*;
use egui::{Event, FullOutput, PointerButton, Pos2, RawInput, Shape};
use std::cell::{Cell, RefCell};

#[derive(Default)]
struct Fake {
    accent: RefCell<String>,
    frames: RefCell<Vec<Rect>>,
    height: Cell<f32>,
    icons: Cell<usize>,
    refocus: bool,
}

impl DialogHost for Fake {
    fn refocus_name_on_idle(&self) -> bool {
        self.refocus
    }
    fn card<R>(
        &self,
        ui: &mut Ui,
        id: Id,
        heading: &str,
        height: f32,
        body: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        assert_eq!(id, dialog_id());
        self.height.set(height);
        self.frames.borrow_mut().clear();
        ui.label(heading);
        body(ui)
    }

    fn accent(&self, ui: &Ui, label: &str) -> Button<'static> {
        self.accent.replace(label.to_owned());
        Button::new(label.to_owned()).fill(ui.visuals().selection.bg_fill)
    }

    fn footer_frame(&self, _: &Ui, rect: Rect) {
        self.frames.borrow_mut().push(rect);
    }
    fn empty_list_hint(&self) -> RichText {
        RichText::new("Nothing available")
    }
    fn title(&self, value: &str) -> RichText {
        RichText::new(value).strong()
    }
    fn note(&self, value: &str) -> RichText {
        RichText::new(value)
    }
    fn row_icon(&self, _: &Ui, rect: Rect) {
        assert_eq!(rect.size(), vec2(22.0, 22.0));
        self.icons.set(self.icons.get() + 1);
    }
}

fn dialog_id() -> Id {
    Id::unique("owner-question")
}

fn frame<T>(
    ctx: &Context,
    events: Vec<Event>,
    mut show: impl FnMut(&mut Ui) -> T,
) -> (T, FullOutput) {
    let mut answer = None;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(500.0, 600.0))),
        events,
        ..Default::default()
    };
    let out = crate::layout_output(ctx.run_ui(input, |ui| answer = Some(show(ui))));
    (answer.unwrap(), out)
}

fn key(k: Key) -> Vec<Event> {
    vec![Event::Key {
        key: k,
        physical_key: Some(k),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]
}

fn click<T: std::fmt::Debug>(
    ctx: &Context,
    pos: Pos2,
    mut show: impl FnMut(&mut Ui) -> Option<T>,
) -> Option<T> {
    let pointer = |pressed| {
        vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]
    };
    assert!(frame(ctx, vec![Event::PointerMoved(pos)], &mut show)
        .0
        .is_none());
    assert!(frame(ctx, pointer(true), &mut show).0.is_none());
    frame(ctx, pointer(false), show).0
}

fn shapes(output: &FullOutput) -> Vec<&Shape> {
    fn collect<'a>(s: &'a Shape, all: &mut Vec<&'a Shape>) {
        if let Shape::Vec(group) = s {
            for child in group {
                collect(child, all);
            }
        } else {
            all.push(s);
        }
    }
    let mut all = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut all);
    }
    all
}

fn text(output: &FullOutput, label: &str) -> Pos2 {
    shapes(output)
        .into_iter()
        .find_map(|shape| match shape {
            Shape::Text(t) if t.galley.text() == label => {
                Some(t.pos + t.galley.rect.center().to_vec2())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing {label}"))
}

fn button(output: &FullOutput, label: &str) -> Rect {
    let center = text(output, label);
    shapes(output)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Rect(r) if r.rect.contains(center) && r.fill != egui::Color32::TRANSPARENT => {
                Some(r.rect)
            }
            _ => None,
        })
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .unwrap()
}

fn check_size(rect: Rect) {
    assert!(
        (rect.width() - 120.0).abs() <= 1.5 && (rect.height() - 34.0).abs() <= 1.5,
        "{rect:?}"
    );
}

#[test]
fn accent_and_keyboard_default_can_differ() {
    for (pressed, expected) in [(Key::Enter, 1), (Key::Escape, 2)] {
        let ctx = Context::default();
        let host = Fake::default();
        let show = |ui: &mut Ui| {
            choices_on(
                &host,
                ui,
                dialog_id(),
                "Changes",
                &["Save", "Keep editing", "Cancel"],
                1,
                2,
                RenderChoicesOptions {
                    accent_choice: Some(0),
                    body: Some("Keep these edits?"),
                    height: 188.0,
                    ..Default::default()
                },
            )
        };
        frame(&ctx, vec![], show);
        let (answer, out) = frame(&ctx, vec![], show);
        assert_eq!(answer, None);
        assert_eq!(host.height.get(), 188.0);
        assert_eq!(&*host.accent.borrow(), "Save");
        text(&out, "Keep these edits?");
        let rects = host.frames.borrow();
        assert_eq!(rects.len(), 3);
        for &r in rects.iter() {
            check_size(r);
        }
        let focus = rects[1].expand(1.0);
        drop(rects);
        assert!(ctx.memory(|m| m.focused().is_some()));
        let highlight = crate::interface_tokens::interface_colors(&ctx).highlight;
        assert!(shapes(&out).iter().any(|s| {
            matches!(s, Shape::Rect(r) if r.rect == focus
                && r.stroke.width == 2.0 && r.stroke.color == highlight)
        }));
        assert_eq!(frame(&ctx, key(pressed), show).0, Some(expected));
    }
}

#[test]
fn unavailable_default_never_answers_by_click_enter_or_escape() {
    let host = Fake::default();
    let ctx = Context::default();
    let show = |ui: &mut Ui| {
        choices_on(
            &host,
            ui,
            dialog_id(),
            "Question",
            &["Remove", "Keep"],
            0,
            0,
            RenderChoicesOptions {
                disabled_choice: Some((0, "In use")),
                ..Default::default()
            },
        )
    };
    frame(&ctx, vec![], show);
    assert_eq!(host.height.get(), 148.0);
    assert!(host.accent.borrow().is_empty());
    assert!(ctx.memory(|m| m.focused().is_none()));
    let blocked = host.frames.borrow()[0].center();
    let allowed = host.frames.borrow()[1].center();
    assert_eq!(click(&ctx, blocked, show), None);
    for k in [Key::Enter, Key::Escape] {
        assert_eq!(frame(&ctx, key(k), show).0, None);
    }
    assert_eq!(click(&ctx, allowed, show), Some(1));
}

#[test]
fn tab_and_space_reach_only_available_buttons() {
    let host = Fake::default();
    let show = |ui: &mut Ui| {
        choices_on(
            &host,
            ui,
            dialog_id(),
            "Continue?",
            &["Save", "Remove", "Cancel"],
            1,
            2,
            RenderChoicesOptions {
                disabled_choice: Some((1, "In use")),
                ..Default::default()
            },
        )
    };
    let mut reached = [false; 3];
    for steps in 0..=4 {
        let ctx = Context::default();
        frame(&ctx, vec![], show);
        frame(&ctx, vec![], show);
        for _ in 0..steps {
            frame(&ctx, key(Key::Tab), show);
            frame(&ctx, vec![], show);
        }
        if let Some(index) = frame(&ctx, key(Key::Space), show).0 {
            reached[index] = true;
        }
    }
    assert_eq!(reached, [true, false, true]);
}

#[test]
fn disabled_button_explains_why_on_hover() {
    let host = Fake::default();
    let ctx = Context::default();
    let show = |ui: &mut Ui| {
        choices_on(
            &host,
            ui,
            dialog_id(),
            "Continue?",
            &["Remove", "Cancel"],
            1,
            1,
            RenderChoicesOptions {
                disabled_choice: Some((0, "Already in use")),
                ..Default::default()
            },
        )
    };
    frame(&ctx, vec![], show);
    let point = host.frames.borrow()[0].center();
    frame(&ctx, vec![Event::PointerMoved(point)], show);
    for _ in 0..90 {
        let (_, out) = frame(&ctx, vec![], show);
        if shapes(&out)
            .iter()
            .any(|s| matches!(s, Shape::Text(t) if t.galley.text()=="Already in use"))
        {
            return;
        }
    }
    panic!("No explanation appeared over the disabled button");
}

#[test]
fn conventional_choices_emphasize_enter_and_empty_choices_skip_the_card() {
    let host = Fake::default();
    let ctx = Context::default();
    let (answer, _) = frame(&ctx, vec![], |ui| {
        render_choices_with_id(&host, ui, dialog_id(), "Question", "Proceed?", &[], 0, 0)
    });
    assert_eq!(answer, None);
    assert_eq!(host.height.get(), 0.0);
    let show = |ui: &mut Ui| {
        render_choices_with_id(
            &host,
            ui,
            dialog_id(),
            "Question",
            "Proceed?",
            &["Yes", "No"],
            1,
            1,
        )
    };
    frame(&ctx, vec![], show);
    assert_eq!(&*host.accent.borrow(), "No");
    assert_eq!(frame(&ctx, key(Key::Enter), show).0, Some(1));
}

#[test]
fn lists_cap_height_and_do_not_invent_an_empty_selection() {
    let host = Fake::default();
    let labels: Vec<_> = (1..=10).map(|i| format!("Item {i}")).collect();
    for (k, expected) in [
        (Key::Enter, ChoiceListAnswer::Chosen(0)),
        (Key::Escape, ChoiceListAnswer::Cancelled),
    ] {
        let ctx = Context::default();
        let show = |ui: &mut Ui| choice_list_on(&host, ui, dialog_id(), "List", "Choose", &labels);
        let (_, out) = frame(&ctx, vec![], show);
        assert_eq!(host.height.get(), 400.0);
        assert!((button(&out, "Item 1").height() - 22.0).abs() <= 1.5);
        assert_eq!(frame(&ctx, key(k), show).0, Some(expected));
    }
    let (answer, out) = frame(&Context::default(), key(Key::Enter), |ui| {
        list_body(&host, ui, "Choose", &[])
    });
    assert_eq!(answer, None);
    text(&out, "Nothing available");
}

#[test]
fn name_field_gets_the_first_character_and_keeps_standard_buttons() {
    for (k, accepted) in [(Key::Enter, true), (Key::Escape, false)] {
        let ctx = Context::default();
        let host = Fake::default();
        let mut name = String::new();
        let mut show = |ui: &mut Ui| name_on(&host, ui, dialog_id(), "Name", &mut name);
        frame(&ctx, vec![], &mut show);
        assert_eq!(ctx.memory(|m| m.focused()), Some(dialog_id().with("name")));
        let (_, out) = frame(&ctx, vec![Event::Text("A".into())], &mut show);
        for label in ["Cancel", "OK"] {
            check_size(button(&out, label));
        }
        assert_eq!(frame(&ctx, key(k), show).0, Some(accepted));
        assert_eq!(name, "A");
    }
}

#[test]
fn prompt_returns_each_button_and_never_discards_by_shortcut() {
    let host = Fake::default();
    let prompt = Prompt {
        lead: "Keep changes?".into(),
        note: "Unsaved edits will be lost.",
        rows: &[PromptRow {
            name: "Plan".into(),
            detail: "Draft".into(),
            when: "Today".into(),
        }],
        destructive: Some("Discard"),
        cancel: "Cancel",
        primary: "Save",
    };
    let show = |ui: &mut Ui| prompt_on(&host, ui, &prompt);
    for (label, choice) in [
        ("Save", PromptChoice::Primary),
        ("Cancel", PromptChoice::Cancel),
        ("Discard", PromptChoice::Destructive),
    ] {
        let ctx = Context::default();
        let (_, out) = frame(&ctx, vec![], show);
        for s in ["Plan", "Draft", "Today", prompt.note] {
            text(&out, s);
        }
        let rect = button(&out, label);
        check_size(rect);
        assert_eq!(click(&ctx, rect.center(), show), Some(choice));
    }
    assert!(host.icons.get() > 0);
    for (k, choice) in [
        (Key::Enter, PromptChoice::Primary),
        (Key::Escape, PromptChoice::Cancel),
    ] {
        let ctx = Context::default();
        frame(&ctx, vec![], show);
        assert_eq!(frame(&ctx, key(k), show).0, Some(choice));
    }
}

#[test]
fn list_scroll_colors_do_not_reach_cancel_or_the_parent() {
    let ctx = Context::default();
    crate::interface_tokens::set_interface_colors(
        &ctx,
        crate::theme::ThemePalette::dark().interface_colors(),
    );
    let host = Fake::default();
    let mut fills = vec![];
    for labels in [vec![], vec!["Plan A".to_string()]] {
        let (_, out) = frame(&ctx, vec![], |ui| {
            let before = ui.style().clone();
            let _ = list_body(&host, ui, "Choose", &labels);
            assert_eq!(ui.style(), &before);
        });
        let rect = button(&out, "Cancel");
        fills.push(
            shapes(&out)
                .into_iter()
                .find_map(|shape| match shape {
                    Shape::Rect(r) if r.rect == rect => Some(r.fill),
                    _ => None,
                })
                .unwrap(),
        );
    }
    assert_eq!(fills[0], fills[1]);
}

#[test]
fn dialog_scroll_metrics_follow_text_scale() {
    let ctx = Context::default();
    for percent in [100, 125, 150] {
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
        frame(&ctx, vec![], |ui| {
            Fake::default().scroll_style(ui);
            let s = &ui.spacing().scroll;
            let z = percent as f32 / 100.0;
            assert_eq!(
                [s.bar_width, s.bar_inner_margin, s.handle_min_length],
                [7.5 * z, 8.0 * z, 24.0 * z]
            );
        });
    }
}

#[test]
fn host_can_reclaim_name_focus_after_tab() {
    for refocus in [false, true] {
        let ctx = Context::default();
        let host = Fake {
            refocus,
            ..Default::default()
        };
        let mut draft = String::new();
        let mut show = |ui: &mut Ui| name_on(&host, ui, dialog_id(), "Name", &mut draft);
        frame(&ctx, vec![], &mut show);
        let field = dialog_id().with("name");
        assert_eq!(ctx.memory(|m| m.focused()), Some(field));
        frame(&ctx, key(Key::Tab), &mut show);
        frame(&ctx, vec![], &mut show);
        let focus = ctx.memory(|m| m.focused()).unwrap();
        assert_eq!(focus == field, refocus);
    }
}
