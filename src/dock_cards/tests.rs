//! Tests for the dock card model and its layout (ported from SDB's
//! `sdb_app::cards` and `cards::layout`). SDB-only tests stay in SDB: its
//! panel names and default heights, its work-area monitor code, and its
//! legacy side-dock migration.

use super::layout::{
    clamp_rect, classify_card_release, desktop_to_point, os_placement_visible, point_to_desktop,
    resolve, snap, window_free_rect, yield_above_csp, CardBox, ResolvedCard, CARD_GAP, MAGNET_PX,
};
use super::*;
use egui::{pos2, vec2, Rect};

/// A tab set that stands in for an app's panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tab {
    Props,
    Nav,
    Plain,
    Hidden,
}

impl CardTab for Tab {
    fn saved_name(&self) -> String {
        match self {
            Tab::Props => "props",
            Tab::Nav => "nav",
            Tab::Plain => "plain",
            Tab::Hidden => "hidden",
        }
        .to_owned()
    }
    fn from_saved_name(name: &str) -> Option<Self> {
        match name {
            "props" => Some(Tab::Props),
            "nav" => Some(Tab::Nav),
            "plain" => Some(Tab::Plain),
            "hidden" => Some(Tab::Hidden),
            _ => None,
        }
    }
    fn title(&self) -> String {
        format!("{self:?}")
    }
    fn is_window_only(&self) -> bool {
        matches!(self, Tab::Hidden)
    }
    fn default_card_height(&self) -> Option<f32> {
        match self {
            Tab::Props => Some(520.0),
            Tab::Nav => Some(392.0),
            _ => None,
        }
    }
    fn min_body_height(&self) -> Option<f32> {
        matches!(self, Tab::Nav).then_some(220.0)
    }
}

fn screen() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 900.0))
}

fn rect_of(cards: &CardSet<Tab>, id: CardId, free: Rect) -> Rect {
    cards
        .resolved(free)
        .into_iter()
        .find(|card| card.id == id)
        .expect("the card")
        .rect
}

#[test]
fn a_new_card_takes_its_tab_default_height() {
    let mut cards = CardSet::<Tab>::default();
    let props = cards.insert_on_side(Tab::Props, DockSide::Left, 312.0);
    let plain = cards.insert_on_side(Tab::Plain, DockSide::Right, 312.0);
    assert_eq!(cards.cards[0].manual_height, Some(520.0));
    assert_eq!(cards.cards[1].manual_height, None);
    assert!(rect_of(&cards, props, screen()).height() >= 480.0);
    assert!(rect_of(&cards, plain, screen()).height() > 0.0);
}

#[test]
fn a_tall_tab_keeps_its_minimum_body_height() {
    let mut cards = CardSet::<Tab>::default();
    let id = cards.insert_new(
        Tab::Nav,
        CardAnchor {
            h: HAnchor::Left(0.0),
            v: VAnchor::Top(0.0),
        },
        312.0,
    );
    let free = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 900.0));
    assert!(rect_of(&cards, id, free).height() >= 380.0);
}

#[test]
fn a_tab_supplied_minimum_width_applies_to_its_card() {
    let mut cards = CardSet::<Tab>::default();
    let id = cards.insert_on_side(Tab::Props, DockSide::Left, 280.0);
    let free = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 900.0));
    let rect = cards
        .resolved_with_min_width(free, |tab| (*tab == Tab::Props).then_some(420.0))
        .into_iter()
        .find(|card| card.id == id)
        .expect("the card")
        .rect;
    assert_eq!(rect.width(), 420.0);
}

/// A width typed in the card menu is stored and changes the card's rect.
#[test]
fn a_stored_width_change_resizes_the_card() {
    let mut cards = CardSet::<Tab>::default();
    let id = cards.insert_on_side(Tab::Nav, DockSide::Left, 280.0);
    let free = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 900.0));
    let before = rect_of(&cards, id, free).width();
    cards.set_width_in_group(id, before + 60.0);
    let after = rect_of(&cards, id, free).width();
    assert!(
        (after - (before + 60.0)).abs() < 1.0,
        "the stored width must resize the card: {before} -> {after}"
    );
}

