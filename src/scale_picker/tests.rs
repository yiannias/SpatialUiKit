use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use std::cell::{Cell, RefCell};

const IMPERIAL_PRESETS: &[ScalePreset] = &[
    ScalePreset {
        label: "12\" = 1'-0\"",
        ratio: 1.0,
    },
    ScalePreset {
        label: "6\" = 1'-0\"",
        ratio: 2.0,
    },
    ScalePreset {
        label: "3\" = 1'-0\"",
        ratio: 4.0,
    },
    ScalePreset {
        label: "1 1/2\" = 1'-0\"",
        ratio: 8.0,
    },
    ScalePreset {
        label: "1\" = 1'-0\"",
        ratio: 12.0,
    },
    ScalePreset {
        label: "3/4\" = 1'-0\"",
        ratio: 16.0,
    },
    ScalePreset {
        label: "1/2\" = 1'-0\"",
        ratio: 24.0,
    },
    ScalePreset {
        label: "3/8\" = 1'-0\"",
        ratio: 32.0,
    },
    ScalePreset {
        label: "1/4\" = 1'-0\"",
        ratio: 48.0,
    },
    ScalePreset {
        label: "3/16\" = 1'-0\"",
        ratio: 64.0,
    },
    ScalePreset {
        label: "1/8\" = 1'-0\"",
        ratio: 96.0,
    },
    ScalePreset {
        label: "3/32\" = 1'-0\"",
        ratio: 128.0,
    },
    ScalePreset {
        label: "1/16\" = 1'-0\"",
        ratio: 192.0,
    },
    ScalePreset {
        label: "1/32\" = 1'-0\"",
        ratio: 384.0,
    },
    ScalePreset {
        label: "1\" = 10'",
        ratio: 120.0,
    },
    ScalePreset {
        label: "1\" = 20'",
        ratio: 240.0,
    },
    ScalePreset {
        label: "1\" = 30'",
        ratio: 360.0,
    },
    ScalePreset {
        label: "1\" = 40'",
        ratio: 480.0,
    },
    ScalePreset {
        label: "1\" = 50'",
        ratio: 600.0,
    },
    ScalePreset {
        label: "1\" = 60'",
        ratio: 720.0,
    },
    ScalePreset {
        label: "1\" = 100'",
        ratio: 1200.0,
    },
];

const METRIC_PRESETS: &[ScalePreset] = &[
    ScalePreset {
        label: "2:1",
        ratio: 0.5,
    },
    ScalePreset {
        label: "1:1",
        ratio: 1.0,
    },
    ScalePreset {
        label: "1:2",
        ratio: 2.0,
    },
    ScalePreset {
        label: "1:5",
        ratio: 5.0,
    },
    ScalePreset {
        label: "1:10",
        ratio: 10.0,
    },
    ScalePreset {
        label: "1:20",
        ratio: 20.0,
    },
    ScalePreset {
        label: "1:25",
        ratio: 25.0,
    },
    ScalePreset {
        label: "1:40",
        ratio: 40.0,
    },
    ScalePreset {
        label: "1:50",
        ratio: 50.0,
    },
    ScalePreset {
        label: "1:100",
        ratio: 100.0,
    },
    ScalePreset {
        label: "1:200",
        ratio: 200.0,
    },
    ScalePreset {
        label: "1:500",
        ratio: 500.0,
    },
    ScalePreset {
        label: "1:1000",
        ratio: 1000.0,
    },
];

/// Minimal fake host used to exercise the kit widget without any app crate.
struct FakeHost {
    custom_metric_label: &'static str,
}

const HOST: FakeHost = FakeHost {
    custom_metric_label: "1:75",
};

