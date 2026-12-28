use super::*;
use egui::{vec2, Event, Key, Modifiers, Pos2, Rect, Shape};

#[derive(Default)]
struct FakeHost {
    taken: bool,
    native: Option<egui::Context>,
    native_close: bool,
    native_frames: usize,
    preview: Option<Rect>,
    area: usize,
    whole_sheet: bool,
    extra: bool,
}

impl PrintHost for FakeHost {
    fn length_text(&self, mm: f64, _: bool) -> String {
        format!("{mm} mm")
    }
    fn parse_length(&self, text: &str) -> Option<f64> {
        text.parse().ok()
    }
    fn unit_word(&self) -> &'static str {
        "mm"
    }
    fn heading_font(&self, _: &egui::Ui, size: f32) -> egui::FontId {
        egui::FontId::proportional(size)
    }
}

impl MainPrintHost for FakeHost {
    fn paper_sizes_window(
        &mut self,
        _: &egui::Context,
        dialog: &mut PrintDialog,
        saved: f32,
    ) -> PaperSizesWindow {
        let Some(ctx) = self.native.clone() else {
            return PaperSizesWindow::Embedded;
        };
        self.native_frames += 1;
        let mut zoom = None;
        if !self.native_close {
            let out = crate::layout_output(ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760., 820.))),
                    ..Default::default()
                },
                |ui| {
                    zoom = paper_sizes_contents(ui, dialog, saved, self, true);
                },
            ));
            let has = |label: &str| {
                out.shapes
                    .iter()
                    .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==label))
            };
            assert!(has("Done"));
            assert!(!has("Paper Sizes") && !has("×"));
        }
        PaperSizesWindow::Native {
            closed: self.native_close,
            zoom,
        }
    }
    fn draw_preview(
        &mut self,
        ui: &mut egui::Ui,
        _: &mut PrintDialog,
        rect: Rect,
        response: &egui::Response,
    ) {
        assert_eq!(response.rect, rect);
        self.preview = Some(rect);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Sample drawing",
            egui::FontId::proportional(13.),
            ui.visuals().text_color(),
        );
    }
    fn source_column(&mut self, ui: &mut egui::Ui, _: &mut PrintDialog) {
        crate::folding_group::FoldingGroup::new(
            ui.make_persistent_id("print_source_group"),
            "1 Source",
        )
        .default_open(true)
        .show(ui, |rows, ui| {
            rows.row(ui, |ui| {
                ui.label("Workspace");
            });
            rows.row(ui, |ui| {
                crate::dropdown::Dropdown::new("print_source")
                    .width(ui.available_width())
                    .selected_text("Plan")
                    .options(vec![crate::dropdown::DropdownOption::new("Plan")])
                    .selected(Some(0))
                    .show(ui);
            });
        });
    }
    fn extra_rows(
        &mut self,
        rows: &mut crate::folding_group::GroupRows,
        ui: &mut egui::Ui,
        _: &mut PrintDialog,
    ) {
        if self.extra {
            rows.row(ui, |ui| {
                ui.label("Extra options");
            });
        }
    }
    fn length_field(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        mm: f64,
        width: Option<f32>,
    ) -> Option<f64> {
        let mut value = self.length_text(mm, true);
        ui.add(
            crate::value_field::ValueField::singleline(&mut value)
                .with(|e| e.id(id).desired_width(width.unwrap_or(100.))),
        );
        None
    }
    fn imperial(&self) -> bool {
        true
    }
    fn parse_scale(&self, text: &str) -> Option<f64> {
        text.trim_start_matches("1:").parse().ok()
    }
    fn keyboard_taken(&self, _: &egui::Context) -> bool {
        self.taken
    }
    fn print_area(&self) -> AreaOptions {
        AreaOptions {
            options: ["Extents", "View"]
                .map(crate::dropdown::DropdownOption::new)
                .into(),
            current: self.area,
            editable: !self.whole_sheet,
        }
    }
    fn choose_area(&mut self, index: usize, _: &mut PrintDialog) {
        self.area = index;
    }
    fn preview_theme(&self, ui: &egui::Ui) -> crate::mini_ribbon::MiniRibbonTheme {
        let v = ui.visuals();
        crate::mini_ribbon::MiniRibbonTheme {
            surface: v.window_fill(),
            border: v.window_stroke.color,
            border_width: 1.,
            label_foreground: v.text_color(),
            label_background: v.panel_fill,
            tool_accent: self.tool_accent(ui),
        }
    }
    fn preview_glyphs(&self) -> crate::mini_ribbon::GlyphPainter<'_> {
        &|p, _, rect, key, color| crate::tool_icons::draw(p, rect, key, color)
    }
}

