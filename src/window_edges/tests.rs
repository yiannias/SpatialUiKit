//! Headless tests for `window_edges`. Each probe drives a fresh egui context
//! with pointer events and reads the viewport commands and cursor back.

use super::*;
use egui::{pos2, vec2, Event, Modifiers, PointerButton, Pos2, RawInput, ViewportId, ViewportInfo};

/// The window's size in points. The root viewport is this big.
const WIDTH: f32 = 400.0;
const HEIGHT: f32 = 300.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Window {
    Normal,
    Maximized,
    Fullscreen,
}

struct Harness {
    ctx: egui::Context,
    time: f64,
    window: Window,
    /// The window's height in points; the width is always `WIDTH`.
    height: f32,
}

impl Harness {
    fn new(window: Window) -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        Self {
            ctx,
            time: 0.0,
            window,
            height: HEIGHT,
        }
    }

    /// One frame with `events`. Returns the root viewport's commands and the
    /// cursor the frame asked for.
    fn frame(
        &mut self,
        events: Vec<Event>,
        style: &WindowEdgeStyle,
    ) -> (Vec<ViewportCommand>, CursorIcon) {
        self.time += 0.016;
        let info = ViewportInfo {
            maximized: Some(self.window == Window::Maximized),
            fullscreen: Some(self.window == Window::Fullscreen),
            ..Default::default()
        };
        let mut viewports = egui::ViewportIdMap::default();
        viewports.insert(ViewportId::ROOT, info);
        let raw = RawInput {
            time: Some(self.time),
            events,
            viewports,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, self.height))),
            ..Default::default()
        };
        let out = crate::layout_output(self.ctx.run_ui(raw, |ui| resize_edges(ui.ctx(), style)));
        let commands = out
            .viewport_output
            .get(&ViewportId::ROOT)
            .map(|v| v.commands.clone())
            .unwrap_or_default();
        (commands, out.platform_output.cursor_icon)
    }
}

/// What a press and drag at one point did.
#[derive(Debug, Default, PartialEq)]
struct Probe {
    /// The resize commands sent on the press frame.
    on_press: Vec<ResizeDirection>,
    /// The resize commands sent on the frames of the drag after the press.
    on_drag: Vec<ResizeDirection>,
    /// The cursor the pointer hovering at `at` asked for.
    cursor: Option<CursorIcon>,
}

fn begins(commands: &[ViewportCommand]) -> Vec<ResizeDirection> {
    commands
        .iter()
        .filter_map(|c| match c {
            ViewportCommand::BeginResize(d) => Some(*d),
            _ => None,
        })
        .collect()
}