impl FakeHost {
    fn parse_inches(text: &str) -> Option<f64> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        if let Some((feet, rest)) = t.split_once('\'') {
            let f: f64 = feet.trim().parse().ok()?;
            let rest = rest.trim().trim_start_matches('-').trim();
            let inches = if rest.is_empty() {
                0.0
            } else {
                Self::parse_inches(rest)?
            };
            return Some(f * 12.0 + inches);
        }
        let t = t.trim_end_matches('"').trim();
        if let Some((num, den)) = t.split_once('/') {
            let n: f64 = num.trim().parse().ok()?;
            let d: f64 = den.trim().parse().ok()?;
            return (d != 0.0).then_some(n / d);
        }
        t.parse().ok()
    }

    fn trim_num(v: f64) -> String {
        if (v - v.round()).abs() < 1e-6 {
            format!("{}", v.round() as i64)
        } else {
            let s = format!("{v:.4}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    }
}

impl ScalePickerHost for FakeHost {
    fn parse_scale(&self, text: &str) -> Option<f64> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        if let Some((lhs, rhs)) = t.split_once('=') {
            let paper = Self::parse_inches(lhs)?;
            let model = Self::parse_inches(rhs)?;
            return (paper > 0.0 && model > 0.0).then_some(model / paper);
        }
        if let Some((lhs, rhs)) = t.split_once(':') {
            let paper: f64 = lhs.trim().parse().ok()?;
            let model: f64 = rhs.trim().parse().ok()?;
            return (paper > 0.0 && model > 0.0).then_some(model / paper);
        }
        let n: f64 = t.parse().ok()?;
        (n > 0.0).then_some(n)
    }

    fn format_ratio(&self, ratio: f64, imperial: bool) -> String {
        let ratio = ratio.clamp(1e-6, 1e9);
        if !imperial && ratio == 75.0 {
            return self.custom_metric_label.to_owned();
        }
        let presets = if imperial {
            IMPERIAL_PRESETS
        } else {
            METRIC_PRESETS
        };
        for preset in presets {
            if (preset.ratio - ratio).abs() <= ratio.abs() * 1e-6 {
                return preset.label.to_owned();
            }
        }
        if ratio >= 1.0 {
            format!("1:{}", Self::trim_num(ratio))
        } else {
            format!("{}:1", Self::trim_num(1.0 / ratio))
        }
    }

    fn value_font(&self, ui: &egui::Ui) -> egui::FontId {
        egui::FontId::monospace(
            crate::theme::COMMAND_STATUS_PANEL_TEXT_SIZE * crate::theme::current_text_scale(ui),
        )
    }

    fn heading_text(&self, text: &str) -> egui::RichText {
        egui::RichText::new(text).strong()
    }

    fn hint_text(&self, text: &str) -> egui::RichText {
        egui::RichText::new(text).small().weak()
    }

    fn paint_chevron(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        open: bool,
        color: egui::Color32,
    ) {
        let dir = if open {
            crate::glyphs::Dir::Up
        } else {
            crate::glyphs::Dir::Down
        };
        crate::glyphs::chevron(painter, rect, dir, color);
    }
}

struct Harness {
    ctx: egui::Context,
    frame: u32,
    screen_size: Vec2,
}

impl Harness {
    fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        Self {
            ctx,
            frame: 0,
            screen_size: Vec2::new(900.0, 700.0),
        }
    }

    fn set_screen_size(&mut self, size: Vec2) {
        self.screen_size = size;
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
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.screen_size)),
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

fn picker(
    ratio: f64,
    imperial: bool,
    catalog: &ScaleCatalog,
    opens_upward: bool,
) -> ScalePicker<'_> {
    ScalePicker {
        heading: "Workspace drafting scale",
        ratio,
        imperial,
        editable: true,
        opens_upward,
        catalog,
        custom_label: "Custom…",
        imperial_presets: IMPERIAL_PRESETS,
        metric_presets: METRIC_PRESETS,
    }
}

fn painted_text_rects(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Text(t) => out.push((
                t.galley.text().to_owned(),
                Rect::from_min_size(t.pos, t.galley.size()),
            )),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

fn text_rect(output: &egui::FullOutput, want: &str) -> Rect {
    painted_text_rects(output)
        .into_iter()
        .find(|(text, _)| text == want)
        .unwrap_or_else(|| panic!("{want:?} was not painted"))
        .1
}

fn texts(output: &egui::FullOutput) -> Vec<String> {
    painted_text_rects(output)
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

fn open_popup(harness: &mut Harness, face: &str, show: &mut dyn FnMut(&mut egui::Ui)) {
    let frame = harness.frame(Vec::new(), show);
    harness.click(text_rect(&frame, face).center(), show);
    harness.settle(3, show);
}

fn click_text(harness: &mut Harness, want: &str, show: &mut dyn FnMut(&mut egui::Ui)) {
    let frame = harness.frame(Vec::new(), show);
    harness.click(text_rect(&frame, want).center(), show);
    harness.settle(2, show);
}

fn assert_fixed_once_per_row(output: &egui::FullOutput, chips: &[&str], fixed: &str, suffix: bool) {
    let painted = painted_text_rects(output);
    let fixed_rects: Vec<Rect> = painted
        .iter()
        .filter(|(text, _)| text == fixed)
        .map(|(_, rect)| *rect)
        .collect();
    let mut rows: Vec<f32> = Vec::new();
    for chip in chips {
        let rect = painted
            .iter()
            .find(|(text, _)| text == chip)
            .unwrap_or_else(|| panic!("chip {chip:?}"))
            .1;
        let row = rect.center().y;
        if !rows.iter().any(|known| (*known - row).abs() < 2.0) {
            rows.push(row);
        }
        let fixed_rect = fixed_rects
            .iter()
            .find(|fixed| (fixed.center().y - row).abs() < 2.0)
            .unwrap_or_else(|| panic!("{fixed:?} is missing on {chip:?}'s row"));
        if suffix {
            assert!(fixed_rect.left() >= rect.right() - 0.5);
        } else {
            assert!(fixed_rect.right() <= rect.left() + 0.5);
        }
    }
    assert_eq!(fixed_rects.len(), rows.len());
}

fn filled_rects(shape: &egui::Shape, out: &mut Vec<(Rect, egui::Color32)>) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| filled_rects(s, out)),
        egui::Shape::Rect(rect) => out.push((rect.rect, rect.fill)),
        _ => {}
    }
}

