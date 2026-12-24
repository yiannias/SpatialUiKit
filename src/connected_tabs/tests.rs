use super::*;
use egui::{Pos2, RawInput, Rect, Vec2};

fn rect(left: f32, right: f32) -> Rect {
    Rect::from_min_max(Pos2::new(left, 0.0), Pos2::new(right, 20.0))
}

#[test]
fn a_tab_inside_the_pane_needs_no_scroll() {
    assert_eq!(
        dock_tab_reveal_delta(rect(10.0, 40.0), rect(0.0, 100.0)),
        0.0
    );
}

#[test]
fn a_tab_past_the_right_edge_scrolls_its_right_side_into_view() {
    assert_eq!(
        dock_tab_reveal_delta(rect(80.0, 130.0), rect(0.0, 100.0)),
        -30.0
    );
}

#[test]
fn a_tab_past_the_left_edge_scrolls_its_left_side_into_view() {
    assert_eq!(
        dock_tab_reveal_delta(rect(-25.0, 10.0), rect(0.0, 100.0)),
        25.0
    );
}

#[test]
fn a_tab_wider_than_the_pane_aligns_to_the_left() {
    assert_eq!(
        dock_tab_reveal_delta(rect(20.0, 220.0), rect(10.0, 110.0)),
        -10.0
    );
}

#[test]
fn the_pane_radius_is_the_ribbon_radius_less_the_content_inset() {
    assert_eq!(DOCK_CONTENT_INSET, 4.0);
    assert_eq!(
        PANE_RADIUS,
        crate::ribbon::FRAME_RADIUS - DOCK_CONTENT_INSET
    );
    assert_eq!(PANE_BORDER, 2.0);
}

#[test]
fn only_the_upper_tab_corners_round() {
    assert_eq!(TAB_CORNER_RADIUS.nw, PANE_RADIUS as u8);
    assert_eq!(TAB_CORNER_RADIUS.ne, PANE_RADIUS as u8);
    assert_eq!(TAB_CORNER_RADIUS.sw, 0);
    assert_eq!(TAB_CORNER_RADIUS.se, 0);
}

#[test]
fn the_connected_style_is_square_flat_and_joined() {
    let surface = egui::Color32::from_rgb(40, 44, 52);
    let mut style = egui_dock::Style::from_egui(&egui::Style::default());
    apply_connected_tab_style(&mut style, surface);
    assert_eq!(style.tab_bar.height, crate::spacing::ROW_HEIGHT_COMPACT);
    assert_eq!(style.tab_bar.corner_radius, egui::CornerRadius::ZERO);
    assert_eq!(style.tab.tab_body.corner_radius, egui::CornerRadius::ZERO);
    assert_eq!(style.tab.active.corner_radius, TAB_CORNER_RADIUS);
    assert_eq!(style.tab.inactive.corner_radius, TAB_CORNER_RADIUS);
    assert_eq!(style.tab.active.bg_fill, surface);
    assert_eq!(style.tab.tab_body.bg_fill, surface);
    assert!(!style.tab.hline_below_active_tab_name);
    assert!(!style.tab_bar.show_scroll_bar_on_overflow);
    assert_eq!(style.tab.active.outline_color, egui::Color32::TRANSPARENT);
    assert_eq!(style.tab.focused.outline_color, egui::Color32::TRANSPARENT);
    assert_eq!(style.tab.spacing, 0.0);
    assert_eq!(style.buttons.close_tab_color, egui::Color32::TRANSPARENT);
}

#[test]
fn unselected_tabs_sit_on_a_darker_bar_than_the_surface() {
    let surface = egui::Color32::from_rgb(240, 240, 240);
    let mut style = egui_dock::Style::from_egui(&egui::Style::default());
    apply_connected_tab_style(&mut style, surface);
    let bar = style.tab.inactive.bg_fill;
    assert!(
        bar.r() < surface.r(),
        "bar {bar:?} not darker than {surface:?}"
    );
    assert_eq!(style.tab_bar.bg_fill, egui::Color32::TRANSPARENT);
}

struct Labels;

impl egui_dock::TabViewer for Labels {
    type Tab = u8;

    fn title(&mut self, tab: &mut u8) -> egui::WidgetText {
        format!("Tab {tab}").into()
    }

