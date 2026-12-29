use super::*;
use crate::command_status_panel::{panel_frame_bordered, FRAME_PAD};
use egui::{
    pos2, vec2, Color32, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Sense, Stroke,
};

const WORK: Rect = Rect::from_min_max(Pos2::ZERO, pos2(900.0, 650.0));
const FOLDED: Vec2 = vec2(220.0, 78.0);

fn layout(collapsed: bool) -> ShellLayout {
    ShellLayout {
        collapsed,
        folded_size: FOLDED,
        expanded_height: DEFAULT_SIZE.y,
        window_floor: MIN_SIZE,
        min_folded_card_width: 0.0,
        seek_free_span: false,
    }
}

#[test]
fn restores_valid_preferences_and_heals_invalid_values() {
    let mut state = PanelState::default();
    let saved = PanelSnapshot {
        margins: Some((18.0, 29.0, 30.0, 40.0)),
        anchor_bottom: false,
        size: vec2(490.0, 95.0),
        right_width: Some(170.0),
        show_history: true,
        collapsed: true,
        hold_right: Some(true),
        attached_card: Some(8),
        folded_width: Some(300.0),
        status_scale: 1.25,
        history: vec!["line".into(), "circle".into(), "line".into()],
    };
    state.restore(saved.clone());
    assert_eq!(state.snapshot(), saved);

    state.measured = Some(WORK);
    state.dragging = true;
    state.restore(PanelSnapshot {
        margins: Some((0.0, f32::NAN, 0.0, 0.0)),
        size: vec2(f32::INFINITY, -4.0),
        right_width: Some(10_001.0),
        folded_width: Some(f32::INFINITY),
        status_scale: f32::NAN,
        history: (0..110).map(|index| index.to_string()).collect(),
        ..saved
    });
    let healed = state.snapshot();
    assert_eq!(healed.margins, None);
    assert_eq!(healed.size, vec2(DEFAULT_SIZE.x, MIN_SIZE.y));
    assert_eq!((healed.right_width, healed.folded_width), (None, None));
    assert_eq!(healed.status_scale, 1.0);
    assert_eq!(healed.history.len(), 100);
    assert_eq!(healed.history.last().unwrap(), "99");
    assert!(state.measured_rect().is_none());
    assert!(!state.is_dragging());
}

#[test]
fn narrow_work_area_fits_and_tiny_work_area_keeps_a_finite_content_floor() {
    let mut state = PanelState::default();
    let cards = Cards::default();
    let narrow = Rect::from_min_size(pos2(200.0, 100.0), vec2(375.0, 140.0));
    let render = state.expanded_outer_size(narrow, MIN_SIZE);
    assert_eq!(render.x, placement::panel_inset(narrow).width());
    assert_eq!(state.size(), DEFAULT_SIZE);
    let placed = state
        .place_frame(narrow, cards, None, layout(false))
        .unwrap();
    assert!(placement::panel_inset(narrow).contains_rect(placed));
    let tiny = Rect::from_min_size(narrow.min, vec2(8.0, 9.0));
    let placed = state.place_frame(tiny, cards, None, layout(false)).unwrap();
    assert!(placed.is_finite());
    assert_eq!(placed.size(), MIN_SIZE);
    assert!(!placement::hangs_over(placed, tiny));
    assert!(state
        .place_frame(Rect::NOTHING, cards, None, layout(false))
        .is_none());
}

#[test]
fn reset_waits_for_work_area_and_keeps_fold_and_history_preferences() {
    let mut state = PanelState::default();
    state.restore(PanelSnapshot {
        size: vec2(650.0, 130.0),
        folded_width: Some(250.0),
        collapsed: true,
        history: vec!["line".into()],
        right_width: Some(220.0),
        ..PanelSnapshot::default()
    });
    state.request_placement(PanelPlace::Reset);
    assert!(state
        .prepare_placement(Rect::NOTHING, Cards::default(), true, FOLDED)
        .is_none());
    assert_eq!(state.size(), vec2(650.0, 130.0));
    assert!(state
        .prepare_placement(WORK, Cards::default(), true, FOLDED)
        .is_none());
    assert_eq!(state.size(), DEFAULT_SIZE);
    assert_eq!(state.right_width(), None);
    assert_eq!(state.folded_width(), None);
    assert!(state.is_collapsed());
    assert_eq!(state.snapshot().history, ["line"]);
}

struct Rig {
    ctx: Context,
    state: PanelState,
    cards: Vec<Rect>,
    zoom: f32,
    time: f64,
}

