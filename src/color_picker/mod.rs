//! A scratch color editor for an egui window or panel.
//!
//! The host owns the surface and decides what to do with the result. The
//! layout and color controls come from the supplied SpatialDrawingBoard picker.

pub mod aci;
mod clipboard;
mod controls;
pub mod crayon_box;
mod fields;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicUsize, Ordering};

use egui::{Color32, Id, Key, Pos2, Rect, Ui, UiBuilder, Vec2};

use crate::manager_window::{self, BodyState, Footer, ManagerWindow};
use crate::theme::current_text_scale;
use controls::Hsv;

/// Suggested content size at 100% text scale, in points.
pub const DEFAULT_WINDOW_SIZE: [f32; 2] = [480.0, 489.0];
const TAB_STRIP_H: f32 = 32.0;
const FRAME_MARGIN: f32 = 14.0;
const PREV_NEW_H: f32 = 44.0;
const PREV_NEW_BOX_H: f32 = 28.0;
const PREV_NEW_GAP: f32 = 14.0;
const PAGE_GAP: f32 = 8.0;
const NAME_ROW_H: f32 = 20.0;
const MIN_PICK_AREA_H: f32 = 150.0;
const ROW_GAP: f32 = 6.0;

/// Minimum content size at 100% text scale, in points.
pub fn min_window_size() -> Vec2 {
    let height = manager_window::MARGIN
        + TAB_STRIP_H
        + 2.0 * FRAME_MARGIN
        + PREV_NEW_H
        + PAGE_GAP
        + MIN_PICK_AREA_H
        + 2.0 * ROW_GAP
        + NAME_ROW_H
        + fields::VALUE_ROW_H
        + manager_window::FOOTER_HEIGHT;
    egui::vec2(DEFAULT_WINDOW_SIZE[0], height)
}

/// The result the host receives when the user finishes editing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PickerResult {
    /// The edited RGB color, with the starting color's alpha.
    Picked(Color32),
    /// The user discarded the edit.
    Cancelled,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Rgb,
    Hsv,
    Aci,
    Crayons,
}

/// The starting color, draft, and view state for one color editor.
pub struct ColorPicker {
    id: Id,
    start: Color32,
    page: Page,
    hsv: Hsv,
    aci: Option<u8>,
    zoom: f32,
    paste_pending: bool,
}

