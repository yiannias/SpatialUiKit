//! The one spacing value and the one edge-snapping mechanism for a window's
//! floating surfaces: dock cards, and any other panel that snaps to the
//! window gap and to its neighbours (ported from SDB's `sdb_ui::surface_snap`).
//!
//! Callers ask [`snap_rect`] where a dragged rectangle lands and
//! [`paint_snap_guides`] what to show while it is dragged.
//!
//! # The gap
//!
//! [`SURFACE_GAP`] and the one-pixel [`SURFACE_RIM`] layout allowance keep
//! floating surfaces at their established positions. Themes may omit the dark
//! outer rim, but the allowance remains so surfaces do not move and the
//! distance between their light outlines stays fixed. Layout code uses these
//! values; nothing else may spell a gap of its own.

use egui::{pos2, vec2, Color32, Pos2, Rect, Stroke};

/// The visible gap between two floating surfaces, and between a surface and
/// the window edge, measured outer line to outer line. The token lives in
/// the kit's theme so the ribbon reads the same value.
pub use crate::theme::SURFACE_GAP;
/// One-pixel outer-edge spacing allowance retained for stable placement,
/// whether or not the active theme paints a rim.
pub use crate::theme::SURFACE_RIM;
/// Rectangle-to-rectangle distance that leaves [`SURFACE_GAP`] visible
/// between two surfaces: the gap plus both rims.
pub const BETWEEN_SURFACES: f32 = SURFACE_GAP + 2.0 * SURFACE_RIM;
/// Rectangle-to-window-edge distance that leaves [`SURFACE_GAP`] visible:
/// the gap plus one rim.
pub const WINDOW_INSET: f32 = SURFACE_GAP + SURFACE_RIM;
/// How close a dragged edge must come to another surface's edge to catch it.
pub const SNAP_PX: f32 = 14.0;

/// Which horizontal edge a dragged rectangle caught. Indices are into the
/// `others` slice passed to [`snap_rect`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XSnap {
    WindowLeft,
    WindowRight,
    /// One gap to the right of `others[i]`.
    RightOf(usize),
    /// One gap to the left of `others[i]`.
    LeftOf(usize),
    /// Left edges in line with `others[i]`.
    AlignLeft(usize),
    /// Right edges in line with `others[i]`.
    AlignRight(usize),
}

/// Which vertical edge a dragged rectangle caught.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YSnap {
    WindowTop,
    WindowBottom,
    /// One gap below `others[i]`.
    Below(usize),
    /// One gap above `others[i]`.
    Above(usize),
    AlignTop(usize),
    AlignBottom(usize),
}

/// How one kind of surface snaps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapRules {
    /// Reach of the window-gap magnet. Within it the window gap wins over any
    /// surface edge on the same axis.
    pub window_magnet: f32,
    /// Refuse a landing that overlaps another surface (cards). A surface that
    /// may overlap (a status panel, say) sets this to `false`.
    pub reject_overlap: bool,
}

/// Where a dragged rectangle lands, and what it caught on each axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeSnap {
    pub rect: Rect,
    pub x: Option<XSnap>,
    pub y: Option<YSnap>,
}

/// `rect` moved (never resized) to lie inside `free` as far as it fits.
pub fn clamp_into(rect: Rect, free: Rect) -> Rect {
    let size = vec2(
        rect.width().min(free.width()).max(0.0),
        rect.height().min(free.height()).max(0.0),
    );
    // `.max` keeps the bounds ordered when a minimized window leaves `free`
    // inverted; `f32::clamp` panics otherwise.
    let x = rect
        .left()
        .clamp(free.left(), (free.right() - size.x).max(free.left()));
    let y = rect
        .top()
        .clamp(free.top(), (free.bottom() - size.y).max(free.top()));
    Rect::from_min_size(pos2(x, y), size)
}