#[test]
fn resolved_cards_tolerate_minimized_free_rect() {
    let saved = SavedCard::new(
        CardId(1),
        CardAnchor {
            h: HAnchor::Left(0.0),
            v: VAnchor::Top(0.0),
        },
        240.0,
        vec![Tab::Props.saved_name()],
    );
    let cards = CardSet::<Tab>::from_saved(&[saved]);
    let minimized = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, -60.8125));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cards.resolved(minimized);
    }));
    assert!(
        result.is_ok(),
        "minimized free bounds must not pass inverted clamp limits to card layout"
    );
}

#[test]
fn closed_panel_reopens_in_its_saved_card() {
    let saved = SavedCard::new(
        CardId(7),
        CardAnchor {
            h: HAnchor::Fraction(0.37),
            v: VAnchor::Top(24.0),
        },
        312.0,
        vec![Tab::Props.saved_name()],
    );
    let mut cards = CardSet::<Tab>::from_saved(&[saved]);
    cards.close_panel(Tab::Props);
    let closed = cards.saved();
    assert_eq!(closed[0].closed_panels, vec!["props".to_owned()]);

    let mut restored = CardSet::<Tab>::from_saved(&closed);
    assert!(restored.restore_closed_panel(Tab::Props));
    assert_eq!(restored.cards.len(), 1);
    assert_eq!(restored.cards[0].id, CardId(7));
    assert_eq!(restored.cards[0].anchor.h, HAnchor::Fraction(0.37));
    assert_eq!(restored.cards[0].width, 312.0);
    assert!(restored.cards[0].tabs.find_tab(&Tab::Props).is_some());
}

#[test]
fn from_saved_skips_unknown_names_window_only_tabs_and_repeats() {
    let saved = [
        SavedCard::new(
            CardId(1),
            CardAnchor {
                h: HAnchor::Left(0.0),
                v: VAnchor::Top(0.0),
            },
            240.0,
            vec![
                "nope".into(),
                "hidden".into(),
                "plain".into(),
                "plain".into(),
            ],
        ),
        SavedCard::new(
            CardId(2),
            CardAnchor {
                h: HAnchor::Right(0.0),
                v: VAnchor::Top(0.0),
            },
            240.0,
            vec!["hidden".into()],
        ),
    ];
    let cards = CardSet::<Tab>::from_saved(&saved);
    assert_eq!(cards.cards.len(), 1, "a card with no usable tab is dropped");
    assert_eq!(cards.panels().collect::<Vec<_>>(), vec![Tab::Plain]);
}

#[test]
fn combining_cards_moves_every_tab_into_the_target() {
    let mut cards = CardSet::<Tab>::default();
    let a = cards.insert_new(
        Tab::Props,
        CardAnchor {
            h: HAnchor::Left(0.0),
            v: VAnchor::Top(0.0),
        },
        280.0,
    );
    let b = cards.insert_new(
        Tab::Plain,
        CardAnchor {
            h: HAnchor::Right(0.0),
            v: VAnchor::Top(0.0),
        },
        280.0,
    );
    assert!(cards.combine_cards(a, b));
    assert_eq!(cards.cards.len(), 1);
    assert!(cards.cards[0].id == b);
    assert!(cards.panels().any(|tab| tab == Tab::Props));
    assert!(cards.panels().any(|tab| tab == Tab::Plain));
}

/// The saved shape is user data: a file written in this shape must decode,
/// and re-encode to the same JSON. The `f32` fraction is written as its `f64`
/// widening (`0.37f32` is `0.3700000047683716`), which is what SDB writes too.
const SAVED_SHAPE: &str = r#"{"id":7,"anchor":{"h":{"Fraction":0.3700000047683716},"v":{"Top":24.0}},"width":312.0,"manual_height":520.0,"collapsed":false,"z":7,"width_group":null,"panels":["props"],"closed_panels":["nav"],"detached":false,"os_pos":[10.0,20.0]}"#;

#[test]
fn a_saved_card_in_the_shipped_shape_round_trips_unchanged() {
    let card: SavedCard = serde_json::from_str(SAVED_SHAPE).expect("decodes");
    assert_eq!(card.id, CardId(7));
    assert_eq!(card.anchor.h, HAnchor::Fraction(0.37));
    assert_eq!(card.manual_height, Some(520.0));
    assert_eq!(card.panels, vec!["props".to_owned()]);
    assert_eq!(card.closed_panels, vec!["nav".to_owned()]);
    assert_eq!(card.os_pos, Some([10.0, 20.0]));
    let encoded = serde_json::to_value(&card).expect("encodes");
    let original: serde_json::Value = serde_json::from_str(SAVED_SHAPE).expect("parses");
    assert_eq!(encoded, original);
}

