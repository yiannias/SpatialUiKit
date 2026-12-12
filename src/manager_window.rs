//! The one manager window (One Look, Chris 2026-12-12): a framed list at the
//! left, a framed side at the right with the edited item's name above it, and a
//! footer across the whole window. Every number is in points at 100% zoom and
//! scales with the window's own zoom.
//!
//! ```text
//! 24 | Dimension Styles        14 | Default                        | 24
//!    | [search]      [view]       | [preview]
//!    | rows                       | settings, scroll bar inside
//!    | New  Copy  Delete          |
//! ---------------------------------------------------------------------
//!    100%  Ctrl +/-   message              [Reset]  [Close]  [Apply]
//! ```
//!
//! The behaviour is SDB's `panels::manager_chrome`, without its action types:
//! the window zooms with Ctrl +/-, Ctrl 0 and Ctrl+wheel ([`window_zoom`]); the
//! footer is drawn after the body, so the body says each frame whether Apply is
//! ready and whether anything is unsaved ([`BodyState`]); and closing with
//! unsaved edits, by Close or the window's own X ([`request_close`]), asks
//! first, with Enter and Esc both keeping the edits. What the user did comes
//! back in [`ManagerOutput`]; the host applies, closes and saves the zoom.

use egui::{
    Align, Align2, Button, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, Response,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};

use crate::sketch::{colors, StyleListMode};
use crate::tooltips::ResponseTooltipExt as _;
use crate::window_zoom;

/// The window margin.
pub const MARGIN: f32 = 24.0;
/// Between the columns, and between the content and the footer's line.
pub const GAP: f32 = 14.0;
/// The middle of the heading row, from the window's top.
pub const HEADING_Y: f32 = 24.0;
/// The top of the frames, from the window's top.
pub const FRAME_TOP: f32 = 42.0;
/// Corner radius of a frame.
pub const FRAME_RADIUS: f32 = 12.0;
/// The left list's width, its share of a small window, and its least width.
pub const LIST_WIDTH: f32 = 248.0;
pub const LIST_SHARE: f32 = 0.3;
pub const LIST_MIN_WIDTH: f32 = 180.0;
/// A list row, and the text in it and in a column heading.
pub const LIST_ROW: f32 = 22.0;
pub const LIST_TEXT: f32 = 13.7;
/// The name of the thing being edited. Nothing else in a window is this big.
pub const NAME_TEXT: f32 = 17.0;
/// The footer, from its line to the window's bottom.
pub const FOOTER_HEIGHT: f32 = 56.0;
/// A footer button, the gap between two, and the space under them.
pub const FOOTER_BUTTON: Vec2 = Vec2::new(120.0, 34.0);
pub const FOOTER_BUTTON_GAP: f32 = 8.0;
pub const FOOTER_BUTTON_BOTTOM: f32 = 12.0;
/// The scroll bar: its width, its space to the frame, and to the contents.
pub const SCROLL_BAR: f32 = 7.5;
pub const SCROLL_TO_FRAME: f32 = 6.5;
pub const SCROLL_TO_CONTENTS: f32 = 8.0;
/// The picked row's inset from the frame; the search row's inset.
const ROW_INSET: f32 = 7.0;
const SEARCH_INSET: f32 = 8.0;
/// A side's contents, in from its frame.
const SIDE_INSET: f32 = 14.0;
/// Between a preview and the frame under it.
const PREVIEW_GAP: f32 = 10.0;
/// A heading's indent from its frame.
const HEADING_INDENT: f32 = 6.0;

/// The question asked when a window closes with edits that were not applied.
pub const CLOSE_HEADING: &str = "Unsaved changes";
pub const CLOSE_QUESTION: &str = "Discard unapplied changes?";
pub const CLOSE_DISCARD: &str = "Discard";
pub const CLOSE_KEEP: &str = "Keep Editing";

/// Where the parts of a manager window go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ManagerLayout {
    /// The left column: the list's frame and the buttons under it.
    pub list: Rect,
    /// The right column, whose bottom is level with the list column's.
    pub side: Rect,
    /// The footer, across the whole window; its top edge is the line.
    pub footer: Rect,
}