/// Snap a dragged rectangle to the window gap and to the edges of `others`.
///
/// `free` is the window area already inset by [`WINDOW_INSET`], so landing on
/// its edge *is* the window gap. Candidates per axis: the window gap (within
/// `rules.window_magnet`, and then it beats every surface edge on that axis),
/// and for each other surface within [`SNAP_PX`]: one gap beside it on either
/// side, and both edges in line with it. The nearest pair wins; with
/// `reject_overlap`, a pair landing on another surface is skipped, and a drop
/// left over a surface moves to the nearest exact slot beside one.
pub fn snap_rect(dragged: Rect, others: &[Rect], free: Rect, rules: SnapRules) -> EdgeSnap {
    let clamped = clamp_into(dragged, free);
    let size = clamped.size();
    // (coordinate, snap, priority): 2 = window magnet, 1 = surface edge,
    // 0 = where it was dropped.
    let mut xs = vec![(clamped.left(), None::<XSnap>, 0_u8)];
    let mut ys = vec![(clamped.top(), None::<YSnap>, 0_u8)];
    if (clamped.left() - free.left()).abs() <= rules.window_magnet {
        xs.push((free.left(), Some(XSnap::WindowLeft), 2));
    }
    if (free.right() - clamped.right()).abs() <= rules.window_magnet {
        xs.push((free.right() - size.x, Some(XSnap::WindowRight), 2));
    }
    if (clamped.top() - free.top()).abs() <= rules.window_magnet {
        ys.push((free.top(), Some(YSnap::WindowTop), 2));
    }
    if (free.bottom() - clamped.bottom()).abs() <= rules.window_magnet {
        ys.push((free.bottom() - size.y, Some(YSnap::WindowBottom), 2));
    }
    for (i, r) in others.iter().enumerate() {
        for (x, s) in [
            (r.right() + BETWEEN_SURFACES, XSnap::RightOf(i)),
            (r.left() - BETWEEN_SURFACES - size.x, XSnap::LeftOf(i)),
            (r.left(), XSnap::AlignLeft(i)),
            (r.right() - size.x, XSnap::AlignRight(i)),
        ] {
            if (x - clamped.left()).abs() <= SNAP_PX {
                xs.push((x, Some(s), 1));
            }
        }
        for (y, s) in [
            (r.bottom() + BETWEEN_SURFACES, YSnap::Below(i)),
            (r.top() - BETWEEN_SURFACES - size.y, YSnap::Above(i)),
            (r.top(), YSnap::AlignTop(i)),
            (r.bottom() - size.y, YSnap::AlignBottom(i)),
        ] {
            if (y - clamped.top()).abs() <= SNAP_PX {
                ys.push((y, Some(s), 1));
            }
        }
    }
    // The window gap wins when both are near. Keep the dropped coordinate
    // only as a collision fallback.
    if xs.iter().any(|c| c.2 == 2) {
        xs.retain(|c| c.2 != 1);
    }
    if ys.iter().any(|c| c.2 == 2) {
        ys.retain(|c| c.2 != 1);
    }
    let mut best: Option<(f32, EdgeSnap)> = None;
    for &(x, xsnap, px) in &xs {
        for &(y, ysnap, py) in &ys {
            let rect = Rect::from_min_size(pos2(x, y), size);
            if rect.left() < free.left() - 0.01
                || rect.right() > free.right() + 0.01
                || rect.top() < free.top() - 0.01
                || rect.bottom() > free.bottom() + 0.01
            {
                continue;
            }
            if rules.reject_overlap && others.iter().any(|o| rect.intersects(*o)) {
                continue;
            }
            let distance = (x - clamped.left()).powi(2) + (y - clamped.top()).powi(2);
            let score = distance - f32::from(px + py) * 1_000_000_000.0;
            if best.is_none_or(|b| score < b.0) {
                best = Some((
                    score,
                    EdgeSnap {
                        rect,
                        x: xsnap,
                        y: ysnap,
                    },
                ));
            }
        }
    }
    if let Some((_, snap)) = best {
        return snap;
    }
    // Still over another surface and no nearby pair clears it: the nearest
    // exact slot beside one. A genuinely full region may still overlap.
    let nearest = others
        .iter()
        .enumerate()
        .flat_map(|(i, r)| {
            [
                (
                    Rect::from_min_size(
                        pos2(r.left() - BETWEEN_SURFACES - size.x, clamped.top()),
                        size,
                    ),
                    Some(XSnap::LeftOf(i)),
                    None,
                ),
                (
                    Rect::from_min_size(pos2(r.right() + BETWEEN_SURFACES, clamped.top()), size),
                    Some(XSnap::RightOf(i)),
                    None,
                ),
                (
                    Rect::from_min_size(
                        pos2(clamped.left(), r.top() - BETWEEN_SURFACES - size.y),
                        size,
                    ),
                    None,
                    Some(YSnap::Above(i)),
                ),
                (
                    Rect::from_min_size(pos2(clamped.left(), r.bottom() + BETWEEN_SURFACES), size),
                    None,
                    Some(YSnap::Below(i)),
                ),
            ]
        })
        .filter(|(r, _, _)| free.contains_rect(*r) && others.iter().all(|o| !r.intersects(*o)))
        .min_by(|a, b| {
            let d =
                |r: &Rect| (r.left() - clamped.left()).powi(2) + (r.top() - clamped.top()).powi(2);
            d(&a.0).total_cmp(&d(&b.0))
        });
    match nearest {
        Some((rect, x, y)) => EdgeSnap { rect, x, y },
        None => EdgeSnap {
            rect: clamped,
            x: None,
            y: None,
        },
    }
}

