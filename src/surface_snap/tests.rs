//! Tests for the shared surface snapping (ported from SDB's `sdb_ui`).

use super::*;
use egui::{pos2, vec2, Rect};

const CARD: SnapRules = SnapRules {
    window_magnet: 48.0,
    reject_overlap: true,
};
const PANEL: SnapRules = SnapRules {
    window_magnet: 24.0,
    reject_overlap: false,
};

fn free() -> Rect {
    Rect::from_min_max(
        pos2(WINDOW_INSET, 40.0),
        pos2(1600.0 - WINDOW_INSET, 1000.0 - WINDOW_INSET),
    )
}

#[test]
fn surface_spacing_allowances_keep_their_existing_values() {
    assert_eq!(SURFACE_GAP, 6.0);
    assert_eq!(BETWEEN_SURFACES, 8.0);
    assert_eq!(WINDOW_INSET, 7.0);
    assert_eq!(BETWEEN_SURFACES - 2.0 * SURFACE_RIM, SURFACE_GAP);
    assert_eq!(WINDOW_INSET - SURFACE_RIM, SURFACE_GAP);
}

#[test]
fn left_edge_snaps_to_the_card_above_and_one_gap_below_it() {
    let card = Rect::from_min_size(pos2(1170.0, 300.0), vec2(422.0, 400.0));
    let dragged = Rect::from_min_size(pos2(1160.0, 712.0), vec2(300.0, 80.0));
    let snap = snap_rect(dragged, &[card], free(), PANEL);
    assert_eq!(snap.x, Some(XSnap::AlignLeft(0)));
    assert_eq!(snap.y, Some(YSnap::Below(0)));
    assert_eq!(snap.rect.left(), card.left());
    assert_eq!(snap.rect.top(), card.bottom() + BETWEEN_SURFACES);
}

#[test]
fn right_edge_snaps_to_the_card_right_edge() {
    let card = Rect::from_min_size(pos2(900.0, 300.0), vec2(422.0, 400.0));
    let dragged = Rect::from_min_size(pos2(1030.0, 760.0), vec2(300.0, 80.0));
    let snap = snap_rect(dragged, &[card], free(), PANEL);
    assert_eq!(snap.x, Some(XSnap::AlignRight(0)));
    assert_eq!(snap.rect.right(), card.right());
}

#[test]
fn the_window_gap_wins_when_a_card_edge_is_also_near() {
    // Card edge 10 pt in from the window gap, panel 4 pt off the gap.
    let card = Rect::from_min_size(pos2(free().right() - 432.0, 300.0), vec2(422.0, 200.0));
    let dragged = Rect::from_min_size(pos2(free().right() - 304.0, 800.0), vec2(300.0, 80.0));
    let snap = snap_rect(dragged, &[card], free(), PANEL);
    assert_eq!(snap.x, Some(XSnap::WindowRight));
    assert_eq!(snap.rect.right(), free().right());
}

#[test]
fn out_of_reach_keeps_the_drop() {
    let card = Rect::from_min_size(pos2(900.0, 300.0), vec2(422.0, 200.0));
    let dragged = Rect::from_min_size(pos2(600.0, 600.0), vec2(200.0, 80.0));
    let snap = snap_rect(dragged, &[card], free(), PANEL);
    assert_eq!(snap.rect, dragged);
    assert_eq!((snap.x, snap.y), (None, None));
}

#[test]
fn cards_refuse_an_overlapping_landing_and_the_panel_may_overlap() {
    let other = Rect::from_min_size(pos2(300.0, 200.0), vec2(200.0, 120.0));
    let dragged = Rect::from_min_size(pos2(302.0, 202.0), vec2(190.0, 100.0));
    assert!(!snap_rect(dragged, &[other], free(), CARD)
        .rect
        .intersects(other));
    assert!(snap_rect(dragged, &[other], free(), PANEL)
        .rect
        .intersects(other));
}

#[test]
fn every_caught_edge_gets_one_captioned_guide_on_that_edge() {
    let card = Rect::from_min_size(pos2(1170.0, 300.0), vec2(422.0, 400.0));
    let dragged = Rect::from_min_size(pos2(1160.0, 712.0), vec2(300.0, 80.0));
    let snap = snap_rect(dragged, &[card], free(), PANEL);
    let guides = snap_guides(&snap, &[card], free());
    assert_eq!(guides.len(), 2);
    assert_eq!(guides[0].caption, "Left edges");
    assert_eq!(guides[0].from.x, card.left());
    assert!(guides[0].from.y < card.top() && guides[0].to.y > snap.rect.bottom());
    assert_eq!(guides[1].caption, "Gap below");
    assert_eq!(guides[1].from.y, snap.rect.top());
    let none = snap_rect(
        Rect::from_min_size(pos2(600.0, 600.0), vec2(200.0, 80.0)),
        &[card],
        free(),
        PANEL,
    );
    assert!(snap_guides(&none, &[card], free()).is_empty());
}
