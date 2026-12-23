//! Headless tests of the sliding ribbon: headless frames at explicit times,
//! fed pointer and key events, checked against the rules in `sliding_pods`.

use super::*;
use crate::ribbon::PodStyle;
use crate::ribbon::{
    last_frame_pod_rects, ribbon_panel_modules, FlyoutItem, FlyoutKind, RibbonFlyout, RibbonGroup,
};
use egui::{Event, Modifiers, PointerButton, Pos2, Vec2};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Seconds between two test frames.
const STEP: f64 = 0.02;

/// A button is 40 points square and 40 points wide, as the default host draws it.
/// With `varied`, each key gets its own width from 30 to 49.
#[derive(Default)]
struct TestHost {
    /// Each icon's key and rectangle, in the order drawn in the last frame.
    rects: RefCell<Vec<(&'static str, Rect)>>,
    /// Each icon's key and whether the fly-out cue was set when it was drawn.
    flags: RefCell<Vec<(&'static str, bool)>>,
    /// The fly-out cue as the ribbon last set it.
    flag: Cell<bool>,
    varied: bool,
    /// Pod fill for the test; `None` keeps the default look.
    fill: Option<egui::Color32>,
}

impl TestHost {
    fn width_of(&self, key: &str) -> f32 {
        if self.varied {
            30.0 + (key.bytes().map(u32::from).sum::<u32>() % 20) as f32
        } else {
            40.0
        }
    }
}

impl RibbonHost for TestHost {
    fn set_has_flyout(&self, has_flyout: bool) {
        self.flag.set(has_flyout);
    }
    fn module_frame_style(&self) -> ModuleFrameStyle {
        ModuleFrameStyle {
            fill: self.fill,
            ..ModuleFrameStyle::default()
        }
    }

    fn button_width(&self, _ui: &egui::Ui, key: &str, _label: &str) -> f32 {
        self.width_of(key)
    }

    fn icon_button(
        &self,
        ui: &mut egui::Ui,
        key: &str,
        _label: &str,
        _selected: bool,
        _enabled: bool,
        _disabled_hint: &str,
    ) -> egui::Response {
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(self.width_of(key), 40.0), Sense::click());
        let key: &'static str = match key {
            "f1" => "f1",
            "f2" => "f2",
            "f3" => "f3",
            "e1" => "e1",
            "e2" => "e2",
            "e3" => "e3",
            "v1" => "v1",
            "v2" => "v2",
            _ => "other",
        };
        self.rects.borrow_mut().push((key, rect));
        self.flags.borrow_mut().push((key, self.flag.get()));
        response
    }
}

fn button(key: &'static str) -> RibbonButton<&'static str> {
    RibbonButton {
        key,
        label: key,
        action: key,
        selected: false,
        enabled: true,
        disabled_hint: "",
        flyout: None,
    }
}

/// A button with a fly-out of one item, keyed "zz" (drawn as "other").
fn with_flyout(key: &'static str) -> RibbonButton<&'static str> {
    RibbonButton {
        flyout: Some(RibbonFlyout {
            kind: FlyoutKind::Alternatives,
            items: vec![FlyoutItem {
                key: "zz",
                label: "zz",
                actions: vec!["zz"],
                enabled: true,
                disabled_hint: "",
            }],
        }),
        ..button(key)
    }
}

fn pod_of(
    label: &'static str,
    buttons: Vec<RibbonButton<&'static str>>,
) -> SlidingPod<'static, &'static str> {
    SlidingPod {
        label,
        items: buttons.into_iter().map(SlidingItem::Button).collect(),
        keep: usize::MAX,
        fill: 1,
        whole: false,
    }
}

fn pod(label: &'static str, keys: &[&'static str]) -> SlidingPod<'static, &'static str> {
    SlidingPod {
        label,
        items: keys
            .iter()
            .map(|&k| SlidingItem::Button(button(k)))
            .collect(),
        keep: usize::MAX,
        fill: 1,
        whole: false,
    }
}

/// File, Edit and View: at 400 points the row compresses.
fn three_pods() -> Vec<SlidingPod<'static, &'static str>> {
    vec![
        pod("File", &["f1", "f2", "f3"]),
        pod("Edit", &["e1", "e2", "e3"]),
        pod("View", &["v1", "v2"]),
    ]
}

/// The same three pods as the main ribbon's groups.
fn three_modules() -> Vec<RibbonModule<'static, &'static str>> {
    three_pods()
        .into_iter()
        .map(|p| {
            RibbonModule::Buttons(RibbonGroup {
                label: p.label,
                buttons: p
                    .items
                    .into_iter()
                    .filter_map(|item| match item {
                        SlidingItem::Button(b) => Some(b),
                        SlidingItem::Control { .. } => None,
                    })
                    .collect(),
            })
        })
        .collect()
}

/// The headless context, its host and the time of the last frame.
struct Run {
    ctx: egui::Context,
    host: TestHost,
    t: f64,
    width: f32,
    quiet: bool,
    morphs: &'static [(&'static str, &'static str)],
    styles: &'static [(&'static str, PodStyle)],
    row: egui::Id,
}

impl Run {
    fn new(width: f32) -> Self {
        Run {
            ctx: egui::Context::default(),
            host: TestHost::default(),
            t: 0.0,
            width,
            quiet: false,
            morphs: &[],
            styles: &[],
            row: egui::Id::unique("sliding_test_row"),
        }
    }

