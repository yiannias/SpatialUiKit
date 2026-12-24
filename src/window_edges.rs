//! `window_edges`: the edges and corners that resize a window drawn without
//! the system frame (its own title bar, no OS borders).
//!
//! Two looks are built in. [`WindowEdgeStyle::default`] is SpatialDrawingBoard's:
//! 6 point edges, 6 point bottom corners, no top edge or top corners, and the
//! side edges start below a title bar. [`WindowEdgeStyle::sketch_pad`] is
//! SpatialSketchPad's: 5 point edges, 12 point corners, all four sides and all
//! four corners, no inset, and a resize that starts on press.
//!
//! Call [`resize_edges`] once per frame, inside the window's own UI pass. It
//! works for any viewport (a second window too), because it reads that
//! viewport's rectangle and sends its commands to that viewport.
//!
//! Hosts must not call this on macOS. macOS keeps its own window frame, and
//! these bands would sit on top of it.

use crate::layers::Layer;
use egui::{pos2, Area, CursorIcon, Rect, ResizeDirection, Sense, ViewportCommand};

/// When a resize begins.
///
/// [`EdgeStart::DragStart`] is SDB's code path: it reads `drag_started` on a
/// zone that senses only drags. egui reports that on the press itself for such
/// a zone (it waits for pointer travel only when the zone also senses clicks),
/// so today both variants begin on the press frame. Keep this in mind before
/// relying on the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeStart {
    /// On the press that lands on an edge (SpatialSketchPad's check).
    Press,
    /// Read from egui's `drag_started` (SDB's check). See the note above.
    DragStart,
}

/// Which edges and corners a window has, and how wide they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowEdgeStyle {
    /// Width of each side band, in points, measured inward from the window edge.
    pub edge_width: f32,
    /// Side of each corner square, in points, measured inward. A corner is
    /// never smaller than `edge_width`.
    pub corner_size: f32,
    /// Height of the strip at the top where the side edges do not reach, in
    /// points. Default: the kit's title bar height, so the title bar keeps its
    /// clicks.
    pub top_inset: f32,
    /// Whether the window has a top edge and top corners.
    pub north: bool,
    /// When a resize begins.
    pub start: EdgeStart,
}

impl Default for WindowEdgeStyle {
    /// SpatialDrawingBoard's look: 6 point edges and bottom corners, no top
    /// edge or top corners, sides below the title bar, and SDB's drag-start
    /// check.
    fn default() -> Self {
        Self {
            edge_width: 6.0,
            corner_size: 6.0,
            top_inset: crate::title_bar::TitleBarStyle::default().height,
            north: false,
            start: EdgeStart::DragStart,
        }
    }
}

impl WindowEdgeStyle {
    /// SpatialSketchPad's look: 5 point edges, 12 point corners, all four
    /// sides and corners, no inset, resize on press.
    pub fn sketch_pad() -> Self {
        Self {
            edge_width: 5.0,
            corner_size: 12.0,
            top_inset: 0.0,
            north: true,
            start: EdgeStart::Press,
        }
    }

    /// Sets the side band width in points.
    pub fn edge_width(mut self, points: f32) -> Self {
        self.edge_width = points;
        self
    }

    /// Sets the corner square side in points.
    pub fn corner_size(mut self, points: f32) -> Self {
        self.corner_size = points;
        self
    }

    /// Sets the top strip where the side edges do not reach, in points.
    pub fn top_inset(mut self, points: f32) -> Self {
        self.top_inset = points;
        self
    }

    /// Turns the top edge and top corners on or off.
    pub fn north(mut self, on: bool) -> Self {
        self.north = on;
        self
    }

    /// Sets when a resize begins.
    pub fn start(mut self, start: EdgeStart) -> Self {
        self.start = start;
        self
    }
}