/// One dashed guide drawn while a surface is dragged: the edge it has caught,
/// and a short caption saying what it caught.
#[derive(Clone, Debug, PartialEq)]
pub struct SnapGuide {
    pub from: Pos2,
    pub to: Pos2,
    pub caption: &'static str,
}

/// How far a guide runs past the two rectangles it relates.
const GUIDE_OVERRUN: f32 = 12.0;

/// The guides for a snap result: one per caught edge.
pub fn snap_guides(snap: &EdgeSnap, others: &[Rect], free: Rect) -> Vec<SnapGuide> {
    let r = snap.rect;
    let mut out = Vec::new();
    let vertical = |x: f32, a: Rect, b: Rect, caption| SnapGuide {
        from: pos2(x, a.top().min(b.top()) - GUIDE_OVERRUN),
        to: pos2(x, a.bottom().max(b.bottom()) + GUIDE_OVERRUN),
        caption,
    };
    let horizontal = |y: f32, a: Rect, b: Rect, caption| SnapGuide {
        from: pos2(a.left().min(b.left()) - GUIDE_OVERRUN, y),
        to: pos2(a.right().max(b.right()) + GUIDE_OVERRUN, y),
        caption,
    };
    if let Some(x) = snap.x {
        out.push(match x {
            XSnap::WindowLeft => vertical(free.left(), r, r, "Window gap"),
            XSnap::WindowRight => vertical(free.right(), r, r, "Window gap"),
            XSnap::RightOf(i) => vertical(r.left(), r, others[i], "Gap"),
            XSnap::LeftOf(i) => vertical(r.right(), r, others[i], "Gap"),
            XSnap::AlignLeft(i) => vertical(r.left(), r, others[i], "Left edges"),
            XSnap::AlignRight(i) => vertical(r.right(), r, others[i], "Right edges"),
        });
    }
    if let Some(y) = snap.y {
        out.push(match y {
            YSnap::WindowTop => horizontal(free.top(), r, r, "Window gap"),
            YSnap::WindowBottom => horizontal(free.bottom(), r, r, "Window gap"),
            YSnap::Below(i) => horizontal(r.top(), r, others[i], "Gap below"),
            YSnap::Above(i) => horizontal(r.bottom(), r, others[i], "Gap above"),
            YSnap::AlignTop(i) => horizontal(r.top(), r, others[i], "Top edges"),
            YSnap::AlignBottom(i) => horizontal(r.bottom(), r, others[i], "Bottom edges"),
        });
    }
    out
}

/// Paints `guides` above the floating surfaces, in the drag-feedback layer:
/// a dashed line in `accent` and a small captioned plate at its far end.
/// The caller passes the accent color (its highlight) so the kit reads no
/// app setting.
pub fn paint_snap_guides(ctx: &egui::Context, guides: &[SnapGuide], accent: Color32) {
    if guides.is_empty() {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        crate::layers::Layer::DragFeedback.order(),
        egui::Id::unique("spatial_ui_kit_surface_snap_guides"),
    ));
    let colors = crate::interface_tokens::interface_colors(ctx);
    let font = egui::FontId::proportional(11.0);
    for guide in guides {
        painter.extend(crate::outline::dashed_polyline(
            &[guide.from, guide.to],
            Stroke::new(1.0, accent),
            5.0,
            4.0,
        ));
        let galley =
            painter.layout_no_wrap(guide.caption.to_owned(), font.clone(), colors.text_strong);
        let horizontal = (guide.to.y - guide.from.y).abs() < 0.5;
        // At the far end, just past the line, so the caption never covers
        // the edge it names.
        let anchor = if horizontal {
            guide.to + vec2(4.0, -galley.size().y * 0.5 - 3.0)
        } else {
            guide.to + vec2(-galley.size().x * 0.5 - 4.0, 4.0)
        };
        let plate = Rect::from_min_size(anchor, galley.size() + vec2(8.0, 4.0));
        painter.rect_filled(plate, 3.0, colors.popup_background);
        painter.rect_stroke(
            plate,
            3.0,
            Stroke::new(1.0, accent),
            egui::StrokeKind::Inside,
        );
        painter.galley(plate.min + vec2(4.0, 2.0), galley, Color32::PLACEHOLDER);
    }
}

#[cfg(test)]
mod tests;