    /// One frame of the sliding ribbon at the next time step.
    fn frame(
        &mut self,
        pods: Vec<SlidingPod<'static, &'static str>>,
        events: Vec<Event>,
    ) -> SlidingRibbonOutput<&'static str> {
        self.t += STEP;
        self.host.rects.borrow_mut().clear();
        self.host.flags.borrow_mut().clear();
        let mut out = None;
        let mut pods = Some(pods);
        let (width, quiet, morphs, styles, t) =
            (self.width, self.quiet, self.morphs, self.styles, self.t);
        let host = &self.host;
        let full = self.ctx.run_ui(input(t, events), |ui| {
            let options = SlidingRibbonOptions {
                width,
                morphs,
                pod_styles: styles,
                quiet,
                frozen: false,
                icon_mid: None,
            };
            let list = pods.take().unwrap_or_default();
            out = Some(ribbon_panel_sliding(ui, self.row, list, &options, host));
        });
        let _ = crate::layout_output(full);
        out.expect("the frame ran")
    }

    /// `seconds` of idle frames over the same pods.
    fn idle(&mut self, seconds: f64, make: impl Fn() -> Vec<SlidingPod<'static, &'static str>>) {
        let frames = (seconds / STEP).ceil() as usize;
        for _ in 0..frames {
            self.frame(make(), Vec::new());
        }
    }

    fn pod_rects(&self) -> Vec<Rect> {
        last_frame_pod_rects(&self.ctx)
    }
}

fn input(t: f64, events: Vec<Event>) -> egui::RawInput {
    egui::RawInput {
        time: Some(t),
        events,
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 400.0))),
        ..Default::default()
    }
}

/// Whether the pods were sliding at the end of the last frame.
fn pods_moving(run: &Run) -> bool {
    run.ctx
        .data(|d| d.get_temp::<SlidingState>(run.row))
        .is_some_and(|s| s.moving)
}

/// The centre of the first icon with `key` drawn in the last frame.
fn icon_at(run: &Run, key: &str) -> Pos2 {
    let rects = run.host.rects.borrow();
    let (_, rect) = rects
        .iter()
        .find(|(k, _)| *k == key)
        .copied()
        .expect("the key was drawn");
    rect.center()
}

fn moved(at: Pos2) -> Event {
    Event::PointerMoved(at)
}

fn press(at: Pos2) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }
}

fn release(at: Pos2) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }
}

fn escape() -> Event {
    Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// The centre of the pod `index` in the last frame.
fn centre_of(run: &Run, index: usize) -> Pos2 {
    run.pod_rects()[index].center()
}

/// The first icon drawn in the last frame, by key and centre.
fn first_icon(run: &Run) -> (&'static str, Pos2) {
    let rects = run.host.rects.borrow();
    let (key, rect) = rects.first().copied().expect("a button was drawn");
    (key, rect.center())
}

#[test]
fn wide_row_places_every_pod_and_button_where_the_main_ribbon_does() {
    let mut slide = Run::new(600.0);
    for _ in 0..200 {
        slide.frame(three_pods(), Vec::new());
    }
    let slide_pods = slide.pod_rects();
    let slide_buttons: Vec<(&'static str, Pos2)> = slide
        .host
        .rects
        .borrow()
        .iter()
        .map(|(k, r)| (*k, r.center()))
        .collect();

    let main_ctx = egui::Context::default();
    let main_host = TestHost::default();
    let main_row = egui::Id::unique("main_test_row");
    let mut t = 0.0;
    for _ in 0..200 {
        t += STEP;
        main_host.rects.borrow_mut().clear();
        let full = main_ctx.run_ui(input(t, Vec::new()), |ui| {
            let _ = ribbon_panel_modules(ui, main_row, three_modules(), &[], &main_host);
        });
        let _ = crate::layout_output(full);
    }
    let main_pods = last_frame_pod_rects(&main_ctx);
    assert_eq!(slide_pods.len(), main_pods.len());
    for (a, b) in slide_pods.iter().zip(&main_pods) {
        assert!((a.min - b.min).length() < 0.1, "{a:?} vs {b:?}");
        assert!((a.max - b.max).length() < 0.1, "{a:?} vs {b:?}");
    }
    let main_buttons: Vec<(&'static str, Pos2)> = main_host
        .rects
        .borrow()
        .iter()
        .map(|(k, r)| (*k, r.center()))
        .collect();
    assert_eq!(slide_buttons.len(), main_buttons.len());
    for (a, b) in slide_buttons.iter().zip(&main_buttons) {
        assert_eq!(a.0, b.0);
        assert!((a.1 - b.1).length() < 0.1, "{a:?} vs {b:?}");
    }
}

#[test]
fn narrow_row_compresses_inside_its_width_and_keeps_pod_order() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let rects = run.pod_rects();
    assert_eq!(rects.len(), 3);
    assert!(rects[0].left() < rects[1].left() && rects[1].left() < rects[2].left());
    let right = rects.last().expect("three pods").right();
    assert!(right + GAP <= 400.0, "row ends at {right}");
    assert!(rects[0].width() > 0.0, "the first pod is drawn");
}

#[test]
fn resting_on_a_compressed_pod_opens_it_and_crossing_fast_does_not() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let edit = centre_of(&run, 1);
    run.frame(three_pods(), vec![moved(edit)]);
    run.idle(0.3, three_pods);
    assert_eq!(run.frame(three_pods(), Vec::new()).open, Some("Edit"));

    let mut quick = Run::new(400.0);
    quick.idle(4.0, three_pods);
    let from = centre_of(&quick, 0);
    let to = centre_of(&quick, 2);
    let steps = 8;
    for k in 0..=steps {
        let f = k as f32 / steps as f32;
        let at = from + (to - from) * f;
        quick.frame(three_pods(), vec![moved(at)]);
    }
    let after = quick.frame(three_pods(), Vec::new());
    assert_eq!(after.open, None, "a fast cross does not open a pod");
}

#[test]
fn a_pod_swap_with_the_pointer_resting_opens_nothing_after_a_click() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let (_, at) = first_icon(&run);
    run.frame(three_pods(), vec![moved(at)]);
    run.frame(three_pods(), vec![press(at)]);
    run.frame(three_pods(), vec![release(at)]);
    run.morphs = &[("Edit2", "Edit")];
    let swapped = || {
        vec![
            pod("File", &["f1", "f2", "f3"]),
            pod("Edit2", &["e1", "e2", "e3"]),
            pod("View", &["v1", "v2"]),
        ]
    };
    for _ in 0..60 {
        let out = run.frame(swapped(), Vec::new());
        assert_eq!(out.open, None);
    }
}