fn filled_rects_in_order(output: &egui::FullOutput) -> Vec<(Rect, egui::Color32, Rect)> {
    fn walk(shape: &egui::Shape, clip: Rect, out: &mut Vec<(Rect, egui::Color32, Rect)>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, clip, out)),
            egui::Shape::Rect(r) if r.fill.a() > 0 => out.push((r.rect, r.fill, clip)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, clipped.clip_rect, &mut out);
    }
    out
}

fn over(top: egui::Color32, bottom: egui::Color32) -> egui::Color32 {
    let (t, b) = (egui::Rgba::from(top), egui::Rgba::from(bottom));
    let keep = 1.0 - t.a();
    egui::Color32::from(egui::Rgba::from_rgba_premultiplied(
        t.r() + b.r() * keep,
        t.g() + b.g() * keep,
        t.b() + b.b() * keep,
        t.a() + b.a() * keep,
    ))
}

fn colour_at(rects: &[(Rect, egui::Color32, Rect)], point: Pos2) -> egui::Color32 {
    rects
        .iter()
        .filter(|(rect, _, clip)| rect.contains(point) && clip.contains(point))
        .fold(egui::Color32::TRANSPARENT, |below, (_, fill, _)| {
            over(*fill, below)
        })
}

fn highlighted(output: &egui::FullOutput, label: &str, accent: egui::Color32) -> bool {
    let center = text_rect(output, label).center();
    let mut rects = Vec::new();
    for clipped in &output.shapes {
        filled_rects(&clipped.shape, &mut rects);
    }
    rects
        .iter()
        .any(|(rect, fill)| *fill == accent && rect.contains(center) && rect.height() < 40.0)
}

fn line_points(shape: &egui::Shape, out: &mut Vec<Pos2>) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| line_points(s, out)),
        egui::Shape::Path(path) => out.extend_from_slice(&path.points),
        egui::Shape::LineSegment { points, .. } => out.extend_from_slice(points),
        _ => {}
    }
}

fn apply_theme(harness: &mut Harness, palette: &crate::theme::ThemePalette) {
    let interface = palette.interface_colors();
    let visuals = crate::os_style::platform_visuals_with(
        palette.base,
        egui::Color32::TRANSPARENT,
        interface.as_ref(),
    );
    harness.ctx.set_visuals(visuals);
    crate::interface_tokens::set_interface_colors(&harness.ctx, interface);
}

fn themes() -> Vec<(&'static str, crate::theme::ThemePalette)> {
    let neutral_white: crate::theme::ThemePalette =
        serde_json::from_str(include_str!("../../themes/white.json"))
            .expect("the shipped Neutral White palette parses");
    vec![
        ("Dark", crate::theme::ThemePalette::dark()),
        ("Neutral White", neutral_white),
    ]
}

#[test]
fn each_tab_shows_its_rows_and_fixed_columns() {
    let catalog = ScaleCatalog::default();
    let p = picker(48.0, true, &catalog, true);
    let face = closed_label(p, &HOST);
    let mut harness = Harness::new();
    let mut custom_input = None;
    let mut focus_pending = false;
    let mut show = |ui: &mut egui::Ui| {
        super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
    };
    harness.settle(2, &mut show);
    open_popup(&mut harness, &face, &mut show);

    let arch = [
        "12\"", "6\"", "3\"", "1 1/2\"", "1\"", "3/4\"", "1/2\"", "3/8\"", "1/4\"", "3/16\"",
        "1/8\"", "3/32\"", "1/16\"", "1/32\"",
    ];
    let frame = harness.frame(Vec::new(), &mut show);
    for want in arch {
        assert!(texts(&frame).iter().any(|text| text == want), "{want:?}");
    }
    assert_fixed_once_per_row(&frame, &arch, "= 1'-0\"", true);

    click_text(&mut harness, "Metric", &mut show);
    let frame = harness.frame(Vec::new(), &mut show);
    for want in [
        "Drawing to building",
        "2:1",
        "1:1",
        "1:2",
        "1:5",
        "1:10",
        "1:20",
        "1:25",
        "1:40",
        "1:50",
        "1:100",
        "1:200",
        "1:500",
        "1:1000",
    ] {
        assert!(texts(&frame).iter().any(|text| text == want), "{want:?}");
    }

    click_text(&mut harness, "Engineering", &mut show);
    let frame = harness.frame(Vec::new(), &mut show);
    let eng = ["10'", "20'", "30'", "40'", "50'", "60'", "100'"];
    for want in eng {
        assert!(texts(&frame).iter().any(|text| text == want), "{want:?}");
    }
    assert_fixed_once_per_row(&frame, &eng, "1\" =", false);
}