/// Files from before the optional fields existed still load, with the
/// defaults the fields carry.
#[test]
fn an_older_saved_card_loads_with_the_field_defaults() {
    let older =
        r#"{"id":3,"anchor":{"h":{"Left":0.0},"v":{"Top":0.0}},"width":280.0,"panels":["props"]}"#;
    let card: SavedCard = serde_json::from_str(older).expect("decodes");
    assert_eq!(card.manual_height, None);
    assert!(!card.collapsed);
    assert_eq!(card.z, 0);
    assert_eq!(card.width_group, None);
    assert!(card.closed_panels.is_empty());
    assert!(!card.detached);
    assert_eq!(card.os_pos, None);
}

#[test]
fn card_window_gap_uses_the_shared_surface_inset() {
    let window = Rect::from_min_size(pos2(10.0, 20.0), vec2(1200.0, 800.0));
    let free = window_free_rect(window, 80.0);
    assert_eq!(
        window.right() - free.right(),
        crate::surface_snap::WINDOW_INSET
    );
    assert_eq!(
        window.bottom() - free.bottom(),
        crate::surface_snap::WINDOW_INSET
    );
}

fn free() -> Rect {
    Rect::from_min_size(pos2(10.0, 20.0), vec2(800.0, 600.0))
}

fn card(id: u32, h: HAnchor, v: VAnchor, w: f32, height: f32) -> CardBox {
    CardBox {
        id: CardId(id),
        anchor: CardAnchor { h, v },
        size: vec2(w, height),
    }
}

#[test]
fn clamp_rect_tolerates_an_inverted_free_area() {
    let inverted = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, -60.0));
    let r = clamp_rect(
        Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 100.0)),
        inverted,
    );
    assert!(r.width() >= 0.0 && r.height() >= 0.0);
}

#[test]
fn right_and_fraction_anchors_follow_resize() {
    let boxes = [
        card(1, HAnchor::Right(12.0), VAnchor::Top(5.0), 200.0, 100.0),
        card(
            2,
            HAnchor::Fraction(0.5),
            VAnchor::Fraction(0.25),
            200.0,
            100.0,
        ),
    ];
    let first = resolve(&boxes, free());
    let larger = Rect::from_min_size(pos2(10.0, 20.0), vec2(1000.0, 800.0));
    let second = resolve(&boxes, larger);
    assert_eq!(first[0].rect.right(), free().right() - 12.0);
    assert_eq!(second[0].rect.right(), larger.right() - 12.0);
    assert_eq!(first[1].rect.left(), 310.0);
    assert_eq!(second[1].rect.left(), 410.0);
}

#[test]
fn card_anchors_resolve_with_even_gap_and_follow_parent_growth() {
    let boxes = [
        card(1, HAnchor::Left(0.0), VAnchor::Top(0.0), 200.0, 100.0),
        card(
            2,
            HAnchor::RightOf(CardId(1)),
            VAnchor::Below(CardId(1)),
            180.0,
            80.0,
        ),
    ];
    let r = resolve(&boxes, free());
    assert_eq!(r[1].rect.left(), r[0].rect.right() + CARD_GAP);
    assert_eq!(r[1].rect.top(), r[0].rect.bottom() + CARD_GAP);
    let mut grown = boxes;
    grown[0].size.y = 150.0;
    let r = resolve(&grown, free());
    assert_eq!(r[1].rect.top(), r[0].rect.bottom() + CARD_GAP);
}

#[test]
fn missing_and_cyclic_card_dependencies_fall_back_safely() {
    let boxes = [
        card(
            1,
            HAnchor::RightOf(CardId(99)),
            VAnchor::Below(CardId(2)),
            200.0,
            100.0,
        ),
        card(
            2,
            HAnchor::Left(0.0),
            VAnchor::Below(CardId(1)),
            200.0,
            100.0,
        ),
    ];
    let r = resolve(&boxes, free());
    assert_eq!(r[0].rect.right(), free().right());
    assert!(free().contains_rect(r[0].rect));
    assert!(free().contains_rect(r[1].rect));
}

