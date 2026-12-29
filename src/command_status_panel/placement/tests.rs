use super::*;

const MIN: Vec2 = vec2(340.0, 78.0);

fn vp() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 1000.0))
}

/// A card column at the window's right gap.
fn right_card() -> Rect {
    Rect::from_min_max(pos2(1173.0, 40.0), pos2(1593.0, 700.0))
}

struct Host {
    margins: Option<Margins>,
    anchor_bottom: bool,
    hold_right: Option<bool>,
    attached_card: Option<u32>,
    collapsed_width: Option<f32>,
    size: (f32, f32),
}

impl Host {
    fn new() -> Self {
        Self {
            margins: None,
            anchor_bottom: true,
            hold_right: None,
            attached_card: None,
            collapsed_width: None,
            size: (560.0, 96.0),
        }
    }

    fn lend(&mut self) -> PlacementMut<'_> {
        PlacementMut {
            margins: &mut self.margins,
            anchor_bottom: &mut self.anchor_bottom,
            hold_right: &mut self.hold_right,
            attached_card: &mut self.attached_card,
            collapsed_width: &mut self.collapsed_width,
            size: &mut self.size,
        }
    }
}

fn frame(collapsed: bool) -> PanelFrame {
    PanelFrame {
        collapsed,
        stored_collapsed: collapsed,
        dragging: false,
        folded_size: vec2(300.0, 70.0),
        expanded_height: 96.0,
        measured: None,
        window_floor: MIN,
        min_width: MIN.x,
        min_folded_card_width: 0.0,
        seek_free_span: false,
    }
}

#[test]
fn an_unplaced_panel_sits_at_the_bottom_left_gap() {
    let mut host = Host::new();
    let rect = target_rect(&mut host.lend(), vp(), &[], None, frame(false));
    assert_eq!(rect.min, pos2(EDGE_MARGIN, 1000.0 - EDGE_MARGIN - 96.0));
    assert_eq!(rect.width(), DEFAULT_WIDTH);
}

#[test]
fn bottom_right_takes_the_card_columns_right_edge_and_follows_it_folded() {
    let mut host = Host::new();
    let rects = [right_card()];
    let cards = Cards {
        rects: &rects,
        ids: &[7],
    };
    assert!(apply_place(
        &mut host.lend(),
        PanelPlace::BottomRight,
        vp(),
        cards,
        MIN.x
    ));
    assert_eq!(host.attached_card, Some(7));
    assert_eq!(host.hold_right, Some(true));
    let attached = follow_card(
        &mut host.lend(),
        vp(),
        cards,
        false,
        false,
        None,
        vec2(0.0, 0.0),
    );
    assert_eq!(attached, Some(right_card()));
    let folded = target_rect(&mut host.lend(), vp(), &rects, attached, frame(true));
    assert_eq!(folded.left(), right_card().left());
    assert_eq!(folded.right(), right_card().right());
}

#[test]
fn reset_is_left_to_the_host() {
    let mut host = Host::new();
    host.margins = Some((1.0, 2.0, 3.0, 4.0));
    host.collapsed_width = Some(200.0);
    assert!(!apply_place(
        &mut host.lend(),
        PanelPlace::Reset,
        vp(),
        Cards::default(),
        MIN.x
    ));
    assert_eq!(host.margins, Some((1.0, 2.0, 3.0, 4.0)));
    assert_eq!(host.collapsed_width, None);
}

#[test]
fn a_free_panel_slides_out_from_under_a_card() {
    let card = Rect::from_min_max(pos2(0.0, 700.0), pos2(420.0, 1000.0));
    let mut host = Host::new();
    let rect = target_rect(&mut host.lend(), vp(), &[card], None, frame(false));
    assert_eq!(rect.left(), card.right() + BETWEEN_SURFACES);
}

#[test]
fn a_move_snaps_one_gap_below_a_card_and_follows_it_from_the_drop() {
    let mut host = Host::new();
    let rects = [right_card()];
    let cards = Cards {
        rects: &rects,
        ids: &[7],
    };
    let dropped = Rect::from_min_size(pos2(1030.0, 715.0), vec2(560.0, 96.0));
    let snap = moved(&mut host.lend(), dropped, vp(), cards, false, false, MIN.x);
    assert_eq!(snap.rect.right(), right_card().right());
    assert_eq!(snap.rect.top(), right_card().bottom() + BETWEEN_SURFACES);
    assert_eq!(host.attached_card, None);
    moved(&mut host.lend(), dropped, vp(), cards, false, true, MIN.x);
    assert_eq!(host.attached_card, Some(7));
}

#[test]
fn a_click_is_not_a_move() {
    let placed = Rect::from_min_size(pos2(10.0, 10.0), vec2(100.0, 50.0));
    assert!(!is_body_drag(
        true,
        Some(placed),
        placed.translate(vec2(2.0, 1.0))
    ));
    assert!(is_body_drag(
        true,
        Some(placed),
        placed.translate(vec2(20.0, 0.0))
    ));
}

#[test]
fn a_resize_near_the_window_edge_snaps_to_the_gap() {
    let mut host = Host::new();
    let rect = Rect::from_min_max(pos2(20.0, 800.0), pos2(600.0, 990.0));
    resized(&mut host.lend(), rect, vp());
    let (l, _, r, b) = host.margins.unwrap();
    assert_eq!((l, b), (EDGE_MARGIN, EDGE_MARGIN));
    assert_eq!(r, 1000.0);
}

#[test]
fn a_folded_width_floor_grows_away_from_the_held_edge() {
    let narrow = Rect::from_min_max(pos2(1393.0, 40.0), pos2(1593.0, 700.0));
    let mut host = Host::new();
    host.hold_right = Some(true);
    let mut floored = frame(true);
    floored.min_folded_card_width = 300.0;
    let rect = target_rect(&mut host.lend(), vp(), &[narrow], Some(narrow), floored);
    assert_eq!((rect.right(), rect.width()), (1593.0, 300.0));
}

#[test]
fn seeking_passes_a_span_with_no_room_for_the_next_one() {
    // A card at 200..600 leaves 7..192 (no room) and 608.. (room).
    let card = Rect::from_min_max(pos2(200.0, 700.0), pos2(600.0, 1000.0));
    let mut host = Host::new();
    let mut seek = frame(false);
    seek.seek_free_span = true;
    let rect = target_rect(&mut host.lend(), vp(), &[card], None, seek);
    assert_eq!(rect.left(), card.right() + BETWEEN_SURFACES);
    assert_eq!(host.margins, None, "the stored place stays");
    let away = target_rect(&mut host.lend(), vp(), &[], None, seek);
    assert_eq!(away.left(), EDGE_MARGIN);
}

#[test]
fn a_panel_wider_than_the_gap_stays_inside_the_window() {
    let vp = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0));
    let inset = panel_inset(vp);
    let panel = Rect::from_min_size(pos2(300.0, 650.0), vec2(560.0, 96.0));
    // A card on either side leaves a gap that holds the minimum width but not
    // the panel.
    for card in [
        Rect::from_min_max(pos2(inset.left(), 100.0), pos2(687.0, 790.0)),
        Rect::from_min_max(pos2(513.0, 100.0), pos2(inset.right(), 790.0)),
    ] {
        let shown = avoid_card_overlap(panel, vp, &[card], None, MIN.x);
        assert!(inset.contains_rect(shown), "{card:?}: {shown:?}");
        assert_eq!(shown.size(), panel.size());
    }
}