    fn id(&mut self, tab: &mut u8) -> egui::Id {
        egui::Id::unique(("spatial_ui_kit.connected_tabs.test_tab", *tab))
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut u8) {
        ui.label(format!("Body {tab}"));
    }
}

#[test]
fn a_connected_dock_draws_its_tabs_and_pane_over_two_frames() {
    let ctx = egui::Context::default();
    let mut tabs = egui_dock::DockState::new(vec![1u8, 2u8]);
    let surface = egui::Color32::from_rgb(40, 44, 52);
    let mut shapes = 0;
    for _ in 0..2 {
        let out = crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                show_connected_dock_tabs(
                    ui,
                    &mut tabs,
                    egui::Id::unique("spatial_ui_kit.connected_tabs.test"),
                    &mut Labels,
                    surface,
                );
            },
        ));
        shapes = out.shapes.len();
    }
    assert!(shapes > 0, "the dock drew nothing");
    assert_eq!(tabs.main_surface().num_tabs(), 2);
}

// ---- Styled variant (new) ------------------------------------------------

fn text_width(s: &str) -> f32 {
    s.chars().count() as f32 * 10.0
}

#[test]
fn a_name_that_fits_is_not_cut() {
    assert_eq!(
        cut_tab_name("Plan", " A-102", 200.0, text_width),
        "Plan A-102"
    );
}

#[test]
fn a_cut_name_keeps_its_ellipsis_and_its_whole_suffix() {
    let shown = cut_tab_name("Library-Permit-Set", ": A-102", 120.0, text_width);
    assert!(shown.ends_with(": A-102"), "suffix lost: {shown}");
    assert!(shown.contains('\u{2026}'), "no ellipsis: {shown}");
    assert!(text_width(&shown) <= 120.0, "too wide: {shown}");
}

#[test]
fn a_suffix_alone_is_never_cut_below_its_width() {
    let shown = cut_tab_name("X", ": A-102-EXTRA-LONG", 60.0, text_width);
    assert!(shown.ends_with(": A-102-EXTRA-LONG"), "suffix cut: {shown}");
}

#[test]
fn the_default_style_is_today_s_look() {
    let style = ConnectedTabsStyle::default();
    assert!(!style.allow_splits);
    assert_eq!(style.active_outline, None);
    assert_eq!(style.corner_radius, PANE_RADIUS);
    assert!(!style.frame_lone_tab_when_split);
    assert_eq!(style.widest_tab, None);
}

#[test]
fn without_an_outer_card_the_radius_is_eight() {
    assert_eq!(
        ConnectedTabsStyle::default().without_outer_card().corner_radius,
        crate::ribbon::FRAME_RADIUS
    );
    assert_eq!(crate::ribbon::FRAME_RADIUS, 8.0);
}

#[test]
fn the_widest_tab_is_212_points() {
    assert_eq!(WIDEST_TAB_WIDTH, 212.0);
}

#[test]
fn the_active_view_takes_the_outline_colour_and_width_only_when_split() {
    let edge = egui::Color32::from_rgb(10, 20, 30);
    let green = egui::Stroke::new(3.0, egui::Color32::from_rgb(1, 2, 3));
    let frame = PaneFrame {
        radius: PANE_RADIUS,
        active_stroke: Some(green),
        frame_lone: false,
        pane: None,
    };
    assert_eq!(pane_stroke(true, true, edge, &frame), green);
    assert_eq!(pane_stroke(false, true, edge, &frame).color, edge);
    // One view: no green, there is nothing to tell apart.
    assert_eq!(pane_stroke(true, false, edge, &frame).color, edge);
    assert_eq!(pane_stroke(true, true, edge, &PaneFrame { active_stroke: None, ..frame }).width, PANE_BORDER);
}

#[test]
fn a_lone_tab_is_framed_only_when_the_window_is_split_and_asked() {
    assert!(!frames_leaf(1, 1, false));
    assert!(!frames_leaf(1, 2, false));
    assert!(frames_leaf(1, 2, true));
    assert!(!frames_leaf(1, 1, true));
    assert!(frames_leaf(2, 1, false));
}

