//! A small outlined tag for markers such as Layer, CTB, Own, Renamed,
//! Collision and Reserved. Outline only, no fill: the text and a 1 point
//! rounded line share one colour, the outline at 60% so it stays quiet.

use egui::{Color32, CornerRadius, FontId, Response, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2};

/// The colour family of a tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagKind {
    /// A neutral marker: the weak text colour.
    Plain,
    /// A marker that names something the user chose: the selection colour.
    Accent,
    /// A marker that needs attention: the theme's attention colour.
    Warn,
}

const CORNER_RADIUS: u8 = 4;
const PAD_X: f32 = 6.0;
const PAD_Y: f32 = 1.0;
const OUTLINE_ALPHA: f32 = 0.6;

/// The colour of a tag of `kind` in `ui`.
fn kind_color(ui: &Ui, kind: TagKind) -> Color32 {
    match kind {
        TagKind::Plain => ui.visuals().weak_text_color(),
        TagKind::Accent => ui.visuals().selection.stroke.color,
        TagKind::Warn => crate::interface_tokens::theme_colors(ui)
            .map_or(ui.visuals().warn_fg_color, |c| c.attention),
    }
}

fn tag_font(ui: &Ui) -> FontId {
    TextStyle::Small.resolve(ui.style())
}

/// The width a [`small_tag`] with `text` will take in `ui`.
pub fn small_tag_width(ui: &Ui, text: &str) -> f32 {
    let font = tag_font(ui);
    let text_width = ui.painter().layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER).size().x;
    text_width + 2.0 * PAD_X
}

/// Paints a small outlined tag reading `text` in the colour of `kind`.
pub fn small_tag(ui: &mut Ui, text: &str, kind: TagKind) -> Response {
    let color = kind_color(ui, kind);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), tag_font(ui), color);
    let size = Vec2::new(galley.size().x + 2.0 * PAD_X, galley.size().y + 2.0 * PAD_Y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(CORNER_RADIUS),
        Stroke::new(1.0, color.gamma_multiply(OUTLINE_ALPHA)),
        StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.min + Vec2::new(PAD_X, PAD_Y), galley, color);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Shape;

    fn ui_run<R>(f: impl FnMut(&mut Ui) -> R) -> R
    where
        R: Default,
    {
        let ctx = egui::Context::default();
        let mut f = f;
        let mut out = R::default();
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                out = f(ui);
            })
            .drop_without_applying_deltas();
        }
        out
    }

    /// The width helper matches the width the tag really takes.
    #[test]
    fn the_width_helper_equals_the_response_width() {
        let (helper, actual) = ui_run(|ui| {
            let width = small_tag_width(ui, "Layer");
            let response = small_tag(ui, "Layer", TagKind::Plain);
            (width, response.rect.width())
        });
        assert!((helper - actual).abs() < 0.01, "helper {helper} vs {actual}");
    }

    /// Only the outline is drawn: one rect stroke, 1 point wide, no fill.
    #[test]
    fn a_tag_paints_exactly_one_outline_and_no_fill() {
        let ctx = egui::Context::default();
        let out = crate::layout_output(ctx.run_ui(egui::RawInput::default(), |ui| {
            small_tag(ui, "CTB", TagKind::Accent);
        }));
        let rects: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) => Some(r.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(rects.len(), 1, "{rects:?}");
        assert_eq!(rects[0].stroke.width, 1.0);
        assert_eq!(rects[0].fill, Color32::TRANSPARENT);
    }

    /// The three kinds draw three different outline colours under default visuals.
    #[test]
    fn plain_accent_and_warn_use_different_colours() {
        let stroke_of = |kind: TagKind| {
            let ctx = egui::Context::default();
            let out = crate::layout_output(ctx.run_ui(egui::RawInput::default(), |ui| {
                small_tag(ui, "Own", kind);
            }));
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Rect(r) => Some(r.stroke.color),
                    _ => None,
                })
                .expect("an outline was painted")
        };
        let plain = stroke_of(TagKind::Plain);
        let accent = stroke_of(TagKind::Accent);
        let warn = stroke_of(TagKind::Warn);
        assert_ne!(plain, accent);
        assert_ne!(plain, warn);
        assert_ne!(accent, warn);
    }

    /// Empty text still gives a tag with a real height.
    #[test]
    fn empty_text_still_has_height() {
        let size = ui_run(|ui| small_tag(ui, "", TagKind::Plain).rect.size());
        assert!(size.y > 0.0, "{size:?}");
    }
}