#[test]
fn a_whole_control_always_shows_renders_once_a_frame_and_returns_its_actions() {
    let renders = Rc::new(Cell::new(0u32));
    let spot: Rc<Cell<Option<Rect>>> = Rc::new(Cell::new(None));
    let make = {
        let renders = renders.clone();
        let spot = spot.clone();
        move || {
            let renders = renders.clone();
            let spot = spot.clone();
            vec![
                pod("File", &["f1", "f2", "f3"]),
                SlidingPod {
                    label: "Preview",
                    items: vec![SlidingItem::Control {
                        width: 60.0,
                        render: Box::new(move |ui: &mut egui::Ui| {
                            renders.set(renders.get() + 1);
                            let (rect, response) =
                                ui.allocate_exact_size(egui::vec2(60.0, 40.0), Sense::click());
                            spot.set(Some(rect));
                            if response.clicked() {
                                vec!["preview"]
                            } else {
                                Vec::new()
                            }
                        }),
                    }],
                    keep: usize::MAX,
                    fill: 1,
                    whole: true,
                },
            ]
        }
    };
    let mut run = Run::new(200.0);
    run.idle(4.0, &make);
    renders.set(0);
    for _ in 0..5 {
        run.frame(make(), Vec::new());
    }
    assert_eq!(renders.get(), 5, "one render a frame");
    assert_eq!(run.pod_rects().len(), 2, "the whole pod shows");

    let at = spot.get().expect("the control drew").center();
    run.frame(make(), vec![moved(at)]);
    run.frame(make(), vec![press(at)]);
    let mut actions = run.frame(make(), vec![release(at)]).actions;
    actions.extend(run.frame(make(), Vec::new()).actions);
    assert_eq!(actions, vec!["preview"]);
}

#[test]
fn a_click_at_rest_runs_its_action_once_and_a_click_mid_slide_runs_nothing() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let (key, at) = first_icon(&run);
    run.frame(three_pods(), vec![moved(at)]);
    let mut actions = run.frame(three_pods(), vec![press(at)]).actions;
    actions.extend(run.frame(three_pods(), vec![release(at)]).actions);
    assert_eq!(actions, vec![key]);

    // Drop View: the row slides, so the next click lands mid-slide.
    let without_view = || {
        vec![
            pod("File", &["f1", "f2", "f3"]),
            pod("Edit", &["e1", "e2", "e3"]),
        ]
    };
    run.frame(without_view(), Vec::new());
    let mut moving = Vec::new();
    moving.extend(run.frame(without_view(), vec![press(at)]).actions);
    moving.extend(run.frame(without_view(), vec![release(at)]).actions);
    assert!(moving.is_empty(), "no action ran mid-slide: {moving:?}");
}

#[test]
fn an_arrow_click_holds_a_pod_open_while_quiet_and_escape_closes_it() {
    let mut run = Run::new(400.0);
    run.quiet = true;
    run.idle(4.0, three_pods);
    let rect = run.pod_rects()[1];
    let arrow = Pos2::new(rect.right() - 13.0, rect.center().y);
    run.frame(three_pods(), vec![moved(arrow)]);
    run.frame(three_pods(), vec![press(arrow)]);
    run.frame(three_pods(), vec![release(arrow)]);
    let away = Pos2::new(900.0, 300.0);
    run.frame(three_pods(), vec![moved(away)]);
    run.idle(1.0, three_pods);
    assert_eq!(run.frame(three_pods(), Vec::new()).open, Some("Edit"));
    assert_eq!(run.frame(three_pods(), vec![escape()]).open, None);
}

#[test]
fn the_flyout_cue_is_on_for_a_fly_out_button_at_rest_and_mid_slide() {
    let full = || {
        vec![
            pod_of("File", vec![with_flyout("f1"), button("f2")]),
            pod("Edit", &["e1", "e2"]),
            pod("View", &["v1", "v2"]),
        ]
    };
    let dropped = || {
        vec![
            pod_of("File", vec![with_flyout("f1"), button("f2")]),
            pod("Edit", &["e1", "e2"]),
        ]
    };
    let mut run = Run::new(400.0);
    run.idle(4.0, full);
    let mut frames = 0;
    for k in 0..40 {
        let pods = if k < 10 { full() } else { dropped() };
        run.frame(pods, Vec::new());
        let flags = run.host.flags.borrow().clone();
        for (key, flag) in flags {
            match key {
                "f1" => assert!(flag, "frame {k}: fly-out cue off"),
                "f2" | "e1" | "e2" => assert!(!flag, "frame {k}: plain {key} has a cue"),
                _ => {}
            }
        }
        frames += 1;
    }
    assert_eq!(frames, 40);
}

