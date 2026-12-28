//! A scratch color editor for an egui window or panel.
//!
//! The host owns the surface and its data: it passes plain values in and gets
//! plain results back. A plain [`ColorPicker::show`] is only the editor. The
//! parts a drawing app needs (a status line, the rounding question, a footer
//! action, and the recent and saved color strips) come in through
//! [`PickerOptions`] and [`ColorPicker::show_with`].

pub mod aci;
mod clipboard;
mod controls;
pub mod crayon_box;
mod fields;
mod inline;
mod options;
mod strips;
#[cfg(test)]
mod tests;

pub use inline::inline_picker;
pub use options::{Contextual, LinkAnswer, PickerOptions, PickerOutput, PickerTab, SavedColor};

use std::sync::atomic::{AtomicUsize, Ordering};

use egui::{Color32, Id, Key, Pos2, Rect, RichText, ScrollArea, Ui, UiBuilder, Vec2};

use crate::manager_window::{self, BodyState, Footer, FooterHints, ManagerOutput, ManagerWindow};
use crate::theme::current_text_scale;
use controls::Hsv;

/// Suggested content size at 100% text scale, in points.
pub const DEFAULT_WINDOW_SIZE: [f32; 2] = [480.0, 489.0];
/// Suggested size with Recent Colors at 100% text scale, in points.
/// The extra height leaves the pick area the same size, and 2 points more
/// let the Recent strip clear the footer (489 + 47 + 2 = 538).
pub const DEFAULT_WINDOW_SIZE_WITH_RECENT: [f32; 2] = [
    DEFAULT_WINDOW_SIZE[0],
    DEFAULT_WINDOW_SIZE[1] + RECENT_EXTRA_HEIGHT + 2.0,
];
/// Suggested size with a status line, Recent Colors, and Saved Colors at 100%
/// text scale, in points.
pub const DEFAULT_FULL_WINDOW_SIZE: [f32; 2] = [
    DEFAULT_WINDOW_SIZE[0],
    DEFAULT_WINDOW_SIZE[1] + RECENT_EXTRA_HEIGHT + STATUS_ROW_H + SAVED_EXTRA_HEIGHT,
];
const STATUS_ROW_H: f32 = 20.0;
const TAB_STRIP_H: f32 = 32.0;
const FRAME_MARGIN: f32 = 14.0;
const PREV_NEW_H: f32 = 44.0;
const PREV_NEW_BOX_H: f32 = 28.0;
const PREV_NEW_GAP: f32 = 14.0;
const PAGE_GAP: f32 = 8.0;
const NAME_ROW_H: f32 = 20.0;
const MIN_PICK_AREA_H: f32 = 150.0;
const ROW_GAP: f32 = 6.0;
const RECENT_EXTRA_HEIGHT: f32 = ROW_GAP + strips::HEADING_H + crate::swatch::SWATCH_SIZE.y;
/// Between Recent Colors and Saved Colors.
const STRIP_GAP: f32 = 10.0;
const SAVED_EXTRA_HEIGHT: f32 =
    STRIP_GAP + strips::HEADING_H + 2.0 * crate::swatch::SWATCH_SIZE.y + strips::SAVED_GAP;
// At this width the ACI value can wrap to its own line, and the tabs and page
// controls still fit.
const MIN_REFLOW_WIDTH: f32 = 384.0;
const QUESTION: &str =
    "This color has no exact ACI equivalent -- staying synced rounds to the nearest palette entry.";
/// What an open question got this frame: `Some(None)` is Back.
type Answer = Option<Option<LinkAnswer>>;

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
/// It is the plain minimum plus the Recent strip, and 2 points more so the
/// strip clears the footer (the same 2 points as the suggested size).
/// The host multiplies this size by its text scale when sizing the window.
pub fn min_window_size_with_recent() -> Vec2 {
    min_window_size() + egui::vec2(0.0, RECENT_EXTRA_HEIGHT + 2.0)
}

/// Minimum content size with a status line, Recent Colors, and Saved Colors at
/// 100% text scale, in points.
pub fn full_min_window_size() -> Vec2 {
    min_window_size_with_recent() + egui::vec2(0.0, STATUS_ROW_H + SAVED_EXTRA_HEIGHT)
}

