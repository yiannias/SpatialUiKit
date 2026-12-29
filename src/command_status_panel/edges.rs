//! The panel's edges as its resize handles (Chris, 2026-12-12, "no resize
//! glyph"): the right edge, the free top or bottom edge, and the corner where
//! they meet each drag to resize, `EDGE_DEPTH` deep, with the resize cursor.
//! Nothing is drawn.

use egui::{CursorIcon, Rect, Response, Sense, Ui, Vec2};

/// How deep an edge handle is, in points, measured inwards from the panel's
/// outer edge.
pub const EDGE_DEPTH: f32 = 6.0;

/// The corner handle's side. A little larger than the edges, because the
/// panel's rounded corner leaves little to aim at.
pub const EDGE_CORNER: f32 = 12.0;

/// The three handle rectangles of a panel whose outer rectangle is `outer`.
/// Only the right edge and the edge away from the anchor resize: the left
/// edge and the anchored edge stay where the user put the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeRects {
    /// The right edge, between the corner and the far end.
    pub right: Rect,
    /// The free edge: the top when the panel is anchored to the bottom, the
    /// bottom otherwise.
    pub free: Rect,
    /// Where the right and free edges meet.
    pub corner: Rect,
}

/// The handle rectangles for `outer`; `anchor_bottom` is the panel's anchor.
pub fn edge_rects(outer: Rect, anchor_bottom: bool) -> EdgeRects {
    let corner_side = EDGE_CORNER.min(outer.width()).min(outer.height());
    let (free, corner, right) = if anchor_bottom {
        let band = Rect::from_min_max(
            egui::pos2(outer.left(), outer.top()),
            egui::pos2(outer.right() - corner_side, outer.top() + EDGE_DEPTH),
        );
        let corner = Rect::from_min_size(
            egui::pos2(outer.right() - corner_side, outer.top()),
            Vec2::splat(corner_side),
        );
        let right = Rect::from_min_max(
            egui::pos2(outer.right() - EDGE_DEPTH, outer.top() + corner_side),
            outer.right_bottom(),
        );
        (band, corner, right)
    } else {
        let band = Rect::from_min_max(
            egui::pos2(outer.left(), outer.bottom() - EDGE_DEPTH),
            egui::pos2(outer.right() - corner_side, outer.bottom()),
        );
        let corner = Rect::from_min_size(
            egui::pos2(outer.right() - corner_side, outer.bottom() - corner_side),
            Vec2::splat(corner_side),
        );
        let right = Rect::from_min_max(
            egui::pos2(outer.right() - EDGE_DEPTH, outer.top()),
            egui::pos2(outer.right(), outer.bottom() - corner_side),
        );
        (band, corner, right)
    };
    EdgeRects {
        right,
        free,
        corner,
    }
}

/// What a drag began with: the size, and where the pointer was pressed.
#[derive(Clone, Copy)]
struct Grab {
    size: (f32, f32),
    origin: egui::Pos2,
}

/// Draws nothing and makes the panel's edges drag to resize, applying the
/// drag to `size` (floored at `min_outer`). Call it where
/// [`resize_grip`](super::resize_grip) was called, inside the panel window's
/// content. Returns the union of the three handles' responses: a host asks it
/// `dragged()` and `drag_stopped()` as it did the grip's.
///
/// The size is the size at the press plus how far the pointer has travelled
/// since, so dragging past the least size and back does not drift.
/// `anchor_bottom` is the panel's anchor: the free edge is the one away from it,
/// and the anchored edge stays put because the host re-derives the panel's
/// place from its margins.
pub fn resize_edges(
    ui: &mut Ui,
    size: &mut (f32, f32),
    min_outer: Vec2,
    anchor_bottom: bool,
) -> Response {
    let outer = ui
        .max_rect()
        .expand2(crate::command_status_panel::FRAME_PAD / 2.0);
    let rects = edge_rects(outer, anchor_bottom);
    let id = ui
        .scope_id()
        .with("spatial_ui_kit::command_status_panel::edges");
    let handles = [
        (
            rects.right,
            "right",
            true,
            false,
            CursorIcon::ResizeHorizontal,
        ),
        (rects.free, "free", false, true, CursorIcon::ResizeVertical),
        (
            rects.corner,
            "corner",
            true,
            true,
            if anchor_bottom {
                CursorIcon::ResizeNeSw
            } else {
                CursorIcon::ResizeNwSe
            },
        ),
    ];
    let grab_id = id.with("grab");
    let mut all: Option<Response> = None;
    for (rect, name, wide, tall, cursor) in handles {
        let response = ui.interact(rect, id.with(name), Sense::drag());
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(cursor);
        }
        if response.drag_started() {
            if let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
                ui.data_mut(|d| {
                    d.insert_temp(
                        grab_id,
                        Grab {
                            size: *size,
                            origin,
                        },
                    )
                });
            }
        }
        if response.dragged() {
            let grab = ui.data(|d| d.get_temp::<Grab>(grab_id));
            let now = ui.input(|i| i.pointer.latest_pos());
            if let (Some(grab), Some(now)) = (grab, now) {
                let d = now - grab.origin;
                if wide {
                    size.0 = (grab.size.0 + d.x).max(min_outer.x);
                }
                if tall {
                    let dy = if anchor_bottom { -d.y } else { d.y };
                    size.1 = (grab.size.1 + dy).max(min_outer.y);
                }
            }
        }
        all = Some(match all {
            Some(r) => r.union(response),
            None => response,
        });
    }
    all.expect("three handles")
}

