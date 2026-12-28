use super::*;
use crate::print_window::PaperSize;
use egui::{Event, Pos2, Rect, Shape};

struct FakeHost {
    taken: bool,
}

impl PrintHost for FakeHost {
    fn paper_sizes_keyboard_taken(&self, _: &egui::Context) -> bool {
        self.taken
    }
    fn length_text(&self, mm: f64, suffix: bool) -> String {
        let inches = (mm / 25.4 * 10.0).round() / 10.0;
        format!("{inches}{}", if suffix { " in" } else { "" })
    }

    fn parse_length(&self, text: &str) -> Option<f64> {
        text.trim_end_matches(" in")
            .parse::<f64>()
            .ok()
            .map(|n| n * 25.4)
    }

    fn unit_word(&self) -> &'static str {
        "in"
    }

    fn heading_font(&self, _: &egui::Ui, size: f32) -> egui::FontId {
        egui::FontId::proportional(size)
    }
}

#[derive(Default)]
struct Window {
    ctx: egui::Context,
    time: f64,
    zoom: Option<f32>,
    labels: Vec<(String, Pos2)>,
}

impl Window {
    fn frame(&mut self, dialog: &mut PrintDialog, events: Vec<Event>) {
        self.time += 0.05;
        let input = egui::RawInput {
            time: Some(self.time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000., 900.))),
            events,
            ..Default::default()
        };
        let output = crate::layout_output(self.ctx.run_ui(input, |ui| {
            self.zoom =
                render_paper_sizes_window(ui.ctx(), dialog, 1.0, &FakeHost { taken: false });
        }));
        fn collect(shape: &Shape, labels: &mut Vec<(String, Pos2)>) {
            match shape {
                Shape::Text(t) => {
                    labels.push((t.galley.text().into(), t.pos + t.galley.size() * 0.5))
                }
                Shape::Vec(children) => children.iter().for_each(|s| collect(s, labels)),
                _ => {}
            }
        }
        self.labels.clear();
        for s in output.shapes {
            collect(&s.shape, &mut self.labels);
        }
    }

    fn has(&self, text: &str) -> bool {
        self.labels.iter().any(|(s, _)| s == text)
    }

    fn click(&mut self, d: &mut PrintDialog, text: &str) {
        let pos = self
            .labels
            .iter()
            .find(|(s, _)| s == text)
            .unwrap_or_else(|| panic!("missing {text} in {:?}", self.labels))
            .1;
        self.frame(d, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(
                d,
                vec![Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
        self.frame(d, vec![]);
    }

    fn type_in(&mut self, d: &mut PrintDialog, hint: &str, text: &str) {
        self.click(d, hint);
        let select_all = |pressed| Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        self.frame(
            d,
            vec![
                select_all(true),
                select_all(false),
                Event::Text(text.into()),
            ],
        );
        self.frame(d, vec![]);
    }
}

fn open() -> (Window, PrintDialog) {
    let mut d = PrintDialog::seed(&PaperSize::standard_sizes(), &[], &[], true, None);
    d.editing_sizes = true;
    let mut w = Window::default();
    crate::theme::apply_text_scale(&w.ctx, crate::theme::TextScale::new(100));
    for _ in 0..4 {
        w.frame(&mut d, vec![]);
    }
    (w, d)
}

#[test]
fn search_filters_rows_and_families_without_changing_visibility() {
    let (mut w, mut d) = open();
    for text in [
        "Paper Sizes",
        "ANSI",
        "2 of 5 shown",
        "ISO A",
        "Restore Defaults",
        "Done",
        "ANSI A  ·  11 × 8.5 in (Letter)",
    ] {
        assert!(w.has(text), "{text} missing in {:?}", w.labels);
    }
    w.type_in(&mut d, "Search paper sizes", "  aNsI b ");
    assert!(w.has("ANSI B  ·  17 × 11 in"), "{:?}", w.labels);
    assert!(!w.has("ARCH") && !w.has("ISO A"));
    assert!(!w.has("ANSI A  ·  11 × 8.5 in (Letter)"));
    assert_eq!(d.enabled_standard, default_enabled_names());
    w.click(&mut d, "×");
    assert!(!d.editing_sizes);
}

#[test]
fn add_edit_restore_remove_and_finish() {
    let (mut w, mut d) = open();
    w.type_in(&mut d, "Name", "Wide");
    w.type_in(&mut d, "Width (in)", "20");
    w.type_in(&mut d, "Height (in)", "10");
    w.click(&mut d, "Add");
    assert_eq!(d.enabled_custom, ["Wide"]);
    assert!(w.has("Wide  ·  20 × 10 in"));
    w.click(&mut d, "Edit");
    assert_eq!(d.custom_width_mm, "20 in");
    assert_eq!(d.custom_height_mm, "10 in");
    w.type_in(&mut d, "Wide", "Proof");
    w.type_in(&mut d, "20 in", "15");
    w.click(&mut d, "Save");
    assert_eq!(d.enabled_custom, ["Proof"]);
    assert_eq!(d.sizes.last().unwrap().width_mm, 381.);
    assert!(w.has("Proof  ·  15 × 10 in"));
    w.click(&mut d, "ANSI B  ·  17 × 11 in");
    assert!(!d.enabled_standard.iter().any(|s| s == "ANSI B"));
    w.click(&mut d, "Restore Defaults");
    assert_eq!(d.enabled_standard, default_enabled_names());
    assert_eq!(d.enabled_custom, ["Proof"]);
    w.click(&mut d, "Remove");
    assert!(d.enabled_custom.is_empty() && d.sizes.iter().all(|s| s.standard));
    w.click(&mut d, "Done");
    assert!(!d.editing_sizes);
}

#[test]
fn folding_and_zoom_keep_the_existing_window_state_keys() {
    let (mut w, mut d) = open();
    w.click(&mut d, "ANSI");
    assert!(!w.has("ANSI B  ·  17 × 11 in"));
    let key = egui::Id::unique(("sdb_disclosure_section", "paper_size_group.ANSI"));
    assert_eq!(w.ctx.data(|m| m.get_temp::<bool>(key)), Some(false));
    w.frame(&mut d, vec![Event::Zoom(1.1)]);
    assert_eq!(w.zoom, Some(1.1));
    let latest = egui::Id::unique(("sdb_tab_zoom_latest", "paper_sizes"));
    assert_eq!(
        w.ctx.data(|m| m.get_temp::<(f32, f32)>(latest)),
        Some((1., 1.1))
    );
    assert!(w.has(&manager::zoom_text(1.1)));
}

#[test]
fn saved_zoom_is_corrected_without_hover() {
    for (saved, expected) in [(2.0, 1.5), (0.1, 0.5), (f32::MAX, 1.5)] {
        let ctx = egui::Context::default();
        let mut dialog = PrintDialog::seed(&PaperSize::standard_sizes(), &[], &[], true, None);
        let mut correction = None;
        let _ = crate::layout_output(ctx.run_ui(Default::default(), |ui| {
            correction =
                paper_sizes_contents(ui, &mut dialog, saved, &FakeHost { taken: false }, true);
        }));
        assert_eq!(correction, Some(expected));
    }
}

#[test]
fn done_paints_readable_ink_and_uses_selection_fill_without_tokens() {
    use crate::interface_tokens::{set_interface_colors, InterfaceColors};
    use egui::Color32;
    let white = InterfaceColors {
        primary: Color32::WHITE,
        text_strong: Color32::WHITE,
        ..InterfaceColors::DARK
    };
    for palette in [Some(white), None] {
        let ctx = egui::Context::default();
        let visuals = egui::Visuals::light();
        let expected = palette.map_or(visuals.selection.bg_fill, |c| c.primary);
        ctx.set_visuals(visuals);
        set_interface_colors(&ctx, palette);
        let mut dialog = PrintDialog::seed(&PaperSize::standard_sizes(), &[], &[], true, None);
        let out = crate::layout_output(ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(760., 820.))),
                ..Default::default()
            },
            |ui| {
                paper_sizes_contents(ui, &mut dialog, 1., &FakeHost { taken: false }, true);
            },
        ));
        let (center, ink) = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "Done" => {
                    let own = t.galley.job.sections[0].format.color;
                    let ink = t
                        .override_text_color
                        .unwrap_or(if own == Color32::PLACEHOLDER {
                            t.fallback_color
                        } else {
                            own
                        });
                    Some((t.pos + t.galley.size() * 0.5, ink))
                }
                _ => None,
            })
            .expect("Done label");
        let fill = out
            .shapes
            .iter()
            .rev()
            .find_map(|s| match &s.shape {
                Shape::Rect(r) if r.rect.contains(center) && r.fill.a() > 0 => Some(r.fill),
                _ => None,
            })
            .expect("Done fill");
        assert_eq!(fill, expected);
        if palette.is_some() {
            assert_eq!(ink, Color32::BLACK);
        }
        assert!(crate::os_style::contrast_ratio(ink, fill) >= 4.5);
    }
}

#[test]
fn native_field_claim_blocks_keys_but_keeps_wheel_zoom() {
    let ctx = egui::Context::default();
    let mut dialog = PrintDialog::seed(&PaperSize::standard_sizes(), &[], &[], true, None);
    let mut frame = |events: Vec<Event>| {
        let mut zoom = None;
        let _ = crate::layout_output(ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(760., 820.))),
                events,
                ..Default::default()
            },
            |ui| {
                zoom = paper_sizes_contents(ui, &mut dialog, 1.25, &FakeHost { taken: true }, true);
            },
        ));
        zoom
    };
    frame(vec![]);
    let reset = Event::Key {
        key: egui::Key::Num0,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    assert_eq!(
        frame(vec![
            Event::PointerMoved(egui::pos2(200., 150.)),
            Event::ModifiersChanged(egui::Modifiers::COMMAND),
            reset
        ]),
        None
    );
    assert_eq!(frame(vec![Event::Zoom(1.1)]), Some(1.375));
}