impl ColorPicker {
    /// Starts an edit with the RGB and alpha of `start`.
    pub fn new(start: Color32) -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        Self {
            id: Id::unique((
                "spatial_ui_kit_color_picker",
                NEXT_ID.fetch_add(1, Ordering::Relaxed),
            )),
            start,
            page: Page::Rgb,
            hsv: Hsv::from_rgb(rgb_as_f32(color_rgb(start))),
            aci: None,
            zoom: 1.0,
            paste_pending: false,
        }
    }

    /// Fills the host's available window or panel content area.
    ///
    /// Returns a result on Apply, Cancel, Enter, or Escape. An open menu or
    /// dropdown gets Escape first. Keep this picker between frames and create
    /// a new one to start another edit.
    pub fn show(&mut self, ui: &mut Ui) -> Option<PickerResult> {
        let available = ui.available_rect_before_wrap();
        let [width, height] = DEFAULT_WINDOW_SIZE;
        let finite_or = |value: f32, fallback: f32| {
            if value.is_finite() {
                value.max(0.0)
            } else {
                fallback
            }
        };
        let window = Rect::from_min_size(
            available.min,
            egui::vec2(
                finite_or(available.width(), width),
                finite_or(available.height(), height),
            ),
        );
        if !window.is_positive() {
            return None;
        }
        let builder = UiBuilder::new()
            .scope_id(self.id)
            .max_rect(window)
            .layout(egui::Layout::top_down(egui::Align::Min));
        ui.scope_builder(builder, |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(window));
            // Capture Enter before drawing the value fields. They handle
            // Enter to finish typing, then the picker applies the new value.
            let (enter, escape) = self.shortcuts(ui, window);
            let output = ManagerWindow::new(self.id, self.zoom)
                .footer(Footer {
                    close: "Cancel",
                    ask_on_close: false,
                    ..Footer::default()
                })
                .show(ui, |ui, body| {
                    let content = Rect::from_min_max(window.min, body.parts().footer.right_top());
                    self.show_body(ui, content);
                    BodyState {
                        ready: true,
                        ..BodyState::default()
                    }
                });
            if let Some(zoom) = output.zoom {
                self.zoom = zoom;
            }
            if enter || escape {
                let key = if escape { Key::Escape } else { Key::Enter };
                ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
            }
            if escape || (!enter && output.close) {
                Some(PickerResult::Cancelled)
            } else {
                (enter || output.primary).then(|| PickerResult::Picked(self.picked_color()))
            }
        })
        .inner
    }

    fn shortcuts(&self, ui: &Ui, rect: Rect) -> (bool, bool) {
        if !ui.is_enabled() {
            return (false, false);
        }
        let ctx = ui.ctx();
        let key = Id::unique(("color_picker_keyboard_owner", ctx.viewport_id()));
        let frame = ctx.cumulative_frame_nr();
        let owner = ui.data(|data| data.get_temp::<(Id, u64)>(key));
        let focused = ui.memory(|memory| memory.focused());
        let focus_here = focused
            .and_then(|id| ctx.read_response(id))
            .is_some_and(|response| {
                response.layer_id == ui.layer_id() && rect.contains(response.rect.center())
            });
        let clicked_here = ui.rect_contains_pointer(rect) && ui.input(|i| i.pointer.any_pressed());
        // A viewport can have more than one picker. Use focus or the last
        // click to route shortcuts, including when Escape has cleared focus.
        let owns_keys = focus_here
            || clicked_here
            || (focused.is_none()
                && owner.is_none_or(|(id, seen)| id == self.id || seen.saturating_add(1) < frame));
        if !owns_keys {
            return (false, false);
        }
        ui.data_mut(|data| data.insert_temp(key, (self.id, frame)));
        if egui::Popup::is_any_open(ctx)
            || crate::dropdown::dropdown_owns_escape(ctx)
            || crate::popup::popup_owns_escape(ctx)
        {
            return (false, false);
        }
        ui.input(|input| {
            let pressed = |key| {
                input.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Key {
                            key: event_key,
                            pressed: true,
                            repeat: false,
                            modifiers,
                            ..
                        } if *event_key == key && *modifiers == egui::Modifiers::NONE
                    )
                })
            };
            (pressed(Key::Enter), pressed(Key::Escape))
        })
    }

    fn show_body(&mut self, ui: &mut Ui, content: Rect) {
        let scale = current_text_scale(ui);
        let margin = manager_window::MARGIN * scale;
        let left = content.left() + margin;
        let right = content.right() - margin;
        let top = content.top() + margin;
        let bottom = content.bottom() - ROW_GAP * scale;
        if right <= left || bottom <= top {
            return;
        }

        let previous = (self.page, self.hsv, self.aci);
        let mut body = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
            Pos2::new(left, top),
            Pos2::new(right, bottom),
        )));
        body.set_clip_rect(ui.clip_rect().intersect(content));
        let tabs = show_tabs(&mut body, &mut self.page, scale);
        let name_height = if self.page == Page::Crayons {
            NAME_ROW_H * scale
        } else {
            0.0
        };
        let width = right - left;
        let values = fields::ValueRow::new(&body, width, scale);
        let value_top = bottom - values.height;
        let frame = Rect::from_min_max(
            Pos2::new(left, top + TAB_STRIP_H * scale),
            Pos2::new(right, value_top - name_height - ROW_GAP * scale),
        );
        if frame.is_positive() {
            paint_page_frame(&body, frame, tabs, scale);
        }
        let inner = frame.shrink(FRAME_MARGIN * scale);
        if inner.width() > 0.0 && inner.height() > PREV_NEW_H * scale {
            let mut page = body.new_child(UiBuilder::new().max_rect(inner));
            page.set_clip_rect(page.clip_rect().intersect(inner));
            fields::previous_new(&mut page, self, scale);
            page.add_space(
                if self.page == Page::Crayons {
                    6.0
                } else {
                    PAGE_GAP
                } * scale,
            );
            self.show_controls(&mut page, scale);
        }

        let rgb = self.rgb();
        if self.page == Page::Crayons {
            let line = Rect::from_min_size(
                Pos2::new(left, value_top - name_height),
                egui::vec2(width, name_height),
            );
            fields::crayon_name(&mut body, line, rgb_color(rgb));
        }
        let mut row = body.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
            Pos2::new(left, value_top),
            Pos2::new(right, bottom),
        )));
        if let Some(edit) = values.show(&mut row, self.id, rgb, self.aci_index(rgb)) {
            match edit {
                fields::ValueEdit::Rgb(rgb) => self.edit_rgb(rgb),
                fields::ValueEdit::Aci(index) => self.edit_aci(index),
            }
        }
        if previous != (self.page, self.hsv, self.aci) {
            ui.ctx().request_repaint();
        }
    }

    fn show_controls(&mut self, ui: &mut Ui, scale: f32) {
        let size = ui.available_size();
        if size.x <= 0.0 || size.y <= 0.0 {
            return;
        }
        match self.page {
            Page::Rgb => {
                let gap = 6.0 * scale;
                let bar = 16.0 * scale;
                let height = size.y - gap - bar - ui.spacing().item_spacing.y;
                if height > 0.0 {
                    controls::sv_picker(ui, egui::vec2(size.x, height), &mut self.hsv);
                    ui.add_space(gap);
                    controls::hue_bar(ui, egui::vec2(size.x, bar), &mut self.hsv.h);
                }
            }
            Page::Hsv => controls::hsv_main(ui, size, &mut self.hsv),
            Page::Aci => {
                let grid = size - egui::vec2(0.0, 2.0 * ui.spacing().item_spacing.y);
                if let Some(index) = controls::aci_grid(ui, grid, self.aci_index(self.rgb())) {
                    self.edit_aci(index);
                }
            }
            Page::Crayons => {
                if let Some(color) = crayon_box::show(ui, size, scale, rgb_color(self.rgb())) {
                    self.edit_rgb(color_rgb(color));
                }
            }
        }
    }

    fn edit_rgb(&mut self, rgb: [u8; 3]) {
        self.hsv = Hsv::from_rgb_after(rgb_as_f32(rgb), self.hsv);
        self.aci = None;
        if self.page == Page::Aci {
            self.page = Page::Rgb;
        }
    }

    fn edit_aci(&mut self, index: u8) {
        if let Some((r, g, b)) = aci::aci_to_rgb(index) {
            self.hsv = Hsv::from_rgb_after(rgb_as_f32([r, g, b]), self.hsv);
            self.aci = Some(index);
        }
    }

    fn rgb(&self) -> [u8; 3] {
        rgb01_to_u8(self.hsv.to_rgb())
    }

    fn aci_index(&self, [r, g, b]: [u8; 3]) -> Option<u8> {
        let rgb = (r, g, b);
        self.aci
            .filter(|index| aci::aci_to_rgb(*index) == Some(rgb))
            .or_else(|| {
                let nearest = aci::rgb_to_nearest_aci(rgb);
                (aci::aci_to_rgb(nearest) == Some(rgb)).then_some(nearest)
            })
    }

    fn picked_color(&self) -> Color32 {
        let rgb = self.rgb();
        if rgb == color_rgb(self.start) {
            return self.start;
        }
        Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], self.start.a())
    }
}