#[test]
fn picking_a_scale_on_each_tab_returns_its_ratio() {
    let catalog = ScaleCatalog::default();
    for (tab, scale, want) in [
        ("Architectural", "1/2\"", 24.0),
        ("Engineering", "20'", 240.0),
        ("Metric", "1:50", 50.0),
    ] {
        let p = picker(1.0, true, &catalog, true);
        let face = closed_label(p, &HOST);
        let mut harness = Harness::new();
        let mut custom_input = None;
        let mut focus_pending = false;
        let picked = Cell::new(None);
        let popup_id = Cell::new(None);
        let mut show = |ui: &mut egui::Ui| {
            let result = super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
            picked.set(result.selected_ratio.or(picked.get()));
            popup_id.set(Some(egui::Popup::default_response_id(&result.response)));
        };
        harness.settle(2, &mut show);
        open_popup(&mut harness, &face, &mut show);
        if tab != "Architectural" {
            click_text(&mut harness, tab, &mut show);
        }
        click_text(&mut harness, scale, &mut show);
        assert_eq!(picked.get(), Some(want), "picked {scale:?} on {tab}");
        assert!(!egui::Popup::is_id_open(
            &harness.ctx,
            popup_id.get().expect("popup id")
        ));
    }
}

#[test]
fn edit_scales_and_non_editable_states() {
    let catalog = ScaleCatalog::default();
    for open_custom in [false, true] {
        let p = picker(1.0, false, &catalog, true);
        let face = closed_label(p, &HOST);
        let mut harness = Harness::new();
        let mut custom_input = None;
        let mut focus_pending = false;
        let edit_scales = Cell::new(false);
        let popup_id = Cell::new(None);
        let mut show = |ui: &mut egui::Ui| {
            let result = super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
            edit_scales.set(edit_scales.get() || result.edit_scales);
            popup_id.set(Some(egui::Popup::default_response_id(&result.response)));
        };
        harness.settle(2, &mut show);
        open_popup(&mut harness, &face, &mut show);
        if open_custom {
            click_text(&mut harness, "Custom…", &mut show);
        }
        click_text(&mut harness, "Edit scales…", &mut show);
        drop(show);
        assert!(edit_scales.get());
        assert!(!egui::Popup::is_id_open(
            &harness.ctx,
            popup_id.get().expect("popup id")
        ));
        assert!(custom_input.is_none());
    }

    let mut p = picker(1.0, false, &catalog, true);
    p.editable = false;
    let face = closed_label(p, &HOST);
    let mut harness = Harness::new();
    let mut custom_input = None;
    let mut focus_pending = false;
    let mut show = |ui: &mut egui::Ui| {
        super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
    };
    harness.settle(2, &mut show);
    open_popup(&mut harness, &face, &mut show);
    let metric = texts(&harness.frame(Vec::new(), &mut show));
    assert!(metric.iter().any(|t| t == "Drawing to building"));
    for absent in ["Details", "1:50", "Edit scales…", "Custom…"] {
        assert!(!metric.iter().any(|t| t == absent), "{absent:?}");
    }
}