/// Lays out a window filling `window` at `zoom`.
pub fn layout(window: Rect, zoom: f32) -> ManagerLayout {
    let footer_top = (window.bottom() - FOOTER_HEIGHT * zoom).max(window.top());
    let footer = Rect::from_min_max(Pos2::new(window.left(), footer_top), window.max);
    let (left, right) = (
        window.left() + MARGIN * zoom,
        window.right() - MARGIN * zoom,
    );
    let top = window.top() + FRAME_TOP * zoom;
    let bottom = (footer_top - GAP * zoom).max(top);
    let width = (window.width() * LIST_SHARE).clamp(LIST_MIN_WIDTH * zoom, LIST_WIDTH * zoom);
    let side_left = left + width + GAP * zoom;
    ManagerLayout {
        list: Rect::from_min_max(Pos2::new(left, top), Pos2::new(left + width, bottom)),
        side: Rect::from_min_max(
            Pos2::new(side_left, top),
            Pos2::new(right.max(side_left), bottom),
        ),
        footer,
    }
}

/// The footer's buttons and message.
#[derive(Clone, Copy, Debug)]
pub struct Footer<'a> {
    /// An optional third button, left of Close (Settings' Reset).
    pub leading: Option<&'a str>,
    /// The button that closes the window.
    pub close: &'a str,
    /// The main action at the far right; `None` when edits apply as they are
    /// made, and Close takes its place.
    pub primary: Option<&'a str>,
    /// Whether the close button asks about unsaved edits. A Cancel does not:
    /// it drops them on purpose. The window's own X always asks.
    pub ask_on_close: bool,
    /// Shown after the zoom text, muted.
    pub message: &'a str,
}

impl Default for Footer<'_> {
    fn default() -> Self {
        Self {
            leading: None,
            close: "Close",
            primary: Some("Apply"),
            ask_on_close: true,
            message: "",
        }
    }
}

/// What the body reports each frame.
#[derive(Clone, Debug, Default)]
pub struct BodyState {
    /// The main action can be pressed.
    pub ready: bool,
    /// Why it cannot, shown on hover. Empty for none.
    pub not_ready_hint: String,
    /// Something would be lost by closing. Usually the same as `ready`, but a
    /// window with one draft per style counts the styles not on show too.
    pub unsaved: bool,
}

/// What the user did this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ManagerOutput {
    /// The window's new zoom, to be saved.
    pub zoom: Option<f32>,
    /// The main action was pressed: commit the draft.
    pub primary: bool,
    /// The leading button was pressed.
    pub leading: bool,
    /// Close the window now. Any question has been answered.
    pub close: bool,
    /// With `close`: the user chose to lose the draft, so drop it.
    pub discard: bool,
}

/// A manager window. `id` is its own, the same each frame.
pub struct ManagerWindow<'a> {
    id: Id,
    saved_zoom: f32,
    footer: Footer<'a>,
    extra: Option<&'a mut dyn FnMut(&mut Ui)>,
}

impl<'a> ManagerWindow<'a> {
    /// A window drawn at `saved_zoom` (1.0 is 100%) until the user zooms.
    pub fn new(id: Id, saved_zoom: f32) -> Self {
        Self {
            id,
            saved_zoom,
            footer: Footer::default(),
            extra: None,
        }
    }

    /// Sets the footer's buttons and message.
    pub fn footer(mut self, footer: Footer<'a>) -> Self {
        self.footer = footer;
        self
    }

    /// Draws small controls in the footer, after the zoom text.
    pub fn footer_extra(mut self, extra: &'a mut dyn FnMut(&mut Ui)) -> Self {
        self.extra = Some(extra);
        self
    }

