//! The host's parts: status line, palette index, rounding question, contextual
//! action, Saved Colors, zoom, preset, inline editor, and the full sizes.

use super::*;

/// Every frame's output from a picker drawn with `options`.
fn run<'a>(
    picker: &'a mut ColorPicker,
    options: PickerOptions<'a>,
    outputs: &'a std::cell::RefCell<Vec<PickerOutput>>,
) -> impl FnMut(&mut Ui) + 'a {
    move |ui| {
        let out = picker.show_with(ui, &options);
        outputs.borrow_mut().push(out);
    }
}

fn full_size() -> Vec2 {
    let [width, height] = DEFAULT_FULL_WINDOW_SIZE;
    egui::vec2(width, height)
}

fn results(outputs: &std::cell::RefCell<Vec<PickerOutput>>) -> Vec<PickerResult> {
    outputs.borrow().iter().filter_map(|o| o.result).collect()
}

fn page_outline(output: &FullOutput) -> Rect {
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

fn count(output: &FullOutput, what: &str) -> usize {
    texts(output).iter().filter(|(t, _)| *t == what).count()
}

fn linked_status() -> PickerOptions<'static> {
    PickerOptions::default()
        .status("Linked -- ACI 5")
        .linked(true)
        .saved(&[])
        .recent(&[])
}

#[test]
fn a_plain_picker_shows_none_of_the_host_parts() {
    let mut h = Harness::new(default_size());
    let mut picker = ColorPicker::new(AZURE);
    let mut show = |ui: &mut Ui| {
        picker.show(ui);
    };
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    for (text, _) in texts(&output) {
        assert!(!text.starts_with("Linked"), "{text}");
        assert!(!["Saved Colors", "Recent Colors", "Back", "Unlink"].contains(&text));
    }
    assert!(h.ctx.memory(|m| m.focused()).is_none());
    // Apply does not ask, even for a color with no exact index.
    click_text(&mut h, "Apply", &mut show);
    let output = h.frame(Vec::new(), &mut show);
    assert_eq!(count(&output, "Unlink"), 0);
}

#[test]
fn the_status_line_shows_the_hosts_text_above_the_tabs() {
    let mut h = Harness::new(full_size());
    let mut picker = ColorPicker::new(AZURE);
    let outputs = Default::default();
    let mut show = run(&mut picker, linked_status(), &outputs);
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let status = text_rect(&output, "Linked -- ACI 5");
    assert!(status.bottom() <= text_rect(&output, "HSV").top() + 2.0);
}

#[test]
fn aci_apply_reports_the_index_and_its_color_without_asking() {
    let mut h = Harness::new(full_size());
    let start = Color32::from_rgba_unmultiplied(47, 120, 208, 128);
    let mut picker = ColorPicker::new(start);
    let outputs = Default::default();
    let mut show = run(&mut picker, linked_status(), &outputs);
    h.frame(Vec::new(), &mut show);
    click_text(&mut h, "ACI", &mut show);
    // Nothing is picked yet, so Apply does nothing.
    click_text(&mut h, "Apply", &mut show);
    assert!(results(&outputs).is_empty());
    let output = h.frame(Vec::new(), &mut show);
    let blue = filled_rect(&output, Color32::BLUE, 100.0);
    h.click(blue.center(), PointerButton::Primary, &mut show);
    click_text(&mut h, "Apply", &mut show);
    let applied = *outputs
        .borrow()
        .iter()
        .find(|o| o.result.is_some())
        .expect("applied");
    assert_eq!(applied.aci, Some(5));
    assert_eq!(applied.link, None);
    assert_eq!(applied.rgba, Some([0, 0, 255, 128]));
    assert_eq!(
        applied.result,
        Some(PickerResult::Picked(Color32::from_rgba_unmultiplied(
            0, 0, 255, 128
        )))
    );
}

#[test]
fn an_rgb_edit_to_another_color_drops_the_aci_index() {
    let mut picker = ColorPicker::new(SLATE);
    picker.page = PickerTab::Aci;
    picker.edit_aci(5);
    picker.edit_rgb(color_rgb(AZURE));
    assert!(picker.page == PickerTab::Rgb);
    assert_eq!(picker.aci, None, "azure has no exact ACI entry, and 5 is blue");

    picker.edit_aci(10);
    picker.edit_rgb([255, 0, 0]);
    assert_eq!(picker.aci, Some(10), "the same color keeps its index");
}