#[derive(Clone, Copy)]
pub(super) struct FullGrab {
    pub(super) size: Vec2,
    pub(super) outer: Rect,
    origin: egui::Pos2,
}

// The signed direction both identifies the handle and converts pointer travel
// into a size delta. Corners are registered last for priority at shared edges.
pub(super) fn full_resize(
    ui: &mut Ui,
    outer: Rect,
    size: Vec2,
    folded: bool,
    mut drag: impl FnMut(FullGrab, Vec2, Vec2),
) -> Response {
    use CursorIcon::{ResizeHorizontal, ResizeNeSw, ResizeNwSe, ResizeVertical};
    let id = ui.scope_id().with("panel_full_edges");
    let depth = Vec2::splat(EDGE_DEPTH).min(outer.size() * 0.5);
    let corner = Vec2::splat(EDGE_CORNER).min(outer.size() * 0.5);
    let inset = if folded { Vec2::ZERO } else { corner };
    let handles = [
        (-1, 0, ResizeHorizontal),
        (1, 0, ResizeHorizontal),
        (0, -1, ResizeVertical),
        (0, 1, ResizeVertical),
        (-1, -1, ResizeNwSe),
        (1, -1, ResizeNeSw),
        (-1, 1, ResizeNeSw),
        (1, 1, ResizeNwSe),
    ];
    let count = if folded { 2 } else { handles.len() };
    let axis = |low: f32, high: f32, dir: i32, thickness: f32, trim: f32| match dir {
        -1 => (low, low + thickness),
        1 => (high - thickness, high),
        _ => (low + trim, high - trim),
    };
    handles[..count]
        .iter()
        .map(|&(x, y, cursor)| {
            let thickness = if x != 0 && y != 0 { corner } else { depth };
            let (left, right) = axis(outer.left(), outer.right(), x, thickness.x, inset.x);
            let (top, bottom) = axis(outer.top(), outer.bottom(), y, thickness.y, inset.y);
            let rect = Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom));
            let handle_id = id.with((x, y));
            let response = ui.interact(rect, handle_id, Sense::drag());
            if response.hovered() || response.dragged() {
                ui.ctx().set_cursor_icon(cursor);
            }
            if response.drag_started() {
                if let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
                    ui.data_mut(|d| {
                        d.insert_temp(
                            handle_id,
                            FullGrab {
                                size,
                                outer,
                                origin,
                            },
                        )
                    });
                }
            }
            if response.dragged() {
                let grab = ui.data(|d| d.get_temp::<FullGrab>(handle_id));
                let pointer = ui.input(|i| i.pointer.latest_pos());
                if let (Some(grab), Some(pointer)) = (grab, pointer) {
                    drag(grab, pointer - grab.origin, egui::vec2(x as f32, y as f32));
                }
            }
            if response.drag_stopped() {
                ui.data_mut(|d| d.remove::<FullGrab>(handle_id));
            }
            response
        })
        .reduce(|all, response| all.union(response))
        .expect("the panel always has side handles")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_status_panel::{panel_frame, panel_window, FRAME_PAD};
    use egui::{Event, PointerButton, Pos2};

    const MIN: Vec2 = egui::vec2(200.0, 60.0);
    /// Where the panel's top left (anchored to the top) or bottom left
    /// (anchored to the bottom) is held, as the host's margins hold it.
    const HOME: Pos2 = egui::pos2(100.0, 200.0);

    /// A panel window driven frame by frame with real pointer events.
    struct Rig {
        ctx: egui::Context,
        size: (f32, f32),
        anchor_bottom: bool,
        time: f64,
        outer: Rect,
        dragged: bool,
        stopped: bool,
        cursor: CursorIcon,
    }

    impl Rig {
        fn new(anchor_bottom: bool) -> Self {
            let mut rig = Self {
                ctx: egui::Context::default(),
                size: (400.0, 120.0),
                anchor_bottom,
                time: 0.0,
                outer: Rect::NOTHING,
                dragged: false,
                stopped: false,
                cursor: CursorIcon::Default,
            };
            for _ in 0..3 {
                rig.frame(Vec::new());
            }
            rig
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.016;
            let size = self.size;
            let anchor_bottom = self.anchor_bottom;
            let mut new_size = size;
            let mut dragged = false;
            let mut stopped = false;
            let mut outer = Rect::NOTHING;
            // The host re-derives the position from its margins every frame.
            let pos = if anchor_bottom {
                egui::pos2(HOME.x, HOME.y - size.1)
            } else {
                HOME
            };
            let out = self.ctx.run_ui(
                egui::RawInput {
                    time: Some(self.time),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let content = egui::vec2(size.0, size.1) - FRAME_PAD;
                    let shown = panel_window(content, panel_frame(1.0), Some((pos.x, pos.y))).show(
                        ui.ctx(),
                        |ui| {
                            ui.allocate_exact_size(content, Sense::hover());
                            resize_edges(ui, &mut new_size, MIN, anchor_bottom)
                        },
                    );
                    let shown = shown.expect("the window is open");
                    outer = shown.response.rect;
                    let r = shown.inner.expect("not collapsed");
                    dragged = r.dragged();
                    stopped = r.drag_stopped();
                },
            );
            self.cursor = out.platform_output.cursor_icon;
            out.drop_without_applying_deltas();
            self.size = new_size;
            self.outer = outer;
            self.dragged = dragged;
            self.stopped = stopped;
        }

        fn at(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![Event::PointerMoved(pos)]);
        }

        fn button(&mut self, pos: Pos2, pressed: bool) {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]);
        }

        /// A press at `from`, a move to `to` in steps, a release.
        fn drag(&mut self, from: Pos2, to: Pos2) {
            self.at(from);
            self.button(from, true);
            for i in 1..=4 {
                let p = from + (to - from) * (i as f32 / 4.0);
                self.frame(vec![Event::PointerMoved(p)]);
            }
            self.button(to, false);
            self.frame(Vec::new());
        }
    }

    fn mid_right(r: &Rig) -> Pos2 {
        egui::pos2(r.outer.right() - 3.0, r.outer.center().y)
    }

    #[test]
    fn the_right_edge_drags_the_width_and_nothing_else() {
        let mut rig = Rig::new(false);
        let from = mid_right(&rig);
        rig.drag(from, from + egui::vec2(40.0, 0.0));
        assert_eq!(rig.size, (440.0, 120.0));
    }

    #[test]
    fn the_bottom_edge_is_free_when_the_panel_hangs_from_the_top() {
        let mut rig = Rig::new(false);
        let from = egui::pos2(rig.outer.center().x, rig.outer.bottom() - 3.0);
        rig.drag(from, from + egui::vec2(0.0, 30.0));
        assert_eq!(rig.size, (400.0, 150.0));
    }

    #[test]
    fn the_top_edge_is_free_when_the_panel_stands_on_the_bottom() {
        let mut rig = Rig::new(true);
        let from = egui::pos2(rig.outer.center().x, rig.outer.top() + 3.0);
        rig.drag(from, from + egui::vec2(0.0, -30.0));
        assert_eq!(rig.size, (400.0, 150.0), "dragging the top up grows it");
        assert_eq!(rig.outer.bottom(), HOME.y, "the anchored edge stays put");
    }

    #[test]
    fn the_corner_drags_both() {
        let mut rig = Rig::new(false);
        let from = rig.outer.right_bottom() - egui::vec2(3.0, 3.0);
        rig.drag(from, from + egui::vec2(25.0, 35.0));
        assert_eq!(rig.size, (425.0, 155.0));
        let mut up = Rig::new(true);
        let from = egui::pos2(up.outer.right() - 3.0, up.outer.top() + 3.0);
        up.drag(from, from + egui::vec2(25.0, -35.0));
        assert_eq!(up.size, (425.0, 155.0));
    }

    #[test]
    fn the_left_edge_the_anchored_edge_and_the_middle_do_not_resize() {
        for anchor_bottom in [false, true] {
            let mut rig = Rig::new(anchor_bottom);
            let o = rig.outer;
            let anchored_y = if anchor_bottom {
                o.bottom() - 3.0
            } else {
                o.top() + 3.0
            };
            for from in [
                egui::pos2(o.left() + 3.0, o.center().y),
                egui::pos2(o.center().x, anchored_y),
                o.center(),
            ] {
                rig.drag(from, from + egui::vec2(30.0, 30.0));
                assert_eq!(rig.size, (400.0, 120.0), "{from:?}");
            }
        }
    }

    #[test]
    fn the_size_follows_the_pointer_and_stops_at_the_least() {
        let mut rig = Rig::new(false);
        let from = mid_right(&rig);
        rig.at(from);
        rig.button(from, true);
        // Far past the least width, then back to 30 short of where it began.
        rig.frame(vec![Event::PointerMoved(from + egui::vec2(-300.0, 0.0))]);
        assert_eq!(rig.size.0, MIN.x, "stops at the least");
        rig.frame(vec![Event::PointerMoved(from + egui::vec2(-30.0, 0.0))]);
        assert_eq!(rig.size.0, 370.0, "no drift from the overshoot");
        rig.button(from + egui::vec2(-30.0, 0.0), false);
    }

    #[test]
    fn the_handles_say_dragged_and_stopped_and_show_the_resize_cursors() {
        let mut rig = Rig::new(false);
        let from = mid_right(&rig);
        rig.at(from);
        assert_eq!(rig.cursor, CursorIcon::ResizeHorizontal);
        rig.button(from, true);
        rig.frame(vec![Event::PointerMoved(from + egui::vec2(10.0, 0.0))]);
        assert!(rig.dragged, "a resize drag reads as dragging");
        rig.button(from + egui::vec2(10.0, 0.0), false);
        assert!(rig.stopped);
        let bottom = egui::pos2(rig.outer.center().x, rig.outer.bottom() - 3.0);
        rig.at(bottom);
        assert_eq!(rig.cursor, CursorIcon::ResizeVertical);
        let corner = rig.outer.right_bottom() - egui::vec2(3.0, 3.0);
        rig.at(corner);
        assert_eq!(rig.cursor, CursorIcon::ResizeNwSe);
        let mut up = Rig::new(true);
        let corner = egui::pos2(up.outer.right() - 3.0, up.outer.top() + 3.0);
        up.at(corner);
        assert_eq!(up.cursor, CursorIcon::ResizeNeSw);
    }

    #[test]
    fn the_handles_are_six_deep_and_nothing_is_drawn() {
        let outer = Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(300.0, 100.0));
        let e = edge_rects(outer, false);
        assert_eq!(e.right.width(), EDGE_DEPTH);
        assert_eq!(e.right.right(), outer.right());
        assert_eq!(e.free.height(), EDGE_DEPTH);
        assert_eq!(e.free.bottom(), outer.bottom());
        assert!(
            !e.right.intersects(e.corner) || e.corner.contains_rect(e.right.intersect(e.corner))
        );
        let up = edge_rects(outer, true);
        assert_eq!(up.free.top(), outer.top());
        // Nothing painted: no shape is added by the handles.
        let ctx = egui::Context::default();
        let mut size = (300.0, 100.0);
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            resize_edges(ui, &mut size, MIN, false);
        });
        assert!(out.shapes.is_empty());
        out.drop_without_applying_deltas();
    }
}