    /// Draws the window in all the room `ui` has left.
    pub fn show(
        self,
        ui: &mut Ui,
        body: impl FnOnce(&mut Ui, &mut ManagerBody) -> BodyState,
    ) -> ManagerOutput {
        let ManagerWindow {
            id,
            saved_zoom,
            footer,
            extra,
        } = self;
        let window = ui.available_rect_before_wrap();
        let zoom = window_zoom::input(ui, id, window, saved_zoom);
        let mut out = ManagerOutput {
            zoom: (zoom != saved_zoom).then_some(zoom),
            ..Default::default()
        };
        ui.scope_builder(UiBuilder::new().max_rect(window), |ui| {
            window_zoom::apply(ui, zoom);
            ui.painter()
                .rect_filled(window, 0.0, ui.visuals().panel_fill);
            let parts = layout(window, zoom);
            let mut contents = ManagerBody {
                id,
                zoom,
                parts,
                side_top: parts.side.top(),
                list_bottom: parts.list.bottom(),
            };
            let above = Rect::from_min_max(window.min, parts.footer.right_top());
            let state = ui
                .scope_builder(UiBuilder::new().max_rect(above), |ui| {
                    body(ui, &mut contents)
                })
                .inner;
            let viewport = viewport_id(ui.ctx());
            ui.data_mut(|d| d.insert_temp(viewport, (id, state.unsaved)));
            let pressed = draw_footer(ui, parts.footer, zoom, &footer, &state, extra);
            out.primary = pressed.primary;
            out.leading = pressed.leading;
            if pressed.close {
                if footer.ask_on_close && state.unsaved {
                    ui.data_mut(|d| d.insert_temp(question_id(id), true));
                    ui.ctx().request_repaint();
                } else {
                    out.close = true;
                    out.discard = state.unsaved;
                }
            }
            // Last, so the question covers the footer too.
            if let Some(discard) = close_question(ui, id, window, zoom, state.unsaved) {
                out.close |= discard;
                out.discard |= discard && state.unsaved;
            }
            ui.advance_cursor_after_rect(window);
        });
        out
    }
}

fn viewport_id(ctx: &egui::Context) -> Id {
    Id::unique(("spatial_ui_kit_manager_window", ctx.viewport_id()))
}

fn question_id(id: Id) -> Id {
    id.with("close_question")
}

/// For the window's own X: whether the manager window in the current viewport
/// may close now. When it has unsaved edits this returns false, and the window
/// asks on its next frame; the answer comes back in [`ManagerOutput`].
pub fn request_close(ctx: &egui::Context) -> bool {
    let key = viewport_id(ctx);
    match ctx.data(|d| d.get_temp::<(Id, bool)>(key)) {
        Some((id, true)) => {
            ctx.data_mut(|d| d.insert_temp(question_id(id), true));
            ctx.request_repaint();
            false
        }
        _ => true,
    }
}

/// The question over the window. `Some(true)` closes, `Some(false)` keeps
/// editing, `None` while it waits or when there is none.
fn close_question(ui: &mut Ui, id: Id, window: Rect, zoom: f32, unsaved: bool) -> Option<bool> {
    let key = question_id(id);
    if !ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false) {
        return None;
    }
    let answer = if unsaved {
        ask(ui, id, window, zoom)
    } else {
        // Applied since the question came up: nothing is left to lose.
        Some(true)
    };
    if answer.is_some() {
        ui.data_mut(|d| d.remove::<bool>(key));
        ui.ctx().request_repaint();
    }
    answer
}

fn ask(ui: &mut Ui, id: Id, window: Rect, zoom: f32) -> Option<bool> {
    let c = colors(ui);
    // In the window's own layer, over its contents: the scrim takes every click.
    ui.interact(window, id.with("scrim"), Sense::click_and_drag());
    ui.painter().rect_filled(window, 0.0, c.scrim);
    let button = FOOTER_BUTTON * zoom;
    let gap = FOOTER_BUTTON_GAP * zoom;
    let inset = 20.0 * zoom;
    let size = Vec2::new(
        button.x * 2.0 + gap + inset * 2.0,
        button.y + 76.0 * zoom + inset,
    );
    let card = Rect::from_center_size(window.center(), size);
    ui.painter().rect_filled(
        card,
        FRAME_RADIUS * zoom,
        ui.visuals().window_fill().to_opaque(),
    );
    outline(ui, card, FRAME_RADIUS * zoom, 1.0);
    let text = |y: f32, text: &str, size: f32, ink| {
        let at = card.min + Vec2::new(inset, y * zoom);
        ui.painter().text(
            at,
            Align2::LEFT_TOP,
            text,
            FontId::proportional(size * zoom),
            ink,
        );
    };
    text(18.0, CLOSE_HEADING, 14.0, ui.visuals().strong_text_color());
    text(44.0, CLOSE_QUESTION, 12.0, ui.visuals().text_color());
    let top = card.bottom() - inset - button.y;
    let place = |index: f32| {
        let left = card.left() + inset + (button.x + gap) * index;
        Rect::from_min_size(Pos2::new(left, top), button)
    };
    let discard = footer_button(ui, place(0.0), zoom, CLOSE_DISCARD, false, true);
    let keep = footer_button(ui, place(1.0), zoom, CLOSE_KEEP, true, true);
    keep.request_focus();
    if discard.clicked() {
        return Some(true);
    }
    // Enter and Esc both give the safe answer, and go no further than here.
    let key = ui.input_mut(|i| {
        i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
            || i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
    });
    (keep.clicked() || key).then_some(false)
}