fn color_rgb(color: Color32) -> [u8; 3] {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    [r, g, b]
}

fn rgb_color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn rgb_as_f32(rgb: [u8; 3]) -> [f32; 3] {
    rgb.map(|channel| f32::from(channel) / 255.0)
}

fn rgb01_to_u8(rgb: [f32; 3]) -> [u8; 3] {
    rgb.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Fixed notebook tabs use the kit's connected-tab shape. Reserve the full
/// strip so its lower edge can meet the page, independent of UI spacing.
fn show_tabs(ui: &mut Ui, page: &mut Page, scale: f32) -> Rect {
    let origin = ui.min_rect().min;
    let mut x = origin.x;
    let tabs = [
        (Page::Rgb, "RGB"),
        (Page::Hsv, "HSV"),
        (Page::Aci, "ACI"),
        (Page::Crayons, "Crayon"),
    ]
    .map(|(tab, label)| {
        let galley = ui.painter().layout_no_wrap(
            label.to_owned(),
            egui::FontId::proportional(egui::FontId::default().size * scale),
            ui.visuals().text_color(),
        );
        let width = galley.size().x + 20.0 * scale;
        let height = galley.size().y + 12.0 * scale;
        let rect = Rect::from_min_size(
            Pos2::new(x, origin.y + TAB_STRIP_H * scale - height),
            egui::vec2(width, height),
        );
        let response = ui.interact(
            rect,
            ui.scope_id().with(("tab", label)),
            egui::Sense::click(),
        );
        if response.clicked() {
            *page = tab;
        }
        x += width + 2.0 * scale;
        (tab, label, response, galley)
    });

    let mut active = Rect::NOTHING;
    let visuals = ui.visuals();
    let mut corners = crate::connected_tabs::TAB_CORNER_RADIUS;
    corners.nw = (6.0 * scale).round() as u8;
    corners.ne = corners.nw;
    for (tab, label, response, galley) in tabs {
        let rect = response.rect;
        let selected = *page == tab;
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
        });
        let (fill, stroke, ink) = if selected {
            active = rect;
            (
                visuals.extreme_bg_color,
                visuals.window_stroke(),
                visuals.strong_text_color(),
            )
        } else {
            let fill = if response.hovered() || response.has_focus() {
                visuals.widgets.hovered.bg_fill
            } else {
                visuals.faint_bg_color
            };
            (
                fill,
                egui::Stroke::new(1.0, visuals.faint_bg_color),
                visuals.text_color(),
            )
        };
        ui.painter()
            .rect(rect, corners, fill, stroke, egui::StrokeKind::Outside);
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, ink);
    }
    active
}

fn paint_page_frame(ui: &Ui, rect: Rect, active_tab: Rect, scale: f32) {
    ui.painter().rect_stroke(
        rect,
        manager_window::FRAME_RADIUS * scale,
        egui::Stroke::new(1.0, crate::sketch::control_line(ui)),
        egui::StrokeKind::Inside,
    );
    if active_tab.is_positive() {
        ui.painter().rect_filled(
            Rect::from_min_max(
                Pos2::new(active_tab.left() + 1.0, rect.top() - 1.0),
                Pos2::new(active_tab.right() - 1.0, rect.top() + 1.0),
            ),
            0.0,
            ui.visuals().panel_fill,
        );
    }
}
