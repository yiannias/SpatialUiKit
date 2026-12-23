//! The one look for every floating surface: the ribbon pods, the dock cards,
//! the Command & Status Panel and the box beside the cursor.
//!
//! The values live here once, and every surface reads them. Nothing writes
//! its own number. The kit's `theme::paint_edge` draws the edge, and the
//! ribbon's `FRAME_RADIUS` is the shared corner.

/// The colours and edge widths a floating surface takes from its theme. The
/// host fills this in from its own palette; the kit has no default set, so a
/// surface can never pick up a number from here by accident.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingColors {
    /// The drop shadow's colour.
    pub card_shadow: egui::Color32,
    /// Width of the border drawn inside the edge.
    pub border_width: f32,
    /// Colour of the border drawn inside the edge.
    pub border: egui::Color32,
    /// Width of the dark rim drawn just outside the edge. Zero in a theme
    /// with no rim.
    pub rim_width: f32,
    /// Colour of the rim. Transparent in a theme with no rim.
    pub rim_color: egui::Color32,
}

/// The corner radius every floating surface shares: the ribbon's own frame
/// radius, which the cards and the Command & Status Panel also round to.
pub fn radius() -> f32 {
    crate::ribbon::FRAME_RADIUS
}

/// [`radius`] as egui's corner type, for painting.
pub fn corner_radius() -> egui::CornerRadius {
    egui::CornerRadius::same(radius().round().clamp(0.0, 255.0) as u8)
}

/// The one drop shadow under a floating surface.
pub fn shadow(colors: &FloatingColors) -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: colors.card_shadow,
    }
}

/// The alpha of a floating surface's fill at the card translucency setting
/// (0 = solid, 1 = fully see-through). The cards and the pods share this curve.
pub fn fill_alpha(translucency: f32) -> u8 {
    ((1.0 - translucency.clamp(0.0, 1.0)) * 255.0).round() as u8
}

/// `surface` made see-through by the card translucency setting.
///
/// The surface is opaque (every floating surface's fill is), so scaling its
/// colour and alpha together gives the same premultiplied colour as
/// `from_rgba_unmultiplied`. Scaling keeps this file free of literal colours.
pub fn fill(surface: egui::Color32, translucency: f32) -> egui::Color32 {
    surface.gamma_multiply(f32::from(fill_alpha(translucency)) / 255.0)
}

/// The edge every floating surface draws: the theme's hairline.
pub fn edge_stroke(colors: &FloatingColors) -> egui::Stroke {
    egui::Stroke::new(colors.border_width, colors.border)
}

/// The dark rim just outside the edge, and nothing inside. For a surface whose
/// hairline egui's own frame already draws.
pub fn paint_rim(painter: &egui::Painter, rect: egui::Rect, colors: &FloatingColors) {
    crate::theme::paint_edge(
        painter,
        rect,
        radius(),
        (0.0, egui::Color32::TRANSPARENT),
        (colors.rim_width, colors.rim_color),
    );
}

/// Width of a card's hairline: the theme's border, but never under 2 points.
/// Cards have always drawn at least that wide.
pub fn card_hairline_width(colors: &FloatingColors) -> f32 {
    colors.border_width.max(2.0)
}

/// The whole edge: the hairline inside and the rim outside, as one call.
pub fn paint_edge(painter: &egui::Painter, rect: egui::Rect, colors: &FloatingColors) {
    crate::theme::paint_edge(
        painter,
        rect,
        radius(),
        (card_hairline_width(colors), colors.border),
        (colors.rim_width, colors.rim_color),
    );
}

/// The pods that hang over a docked panel (any of `panels`). A panel's text
/// is not part of the canvas the blur covers, so it would show through a
/// see-through pod fill. Those pods go opaque instead.
pub fn pods_over_panels(pods: &[egui::Rect], panels: &[egui::Rect]) -> Vec<egui::Rect> {
    pods.iter()
        .copied()
        .filter(|pod| panels.iter().any(|panel| panel.intersects(*pod)))
        .collect()
}