/// The control outline, in the number field's colour.
fn outline(ui: &Ui, rect: Rect, radius: f32, width: f32) {
    let line = Stroke::new(width, crate::sketch::control_line(ui));
    ui.painter()
        .rect_stroke(rect, radius, line, StrokeKind::Inside);
}

#[derive(Default)]
struct Pressed {
    primary: bool,
    leading: bool,
    close: bool,
}

/// A 120 x 34 button filling `rect`, with the footer's 2 point frame.
fn footer_button(
    ui: &mut Ui,
    rect: Rect,
    zoom: f32,
    label: &str,
    primary: bool,
    enabled: bool,
) -> Response {
    let radius = 6.0 * zoom;
    let c = colors(ui);
    // Centred, or a button wider than its caption draws it at the left.
    let builder = UiBuilder::new()
        .max_rect(rect)
        .layout(Layout::centered_and_justified(egui::Direction::TopDown));
    let response = ui
        .scope_builder(builder, |ui| {
            ui.spacing_mut().button_padding = Vec2::ZERO;
            let mut text = RichText::new(label);
            if primary {
                text = text.color(c.text_strong);
            }
            let mut button = Button::new(text)
                .min_size(rect.size())
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(radius.round() as u8));
            if primary {
                button = button.fill(c.primary);
            }
            ui.add_enabled(enabled, button)
        })
        .inner;
    outline(ui, rect, radius, 2.0 * zoom);
    if response.has_focus() {
        let ring = Stroke::new(2.0 * zoom, c.highlight);
        ui.painter()
            .rect_stroke(rect, radius, ring, StrokeKind::Inside);
    }
    response
}

fn draw_footer(
    ui: &mut Ui,
    rect: Rect,
    zoom: f32,
    footer: &Footer<'_>,
    state: &BodyState,
    extra: Option<&mut dyn FnMut(&mut Ui)>,
) -> Pressed {
    let line = Stroke::new(1.0, crate::sketch::control_line(ui).gamma_multiply(0.7));
    ui.painter().hline(rect.x_range(), rect.top(), line);

    let mut pressed = Pressed::default();
    let size = FOOTER_BUTTON * zoom;
    let bottom = rect.bottom() - FOOTER_BUTTON_BOTTOM * zoom;
    let mut right = rect.right() - MARGIN * zoom;
    let mut next = || {
        let slot = Rect::from_min_max(Pos2::new(right, bottom) - size, Pos2::new(right, bottom));
        right = slot.left() - FOOTER_BUTTON_GAP * zoom;
        slot
    };
    // Laid out from the right, so a missing button leaves no hole.
    if let Some(label) = footer.primary {
        let mut button = footer_button(ui, next(), zoom, label, true, state.ready);
        if !state.ready && !state.not_ready_hint.is_empty() {
            button = button.disabled_hover_hint(state.not_ready_hint.as_str());
        }
        pressed.primary = button.clicked();
    }
    pressed.close = footer_button(ui, next(), zoom, footer.close, false, true).clicked();
    if let Some(label) = footer.leading {
        pressed.leading = footer_button(ui, next(), zoom, label, false, true).clicked();
    }

    // The zoom text, the small controls and the message share what is left.
    let middle = bottom - size.y / 2.0;
    let room = Rect::from_min_max(
        Pos2::new(rect.left() + MARGIN * zoom, middle - size.y / 2.0),
        Pos2::new(right - GAP * zoom, middle + size.y / 2.0),
    );
    if room.is_positive() {
        let builder = UiBuilder::new()
            .max_rect(room)
            .layout(Layout::left_to_right(Align::Center));
        ui.scope_builder(builder, |ui| {
            ui.set_clip_rect(room.intersect(ui.clip_rect()));
            ui.spacing_mut().item_spacing.x = GAP * zoom;
            let quiet = |text: &str, size| RichText::new(text).size(size).weak();
            // At a fixed size, so it can be read at 50%.
            ui.add(egui::Label::new(quiet(&zoom_text(zoom), 11.0)).truncate());
            if let Some(extra) = extra {
                extra(ui);
            }
            if !footer.message.is_empty() {
                let message = quiet(footer.message, 12.0 * zoom);
                ui.add(egui::Label::new(message).truncate());
            }
        });
    }
    pressed
}