#[test]
fn a_press_begun_mid_slide_does_nothing_even_when_the_pods_settle_under_it() {
    let full = || {
        vec![
            pod_of("File", vec![with_flyout("f1"), button("f2")]),
            pod("Edit", &["e1", "e2"]),
            pod("View", &["v1", "v2"]),
        ]
    };
    let dropped = || {
        vec![
            pod_of("File", vec![with_flyout("f1"), button("f2")]),
            pod("Edit", &["e1", "e2"]),
        ]
    };
    let mut run = Run::new(400.0);
    run.idle(4.0, full);
    let at = icon_at(&run, "f1");
    run.frame(full(), vec![moved(at)]);
    run.frame(dropped(), Vec::new());
    assert!(pods_moving(&run), "the pods slide at the press");
    let mut actions = run.frame(dropped(), vec![press(at)]).actions;
    let mut settled = 0.0;
    for _ in 0..60 {
        let out = run.frame(dropped(), Vec::new());
        actions.extend(out.actions);
        if !pods_moving(&run) {
            settled += STEP;
        }
        let flyout_drawn = run.host.rects.borrow().iter().any(|(k, _)| *k == "other");
        assert!(
            !(flyout_drawn && settled > 0.35),
            "a fly-out after {settled} s"
        );
    }
    actions.extend(run.frame(dropped(), vec![release(at)]).actions);
    assert!(actions.is_empty(), "no action ran: {actions:?}");
}

#[test]
fn a_stale_press_of_a_hidden_button_does_not_freeze_the_ribbon() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let press_key = egui::Id::unique(("ribbon_flyout_button", "f1")).with("press_start");
    run.ctx.data_mut(|d| d.insert_temp(press_key, 0.0_f64));
    let edit = centre_of(&run, 1);
    run.frame(three_pods(), vec![moved(edit)]);
    run.idle(0.5, three_pods);
    assert_eq!(run.frame(three_pods(), Vec::new()).open, Some("Edit"));
}

#[test]
fn a_tap_on_a_pod_that_is_gone_next_frame_opens_nothing() {
    let mut run = Run::new(400.0);
    run.quiet = true;
    run.idle(4.0, three_pods);
    let rect = run.pod_rects()[1];
    let arrow = Pos2::new(rect.right() - 13.0, rect.center().y);
    run.frame(three_pods(), vec![moved(arrow)]);
    run.frame(three_pods(), vec![press(arrow)]);
    run.frame(three_pods(), vec![release(arrow)]);
    // Tail takes Edit's place at index 1, and the row still compresses.
    let without_edit = || {
        vec![
            pod("File", &["f1", "f2", "f3"]),
            pod("Tail", &["t1", "t2", "t3"]),
            pod("View", &["v1", "v2"]),
        ]
    };
    for _ in 0..5 {
        let out = run.frame(without_edit(), Vec::new());
        assert_eq!(out.open, None, "the tap landed on the wrong pod");
    }
}

#[test]
fn a_click_then_a_swap_to_new_pods_holds_until_the_pointer_moves() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let at = icon_at(&run, "e1");
    run.frame(three_pods(), vec![moved(at)]);
    run.frame(three_pods(), vec![press(at)]);
    let clicked = run.frame(three_pods(), vec![release(at)]).actions;
    assert_eq!(clicked, vec!["e1"]);
    let swapped = || {
        vec![
            pod("Ann", &["f1", "f2", "f3"]),
            pod("Ben", &["e1", "e2", "e3"]),
            pod("Cal", &["v1", "v2"]),
        ]
    };
    for _ in 0..60 {
        assert_eq!(
            run.frame(swapped(), Vec::new()).open,
            None,
            "a rest after a click"
        );
    }
    run.frame(swapped(), vec![moved(Pos2::new(at.x + 5.0, at.y))]);
    run.idle(0.5, swapped);
    assert_eq!(run.frame(swapped(), Vec::new()).open, Some("Ben"));
}

/// Whether the pod's name strip registered a widget in the last frame (a Tab stop).
fn strip_registered(run: &Run, label: &str) -> bool {
    run.ctx
        .read_response(run.row.with(("name", label)))
        .is_some()
}

#[test]
fn a_pod_that_hides_nothing_has_no_name_strip_stop() {
    let mut wide = Run::new(600.0);
    wide.idle(2.0, three_pods);
    for label in ["File", "Edit", "View"] {
        assert!(!strip_registered(&wide, label), "{label} has a Tab stop");
    }
    let buttons = wide.host.rects.borrow().len();
    assert_eq!(buttons, 8, "every button is drawn");

    let mut narrow = Run::new(400.0);
    narrow.idle(2.0, three_pods);
    let drawn: Vec<&'static str> = narrow.host.rects.borrow().iter().map(|(k, _)| *k).collect();
    let mut compressed = 0;
    for pod in three_pods() {
        let keys: Vec<&str> = pod
            .items
            .iter()
            .filter_map(|item| match item {
                SlidingItem::Button(b) => Some(b.key),
                SlidingItem::Control { .. } => None,
            })
            .collect();
        let whole = keys.iter().all(|k| drawn.contains(k));
        assert_eq!(
            strip_registered(&narrow, pod.label),
            !whole,
            "{}",
            pod.label
        );
        if !whole {
            compressed += 1;
        }
    }
    assert!(compressed > 0, "the narrow row compresses a pod");
}