#[test]
fn custom_input_valid_invalid_escape_and_focus_pending() {
    let catalog = ScaleCatalog::default();
    for (input, want) in [("1/4\" = 1'-0\"", 48.0), ("1\" = 30'", 360.0), ("2:1", 0.5)] {
        let p = picker(1.0, false, &catalog, true);
        let face = closed_label(p, &HOST);
        let mut harness = Harness::new();
        let mut custom_input = None;
        let mut focus_pending = false;
        let picked = Cell::new(None);
        let mut show = |ui: &mut egui::Ui| {
            let result = super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
            picked.set(result.selected_ratio.or(picked.get()));
        };
        harness.settle(2, &mut show);
        open_popup(&mut harness, &face, &mut show);
        click_text(&mut harness, "Custom…", &mut show);
        for ch in input.chars() {
            harness.frame(vec![Event::Text(ch.to_string())], &mut show);
            harness.frame(Vec::new(), &mut show);
        }
        harness.key(Key::Enter, &mut show);
        drop(show);
        assert_eq!(picked.get(), Some(want), "input={input:?}");
        assert!(custom_input.is_none());
    }

    let p = picker(1.0, false, &catalog, true);
    let face = closed_label(p, &HOST);
    let mut harness = Harness::new();
    let mut custom_input = None;
    let mut focus_pending = false;
    let picked = Cell::new(None);
    let popup_id = Cell::new(None);
    let mut show = |ui: &mut egui::Ui| {
        let result = super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
        picked.set(result.selected_ratio.or(picked.get()));
        popup_id.set(Some(egui::Popup::default_response_id(&result.response)));
    };
    harness.settle(2, &mut show);
    open_popup(&mut harness, &face, &mut show);
    click_text(&mut harness, "Custom…", &mut show);
    for ch in "banana".chars() {
        harness.frame(vec![Event::Text(ch.to_string())], &mut show);
        harness.frame(Vec::new(), &mut show);
    }
    let enter_frame = harness.frame(
        vec![Event::Key {
            key: Key::Enter,
            physical_key: Some(Key::Enter),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        &mut show,
    );
    drop(show);
    assert!(texts(&enter_frame).iter().any(|t| t == "Not a scale"));
    assert_eq!(picked.get(), None);
    assert_eq!(custom_input.as_deref(), Some("banana"));
    assert!(egui::Popup::is_id_open(
        &harness.ctx,
        popup_id.get().expect("popup id")
    ));

    let mut harness = Harness::new();
    let mut custom_input = Some("1:75".to_owned());
    let mut focus_pending = true;
    let popup_id = Cell::new(None);
    let picked = Cell::new(None);
    let pending = Cell::new(true);
    let mut show = |ui: &mut egui::Ui| {
        let result = super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
        picked.set(result.selected_ratio.or(picked.get()));
        pending.set(focus_pending);
        popup_id.set(Some(egui::Popup::default_response_id(&result.response)));
    };
    harness.settle(3, &mut show);
    let frame = harness.frame(Vec::new(), &mut show);
    assert!(egui::Popup::is_id_open(
        &harness.ctx,
        popup_id.get().expect("popup id")
    ));
    assert!(texts(&frame).iter().any(|t| t == "1:75"));
    assert!(!pending.get(), "the open field must consume the focus request");
    assert!(harness.ctx.memory(|mem| mem.has_focus(custom_input_id(
        popup_id.get().expect("popup id")
    ))));
    harness.key(Key::Escape, &mut show);
    harness.settle(2, &mut show);
    drop(show);
    assert_eq!(picked.get(), None, "Escape must not choose a scale");
    assert!(custom_input.is_none());
    assert!(!egui::Popup::is_id_open(
        &harness.ctx,
        popup_id.get().expect("popup id")
    ));
}

#[test]
fn custom_hidden_scales_and_empty_groups() {
    let mut catalog = ScaleCatalog::default();
    catalog.imperial.custom_ratios = vec![19.2, 4.8, 180.0];
    catalog.imperial.hidden_builtin_ratios = vec![48.0];
    catalog.imperial.hidden_custom_ratios = vec![4.8];
    catalog.metric.custom_ratios = vec![75.0];
    catalog.metric.hidden_custom_ratios = vec![75.0];
    catalog.metric.hidden_builtin_ratios = vec![0.5, 1.0, 2.0, 5.0, 10.0];
    let p = picker(48.0, true, &catalog, true);
    let face = closed_label(p, &HOST);
    let mut harness = Harness::new();
    let mut custom_input = None;
    let mut focus_pending = false;
    let mut show = |ui: &mut egui::Ui| {
        super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
    };
    harness.settle(2, &mut show);
    open_popup(&mut harness, &face, &mut show);

    let arch = texts(&harness.frame(Vec::new(), &mut show));
    assert!(arch.iter().any(|t| t == "Your scales"));
    assert!(arch.iter().any(|t| t == "5/8\""));
    assert!(!arch.iter().any(|t| t == "2 1/2\""));
    assert!(!arch.iter().any(|t| t == "1/4\""));

    click_text(&mut harness, "Engineering", &mut show);
    let eng = texts(&harness.frame(Vec::new(), &mut show));
    assert!(eng.iter().any(|t| t == "15'"));

    click_text(&mut harness, "Metric", &mut show);
    let metric = texts(&harness.frame(Vec::new(), &mut show));
    assert!(!metric.iter().any(|t| t == "Your scales"));
    assert!(!metric.iter().any(|t| t == "Details"));
    assert!(metric.iter().any(|t| t == "Plans and sections"));
}

#[test]
fn highlight_follows_picked_tab_and_closed_popup_skips_measurement() {
    let catalog = ScaleCatalog::default();
    let p = picker(1.0, true, &catalog, true);
    let face = closed_label(p, &HOST);
    let mut harness = Harness::new();
    let accent = crate::interface_tokens::interface_colors(&harness.ctx).pill_active;
    let mut custom_input = None;
    let mut focus_pending = false;
    let popup_id = Cell::new(None);
    let mut show = |ui: &mut egui::Ui| {
        let result = super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
        popup_id.set(Some(egui::Popup::default_response_id(&result.response)));
    };
    harness.settle(4, &mut show);
    let popup_id = popup_id.get().expect("popup id");
    assert!(harness
        .ctx
        .data(|data| data.get_temp::<MeasuredPopupSize>(popup_id.with("measured_size")))
        .is_none());

    open_popup(&mut harness, &face, &mut show);
    harness.advance(1.0);
    assert!(harness
        .ctx
        .data(|data| data.get_temp::<MeasuredPopupSize>(popup_id.with("measured_size")))
        .is_some());
    assert!(highlighted(
        &harness.frame(Vec::new(), &mut show),
        "12\"",
        accent
    ));

    click_text(&mut harness, "Metric", &mut show);
    assert!(!highlighted(
        &harness.frame(Vec::new(), &mut show),
        "1:1",
        accent
    ));
    click_text(&mut harness, "1:1", &mut show);
    open_popup(&mut harness, &face, &mut show);
    harness.advance(1.0);
    assert!(highlighted(
        &harness.frame(Vec::new(), &mut show),
        "1:1",
        accent
    ));
}

#[test]
fn fit_label_tiers_and_show_in_truncation() {
    let catalog = ScaleCatalog::default();
    let full = "1/4\" = 1'-0\"";
    let tight = "1/4\"=1'-0\"";
    let head = "1/4\"";
    let mut harness = Harness::new();
    let widths = Cell::new((0.0_f32, 0.0_f32, 0.0_f32));
    let results = RefCell::new((String::new(), String::new(), String::new()));
    let mut show = |ui: &mut egui::Ui| {
        let font = HOST.value_font(ui);
        let ink = ui.visuals().text_color();
        let measure = |text: &str| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), ink)
                .size()
                .x
        };
        let full_w = measure(full);
        let tight_w = measure(tight);
        let head_w = measure(head);
        widths.set((full_w, tight_w, head_w));
        *results.borrow_mut() = (
            fit_label(ui, &HOST, full, full_w + 28.5),
            fit_label(ui, &HOST, full, tight_w + 28.5),
            fit_label(ui, &HOST, full, head_w + 28.5),
        );
    };
    harness.settle(2, &mut show);
    let (_, _, head_w) = widths.get();
    assert_eq!(
        *results.borrow(),
        (full.to_owned(), tight.to_owned(), head.to_owned())
    );

    let p = picker(48.0, true, &catalog, true);
    let mut harness = Harness::new();
    let mut custom_input = None;
    let mut focus_pending = false;
    let mut show = |ui: &mut egui::Ui| {
        super::show_in(
            ui,
            p,
            &HOST,
            &mut custom_input,
            &mut focus_pending,
            Some(head_w + 28.5),
        );
    };
    harness.settle(2, &mut show);
    let closed = texts(&harness.frame(Vec::new(), &mut show));
    assert!(closed.iter().any(|t| t == head));
    assert!(!closed.iter().any(|t| t == full));
}