/// The footer's zoom text.
pub fn zoom_text(zoom: f32) -> String {
    format!("{:.0}%  ·  Ctrl +/− or Ctrl+wheel", zoom * 100.0)
}

/// The solid scroll bar of a framed part: 7.5 wide, 8 clear of the contents.
/// The frame it sits in leaves 6.5 outside it.
pub fn scroll_style(ui: &mut Ui, zoom: f32) {
    let bar = colors(ui);
    let scroll = &mut ui.spacing_mut().scroll;
    *scroll = egui::style::ScrollStyle::solid();
    scroll.bar_width = SCROLL_BAR * zoom;
    scroll.bar_inner_margin = SCROLL_TO_CONTENTS * zoom;
    scroll.bar_outer_margin = 0.0;
    scroll.handle_min_length = 24.0 * zoom;
    scroll.dormant_background_opacity = 1.0;
    scroll.dormant_handle_opacity = 1.0;
    scroll.active_background_opacity = 1.0;
    scroll.active_handle_opacity = 1.0;
    scroll.interact_background_opacity = 1.0;
    if crate::interface_tokens::theme_colors(ui).is_none() {
        let grip = ui.visuals().weak_text_color();
        ui.visuals_mut().widgets.inactive.bg_fill = grip;
    } else {
        let v = ui.visuals_mut();
        v.extreme_bg_color = bar.well;
        v.widgets.inactive.bg_fill = bar.grip;
        v.widgets.hovered.bg_fill = bar.text_label;
        v.widgets.active.bg_fill = bar.text_label;
    }
}

/// The left column's heading, search, view switch and button rows.
pub struct ListColumn<'a> {
    /// Over the frame.
    pub heading: &'a str,
    /// The search text and its placeholder.
    pub search: Option<(&'a mut String, &'a str)>,
    /// The List / Thumbnails choice.
    pub view: Option<&'a mut StyleListMode>,
    /// Rows of buttons under the frame.
    pub button_rows: usize,
}

/// The window's body: draw the list, any previews, then the side.
pub struct ManagerBody {
    id: Id,
    zoom: f32,
    parts: ManagerLayout,
    side_top: f32,
    list_bottom: f32,
}

impl ManagerBody {
    /// The window's zoom, for contents laid out in fixed measurements.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Where the parts are.
    pub fn parts(&self) -> ManagerLayout {
        self.parts
    }