#[test]
fn apply_on_an_inexact_linked_color_asks_with_three_answers() {
    for (answer, link) in [
        ("Stay Synced (round)", LinkAnswer::StaySynced),
        ("Unlink", LinkAnswer::Unlink),
    ] {
        let mut h = Harness::new(full_size());
        let mut picker = ColorPicker::new(AZURE);
        let outputs = Default::default();
        let mut show = run(&mut picker, linked_status(), &outputs);
        h.frame(Vec::new(), &mut show);
        click_text(&mut h, "Apply", &mut show);
        let output = h.frame(Vec::new(), &mut show);
        for text in [QUESTION, "Stay Synced (round)", "Unlink", "Back"] {
            assert_eq!(count(&output, text), 1, "{text}");
        }
        click_text(&mut h, "Back", &mut show);
        let output = h.frame(Vec::new(), &mut show);
        assert_eq!(count(&output, "Back"), 0, "Back closes the question");
        assert!(results(&outputs).is_empty());

        click_text(&mut h, "Apply", &mut show);
        click_text(&mut h, answer, &mut show);
        let sent: Vec<_> = outputs
            .borrow()
            .iter()
            .filter(|o| o.result.is_some())
            .copied()
            .collect();
        assert_eq!(sent.len(), 1, "{answer}");
        assert_eq!(sent[0].result, Some(PickerResult::Picked(AZURE)));
        assert_eq!(sent[0].link, Some(link));
        assert_eq!(sent[0].aci, None);
    }
}

#[test]
fn an_exact_linked_color_and_an_unlinked_one_apply_at_once() {
    for (color, linked) in [(Color32::BLUE, true), (AZURE, false)] {
        let mut h = Harness::new(full_size());
        let mut picker = ColorPicker::new(color);
        let outputs = Default::default();
        let mut show = run(&mut picker, linked_status().linked(linked), &outputs);
        h.frame(Vec::new(), &mut show);
        click_text(&mut h, "Apply", &mut show);
        assert_eq!(results(&outputs), [PickerResult::Picked(color)]);
    }
}

#[test]
fn the_question_blocks_the_footer_under_it() {
    let mut h = Harness::new(full_size());
    let mut picker = ColorPicker::new(AZURE);
    let outputs = Default::default();
    let options = linked_status().contextual(Contextual {
        label: "Remove Override",
        hint: "Use the print color on screen again",
    });
    let mut show = run(&mut picker, options, &outputs);
    h.frame(Vec::new(), &mut show);
    let before = h.frame(Vec::new(), &mut show);
    click_text(&mut h, "Apply", &mut show);
    for label in ["Cancel", "Remove Override"] {
        // The top corner of the button, above the answers.
        let button =
            Rect::from_center_size(text_rect(&before, label).center(), egui::vec2(120.0, 34.0));
        h.click(
            button.right_top() + egui::vec2(-4.0, 4.0),
            PointerButton::Primary,
            &mut show,
        );
    }
    // Keyboard activation of a covered button does nothing either.
    for label in ["Cancel", "Remove Override"] {
        for key in [Key::Enter, Key::Space] {
            // The answers overlap these buttons, so the size tells them apart.
            let at = text_rect(&before, label).center();
            let mut found = false;
            for _ in 0..60 {
                h.key(Key::Tab, &mut show);
                let focused = h.ctx.memory(|m| m.focused());
                found = focused
                    .and_then(|id| h.ctx.read_response(id))
                    .is_some_and(|r| {
                        r.rect.size() == egui::vec2(120.0, 34.0) && r.rect.contains(at)
                    });
                if found {
                    break;
                }
            }
            assert!(found, "{label} never took focus");
            h.key(key, &mut show);
        }
    }
    let output = h.frame(Vec::new(), &mut show);
    assert_eq!(count(&output, "Back"), 1, "the question is still open");
    assert!(outputs
        .borrow()
        .iter()
        .all(|o| !o.contextual && o.result.is_none()));
}

#[test]
fn escape_cancels_an_open_question() {
    let mut h = Harness::new(full_size());
    let mut picker = ColorPicker::new(AZURE);
    let outputs = Default::default();
    let mut show = run(&mut picker, linked_status(), &outputs);
    h.frame(Vec::new(), &mut show);
    click_text(&mut h, "Apply", &mut show);
    h.key(Key::Escape, &mut show);
    assert_eq!(results(&outputs), [PickerResult::Cancelled]);
}