/// The pick area's floor at 100% text scale, in points. Before a window
/// scrolls, the pick area may shrink from its usual minimum to this.
const PICK_FLOOR_H: f32 = 96.0;
/// The notebook tab padding at 100%: 10 across and 6 up and down.
const TAB_PAD: Vec2 = Vec2::new(10.0, 6.0);

/// Where the page's rows sit below the tabs, measured the way `show_body`
/// lays them out. A window that holds `needed` shows every supplied swatch
/// above the footer; a shorter one scrolls.
struct PageRows {
    /// From the top of the body to the page frame's top edge.
    top: f32,
    /// The least the page frame gets, with the Crayon name's room.
    floor: f32,
    /// From the frame's bottom edge to the bottom of the last swatch.
    below: f32,
}

impl PageRows {
    fn measure(
        ui: &Ui,
        width: f32,
        scale: f32,
        options: &PickerOptions<'_>,
        crayon: bool,
    ) -> Self {
        let gap = ui.spacing().item_spacing.y;
        let row_gap = ROW_GAP * scale;
        let status = if options.status.is_some() {
            let font = egui::TextStyle::Small.resolve(ui.style());
            ui.ctx().fonts_mut(|fonts| fonts.row_height(&font)) + gap
        } else {
            0.0
        };
        // The tabs keep their size at every zoom; see `show_tabs`.
        let tab = ui
            .ctx()
            .fonts_mut(|fonts| fonts.row_height(&egui::FontId::default()))
            + 2.0 * TAB_PAD.y
            + gap;
        let name = if crayon { NAME_ROW_H * scale } else { 0.0 };
        let value = fields::ValueRow::new(ui, width, scale).height;
        // The value row's own spacing below it counts only when a strip follows.
        let mut below = gap + row_gap + name + value;
        if options.recent.is_some() {
            below += gap + row_gap + strips::recent_flow(ui, scale);
        }
        if options.saved.is_some() {
            below += if options.recent.is_some() {
                STRIP_GAP * scale
            } else {
                gap + row_gap
            };
            below += strips::saved_flow(ui, scale);
        }
        let name_spare = NAME_ROW_H * scale - name;
        Self {
            top: status + tab,
            floor: (2.0 * FRAME_MARGIN + PREV_NEW_H + PAGE_GAP + PICK_FLOOR_H) * scale
                + name_spare,
            below,
        }
    }

    /// The body's height that shows every supplied row, with the frame at its floor.
    fn needed(&self, margin: f32) -> f32 {
        margin + self.top + self.floor + self.below
    }
}

/// The result the host receives when the user finishes editing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PickerResult {
    /// The edited color, with the starting alpha. Partial alpha rounds the
    /// stored RGB channels during premultiplication, and zero alpha loses
    /// them: [`PickerOutput::rgba`] keeps both exact.
    Picked(Color32),
    /// The user discarded the edit.
    Cancelled,
}

/// The starting color, draft, and view state for one color editor.
pub struct ColorPicker {
    id: Id,
    value_id: Id,
    reset_values: bool,
    start: Color32,
    start_rgb: [u8; 3],
    alpha: u8,
    page: PickerTab,
    hsv: Hsv,
    /// The palette index picked on the grid or typed in the ACI field. Apply
    /// on the ACI tab sends it, so it is kept apart from the color.
    aci: Option<u8>,
    /// The color Apply is asking about before it is rounded.
    pending: Option<[u8; 3]>,
    /// A pin change from this frame's strip, on its way to the output.
    pin: Option<SavedColor>,
    zoom: f32,
}

