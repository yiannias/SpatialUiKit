//! Where a floating bottom panel sits among a window's dock cards (moved from
//! SDB): it snaps to the cards, slides out from under them, has three named
//! places, and, folded under a card, takes that card's left and right edges.
//!
//! Everything takes plain rectangles and values. The host keeps its own panel
//! state and saved settings and lends the placement fields through
//! [`PlacementMut`]. Cards yield above the panel on their own side:
//! [`crate::dock_cards::layout::yield_above_csp`].
//!
//! # One Frame
//!
//! 1. [`apply_place`], when the user asked for a named place.
//! 2. [`follow_card`]: the card a folded panel is stacked with.
//! 3. [`target_rect`]: where the panel goes. Move the window there unless the
//!    user is dragging it ([`needs_move`]).
//! 4. Show the window.
//! 5. A body drag ([`is_body_drag`]) records through [`moved`], a resize
//!    through [`resized`].

use super::{capture_anchor_bottom, capture_margins, fit_to_viewport, snap_edge};
use crate::surface_snap::{
    clamp_into, snap_rect, EdgeSnap, SnapRules, BETWEEN_SURFACES, SNAP_PX, WINDOW_INSET,
};
use egui::{pos2, vec2, Rect, Vec2};

/// Margins from the window edges to the panel: left, top, right, bottom.
pub type Margins = (f32, f32, f32, f32);

/// The visible gap between the panel and the window edge, the same one the
/// dock cards keep.
pub const EDGE_MARGIN: f32 = WINDOW_INSET;

/// How close a resized edge must come to the window edge to snap to
/// [`EDGE_MARGIN`].
pub const EDGE_SNAP_THRESHOLD: f32 = 24.0;

/// A click on a control always carries a pixel or two of pointer travel, which
/// a movable window reads as a body drag. Below this distance from where it was
/// placed, the panel has not moved.
pub const MOVE_DRAG_DEADBAND: f32 = 6.0;

/// The width a panel that was never placed opens at.
pub const DEFAULT_WIDTH: f32 = 560.0;

/// How the panel snaps while dragged: the cards' own mechanism, with its own
/// window-gap reach, and overlap allowed (the cards yield above the panel).
pub const PANEL_SNAP: SnapRules = SnapRules {
    window_magnet: EDGE_SNAP_THRESHOLD,
    reject_overlap: false,
};

/// The panel's named places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelPlace {
    /// The window's bottom-left corner.
    BottomLeft,
    /// Under the right-hand card column, on that column's edges, or the
    /// window's bottom-right corner with no such column.
    BottomRight,
    /// Back to where a panel that was never placed opens.
    Reset,
}

/// The named places with their menu words, in menu order.
pub const PANEL_PLACES: [(&str, PanelPlace); 3] = [
    ("Bottom Left", PanelPlace::BottomLeft),
    ("Bottom Right", PanelPlace::BottomRight),
    ("Reset Position", PanelPlace::Reset),
];

/// The host's placement fields, lent for one call.
pub struct PlacementMut<'a> {
    /// The *expanded* panel's margins. `None`: never placed.
    pub margins: &'a mut Option<Margins>,
    /// Whether the bottom margin (not the top one) holds on a window resize.
    pub anchor_bottom: &'a mut bool,
    /// Whether the right edge (not the left one) holds still when folding.
    /// `None`: never placed by hand, derived from the margins.
    pub hold_right: &'a mut Option<bool>,
    /// The card the panel follows while folded.
    pub attached_card: &'a mut Option<u32>,
    /// The folded width the user last gave it. `None`: the host's own.
    pub collapsed_width: &'a mut Option<f32>,
    /// The expanded panel's chosen outer size.
    pub size: &'a mut (f32, f32),
}

/// The window's dock cards: `ids[i]` names `rects[i]`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cards<'a> {
    pub rects: &'a [Rect],
    pub ids: &'a [u32],
}

impl Cards<'_> {
    fn rect_of(&self, id: u32) -> Option<Rect> {
        self.ids
            .iter()
            .position(|card| *card == id)
            .and_then(|i| self.rects.get(i).copied())
    }

    fn id_at(&self, index: Option<usize>) -> Option<u32> {
        index.and_then(|i| self.ids.get(i).copied())
    }
}

