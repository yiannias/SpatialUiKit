//! The gray of a value that follows its category or style (Properties study,
//! "How a Row Says Where Its Value Comes From"). It is the theme's muted text
//! color, raised toward the full text color until it reads at least
//! [`FOLLOWED_CONTRAST`] to 1 on the fill under it. Never a new color in a
//! panel: a control takes it from its `followed` option.

use egui::{Color32, Response, Sense, Ui, Vec2};

use crate::os_style::contrast_ratio;
use crate::{spacing, text_centre, theme};

/// The least contrast, against the field's own fill, a followed value keeps.
pub const FOLLOWED_CONTRAST: f32 = 4.5;

/// Points between a switch and the gray words after it, at 100% text.
pub const WORDS_AFTER_SWITCH: f32 = 8.0;

/// The theme's muted text color, which the built-in Light theme (it publishes
/// no interface colors) takes from its own weak text.
fn muted(ui: &Ui) -> Color32 {
    crate::interface_tokens::theme_colors(ui)
        .map_or_else(|| ui.visuals().weak_text_color(), |c| c.text_muted)
}

/// The theme's full text color.
fn strong(ui: &Ui) -> Color32 {
    crate::interface_tokens::theme_colors(ui)
        .map_or_else(|| ui.visuals().text_color(), |c| c.text_strong)
}

/// An opaque version of `c` over `under`.
fn over(c: Color32, under: Color32) -> Color32 {
    if c.a() == 255 {
        c
    } else {
        under.lerp_to_gamma(c.to_opaque(), f32::from(c.a()) / 255.0)
    }
}

/// The gray for a followed value on `fill`.
pub fn followed_ink(ui: &Ui, fill: Color32) -> Color32 {
    followed_ink_over(ui, &[fill])
}

