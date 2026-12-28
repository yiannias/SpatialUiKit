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

use egui::{Color32, Id, Key, Pos2, Rect, ScrollArea, Ui, UiBuilder, Vec2};

use crate::manager_window::{self, BodyState, Footer, ManagerOutput, ManagerWindow};
use crate::theme::current_text_scale;
use controls::Hsv;

/// Suggested content size at 100% text scale, in points.
pub const DEFAULT_WINDOW_SIZE: [f32; 2] = [480.0, 489.0];
/// Suggested size with Recent Colors at 100% text scale, in points.
/// The extra height leaves the pick area the same size.
pub const DEFAULT_WINDOW_SIZE_WITH_RECENT: [f32; 2] = [
    DEFAULT_WINDOW_SIZE[0],
    DEFAULT_WINDOW_SIZE[1] + RECENT_EXTRA_HEIGHT,
];
const TAB_STRIP_H: f32 = 32.0;
const FRAME_MARGIN: f32 = 14.0;
const PREV_NEW_H: f32 = 44.0;
const PREV_NEW_BOX_H: f32 = 28.0;
const PREV_NEW_GAP: f32 = 14.0;
const PAGE_GAP: f32 = 8.0;
const NAME_ROW_H: f32 = 20.0;
const MIN_PICK_AREA_H: f32 = 150.0;
const ROW_GAP: f32 = 6.0;
const RECENT_EXTRA_HEIGHT: f32 = ROW_GAP + fields::RECENT_SWATCH_TOP + crate::swatch::SWATCH_SIZE.y;
// At this width the ACI value can wrap to its own line, and the tabs, page
// controls, and footer buttons still fit.
const MIN_REFLOW_WIDTH: f32 = 384.0;

/// Minimum content size at 100% text scale, in points.
/// The host multiplies this size by its text scale when sizing the window.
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

/// Minimum content size with Recent Colors at 100% text scale, in points.
/// The host multiplies this size by its text scale when sizing the window.
pub fn min_window_size_with_recent() -> Vec2 {
    min_window_size() + egui::vec2(0.0, RECENT_EXTRA_HEIGHT)
}

/// The result the host receives when the user finishes editing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PickerResult {
    /// The edited RGB color. Zero starting alpha is treated as opaque.
    /// Partial alpha rounds the stored RGB channels during premultiplication.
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
    value_id: Id,
    reset_values: bool,
    start: Color32,
    page: Page,
    hsv: Hsv,
    aci: Option<u8>,
    zoom: f32,
}