/// One frame of the ribbon drawn beside a kit dropdown that is always drawn.
fn frame_beside_dropdown(
    run: &mut Run,
    pods: Vec<SlidingPod<'static, &'static str>>,
    events: Vec<Event>,
) -> SlidingRibbonOutput<&'static str> {
    run.t += STEP;
    run.host.rects.borrow_mut().clear();
    let mut out = None;
    let mut pods = Some(pods);
    let (width, t, row) = (run.width, run.t, run.row);
    let host = &run.host;
    let full = run.ctx.run_ui(input(t, events), |ui| {
        let _ = crate::dropdown::Dropdown::new("probe").show_items(
            ui,
            ["a", "b", "c"],
            |s: &&str| s.to_string(),
            |s: &&str| *s == "a",
        );
        let options = SlidingRibbonOptions {
            width,
            morphs: &[],
            pod_styles: &[],
            quiet: false,
            frozen: false,
            icon_mid: None,
        };
        let list = pods.take().unwrap_or_default();
        out = Some(ribbon_panel_sliding(ui, row, list, &options, host));
    });
    let _ = crate::layout_output(full);
    out.expect("the frame ran")
}

#[test]
fn an_open_kit_dropdown_freezes_the_pods() {
    let mut run = Run::new(400.0);
    for _ in 0..5 {
        frame_beside_dropdown(&mut run, three_pods(), Vec::new());
    }
    let control = Pos2::new(60.0, 15.0);
    frame_beside_dropdown(&mut run, three_pods(), vec![moved(control)]);
    frame_beside_dropdown(&mut run, three_pods(), vec![press(control)]);
    frame_beside_dropdown(&mut run, three_pods(), vec![release(control)]);
    for _ in 0..30 {
        frame_beside_dropdown(&mut run, three_pods(), Vec::new());
    }
    let edit = centre_of(&run, 1);
    frame_beside_dropdown(&mut run, three_pods(), vec![moved(edit)]);
    for _ in 0..30 {
        let out = frame_beside_dropdown(&mut run, three_pods(), Vec::new());
        assert_eq!(out.open, None, "an open dropdown let a pod open");
    }
}

/// One frame of three pods (or any pods) at `run`'s width, returning the shapes painted.
fn frame_shapes(
    run: &mut Run,
    pods: Vec<SlidingPod<'static, &'static str>>,
    events: Vec<Event>,
) -> Vec<egui::epaint::ClippedShape> {
    run.t += STEP;
    run.host.rects.borrow_mut().clear();
    let mut pods = Some(pods);
    let (width, t, row, styles) = (run.width, run.t, run.row, run.styles);
    let host = &run.host;
    let full = run.ctx.run_ui(input(t, events), |ui| {
        let options = SlidingRibbonOptions {
            width,
            morphs: &[],
            pod_styles: styles,
            quiet: false,
            frozen: false,
            icon_mid: None,
        };
        let list = pods.take().unwrap_or_default();
        let _ = ribbon_panel_sliding(ui, row, list, &options, host);
    });
    let shapes = full.shapes.clone();
    let _ = crate::layout_output(full);
    shapes
}