/// The gray for a followed value that sits on any of `fills` (a closed
/// dropdown at rest, hovered, and open): it reads on every one.
pub fn followed_ink_over(ui: &Ui, fills: &[Color32]) -> Color32 {
    let backdrop = ui.visuals().panel_fill;
    let fills: Vec<Color32> = fills.iter().map(|f| over(*f, backdrop)).collect();
    // A theme's muted color may be translucent (the built-in Light's weak
    // text is): settle it on the first fill, so the gray is one opaque color.
    let base = over(muted(ui), fills.first().copied().unwrap_or(backdrop));
    let full = over(strong(ui), base);
    let worst = |ink: Color32| {
        fills
            .iter()
            .map(|f| contrast_ratio(ink, *f))
            .fold(f32::INFINITY, f32::min)
    };
    if worst(base) >= FOLLOWED_CONTRAST {
        return base;
    }
    // The least raise that reads: 0 to 1 toward the full text color, 1/255 a step.
    for step in 1..=255 {
        let ink = base.lerp_to_gamma(full, step as f32 / 255.0);
        if worst(ink) >= FOLLOWED_CONTRAST {
            return ink;
        }
    }
    // The theme's own text is too faint on some fill (the built-in Light's
    // text is gray 80): go on toward black or white, whichever is farther.
    let extreme = if crate::os_style::relative_luminance(full) < 0.5 {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    for step in 1..=255 {
        let ink = full.lerp_to_gamma(extreme, step as f32 / 255.0);
        if worst(ink) >= FOLLOWED_CONTRAST {
            return ink;
        }
    }
    extreme
}

/// The words "By category" or "By style", in followed gray, right beside a
/// switch (a switch can't turn gray): 8 points after it, in the row's
/// left-to-right layout, centred by the lowercase middle. `on` is the fill
/// the words sit on, the panel's. They go when the value is set.
pub fn followed_words(ui: &mut Ui, text: &str, on: Color32) -> Response {
    let s = theme::current_text_scale(ui);
    ui.add_space(WORDS_AFTER_SWITCH * s);
    let font = spacing::row_text_font(ui);
    let ink = followed_ink(ui, on);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), ink);
    let height = spacing::row_control_height(ui, &font);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(galley.size().x, height), Sense::hover());
    let top = text_centre::line_top_for_lowercase_middle(ui, &font, rect.center().y);
    ui.painter()
        .galley(egui::pos2(rect.left(), top), galley, ink);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dropdown::{ControlSample, Dropdown, DropdownStyle};
    use crate::interface_tokens::InterfaceColors;
    use crate::value_field::{NumberField, ValueField};
    use egui::{Context, FullOutput, RawInput, Shape};

    /// The built-in Dark, the built-in Light (which publishes no interface
    /// colors), and a light theme file whose muted gray is too pale.
    fn themes() -> Vec<(&'static str, Context)> {
        let dark = Context::default();
        dark.set_visuals(egui::Visuals::dark());
        let light = Context::default();
        light.set_visuals(egui::Visuals::light());
        let pale = Context::default();
        pale.set_visuals(egui::Visuals::light());
        let mut colors = InterfaceColors::DARK;
        colors.field = Color32::from_rgb(0xFA, 0xFA, 0xFB);
        colors.well = Color32::from_rgb(0xF0, 0xF0, 0xF2);
        colors.well_hover = Color32::from_rgb(0xE6, 0xE6, 0xEA);
        colors.text = Color32::from_rgb(0x20, 0x20, 0x24);
        colors.text_strong = Color32::from_rgb(0x10, 0x10, 0x14);
        colors.text_muted = Color32::from_rgb(0x9A, 0x9B, 0xA3);
        crate::interface_tokens::set_interface_colors(&pale, Some(colors));
        vec![("dark", dark), ("light", light), ("pale light file", pale)]
    }

    fn run(ctx: &Context, mut body: impl FnMut(&mut Ui)) -> FullOutput {
        for _ in 0..2 {
            ctx.run_ui(RawInput::default(), |ui| body(ui))
                .drop_without_applying_deltas();
        }
        crate::layout_output(ctx.run_ui(RawInput::default(), |ui| body(ui)))
    }

    /// The color the text `word` is painted in.
    fn ink_of(out: &FullOutput, word: &str) -> Color32 {
        out.shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == word => {
                    let c = t.galley.job.sections[0].format.color;
                    Some(if c == Color32::PLACEHOLDER {
                        t.fallback_color
                    } else {
                        c
                    })
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{word} is painted"))
    }

    fn muted_of(ctx: &Context) -> Color32 {
        let mut c = Color32::BLACK;
        ctx.run_ui(RawInput::default(), |ui| c = muted(ui))
            .drop_without_applying_deltas();
        c
    }

    #[test]
    fn a_followed_number_reads_at_4_5_to_1_on_the_fields_own_fill() {
        let mut raised = false;
        for (name, ctx) in themes() {
            let mut fill = Color32::BLACK;
            let mut value = 0.25;
            let out = run(&ctx, |ui| {
                fill = crate::sketch::field_fill(ui);
                NumberField::new(&mut value, 0.0..=9.0)
                    .decimals(2)
                    .followed(true)
                    .show(ui);
            });
            let ink = ink_of(&out, "0.25");
            let ratio = contrast_ratio(ink, fill);
            assert!(
                ratio >= FOLLOWED_CONTRAST,
                "{name}: {ink:?} on {fill:?} is {ratio}"
            );
            raised |= ink != muted_of(&ctx);
        }
        assert!(raised, "some theme's muted gray needed raising");
    }

    #[test]
    fn a_followed_text_field_reads_at_4_5_to_1_and_an_own_value_stays_full() {
        for (name, ctx) in themes() {
            let mut fill = Color32::BLACK;
            let mut full = String::from("Own");
            let mut text = String::from("<>");
            let out = run(&ctx, |ui| {
                fill = crate::sketch::field_fill(ui);
                ValueField::singleline(&mut text).followed(true).show(ui);
                ValueField::singleline(&mut full).show(ui);
            });
            let ratio = contrast_ratio(ink_of(&out, "<>"), fill);
            assert!(ratio >= FOLLOWED_CONTRAST, "{name}: {ratio}");
            assert!(
                contrast_ratio(ink_of(&out, "Own"), fill) > ratio,
                "{name}: a set value is full text color: {:?} vs {:?} on {fill:?}",
                ink_of(&out, "Own"),
                ink_of(&out, "<>")
            );
        }
    }

    #[test]
    fn a_followed_dropdown_reads_at_4_5_to_1_at_rest_hovered_and_open_with_or_without_a_swatch() {
        for (name, ctx) in themes() {
            let mut style = None;
            let mut panel = Color32::BLACK;
            let out = run(&ctx, |ui| {
                panel = ui.visuals().panel_fill;
                style = Some(DropdownStyle::for_ui(ui));
                Dropdown::new("plain")
                    .selected_text("0.25 mm")
                    .options(["By category", "0.25 mm"])
                    .followed(true)
                    .width(120.0)
                    .show(ui);
                Dropdown::new("swatch")
                    .selected_text("By category")
                    .options(["By category", "Choose a color"])
                    .control_sample(ControlSample::swatch(Color32::from_rgb(196, 92, 60)))
                    .followed(true)
                    .width(140.0)
                    .show(ui);
            });
            let style = style.expect("the style");
            for word in ["0.25 mm", "By category"] {
                let ink = ink_of(&out, word);
                for fill in [
                    style.control_fill,
                    style.control_fill_hovered,
                    style.selected_fill,
                ] {
                    let fill = over(fill, panel);
                    let ratio = contrast_ratio(ink, fill);
                    assert!(
                        ratio >= FOLLOWED_CONTRAST,
                        "{name} {word}: {ratio} on {fill:?}, ink {ink:?}, fills {:?} {:?} {:?}",
                        style.control_fill,
                        style.control_fill_hovered,
                        style.selected_fill
                    );
                }
            }
        }
    }

    #[test]
    fn the_words_beside_a_switch_read_at_4_5_to_1_on_the_panel() {
        for (name, ctx) in themes() {
            let mut panel = Color32::BLACK;
            let out = run(&ctx, |ui| {
                panel = ui.visuals().panel_fill;
                ui.horizontal(|ui| {
                    followed_words(ui, "By category", panel);
                });
            });
            let ratio = contrast_ratio(ink_of(&out, "By category"), panel);
            assert!(ratio >= FOLLOWED_CONTRAST, "{name}: {ratio}");
        }
    }
}
