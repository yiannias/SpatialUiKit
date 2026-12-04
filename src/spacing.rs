//! Shared logical spacing roles for settings, forms, windows and cards.
//!
//! These values are theme independent and scale with egui's interface scale.

/// Fine alignment and icon-to-label spacing.
pub const SPACE_1: f32 = 4.0;
/// Label-to-control, row and adjacent-control spacing.
pub const SPACE_2: f32 = 8.0;
/// Compact card inset and footer vertical inset.
pub const SPACE_3: f32 = 12.0;
/// Card inset and gap between related row groups.
pub const SPACE_4: f32 = 16.0;
/// Floating-window content inset and section-to-section gap.
pub const SPACE_6: f32 = 24.0;
/// Major page-group break and window-to-window breathing room.
pub const SPACE_8: f32 = 32.0;

/// A single label and control row with no helper text.
pub const ROW_COMPACT: f32 = 32.0;
/// A row with helper text, wrapped labels or multiple controls.
pub const ROW_REGULAR: f32 = 40.0;
/// Smallest helper copy size in logical points.
pub const HELPER_TEXT_SIZE: f32 = 12.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_steps_match_the_approved_spacing_scale() {
        assert_eq!(
            [SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_6, SPACE_8],
            [4.0, 8.0, 12.0, 16.0, 24.0, 32.0]
        );
        assert_eq!((ROW_COMPACT, ROW_REGULAR), (32.0, 40.0));
        assert_eq!(HELPER_TEXT_SIZE, 12.0);
    }
}
