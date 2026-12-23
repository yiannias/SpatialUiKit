//! Pure point-space layout and snapping for dock cards.

use super::{CardAnchor, CardId, HAnchor, VAnchor};
use crate::surface_snap::{self, EdgeSnap, SnapGuide, SnapRules, XSnap, YSnap};
use egui::{pos2, vec2, Rect, Vec2};
use std::collections::{HashMap, HashSet};

/// Rectangle-to-rectangle distance between cards: the shared visible gap plus
/// both rims. The one value lives in [`crate::surface_snap`].
pub use crate::surface_snap::BETWEEN_SURFACES as CARD_GAP;
/// The window-gap magnet for a dragged card.
pub const MAGNET_PX: f32 = 48.0;
/// The narrowest a card may be.
pub const MIN_WIDTH: f32 = 200.0;

/// Card bounds inset from the client window by the same shared distance used
/// by the other floating surfaces.
pub fn window_free_rect(window: Rect, top: f32) -> Rect {
    let inset = surface_snap::WINDOW_INSET;
    Rect::from_min_max(
        pos2(window.left() + inset, top),
        pos2(window.right() - inset, window.bottom() - inset),
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardBox {
    pub id: CardId,
    pub anchor: CardAnchor,
    pub size: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedCard {
    pub id: CardId,
    pub rect: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapResult {
    pub rect: Rect,
    pub anchor: CardAnchor,
    /// What the shared snap caught, for the drag guides.
    pub edge: EdgeSnap,
}

/// Resolve anchors in dependency order. A missing or cyclic dependency falls
/// back on the free region's right or top corner for that axis. Display
/// clamping never rewrites the saved anchor, so a larger window restores the
/// placement.
pub fn resolve(cards: &[CardBox], free: Rect) -> Vec<ResolvedCard> {
    let by_id: HashMap<_, _> = cards.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
    let mut xs = vec![None; cards.len()];
    let mut ys = vec![None; cards.len()];
    let mut visiting_x = HashSet::new();
    let mut visiting_y = HashSet::new();
    for i in 0..cards.len() {
        resolve_x(i, cards, free, &by_id, &mut xs, &mut visiting_x);
        resolve_y(i, cards, free, &by_id, &mut ys, &mut visiting_y);
    }
    cards
        .iter()
        .enumerate()
        .map(|(i, card)| {
            let x = xs[i].unwrap_or(free.right() - card.size.x);
            let y = ys[i].unwrap_or(free.top());
            // A `Below` anchor's resolved y already sits one gap under its
            // parent. If the card is too tall for the space left in the free
            // region, shorten it here: the generic clamp moves the whole
            // rectangle instead, which would slide it up over its parent and
            // destroy the gap.
            let mut size = card.size;
            if matches!(card.anchor.v, VAnchor::Below(_)) {
                size.y = size.y.min((free.bottom() - y).max(0.0));
            }
            let raw = Rect::from_min_size(pos2(x, y), size);
            ResolvedCard {
                id: card.id,
                rect: clamp_rect(raw, free),
            }
        })
        .collect()
}

fn resolve_x(
    i: usize,
    cards: &[CardBox],
    free: Rect,
    by_id: &HashMap<CardId, usize>,
    out: &mut [Option<f32>],
    visiting: &mut HashSet<CardId>,
) -> f32 {
    if let Some(x) = out[i] {
        return x;
    }
    let card = cards[i];
    if !visiting.insert(card.id) {
        return free.right() - card.size.x;
    }
    let x = match card.anchor.h {
        HAnchor::Left(d) => free.left() + d,
        HAnchor::Right(d) => free.right() - card.size.x - d,
        HAnchor::Fraction(f) => {
            free.left() + (free.width() - card.size.x).max(0.0) * f.clamp(0.0, 1.0)
        }
        HAnchor::RightOf(id) => parent_x(id, i, cards, free, by_id, out, visiting)
            .map(|(j, px)| px + cards[j].size.x + CARD_GAP)
            .unwrap_or(free.right() - card.size.x),
        HAnchor::LeftOf(id) => parent_x(id, i, cards, free, by_id, out, visiting)
            .map(|(_, px)| px - CARD_GAP - card.size.x)
            .unwrap_or(free.right() - card.size.x),
        HAnchor::AlignLeft(id) => parent_x(id, i, cards, free, by_id, out, visiting)
            .map(|(_, px)| px)
            .unwrap_or(free.right() - card.size.x),
        HAnchor::AlignRight(id) => parent_x(id, i, cards, free, by_id, out, visiting)
            .map(|(j, px)| px + cards[j].size.x - card.size.x)
            .unwrap_or(free.right() - card.size.x),
    };
    visiting.remove(&card.id);
    out[i] = Some(x);
    x
}

fn parent_x(
    id: CardId,
    child: usize,
    cards: &[CardBox],
    free: Rect,
    by_id: &HashMap<CardId, usize>,
    out: &mut [Option<f32>],
    visiting: &mut HashSet<CardId>,
) -> Option<(usize, f32)> {
    let j = *by_id.get(&id)?;
    if j == child || visiting.contains(&id) {
        return None;
    }
    Some((j, resolve_x(j, cards, free, by_id, out, visiting)))
}

fn resolve_y(
    i: usize,
    cards: &[CardBox],
    free: Rect,
    by_id: &HashMap<CardId, usize>,
    out: &mut [Option<f32>],
    visiting: &mut HashSet<CardId>,
) -> f32 {
    if let Some(y) = out[i] {
        return y;
    }
    let card = cards[i];
    if !visiting.insert(card.id) {
        return free.top();
    }
    let y = match card.anchor.v {
        VAnchor::Top(d) => free.top() + d,
        VAnchor::Bottom(d) => free.bottom() - card.size.y - d,
        VAnchor::Fraction(f) => {
            free.top() + (free.height() - card.size.y).max(0.0) * f.clamp(0.0, 1.0)
        }
        VAnchor::Below(id) => parent_y(id, i, cards, free, by_id, out, visiting)
            .map(|(j, py)| py + cards[j].size.y + CARD_GAP)
            .unwrap_or(free.top()),
        VAnchor::Above(id) => parent_y(id, i, cards, free, by_id, out, visiting)
            .map(|(_, py)| py - CARD_GAP - card.size.y)
            .unwrap_or(free.top()),
        VAnchor::AlignTop(id) => parent_y(id, i, cards, free, by_id, out, visiting)
            .map(|(_, py)| py)
            .unwrap_or(free.top()),
        VAnchor::AlignBottom(id) => parent_y(id, i, cards, free, by_id, out, visiting)
            .map(|(j, py)| py + cards[j].size.y - card.size.y)
            .unwrap_or(free.top()),
    };
    visiting.remove(&card.id);
    out[i] = Some(y);
    y
}

fn parent_y(
    id: CardId,
    child: usize,
    cards: &[CardBox],
    free: Rect,
    by_id: &HashMap<CardId, usize>,
    out: &mut [Option<f32>],
    visiting: &mut HashSet<CardId>,
) -> Option<(usize, f32)> {
    let j = *by_id.get(&id)?;
    if j == child || visiting.contains(&id) {
        return None;
    }
    Some((j, resolve_y(j, cards, free, by_id, out, visiting)))
}

/// `rect` moved (never resized) to lie inside `free` as far as it fits.
pub fn clamp_rect(rect: Rect, free: Rect) -> Rect {
    surface_snap::clamp_into(rect, free)
}

/// Snap a dragged card to nearby free-region edges and card edges, through
/// the one shared mechanism every floating surface uses
/// ([`crate::surface_snap::snap_rect`]). Overlap is refused for cards; a
/// colliding drop moves to the nearest exact card-edge slot when one is
/// available. The caught edges are returned too, so the drag can show guides.
pub fn snap(dragged: Rect, others: &[ResolvedCard], free: Rect) -> SnapResult {
    let size = vec2(
        dragged
            .width()
            .clamp(MIN_WIDTH.min(free.width()), free.width()),
        dragged.height().min(free.height()),
    );
    let rects: Vec<Rect> = others.iter().map(|other| other.rect).collect();
    let edge = surface_snap::snap_rect(
        Rect::from_min_size(dragged.min, size),
        &rects,
        free,
        SnapRules {
            window_magnet: MAGNET_PX,
            reject_overlap: true,
        },
    );
    let rect = edge.rect;
    let h = edge.x.map(|x| match x {
        XSnap::WindowLeft => HAnchor::Left(0.0),
        XSnap::WindowRight => HAnchor::Right(0.0),
        XSnap::RightOf(i) => HAnchor::RightOf(others[i].id),
        XSnap::LeftOf(i) => HAnchor::LeftOf(others[i].id),
        XSnap::AlignLeft(i) => HAnchor::AlignLeft(others[i].id),
        XSnap::AlignRight(i) => HAnchor::AlignRight(others[i].id),
    });
    let v = edge.y.map(|y| match y {
        YSnap::WindowTop => VAnchor::Top(0.0),
        YSnap::WindowBottom => VAnchor::Bottom(0.0),
        YSnap::Below(i) => VAnchor::Below(others[i].id),
        YSnap::Above(i) => VAnchor::Above(others[i].id),
        YSnap::AlignTop(i) => VAnchor::AlignTop(others[i].id),
        YSnap::AlignBottom(i) => VAnchor::AlignBottom(others[i].id),
    });
    let anchor = CardAnchor {
        h: h.unwrap_or_else(|| fallback_h(rect, size.x, free)),
        v: v.unwrap_or_else(|| fallback_v(rect, size.y, free)),
    };
    SnapResult { rect, anchor, edge }
}

/// The dashed guides for a card drag that would land as `snapped`.
pub fn snap_guides(snapped: &SnapResult, others: &[ResolvedCard], free: Rect) -> Vec<SnapGuide> {
    let rects: Vec<Rect> = others.iter().map(|other| other.rect).collect();
    surface_snap::snap_guides(&snapped.edge, &rects, free)
}

/// Shortest a card may be squeezed to by the status panel below it: its tab
/// strip plus a usable body.
const MIN_YIELD_HEIGHT: f32 = 118.0;

/// Shorten a card so it stops one gap above a status panel it overlaps. The
/// card keeps its top edge; the panel is never moved.
pub fn yield_above_csp(card: Rect, csp: Rect, free: Rect) -> Rect {
    if !card.intersects(csp) {
        return card;
    }
    let bottom = csp.top() - CARD_GAP;
    if bottom - card.top() >= MIN_YIELD_HEIGHT.min(card.height()) {
        return Rect::from_min_max(card.min, pos2(card.right(), bottom));
    }
    let top = (bottom - card.height()).max(free.top());
    clamp_rect(
        Rect::from_min_size(pos2(card.left(), top), card.size()),
        free,
    )
}

fn fallback_h(rect: Rect, width: f32, free: Rect) -> HAnchor {
    let left = rect.left() - free.left();
    let right = free.right() - rect.right();
    if left.min(right) <= free.width() * 0.25 {
        if left <= right {
            HAnchor::Left(left)
        } else {
            HAnchor::Right(right)
        }
    } else {
        HAnchor::Fraction((left / (free.width() - width).max(1.0)).clamp(0.0, 1.0))
    }
}

fn fallback_v(rect: Rect, height: f32, free: Rect) -> VAnchor {
    let top = rect.top() - free.top();
    let bottom = free.bottom() - rect.bottom();
    if top.min(bottom) <= free.height() * 0.25 {
        if top <= bottom {
            VAnchor::Top(top)
        } else {
            VAnchor::Bottom(bottom)
        }
    } else {
        VAnchor::Fraction((top / (free.height() - height).max(1.0)).clamp(0.0, 1.0))
    }
}

/// Whether a card drag released here should become its own OS window: the
/// pointer is outside the main window, or more than half the card is.
pub fn classify_card_release(card_rect: Rect, main_rect: Rect, pointer: egui::Pos2) -> bool {
    if !main_rect.contains(pointer) {
        return true;
    }
    let intersection = card_rect.intersect(main_rect);
    let card_area = (card_rect.width() * card_rect.height()).max(f32::EPSILON);
    let inside_area = if intersection.is_positive() {
        intersection.width() * intersection.height()
    } else {
        0.0
    };
    inside_area * 2.0 < card_area
}

/// Convert an OS-window position between egui points and desktop pixels.
/// Pure, and it round-trips at any `pixels_per_point`.
pub fn point_to_desktop(point: f32, pixels_per_point: f32) -> i32 {
    (point * pixels_per_point).round() as i32
}

/// Inverse of [`point_to_desktop`].
pub fn desktop_to_point(px: i32, pixels_per_point: f32) -> f32 {
    px as f32 / pixels_per_point.max(f32::EPSILON)
}

/// Whether a saved OS-window position still lands on some work area. A card
/// off every area is restored in the window instead of guessing a screen spot.
pub fn os_placement_visible(
    outer_pos_points: egui::Pos2,
    card_size_points: Vec2,
    work_areas_points: &[Rect],
) -> bool {
    if work_areas_points.is_empty() {
        return false;
    }
    let card = Rect::from_min_size(outer_pos_points, card_size_points);
    work_areas_points.iter().any(|work| work.intersects(card))
}