#[test]
fn omitted_card_edge_keeps_inverse_fillet_in_both_directions() {
    for upward in [false, true] {
        let mut harness = Harness::new();
        let tab = Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(100.0, 30.0));
        let edge = if upward { tab.top() } else { tab.bottom() };
        let frame = harness.frame(Vec::new(), &mut |ui| {
            let trim = if upward {
                crate::menu::tab_trim_above_with
            } else {
                crate::menu::tab_trim_with
            };
            trim(
                ui,
                tab,
                edge,
                egui::Color32::BLACK,
                egui::Color32::WHITE,
                egui::Stroke::new(1.0, egui::Color32::GRAY),
                None,
            );
        });
        let mut points = Vec::new();
        for clipped in &frame.shapes {
            line_points(&clipped.shape, &mut points);
        }
        assert!(
            points.iter().any(|point| {
                point.x > tab.right() + 1.0 && (point.y - edge).abs() <= 0.5
            }),
            "upward={upward}: missing inverse fillet"
        );
    }
}

#[test]
fn joined_tab_outline_and_solid_fill_in_dark_and_neutral_white() {
    let catalog = ScaleCatalog::default();
    let behind = egui::Color32::from_rgb(255, 0, 255);
    for (theme, palette) in themes() {
        for opens_upward in [true, false] {
            let p = picker(48.0, true, &catalog, opens_upward);
            let face = closed_label(p, &HOST);
            let mut harness = Harness::new();
            apply_theme(&mut harness, &palette);
            let mut custom_input = None;
            let mut focus_pending = false;
            let popup_id = Cell::new(None);
            let button = Cell::new(Rect::NOTHING);
            let mut show = |ui: &mut egui::Ui| {
                ui.add_space(300.0);
                ui.horizontal(|ui| {
                    ui.add_space(500.0);
                    let known = button.get();
                    if known != Rect::NOTHING {
                        ui.painter().rect_filled(
                            known.expand2(FOOT_EXPAND).shrink(4.0),
                            0.0,
                            behind,
                        );
                    }
                    let result =
                        super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
                    popup_id.set(Some(egui::Popup::default_response_id(&result.response)));
                    button.set(result.response.rect);
                });
            };
            harness.settle(3, &mut show);
            open_popup(&mut harness, &face, &mut show);
            harness.advance(1.0);
            let frame = harness.frame(Vec::new(), &mut show);
            let body = harness
                .ctx
                .read_response(popup_id.get().expect("popup id"))
                .expect("popup response")
                .rect;
            let foot = button.get().expand2(FOOT_EXPAND);
            let card = crate::menu::menu_frame(&harness.ctx).fill;
            let rects = filled_rects_in_order(&frame);

            let mut y = foot.top() + 4.5;
            while y < foot.bottom() - 3.5 {
                let mut x = foot.left() + 4.5;
                while x < foot.right() - 3.5 {
                    let at = egui::pos2(x, y);
                    assert_eq!(
                        colour_at(&rects, at),
                        card,
                        "{theme} upward={opens_upward} at {at:?}"
                    );
                    x += 1.0;
                }
                y += 1.0;
            }
            let mut points = Vec::new();
            for clipped in &frame.shapes {
                line_points(&clipped.shape, &mut points);
            }
            assert!(
                points.iter().any(|point| {
                    (point.x - foot.left()).abs() <= 1.0
                        && (foot.top() - 1.0..=foot.bottom() + 1.0).contains(&point.y)
                }),
                "{theme} upward={opens_upward}: missing tab trim"
            );
            let outline_right = points.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
            assert!(
                outline_right <= body.right() + 1.0,
                "{theme} upward={opens_upward}: outline stepped past right edge"
            );
        }
    }
}