/// Adds the resize edges and corners for the current viewport and sends a
/// resize command when the pointer starts one. Sets the matching resize
/// cursor while the pointer is over a zone.
///
/// Does nothing while the viewport is maximized or fullscreen, or when the
/// window is too small to hold its zones.
pub fn resize_edges(ctx: &egui::Context, style: &WindowEdgeStyle) {
    let whole = ctx.input(|i| {
        let viewport = i.viewport();
        viewport.maximized.unwrap_or(false) || viewport.fullscreen.unwrap_or(false)
    });
    if whole {
        return;
    }
    let screen = ctx.content_rect();
    let Some(zones) = zones(screen, style) else {
        return;
    };
    for (i, (rect, direction, cursor)) in zones.into_iter().enumerate() {
        let response = Area::new(egui::Id::NULL.with(("spatial_ui_kit.window_edges", i)))
            .order(Layer::Floating.order())
            .fixed_pos(rect.min)
            .constrain(false)
            .interactable(true)
            .show(ctx, |ui| ui.allocate_exact_size(rect.size(), Sense::drag()).1)
            .inner;
        if response.hovered() {
            ctx.set_cursor_icon(cursor);
        }
        let begin = match style.start {
            EdgeStart::DragStart => response.drag_started(),
            EdgeStart::Press => {
                response.is_pointer_button_down_on()
                    && ctx.input(|i| i.pointer.primary_pressed())
            }
        };
        if begin {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}

/// The zones for a window whose content rectangle is `screen`, as
/// rectangle, resize direction and cursor. The zones never overlap. `None`
/// when the window is too small to hold them.
pub(crate) fn zones(
    screen: Rect,
    style: &WindowEdgeStyle,
) -> Option<Vec<(Rect, ResizeDirection, CursorIcon)>> {
    let edge = style.edge_width;
    // A corner is never narrower than the edge beside it, so the zones
    // cannot overlap.
    let corner = style.corner_size.max(edge);
    // Where the side edges start: below the top inset, and below the top
    // corners when the window has them.
    let top_gap = if style.north {
        style.top_inset.max(corner)
    } else {
        style.top_inset
    };
    if screen.width() < 2.0 * corner || screen.height() < top_gap + corner {
        return None;
    }
    let (left, right) = (screen.left(), screen.right());
    let (top, bottom) = (screen.top(), screen.bottom());
    let rect = |x0: f32, x1: f32, y0: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));

    let mut zones = Vec::with_capacity(8);
    if style.north {
        zones.push((
            rect(left, left + corner, top, top + corner),
            ResizeDirection::NorthWest,
            CursorIcon::ResizeNorthWest,
        ));
        zones.push((
            rect(right - corner, right, top, top + corner),
            ResizeDirection::NorthEast,
            CursorIcon::ResizeNorthEast,
        ));
    }
    zones.push((
        rect(left, left + corner, bottom - corner, bottom),
        ResizeDirection::SouthWest,
        CursorIcon::ResizeSouthWest,
    ));
    zones.push((
        rect(right - corner, right, bottom - corner, bottom),
        ResizeDirection::SouthEast,
        CursorIcon::ResizeSouthEast,
    ));
    let (side_top, side_bottom) = (top + top_gap, bottom - corner);
    zones.push((
        rect(left, left + edge, side_top, side_bottom),
        ResizeDirection::West,
        CursorIcon::ResizeWest,
    ));
    zones.push((
        rect(right - edge, right, side_top, side_bottom),
        ResizeDirection::East,
        CursorIcon::ResizeEast,
    ));
    zones.push((
        rect(left + corner, right - corner, bottom - edge, bottom),
        ResizeDirection::South,
        CursorIcon::ResizeSouth,
    ));
    if style.north {
        zones.push((
            rect(left + corner, right - corner, top, top + edge),
            ResizeDirection::North,
            CursorIcon::ResizeNorth,
        ));
    }
    zones.retain(|(zone, ..)| zone.width() > 0.0 && zone.height() > 0.0);
    Some(zones)
}

#[cfg(test)]
mod tests;