struct Harness {
    ctx: egui::Context,
    host: FakeHost,
    dialog: PrintDialog,
    time: f64,
    scale: f32,
    paper_zoom: f32,
    size: egui::Vec2,
    labels: Vec<(String, Rect)>,
}
impl Harness {
    fn new(scale: f32) -> Self {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        Self {
            ctx,
            host: FakeHost::default(),
            dialog: PrintDialog::seed(&PaperSize::standard_sizes(), &[], &[], true, None),
            scale,
            paper_zoom: 1.,
            size: vec2(1360., 860.),
            time: 0.,
            labels: vec![],
        }
    }
    fn frame(&mut self, events: Vec<Event>) -> PrintOutcome {
        self.time += 0.05;
        let modifiers = events
            .iter()
            .find_map(|e| {
                if let Event::Key { modifiers, .. } = e {
                    Some(*modifiers)
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let mut result = PrintOutcome::default();
        let out = crate::layout_output(
            self.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                    events: std::iter::once(Event::ModifiersChanged(modifiers))
                        .chain(events)
                        .collect(),
                    time: Some(self.time),
                    ..Default::default()
                },
                |ui| {
                    result = render_window(
                        ui,
                        &mut self.dialog,
                        self.scale,
                        self.paper_zoom,
                        &mut self.host,
                    );
                },
            ),
        );
        fn collect(shape: &Shape, clip: Rect, texts: &mut Vec<(String, Rect)>) {
            match shape {
                Shape::Vec(v) => v.iter().for_each(|s| collect(s, clip, texts)),
                Shape::Text(t) => {
                    let r = Rect::from_min_size(t.pos, t.galley.size());
                    if clip.intersects(r) {
                        texts.push((t.galley.text().into(), r));
                    }
                }
                _ => {}
            }
        }
        self.labels.clear();
        for s in out.shapes {
            collect(&s.shape, s.clip_rect, &mut self.labels);
        }
        result
    }
    fn rect(&self, label: &str) -> Rect {
        self.labels
            .iter()
            .find(|(t, _)| t == label)
            .unwrap_or_else(|| {
                panic!(
                    "missing {label}: {:?}",
                    self.labels.iter().map(|x| &x.0).collect::<Vec<_>>()
                )
            })
            .1
    }
    fn click(&mut self, text: &str) -> PrintOutcome {
        let pos = self.rect(text).center();
        let button = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let down = self.frame(vec![Event::PointerMoved(pos), button(true)]);
        assert!(!down.print);
        self.frame(vec![button(false)])
    }
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
    }
}

#[test]
fn first_click_print_stays_put_and_fires_once() {
    for scale in [1., 1.25] {
        let mut h = Harness::new(scale);
        h.frame(vec![]);
        let print = h.rect("Print");
        assert!(Rect::from_min_size(Pos2::ZERO, h.size).contains_rect(print));
        assert!(h.click("Print").print);
        for _ in 0..4 {
            assert!(!h.frame(vec![]).print);
            assert!((print.center() - h.rect("Print").center()).length() < 0.5);
        }
        h.dialog.busy = true;
        h.frame(vec![]);
        assert!(!h.click("Print").print);
        assert!(h.click("Close").close);
    }
}

#[test]
fn same_as_last_print_and_undo_respect_keyboard_ownership() {
    let mut h = Harness::new(1.);
    let before = h.dialog.last_print_record().unwrap();
    let mut last = before.clone();
    last.landscape = false;
    last.scale = PrintScale::Ratio(48.);
    h.dialog.last_print = Some(last.clone());
    h.host.taken = true;
    h.key(Key::P, Modifiers::NONE);
    assert_eq!(h.dialog.last_print_record(), Some(before.clone()));
    h.host.taken = false;
    h.key(Key::P, Modifiers::NONE);
    assert_eq!(h.dialog.last_print_record(), Some(last.clone()));
    h.host.taken = true;
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.dialog.last_print_record(), Some(last.clone()));
    h.host.taken = false;
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.dialog.last_print_record(), Some(before));
    h.click("Same as last print");
    assert_eq!(h.dialog.last_print_record(), Some(last));
}