/// Hovers `at`, presses there, drags 12 points right, then releases.
fn probe(style: &WindowEdgeStyle, at: Pos2, window: Window) -> Probe {
    let mut h = Harness::new(window);
    h.frame(Vec::new(), style);
    h.frame(vec![Event::PointerMoved(at)], style);
    let (_, cursor) = h.frame(vec![Event::PointerMoved(at)], style);
    let press = Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    };
    let (press_commands, _) = h.frame(vec![press], style);
    let moved = at + vec2(12.0, 0.0);
    let (drag_commands, _) = h.frame(vec![Event::PointerMoved(moved)], style);
    h.frame(
        vec![Event::PointerButton {
            pos: moved,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        style,
    );
    Probe {
        on_press: begins(&press_commands),
        on_drag: begins(&drag_commands),
        cursor: (cursor != CursorIcon::Default).then_some(cursor),
    }
}

/// The resize the probe should show: one begin on the press frame, none while
/// the drag goes on, and the matching cursor. Both styles begin on the press
/// (see `EdgeStart::DragStart`).
fn expect(direction: ResizeDirection) -> Probe {
    Probe {
        on_press: vec![direction],
        on_drag: Vec::new(),
        cursor: Some(cursor_for(direction)),
    }
}

fn cursor_for(direction: ResizeDirection) -> CursorIcon {
    match direction {
        ResizeDirection::North => CursorIcon::ResizeNorth,
        ResizeDirection::South => CursorIcon::ResizeSouth,
        ResizeDirection::East => CursorIcon::ResizeEast,
        ResizeDirection::West => CursorIcon::ResizeWest,
        ResizeDirection::NorthEast => CursorIcon::ResizeNorthEast,
        ResizeDirection::NorthWest => CursorIcon::ResizeNorthWest,
        ResizeDirection::SouthEast => CursorIcon::ResizeSouthEast,
        ResizeDirection::SouthWest => CursorIcon::ResizeSouthWest,
    }
}

/// Asserts that `at` starts a resize in `direction` under `style`, and that
/// nothing else starts one.
fn assert_zone(style: &WindowEdgeStyle, at: Pos2, direction: ResizeDirection) {
    let got = probe(style, at, Window::Normal);
    assert_eq!(got, expect(direction), "pointer at {at:?}");
}

/// Asserts that `at` is not on any zone.
fn assert_no_zone(style: &WindowEdgeStyle, at: Pos2) {
    let got = probe(style, at, Window::Normal);
    assert_eq!(got, Probe::default(), "pointer at {at:?}");
}

#[test]
fn default_style_is_sdb_look() {
    let s = WindowEdgeStyle::default();
    assert_eq!(s.edge_width, 6.0);
    assert_eq!(s.corner_size, 6.0);
    assert_eq!(s.top_inset, crate::title_bar::TitleBarStyle::default().height);
    assert!(!s.north);
    assert_eq!(s.start, EdgeStart::DragStart);
}

#[test]
fn sketch_pad_preset_is_the_other_look() {
    let s = WindowEdgeStyle::sketch_pad();
    assert_eq!(s.edge_width, 5.0);
    assert_eq!(s.corner_size, 12.0);
    assert_eq!(s.top_inset, 0.0);
    assert!(s.north);
    assert_eq!(s.start, EdgeStart::Press);
}

#[test]
fn builder_methods_set_each_field() {
    let s = WindowEdgeStyle::default()
        .edge_width(4.0)
        .corner_size(9.0)
        .top_inset(0.0)
        .north(true)
        .start(EdgeStart::Press);
    assert_eq!(
        s,
        WindowEdgeStyle {
            edge_width: 4.0,
            corner_size: 9.0,
            top_inset: 0.0,
            north: true,
            start: EdgeStart::Press,
        }
    );
}

#[test]
fn sdb_style_resizes_from_each_side_and_bottom_corner() {
    let s = WindowEdgeStyle::default();
    assert_zone(&s, pos2(3.0, 150.0), ResizeDirection::West);
    assert_zone(&s, pos2(397.0, 150.0), ResizeDirection::East);
    assert_zone(&s, pos2(200.0, 297.0), ResizeDirection::South);
    assert_zone(&s, pos2(3.0, 297.0), ResizeDirection::SouthWest);
    assert_zone(&s, pos2(397.0, 297.0), ResizeDirection::SouthEast);
}

#[test]
fn sdb_style_has_no_top_edge_or_top_corners() {
    let s = WindowEdgeStyle::default();
    assert_no_zone(&s, pos2(200.0, 3.0));
    assert_no_zone(&s, pos2(3.0, 3.0));
    assert_no_zone(&s, pos2(397.0, 3.0));
}

#[test]
fn sdb_style_side_edges_start_below_the_top_inset() {
    let s = WindowEdgeStyle::default();
    assert_no_zone(&s, pos2(3.0, 20.0));
    assert_no_zone(&s, pos2(397.0, 20.0));
    assert_no_zone(&s, pos2(200.0, 31.0));
    assert_zone(&s, pos2(3.0, 33.0), ResizeDirection::West);
    assert_zone(&s, pos2(397.0, 33.0), ResizeDirection::East);
}

#[test]
fn sdb_style_does_not_resize_from_the_middle() {
    assert_no_zone(&WindowEdgeStyle::default(), pos2(200.0, 150.0));
}

#[test]
fn sdb_style_begins_once_on_the_press_and_the_drag_adds_nothing() {
    let got = probe(&WindowEdgeStyle::default(), pos2(3.0, 150.0), Window::Normal);
    assert_eq!(got.on_press, vec![ResizeDirection::West]);
    assert!(got.on_drag.is_empty(), "the drag began it again: {got:?}");
}

#[test]
fn sketch_pad_style_resizes_from_every_edge() {
    let s = WindowEdgeStyle::sketch_pad();
    assert_zone(&s, pos2(200.0, 2.0), ResizeDirection::North);
    assert_zone(&s, pos2(2.0, 150.0), ResizeDirection::West);
    assert_zone(&s, pos2(398.0, 150.0), ResizeDirection::East);
    assert_zone(&s, pos2(200.0, 298.0), ResizeDirection::South);
}

#[test]
fn sketch_pad_style_resizes_from_every_corner() {
    let s = WindowEdgeStyle::sketch_pad();
    assert_zone(&s, pos2(5.0, 5.0), ResizeDirection::NorthWest);
    assert_zone(&s, pos2(395.0, 5.0), ResizeDirection::NorthEast);
    assert_zone(&s, pos2(10.0, 290.0), ResizeDirection::SouthWest);
    assert_zone(&s, pos2(390.0, 290.0), ResizeDirection::SouthEast);
}

#[test]
fn sketch_pad_top_edge_stops_where_its_corner_starts() {
    let s = WindowEdgeStyle::sketch_pad();
    assert_zone(&s, pos2(15.0, 2.0), ResizeDirection::North);
    assert_zone(&s, pos2(385.0, 2.0), ResizeDirection::North);
}

#[test]
fn sketch_pad_style_has_no_inset_so_the_top_edge_starts_at_the_top() {
    assert_zone(
        &WindowEdgeStyle::sketch_pad(),
        pos2(200.0, 0.5),
        ResizeDirection::North,
    );
}

#[test]
fn sketch_pad_style_starts_on_press() {
    let got = probe(&WindowEdgeStyle::sketch_pad(), pos2(2.0, 150.0), Window::Normal);
    assert_eq!(got.on_press, vec![ResizeDirection::West]);
    assert!(got.on_drag.is_empty(), "the drag began it again: {got:?}");
}

#[test]
fn sketch_pad_style_does_not_resize_from_the_middle() {
    assert_no_zone(&WindowEdgeStyle::sketch_pad(), pos2(200.0, 150.0));
}

#[test]
fn maximized_window_has_no_zones_in_either_style() {
    for s in [WindowEdgeStyle::default(), WindowEdgeStyle::sketch_pad()] {
        for at in [pos2(3.0, 150.0), pos2(200.0, 297.0), pos2(397.0, 297.0), pos2(200.0, 2.0)] {
            let got = probe(&s, at, Window::Maximized);
            assert_eq!(got, Probe::default(), "maximized, pointer at {at:?}");
        }
    }
}

#[test]
fn fullscreen_window_has_no_zones_in_either_style() {
    for s in [WindowEdgeStyle::default(), WindowEdgeStyle::sketch_pad()] {
        for at in [pos2(3.0, 150.0), pos2(200.0, 297.0), pos2(2.0, 2.0)] {
            let got = probe(&s, at, Window::Fullscreen);
            assert_eq!(got, Probe::default(), "fullscreen, pointer at {at:?}");
        }
    }
}

#[test]
fn a_window_too_small_for_its_zones_has_none() {
    let s = WindowEdgeStyle::default();
    // Shorter than the title bar plus one edge: the guard returns before any zone.
    let mut h = Harness::new(Window::Normal);
    h.height = 20.0;
    let (commands, cursor) = h.frame(vec![Event::PointerMoved(pos2(3.0, 15.0))], &s);
    let (more, _) = h.frame(vec![Event::PointerMoved(pos2(3.0, 15.0))], &s);
    assert!(begins(&commands).is_empty() && begins(&more).is_empty());
    assert_eq!(cursor, CursorIcon::Default);
}
