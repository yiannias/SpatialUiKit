//! A small in-place color editor for a draft color in the host's own panel.

use egui::{Color32, Ui};

use super::{controls, fields, rgb01_to_u8, rgb_as_f32, rgb_color, Hsv};
use crate::value_field::{self, DraftEdit};

/// Edits `color` with the picker's saturation and value field, hue bar, and a
/// committed Hex field. Returns whether the color changed. The alpha is kept.
pub fn inline_picker(ui: &mut Ui, color: &mut Color32) -> bool {
    let original = *color;
    // `Color32` stores its channels scaled by alpha; the picker works on the
    // color as the user chose it.
    let [r, g, b, alpha] = original.to_srgba_unmultiplied();
    let with_alpha = |rgb: [u8; 3]| rgb_color(rgb).gamma_multiply(f32::from(alpha) / 255.0);
    // The HSV behind the color this picker last made. Rebuilding it from RGB
    // every frame moves the hue near black and loses it on gray.
    let memory_id = ui.make_persistent_id("inline_color_picker_hsv");
    let made: Option<(Color32, Hsv)> = ui.data(|data| data.get_temp(memory_id));
    let mut hsv = match made {
        Some((made, hsv)) if made == original => hsv,
        _ => Hsv::from_rgb_after(rgb_as_f32([r, g, b]), made.map(|(_, hsv)| hsv)),
    };
    let shown_hsv = hsv;
    let width = ui.available_width().clamp(120.0, 220.0);
    ui.set_min_width(width);
    ui.push_id("inline_color_picker", |ui| {
        ui.vertical(|ui| {
            controls::sv_picker(ui, egui::vec2(width, 112.0), &mut hsv);
            ui.add_space(6.0);
            controls::hue_bar(ui, egui::vec2(width, 14.0), &mut hsv.h);
            ui.horizontal(|ui| {
                ui.label("Hex");
                let shown = fields::hex_text(rgb01_to_u8(hsv.to_rgb()));
                let id = memory_id.with("hex");
                let (_, edit) = value_field::draft_text(ui, id, &shown, 82.0, None, None);
                if let DraftEdit::Commit(typed) = edit {
                    if let Some(rgb) = fields::parse_hex(&typed).filter(|_| typed != shown) {
                        *color = with_alpha(rgb);
                        hsv = Hsv::from_rgb_after(rgb_as_f32(rgb), Some(hsv));
                    }
                }
            });
        });
    });
    // Only a pick writes the color back: a round trip through HSV and alpha
    // would otherwise nudge it every frame.
    if *color == original && hsv != shown_hsv {
        *color = with_alpha(rgb01_to_u8(hsv.to_rgb()));
    }
    ui.data_mut(|data| data.insert_temp(memory_id, (*color, hsv)));
    *color != original
}