#[test]
fn source_preview_setup_and_footer_keep_their_columns() {
    for scale in [1., 1.25] {
        let mut h = Harness::new(scale);
        for _ in 0..3 {
            h.frame(vec![]);
        }
        let preview = h.host.preview.unwrap();
        assert!(h.rect("Plan").bottom() < preview.top());
        assert!(preview.contains_rect(h.rect("Sample drawing")));
        assert!(preview.contains_rect(
            h.ctx
                .data(|d| d.get_temp::<Rect>(preview_pods_rect_id()))
                .unwrap()
        ));
        for label in [
            "2 Setup",
            "Same as last print",
            "Print area",
            "Paper size",
            "Orientation",
            "Scale",
            "Horizontal offset",
            "Vertical offset",
            "Colors",
            "Paper color",
        ] {
            assert!(h.rect(label).left() > preview.right(), "{label}");
        }
        assert!(preview.bottom() < h.rect("Print").top());
        assert!(h.rect("Close").right() < h.rect("Print").left());
        assert!(h.rect(&crate::manager_window::zoom_text(scale)).right() < h.rect("Close").left());
        let screen = Rect::from_min_size(Pos2::ZERO, h.size);
        assert!(screen.contains_rect(h.rect("Copies")));
        assert!(h.rect("Center").top() >= h.rect("Scale").bottom());
        let paper = h.rect("Paper size");
        let orientation = h.rect("Orientation");
        assert!(paper.top() < orientation.bottom() && orientation.top() < paper.bottom());
        let weight_y = h
            .labels
            .iter()
            .filter(|(t, _)| t == "As drawn")
            .map(|(_, r)| r.center().y)
            .fold(f32::NEG_INFINITY, f32::max);
        for label in ["Scaled", "Override", "Hairline"] {
            assert!((h.rect(label).center().y - weight_y).abs() < 2.);
        }
        let print = h.rect("Print");
        assert!(
            print.center().x > screen.right() - 120. * scale
                && print.center().y > screen.bottom() - 120. * scale
        );
        assert!((print.center().x - h.rect("Close").center().x - 128. * scale).abs() < 2.);
        assert!(!h.labels.iter().any(|(s, _)| matches!(
            s.as_str(),
            "Unaligned" | "SNAP" | "OSNAP" | "ORTHO" | "POLAR" | "GSNAP"
        )));
        h.size.y = 1600.;
        h.host.extra = true;
        h.frame(vec![]);
        for label in [
            "Extra options",
            "Line Weights",
            "Line weights",
            "Scaled",
            "Override",
            "Hairline",
            "3 Output",
            "Destination",
            "Properties…",
            "Batch Output…",
            "Copies",
        ] {
            h.rect(label);
        }
    }
}

#[test]
fn preview_buttons_switch_views_and_request_host_actions() {
    let mut h = Harness::new(1.);
    h.frame(vec![]);
    h.click("draw area");
    assert!(h.dialog.drawing_area);
    h.click("from selection");
    assert!(std::mem::take(&mut h.dialog.from_selection_requested));
    h.click("page");
    assert_eq!(h.dialog.view, PrintView::Page);
    h.frame(vec![]);
    h.click("from selection");
    assert!(!h.dialog.from_selection_requested);
    h.click("extents");
    assert!(h.dialog.zoom_extents_requested);
    h.click("area");
    assert_eq!(h.dialog.view, PrintView::Area);
    h.host.whole_sheet = true;
    h.frame(vec![]);
    assert!(!h.labels.iter().any(|(s, _)| s == "from selection"));
    h.click("draw area");
    assert!(h.dialog.drawing_area);
}

#[test]
fn small_windows_keep_the_preview_above_the_footer() {
    for (scale, size) in [
        (1., vec2(960., 640.)),
        (1., vec2(700., 420.)),
        (0.5, vec2(480., 320.)),
        (0.5, vec2(300., 200.)),
        (1.25, vec2(1200., 800.)),
        (2., vec2(900., 500.)),
    ] {
        let mut h = Harness::new(scale);
        h.size = size;
        for _ in 0..3 {
            h.frame(vec![]);
        }
        let preview = h.host.preview.unwrap();
        assert!(
            preview.bottom() <= h.rect("Print").top() + 0.5 || preview.height() <= 48.5,
            "{scale} {size:?} {preview:?}"
        );
    }
}