#[test]
fn one_size_for_all_tabs_and_tall_popup_stays_on_screen() {
    use crate::theme::{apply_interface_scale, apply_text_scale, InterfaceScale, TextScale};

    let mut catalog = ScaleCatalog::default();
    catalog.metric.custom_ratios = vec![75.0, 125.0];
    catalog.imperial.custom_ratios = vec![19.2, 180.0];

    for scale in [100, 125, 150] {
        let mut harness = Harness::new();
        harness.set_screen_size(Vec2::new(1200.0, 1000.0));
        apply_interface_scale(&harness.ctx, InterfaceScale::new(scale));
        apply_text_scale(&harness.ctx, TextScale::new(scale));
        let p = picker(1.0, false, &catalog, true);
        let face = closed_label(p, &HOST);
        let mut custom_input = None;
        let mut focus_pending = false;
        let popup_id = Cell::new(None);
        let mut show = |ui: &mut egui::Ui| {
            let result = super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
            popup_id.set(Some(egui::Popup::default_response_id(&result.response)));
        };
        harness.settle(2, &mut show);
        open_popup(&mut harness, &face, &mut show);
        let popup_id = popup_id.get().expect("popup id");
        let base = harness.ctx.read_response(popup_id).expect("popup").rect;
        for tab in ["Engineering", "Metric", "Architectural"] {
            click_text(&mut harness, tab, &mut show);
            let rect = harness.ctx.read_response(popup_id).expect("popup").rect;
            assert_eq!(rect, base, "scale={scale}% tab={tab}");
        }
    }

    catalog.metric.custom_ratios.extend((101..=140).map(f64::from));
    for opens_upward in [true, false] {
        let mut harness = Harness::new();
        harness.set_screen_size(Vec2::new(900.0, 240.0));
        apply_interface_scale(&harness.ctx, InterfaceScale::new(150));
        apply_text_scale(&harness.ctx, TextScale::new(150));
        let p = picker(1.0, false, &catalog, opens_upward);
        let face = closed_label(p, &HOST);
        let mut custom_input = Some("1:75".to_owned());
        let mut focus_pending = false;
        let popup_id = Cell::new(None);
        let mut show = |ui: &mut egui::Ui| {
            let result = super::show(ui, p, &HOST, &mut custom_input, &mut focus_pending);
            popup_id.set(Some(egui::Popup::default_response_id(&result.response)));
        };
        harness.settle(2, &mut show);
        open_popup(&mut harness, &face, &mut show);
        let screen = harness.ctx.content_rect();
        let rect = harness
            .ctx
            .read_response(popup_id.get().expect("popup id"))
            .expect("popup")
            .rect;
        assert!(
            screen.expand(0.5).contains_rect(rect),
            "upward={opens_upward}: popup {rect:?} exceeds screen {screen:?}"
        );

        harness.frame(
            vec![
                Event::PointerMoved(rect.center()),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -3000.0),
                    modifiers: Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                },
            ],
            &mut show,
        );
        harness.settle(12, &mut show);
        let frame = harness.frame(Vec::new(), &mut show);
        assert!(
            frame.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text)
                    if text.galley.text() == "Edit scales…"
                        && clipped.clip_rect.expand(0.5).contains_rect(
                            Rect::from_min_size(text.pos, text.galley.size())
                        )
                        && screen.expand(0.5).contains_rect(
                            Rect::from_min_size(text.pos, text.galley.size())
                        ))
            }),
            "upward={opens_upward}: footer must be reachable by scrolling"
        );
    }
}