#[test]
fn the_contextual_action_is_reported_and_shows_its_hint() {
    let mut h = Harness::new(full_size());
    let mut picker = ColorPicker::new(AZURE);
    let outputs = Default::default();
    let options = PickerOptions::default().saved(&[]).contextual(Contextual {
        label: "Re-Link to AC Color",
        hint: "Follow the AutoCAD color index again",
    });
    let mut show = run(&mut picker, options, &outputs);
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let button = text_rect(&output, "Re-Link to AC Color");
    assert!(button.right() < text_rect(&output, "Cancel").left());
    h.frame(vec![Event::PointerMoved(button.center())], &mut show);
    h.time += f64::from(h.ctx.global_style().interaction.tooltip_delay) + 0.2;
    h.frame(Vec::new(), &mut show);
    let hint = h.frame(Vec::new(), &mut show);
    text_rect(&hint, "Follow the AutoCAD color index again");
    h.click(button.center(), PointerButton::Primary, &mut show);
    assert_eq!(outputs.borrow().iter().filter(|o| o.contextual).count(), 1);
    assert!(
        results(&outputs).is_empty(),
        "the host decides about closing"
    );
}

const SAVED: [SavedColor; 2] = [
    SavedColor {
        color: Color32::from_rgb(214, 58, 46),
        pinned: true,
    },
    SavedColor {
        color: Color32::from_rgb(47, 120, 208),
        pinned: false,
    },
];

#[test]
fn a_saved_swatch_picks_its_color_and_leaves_the_aci_tab() {
    let mut h = Harness::new(full_size());
    let mut picker = ColorPicker::new(SLATE);
    picker.page = PickerTab::Aci;
    let outputs = Default::default();
    let mut show = run(
        &mut picker,
        PickerOptions::default().saved(&SAVED),
        &outputs,
    );
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    text_rect(&output, "Saved Colors");
    // Ten columns by two rows, the empty ones outlined.
    let slots = shapes(&output)
        .into_iter()
        .filter(|shape| {
            matches!(shape, Shape::Rect(r)
                if r.rect.size() == crate::swatch::SWATCH_SIZE && r.stroke.width == 1.0)
        })
        .count();
    assert_eq!(slots, 20);
    let swatch = filled_rect(&output, AZURE, 34.0);
    h.click(swatch.center(), PointerButton::Primary, &mut show);
    drop(show);
    assert_eq!(picker.color(), AZURE);
    assert!(picker.page == PickerTab::Rgb);
}

#[test]
fn the_saved_menu_reports_pin_and_unpin_and_copies() {
    for (color, row, pinned) in [
        (SAVED[0].color, "Unpin Color", false),
        (SAVED[1].color, "Pin Color", true),
    ] {
        let mut h = Harness::new(full_size());
        let mut picker = ColorPicker::new(SLATE);
        let outputs = Default::default();
        let mut show = run(
            &mut picker,
            PickerOptions::default().saved(&SAVED),
            &outputs,
        );
        h.frame(Vec::new(), &mut show);
        let output = h.frame(Vec::new(), &mut show);
        let swatch = filled_rect(&output, color, 34.0).center();
        h.click(swatch, PointerButton::Secondary, &mut show);
        let menu = h.frame(Vec::new(), &mut show);
        text_rect(&menu, "Copy RGB Values");
        click_text(&mut h, row, &mut show);
        let pins: Vec<_> = outputs.borrow().iter().filter_map(|o| o.pin).collect();
        assert_eq!(pins, [SavedColor { color, pinned }]);

        h.click(swatch, PointerButton::Secondary, &mut show);
        let copied = click_text(&mut h, "Copy RGB Values", &mut show);
        let text = crate::swatch::rgb_text(color);
        assert!(copied
            .platform_output
            .commands
            .iter()
            .any(|command| matches!(command, egui::OutputCommand::CopyText(t) if *t == text)));
    }
}

#[test]
fn zoom_is_restored_reported_and_kept_in_range() {
    let mut picker = ColorPicker::new(AZURE);
    for (given, kept) in [(0.0, 1.0), (f32::NAN, 1.0), (9.0, 1.5), (0.1, 0.5)] {
        picker.set_zoom(given);
        assert_eq!(picker.zoom(), kept);
    }
    picker.set_zoom(1.5);
    let mut h = Harness::new(egui::vec2(800.0, 1000.0));
    let outputs = Default::default();
    let mut show = run(&mut picker, PickerOptions::default(), &outputs);
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    text_rect(&output, &manager_window::zoom_text(1.5));
    h.frame(
        vec![Event::PointerMoved(egui::pos2(200.0, 200.0))],
        &mut show,
    );
    h.frame(
        vec![Event::Key {
            key: Key::Minus,
            physical_key: Some(Key::Minus),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }],
        &mut show,
    );
    drop(show);
    assert_eq!(picker.zoom(), 1.4);
    let zooms: Vec<_> = outputs.borrow().iter().filter_map(|o| o.zoom).collect();
    assert_eq!(zooms, [1.4]);
}

