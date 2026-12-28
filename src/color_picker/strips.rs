//! The Recent Colors row and the two Saved Colors rows.

use egui::{Color32, CornerRadius, Rect, Response, RichText, StrokeKind, Ui, UiBuilder, Vec2};

use super::{color_rgb, fields, rgb_color, SavedColor};
use crate::swatch;
use crate::tooltips::ResponseTooltipExt;

/// A strip's caption and the space under it, at 100%. The page lays the
/// caption out from its real label height (see [`heading_offset`]); this
/// budget only sizes the window and the page above.
pub(super) const HEADING_H: f32 = 17.0 + 2.0;
/// Between swatches, across and down.
pub(super) const SAVED_GAP: f32 = 8.0;
const RECENT_SLOTS: usize = 9;
/// The least gap between Recent swatches at 100%, before a slot is dropped.
const RECENT_MIN_GAP: f32 = 2.0;
const SAVED_ROWS: usize = 2;
/// A pinned swatch's ring, and how far outside the swatch the rings sit.
const PIN_RING: f32 = 1.5;
const RING_OFFSET: f32 = 2.0;
/// The caption's font size, at 100%.
const HEADING_SIZE: f32 = 13.7;

fn heading(ui: &mut Ui, text: &str, scale: f32) {
    ui.label(RichText::new(text).size(HEADING_SIZE * scale).weak());
}

/// The caption's row, the spacing egui puts under it, and the 2 point gap
/// the page leaves above the swatches. Measured from the caption's font, so
/// a zoomed or re-sized caption keeps the swatches under it exactly where
/// the original page put them.
pub(super) fn heading_offset(ui: &Ui, scale: f32) -> f32 {
    let font = egui::FontId::proportional(HEADING_SIZE * scale);
    let row = ui.ctx().fonts_mut(|fonts| fonts.row_height(&font));
    row + ui.spacing().item_spacing.y + 2.0 * scale
}

/// The width of `count` swatches with `gap` between them.
fn row_width(count: usize, swatch_width: f32, gap: f32) -> f32 {
    count as f32 * swatch_width + count.saturating_sub(1) as f32 * gap
}

/// How many Recent slots fit `width`, and the gap between them. Nine slots
/// keep the full gap when they fit. A narrower width closes the gap first,
/// then drops slots from the end, so no swatch is drawn past the edge.
fn recent_layout(width: f32, size: Vec2, scale: f32) -> (usize, f32) {
    let full = SAVED_GAP * scale;
    let least = RECENT_MIN_GAP * scale;
    let mut slots = RECENT_SLOTS;
    while slots > 1 && row_width(slots, size.x, least) > width {
        slots -= 1;
    }
    let gap = if slots > 1 {
        ((width - slots as f32 * size.x) / (slots - 1) as f32).clamp(least, full)
    } else {
        full
    };
    (slots, gap)
}

/// The Recent Colors budget: the full row of nine, and the caption budget.
pub(super) fn recent_size(ui: &Ui, scale: f32) -> Vec2 {
    let size = swatch::swatch_size(ui);
    egui::vec2(
        row_width(RECENT_SLOTS, size.x, SAVED_GAP * scale),
        HEADING_H * scale + size.y,
    )
}

/// The height the Recent Colors block takes in the page, with the spacing
/// under it.
pub(super) fn recent_flow(ui: &Ui, scale: f32) -> f32 {
    heading_offset(ui, scale) + swatch::swatch_size(ui).y + ui.spacing().item_spacing.y
}

/// The Saved Colors budget: the caption budget and two rows.
pub(super) fn saved_height(ui: &Ui, scale: f32) -> f32 {
    let size = swatch::swatch_size(ui);
    HEADING_H * scale + SAVED_ROWS as f32 * size.y + (SAVED_ROWS - 1) as f32 * SAVED_GAP * scale
}

/// The height the Saved Colors block takes in the page.
pub(super) fn saved_flow(ui: &Ui, scale: f32) -> f32 {
    let size = swatch::swatch_size(ui);
    heading_offset(ui, scale)
        + SAVED_ROWS as f32 * size.y
        + (SAVED_ROWS - 1) as f32 * SAVED_GAP * scale
}

fn cell(ui: &mut Ui, rect: Rect, color: Color32) -> Response {
    ui.scope_builder(UiBuilder::new().id_salt(color).max_rect(rect), |ui| {
        swatch::color_swatch(ui, color)
    })
    .inner
}