#[test]
fn a_split_styled_dock_with_names_pictures_and_menu_rows_draws() {
    struct Named;
    impl ConnectedTabsContent<u8> for Named {
        fn tab_name(&self, tab: u8) -> Option<TabName> {
            Some(TabName::new(format!("A very long sheet name {tab}"), format!(": A-{tab}")))
        }
        fn picture_width(&self, _tab: u8) -> f32 {
            16.0
        }
        fn menu_rows(&self, _tab: u8) -> Option<Vec<String>> {
            Some(vec!["Second View Beside This".into(), "Close".into()])
        }
    }
    let ctx = egui::Context::default();
    let mut tabs = egui_dock::DockState::new(vec![1u8, 2u8]);
    tabs.main_surface_mut().split_right(egui_dock::NodeIndex::root(), 0.5, vec![3u8]);
    let style = ConnectedTabsStyle::default()
        .allow_splits(true)
        .active_outline(egui::Stroke::new(2.0, egui::Color32::from_rgb(1, 2, 3)))
        .widest_tab(WIDEST_TAB_WIDTH)
        .frame_lone_tab_when_split()
        .without_outer_card();
    let mut shapes = 0;
    for _ in 0..2 {
        let out = crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                show_connected_dock_tabs_styled(
                    ui,
                    &mut tabs,
                    egui::Id::unique("spatial_ui_kit.connected_tabs.styled_test"),
                    &mut Labels,
                    egui::Color32::from_rgb(40, 44, 52),
                    &style,
                    &mut Named,
                );
            },
        ));
        shapes = out.shapes.len();
    }
    assert!(shapes > 0);
    assert_eq!(tabs.main_surface().num_tabs(), 3);
}

#[test]
fn the_picture_sits_left_of_the_close_x_slot() {
    let tab = Rect::from_min_max(Pos2::new(100.0, 0.0), Pos2::new(260.0, 32.0));
    let slot = picture_slot(tab, 16.0, 10.0);
    assert_eq!(slot.width(), 16.0);
    // The X's 18 point slot at the right stays free.
    assert!(slot.right() <= tab.right() - 18.0 + 0.5, "picture under the X: {slot:?}");
    assert!(slot.right() >= tab.right() - 18.0 - 0.5, "gap too wide: {slot:?}");
}

#[test]
fn the_widest_cap_counts_the_picture_and_the_close_room() {
    let shown = fit_title_budget_check();
    assert!(shown <= WIDEST_TAB_WIDTH, "tab {shown} wider than 212");
}

#[test]
fn the_cap_applies_only_when_widest_tab_is_set() {
    assert_eq!(ConnectedTabsStyle::default().widest_tab, None);
    let long = "A name much longer than the widest tab allows, on and on";
    assert_eq!(cut_tab_name(long, "", 10_000.0, text_width), long);
}

/// The widest-tab check: a long name with a picture and the close room, cut to
/// the cap. Returns the width the tab would be (text, padding, picture, close room).
fn fit_title_budget_check() -> f32 {
    let (pic, close) = (16.0, 10.0);
    let budget = title_budget(WIDEST_TAB_WIDTH, pic, close);
    let body = cut_tab_name("Library-Permit-Set-Very-Long-Name", ": A-102", budget, text_width);
    text_width(&body) + pic + close + TAB_TEXT_PADDING
}

// ---- One dock per pane (the app does its own splitting) ------------------

const PANE_TEST_OUTLINE: egui::Color32 = egui::Color32::from_rgb(1, 2, 3);

/// Renders one lone-tab dock as a pane and returns the stroked paths it drew
/// as (width, colour) pairs, from the second frame.
fn pane_strokes(pane: PaneState, style: &ConnectedTabsStyle) -> Vec<(f32, egui::Color32)> {
    let ctx = egui::Context::default();
    let mut tabs = egui_dock::DockState::new(vec![1u8]);
    let mut strokes = Vec::new();
    for _ in 0..2 {
        let out = crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                show_connected_dock_tabs_in_pane(
                    ui,
                    &mut tabs,
                    egui::Id::unique("spatial_ui_kit.connected_tabs.pane_test"),
                    &mut Labels,
                    egui::Color32::from_rgb(40, 44, 52),
                    style,
                    pane,
                    &mut (),
                );
            },
        ));
        strokes = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Path(path) if path.points.len() > 10 => match path.stroke.color {
                    egui::epaint::ColorMode::Solid(color) => Some((path.stroke.width, color)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
    }
    strokes
}

