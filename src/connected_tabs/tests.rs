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