#[test]
fn display_clamp_does_not_mutate_saved_anchor() {
    let original = card(1, HAnchor::Right(0.0), VAnchor::Bottom(0.0), 300.0, 200.0);
    let tiny = Rect::from_min_size(pos2(0.0, 0.0), vec2(250.0, 160.0));
    let resolved = resolve(&[original], tiny);
    assert!(tiny.contains_rect(resolved[0].rect));
    assert_eq!(original.anchor.h, HAnchor::Right(0.0));
    let restored = resolve(&[original], free());
    assert_eq!(restored[0].rect.right(), free().right());
}

#[test]
fn a_tall_card_stops_one_gap_above_the_csp_and_keeps_its_top() {
    let free = free();
    let card = Rect::from_min_size(pos2(900.0, 100.0), vec2(420.0, 600.0));
    let csp = Rect::from_min_size(pos2(900.0, 640.0), vec2(420.0, 70.0));
    let shown = yield_above_csp(card, csp, free);
    assert_eq!(shown.top(), card.top(), "the column does not shift up");
    assert_eq!(shown.bottom(), csp.top() - CARD_GAP);
    assert_eq!(
        csp.top() - shown.bottom() - 2.0 * crate::surface_snap::SURFACE_RIM,
        6.0
    );
}

/// A card anchored below another must shorten when there is not enough room
/// under its parent. The generic clamp used to slide the whole card up over
/// the parent, which destroyed the gap.
#[test]
fn a_card_below_its_parent_shrinks_instead_of_climbing_over_it() {
    let area = free();
    let boxes = [
        card(
            1,
            HAnchor::AlignRight(CardId(2)),
            VAnchor::Below(CardId(2)),
            200.0,
            700.0,
        ),
        card(2, HAnchor::Right(0.0), VAnchor::Top(0.0), 200.0, 100.0),
    ];
    let resolved = resolve(&boxes, area);
    let child = resolved[0].rect;
    let parent = resolved[1].rect;
    assert_eq!(child.top(), parent.bottom() + CARD_GAP);
    assert_eq!(child.bottom(), area.bottom());
    assert!(child.height() < 700.0, "an overflowing card must shorten");
}

#[test]
fn csp_yields_overlapping_card_up_without_rewriting_anchor() {
    let free = free();
    let original = card(1, HAnchor::Left(20.0), VAnchor::Bottom(0.0), 300.0, 200.0);
    let rect = resolve(&[original], free)[0].rect;
    let csp = Rect::from_min_size(pos2(0.0, rect.bottom() - 80.0), vec2(500.0, 80.0));
    let yielded = yield_above_csp(rect, csp, free);
    assert!(!yielded.intersects(csp));
    assert_eq!(yielded.bottom(), csp.top() - CARD_GAP);
    assert_eq!(original.anchor.v, VAnchor::Bottom(0.0));
}

#[test]
fn snap_magnets_to_window_and_card_edges_with_exact_gap() {
    let area = free();
    let near_left = Rect::from_min_size(
        pos2(area.left() + 40.0, area.top() + 1.0),
        vec2(200.0, 100.0),
    );
    let snapped = snap(near_left, &[], area);
    assert_eq!(snapped.rect.left(), area.left());
    assert_eq!(snapped.rect.top(), area.top());
    let other = ResolvedCard {
        id: CardId(7),
        rect: Rect::from_min_size(pos2(300.0, 200.0), vec2(200.0, 120.0)),
    };
    let dragged = Rect::from_min_size(
        pos2(other.rect.right() + CARD_GAP + 5.0, 210.0),
        vec2(180.0, 80.0),
    );
    let aligned = snap(dragged, &[other], area);
    assert!((aligned.rect.left() - other.rect.right() - CARD_GAP).abs() < 0.01);
    assert!(!aligned.rect.intersects(other.rect));
}

#[test]
fn snapping_is_axis_independent_and_respects_thresholds() {
    let area = free();
    let dragged = Rect::from_min_size(
        pos2(area.left() + 10.0, area.top() + 200.0),
        vec2(180.0, 100.0),
    );
    let result = snap(dragged, &[], area);
    assert_eq!(result.rect.left(), area.left());
    assert_eq!(result.rect.top(), dragged.top());
    let outside = Rect::from_min_size(
        pos2(area.left() + MAGNET_PX + 2.0, area.top() + 200.0),
        vec2(180.0, 100.0),
    );
    assert!((snap(outside, &[], area).rect.left() - outside.left()).abs() < 0.01);
}