impl Rig {
    fn new() -> Self {
        let mut rig = Self {
            ctx: Context::default(),
            state: PanelState::default(),
            cards: Vec::new(),
            zoom: 1.0,
            time: 0.0,
        };
        rig.settle();
        rig
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.016;
        let state = &mut self.state;
        let cards = Cards {
            rects: &self.cards,
            ids: &[7],
        };
        let id = Id::unique("test-panel");
        let zoom = &mut self.zoom;
        self.ctx
            .run_ui(
                RawInput {
                    screen_rect: Some(WORK),
                    time: Some(self.time),
                    events,
                    ..Default::default()
                },
                |host| {
                    let collapsed = state.is_collapsed();
                    let attached = state.prepare_placement(WORK, cards, collapsed, FOLDED);
                    let mut layout = layout(collapsed);
                    layout.folded_size.x =
                        state.folded_outer_width(WORK, attached, FOLDED.x, FOLDED.x);
                    layout.expanded_height = state.expanded_outer_size(WORK, MIN_SIZE).y;
                    let target = state.place_frame(WORK, cards, attached, layout);
                    let size = if collapsed {
                        vec2(target.unwrap().width(), FOLDED.y)
                    } else {
                        state.expanded_outer_size(WORK, MIN_SIZE)
                    };
                    let content = size - FRAME_PAD;
                    let shown = state
                        .window(
                            id,
                            content,
                            panel_frame_bordered(
                                0.85,
                                Color32::GRAY,
                                4,
                                Stroke::new(1.0, Color32::WHITE),
                            ),
                        )
                        .show(host.ctx(), |ui| {
                            *zoom = state.zoom_input(ui, id, 1.0, false);
                            crate::window_zoom::apply(ui, *zoom);
                            ui.allocate_exact_size(content, Sense::hover());
                            state.resize_all_edges(ui, MIN_SIZE, collapsed, FOLDED.x)
                        })
                        .unwrap();
                    state.finish_frame(
                        WORK,
                        cards,
                        collapsed,
                        target,
                        &shown.response,
                        shown.inner.as_ref(),
                    );
                },
            )
            .drop_without_applying_deltas();
    }

    fn settle(&mut self) {
        for _ in 0..3 {
            self.frame(Vec::new());
        }
    }

    fn rect(&self) -> Rect {
        self.state.measured_rect().unwrap()
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }

    fn start(&mut self, from: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![Event::PointerMoved(from)]);
        self.button(from, true);
    }

    fn drag(&mut self, from: Pos2, delta: Vec2) {
        self.start(from);
        self.frame(vec![Event::PointerMoved(from + delta)]);
        assert!(self.state.is_dragging());
        self.frame(vec![Event::PointerMoved(from + delta)]);
        self.button(from + delta, false);
        self.settle();
        assert!(!self.state.is_dragging());
    }
}

#[test]
fn body_drag_updates_placement_but_click_travel_does_not() {
    let mut rig = Rig::new();
    let original = rig.rect();
    rig.start(original.center());
    let click = original.center() + vec2(2.0, -2.0);
    rig.frame(vec![Event::PointerMoved(click)]);
    rig.button(click, false);
    rig.settle();
    assert_eq!(rig.state.snapshot().margins, None);
    assert!(rig.rect().min.distance(original.min) <= 0.5);
    rig.drag(rig.rect().center(), vec2(58.0, -94.0));
    assert!(rig.state.snapshot().margins.is_some());
    assert!((rig.rect().min - original.min - vec2(58.0, -94.0)).length() <= 1.0);
}

#[test]
fn every_open_edge_and_corner_resizes_with_the_pointer() {
    for y in [-1.0, 0.0, 1.0] {
        for x in [-1.0, 0.0, 1.0] {
            if x == 0.0 && y == 0.0 {
                continue;
            }
            let mut rig = Rig::new();
            let rect = rig.rect();
            let from = rect.center() + vec2(x, y) * (rect.size() * 0.5 - Vec2::splat(3.0));
            let preferred = rig.state.size();
            rig.start(from);
            rig.frame(vec![Event::PointerMoved(from + vec2(x * 24.0, y * 27.0))]);
            assert_eq!(
                rig.state.size(),
                preferred + vec2(x.abs() * 24.0, y.abs() * 27.0),
                "{x}, {y}"
            );
            if x < 0.0 {
                assert!(
                    (rig.state.pending_pos.unwrap().0 - (rect.right() - rig.state.size().x)).abs()
                        <= 1.0
                );
            }
            if y < 0.0 {
                assert!(
                    (rig.state.pending_pos.unwrap().1 - (rect.bottom() - rig.state.size().y)).abs()
                        <= 1.0
                );
            }
        }
    }
}