#[test]
fn preset_opens_a_tab_with_a_color_and_keeps_previous() {
    let mut picker = ColorPicker::new(SLATE);
    picker.edit_aci(5);
    picker.preset(PickerTab::Crayon, AZURE);
    assert!(picker.page == PickerTab::Crayon);
    assert_eq!(picker.color(), AZURE);
    assert_eq!(picker.start, SLATE);
    assert_eq!(picker.aci, None);
}

/// Clicks the inline picker's saturation and value field at each fraction of
/// its size in turn, starting from `color`, and returns the final color.
fn click_inline(mut color: Color32, clicks: &[(f32, f32)]) -> Color32 {
    let mut h = Harness::new(egui::vec2(400.0, 400.0));
    let mut origin = Pos2::ZERO;
    let mut width = 0.0;
    let mut show = |ui: &mut Ui| {
        origin = ui.next_widget_position();
        width = ui.available_width().clamp(120.0, 220.0);
        inline_picker(ui, &mut color);
    };
    h.frame(Vec::new(), &mut show);
    drop(show);
    let (origin, width) = (origin, width);
    for &(x, y) in clicks {
        let at = origin + egui::vec2(x * width, y * 112.0);
        h.click(at, PointerButton::Primary, &mut |ui| {
            inline_picker(ui, &mut color);
        });
    }
    h.frame(Vec::new(), &mut |ui| {
        inline_picker(ui, &mut color);
    });
    color
}

fn hue(color: Color32) -> f32 {
    Hsv::from_rgb(rgb_as_f32(color_rgb(color))).h
}

#[test]
fn inline_picker_keeps_its_hue_through_black_and_gray() {
    let orange = Color32::from_rgb(0xC2, 0x6B, 0x3F);
    for dull in [(0.43, 0.97), (0.43, 0.999), (0.008, 0.38), (0.001, 0.38)] {
        let after = click_inline(orange, &[dull, (0.75, 0.25)]);
        assert!(
            (hue(after) - hue(orange)).abs() < 1.0,
            "{dull:?}: {after:?}"
        );
    }
}

#[test]
fn inline_picker_keeps_the_alpha_of_a_translucent_color() {
    let start = Color32::from_rgba_unmultiplied(0xC2, 0x6B, 0x3F, 128);
    assert_eq!(click_inline(start, &[]), start);
    let [r, _, _, a] = click_inline(start, &[(0.999, 0.001)]).to_srgba_unmultiplied();
    assert_eq!(a, 128);
    assert!(r >= 250, "a full value pick came out {r}");
}

#[test]
fn the_full_sizes_match_the_app() {
    assert_eq!(DEFAULT_FULL_WINDOW_SIZE, [480.0, 637.0]);
    assert_eq!(full_min_window_size(), egui::vec2(480.0, 548.0));
}

#[test]
fn rows_stay_put_across_tabs_in_the_full_window() {
    for size in [full_size(), full_min_window_size()] {
        let mut first: Option<Vec<Rect>> = None;
        for tab in [
            PickerTab::Rgb,
            PickerTab::Hsv,
            PickerTab::Aci,
            PickerTab::Crayon,
        ] {
            let mut h = Harness::new(size);
            let mut picker = ColorPicker::new(SLATE);
            picker.preset(tab, AZURE);
            let outputs = Default::default();
            let mut show = run(&mut picker, linked_status().recent(&[SLATE]), &outputs);
            h.frame(Vec::new(), &mut show);
            let output = h.frame(Vec::new(), &mut show);
            let places: Vec<Rect> = ["Hex", "Recent Colors", "Saved Colors", "Apply"]
                .into_iter()
                .map(|what| text_rect(&output, what))
                .collect();
            // The second Saved Colors row is clear of the footer.
            let saved_bottom = text_rect(&output, "Saved Colors").top() + 19.0 + 52.0;
            assert!(saved_bottom < size.y - manager_window::FOOTER_HEIGHT);
            if let Some(expected) = &first {
                for (a, b) in expected.iter().zip(&places) {
                    assert!((a.min - b.min).length() < 0.5, "{a:?} to {b:?}");
                }
            } else {
                first = Some(places);
            }
        }
    }
}

