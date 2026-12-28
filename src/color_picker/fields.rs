//! Color previews, clipboard menus, and the shared value row.

use egui::{Color32, Id, Rect, Response, RichText, Ui, UiBuilder, Vec2};

use crate::tooltips::ResponseTooltipExt;
use crate::{menu_rows, swatch, value_field};

use super::{
    clipboard, color_rgb, crayon_box, rgb_color, ColorPicker, PREV_NEW_BOX_H, PREV_NEW_GAP, PREV_NEW_H,
};

const NEW_LABEL: &str = "New";
const RECENT_SLOTS: usize = 9;
const RECENT_GAP: f32 = 8.0;
pub(super) const RECENT_SWATCH_TOP: f32 = 17.0 + 2.0;

pub(super) fn takes_apply_shortcut(picker: Id, values: Id, focused: Id) -> bool {
    focused == picker.with(NEW_LABEL) || is_value_field(values, focused)
}

fn is_value_field(values: Id, focused: Id) -> bool {
    LABELS.into_iter().any(|label| focused == values.with(label))
}

pub(super) fn restart_values(ui: &Ui, old: Id, fresh: Id) {
    ui.memory_mut(|memory| {
        if let Some(id) = memory.focused().filter(|id| is_value_field(old, *id)) {
            memory.surrender_focus(id);
        }
    });
    for label in LABELS {
        egui::text_edit::TextEditState::default().store(ui.ctx(), fresh.with(label));
    }
}

pub(super) fn previous_new(ui: &mut Ui, picker: &mut ColorPicker, scale: f32) {
    let width = ui.available_width();
    let gap = PREV_NEW_GAP * scale;
    let box_width = ((width - gap) * 0.5).max(0.0);
    let (row, _) =
        ui.allocate_exact_size(egui::vec2(width, PREV_NEW_H * scale), egui::Sense::hover());
    let mut edited = None;
    for (i, (label, rgb)) in [("Previous", color_rgb(picker.start)), (NEW_LABEL, picker.rgb())]
        .into_iter()
        .enumerate()
    {
        let is_new = i == 1;
        let x = row.left() + i as f32 * (box_width + gap);
        let rect = Rect::from_min_size(
            egui::pos2(x, row.bottom() - PREV_NEW_BOX_H * scale),
            egui::vec2(box_width, PREV_NEW_BOX_H * scale),
        );
        let id = picker.id.with(label);
        let response = ui.interact(rect, id, egui::Sense::click());
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
        let color = rgb_color(rgb);
        swatch::paint_swatch(ui, rect, color, f32::from(swatch::SWATCH_RADIUS) * scale);
        let text = swatch::rgb_text(color);

        if is_new {
            if response.clicked() {
                response.request_focus();
            }
            if response.has_focus() {
                // Clipboard events are separate from keyboard events. Consume
                // one only while New is the active swatch.
                let pasted = ui.input_mut(|input| {
                    let index = input
                        .events
                        .iter()
                        .position(|e| matches!(e, egui::Event::Paste(_)))?;
                    match input.events.remove(index) {
                        egui::Event::Paste(text) => parse_rgb(&text),
                        _ => None,
                    }
                });
                if pasted.is_some() {
                    edited = pasted;
                }
            }
        } else if response.clicked() {
            edited = Some(rgb);
        }

        let hint = if is_new {
            format!("{text}\nRight-click to copy or paste")
        } else {
            format!("{text}\nClick to restore, or right-click to copy")
        };
        let response = response.hover_hint(hint);
        menu(&response, |ui| {
            copy_row(ui, "Copy RGB Values", &text);
            if is_new && menu_rows::menu_row(ui, None, "Paste RGB Values", "").clicked() {
                if let Some(clipboard) = clipboard::read_text() {
                    edited = parse_rgb(&clipboard);
                } else {
                    // New can still receive a host-delivered Paste event.
                    response.request_focus();
                }
                ui.close();
            }
        });
        ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
            egui::pos2(x, row.top()),
            rect.right_top(),
        )))
        .add(egui::Label::new(RichText::new(label).small().weak()).truncate());
    }
    if let Some(rgb) = edited {
        picker.edit_rgb(rgb);
    }
}