fn pane_style() -> ConnectedTabsStyle {
    ConnectedTabsStyle::default()
        .active_outline(egui::Stroke::new(3.0, PANE_TEST_OUTLINE))
        .frame_lone_tab_when_split()
}

#[test]
fn a_split_active_pane_draws_the_outline_and_the_lone_tab_frame() {
    // The frame and the outline are one path: the active view's stroke replaces
    // the frame's edge stroke, so there is exactly one framed pane, in the outline.
    let strokes = pane_strokes(PaneState { split: true, active: true }, &pane_style());
    assert_eq!(strokes, vec![(3.0, PANE_TEST_OUTLINE)], "frame or outline missing");
}

#[test]
fn a_split_inactive_pane_draws_the_frame_without_the_outline() {
    let strokes = pane_strokes(PaneState { split: true, active: false }, &pane_style());
    assert!(!strokes.iter().any(|&(_, c)| c == PANE_TEST_OUTLINE), "outline: {strokes:?}");
    assert!(
        strokes.iter().any(|&(w, c)| w == PANE_BORDER && c != PANE_TEST_OUTLINE),
        "no lone-tab frame: {strokes:?}"
    );
}

#[test]
fn an_unsplit_pane_draws_neither_the_outline_nor_the_frame() {
    for active in [true, false] {
        let strokes = pane_strokes(PaneState { split: false, active }, &pane_style());
        assert!(!strokes.iter().any(|&(_, c)| c == PANE_TEST_OUTLINE), "outline: {strokes:?}");
        assert!(
            !strokes.iter().any(|&(w, c)| w == PANE_BORDER && c != PANE_TEST_OUTLINE),
            "frame: {strokes:?}"
        );
    }
}

#[test]
fn a_cut_name_never_ends_in_a_separator_before_the_ellipsis() {
    // Cut right after a hyphen: the hyphen goes too.
    let shown = cut_tab_name("Library-Furniture-and-Equipment", ": F-101", 300.0, text_width);
    assert_eq!(shown, "Library-Furniture-and\u{2026}: F-101");
    // Underscores and spaces go as well.
    let shown = cut_tab_name("Plan_Set ", ": A-1", 80.0, text_width);
    assert!(!shown.contains("_\u{2026}") && !shown.contains(" \u{2026}"), "{shown}");
}

#[test]
fn the_drag_ghost_edge_is_a_shade_of_its_fill() {
    let fill = egui::Color32::from_rgb(40, 44, 52);
    assert_eq!(tab_edge_color(fill, 0.0), fill);
    assert_ne!(tab_edge_color(fill, 0.2), fill);
}

#[test]
fn the_new_settings_are_off_by_default() {
    let style = ConnectedTabsStyle::default();
    assert!(!style.touching_tabs);
    assert!(!style.reserve_close_room);
}

#[test]
fn the_new_builders_turn_their_settings_on() {
    let style = ConnectedTabsStyle::default()
        .touching_tabs()
        .reserve_close_room();
    assert!(style.touching_tabs);
    assert!(style.reserve_close_room);
}

#[test]
fn touching_tabs_square_every_tab_top() {
    let mut dock_style = egui_dock::Style::from_egui(&egui::Style::default());
    apply_connected_tab_style(&mut dock_style, egui::Color32::from_rgb(40, 44, 52));
    square_tab_tops(&mut dock_style);
    for state in [
        &dock_style.tab.active,
        &dock_style.tab.inactive,
        &dock_style.tab.hovered,
    ] {
        assert_eq!(state.corner_radius.nw, 0);
        assert_eq!(state.corner_radius.ne, 0);
    }
}

#[test]
fn reserve_close_room_reserves_room_without_a_picture() {
    assert!(reserves_close_room(0.0, true));
    assert!(reserves_close_room(20.0, false));
    assert!(!reserves_close_room(0.0, false));
}

#[test]
fn the_close_x_moves_three_points_left_only_when_reserved() {
    assert_eq!(close_x_shift(true), 3.0);
    assert_eq!(close_x_shift(false), 0.0);
}