impl ColorPicker {
    /// Starts an edit with the RGB and alpha of `start`, treating zero alpha
    /// as opaque.
    pub fn new(start: Color32) -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let id = Id::unique((
            "spatial_ui_kit_color_picker",
            NEXT_ID.fetch_add(1, Ordering::Relaxed),
        ));
        let start = starting_color(start);
        Self {
            id,
            value_id: id,
            reset_values: false,
            start,
            page: Page::Rgb,
            hsv: Hsv::from_rgb(rgb_as_f32(color_rgb(start))),
            aci: None,
            zoom: 1.0,
        }
    }

    /// Starts a new edit in this picker, keeping the selected tab and zoom.
    /// Previous and New both become `start`, with zero alpha treated as opaque.
    /// Any unfinished value entry is discarded.
    pub fn set_start(&mut self, start: Color32) {
        self.start = starting_color(start);
        self.hsv = Hsv::from_rgb(rgb_as_f32(color_rgb(self.start)));
        self.aci = None;
        self.reset_values = true;
    }

    /// Fills the host's available window or panel content area.
    ///
    /// Enter applies with no focused control, or with New, a valid value
    /// field, or Apply focused. An open menu or dropdown gets Escape first.
    /// The picker stays usable after Apply. Call [`Self::set_start`] to begin
    /// another edit in the same picker.
    pub fn show(&mut self, ui: &mut Ui) -> Option<PickerResult> {
        self.show_picker(ui, None)
    }

    /// Shows Recent Colors below the value fields. Supply the host's colors
    /// newest first. A swatch sets the draft RGB and keeps the starting alpha.
    /// A pick on the ACI tab switches to RGB. The host keeps its recent list.
    pub fn show_with_recent(&mut self, ui: &mut Ui, recent: &[Color32]) -> Option<PickerResult> {
        self.show_picker(ui, Some(recent))
    }

    fn show_picker(&mut self, ui: &mut Ui, recent: Option<&[Color32]>) -> Option<PickerResult> {
        let available = ui.available_rect_before_wrap();
        let [width, height] = if recent.is_some() {
            DEFAULT_WINDOW_SIZE_WITH_RECENT
        } else {
            DEFAULT_WINDOW_SIZE
        };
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
            if self.reset_values {
                // A field skipped for a pass drops its held draft on reuse.
                // Alternate IDs so repeated starts reuse the same UI storage.
                let fresh = if self.value_id == self.id {
                    self.id.with("restart")
                } else {
                    self.id
                };
                fields::restart_values(ui, self.value_id, fresh);
                self.value_id = fresh;
                self.reset_values = false;
            }
            // Check focus before a value field handles Enter and loses focus.
            let (enter, escape) = self.shortcuts(ui, window);
            let (output, rejected) = self.show_layout(ui, window, recent);
            if let Some(zoom) = output.zoom {
                self.zoom = zoom;
                // The scroll limits depend on the manager's live zoom.
                ui.ctx().request_repaint();
            }
            if enter || escape {
                let key = if escape { Key::Escape } else { Key::Enter };
                ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
            }
            if escape || output.close {
                Some(PickerResult::Cancelled)
            } else {
                (output.primary || (enter && !rejected)).then(|| PickerResult::Picked(self.color()))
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
        let apply_target = |id| fields::takes_apply_shortcut(self.id, self.value_id, id);
        let focus_here = focused.is_some_and(|id| {
            apply_target(id)
                || ctx.read_response(id).is_some_and(|response| {
                    response.layer_id == ui.layer_id()
                        && response.interact_rect.is_positive()
                        && rect.intersects(response.interact_rect)
                })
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
            (
                focused.is_none_or(apply_target) && pressed(Key::Enter),
                pressed(Key::Escape),
            )
        })
    }

    fn show_layout(
        &mut self,
        ui: &mut Ui,
        window: Rect,
        recent: Option<&[Color32]>,
    ) -> (ManagerOutput, bool) {
        let scale = current_text_scale(ui) * self.zoom;
        let mut minimum = min_window_size() * scale;
        let size = window.size();
        // At narrower widths the value row can use two lines.
        let wrap_height = fields::VALUE_ROW_H * scale + ui.spacing().item_spacing.y * self.zoom;
        let mut min_width = MIN_REFLOW_WIDTH * scale;
        if recent.is_some() {
            // Measure with the zoom the manager will use for the swatches.
            let style = ui.style().clone();
            crate::window_zoom::apply(ui, self.zoom);
            let strip = fields::recent_strip_size(ui, scale);
            ui.set_style(style);
            minimum.y += strip.y + ROW_GAP * scale;
            min_width = min_width.max(strip.x + 2.0 * manager_window::MARGIN * scale);
        }
        let min_height = |width| {
            if width < minimum.x {
                minimum.y + wrap_height
            } else {
                minimum.y
            }
        };
        if size.x >= min_width && size.y >= min_height(size.x) {
            return self.show_contents(ui, window, recent);
        }

        let plain = ui.style().clone();
        manager_window::scroll_style(ui, scale);
        ScrollArea::both()
            .id_salt(self.id.with("scroll"))
            .auto_shrink(false)
            .min_scrolled_width(0.0)
            .min_scrolled_height(0.0)
            .show_viewport(ui, |ui, viewport| {
                // The solid scrollbars take space away from the viewport.
                // Size the content against the remaining space.
                ui.set_style(plain);
                let viewport = viewport.size();
                let width = viewport.x.max(min_width);
                let size = egui::vec2(width, viewport.y.max(min_height(width)));
                let canvas = Rect::from_min_size(ui.available_rect_before_wrap().min, size);
                self.show_contents(ui, canvas, recent)
            })
            .inner
    }

    fn show_contents(
        &mut self,
        ui: &mut Ui,
        canvas: Rect,
        recent: Option<&[Color32]>,
    ) -> (ManagerOutput, bool) {
        let mut rejected = false;
        let output = ui
            .scope_builder(UiBuilder::new().max_rect(canvas), |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(canvas));
                ManagerWindow::new(self.id, self.zoom)
                    .footer(Footer {
                        close: "Cancel",
                        ask_on_close: false,
                        ..Footer::default()
                    })
                    .show(ui, |ui, body| {
                        let content =
                            Rect::from_min_max(canvas.min, body.parts().footer.right_top());
                        rejected = self.show_body(ui, content, recent);
                        BodyState {
                            ready: true,
                            ..BodyState::default()
                        }
                    })
            })
            .inner;
        (output, rejected)
    }

    // Returns whether a completed value edit was rejected.
    fn show_body(&mut self, ui: &mut Ui, content: Rect, recent: Option<&[Color32]>) -> bool {
        let scale = current_text_scale(ui);
        let margin = manager_window::MARGIN * scale;
        let left = content.left() + margin;
        let right = content.right() - margin;
        let top = content.top() + margin;
        let bottom = content.bottom() - ROW_GAP * scale;
        if right <= left || bottom <= top {
            return false;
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
        let recent_area = recent.map(|colors| {
            let top = bottom - fields::recent_strip_size(&body, scale).y;
            let area = Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom));
            (colors, area)
        });
        let value_bottom = recent_area.map_or(bottom, |(_, rect)| rect.top() - ROW_GAP * scale);
        let value_top = value_bottom - values.height;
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
            Pos2::new(right, value_bottom),
        )));
        let edit = values.show(&mut row, self.value_id, rgb, self.aci_index(rgb));
        let rejected = matches!(edit, Some(fields::ValueEdit::Rejected));
        if let Some(edit) = edit {
            match edit {
                fields::ValueEdit::Rgb(rgb) => self.edit_rgb(rgb),
                fields::ValueEdit::Aci(index) => self.edit_aci(index),
                fields::ValueEdit::Rejected => {}
            }
        }
        if let Some((colors, area)) = recent_area {
            let mut strip = body.new_child(UiBuilder::new().max_rect(area));
            if let Some(rgb) = fields::recent_colors_strip(&mut strip, colors, scale) {
                self.edit_rgb(rgb);
            }
        }
        if previous != (self.page, self.hsv, self.aci) {
            ui.ctx().request_repaint();
        }
        rejected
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

    /// Returns the current draft for a live preview, with the same alpha and
    /// rounding as [`PickerResult::Picked`].
    pub fn color(&self) -> Color32 {
        let rgb = self.rgb();
        if rgb == color_rgb(self.start) {
            return self.start;
        }
        Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], self.start.a())
    }
}

fn starting_color(start: Color32) -> Color32 {
    if start.a() == 0 {
        rgb_color([start.r(), start.g(), start.b()])
    } else {
        start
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