/// Every filled rect in `shapes` with its fill, in draw order (nested shape lists included).
fn filled_rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<(Rect, egui::Color32)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(Rect, egui::Color32)>) {
        match shape {
            egui::Shape::Rect(r) => out.push((r.rect, r.fill)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Translucent pod fill: a second paint over the pod shows as a darker patch,
/// and the words behind a see-through pull-down show through it.
const SEE_THROUGH: egui::Color32 = egui::Color32::from_rgba_premultiplied(30, 31, 36, 140);

#[test]
fn an_open_pulldown_paints_its_pod_once_and_solid() {
    let make = || {
        vec![
            pod_of("File", vec![with_flyout("fly"), button("g")]),
            pod("Edit", &["e1"]),
        ]
    };
    let mut run = Run::new(600.0);
    run.host.fill = Some(SEE_THROUGH);
    run.idle(4.0, make);
    let pod_rect = run.pod_rects()[0];
    let on_pod = |shapes: &[egui::epaint::ClippedShape]| -> Vec<egui::Color32> {
        filled_rects(shapes)
            .into_iter()
            .filter(|(r, _)| (r.min - pod_rect.min).length() < 0.5 && (r.max - pod_rect.max).length() < 0.5)
            .map(|(_, c)| c)
            // A clear fill paints nothing, so it does not count as a paint.
            .filter(|c| c.a() > 0)
            .collect()
    };

    // Closed: the pod is painted once, see-through.
    let closed = on_pod(&frame_shapes(&mut run, make(), Vec::new()));
    assert_eq!(closed, vec![SEE_THROUGH], "closed: one see-through pod paint");

    // Hold the pull-down open, then let go off its items: it latches.
    let c = icon_at(&run, "other");
    run.frame(make(), vec![moved(c), press(c)]);
    run.idle(0.5, make);
    run.frame(make(), vec![release(c)]);
    run.idle(1.0, make);
    assert!(crate::ribbon::flyout_latched(&run.ctx), "the pull-down is latched open");

    let open_shapes = frame_shapes(&mut run, make(), Vec::new());
    let open_fills = filled_rects(&open_shapes);
    // Every visible fill that touches the pod, the corner and neck patches included.
    let touching: Vec<_> = open_fills
        .iter()
        .filter(|(r, c)| c.a() > 0 && r.intersects(pod_rect))
        .collect();
    assert!(
        touching.iter().all(|(_, c)| c.a() == 255),
        "open: every fill over the pod is solid, so no patch darkens it: {touching:?}"
    );
    // The pod's own full-size fill is painted exactly once.
    let pod_paints = on_pod(&open_shapes);
    assert_eq!(pod_paints.len(), 1, "open: the pod is painted once: {pod_paints:?}");
    assert_eq!(pod_paints[0].a(), 255, "open: the pod fill is solid");

    // The other pod in the row keeps its see-through fill.
    let edit_rect = run.pod_rects()[1];
    let edit_fills: Vec<_> = filled_rects(&open_shapes)
        .into_iter()
        .filter(|(r, c)| c.a() > 0 && (r.min - edit_rect.min).length() < 0.5 && (r.max - edit_rect.max).length() < 0.5)
        .map(|(_, c)| c)
        .collect();
    assert_eq!(edit_fills, vec![SEE_THROUGH], "open: the other pod stays see-through");

    // The pull-down body sits under the pod: its fills are solid too.
    let below = pod_rect.center_bottom() + egui::vec2(0.0, 4.0);
    let column: Vec<_> = open_fills
        .iter()
        .filter(|(r, c)| c.a() > 0 && r.contains(below))
        .collect();
    assert!(!column.is_empty(), "the pull-down body is drawn: {open_fills:?}");
    assert!(
        column.iter().all(|(_, c)| c.a() == 255),
        "open: the pull-down body is solid: {column:?}"
    );
}

#[test]
fn a_leaving_pod_keeps_its_border_colour_while_it_shrinks() {
    let mut run = Run::new(400.0);
    run.styles = &[(
        "View",
        PodStyle {
            height: None,
            border: Some(egui::Color32::RED),
            label_background: None,
            label_foreground: None,
        },
    )];
    run.idle(2.0, three_pods);
    let dropped = || {
        vec![
            pod("File", &["f1", "f2", "f3"]),
            pod("Edit", &["e1", "e2", "e3"]),
        ]
    };
    let mut red_frames = 0;
    for _ in 0..8 {
        let shapes = frame_shapes(&mut run, dropped(), Vec::new());
        let red = shapes.iter().any(
            |c| matches!(&c.shape, egui::Shape::Rect(r) if r.stroke.color == egui::Color32::RED),
        );
        if red {
            red_frames += 1;
        }
    }
    assert!(red_frames > 0, "the leaving pod is not outlined in red");
}

#[test]
fn a_morphing_pod_starts_where_the_old_one_was_and_settles_in_place() {
    let mut run = Run::new(400.0);
    run.idle(2.0, three_pods);
    let before = run.pod_rects()[1];
    run.morphs = &[("Edit2", "Edit")];
    let swapped = || {
        vec![
            pod("File", &["f1", "f2", "f3"]),
            pod("Edit2", &["e1", "e2", "e3"]),
            pod("View", &["v1", "v2"]),
        ]
    };
    run.frame(swapped(), Vec::new());
    run.morphs = &[];
    let first = run.pod_rects()[1];
    assert!(
        (first.min - before.min).length() < 1.0,
        "{first:?} vs {before:?}"
    );
    run.idle(2.0, swapped);
    let settled = run.pod_rects()[1];
    assert!(
        (settled.min - before.min).length() < 1.0,
        "{settled:?} vs {before:?}"
    );
}

#[test]
fn a_held_fly_out_keeps_its_pod_and_a_release_over_an_item_runs_it() {
    let full = || {
        vec![
            pod_of("File", vec![with_flyout("f1"), button("f2")]),
            pod("Edit", &["e1", "e2"]),
            pod("View", &["v1", "v2"]),
        ]
    };
    let mut run = Run::new(400.0);
    run.idle(4.0, full);
    let rest = run.pod_rects();
    let at = icon_at(&run, "f1");
    run.frame(full(), vec![moved(at)]);
    run.frame(full(), vec![press(at)]);
    run.idle(0.4, full);
    assert_eq!(run.pod_rects(), rest, "the pods stay put while held");
    let item = icon_at(&run, "other");
    run.frame(full(), vec![moved(item)]);
    let actions = run.frame(full(), vec![release(item)]).actions;
    assert_eq!(actions, vec!["zz"]);
}

#[test]
fn a_press_and_release_mid_slide_runs_nothing_and_both_ends_were_moving() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let (_, at) = first_icon(&run);
    run.frame(three_pods(), vec![moved(at)]);
    let without_view = || {
        vec![
            pod("File", &["f1", "f2", "f3"]),
            pod("Edit", &["e1", "e2", "e3"]),
        ]
    };
    run.frame(without_view(), Vec::new());
    assert!(pods_moving(&run), "the pods slide before the press");
    let mut actions = run.frame(without_view(), vec![press(at)]).actions;
    assert!(pods_moving(&run), "the pods slide at the press");
    assert!(pods_moving(&run), "the pods still slide before the release");
    actions.extend(run.frame(without_view(), vec![release(at)]).actions);
    assert!(actions.is_empty(), "no action ran mid-slide: {actions:?}");
}

#[test]
fn fast_crossings_from_below_the_ribbon_open_no_pod() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let mut seed: u32 = 12345;
    let mut next = move || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        f32::from((seed >> 16) as u16 % 400)
    };
    let step_t = 0.008;
    let mut t = run.t;
    for _ in 0..20 {
        let x0 = next();
        let x1 = next();
        let mut y = 300.0_f32;
        while y > 5.0 {
            y = (y - 4.0).max(5.0);
            let x = x0 + (x1 - x0) * (300.0 - y) / 295.0;
            t += step_t;
            run.t = t - STEP;
            let out = run.frame(three_pods(), vec![moved(Pos2::new(x, y))]);
            assert_eq!(out.open, None, "a fast crossing opened a pod at ({x}, {y})");
        }
        for _ in 0..10 {
            t += step_t;
            run.t = t - STEP;
            run.frame(three_pods(), vec![moved(Pos2::new(x1, 300.0))]);
        }
    }
}