fn empty(ui: &Ui, rect: Rect) {
    let radius = f32::from(swatch::SWATCH_RADIUS) * rect.height() / swatch::SWATCH_SIZE.y;
    swatch::paint_swatch(ui, rect, Color32::TRANSPARENT, radius);
}

/// Up to nine centered slots. Returns the RGB of a clicked color.
pub(super) fn recent(ui: &mut Ui, colors: &[Color32], scale: f32) -> Option<[u8; 3]> {
    let area = ui.max_rect();
    heading(ui, "Recent Colors", scale);
    let size = swatch::swatch_size(ui);
    let (slots, gap) = recent_layout(area.width(), size, scale);
    let left = area.left() + ((area.width() - row_width(slots, size.x, gap)) / 2.0).max(0.0);
    let top = area.top() + heading_offset(ui, scale);
    let mut picked = None;
    for slot in 0..slots {
        let position = egui::pos2(left + slot as f32 * (size.x + gap), top);
        let rect = Rect::from_min_size(position, size);
        match colors.get(slot) {
            Some(&color) => {
                let rgb = color_rgb(color);
                if cell(ui, rect, rgb_color(rgb)).clicked() {
                    picked = Some(rgb);
                }
            }
            None => empty(ui, rect),
        }
    }
    picked
}

#[derive(Default)]
pub(super) struct SavedUse {
    pub(super) picked: Option<[u8; 3]>,
    pub(super) pin: Option<SavedColor>,
}

/// Always two rows, so the page above keeps its size; a narrow window shows
/// fewer colors. `current` is the draft, which is ringed.
pub(super) fn saved(ui: &mut Ui, saved: &[SavedColor], current: [u8; 3], scale: f32) -> SavedUse {
    let mut used = SavedUse::default();
    let area = ui.max_rect();
    heading(ui, "Saved Colors", scale);
    let gap = SAVED_GAP * scale;
    let size = swatch::swatch_size(ui);
    let pitch = size + Vec2::splat(gap);
    let columns = (((area.width() + gap) / pitch.x).floor() as usize).max(1);
    // A ring outside a rounded rect needs its radius grown by the same amount.
    let ring = CornerRadius::same(
        (f32::from(swatch::SWATCH_RADIUS) * size.y / swatch::SWATCH_SIZE.y + RING_OFFSET).round()
            as u8,
    );
    let grid_width = columns as f32 * pitch.x - gap;
    let left = area.left() + ((area.width() - grid_width) / 2.0).max(0.0);
    // Under the caption as the page lays it out, so a pin's ring stays clear of it.
    let top = area.top() + heading_offset(ui, scale);
    for slot in 0..columns * SAVED_ROWS {
        let position = egui::pos2(
            left + (slot % columns) as f32 * pitch.x,
            top + (slot / columns) as f32 * pitch.y,
        );
        let rect = Rect::from_min_size(position, size);
        let Some(&entry) = saved.get(slot) else {
            empty(ui, rect);
            continue;
        };
        // Keyed by the color, not the slot: a pin reorders the list under the
        // user, and an open menu must stay with its color.
        let rgb = color_rgb(entry.color);
        let response = cell(ui, rect, rgb_color(rgb));
        let ink = ui.visuals().strong_text_color();
        if entry.pinned {
            ui.painter().rect_stroke(
                rect.expand(RING_OFFSET),
                ring,
                (PIN_RING, ink),
                StrokeKind::Outside,
            );
        }
        if rgb == current || response.hovered() {
            let width = if rgb == current { 2.0 } else { 1.0 };
            ui.painter().rect_stroke(
                rect.expand(RING_OFFSET),
                ring,
                (width, ink),
                StrokeKind::Outside,
            );
        }
        if response.clicked() {
            used.picked = Some(rgb);
        }
        let text = swatch::rgb_text(rgb_color(rgb));
        let response = response.hover_hint(format!("{text}\nRight-click for options"));
        fields::menu(&response, |ui| {
            let label = if entry.pinned {
                "Unpin Color"
            } else {
                "Pin Color"
            };
            if crate::menu_rows::menu_row(ui, None, label, "").clicked() {
                used.pin = Some(SavedColor {
                    color: entry.color,
                    pinned: !entry.pinned,
                });
                ui.close();
            }
            fields::copy_row(ui, "Copy RGB Values", &text);
        });
    }
    used
}