fn menu(response: &Response, add: impl FnOnce(&mut Ui)) {
    let ctx = &response.ctx;
    let shown = egui::Popup::context_menu(response)
        .frame(menu_rows::menu_frame(ctx))
        .style(menu_rows::menu_card_style)
        .show(add);
    if let Some(shown) = shown {
        crate::layers::keep_above(ctx, response.layer_id, shown.response.layer_id);
    }
}

fn copy_row(ui: &mut Ui, label: &str, text: &str) {
    if menu_rows::menu_row(ui, None, label, "").clicked() {
        ui.ctx().copy_text(text.to_owned());
        ui.close();
    }
}

fn recent_row_width(swatch_width: f32, gap: f32) -> f32 {
    RECENT_SLOTS as f32 * swatch_width + (RECENT_SLOTS - 1) as f32 * gap
}

pub(super) fn recent_strip_size(ui: &Ui, scale: f32) -> Vec2 {
    let size = swatch::swatch_size(ui);
    egui::vec2(
        recent_row_width(size.x, RECENT_GAP * scale),
        RECENT_SWATCH_TOP * scale + size.y,
    )
}

pub(super) fn recent_colors_strip(ui: &mut Ui, recent: &[Color32], scale: f32) -> Option<[u8; 3]> {
    let area = ui.max_rect();
    // Match the heading and nine centered slots in ref/color_picker.rs.
    ui.label(RichText::new("Recent Colors").size(13.7 * scale).weak());
    let size = swatch::swatch_size(ui);
    let gap = RECENT_GAP * scale;
    let left = area.left() + ((area.width() - recent_row_width(size.x, gap)) / 2.0).max(0.0);
    let top = area.top() + RECENT_SWATCH_TOP * scale;
    let mut picked = None;
    for slot in 0..RECENT_SLOTS {
        let position = egui::pos2(left + slot as f32 * (size.x + gap), top);
        let rect = Rect::from_min_size(position, size);
        let Some(&color) = recent.get(slot) else {
            let radius = f32::from(swatch::SWATCH_RADIUS) * size.y / swatch::SWATCH_SIZE.y;
            swatch::paint_swatch(ui, rect, Color32::TRANSPARENT, radius);
            continue;
        };
        let rgb = color_rgb(color);
        let color = rgb_color(rgb);
        let mut cell = ui.new_child(UiBuilder::new().id_salt((slot, color)).max_rect(rect));
        let response = swatch::color_swatch(&mut cell, color);
        let text = swatch::rgb_text(color);
        let response = response.hover_hint(format!("{text}\nRight-click to copy"));
        menu(&response, |ui| copy_row(ui, "Copy RGB Values", &text));
        if response.clicked() {
            picked = Some(rgb);
        }
    }
    picked
}

/// Exactly three byte values, such as "47, 120, 208" or "rgb(47,120,208)".
pub(super) fn parse_rgb(text: &str) -> Option<[u8; 3]> {
    let text = text.trim();
    let channels = match text.split_once('(') {
        Some((prefix, rest))
            if prefix.trim().is_empty() || prefix.trim().eq_ignore_ascii_case("rgb") =>
        {
            rest.strip_suffix(')')?
        }
        Some(_) => return None,
        None => text,
    };
    let mut numbers = channels
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty());
    let rgb = [
        numbers.next()?.parse().ok()?,
        numbers.next()?.parse().ok()?,
        numbers.next()?.parse().ok()?,
    ];
    numbers.next().is_none().then_some(rgb)
}

pub(super) fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().trim_start_matches('#');
    if !matches!(digits.len(), 3 | 6) {
        return None;
    }
    Color32::from_hex(&format!("#{digits}")).ok().map(color_rgb)
}