#[test]
fn every_width_from_660_to_1400_fits_and_each_opened_pod_fits() {
    let six = || {
        vec![
            pod("File", &["f1", "f2", "f3"]),
            pod("Edit", &["e1", "e2", "e3"]),
            pod("View", &["v1", "v2"]),
            pod("Tools", &["t1", "t2", "t3"]),
            pod("Insert", &["i1", "i2", "i3"]),
            pod("Help", &["h1", "h2"]),
        ]
    };
    let labels = ["File", "Edit", "View", "Tools", "Insert", "Help"];
    let mut width = 660.0_f32;
    while width <= 1400.0 {
        let mut run = Run::new(width);
        run.idle(2.0, six);
        let right = |r: &Run| r.pod_rects().last().map_or(0.0, |p| p.right());
        assert!(
            right(&run) + GAP <= width + 0.5,
            "rest {width}: {}",
            right(&run)
        );
        for label in labels {
            let rect = run.pod_rects()[labels.iter().position(|&l| l == label).unwrap_or(0)];
            let strip = Pos2::new(rect.left() + 8.0, rect.center().y);
            run.frame(six(), vec![moved(strip)]);
            run.frame(six(), vec![press(strip)]);
            run.frame(six(), vec![release(strip)]);
            run.idle(0.5, six);
            assert!(
                right(&run) + GAP <= width + 0.5,
                "{label} at {width}: {}",
                right(&run)
            );
            run.frame(six(), vec![escape()]);
            run.idle(0.5, six);
        }
        width += 20.0;
    }
}

/// The arrow of the second pod (Edit, compressed at 400), as the other tests aim at it.
fn edit_arrow(run: &Run) -> Pos2 {
    let rect = run.pod_rects()[1];
    Pos2::new(rect.right() - 13.0, rect.center().y)
}

#[test]
fn a_press_on_the_arrow_mid_slide_holds_the_pod_and_runs_nothing() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let arrow = edit_arrow(&run);
    run.frame(three_pods(), vec![moved(arrow)]);
    run.idle(0.2, three_pods);
    assert_eq!(run.frame(three_pods(), Vec::new()).open, Some("Edit"));
    assert!(pods_moving(&run), "the slide should still be on");
    let mut actions = run.frame(three_pods(), vec![press(arrow)]).actions;
    actions.extend(run.frame(three_pods(), vec![release(arrow)]).actions);
    run.frame(three_pods(), vec![moved(Pos2::new(900.0, 300.0))]);
    run.idle(1.0, three_pods);
    assert_eq!(run.frame(three_pods(), Vec::new()).open, Some("Edit"));
    assert!(actions.is_empty(), "ran {actions:?}");
}

#[test]
fn a_press_on_a_settled_pod_over_a_command_holds_it_and_runs_nothing() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let arrow = edit_arrow(&run);
    run.frame(three_pods(), vec![moved(arrow)]);
    let mut out = run.frame(three_pods(), Vec::new());
    let mut frames = 0;
    while out.open != Some("Edit") && frames < 50 {
        out = run.frame(three_pods(), Vec::new());
        frames += 1;
    }
    let opened = run.t;
    while run.t - opened < 0.5 {
        run.frame(three_pods(), Vec::new());
    }
    assert!(!pods_moving(&run), "the slide should settle within 0.5 s");
    let over_command = run
        .host
        .rects
        .borrow()
        .iter()
        .any(|(_, r)| r.contains(arrow));
    assert!(over_command, "a command should lie under the pointer");
    let mut actions = run.frame(three_pods(), vec![press(arrow)]).actions;
    actions.extend(run.frame(three_pods(), vec![release(arrow)]).actions);
    assert!(actions.is_empty(), "ran {actions:?}");
    run.frame(three_pods(), vec![moved(Pos2::new(900.0, 300.0))]);
    run.idle(1.0, three_pods);
    assert_eq!(run.frame(three_pods(), Vec::new()).open, Some("Edit"));
}

#[test]
fn a_click_on_the_name_of_the_held_pod_closes_it() {
    let mut run = Run::new(400.0);
    run.quiet = true;
    run.idle(4.0, three_pods);
    let arrow = edit_arrow(&run);
    run.frame(three_pods(), vec![moved(arrow)]);
    run.frame(three_pods(), vec![press(arrow)]);
    run.frame(three_pods(), vec![release(arrow)]);
    run.idle(0.5, three_pods);
    assert_eq!(run.frame(three_pods(), Vec::new()).open, Some("Edit"));
    let rect = run.pod_rects()[1];
    let name = Pos2::new(rect.left() + 8.0, rect.center().y);
    run.frame(three_pods(), vec![moved(name)]);
    run.frame(three_pods(), vec![press(name)]);
    run.frame(three_pods(), vec![release(name)]);
    run.idle(0.5, three_pods);
    assert_eq!(run.frame(three_pods(), Vec::new()).open, None);
}