#[test]
fn host_preset_labels_survive_classification_and_display() {
    let catalog = ScaleCatalog::default();
    let imperial = [
        ScalePreset {
            label: "¼″ = 1′-0″",
            ratio: 48.0,
        },
        ScalePreset {
            label: "1″ = 20′",
            ratio: 240.0,
        },
    ];
    let metric = [ScalePreset {
        label: "Planning scale",
        ratio: 50.0,
    }];
    let p = ScalePicker {
        imperial_presets: &imperial,
        metric_presets: &metric,
        ..picker(50.0, false, &catalog, false)
    };

    for (tab, ratio, chip) in [
        (ScaleTab::Architectural, 48.0, "¼″"),
        (ScaleTab::Engineering, 240.0, "20′"),
        (ScaleTab::Metric, 50.0, "Planning scale"),
    ] {
        assert!(groups_for(tab, p, &HOST)
            .iter()
            .flat_map(|group| &group.entries)
            .any(|entry| entry.0 == ratio && entry.1 == chip));
    }
    assert_eq!(closed_label(p, &HOST), "Planning scale");
}

#[test]
fn popup_measurement_refreshes_when_host_content_changes() {
    let mut catalog = ScaleCatalog::default();
    catalog.metric.custom_ratios = vec![75.0];
    let p = ScalePicker {
        imperial_presets: &[],
        metric_presets: &[],
        ..picker(1.0, false, &catalog, false)
    };
    let metric = (1..=40)
        .map(|ratio| ScalePreset {
            label: "Metric preset",
            ratio: f64::from(ratio),
        })
        .collect::<Vec<_>>();
    let mut harness = Harness::new();
    harness.frame(Vec::new(), &mut |ui| {
        let id = ui.scope_id().with("popup_measurement");
        let size_before = measured_popup_size(ui, &HOST, p, id, false);
        let p = ScalePicker {
            metric_presets: &metric,
            ..p
        };
        let size_after = measured_popup_size(ui, &HOST, p, id, false);
        assert!(size_after.y > size_before.y);
        assert_eq!(
            size_after,
            measured_popup_size(ui, &HOST, p, id.with("fresh"), false)
        );
        let key = id.with("measured_size");
        let ctx = ui.ctx().clone();
        let cached_content = || {
            ctx
                .data(|data| data.get_temp::<MeasuredPopupSize>(key))
                .expect("cached size")
                .content
        };
        let before_caption = cached_content();
        let p = ScalePicker {
            custom_label: "Enter a custom drawing scale…",
            ..p
        };
        measured_popup_size(ui, &HOST, p, id, false);
        let before_format = cached_content();
        assert_ne!(before_caption, before_format);

        let host = FakeHost {
            custom_metric_label: "Custom 1:75",
        };
        measured_popup_size(ui, &host, p, id, false);
        assert_ne!(before_format, cached_content());
    });
}

#[test]
fn pure_helpers_pin_fractions_labels_tabs_and_groups() {
    let catalog = ScaleCatalog::default();
    let plain = picker(48.0, true, &catalog, true);

    assert_eq!(format_fraction(0.0), "0");
    assert_eq!(format_fraction(12.0), "12");
    assert_eq!(format_fraction(0.25), "1/4");
    assert_eq!(format_fraction(0.09375), "3/32");
    assert_eq!(format_fraction(1.5), "1 1/2");
    assert_eq!(format_fraction(1.0 / 64.0), "1/64");
    assert_eq!(format_fraction(1.0 / 128.0), "1/64");
    assert!(ScaleList::contains_ratio(&[48.0, f64::NAN], 48.0 + 1e-9));
    assert!(!ScaleList::contains_ratio(&[48.0, f64::NAN], f64::NAN));
    assert_eq!(custom_tab(plain, 180.0, false), ScaleTab::Engineering);
    assert_eq!(custom_tab(plain, 19.2, false), ScaleTab::Architectural);
    assert_eq!(custom_tab(plain, 75.0, true), ScaleTab::Metric);
    assert_eq!(
        tab_of_ratio(plain, 1.0, true, ScaleTab::Architectural),
        ScaleTab::Metric
    );
    assert_eq!(
        scale_full_label(plain, &HOST, 180.0, ScaleTab::Engineering),
        "1\" = 15'"
    );
    assert_eq!(
        scale_full_label(plain, &HOST, 0.25, ScaleTab::Metric),
        "4:1"
    );

    let arch: Vec<(&str, usize)> = groups_for(ScaleTab::Architectural, plain, &HOST)
        .into_iter()
        .map(|g| (g.heading, g.entries.len()))
        .collect();
    assert_eq!(
        arch,
        vec![
            ("Details", 6),
            ("Plans and sections", 7),
            ("Site and context", 1),
            ("Your scales", 0),
        ]
    );
}
