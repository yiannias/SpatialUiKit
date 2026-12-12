//! The app's spacing scale, one set of numbers for every window (Chris,
//! 2026-12-11, TASK-294; design `docs/review/2026-12-11_spacing-scale`). All
//! values are logical pixels, which egui calls points: they grow with Interface
//! Scale and Text Size on their own, so nothing here multiplies by zoom.
//!
//! The six steps are a scale, not a menu: a gap or inset takes the nearest
//! step, and nothing in between. Additive: these are constants and one check,
//! and no existing caller reads them yet. The app rolls them out screen by
//! screen (Settings and Properties first).
//!
//! ```ignore
//! ui.add_space(spacing::SPACE_3); // label to control gutter
//! ```

use egui::Color32;

/// Icon to label, field to hint.
pub const SPACE_1: f32 = 4.0;
/// Label to field, control gutter, row gap.
pub const SPACE_2: f32 = 8.0;
/// Footer inset, compact card inset.
pub const SPACE_3: f32 = 12.0;
/// Card inset, gap between related row groups, dock card inset.
pub const SPACE_4: f32 = 16.0;
/// Window inner margin, section to section.
pub const SPACE_6: f32 = 24.0;
/// Major page break, window to window.
pub const SPACE_8: f32 = 32.0;

/// The six steps, smallest first.
pub const SCALE: [f32; 6] = [SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_6, SPACE_8];

/// The inset of a floating window's contents.
pub const WINDOW_INSET: f32 = SPACE_6;

/// The inset of a dock card's contents.
pub const DOCK_CARD_INSET: f32 = SPACE_4;

/// A row with one label and one control.
pub const ROW_HEIGHT_COMPACT: f32 = 32.0;

/// A row with a helper, a wrapped label, or several controls.
pub const ROW_HEIGHT_REGULAR: f32 = 40.0;

/// The height of every control that sits in a row: a number field, a dropdown,
/// a row button and a side-by-side choice (Chris, 2026-12-12, item 18). It is
/// the Properties Scale dropdown's height, 22 points (SDB
/// `drafting_scale_picker::scale_expander`). Footer buttons keep their own,
/// taller size.
pub const ROW_CONTROL_HEIGHT: f32 = 22.0;

/// The font of a row control's text: the theme's Body style, so it follows the
/// Text Size setting (Chris set Body and Button to 12 on 2026-11-09).
pub fn row_text_font(ui: &egui::Ui) -> egui::FontId {
    ui.style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .cloned()
        .unwrap_or_else(|| egui::FontId::proportional(12.0))
}

/// A row control's height for `font`: `ROW_CONTROL_HEIGHT`, or the font's text
/// height plus 4 points when text is larger, so text is never cut off (the
/// Scale dropdown's rule, SDB `drafting_scale_picker::scale_expander`). In a
/// window with its own zoom the 22 points zoom with it.
pub fn row_control_height(ui: &egui::Ui, font: &egui::FontId) -> f32 {
    let text = ui.ctx().fonts_mut(|fonts| fonts.row_height(font));
    (ROW_CONTROL_HEIGHT * crate::window_zoom::current(ui)).max(text + 4.0)
}

/// Helper text: the size of a hint under a control.
pub const HELPER_TEXT_SIZE: f32 = 12.0;

/// The least contrast helper text may have against the surface it sits on
/// (WCAG AA for normal text).
pub const HELPER_MIN_CONTRAST: f32 = 4.5;

/// Whether `text` on `surface` meets [`HELPER_MIN_CONTRAST`].
pub fn helper_text_is_readable(text: Color32, surface: Color32) -> bool {
    crate::os_style::contrast_ratio(text, surface) >= HELPER_MIN_CONTRAST
}

/// The scale step nearest to `points`, so a stray value snaps to the scale.
pub fn nearest_step(points: f32) -> f32 {
    SCALE
        .iter()
        .copied()
        .min_by(|a, b| (a - points).abs().total_cmp(&(b - points).abs()))
        .unwrap_or(SPACE_1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_the_six_steps_in_order() {
        assert_eq!(SCALE, [4.0, 8.0, 12.0, 16.0, 24.0, 32.0]);
        assert!(SCALE.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn windows_and_cards_take_their_insets_from_the_scale() {
        assert_eq!(WINDOW_INSET, 24.0);
        assert_eq!(DOCK_CARD_INSET, 16.0);
        assert!(SCALE.contains(&WINDOW_INSET) && SCALE.contains(&DOCK_CARD_INSET));
    }

    #[test]
    fn rows_are_32_compact_and_40_regular() {
        assert_eq!(ROW_HEIGHT_COMPACT, 32.0);
        assert_eq!(ROW_HEIGHT_REGULAR, 40.0);
    }

    #[test]
    fn helper_text_is_12_points_at_four_and_a_half_to_one() {
        assert_eq!(HELPER_TEXT_SIZE, 12.0);
        assert_eq!(HELPER_MIN_CONTRAST, 4.5);
        let white = Color32::WHITE;
        // Black on white is 21:1.
        assert!(helper_text_is_readable(Color32::BLACK, white));
        // Mid grey (#777) on white is about 4.48:1: just short.
        assert!(!helper_text_is_readable(Color32::from_gray(0x77), white));
        // #767676 on white is about 4.54:1: just enough.
        assert!(helper_text_is_readable(Color32::from_gray(0x76), white));
    }

    #[test]
    fn the_control_height_is_the_scale_dropdown_height() {
        // Properties' Scale dropdown (SDB `drafting_scale_picker::scale_expander`,
        // HEIGHT 22 pt) is the height every row control takes (Chris, 2026-12-12).
        assert_eq!(ROW_CONTROL_HEIGHT, 22.0);
        assert!(ROW_CONTROL_HEIGHT < ROW_HEIGHT_COMPACT);
    }

    #[test]
    fn a_stray_value_snaps_to_the_nearest_step() {
        assert_eq!(nearest_step(10.0), 8.0);
        assert_eq!(nearest_step(14.0), 12.0);
        assert_eq!(nearest_step(21.0), 24.0);
        assert_eq!(nearest_step(100.0), 32.0);
        assert_eq!(nearest_step(0.0), 4.0);
    }
}