pub(super) fn hex_text([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

pub(super) enum ValueEdit {
    Rgb([u8; 3]),
    Aci(u8),
    Rejected,
}

pub(super) const VALUE_ROW_H: f32 = 24.0;
const LABELS: [&str; 3] = ["RGB", "Hex", "ACI"];
const TEXT_WIDTHS: [f32; 3] = [110.0, 90.0, 44.0];

/// Measures the row before placing the bordered page above it.
pub(super) struct ValueRow {
    field_widths: [f32; 3],
    wrap_aci: bool,
    gap: f32,
    pub(super) height: f32,
}

impl ValueRow {
    pub(super) fn new(ui: &Ui, width: f32, scale: f32) -> Self {
        let mut field_widths = TEXT_WIDTHS.map(|width| width * scale);
        let label_widths = LABELS.map(|label| {
            ui.painter()
                .layout_no_wrap(
                    label.to_owned(),
                    egui::TextStyle::Body.resolve(ui.style()),
                    ui.visuals().text_color(),
                )
                .size()
                .x
        });
        let spacing = ui.spacing().item_spacing;
        let gap = 4.0 * scale;
        let field_edges = 2.0 * (value_field::FIELD_EDGE_POINTS * scale).round();
        let first_row_ink =
            label_widths[0] + label_widths[1] + 2.0 * field_edges + 3.0 * spacing.x + gap;
        let first_row = first_row_ink + field_widths[0] + field_widths[1];
        let aci_group = label_widths[2] + field_edges + field_widths[2] + 2.0 * spacing.x + gap;
        let wrap_aci = first_row + aci_group > width;
        if first_row > width {
            let available = (width - first_row_ink).max(0.0);
            let fraction = available / (field_widths[0] + field_widths[1]);
            field_widths[0] *= fraction;
            field_widths[1] *= fraction;
        }
        let line_height = (VALUE_ROW_H * scale).max(crate::spacing::row_control_height(
            ui,
            &crate::spacing::row_text_font(ui),
        ));
        Self {
            field_widths,
            wrap_aci,
            gap,
            height: if wrap_aci {
                2.0 * line_height + spacing.y
            } else {
                line_height
            },
        }
    }

    pub(super) fn show(
        self,
        ui: &mut Ui,
        id: Id,
        rgb: [u8; 3],
        index: Option<u8>,
    ) -> Option<ValueEdit> {
        let rgb_text = swatch::rgb_text(rgb_color(rgb));
        let hex = hex_text(rgb);
        let aci_text = index.map_or_else(|| "--".to_owned(), |index| index.to_string());
        let aci_field = |ui: &mut Ui| {
            field(
                ui,
                id,
                LABELS[2],
                &aci_text,
                self.field_widths[2],
                index.map(|_| "Copy ACI Number"),
                "AutoCAD color index, 1 to 255\nTwo dashes indicate a color between palette entries",
            )
            .map(|typed| match typed.trim().parse::<u8>() {
                Ok(index @ 1..=255) => ValueEdit::Aci(index),
                _ => ValueEdit::Rejected,
            })
        };
        let edit = ui
            .horizontal(|ui| {
                let rgb = field(
                    ui,
                    id,
                    LABELS[0],
                    &rgb_text,
                    self.field_widths[0],
                    Some("Copy RGB Values"),
                    "Red, green, and blue, each 0 to 255\nRight-click to copy",
                )
                .as_deref()
                .map(|typed| parse_rgb(typed).map_or(ValueEdit::Rejected, ValueEdit::Rgb));
                ui.add_space(self.gap);
                let hex = field(
                    ui,
                    id,
                    LABELS[1],
                    &hex,
                    self.field_widths[1],
                    Some("Copy Hex Value"),
                    "The color as a hex code\nRight-click to copy",
                )
                .as_deref()
                .map(|typed| parse_hex(typed).map_or(ValueEdit::Rejected, ValueEdit::Rgb));
                let aci = if self.wrap_aci {
                    None
                } else {
                    ui.add_space(self.gap);
                    aci_field(ui)
                };
                aci.or(hex).or(rgb)
            })
            .inner;
        if self.wrap_aci {
            ui.horizontal(aci_field).inner.or(edit)
        } else {
            edit
        }
    }
}

fn field(
    ui: &mut Ui,
    id: Id,
    label: &str,
    shown: &str,
    width: f32,
    copy: Option<&str>,
    hint: &str,
) -> Option<String> {
    ui.label(label);
    let (response, event) = value_field::draft_text(ui, id.with(label), shown, width, None, None);
    let response = response.hover_hint(hint);
    if let Some(copy) = copy {
        menu(&response, |ui| copy_row(ui, copy, shown));
    }
    match event {
        value_field::DraftEdit::Commit(text) => Some(text),
        _ => None,
    }
}

pub(super) fn crayon_name(ui: &mut Ui, rect: Rect, color: Color32) {
    let mut line = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    if let Some(name) = crayon_box::name_of(color) {
        line.label(RichText::new(name).strong());
        line.label(RichText::new("crayon").small().weak());
    } else {
        line.label(RichText::new("No crayon picked").small().weak());
    }
}