#[test]
fn the_full_default_window_keeps_the_plain_page_height() {
    let height = |size, options: PickerOptions<'_>| {
        let mut h = Harness::new(size);
        let mut picker = ColorPicker::new(SLATE);
        let outputs = Default::default();
        let mut show = run(&mut picker, options, &outputs);
        h.frame(Vec::new(), &mut show);
        let output = h.frame(Vec::new(), &mut show);
        page_outline(&output).height()
    };
    let plain = height(default_size(), PickerOptions::default());
    assert_eq!(height(full_size(), linked_status()), plain);
    // The status height is set aside with or without a status line.
    assert_eq!(
        height(full_size(), PickerOptions::default().recent(&[]).saved(&[])),
        plain
    );
}

#[test]
fn cancel_and_apply_stay_at_the_bottom_edge_when_the_body_scrolls() {
    for (size, text, zoom) in [
        (egui::vec2(480.0, 320.0), 100, 1.0),
        (egui::vec2(480.0, 637.0), 100, 1.5),
        (egui::vec2(560.0, 400.0), 150, 1.0),
    ] {
        let mut h = Harness::new(size);
        crate::theme::apply_text_scale(&h.ctx, crate::theme::TextScale::new(text));
        let mut picker = ColorPicker::new(SLATE);
        picker.set_zoom(zoom);
        let outputs = Default::default();
        let mut show = run(&mut picker, linked_status().linked(false), &outputs);
        for _ in 0..4 {
            h.frame(Vec::new(), &mut show);
        }
        let output = h.frame(Vec::new(), &mut show);
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        for label in ["Cancel", "Apply"] {
            let at = text_rect(&output, label);
            assert!(screen.contains_rect(at), "{label} at {at:?} in {size:?}");
            assert!(at.center().y > size.y - 56.0 * 2.25, "{label} at {at:?}");
        }
        click_text(&mut h, "Apply", &mut show);
        assert_eq!(results(&outputs), [PickerResult::Picked(SLATE)], "{size:?}");
    }
}

/// Focuses the field, types one character, deletes it, and Tabs away.
fn touch_field(h: &mut Harness, id: Id, show: &mut dyn FnMut(&mut Ui)) {
    let at = h.ctx.read_response(id).expect("value field").rect.center();
    h.click(at, PointerButton::Primary, show);
    h.key(Key::End, show);
    h.frame(vec![Event::Text("1".to_owned())], show);
    h.key(Key::Backspace, show);
    h.key(Key::Tab, show);
    h.frame(Vec::new(), show);
}

#[test]
fn an_unchanged_field_keeps_the_aci_tab_and_its_index() {
    for label in ["RGB", "Hex", "ACI"] {
        let mut h = Harness::new(full_size());
        let mut picker = ColorPicker::new(SLATE);
        picker.page = PickerTab::Aci;
        picker.edit_aci(5);
        let field = picker.id.with(label);
        let outputs = Default::default();
        let mut show = run(&mut picker, PickerOptions::default(), &outputs);
        h.frame(Vec::new(), &mut show);
        h.frame(Vec::new(), &mut show);
        touch_field(&mut h, field, &mut show);
        click_text(&mut h, "Apply", &mut show);
        let applied: Vec<_> = outputs
            .borrow()
            .iter()
            .filter(|o| o.result.is_some())
            .map(|o| o.aci)
            .collect();
        assert_eq!(applied, [Some(5)], "{label}");
    }
}

#[test]
fn an_unchanged_inline_hex_field_leaves_the_color_alone() {
    // An additive color: any write back would turn it transparent.
    let start = Color32::from_rgba_premultiplied(100, 50, 20, 0);
    let mut color = start;
    let mut h = Harness::new(egui::vec2(400.0, 400.0));
    let mut id = Id::NULL;
    let mut changed = false;
    let mut show = |ui: &mut Ui| {
        id = ui.make_persistent_id("inline_color_picker_hsv").with("hex");
        changed |= inline_picker(ui, &mut color);
    };
    h.frame(Vec::new(), &mut show);
    h.frame(Vec::new(), &mut show);
    drop(show);
    let field = id;
    let mut show = |ui: &mut Ui| changed |= inline_picker(ui, &mut color);
    touch_field(&mut h, field, &mut show);
    assert!(!changed);
    assert_eq!(color, start);
}