impl ColorPicker {
    /// Starts an edit with the RGB and alpha of `start`. The alpha is kept on
    /// the result, zero included.
    pub fn new(start: Color32) -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let id = Id::unique((
            "spatial_ui_kit_color_picker",
            NEXT_ID.fetch_add(1, Ordering::Relaxed),
        ));
        let [r, g, b, alpha] = start.to_srgba_unmultiplied();
        Self {
            id,
            value_id: id,
            reset_values: false,
            start,
            start_rgb: [r, g, b],
            alpha,
            page: PickerTab::Rgb,
            hsv: Hsv::from_rgb(rgb_as_f32([r, g, b])),
            aci: None,
            pending: None,
            pin: None,
            zoom: 1.0,
        }
    }

    /// [`Self::new`] for a host that keeps unmultiplied channels, so the RGB
    /// survives a low or zero alpha.
    pub fn from_rgba_unmultiplied([r, g, b, a]: [u8; 4]) -> Self {
        let mut picker = Self::new(rgb_color([r, g, b]));
        picker.set_start_rgba_unmultiplied([r, g, b, a]);
        picker
    }

    /// Starts a new edit in this picker, keeping the selected tab and zoom.
    /// Previous and New both become `start`. Any unfinished value entry and
    /// open question are discarded.
    pub fn set_start(&mut self, start: Color32) {
        let [r, g, b, alpha] = start.to_srgba_unmultiplied();
        self.start = start;
        self.start_rgb = [r, g, b];
        self.alpha = alpha;
        self.preset(self.page, start);
    }

    /// [`Self::set_start`] for a host that keeps unmultiplied channels, so the
    /// RGB survives a low or zero alpha.
    pub fn set_start_rgba_unmultiplied(&mut self, [r, g, b, a]: [u8; 4]) {
        self.start = rgba_color([r, g, b], a);
        self.start_rgb = [r, g, b];
        self.alpha = a;
        self.preset(self.page, rgb_color([r, g, b]));
    }

    /// Opens `tab` with `color` as the draft, as if the user had picked it
    /// there. Previous and the alpha do not change.
    pub fn preset(&mut self, tab: PickerTab, color: Color32) {
        let rgb = color_rgb(color);
        // On the ACI tab, Apply needs an index. Keep the one this picker last
        // picked when it still names this color; otherwise use the exact
        // palette entry, and none for a color the palette does not have.
        let kept = self
            .aci
            .filter(|&index| aci::aci_to_rgb(index) == Some((rgb[0], rgb[1], rgb[2])));
        self.aci = match tab {
            PickerTab::Aci => kept.or_else(|| exact_aci(rgb)),
            _ => kept,
        };
        self.page = tab;
        self.hsv = Hsv::from_rgb(rgb_as_f32(rgb));
        self.pending = None;
        self.reset_values = true;
    }

    /// The window zoom, for the host to save.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Restores a saved window zoom. A value that is not a positive number is
    /// 100%; anything else is kept inside the zoom range.
    pub fn set_zoom(&mut self, zoom: f32) {
        let range = crate::window_zoom::RANGE;
        self.zoom = if zoom > 0.0 {
            zoom.clamp(*range.start(), *range.end())
        } else {
            1.0
        };
    }

    /// Fills the host's available window or panel content area.
    ///
    /// Apply gives `Picked`; Cancel or Escape gives `Cancelled`. Escape first
    /// closes an open menu or dropdown. Enter acts on the focused control
    /// only. The picker stays usable after Apply. Call [`Self::set_start`] to
    /// begin another edit in the same picker.
    pub fn show(&mut self, ui: &mut Ui) -> Option<PickerResult> {
        self.show_with(ui, &PickerOptions::default()).result
    }

    /// Shows Recent Colors below the value fields. Supply the host's colors
    /// newest first. A swatch sets the draft RGB and keeps the starting alpha.
    /// A pick on the ACI tab switches to RGB. The host keeps its recent list.
    pub fn show_with_recent(&mut self, ui: &mut Ui, recent: &[Color32]) -> Option<PickerResult> {
        self.show_with(ui, &PickerOptions::default().recent(recent))
            .result
    }

    /// [`Self::show`] with the host's parts, reporting everything the user did.
    pub fn show_with(&mut self, ui: &mut Ui, options: &PickerOptions<'_>) -> PickerOutput {
        let mut out = PickerOutput::default();
        let available = ui.available_rect_before_wrap();
        let [width, height] = if options.saved.is_some() {
            DEFAULT_FULL_WINDOW_SIZE
        } else if options.recent.is_some() {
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
            return out;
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
            let escape = self.escape_pressed(ui, window);
            let asking = self.pending;
            let (output, answer) = self.show_window(ui, window, options);
            out.pin = self.pin.take();
            if let Some(zoom) = output.zoom {
                self.zoom = zoom;
                out.zoom = Some(zoom);
                // The scroll limits depend on the manager's live zoom.
                ui.ctx().request_repaint();
            }
            if escape {
                ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape));
                self.pending = None;
                out.result = Some(PickerResult::Cancelled);
            } else if let Some(rgb) = asking {
                // The question covers the footer, so nothing under it counts.
                if let Some(answer) = answer {
                    self.pending = None;
                    if let Some(link) = answer {
                        out.link = Some(link);
                        self.pick(rgb, &mut out);
                    }
                    ui.ctx().request_repaint();
                }
            } else if output.close {
                out.result = Some(PickerResult::Cancelled);
            } else if output.primary {
                self.apply(ui, options, &mut out);
            } else {
                out.contextual = output.leading;
            }
        });
        out
    }

    /// The footer's Apply: the palette index on the ACI tab, the color on the
    /// others, asking first when a linked color would have to be rounded.
    fn apply(&mut self, ui: &Ui, options: &PickerOptions<'_>, out: &mut PickerOutput) {
        if self.page == PickerTab::Aci {
            if let Some((index, (r, g, b))) = self
                .aci
                .and_then(|index| Some((index, aci::aci_to_rgb(index)?)))
            {
                out.aci = Some(index);
                self.pick([r, g, b], out);
            }
        } else if options.linked && exact_aci(self.rgb()).is_none() {
            self.pending = Some(self.rgb());
            ui.ctx().request_repaint();
        } else {
            self.pick(self.rgb(), out);
        }
    }

    fn pick(&self, rgb: [u8; 3], out: &mut PickerOutput) {
        let [r, g, b] = rgb;
        out.rgba = Some([r, g, b, self.alpha]);
        out.result = Some(PickerResult::Picked(self.with_alpha(rgb)));
    }

    fn with_alpha(&self, rgb: [u8; 3]) -> Color32 {
        if rgb == self.start_rgb {
            return self.start;
        }
        rgba_color(rgb, self.alpha)
    }

    /// Whether Escape is for this picker this frame.
    fn escape_pressed(&self, ui: &Ui, rect: Rect) -> bool {
        if !ui.is_enabled() {
            return false;
        }
        let ctx = ui.ctx();
        let key = Id::unique(("color_picker_keyboard_owner", ctx.viewport_id()));
        let frame = ctx.cumulative_frame_nr();
        let owner = ui.data(|data| data.get_temp::<(Id, u64)>(key));
        let focused = ui.memory(|memory| memory.focused());
        let focus_here = focused.is_some_and(|id| {
            fields::is_value_field(self.value_id, id)
                || ctx.read_response(id).is_some_and(|response| {
                    response.layer_id == ui.layer_id()
                        && response.interact_rect.is_positive()
                        && rect.intersects(response.interact_rect)
                })
        });
        let clicked_here = ui.rect_contains_pointer(rect) && ui.input(|i| i.pointer.any_pressed());
        // A viewport can have more than one picker. Use focus or the last
        // click to route Escape, including when Escape has cleared focus.
        let owns_keys = focus_here
            || clicked_here
            || (focused.is_none()
                && owner.is_none_or(|(id, seen)| id == self.id || seen.saturating_add(1) < frame));
        if !owns_keys {
            return false;
        }
        ui.data_mut(|data| data.insert_temp(key, (self.id, frame)));
        if egui::Popup::is_any_open(ctx)
            || crate::dropdown::dropdown_owns_escape(ctx)
            || crate::popup::popup_owns_escape(ctx)
        {
            return false;
        }
        ui.input(|input| input.key_pressed(Key::Escape))
    }

    /// Draws the window. The second value is the answer to an open question:
    /// `Some(None)` is Back. The footer stays at the window's bottom edge;
    /// only the body above it scrolls.
    fn show_window(
        &mut self,
        ui: &mut Ui,
        window: Rect,
        options: &PickerOptions<'_>,
    ) -> (ManagerOutput, Answer) {
        let asking = self.pending.is_some();
        ui.scope_builder(UiBuilder::new().max_rect(window), |ui| {
            let mut footer = Rect::NOTHING;
            let output = ManagerWindow::new(self.id, self.zoom)
                .footer(Footer {
                    leading: options.contextual.map(|action| action.label),
                    close: "Cancel",
                    ask_on_close: false,
                    ..Footer::default()
                })
                .footer_hints(FooterHints {
                    leading: options.contextual.map(|action| action.hint),
                    ..FooterHints::default()
                })
                .show(ui, |ui, body| {
                    footer = body.parts().footer;
                    let content = Rect::from_min_max(window.min, footer.right_top());
                    self.show_scrolled(ui, content, body.scale(), options);
                    BodyState {
                        ready: !asking,
                        ..BodyState::default()
                    }
                });
            let zoom = output.zoom.unwrap_or(self.zoom);
            let answer = asking.then(|| self.question(ui, footer, zoom)).flatten();
            (output, answer)
        })
        .inner
    }

    /// The body, scrolled when `content` is too small for it. `ui` already
    /// carries the zoom, and `scale` is its live text scale.
    fn show_scrolled(
        &mut self,
        ui: &mut Ui,
        content: Rect,
        scale: f32,
        options: &PickerOptions<'_>,
    ) {
        if !content.is_positive() {
            return;
        }
        let margin = manager_window::MARGIN * scale;
        let crayon = self.page == PickerTab::Crayon;
        let rows = PageRows::measure(ui, content.width() - 2.0 * margin, scale, options, crayon);
        // Narrower than the reflowed layout scrolls sideways; the default
        // width never does.
        if content.width() >= MIN_REFLOW_WIDTH * scale && content.height() >= rows.needed(margin)
        {
            self.show_body(ui, content, options);
            return;
        }

        let mut area = ui.new_child(UiBuilder::new().max_rect(content));
        area.set_clip_rect(ui.clip_rect().intersect(content));
        let plain = area.style().clone();
        manager_window::scroll_style(&mut area, scale);
        // Only a window narrower than the reflow width, measured before any
        // scrollbar, may scroll sideways. Any other window scrolls vertically.
        let narrow = content.width() < MIN_REFLOW_WIDTH * scale;
        let scroll = if narrow {
            ScrollArea::both()
        } else {
            ScrollArea::vertical()
        };
        scroll
            .id_salt(self.id.with("scroll"))
            .auto_shrink(false)
            .min_scrolled_width(0.0)
            .min_scrolled_height(0.0)
            .show_viewport(&mut area, |ui, viewport| {
                // The solid scrollbars take space away from the viewport.
                // Size the content against the remaining space.
                ui.set_style(plain);
                let viewport = viewport.size();
                let width = if narrow {
                    viewport.x.max(MIN_REFLOW_WIDTH * scale)
                } else {
                    viewport.x
                };
                // The canvas is as tall as the page needs, so the last row
                // is reached by scrolling to the bottom.
                let canvas_rows = PageRows::measure(
                    ui,
                    width - 2.0 * margin,
                    scale,
                    options,
                    crayon,
                );
                let size = egui::vec2(width, viewport.y.max(canvas_rows.needed(margin)));
                let canvas = Rect::from_min_size(ui.available_rect_before_wrap().min, size);
                ui.allocate_rect(canvas, egui::Sense::hover());
                self.show_body(ui, canvas, options);
            });
    }

    /// The question Apply asked: the color has no exact ACI equivalent while
    /// the field is linked. It covers the footer, so only its three answers
    /// can be clicked.
    fn question(&self, ui: &mut Ui, footer: Rect, zoom: f32) -> Answer {
        // The footer is measured at the window's zoom, so the band is too.
        let style = ui.style().clone();
        crate::window_zoom::apply(ui, zoom);
        let answer = self.question_band(ui, footer);
        ui.set_style(style);
        answer
    }

    fn question_band(&self, ui: &mut Ui, footer: Rect) -> Answer {
        let scale = current_text_scale(ui);
        // Swallows every click under the band. The answers are drawn after
        // it, so they win where they overlap it.
        ui.interact(
            footer,
            self.id.with("question"),
            egui::Sense::click_and_drag(),
        );
        ui.painter()
            .rect_filled(footer, 0.0, ui.visuals().panel_fill);
        ui.painter().hline(
            footer.x_range(),
            footer.top(),
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
        ui.painter().text(
            footer.min + egui::vec2(24.0, 12.0) * scale,
            egui::Align2::LEFT_CENTER,
            QUESTION,
            egui::FontId::proportional(11.0 * scale),
            ui.visuals().weak_text_color(),
        );
        let row = Rect::from_min_size(
            footer.min + egui::vec2(24.0, 24.0) * scale,
            egui::vec2(footer.width() - 48.0 * scale, 22.0 * scale),
        );
        let builder = UiBuilder::new()
            .max_rect(row)
            .layout(egui::Layout::left_to_right(egui::Align::Center));
        ui.scope_builder(builder, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0 * scale;
            let mut answer = None;
            if ui.button("Stay Synced (round)").clicked() {
                answer = Some(Some(LinkAnswer::StaySynced));
            }
            if ui.button("Unlink").clicked() {
                answer = Some(Some(LinkAnswer::Unlink));
            }
            if ui.button("Back").clicked() {
                answer = Some(None);
            }
            answer
        })
        .inner
    }

    /// The page between the window margin and the footer: status, tabs, the
    /// framed tab page, the value row, and the color strips.
    fn show_body(&mut self, ui: &mut Ui, content: Rect, options: &PickerOptions<'_>) {
        let scale = current_text_scale(ui);
        let margin = manager_window::MARGIN * scale;
        let area = Rect::from_min_max(
            content.min + Vec2::splat(margin),
            Pos2::new(content.right() - margin, content.bottom()),
        );
        if !area.is_positive() {
            return;
        }
        let before = (self.page, self.hsv, self.aci);
        let mut body = ui.new_child(UiBuilder::new().max_rect(area));
        body.set_clip_rect(ui.clip_rect().intersect(content));
        let (left, width) = (area.left(), area.width());
        let row = |top: f32, height: f32| {
            Rect::from_min_size(Pos2::new(left, top), egui::vec2(width, height))
        };
        // Each row sits one item spacing below the row above it, and the
        // original's 6 point gaps are added on top, so every place below
        // follows the original page's own spacing.
        let gap = body.spacing().item_spacing.y;
        let row_gap = ROW_GAP * scale;

        let mut top = area.top();
        if let Some(status) = options.status {
            body.label(RichText::new(status).small().weak());
            top = body.min_rect().bottom() + gap;
        }
        // The tabs keep their size at every zoom, and start at the top of
        // the body. The page starts one spacing below the tabs.
        let (active_tab, tab_height) = show_tabs(&mut body, Pos2::new(left, top), &mut self.page);
        top += tab_height + gap;

        // The page's height comes from the fixed budget, the same one the
        // original used: everything under the page is a constant height, so
        // the page does not move as the tabs switch. The rows under it are
        // placed from their real heights below.
        let values = fields::ValueRow::new(&body, width, scale);
        let value_height = values.height;
        let recent_budget = options.recent.map(|_| strips::recent_size(&body, scale).y);
        let saved_budget = options.saved.map(|_| strips::saved_height(&body, scale));
        let strip_gap = |first: bool| if first { row_gap } else { STRIP_GAP * scale };
        // A wrapped value row is two lines, and the budget counts both.
        let value_budget = if values.wraps() {
            value_height
        } else {
            fields::VALUE_ROW_H * scale
        };
        let mut below = 2.0 * row_gap + value_budget;
        if let Some(height) = recent_budget {
            below += strip_gap(true) + height;
        }
        if let Some(height) = saved_budget {
            below += strip_gap(recent_budget.is_none()) + height;
        }
        // Only the Crayon tab has a name line; on the others the page takes
        // that height too, so the value row stays put as the tabs switch.
        let name_height = if self.page == PickerTab::Crayon {
            NAME_ROW_H * scale
        } else {
            0.0
        };
        let status = if options.reserves_status() {
            STATUS_ROW_H * scale
        } else {
            0.0
        };
        // The budget keeps the tab strip at its 100% size, as the tabs are
        // drawn at every zoom. The frame gives way to the rows under it only
        // when they would run under the footer, and never below its floor.
        let rows = PageRows::measure(
            &body,
            width,
            scale,
            options,
            self.page == PickerTab::Crayon,
        );
        let page_budget = area.height() - status - TAB_STRIP_H - below - NAME_ROW_H * scale;
        let budget = page_budget + NAME_ROW_H * scale - name_height;
        let room = area.bottom() - rows.below - top;
        let frame_height = budget.min(room).max(rows.floor);
        let frame = row(top, frame_height);
        if frame.is_positive() {
            paint_page_frame(&body, frame, active_tab, scale);
        }
        let inner = frame.shrink(FRAME_MARGIN * scale);
        if inner.width() > 0.0 && inner.height() > PREV_NEW_H * scale {
            let mut page = body.new_child(UiBuilder::new().max_rect(inner));
            page.set_clip_rect(page.clip_rect().intersect(inner));
            fields::previous_new(&mut page, self, scale, options.clipboard);
            page.add_space(
                if self.page == PickerTab::Crayon {
                    6.0
                } else {
                    PAGE_GAP
                } * scale,
            );
            self.show_controls(&mut page, scale);
        }
        top = frame.bottom() + gap + row_gap;

        if self.page == PickerTab::Crayon {
            fields::crayon_name(&mut body, row(top, name_height), rgb_color(self.rgb()));
            top += name_height;
        }
        let rgb = self.rgb();
        let index = if self.page == PickerTab::Aci {
            self.aci
        } else {
            exact_aci(rgb)
        };
        let mut line = body.new_child(UiBuilder::new().max_rect(row(top, value_height)));
        match values.show(&mut line, self.value_id, rgb, index) {
            Some(fields::ValueEdit::Rgb(rgb)) => self.edit_rgb(rgb),
            Some(fields::ValueEdit::Aci(index)) => self.edit_aci(index),
            None => {}
        }
        top += value_height + gap + row_gap;

        if let Some(colors) = options.recent {
            let height = strips::recent_flow(&body, scale);
            let mut strip = body.new_child(UiBuilder::new().max_rect(row(top, height)));
            if let Some(rgb) = strips::recent(&mut strip, colors, scale) {
                self.edit_rgb(rgb);
            }
            top += height;
        }
        if let Some(colors) = options.saved {
            if options.recent.is_some() {
                top += STRIP_GAP * scale;
            }
            let height = strips::saved_flow(&body, scale);
            let mut strip = body.new_child(UiBuilder::new().max_rect(row(top, height)));
            let used = strips::saved(&mut strip, colors, self.rgb(), scale);
            if let Some(rgb) = used.picked {
                self.edit_rgb(rgb);
            }
            self.pin = used.pin;
        }
        // The square and strips change the draft directly, not through
        // `edit_rgb`, so the index is checked once more after the page.
        self.sync_aci();
        if before != (self.page, self.hsv, self.aci) {
            ui.ctx().request_repaint();
        }
    }

    fn show_controls(&mut self, ui: &mut Ui, scale: f32) {
        let size = ui.available_size();
        if size.x <= 0.0 || size.y <= 0.0 {
            return;
        }
        match self.page {
            PickerTab::Rgb => {
                let gap = 6.0 * scale;
                let bar = 16.0 * scale;
                let height = size.y - gap - bar - ui.spacing().item_spacing.y;
                if height > 0.0 {
                    controls::sv_picker(ui, egui::vec2(size.x, height), &mut self.hsv);
                    ui.add_space(gap);
                    controls::hue_bar(ui, egui::vec2(size.x, bar), &mut self.hsv.h);
                }
            }
            PickerTab::Hsv => controls::hsv_main(ui, size, &mut self.hsv),
            PickerTab::Aci => {
                let grid = size - egui::vec2(0.0, 2.0 * ui.spacing().item_spacing.y);
                if let Some(index) = controls::aci_grid(ui, grid, self.aci) {
                    self.edit_aci(index);
                }
            }
            PickerTab::Crayon => {
                if let Some(color) = crayon_box::show(ui, size, scale, rgb_color(self.rgb())) {
                    self.edit_rgb(color_rgb(color));
                }
            }
        }
    }

    fn edit_rgb(&mut self, rgb: [u8; 3]) {
        self.hsv = Hsv::from_rgb(rgb_as_f32(rgb));
        self.sync_aci();
        if self.page == PickerTab::Aci {
            self.page = PickerTab::Rgb;
        }
    }

    /// Keeps the ACI index only while it names the draft's color. Any other
    /// change, however it was made, takes the exact palette entry for the new
    /// color, or none when the palette has no exact match.
    fn sync_aci(&mut self) {
        let rgb = self.rgb();
        if self.aci.and_then(aci::aci_to_rgb) != Some((rgb[0], rgb[1], rgb[2])) {
            self.aci = exact_aci(rgb);
        }
    }

    fn edit_aci(&mut self, index: u8) {
        if let Some((r, g, b)) = aci::aci_to_rgb(index) {
            self.hsv = Hsv::from_rgb(rgb_as_f32([r, g, b]));
            self.aci = Some(index);
        }
    }

    fn rgb(&self) -> [u8; 3] {
        rgb01_to_u8(self.hsv.to_rgb())
    }

    /// Returns the current draft for a live preview, with the same alpha and
    /// rounding as [`PickerResult::Picked`].
    pub fn color(&self) -> Color32 {
        self.with_alpha(self.rgb())
    }
}