/// Paints an opaque `surface` card under every pod in `pods` that overlaps a
/// panel. Call it before the pods paint, so their see-through fill lands on
/// `surface` and reads as one solid colour. `row_h` gives the pod corner
/// radius, by the ribbon's own rule.
pub fn paint_solid_under_pods_over_panels(
    painter: &egui::Painter,
    pods: &[egui::Rect],
    panels: &[egui::Rect],
    row_h: f32,
    surface: egui::Color32,
) {
    let radius = crate::ribbon::pod_corner_radius(row_h).round() as u8;
    for rect in pods_over_panels(pods, panels) {
        painter.rect_filled(rect, egui::CornerRadius::same(radius), fill(surface, 0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test values for the floating colours. The kit has no theme token for
    /// the rim or the hairline, so the tests set their own.
    fn colors() -> FloatingColors {
        FloatingColors {
            card_shadow: egui::Color32::from_black_alpha(77),
            border_width: 1.0,
            border: egui::Color32::from_gray(90),
            rim_width: 1.0,
            rim_color: egui::Color32::from_black_alpha(200),
        }
    }

    /// The card translucency curve, at its ends and the two values the cards'
    /// own test names.
    #[test]
    fn the_fill_alpha_is_one_curve() {
        assert_eq!(fill_alpha(0.0), 255);
        assert_eq!(fill_alpha(0.15), 217);
        assert_eq!(fill_alpha(0.28), 184);
        assert_eq!(fill_alpha(1.0), 0);
        assert_eq!(fill_alpha(-1.0), 255);
        assert_eq!(fill_alpha(2.0), 0);
        let surface = egui::Color32::from_rgb(20, 21, 24);
        assert_eq!(fill(surface, 0.0), surface);
        assert_eq!(
            fill(surface, 1.0),
            egui::Color32::from_rgba_unmultiplied(20, 21, 24, 0)
        );
    }

    /// Radius and shadow are the card's and the pod's values, in one place.
    #[test]
    fn every_surface_shares_one_radius_and_shadow() {
        let chrome = colors();
        assert_eq!(radius(), crate::ribbon::FRAME_RADIUS);
        assert_eq!(corner_radius(), egui::CornerRadius::same(8));
        let shadow = shadow(&chrome);
        assert_eq!(shadow.offset, [0, 6]);
        assert_eq!(shadow.blur, 16);
        assert_eq!(shadow.spread, 0);
        assert_eq!(shadow.color, chrome.card_shadow);
        assert_eq!(
            edge_stroke(&chrome),
            egui::Stroke::new(chrome.border_width, chrome.border)
        );
    }

    /// Only a pod that touches a docked panel is picked for the solid backing;
    /// the rest keep the see-through look over the drawing.
    #[test]
    fn only_pods_touching_a_panel_are_picked() {
        let rect =
            |x0: f32, x1: f32| egui::Rect::from_min_max(egui::pos2(x0, 0.0), egui::pos2(x1, 60.0));
        let pods = [rect(0.0, 100.0), rect(110.0, 200.0), rect(210.0, 300.0)];
        let panel = [egui::Rect::from_min_max(
            egui::pos2(190.0, 20.0),
            egui::pos2(400.0, 500.0),
        )];
        assert_eq!(pods_over_panels(&pods, &panel), vec![pods[1], pods[2]]);
        assert!(pods_over_panels(&pods, &[]).is_empty());
    }

    /// The card's hairline stays at least 2 points, even when the theme's own
    /// border is thinner.
    #[test]
    fn the_card_hairline_is_at_least_two_points() {
        let chrome = colors();
        assert!(
            chrome.border_width < 2.0,
            "the test border is thinner than 2; this test would prove nothing"
        );
        assert_eq!(card_hairline_width(&chrome), 2.0);
        fn walk(shape: &egui::Shape, border: egui::Color32, widths: &mut Vec<f32>) {
            match shape {
                egui::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| walk(shape, border, widths));
                }
                egui::Shape::Rect(rect) if rect.stroke.color == border => {
                    widths.push(rect.stroke.width);
                }
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        let mut widths = Vec::new();
        let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
            paint_edge(
                ui.painter(),
                egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(120.0, 80.0)),
                &chrome,
            );
        });
        for clipped in &frame.shapes {
            walk(&clipped.shape, chrome.border, &mut widths);
        }
        frame.textures_delta.clear();
        assert_eq!(widths, vec![2.0], "the card hairline is drawn at 2 points");
    }
}