#[test]
fn the_rounding_answers_stay_in_the_footer_at_every_zoom() {
    for zoom in [0.5, 0.7, 1.0, 1.5] {
        let size = full_size() * 1.5;
        let mut h = Harness::new(size);
        let mut picker = ColorPicker::new(AZURE);
        picker.set_zoom(zoom);
        let outputs = Default::default();
        let mut show = run(&mut picker, linked_status(), &outputs);
        h.frame(Vec::new(), &mut show);
        click_text(&mut h, "Apply", &mut show);
        let output = h.frame(Vec::new(), &mut show);
        let top = size.y - manager_window::FOOTER_HEIGHT * zoom;
        for label in ["Stay Synced (round)", "Unlink", "Back"] {
            let at = text_rect(&output, label);
            assert!(
                at.top() >= top && at.bottom() <= size.y,
                "{zoom}: {label} {at:?}"
            );
        }
        click_text(&mut h, "Unlink", &mut show);
        assert_eq!(results(&outputs), [PickerResult::Picked(AZURE)], "{zoom}");
    }
}

#[test]
fn a_scrolling_window_is_painted_to_its_edges() {
    let size = egui::vec2(300.0, 300.0);
    let mut h = Harness::new(size);
    let mut picker = ColorPicker::new(SLATE);
    let mut fill = Color32::TRANSPARENT;
    let mut show = |ui: &mut Ui| {
        fill = ui.visuals().panel_fill;
        picker.show(ui);
    };
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    drop(show);
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    // What shows of it, after clipping: scrolled contents do not count.
    assert!(output.shapes.iter().any(|clipped| {
        matches!(&clipped.shape, Shape::Rect(r)
            if r.fill == fill && r.rect.intersect(clipped.clip_rect).contains_rect(screen))
    }));
}

#[test]
fn pin_rings_keep_clear_of_the_saved_heading() {
    let mut h = Harness::new(full_size());
    let mut picker = ColorPicker::new(SLATE);
    let outputs = Default::default();
    let mut show = run(
        &mut picker,
        PickerOptions::default().saved(&SAVED),
        &outputs,
    );
    h.frame(Vec::new(), &mut show);
    let output = h.frame(Vec::new(), &mut show);
    let heading = text_rect(&output, "Saved Colors");
    let swatch = filled_rect(&output, SAVED[0].color, 34.0);
    // The ring is 2 outside the swatch and 1.5 wide.
    assert!(
        swatch.top() - 3.5 >= heading.bottom(),
        "{swatch:?} {heading:?}"
    );
}

#[test]
fn set_start_from_channels_keeps_rgb_at_zero_alpha() {
    let mut picker = ColorPicker::new(SLATE);
    picker.set_start_rgba_unmultiplied([47, 120, 208, 0]);
    assert_eq!(picker.start_rgb, color_rgb(AZURE));
    assert_eq!(picker.rgb(), color_rgb(AZURE));
    assert_eq!(picker.color(), Color32::TRANSPARENT);
    let mut out = PickerOutput::default();
    picker.pick(picker.rgb(), &mut out);
    assert_eq!(out.rgba, Some([47, 120, 208, 0]));
}

fn host_clipboard() -> Option<String> {
    Some("12, 34, 56".to_owned())
}

fn empty_clipboard() -> Option<String> {
    None
}

/// The host's clipboard reader feeds Paste RGB Values, ahead of the built-in
/// reader. A reader with no text pastes nothing.
#[test]
fn the_clipboard_hook_feeds_paste_rgb_values() {
    for (reader, expected) in [
        (host_clipboard as fn() -> Option<String>, [12, 34, 56]),
        (empty_clipboard, [47, 120, 208]),
    ] {
        let mut h = Harness::new(default_size());
        let mut picker = ColorPicker::new(SLATE);
        picker.edit_rgb(color_rgb(AZURE));
        let outputs = Default::default();
        let mut show = run(
            &mut picker,
            PickerOptions::default().clipboard(reader),
            &outputs,
        );
        h.frame(Vec::new(), &mut show);
        let output = h.frame(Vec::new(), &mut show);
        let new = filled_rect(&output, AZURE, 240.0).center();
        h.click(new, PointerButton::Secondary, &mut show);
        click_text(&mut h, "Paste RGB Values", &mut show);
        click_text(&mut h, "Apply", &mut show);
        assert_eq!(
            results(&outputs),
            [PickerResult::Picked(rgba_color(expected, 255))]
        );
    }
}