    /// The left column. `rows` draws the rows (see [`list_row`]) in a scroll
    /// area inside the frame; `buttons` draws [`crate::row_button`]s under it,
    /// left to right, wrapping to the next of the `button_rows`.
    pub fn list(
        &mut self,
        ui: &mut Ui,
        column: ListColumn<'_>,
        rows: impl FnOnce(&mut Ui),
        buttons: impl FnOnce(&mut Ui),
    ) {
        let zoom = self.zoom;
        let id = self.id.with("list");
        let room = self.list_frame(ui, column);
        ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
            self.scroll(ui, id, room, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0 * zoom;
                rows(ui);
            });
        });
        self.list_buttons(ui, buttons);
    }

    /// [`Self::list`] without the rows: draws the rest and returns the room
    /// left in the frame, for a list that scrolls itself, such as
    /// [`crate::style_list::StyleList`] (renaming, its menu, thumbnails). Draw
    /// the list in it, then call [`Self::list_buttons`], so Tab goes in order.
    pub fn list_frame(&mut self, ui: &mut Ui, column: ListColumn<'_>) -> Rect {
        let zoom = self.zoom;
        let area = self.parts.list;
        let muted = colors(ui).text_muted;
        self.heading(ui, area, column.heading, LIST_TEXT, muted);

        let control = control_height(ui);
        let row = control + 8.0 * zoom;
        let mut frame = area;
        frame.max.y = (area.bottom() - row * column.button_rows as f32).max(area.top());
        self.list_bottom = frame.bottom();

        let mut top = frame.top() + SEARCH_INSET * zoom;
        let inner = frame.shrink2(Vec2::new(SEARCH_INSET * zoom, 0.0));
        let mut search_right = inner.right();
        let has_row = column.view.is_some() || column.search.is_some();
        if let Some(mode) = column.view {
            // 22 tall like the search beside it, at the switch's own shape.
            let natural = crate::choice_toggle::icon_choice_toggle_size(2, 1.0);
            let size = natural * (control / natural.y);
            let at = Rect::from_min_size(Pos2::new(inner.right() - size.x, top), size);
            crate::style_list::view_mode_switch_at(ui, at, self.id.with("view"), mode);
            search_right = at.left() - 8.0 * zoom;
        }
        if let Some((query, hint)) = column.search {
            let at = Rect::from_min_max(
                Pos2::new(inner.left(), top),
                Pos2::new(search_right, top + control),
            );
            ui.scope_builder(UiBuilder::new().max_rect(at), |ui| {
                let options = crate::search::SearchFieldOptions {
                    hint,
                    height: control,
                    count: crate::search::SearchCount::Hidden,
                };
                crate::search::render_field(ui, query, options);
            });
        }
        if has_row {
            top += control + 6.0 * zoom;
        }
        outline(ui, frame, FRAME_RADIUS * zoom, 1.0);
        Rect::from_min_max(
            Pos2::new(frame.left() + ROW_INSET * zoom, top),
            Pos2::new(
                frame.right() - SCROLL_TO_FRAME * zoom,
                (frame.bottom() - ROW_INSET * zoom).max(top),
            ),
        )
    }

    /// The buttons under the list's frame, 22 tall and 8 apart.
    pub fn list_buttons(&mut self, ui: &mut Ui, buttons: impl FnOnce(&mut Ui)) {
        let zoom = self.zoom;
        let area = self.parts.list;
        let top = self.list_bottom + 8.0 * zoom;
        let under = Rect::from_min_max(Pos2::new(area.left(), top), area.max);
        if !under.is_positive() {
            return;
        }
        let wrap = Layout::left_to_right(Align::Min).with_main_wrap(true);
        ui.scope_builder(UiBuilder::new().max_rect(under).layout(wrap), |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(8.0 * zoom);
            buttons(ui);
        });
    }

    /// The name of the thing being edited, over the side.
    pub fn name(&self, ui: &mut Ui, name: &str) {
        let ink = colors(ui).text_strong;
        let ink = crate::interface_tokens::theme_colors(ui)
            .map_or_else(|| ui.visuals().strong_text_color(), |_| ink);
        self.heading(ui, self.parts.side, name, NAME_TEXT, ink);
    }

    fn heading(&self, ui: &Ui, area: Rect, text: &str, size: f32, ink: Color32) {
        let zoom = self.zoom;
        let ink = match crate::interface_tokens::theme_colors(ui) {
            None if size == LIST_TEXT => ui.visuals().weak_text_color(),
            _ => ink,
        };
        let left = area.left() + HEADING_INDENT * zoom;
        let font = FontId::proportional(size * zoom);
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width((area.right() - left).max(0.0));
        let galley = ui.painter().layout_job(job);
        let y = area.top() - (FRAME_TOP - HEADING_Y) * zoom - galley.size().y / 2.0;
        ui.painter().galley(Pos2::new(left, y), galley, ink);
    }

    /// A framed drawing area `height` tall over the side. Previews stack, each
    /// 10 above what follows. Returns the room to draw in.
    pub fn preview(&mut self, ui: &mut Ui, height: f32) -> Rect {
        let zoom = self.zoom;
        let mut rect = self.parts.side;
        rect.min.y = self.side_top;
        rect.max.y = (rect.top() + height * zoom).min(self.parts.side.bottom());
        let well = crate::interface_tokens::theme_colors(ui)
            .map_or(ui.visuals().extreme_bg_color, |c| c.well);
        ui.painter().rect_filled(rect, FRAME_RADIUS * zoom, well);
        outline(ui, rect, FRAME_RADIUS * zoom, 1.0);
        self.side_top = rect.bottom() + PREVIEW_GAP * zoom;
        rect
    }

    /// The framed side, filling what the previews left. Its contents scroll up
    /// and down, with the bar inside the frame, and must fit its width; put a
    /// part that cannot in [`sideways`].
    pub fn side<R>(&mut self, ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
        let zoom = self.zoom;
        let mut frame = self.parts.side;
        frame.min.y = self.side_top.min(frame.bottom());
        outline(ui, frame, FRAME_RADIUS * zoom, 1.0);
        let inset = SIDE_INSET * zoom;
        let room = Rect::from_min_max(
            frame.min + Vec2::splat(inset),
            frame.max - Vec2::new(SCROLL_TO_FRAME * zoom, inset),
        );
        let id = self.id.with("side");
        ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
            self.scroll(ui, id, room, contents)
        })
        .inner
    }

    /// Scrolls `add` up and down in `room`. The bar's room is always kept, so
    /// nothing moves sideways when the bar comes or goes.
    fn scroll<R>(&self, ui: &mut Ui, id: Id, room: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
        let zoom = self.zoom;
        let plain = ui.style().clone();
        scroll_style(ui, zoom);
        let width = room.width() - (SCROLL_BAR + SCROLL_TO_CONTENTS) * zoom;
        ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink(false)
            .show(ui, |ui| {
                // Only the bar takes the bar's colours.
                ui.set_style(plain);
                // In a child of a fixed width, so contents that are too wide
                // are cut off and never push the bar out of the frame.
                let mut area = ui.available_rect_before_wrap();
                area.max.x = area.left() + width.max(0.0);
                let mut inside = ui.new_child(UiBuilder::new().max_rect(area));
                let mut clip = ui.clip_rect();
                clip.max.x = clip.max.x.min(area.right() + 1.0);
                inside.set_clip_rect(clip);
                let value = add(&mut inside);
                let height = inside.min_rect().height();
                ui.allocate_space(Vec2::new(area.width(), height));
                value
            })
            .inner
    }
}