#[test]
fn a_command_paused_on_then_clicked_still_runs() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let (key, at) = first_icon(&run);
    run.frame(three_pods(), vec![moved(at)]);
    run.idle(0.5, three_pods);
    let mut actions = run.frame(three_pods(), vec![press(at)]).actions;
    actions.extend(run.frame(three_pods(), vec![release(at)]).actions);
    assert_eq!(actions, vec![key]);
}

#[test]
fn a_click_on_the_name_of_a_pod_that_opened_by_itself_holds_it() {
    let mut run = Run::new(400.0);
    run.idle(4.0, three_pods);
    let arrow = edit_arrow(&run);
    run.frame(three_pods(), vec![moved(arrow)]);
    run.idle(0.5, three_pods);
    assert_eq!(run.frame(three_pods(), Vec::new()).open, Some("Edit"));
    let rect = run.pod_rects()[1];
    let name = Pos2::new(rect.left() + 8.0, rect.center().y);
    run.frame(three_pods(), vec![moved(name)]);
    run.frame(three_pods(), vec![press(name)]);
    run.frame(three_pods(), vec![release(name)]);
    run.frame(three_pods(), vec![moved(Pos2::new(900.0, 300.0))]);
    run.idle(1.0, three_pods);
    assert_eq!(
        run.frame(three_pods(), Vec::new()).open,
        Some("Edit"),
        "held"
    );
}

#[test]
fn a_late_press_holds_the_pod_and_never_reaches_a_control_under_the_pointer() {
    let clicks = Rc::new(Cell::new(0u32));
    let spot: Rc<Cell<Rect>> = Rc::new(Cell::new(Rect::NOTHING));
    let make = {
        let (clicks, spot) = (clicks.clone(), spot.clone());
        move || {
            let (clicks, spot) = (clicks.clone(), spot.clone());
            let mut edit = pod("Edit", &["e1", "e2"]);
            edit.keep = 1;
            edit.items.push(SlidingItem::Control {
                width: 130.0,
                render: Box::new(move |ui: &mut egui::Ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(130.0, 40.0), Sense::click());
                    spot.set(rect);
                    // As a dropdown does: it acts on the click itself and returns nothing.
                    if response.clicked() || response.is_pointer_button_down_on() {
                        clicks.set(clicks.get() + 1);
                    }
                    Vec::new()
                }),
            });
            vec![pod("File", &["f1", "f2", "f3"]), edit]
        }
    };
    for wait in [0.04, 0.5] {
        clicks.set(0);
        let mut run = Run::new(350.0);
        run.idle(4.0, &make);
        let arrow = edit_arrow(&run);
        run.frame(make(), vec![moved(arrow)]);
        let mut frames = 0;
        while run.frame(make(), Vec::new()).open != Some("Edit") && frames < 50 {
            frames += 1;
        }
        run.idle(wait, &make);
        if wait > 0.3 {
            assert!(!pods_moving(&run), "settled");
            assert!(
                spot.get().contains(arrow),
                "the control is under the pointer"
            );
        }
        run.frame(make(), vec![press(arrow)]);
        run.frame(make(), Vec::new());
        run.frame(make(), vec![release(arrow)]);
        run.frame(make(), vec![moved(Pos2::new(900.0, 300.0))]);
        run.idle(1.0, &make);
        assert_eq!(run.frame(make(), Vec::new()).open, Some("Edit"), "held");
        assert_eq!(
            clicks.get(),
            0,
            "the control never saw the press, after {wait} s"
        );
    }

    // Once the moment has passed, the control takes its clicks again.
    let mut run = Run::new(350.0);
    run.idle(4.0, &make);
    let arrow = edit_arrow(&run);
    run.frame(make(), vec![moved(arrow)]);
    run.idle(1.2, &make);
    run.frame(make(), vec![press(arrow)]);
    run.frame(make(), vec![release(arrow)]);
    assert!(clicks.get() > 0, "a later click reaches the control");
}

#[test]
fn sliding_row_measures_take_the_host_button_gap_inside_pods_only() {
    let plain = measures(8.0, None);
    assert_eq!(plain.button_gap, None);
    let tight = measures(8.0, Some(2.0));
    assert_eq!(tight.button_gap, Some(2.0));
    assert_eq!(tight.gaps, [8.0, 8.0, 8.0], "pod gaps stay at the item spacing");
}

#[test]
fn a_latched_pulldown_keeps_the_pods_where_they_are_after_the_pointer_leaves() {
    let make = || {
        vec![
            pod_of("File", vec![with_flyout("fly"), button("g")]),
            pod("Edit", &["e1"]),
        ]
    };
    let mut run = Run::new(600.0);
    run.idle(4.0, make);
    // A fly-out button is drawn as "other" (see `with_flyout`); it is the first.
    let c = icon_at(&run, "other");
    run.frame(make(), vec![moved(c), press(c)]);
    run.idle(0.5, make);
    run.frame(make(), vec![release(c)]);
    assert!(
        crate::ribbon::flyout_latched(&run.ctx),
        "released after a hold off an item: the pull-down latches"
    );
    let latched_rects = run.pod_rects();
    run.frame(make(), vec![moved(Pos2::new(900.0, 390.0))]);
    run.idle(1.0, make);
    assert!(crate::ribbon::flyout_latched(&run.ctx), "still latched");
    assert_eq!(
        run.pod_rects(),
        latched_rects,
        "the pods must not slide shut while a pull-down is latched"
    );
}