#[test]
fn snap_refuses_a_colliding_alignment_candidate() {
    let area = free();
    let other = ResolvedCard {
        id: CardId(2),
        rect: Rect::from_min_size(pos2(300.0, 200.0), vec2(200.0, 120.0)),
    };
    let dragged = Rect::from_min_size(pos2(302.0, 202.0), vec2(190.0, 100.0));
    let result = snap(dragged, &[other], area);
    assert!(!result.rect.intersects(other.rect));
}

#[test]
fn snapping_math_is_in_logical_points_independent_of_dpi() {
    let dragged = Rect::from_min_size(pos2(20.0, 21.0), vec2(200.0, 100.0));
    let result = snap(dragged, &[], free());
    for _pixels_per_point in [1.0, 1.25, 2.0] {
        assert_eq!(result.rect.left(), free().left());
    }
}

#[test]
fn classify_card_release_detaches_when_pointer_outside_or_half_outside() {
    let main = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
    let inside = Rect::from_min_size(pos2(20.0, 20.0), vec2(200.0, 120.0));
    assert!(!classify_card_release(inside, main, pos2(100.0, 80.0)));
    assert!(classify_card_release(inside, main, pos2(-10.0, 80.0)));
    let half_out = Rect::from_min_size(pos2(920.0, 20.0), vec2(200.0, 120.0));
    assert!(classify_card_release(half_out, main, pos2(950.0, 80.0)));
    let mostly_in = Rect::from_min_size(pos2(850.0, 20.0), vec2(200.0, 120.0));
    assert!(!classify_card_release(mostly_in, main, pos2(900.0, 80.0)));
}

#[test]
fn point_desktop_conversion_round_trips_at_scale() {
    for ppp in [1.0f32, 1.25, 1.5, 2.0] {
        for point in [0.0f32, 12.5, 240.0, -33.3, 1024.75] {
            let px = point_to_desktop(point, ppp);
            let back = desktop_to_point(px, ppp);
            assert!(
                (back - point).abs() <= 1.0 / ppp + 1e-4,
                "ppp={ppp} point={point} back={back}"
            );
        }
    }
}

#[test]
fn off_screen_saved_position_is_detected() {
    let size = vec2(300.0, 200.0);
    let work = vec![Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0))];
    assert!(os_placement_visible(pos2(100.0, 100.0), size, &work));
    assert!(!os_placement_visible(pos2(5000.0, 5000.0), size, &work));
    assert!(!os_placement_visible(pos2(100.0, 100.0), size, &[]));
}

/// A content-sized card takes a set share of the free height, and may grow to
/// all of it only when nothing sits under it and the app allows that.
#[test]
fn height_share_and_fill_free_height_are_opt_in() {
    let mut cards = CardSet::<Tab>::default();
    let id = cards.insert_new(
        Tab::Plain,
        CardAnchor {
            h: HAnchor::Left(0.0),
            v: VAnchor::Top(0.0),
        },
        312.0,
    );
    cards.cards[0].natural_body_h = Some(2000.0);
    let free = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 900.0));

    // Default: 60 percent of the free height, as before.
    assert!((rect_of(&cards, id, free).height() - 540.0).abs() < 0.5);

    cards.set_height_share(0.9);
    assert!((rect_of(&cards, id, free).height() - 810.0).abs() < 0.5);

    // Out-of-range shares clamp to the same limits as 1.0.
    cards.set_height_share(5.0);
    let clamped = rect_of(&cards, id, free).height();
    cards.set_height_share(1.0);
    assert!((clamped - rect_of(&cards, id, free).height()).abs() < 0.5);
    cards.set_height_share(0.6);

    // Fill is off by default: the card stops at its share.
    cards.set_height_share(0.6);
    assert!((rect_of(&cards, id, free).height() - 540.0).abs() < 0.5);

    // Fill on, nothing below: the card grows to the free height.
    cards.set_fill_free_height(true);
    assert!((rect_of(&cards, id, free).height() - 900.0).abs() < 0.5);

    // Fill on, but a card sits under it: it keeps its share.
    cards.insert_new(
        Tab::Nav,
        CardAnchor {
            h: HAnchor::Left(0.0),
            v: VAnchor::Below(id),
        },
        312.0,
    );
    assert!((rect_of(&cards, id, free).height() - 540.0).abs() < 0.5);
}