/// The window inset by the gap: the area the panel may occupy.
pub fn panel_inset(vp: Rect) -> Rect {
    Rect::from_min_max(
        vp.min + vec2(EDGE_MARGIN, EDGE_MARGIN),
        vp.max - vec2(EDGE_MARGIN, EDGE_MARGIN),
    )
}

/// Margins for a panel that was never placed: the bottom-left corner,
/// [`DEFAULT_WIDTH`] wide where the window allows.
pub fn default_margins(vp: Rect, height: f32, min_width: f32) -> Margins {
    let w = (vp.width() - 2.0 * EDGE_MARGIN).clamp(min_width, DEFAULT_WIDTH);
    (
        EDGE_MARGIN,
        (vp.height() - height - EDGE_MARGIN).max(0.0),
        (vp.width() - EDGE_MARGIN - w).max(0.0),
        EDGE_MARGIN,
    )
}

/// The panel's outer rect from its margins, then clamped into
/// [`panel_inset`] using the size it really has, so the gap is enforced
/// geometry and not a stored number that something else can spend. Run it
/// every frame, with `outer` the size the window rendered at.
pub fn place_panel(
    margins: Margins,
    anchor_bottom: bool,
    outer: Vec2,
    vp: Rect,
    min_outer: Vec2,
) -> Rect {
    let target = fit_to_viewport(margins, anchor_bottom, outer.y, vp, min_outer);
    // `max`-guarded so a window too small to hold both gaps degrades to "as
    // centered as possible" rather than a negative-size rect.
    let inset = panel_inset(vp);
    let w = target.width().min(inset.width().max(min_outer.x));
    let h = outer.y.min(inset.height().max(min_outer.y));
    let x = target
        .min
        .x
        .clamp(inset.left(), (inset.right() - w).max(inset.left()));
    let y = target
        .min
        .y
        .clamp(inset.top(), (inset.bottom() - h).max(inset.top()));
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// The part of `user_span` (left, right) left clear by cards crossing
/// `panel_band`. If that cannot hold `min_width`, the span is kept and the
/// cards yield upward instead.
pub fn clear_span(
    panel_band: Rect,
    card_rects: &[Rect],
    user_span: (f32, f32),
    min_width: f32,
) -> (f32, f32) {
    let mut left = user_span.0;
    let mut right = user_span.1;
    let centre = (left + right) * 0.5;
    for card in card_rects.iter().filter(|card| card.intersects(panel_band)) {
        if card.center().x < centre {
            left = left.max(card.right() + BETWEEN_SURFACES);
        } else {
            right = right.min(card.left() - BETWEEN_SURFACES);
        }
    }
    if right - left < min_width {
        user_span
    } else {
        (left, right)
    }
}

/// Slides the panel sideways out from under cards crossing its band. Cards in
/// `column` (the column the panel is snapped under) are left alone: they stop
/// one gap above the panel instead.
pub fn avoid_card_overlap(
    panel: Rect,
    vp: Rect,
    card_rects: &[Rect],
    column: Option<Rect>,
    min_width: f32,
) -> Rect {
    let avoided: Vec<Rect> = card_rects
        .iter()
        .copied()
        .filter(|card| column.is_none_or(|column| !same_column(*card, column)))
        .collect();
    if avoided.is_empty() {
        return panel;
    }
    let span = clear_span(
        panel,
        &avoided,
        (vp.left() + EDGE_MARGIN, vp.right() - EDGE_MARGIN),
        min_width,
    );
    let max_x = (span.1 - panel.width()).max(span.0);
    // A span can be narrower than the panel: it then slides only as far as
    // the window allows, and the cards yield.
    let inset = panel_inset(vp);
    let x = panel
        .left()
        .clamp(span.0, max_x)
        .min(inset.right() - panel.width())
        .max(inset.left());
    Rect::from_min_size(pos2(x, panel.top()), panel.size())
}

/// Whether two cards share a column: they overlap horizontally by at least
/// half the narrower one.
pub fn same_column(a: Rect, b: Rect) -> bool {
    let overlap = a.right().min(b.right()) - a.left().max(b.left());
    overlap >= 0.5 * a.width().min(b.width())
}

/// Which edge holds still when the panel folds, for a panel never placed by
/// hand: the edge nearer the window side.
pub fn holds_right_edge(margins: Margins) -> bool {
    margins.2 < margins.0
}

/// The card a panel at `rect` is in a column with and nearest vertically; an
/// edge already in line wins a tie.
pub fn attached_card_at(rect: Rect, cards: &[Rect]) -> Option<usize> {
    cards
        .iter()
        .enumerate()
        .filter(|(_, card)| same_column(**card, rect))
        .min_by(|a, b| {
            let gap = |card: &Rect| {
                (rect.top() - card.bottom())
                    .abs()
                    .min((card.top() - rect.bottom()).abs())
            };
            let aligned = |card: &Rect| {
                ((card.left() - rect.left()).abs() < 0.5
                    || (card.right() - rect.right()).abs() < 0.5) as u8
            };
            gap(a.1)
                .total_cmp(&gap(b.1))
                .then(aligned(b.1).cmp(&aligned(a.1)))
        })
        .map(|(i, _)| i)
}

/// Like [`attached_card_at`], but only when the panel is actually stacked with
/// the card (directly above or below it, within one snap distance).
pub fn stacked_card_at(rect: Rect, cards: &[Rect]) -> Option<usize> {
    let max_gap = BETWEEN_SURFACES + SNAP_PX + 2.0;
    attached_card_at(rect, cards).filter(|&i| {
        let card = cards[i];
        let gap = (rect.top() - card.bottom())
            .abs()
            .min((card.top() - rect.bottom()).abs());
        let vertical_overlap = rect.top() < card.bottom() && rect.bottom() > card.top();
        gap <= max_gap || vertical_overlap
    })
}

/// The folded panel's rect: snapped to a card it takes exactly that card's
/// left and right edges; otherwise it keeps the edge nearer the window side and
/// its own folded `width`. It is `height` tall, on the stored vertical anchor.
/// A stacked card's edges win over the window-inset clamp.
pub fn folded_rect(
    margins: Margins,
    anchor_bottom: bool,
    hold_right: bool,
    width: f32,
    height: f32,
    vp: Rect,
    attached: Option<Rect>,
) -> Rect {
    let (x, w) = match attached {
        Some(card) => (card.left(), card.width()),
        None if hold_right => (vp.right() - margins.2 - width, width),
        None => (vp.left() + margins.0, width),
    };
    let y = if anchor_bottom {
        vp.bottom() - margins.3 - height
    } else {
        vp.top() + margins.1
    };
    let placed = Rect::from_min_size(pos2(x, y), vec2(w, height));
    if attached.is_some() {
        // Only the vertical position is clamped: moving the panel sideways to
        // fit the window inset would break the card alignment it exists for.
        let inset = panel_inset(vp);
        let y = placed.top().clamp(
            inset.top(),
            (inset.bottom() - placed.height()).max(inset.top()),
        );
        Rect::from_min_size(pos2(placed.left(), y), placed.size())
    } else {
        clamp_into(placed, panel_inset(vp))
    }
}

/// Stored (expanded) margins for a folded panel placed at `folded`: the held
/// edge stays put, and the expanded panel opens away from it at `expanded_w`.
pub fn expanded_margins_for_folded(
    folded: Rect,
    hold_right: bool,
    expanded_w: f32,
    vp: Rect,
) -> Margins {
    let (l, t, r, b) = capture_margins(folded, vp);
    if hold_right {
        ((vp.width() - r - expanded_w).max(EDGE_MARGIN), t, r, b)
    } else {
        (l, t, (vp.width() - l - expanded_w).max(EDGE_MARGIN), b)
    }
}

/// The right-hand card column's bottom card: among cards whose right edge is at
/// the window gap, the lowest.
pub fn right_column_bottom(vp: Rect, cards: &[Rect]) -> Option<usize> {
    cards
        .iter()
        .enumerate()
        .filter(|(_, card)| (vp.right() - EDGE_MARGIN - card.right()).abs() < 1.0)
        .max_by(|a, b| a.1.bottom().total_cmp(&b.1.bottom()))
        .map(|(i, _)| i)
}

/// Applies a named place, keeping the expanded width. Returns `false` for
/// [`PanelPlace::Reset`], which the host does itself (it also resets its own
/// size and measurements); only the folded width is cleared then.
pub fn apply_place(
    p: &mut PlacementMut<'_>,
    place: PanelPlace,
    vp: Rect,
    cards: Cards<'_>,
    min_width: f32,
) -> bool {
    let expanded_w = p
        .margins
        .map_or(p.size.0, |m| (vp.width() - m.0 - m.2).max(min_width))
        .min(vp.width() - 2.0 * EDGE_MARGIN);
    let height = p.size.1;
    *p.collapsed_width = None;
    match place {
        PanelPlace::Reset => return false,
        PanelPlace::BottomLeft => {
            *p.margins = Some((
                EDGE_MARGIN,
                (vp.height() - height - EDGE_MARGIN).max(0.0),
                (vp.width() - EDGE_MARGIN - expanded_w).max(EDGE_MARGIN),
                EDGE_MARGIN,
            ));
            *p.hold_right = Some(false);
            *p.attached_card = None;
        }
        PanelPlace::BottomRight => {
            let column = right_column_bottom(vp, cards.rects);
            let right = column.map_or(EDGE_MARGIN, |i| vp.right() - cards.rects[i].right());
            *p.margins = Some((
                (vp.width() - right - expanded_w).max(EDGE_MARGIN),
                (vp.height() - height - EDGE_MARGIN).max(0.0),
                right,
                EDGE_MARGIN,
            ));
            *p.hold_right = Some(true);
            *p.attached_card = cards.id_at(column);
        }
    }
    *p.anchor_bottom = true;
    true
}

/// The card the folded panel follows this frame, updating
/// `attached_card`. A folded panel stacked over or under a card picks it up
/// without being dragged there, and lets go once it is no longer stacked.
/// `measured` is last frame's rect; `unmeasured` stands in for its size before
/// the first frame.
pub fn follow_card(
    p: &mut PlacementMut<'_>,
    vp: Rect,
    cards: Cards<'_>,
    collapsed: bool,
    dragging: bool,
    measured: Option<Rect>,
    unmeasured: Vec2,
) -> Option<Rect> {
    let mut attached = p.attached_card.and_then(|id| cards.rect_of(id));
    if collapsed && !dragging {
        let hold_right = p
            .hold_right
            .unwrap_or_else(|| p.margins.is_some_and(holds_right_edge));
        let probe = attached.unwrap_or_else(|| {
            measured.unwrap_or_else(|| {
                let x = if hold_right {
                    vp.right() - EDGE_MARGIN - unmeasured.x
                } else {
                    vp.left() + EDGE_MARGIN
                };
                let y = if *p.anchor_bottom {
                    vp.bottom() - EDGE_MARGIN - unmeasured.y
                } else {
                    vp.top() + EDGE_MARGIN
                };
                Rect::from_min_size(pos2(x, y), unmeasured)
            })
        });
        if let Some(i) = stacked_card_at(probe, cards.rects) {
            attached = cards.rects.get(i).copied();
            *p.attached_card = cards.ids.get(i).copied();
        } else {
            // No longer stacked: stop following so the panel stays put.
            attached = None;
            *p.attached_card = None;
        }
    }
    attached
}

/// What [`target_rect`] needs to know about this frame.
#[derive(Clone, Copy, Debug)]
pub struct PanelFrame {
    /// The panel is showing folded this frame.
    pub collapsed: bool,
    /// The host's stored fold, which can differ from `collapsed` while
    /// something holds the panel open.
    pub stored_collapsed: bool,
    /// The user is dragging or resizing the panel.
    pub dragging: bool,
    /// The folded outer size.
    pub folded_size: Vec2,
    /// The expanded height to render at before the first measurement.
    pub expanded_height: f32,
    /// Last frame's rendered rect.
    pub measured: Option<Rect>,
    /// The smallest window the content allows this frame.
    pub window_floor: Vec2,
    /// The smallest expanded width.
    pub min_width: f32,
    /// A folded panel stacked with a card narrower than this stays this wide,
    /// growing away from its held edge. `0.0`: it always takes the card's
    /// edges.
    pub min_folded_card_width: f32,
    /// When a card covers a free panel, move it to the nearest span with room,
    /// narrowing it to fit (shown only; the stored place stays). `false`: it
    /// slides once, and where that leaves too little room the cards yield.
    pub seek_free_span: bool,
}

/// Where the panel belongs this frame. Also keeps the stored width in step
/// with it (expanded, not dragged) and the stored margins in step with a
/// followed card.
pub fn target_rect(
    p: &mut PlacementMut<'_>,
    vp: Rect,
    card_rects: &[Rect],
    attached: Option<Rect>,
    frame: PanelFrame,
) -> Rect {
    let margins = p
        .margins
        .unwrap_or_else(|| default_margins(vp, p.size.1, frame.min_width));
    let hold_right = p.hold_right.unwrap_or_else(|| holds_right_edge(margins));
    let target = if frame.collapsed {
        // Folded: the held edge (or the card it follows) places it, and the
        // margins stay the expanded panel's, so unfolding restores the
        // previous width with nothing else to remember.
        let folded = folded_rect(
            margins,
            *p.anchor_bottom,
            hold_right,
            frame.folded_size.x,
            frame.folded_size.y,
            vp,
            attached.map(|card| widened(card, frame.min_folded_card_width, hold_right)),
        );
        if attached.is_some() && !frame.dragging {
            // Following a card that moved: the expanded panel opens from
            // where the folded one now is.
            let expanded_w = (vp.width() - margins.0 - margins.2).max(frame.min_width);
            *p.margins = Some(expanded_margins_for_folded(
                folded, hold_right, expanded_w, vp,
            ));
        }
        folded
    } else {
        let outer = vec2(
            p.size.0,
            frame.measured.map_or(frame.expanded_height, |r| r.height()),
        );
        let placed = place_panel(margins, *p.anchor_bottom, outer, vp, frame.window_floor);
        // The window grows past its fixed width when the content cannot fit,
        // and it grows to the right. A panel held by its right edge would then
        // run into the window gap, so it moves left by what it overflowed.
        let overflow = frame
            .measured
            .filter(|_| !frame.stored_collapsed)
            .map_or(0.0, |r| r.width() - placed.width());
        if hold_right && overflow > 0.5 {
            let shifted = placed.translate(vec2(-overflow, 0.0));
            Rect::from_min_size(
                pos2(shifted.left().max(vp.left() + EDGE_MARGIN), shifted.top()),
                placed.size(),
            )
        } else {
            placed
        }
    };
    // A stacked card is aligned exactly; sliding sideways to dodge another
    // card would break that. Only a free panel avoids overlapping cards.
    let target = if attached.is_some() {
        target
    } else if let Some(sought) = frame
        .seek_free_span
        .then(|| seek_span(target, vp, card_rects, frame.window_floor.x))
        .flatten()
    {
        sought
    } else {
        avoid_card_overlap(target, vp, card_rects, attached, frame.window_floor.x)
    };
    // While a drag is live the width the grip just set stands; otherwise the
    // margins rule it.
    if !frame.dragging && !frame.collapsed {
        p.size.0 = target.width();
    }
    target
}

/// `card` grown to `min_width`, away from the held edge.
fn widened(card: Rect, min_width: f32, hold_right: bool) -> Rect {
    if card.width() >= min_width {
        card
    } else if hold_right {
        Rect::from_min_max(pos2(card.right() - min_width, card.top()), card.max)
    } else {
        Rect::from_min_max(card.min, pos2(card.left() + min_width, card.bottom()))
    }
}

/// `panel` moved (and narrowed if need be) into the nearest span left clear by
/// the cards level with it that holds `min_width`. `None` when no card covers
/// it or no span has room.
fn seek_span(panel: Rect, vp: Rect, card_rects: &[Rect], min_width: f32) -> Option<Rect> {
    if !card_rects.iter().any(|card| card.intersects(panel)) {
        return None;
    }
    // Every card level with the panel bounds a span, covering it now or not.
    let mut taken: Vec<(f32, f32)> = card_rects
        .iter()
        .filter(|card| card.top() < panel.bottom() && card.bottom() > panel.top())
        .map(|card| {
            (
                card.left() - BETWEEN_SURFACES,
                card.right() + BETWEEN_SURFACES,
            )
        })
        .collect();
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let inset = panel_inset(vp);
    let mut free = Vec::new();
    let mut from = inset.left();
    for (left, right) in taken {
        free.push((from, left.min(inset.right())));
        from = from.max(right);
    }
    free.push((from, inset.right()));
    free.into_iter()
        .filter(|(left, right)| right - left >= min_width)
        .map(|(left, right)| {
            let width = panel.width().min(right - left);
            // Not `clamp`: rounding can put `right - width` a hair under
            // `left`, which it refuses.
            let x = panel.left().min(right - width).max(left);
            Rect::from_min_size(pos2(x, panel.top()), vec2(width, panel.height()))
        })
        .min_by(|a, b| {
            (a.center().x - panel.center().x)
                .abs()
                .total_cmp(&(b.center().x - panel.center().x).abs())
        })
}

/// Whether the window must be moved to `target`, with a half-pixel deadband.
/// Never move it mid-drag.
pub fn needs_move(measured: Option<Rect>, target: Rect) -> bool {
    measured.is_none_or(|r| {
        (r.min.x - target.min.x).abs() > 0.5 || (r.min.y - target.min.y).abs() > 0.5
    })
}

/// Whether a panel that fits the window nevertheless hangs over its gap, so the
/// frame needs another layout pass.
pub fn hangs_over(rect: Rect, vp: Rect) -> bool {
    let inset = panel_inset(vp);
    rect.width() <= inset.width() && rect.height() <= inset.height() && !inset.contains_rect(rect)
}

/// Whether a body drag really moved the panel from where it was placed.
pub fn is_body_drag(dragged_or_stopped: bool, placed: Option<Rect>, rect: Rect) -> bool {
    dragged_or_stopped
        && placed.is_some_and(|placed| rect.min.distance(placed.min) > MOVE_DRAG_DEADBAND)
}

/// Records a move to `rect`: it snaps to the window gap and the card edges
/// (translating only, never resizing) and remembers what it now follows.
/// `drag_stopped` is the release frame. Returns the snap, for the drag guides.
pub fn moved(
    p: &mut PlacementMut<'_>,
    rect: Rect,
    vp: Rect,
    cards: Cards<'_>,
    collapsed: bool,
    drag_stopped: bool,
    min_width: f32,
) -> EdgeSnap {
    let snapped = snap_rect(rect, cards.rects, panel_inset(vp), PANEL_SNAP);
    let r = snapped.rect;
    // Dragged away from the card it followed: keep the width it had.
    if p.attached_card.take().is_some() && collapsed {
        *p.collapsed_width = Some(r.width());
    }
    let hold_right = vp.right() - r.right() < r.left() - vp.left();
    *p.hold_right = Some(hold_right);
    if collapsed {
        let expanded_w = p
            .margins
            .map_or(p.size.0, |m| (vp.width() - m.0 - m.2).max(min_width));
        *p.margins = Some(expanded_margins_for_folded(r, hold_right, expanded_w, vp));
    } else {
        *p.margins = Some(capture_margins(r, vp));
    }
    *p.anchor_bottom = capture_anchor_bottom(r, vp);
    // Folded, the attachment is live, so the panel follows the card's edges
    // while dragged; open, it is taken at the drop.
    if collapsed {
        *p.attached_card = cards.id_at(attached_card_at(r, cards.rects));
        if p.attached_card.is_some() {
            *p.collapsed_width = None;
        }
    } else if drag_stopped {
        *p.attached_card = cards.id_at(stacked_card_at(r, cards.rects));
        if p.attached_card.is_some() {
            *p.collapsed_width = None;
        }
    }
    snapped
}

/// Records a resize to `rect`: edges near the window edge snap to the gap.
pub fn resized(p: &mut PlacementMut<'_>, rect: Rect, vp: Rect) {
    let (l, t, r, b) = capture_margins(rect, vp);
    let snap = |raw| snap_edge(raw, EDGE_MARGIN, EDGE_SNAP_THRESHOLD);
    *p.margins = Some((snap(l), snap(t), snap(r), snap(b)));
    *p.anchor_bottom = capture_anchor_bottom(rect, vp);
}

#[cfg(test)]
mod tests;