#[test]
fn folded_panel_follows_card_and_side_resize_detaches_it() {
    let mut rig = Rig::new();
    let right = WORK.right() - placement::EDGE_MARGIN;
    rig.cards = vec![Rect::from_min_max(
        pos2(right - 275.0, 30.0),
        pos2(right, 450.0),
    )];
    rig.state.set_collapsed(true);
    rig.state.request_placement(PanelPlace::BottomRight);
    rig.settle();
    assert_eq!(rig.state.snapshot().attached_card, Some(7));
    assert!((rig.rect().width() - 275.0).abs() <= 1.0);

    rig.cards[0].min.x -= 35.0;
    rig.settle();
    assert!((rig.rect().width() - 310.0).abs() <= 1.0);
    let expanded = rig.state.size();
    let outer = rig.rect();
    let top = pos2(outer.center().x, outer.top() + 3.0);
    rig.start(top);
    rig.frame(vec![Event::PointerMoved(top - vec2(0.0, 2.0))]);
    rig.button(top - vec2(0.0, 2.0), false);
    assert_eq!(rig.state.folded_width(), None);

    let from = pos2(outer.left() + 3.0, outer.center().y);
    rig.start(from);
    let to = from - vec2(35.0, 0.0);
    rig.frame(vec![Event::PointerMoved(to)]);
    assert!(rig.state.is_dragging());
    assert_eq!(rig.state.snapshot().attached_card, None);
    assert!((rig.state.folded_width().unwrap() - 345.0).abs() <= 1.0);
    assert_eq!(rig.state.size(), expanded);
    rig.frame(vec![Event::PointerMoved(to)]);
    rig.button(to, false);
    rig.settle();
    assert_eq!(rig.state.snapshot().attached_card, None);
    assert!((rig.rect().width() - 345.0).abs() <= 1.0);
    assert!((rig.rect().right() - outer.right()).abs() <= 1.0);
}

#[test]
fn zoom_gestures_hit_the_frame_outside_the_content() {
    let mut rig = Rig::new();
    let rect = rig.rect();
    rig.frame(vec![
        Event::PointerMoved(pos2(rect.left() - 3.0, rect.center().y)),
        Event::Zoom(1.1),
    ]);
    assert_eq!(rig.zoom, 1.0);
    rig.frame(vec![
        Event::PointerMoved(pos2(rect.left() + 3.0, rect.center().y)),
        Event::Zoom(1.1),
    ]);
    assert!((rig.zoom - 1.1).abs() < 0.001);
    assert!(crate::window_zoom::claimed(&rig.ctx));

    rig.frame(vec![Event::Zoom(0.8)]);
    assert_eq!(rig.zoom, 1.0);
    rig.frame(vec![
        Event::Zoom(1.2),
        Event::Key {
            key: egui::Key::Plus,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        },
    ]);
    assert!((rig.zoom - 1.1).abs() < 0.001);
}

#[test]
fn a_resize_floors_the_size_and_can_back_out_of_the_overshoot() {
    let mut rig = Rig::new();
    let rect = rig.rect();
    let from = pos2(rect.right() - 3.0, rect.center().y);
    let width = rig.state.size().x;
    rig.start(from);
    rig.frame(vec![Event::PointerMoved(from - vec2(290.0, 0.0))]);
    assert_eq!(rig.state.size().x, MIN_SIZE.x);
    rig.frame(vec![Event::PointerMoved(from - vec2(30.0, 0.0))]);
    assert_eq!(rig.state.size().x, width - 30.0);
    rig.button(from - vec2(30.0, 0.0), false);
    rig.settle();
    assert!((rig.rect().width() - (width - 30.0)).abs() <= 1.0);
}

#[test]
fn a_folded_resize_keeps_the_open_width() {
    let mut rig = Rig::new();
    rig.state.set_collapsed(true);
    rig.settle();
    let expanded = rig.state.size();
    let rect = rig.rect();
    rig.drag(pos2(rect.right() - 3.0, rect.center().y), vec2(100.0, 0.0));
    let folded = rig.rect();
    assert!((folded.width() - (rect.width() + 100.0)).abs() <= 1.0);
    assert!((folded.left() - rect.left()).abs() <= 1.0);
    rig.state.set_collapsed(false);
    rig.settle();
    assert_eq!(rig.state.size(), expanded);
    assert!((rig.rect().width() - expanded.x).abs() <= 1.0);
}