/// The palette index whose color is exactly `rgb`. A color between palette
/// entries has none, rather than a rounded neighbor.
fn exact_aci([r, g, b]: [u8; 3]) -> Option<u8> {
    let nearest = aci::rgb_to_nearest_aci((r, g, b));
    (aci::aci_to_rgb(nearest) == Some((r, g, b))).then_some(nearest)
}

fn rgba_color([r, g, b]: [u8; 3], alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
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

/// The notebook tabs, as the original drew them: the default font, 10 by 6
/// points of padding, 2 points between tabs, and a 6 point top corner. None
/// of it scales with the window's zoom, so the tab row keeps its size, and
/// the tabs start at `origin`, the top of the body. Returns the open tab's rectangle and the height of the row.
fn show_tabs(ui: &mut Ui, origin: Pos2, page: &mut PickerTab) -> (Rect, f32) {
    const SPACING: f32 = 2.0;
    let mut x = origin.x;
    let tabs = [
        (PickerTab::Rgb, "RGB"),
        (PickerTab::Hsv, "HSV"),
        (PickerTab::Aci, "ACI"),
        (PickerTab::Crayon, "Crayon"),
    ]
    .map(|(tab, label)| {
        let galley = ui.painter().layout_no_wrap(
            label.to_owned(),
            egui::FontId::default(),
            ui.visuals().text_color(),
        );
        let size = galley.size() + TAB_PAD * 2.0;
        let rect = Rect::from_min_size(Pos2::new(x, origin.y), size);
        let response = ui.interact(
            rect,
            ui.scope_id().with(("tab", label)),
            egui::Sense::click(),
        );
        if response.clicked() {
            *page = tab;
        }
        x += size.x + SPACING;
        (tab, label, response, galley)
    });
    let height = tabs[0].2.rect.height();

    let mut active = Rect::NOTHING;
    let visuals = ui.visuals();
    let mut corners = crate::connected_tabs::TAB_CORNER_RADIUS;
    corners.nw = 6;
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
        // The open tab shows no line where it joins the page: its own fill
        // covers its bottom edge, as the original attached tab did.
        if selected {
            let seam = Rect::from_min_max(
                Pos2::new(rect.left() + 1.0, rect.bottom() - 1.0),
                Pos2::new(rect.right() - 1.0, rect.bottom() + 2.0),
            );
            ui.painter().rect_filled(seam, 0.0, fill);
        }
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, ink);
    }
    (active, height)
}

/// The page frame, and its top line erased under the open tab, one point
/// either side, as the original page did. The tab's own seam covers its
/// bottom edge.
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