/// A part of a side that may scroll sideways, because it cannot get narrower
/// (Fill Styles' three panes under 780).
pub fn sideways<R>(ui: &mut Ui, id: Id, add: impl FnOnce(&mut Ui) -> R) -> R {
    let zoom = window_zoom::current(ui);
    ui.scope(|ui| {
        let plain = ui.style().clone();
        scroll_style(ui, zoom);
        ScrollArea::horizontal()
            .id_salt(id)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_style(plain);
                add(ui)
            })
            .inner
    })
    .inner
}

fn control_height(ui: &Ui) -> f32 {
    let font = crate::spacing::row_text_font(ui);
    crate::spacing::row_control_height(ui, &font)
}

/// One row of a list: `label`, and a quiet `trailing` word ("Current") at its
/// right. A picked row is plain gray, with no highlight frame. It takes the
/// keyboard focus; the arrow keys move between rows and Enter picks.
pub fn list_row(ui: &mut Ui, label: &str, trailing: &str, picked: bool) -> Response {
    let zoom = window_zoom::current(ui);
    let size = Vec2::new(ui.available_width(), LIST_ROW * zoom);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::ListBoxOption, ui.is_enabled(), picked, label)
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let v = ui.visuals();
    let (gray, hover, ink, quiet) = match crate::interface_tokens::theme_colors(ui) {
        Some(c) => (c.chip_hover, c.row_hover, c.text_strong, c.text_muted),
        None => (
            v.widgets.hovered.weak_bg_fill,
            v.widgets.inactive.weak_bg_fill,
            v.strong_text_color(),
            v.weak_text_color(),
        ),
    };
    let painter = ui.painter();
    let radius = 5.0 * zoom;
    if picked {
        painter.rect_filled(rect, radius, gray);
    } else if response.hovered() {
        painter.rect_filled(rect, radius, hover);
    }
    let pad = 8.0 * zoom;
    let mut right = rect.right() - pad;
    if !trailing.is_empty() {
        let at = Pos2::new(right, rect.center().y);
        let font = FontId::proportional(12.0 * zoom);
        let word = painter.text(at, Align2::RIGHT_CENTER, trailing, font, quiet);
        right = word.left() - pad;
    }
    let left = rect.left() + pad;
    let font = FontId::proportional(LIST_TEXT * zoom);
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - left).max(0.0));
    let galley = painter.layout_job(job);
    let cut = galley.elided;
    let at = Pos2::new(left, rect.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, ink);
    if response.has_focus() {
        painter.rect_stroke(rect, radius, v.selection.stroke, StrokeKind::Inside);
    }
    if cut {
        response.hover_hint(label)
    } else {
        response
    }
}

#[cfg(test)]
mod tests;