#[test]
fn menu_choices_reach_the_host_and_the_custom_scale_editor() {
    let mut h = Harness::new(1.);
    h.frame(vec![]);
    h.click("Extents");
    for _ in 0..3 {
        h.frame(vec![]);
    }
    h.click("View");
    assert_eq!(h.host.area, 1);
    h.frame(vec![]);
    h.click("Fit");
    for _ in 0..3 {
        h.frame(vec![]);
    }
    h.click("Custom…");
    h.frame(vec![]);
    assert_eq!(h.dialog.custom_scale_input.as_deref(), Some(""));
    h.click("1:40 or 1/4\"=1'-0\"");
    h.frame(vec![Event::Text("1:40".into())]);
    h.click("Use");
    assert_eq!(h.dialog.scale, PrintScale::Ratio(40.));
    assert_eq!(h.dialog.recent_custom_scales, [40.]);
}

#[test]
fn paper_editor_opens_from_the_main_window() {
    let mut h = Harness::new(1.);
    h.frame(vec![]);
    let paper = paper_size_label(&h.dialog.sizes[h.dialog.chosen], h.dialog.landscape);
    h.click(&paper);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    // The defaults fill more than one popup page. Scroll over a visible row.
    h.scroll_down(h.rect("ARCH D · 36 × 24 in").center());
    h.click("Edit paper sizes…");
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(h.dialog.editing_sizes);
    h.rect("Paper Sizes");
    h.click("Done");
    assert!(!h.dialog.editing_sizes);
}

impl Harness {
    fn scroll_down(&mut self, at: Pos2) {
        self.frame(vec![
            Event::PointerMoved(at),
            Event::MouseWheel {
                source: egui::MouseWheelSource::Unknown,
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., -900.),
                modifiers: Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            },
        ]);
        for _ in 0..6 {
            self.frame(vec![]);
        }
    }
}

#[test]
fn wheel_over_preview_leaves_the_print_scale_alone() {
    let mut h = Harness::new(1.);
    h.dialog.scale = PrintScale::Ratio(48.);
    h.frame(vec![]);
    h.scroll_down(h.host.preview.unwrap().center());
    assert_eq!(h.dialog.scale, PrintScale::Ratio(48.));
}

#[test]
fn scale_menu_with_five_recents_reaches_both_custom_choices() {
    for scale in [1., 1.25] {
        for recent in [true, false] {
            let mut h = Harness::new(scale);
            h.dialog.recent_custom_scales = vec![40., 33., 21., 18., 14.];
            h.frame(vec![]);
            h.click("Fit");
            for _ in 0..3 {
                h.frame(vec![]);
            }
            h.scroll_down(h.rect("1:50").center());
            if recent {
                h.click("Custom: 1:14");
                assert_eq!(h.dialog.scale, PrintScale::Ratio(14.));
            } else {
                h.click("Custom…");
                assert_eq!(h.dialog.custom_scale_input.as_deref(), Some(""));
            }
        }
    }
}

#[test]
fn paper_zoom_respects_a_field_claim_after_focus_is_lost() {
    let mut h = Harness::new(1.);
    h.dialog.editing_sizes = true;
    h.paper_zoom = 1.25;
    h.host.taken = true;
    for _ in 0..4 {
        h.frame(vec![]);
    }
    let pos = h.rect("Search paper sizes").center();
    h.frame(vec![Event::PointerMoved(pos)]);
    assert!(!h.ctx.egui_wants_keyboard_input());
    let reset = |pressed| Event::Key {
        key: Key::Num0,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    assert_eq!(h.frame(vec![reset(true)]).paper_sizes_zoom, None);
    h.frame(vec![reset(false)]);
    h.host.taken = false;
    assert_eq!(h.frame(vec![reset(true)]).paper_sizes_zoom, Some(1.));
}

#[test]
fn native_editor_opens_separately_and_title_bar_close_stays_closed() {
    let mut h = Harness::new(1.);
    h.host.native = Some(egui::Context::default());
    h.paper_zoom = 2.;
    h.frame(vec![]);
    let paper = paper_size_label(&h.dialog.sizes[h.dialog.chosen], h.dialog.landscape);
    h.click(&paper);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    h.scroll_down(h.rect("ARCH D · 36 × 24 in").center());
    h.click("Edit paper sizes…");
    assert_eq!(h.frame(vec![]).paper_sizes_zoom, Some(1.5));
    assert!(h.dialog.editing_sizes && h.host.native_frames > 0);
    assert!(!h
        .labels
        .iter()
        .any(|(t, _)| t == "Paper Sizes" || t == "Done"));
    h.host.native_close = true;
    let out = h.frame(vec![]);
    assert!(!out.close && !h.dialog.editing_sizes);
    let count = h.host.native_frames;
    h.frame(vec![]);
    assert_eq!(h.host.native_frames, count);
}
