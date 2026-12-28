//! The one manager window (One Look, Chris 2026-12-12): a framed list at the
//! left, a framed side at the right with the edited item's name above it, and a
//! footer across the whole window. Every number is in points at 100% zoom and
//! scales with the live text size and the window's own zoom
//! ([`crate::theme::current_text_scale`]).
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

use crate::sketch::{StyleListMode, colors};
use crate::style_list::in_window::Space;
use crate::style_list::{ListEvent, ListOutput, ListRow, StyleList};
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
/// The subtitle under a window's name: the helper text, 12.
pub const SUBHEADING_SIZE: f32 = 12.0;
/// How far the name moves up, and the subtitle down, from [`HEADING_Y`] when a
/// subtitle is shown: 8 each, so the pair keeps the heading row's middle
/// between them.
pub const SUBHEADING_SHIFT: f32 = 8.0;
/// The footer, from its line to the window's bottom.
pub const FOOTER_HEIGHT: f32 = 56.0;
/// The footer's height and the space under its buttons when even margins are on.
const EVEN_FOOTER_HEIGHT: f32 = 62.0;
/// A footer button, the gap between two, and the space under them.
pub const FOOTER_BUTTON: Vec2 = Vec2::new(120.0, 34.0);
pub const FOOTER_BUTTON_GAP: f32 = 8.0;
pub const FOOTER_BUTTON_BOTTOM: f32 = 12.0;
const EVEN_FOOTER_BUTTON_BOTTOM: f32 = 14.0;
/// The scroll bar: its width, its space to the frame, and to the contents.
pub const SCROLL_BAR: f32 = 7.5;
pub const SCROLL_TO_FRAME: f32 = 6.5;
pub const SCROLL_TO_CONTENTS: f32 = 8.0;
/// The picked row's inset from the frame; the search row's inset.
const ROW_INSET: f32 = 7.0;
const SEARCH_INSET: f32 = 8.0;
/// The side's least width.
const SIDE_MIN_WIDTH: f32 = 240.0;
/// A side's contents, in from its frame.
const SIDE_INSET: f32 = 14.0;
/// A picked row of a side list sits this far in from its frame at 100%, not
/// the 14 of a settings row: the rows line up with the list's own rows.
pub const SIDE_ROW_INSET: f32 = 7.0;
/// Between a preview and the frame under it.
const PREVIEW_GAP: f32 = 10.0;
/// A heading's indent from its frame.
const HEADING_INDENT: f32 = 6.0;
/// A pill's height and its padding on each side of its caption.
pub(crate) const PILL_HEIGHT: f32 = 18.0;
const PILL_PAD: f32 = 10.0;
/// The pill's caption, and the text of a preview's label.
const PILL_TEXT: &str = "Set Current";
const PREVIEW_LABEL: f32 = 12.0;
/// The row of a list with a pill has a height of its own (see [`list_row_with`]).
const ROW_WITH_HEIGHT: f32 = 26.0;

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

/// Lays out a window filling `window` at `scale`, the live text scale (which
/// includes the window's zoom).
pub fn layout(window: Rect, scale: f32) -> ManagerLayout {
    layout_with_list_width(window, scale, LIST_WIDTH)
}

/// [`layout`] with the list column capped at `list_width` instead of
/// [`LIST_WIDTH`], for lists whose rows show a name and a sample. The list
/// still takes its 30% share of the window and never goes under its least
/// width; only the cap moves.
pub fn layout_with_list_width(window: Rect, scale: f32, list_width: f32) -> ManagerLayout {
    layout_with_list_width_and_margin(window, scale, list_width, MARGIN, FOOTER_HEIGHT)
}

/// [`layout_with_list_width`] with the window's left and right edge margin set
/// to `edge_margin` points at 100% (times `scale`) instead of [`MARGIN`], and a
/// footer `footer_height` points tall at 100%. The top measure does not change.
fn layout_with_list_width_and_margin(
    window: Rect,
    scale: f32,
    list_width: f32,
    edge_margin: f32,
    footer_height: f32,
) -> ManagerLayout {
    let footer_top = (window.bottom() - footer_height * scale).max(window.top());
    let footer = Rect::from_min_max(Pos2::new(window.left(), footer_top), window.max);
    let (left, right) = (
        window.left() + edge_margin * scale,
        window.right() - edge_margin * scale,
    );
    let top = window.top() + FRAME_TOP * scale;
    let bottom = (footer_top - GAP * scale).max(top);
    // A cap under the least width is the least width: a list can never be
    // narrower than its rows need, and clamp would panic on the inverted range.
    let least = LIST_MIN_WIDTH * scale;
    let cap = (list_width * scale).max(least);
    let width = (window.width() * LIST_SHARE).clamp(least, cap);
    let side_left = left + width + GAP * scale;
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

/// The hover hints of a footer's buttons, and whether Close can be pressed,
/// set with [`ManagerWindow::footer_hints`]. Its default is what every footer
/// did before: no hints, Close enabled.
#[derive(Clone, Copy, Debug)]
pub struct FooterHints<'a> {
    /// The leading button's hover hint; `None` (or empty) for none.
    pub leading: Option<&'a str>,
    /// Close's hover hint. While Close is disabled it says why, through
    /// `disabled_hover_hint`.
    pub close: Option<&'a str>,
    /// The main action's hover hint while it is ready; a body's
    /// [`BodyState::not_ready_hint`] speaks for it while it is not.
    pub primary: Option<&'a str>,
    /// Whether Close can be pressed. True unless a window says otherwise
    /// (the Image Editor, while a job is pending).
    ///
    /// This is the footer's Close button only. The window's own X is not it:
    /// [`request_close`] decides that, and the app decides what X does. A
    /// disabled Close leaves X as it was.
    pub close_enabled: bool,
}

impl Default for FooterHints<'_> {
    fn default() -> Self {
        Self {
            leading: None,
            close: None,
            primary: None,
            close_enabled: true,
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
    hints: FooterHints<'a>,
    list_width: f32,
    edge_margin: f32,
    even_margins: bool,
    extra: Option<&'a mut dyn FnMut(&mut Ui)>,
}

impl<'a> ManagerWindow<'a> {
    /// A window drawn at `saved_zoom` (1.0 is 100%) until the user zooms.
    pub fn new(id: Id, saved_zoom: f32) -> Self {
        Self {
            id,
            saved_zoom,
            footer: Footer::default(),
            hints: FooterHints::default(),
            list_width: LIST_WIDTH,
            edge_margin: MARGIN,
            even_margins: false,
            extra: None,
        }
    }

    /// Sets the footer's buttons and message.
    pub fn footer(mut self, footer: Footer<'a>) -> Self {
        self.footer = footer;
        self
    }

    /// Sets the hover hints of the footer's buttons, and whether Close can be
    /// pressed (see [`FooterHints`]). A disabled Close is the footer's button
    /// alone: the window's own X still closes at once ([`request_close`]),
    /// because the app decides what X does.
    pub fn footer_hints(mut self, hints: FooterHints<'a>) -> Self {
        self.hints = hints;
        self
    }

    /// Sets the list column's widest width, [`LIST_WIDTH`] by default. A wider
    /// one suits lists whose rows show a name and a sample (Line Patterns), so
    /// the name is not cut; a small window still keeps the 30% share and the
    /// list's least width (see [`layout_with_list_width`]).
    pub fn list_width(mut self, width: f32) -> Self {
        self.list_width = width;
        self
    }

    /// Turns on equal edge gaps, off by default. Every edge gap matches the
    /// [`GAP`] between a frame and the footer's line (14 at 100%, scaled): the
    /// left and right margin is [`GAP`], the footer's words and buttons sit
    /// [`GAP`] in from the window's sides, the side keeps [`GAP`] at its right
    /// while nothing scrolls, and the footer is 62 tall with its buttons 14
    /// above the window's bottom, so 14 sits above and below them. Off, every
    /// measure is the original one. Of the side methods, only
    /// [`ManagerBody::side`] follows the switch: [`ManagerBody::side_list`],
    /// [`ManagerBody::side_with_search`], and [`ManagerBody::side_with_row`]
    /// keep their own layout.
    pub fn even_margins(mut self, on: bool) -> Self {
        self.even_margins = on;
        self.edge_margin(if on { GAP } else { MARGIN })
    }

    /// Sets the window's left and right edge margin in points at 100%,
    /// [`MARGIN`] by default, scaled like [`MARGIN`]. It replaces [`MARGIN`]
    /// for the list and side frames and the footer's text and buttons; the top
    /// and bottom measures do not change.
    fn edge_margin(mut self, points: f32) -> Self {
        self.edge_margin = points;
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
        self.show_with_zoom_region(ui, ui.available_rect_before_wrap(), body)
    }

    /// Exclude an overlaid editor from the parent window's zoom handling.
    pub(crate) fn show_with_zoom_region(
        self,
        ui: &mut Ui,
        zoom_region: Rect,
        body: impl FnOnce(&mut Ui, &mut ManagerBody) -> BodyState,
    ) -> ManagerOutput {
        let ManagerWindow {
            id,
            saved_zoom,
            footer,
            hints,
            list_width,
            edge_margin,
            even_margins,
            extra,
        } = self;
        let window = ui.available_rect_before_wrap();
        let zoom = window_zoom::input(ui, id, zoom_region, saved_zoom);
        let mut out = ManagerOutput {
            zoom: (zoom != saved_zoom).then_some(zoom),
            ..Default::default()
        };
        ui.scope_builder(UiBuilder::new().max_rect(window), |ui| {
            window_zoom::apply(ui, zoom);
            // After the zoom: the live text size, with the Text Size setting
            // and the window's zoom both in it.
            let scale = crate::theme::current_text_scale(ui);
            ui.painter()
                .rect_filled(window, 0.0, ui.visuals().panel_fill);
            let footer_height = if even_margins {
                EVEN_FOOTER_HEIGHT
            } else {
                FOOTER_HEIGHT
            };
            let button_bottom = if even_margins {
                EVEN_FOOTER_BUTTON_BOTTOM
            } else {
                FOOTER_BUTTON_BOTTOM
            };
            let parts = layout_with_list_width_and_margin(
                window,
                scale,
                list_width,
                edge_margin,
                footer_height,
            );
            let mut contents = ManagerBody {
                id,
                zoom,
                scale,
                parts,
                side_top: parts.side.top(),
                even_margins,
            };
            let above = Rect::from_min_max(window.min, parts.footer.right_top());
            let state = ui
                .scope_builder(UiBuilder::new().max_rect(above), |ui| {
                    body(ui, &mut contents)
                })
                .inner;
            let viewport = viewport_id(ui.ctx());
            ui.data_mut(|d| d.insert_temp(viewport, (id, state.unsaved)));
            let pressed = draw_footer(
                ui,
                parts.footer,
                zoom,
                scale,
                edge_margin,
                button_bottom,
                &footer,
                hints,
                &state,
                extra,
            );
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
            if let Some(discard) = close_question(ui, id, window, zoom, scale, state.unsaved) {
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
fn close_question(
    ui: &mut Ui,
    id: Id,
    window: Rect,
    zoom: f32,
    scale: f32,
    unsaved: bool,
) -> Option<bool> {
    let key = question_id(id);
    if !ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false) {
        return None;
    }
    let answer = if unsaved {
        ask(ui, id, window, zoom, scale)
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

fn ask(ui: &mut Ui, id: Id, window: Rect, zoom: f32, scale: f32) -> Option<bool> {
    let c = colors(ui);
    // In the window's own layer, over its contents: the scrim takes every click.
    ui.interact(window, id.with("scrim"), Sense::click_and_drag());
    ui.painter().rect_filled(window, 0.0, c.scrim);
    let button = FOOTER_BUTTON * scale;
    let gap = FOOTER_BUTTON_GAP * scale;
    let inset = 20.0 * scale;
    let size = Vec2::new(
        button.x * 2.0 + gap + inset * 2.0,
        button.y + 76.0 * scale + inset,
    );
    let card = Rect::from_center_size(window.center(), size);
    ui.painter().rect_filled(
        card,
        FRAME_RADIUS * scale,
        ui.visuals().window_fill().to_opaque(),
    );
    outline(ui, card, FRAME_RADIUS * scale, 1.0);
    let text = |y: f32, text: &str, size: f32, ink| {
        let at = card.min + Vec2::new(inset, y * scale);
        ui.painter().text(
            at,
            Align2::LEFT_TOP,
            text,
            FontId::proportional(size * scale),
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
    let discard = footer_button(ui, place(0.0), zoom, scale, CLOSE_DISCARD, false, true);
    let keep = footer_button(ui, place(1.0), zoom, scale, CLOSE_KEEP, true, true);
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

/// A 120 x 34 button at the text scale filling `rect`, with the footer's
/// 2 point frame (which scales with the window's zoom only).
pub(crate) fn footer_button(
    ui: &mut Ui,
    rect: Rect,
    zoom: f32,
    scale: f32,
    label: &str,
    primary: bool,
    enabled: bool,
) -> Response {
    let c = colors(ui);
    footer_button_with_colors(
        ui,
        rect,
        zoom,
        scale,
        label,
        primary.then_some((c.primary, c.text_strong)),
        enabled,
    )
}

/// Keep shared geometry for actions that supply their own fill and ink.
pub(crate) fn footer_button_with_colors(
    ui: &mut Ui,
    rect: Rect,
    zoom: f32,
    scale: f32,
    label: &str,
    primary: Option<(Color32, Color32)>,
    enabled: bool,
) -> Response {
    let radius = 6.0 * scale;
    let c = colors(ui);
    // Centred, or a button wider than its caption draws it at the left.
    let builder = UiBuilder::new()
        .max_rect(rect)
        .layout(Layout::centered_and_justified(egui::Direction::TopDown));
    let response = ui
        .scope_builder(builder, |ui| {
            ui.spacing_mut().button_padding = Vec2::ZERO;
            let mut text = RichText::new(label);
            if let Some((_, ink)) = primary {
                text = text.color(ink);
            }
            let mut button = Button::new(text)
                .min_size(rect.size())
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(radius.round() as u8));
            if let Some((fill, _)) = primary {
                button = button.fill(fill);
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

/// Attaches `hint` to `response`: as a hover hint while the widget is
/// enabled, as a disabled one (saying why) while it is not. An empty hint
/// attaches nothing.
fn hinted(response: Response, hint: Option<&str>, enabled: bool) -> Response {
    match hint.filter(|hint| !hint.is_empty()) {
        Some(hint) if enabled => response.hover_hint(hint),
        Some(hint) => response.disabled_hover_hint(hint),
        None => response,
    }
}

fn draw_footer(
    ui: &mut Ui,
    rect: Rect,
    zoom: f32,
    scale: f32,
    edge_margin: f32,
    button_bottom: f32,
    footer: &Footer<'_>,
    hints: FooterHints<'_>,
    state: &BodyState,
    extra: Option<&mut dyn FnMut(&mut Ui)>,
) -> Pressed {
    let line = Stroke::new(1.0, crate::sketch::control_line(ui).gamma_multiply(0.7));
    ui.painter().hline(rect.x_range(), rect.top(), line);

    let mut pressed = Pressed::default();
    let size = FOOTER_BUTTON * scale;
    let bottom = rect.bottom() - button_bottom * scale;
    let mut right = rect.right() - edge_margin * scale;
    let mut next = || {
        let slot = Rect::from_min_max(Pos2::new(right, bottom) - size, Pos2::new(right, bottom));
        right = slot.left() - FOOTER_BUTTON_GAP * scale;
        slot
    };
    // Laid out from the right, so a missing button leaves no hole.
    if let Some(label) = footer.primary {
        let mut button = footer_button(ui, next(), zoom, scale, label, true, state.ready);
        if !state.ready {
            if !state.not_ready_hint.is_empty() {
                button = button.disabled_hover_hint(state.not_ready_hint.as_str());
            }
        } else {
            button = hinted(button, hints.primary, true);
        }
        pressed.primary = button.clicked();
    }
    let close = footer_button(
        ui,
        next(),
        zoom,
        scale,
        footer.close,
        false,
        hints.close_enabled,
    );
    pressed.close = hinted(close, hints.close, hints.close_enabled).clicked();
    if let Some(label) = footer.leading {
        let leading = footer_button(ui, next(), zoom, scale, label, false, true);
        pressed.leading = hinted(leading, hints.leading, true).clicked();
    }

    // The zoom text, the small controls and the message share what is left.
    let middle = bottom - size.y / 2.0;
    let room = Rect::from_min_max(
        Pos2::new(rect.left() + edge_margin * scale, middle - size.y / 2.0),
        Pos2::new(right - GAP * scale, middle + size.y / 2.0),
    );
    if room.is_positive() {
        let builder = UiBuilder::new()
            .max_rect(room)
            .layout(Layout::left_to_right(Align::Center));
        ui.scope_builder(builder, |ui| {
            ui.set_clip_rect(room.intersect(ui.clip_rect()));
            ui.spacing_mut().item_spacing.x = GAP * scale;
            let quiet = |text: &str, size| RichText::new(text).size(size).weak();
            // The Text Size setting scales it, the zoom does not: it stays
            // readable at 50%.
            let zoom_size = 11.0 * scale / zoom;
            ui.add(egui::Label::new(quiet(&zoom_text(zoom), zoom_size)).truncate());
            if let Some(extra) = extra {
                extra(ui);
            }
            if !footer.message.is_empty() {
                let message = quiet(footer.message, 12.0 * scale);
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

/// Solid scrollbar with native margins for Settings and Print lists.
pub(crate) fn solid_scroll_style(ui: &mut egui::Ui) {
    let scroll = &mut ui.spacing_mut().scroll;
    *scroll = egui::style::ScrollStyle::solid();
    scroll.bar_width = SCROLL_BAR;
    scroll.dormant_background_opacity = 1.0;
    scroll.dormant_handle_opacity = 1.0;
    scroll.active_background_opacity = 1.0;
    scroll.active_handle_opacity = 1.0;
}

/// The solid scroll bar of a framed part: 7.5 wide, 8 clear of the contents.
/// The frame it sits in leaves 6.5 outside it. `zoom` is the measure's scale
/// (the live text scale in the manager window).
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

/// The first row of a side (see [`ManagerBody::side_with_row`]): the search,
/// what it reports, and what sits beside it.
pub struct SideRow<'a> {
    /// The search text and its placeholder.
    pub search: (&'a mut String, &'a str),
    /// What the search reports at its right: a match count, or hidden.
    pub count: crate::search::SearchCount,
    /// The caller's own control at the right of the row, before the view
    /// switch (the Library's Publish / Import toggle).
    pub right: Option<&'a mut dyn FnMut(&mut Ui)>,
    /// The List / Thumbnails / Details switch at the row's right corner.
    pub view: Option<(&'a mut crate::style_list::ViewChoice, Id)>,
    /// The scroll area's id salt. A side keeps its place under it, so each
    /// caller keeps its own, and an old one is never renamed: a window that
    /// had "side_search" keeps it.
    pub scroll_id: &'a str,
}

/// The window's body: draw the list, any previews, then the side.
pub struct ManagerBody {
    id: Id,
    zoom: f32,
    scale: f32,
    parts: ManagerLayout,
    side_top: f32,
    even_margins: bool,
}

/// The even-margin side's scroll bar memory, kept in egui's temporary data.
#[derive(Clone, Copy, Debug, Default)]
struct EvenSideBar {
    /// Whether the bar was drawn on the last frame.
    shown: bool,
    /// The contents' height measured in bar mode when the bar was last taken
    /// away, waiting to see whether the wider room still holds them.
    taken_height: Option<f32>,
    /// The room size and bar-mode contents height at which taking the bar
    /// away failed, so that pair is not tried again.
    lock: Option<(Vec2, f32)>,
}

impl EvenSideBar {
    /// Whether `lock` matches `room_size` and `height` (within 0.5).
    fn locked(&self, room_size: Vec2, height: f32) -> bool {
        self.lock.is_some_and(|(locked_room, locked_height)| {
            (locked_room.x - room_size.x).abs() <= 0.5
                && (locked_room.y - room_size.y).abs() <= 0.5
                && (locked_height - height).abs() <= 0.5
        })
    }
}

impl ManagerBody {
    /// The window's own zoom, for contents laid out in fixed measurements.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// The live text scale that every measure here is multiplied by: the Text
    /// Size setting times the window's zoom.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Where the parts are.
    pub fn parts(&self) -> ManagerLayout {
        self.parts
    }

    /// The whole body of a window with no list and no side of its own (a
    /// table or an editor filling the window): the room from the window's
    /// margin to the footer, across both columns. Its top is [`FRAME_TOP`],
    /// its sides are the list's left and the side's right, and its bottom is
    /// where the side ends, [`GAP`] above the footer's line. A body drawn in
    /// it keeps the same margin as a list and a side, so a window without
    /// them still lines up with every other manager.
    pub fn full_width(&self) -> Rect {
        let parts = self.parts;
        Rect::from_min_max(
            parts.list.min,
            Pos2::new(parts.side.right(), parts.side.bottom()),
        )
    }

    /// The key of the height the list's buttons took last frame.
    fn buttons_key(&self) -> Id {
        self.id.with("list_buttons_height")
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
        let id = self.id.with("list");
        let room = self.list_frame(ui, column);
        ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
            self.scroll(ui, id, room, |ui| {
                // Rows touch, as in the approved picture: the pitch is the row.
                ui.spacing_mut().item_spacing.y = 0.0;
                rows(ui);
            });
        });
        self.list_buttons(ui, buttons);
    }

    /// [`Self::list`] without the rows: draws the rest and returns the room
    /// left in the frame, for a list that scrolls itself, such as
    /// [`crate::style_list::StyleList`] (renaming, its menu, thumbnails). Draw
    /// the list in it, then call [`Self::list_buttons`], so Tab goes in order.
    ///
    /// The space under the frame is the larger of `button_rows` rows and the
    /// height the buttons really took last frame, so text that wraps the
    /// buttons to another row pushes the frame up instead of the footer.
    pub fn list_frame(&mut self, ui: &mut Ui, column: ListColumn<'_>) -> Rect {
        let s = self.scale;
        let area = self.parts.list;
        let muted = muted_ink(ui);
        self.heading(ui, area, column.heading, LIST_TEXT, muted);

        let control = control_height(ui);
        let row = control + 8.0 * s;
        let taken = ui
            .data(|d| d.get_temp::<f32>(self.buttons_key()))
            .unwrap_or(0.0);
        // No buttons drawn and none to make room for: the frame runs to the bottom.
        let space = if column.button_rows == 0 && taken <= 0.0 {
            0.0
        } else {
            (row * column.button_rows as f32).max(taken + 8.0 * s)
        };
        let mut frame = area;
        frame.max.y = (area.bottom() - space).max(area.top());

        let mut top = frame.top() + SEARCH_INSET * s;
        let inner = frame.shrink2(Vec2::new(SEARCH_INSET * s, 0.0));
        let mut search_right = inner.right();
        let has_row = column.view.is_some() || column.search.is_some();
        if let Some(mode) = column.view {
            // 22 tall like the search beside it, at the switch's own shape.
            let natural = crate::choice_toggle::icon_choice_toggle_size(2, 1.0);
            let size = natural * (control / natural.y);
            let at = Rect::from_min_size(Pos2::new(inner.right() - size.x, top), size);
            crate::style_list::view_mode_switch_at(ui, at, self.id.with("view"), mode);
            search_right = at.left() - 8.0 * s;
        }
        if let Some((query, hint)) = column.search {
            let at = search_rect(frame, s, control, search_right);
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
            top += control + 6.0 * s;
        }
        outline(ui, frame, FRAME_RADIUS * s, 1.0);
        Rect::from_min_max(
            Pos2::new(frame.left() + ROW_INSET * s, top),
            Pos2::new(
                frame.right() - SCROLL_TO_FRAME * s,
                (frame.bottom() - ROW_INSET * s).max(top),
            ),
        )
    }

    /// The band occupied by the list title, for optional heading controls.
    pub fn list_heading_rect(&self) -> Rect {
        let area = self.parts.list;
        let y = area.top() - (FRAME_TOP - HEADING_Y) * self.scale;
        Rect::from_center_size(
            Pos2::new(area.center().x, y),
            Vec2::new(area.width(), LIST_TEXT * self.scale),
        )
    }

    /// The left column with a [`StyleList`] in it: the frame, heading, search
    /// and view switch (see [`Self::list_frame`]), then the list's rows or
    /// thumbnails in the room the frame leaves, then `buttons` (see
    /// [`Self::list_buttons`]). The list draws no switch of its own. Its mode is
    /// `column.view`'s value after the switch was drawn (List when there is no
    /// view), and a change reports [`ListEvent::ViewModeChanged`] last.
    pub fn style_list(
        &mut self,
        ui: &mut Ui,
        column: ListColumn<'_>,
        list: StyleList<'_>,
        rows: Vec<ListRow<'_>>,
        selected: Option<usize>,
        buttons: impl FnOnce(&mut Ui),
    ) -> ListOutput {
        let ListColumn {
            heading,
            search,
            mut view,
            button_rows,
        } = column;
        let before = view.as_deref().copied();
        let room = self.list_frame(
            ui,
            ListColumn {
                heading,
                search,
                view: view.as_deref_mut(),
                button_rows,
            },
        );
        let after = view.as_deref().copied();
        let mut mode = after.unwrap_or_default();
        let space = Space {
            scale: self.scale,
            room,
            scroll: self.id.with("list"),
        };
        let mut out = list.show_in_window(ui, space, rows, selected, &mut mode);
        self.list_buttons(ui, buttons);
        if after != before {
            out.events.push(ListEvent::ViewModeChanged(mode));
        }
        out
    }

    /// The buttons under the list's frame, 8 apart, with their bottom level
    /// with the list column's bottom. Their height is remembered for the next
    /// frame (see [`Self::list_frame`]), which asks for a repaint when it changes.
    pub fn list_buttons(&mut self, ui: &mut Ui, buttons: impl FnOnce(&mut Ui)) {
        let s = self.scale;
        let area = self.parts.list;
        let key = self.buttons_key();
        let taken = ui.data(|d| d.get_temp::<f32>(key));
        // Nothing taken yet: one control's height, and the next frame knows better.
        let block = taken
            .filter(|h| *h > 0.0)
            .unwrap_or_else(|| control_height(ui));
        let top = area.bottom() - block;
        let under = Rect::from_min_max(Pos2::new(area.left(), top), area.max);
        if !under.is_positive() {
            return;
        }
        let wrap = Layout::left_to_right(Align::Min).with_main_wrap(true);
        let used = ui
            .scope_builder(UiBuilder::new().max_rect(under).layout(wrap), |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(8.0 * s);
                buttons(ui);
                ui.min_rect().height()
            })
            .inner;
        if taken.is_none_or(|h| (h - used).abs() > 0.1) {
            ui.data_mut(|d| d.insert_temp(key, used));
            ui.ctx().request_repaint();
        }
    }

    /// The name of the thing being edited, over the side.
    pub fn name(&self, ui: &mut Ui, name: &str) {
        self.heading(ui, self.parts.side, name, NAME_TEXT, self.name_ink(ui));
    }

    /// A quiet word at the right of the list's heading line, over the column
    /// it names (a count column's "Used by"). It is a call beside
    /// [`Self::list_frame`] rather than a [`ListColumn`] field so every
    /// existing column literal still builds; call it after the frame is
    /// drawn, in the same frame. 13.7 muted, 6 in from the frame, cut short
    /// rather than running over the heading.
    pub fn list_heading_trailing(&self, ui: &Ui, text: &str) {
        let s = self.scale;
        let area = self.parts.list;
        let ink = muted_ink(ui);
        let room = (area.width() - 2.0 * HEADING_INDENT * s).max(0.0);
        let galley = self.heading_galley(ui, text, LIST_TEXT, ink, room);
        let at = Pos2::new(
            area.right() - HEADING_INDENT * s - galley.size().x,
            area.top() - (FRAME_TOP - HEADING_Y) * s - galley.size().y / 2.0,
        );
        ui.painter().galley(at, galley, ink);
    }

    /// [`Self::name`] with a muted subtitle under it (the file a workspace
    /// lives in, the parent of a category). The name moves up
    /// [`SUBHEADING_SHIFT`] and the subtitle sits as far below the heading's
    /// middle, so the two read as one block and the subtitle stays above the
    /// frames.
    pub fn name_with_subtitle(&self, ui: &mut Ui, name: &str, subtitle: &str) {
        let side = self.parts.side;
        self.heading_at(
            ui,
            side,
            name,
            NAME_TEXT,
            self.name_ink(ui),
            HEADING_Y - SUBHEADING_SHIFT,
        );
        self.heading_at(
            ui,
            side,
            subtitle,
            SUBHEADING_SIZE,
            muted_ink(ui),
            HEADING_Y + SUBHEADING_SHIFT,
        );
    }

    /// The name's ink: the theme's strong text, or the built-in Light theme's.
    fn name_ink(&self, ui: &Ui) -> Color32 {
        let ink = colors(ui).text_strong;
        crate::interface_tokens::theme_colors(ui)
            .map_or_else(|| ui.visuals().strong_text_color(), |_| ink)
    }

    /// A muted heading over a side's column (the Library's "Elements"): 13.7,
    /// centred on [`HEADING_Y`], 6 in from the frame, cut with an ellipsis like
    /// a list heading. Unlike [`Self::name`] it does not title the window, so
    /// it stays at the list's size.
    pub fn column_heading(&self, ui: &mut Ui, text: &str) {
        self.heading(ui, self.parts.side, text, LIST_TEXT, muted_ink(ui));
    }

    fn heading(&self, ui: &Ui, area: Rect, text: &str, size: f32, ink: Color32) {
        self.heading_at(ui, area, text, size, ink, HEADING_Y);
    }

    fn heading_at(&self, ui: &Ui, area: Rect, text: &str, size: f32, ink: Color32, y: f32) {
        let s = self.scale;
        let ink = match crate::interface_tokens::theme_colors(ui) {
            None if size == LIST_TEXT => ui.visuals().weak_text_color(),
            _ => ink,
        };
        let left = area.left() + HEADING_INDENT * s;
        let galley = self.heading_galley(ui, text, size, ink, area.right() - left);
        let y = area.top() - (FRAME_TOP - y) * s - galley.size().y / 2.0;
        ui.painter().galley(Pos2::new(left, y), galley, ink);
    }

    /// A heading's text, laid out at `size` and `ink`, cut with an ellipsis
    /// past `room`.
    fn heading_galley(
        &self,
        ui: &Ui,
        text: &str,
        size: f32,
        ink: Color32,
        room: f32,
    ) -> std::sync::Arc<egui::Galley> {
        let font = FontId::proportional(size * self.scale);
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
        ui.painter().layout_job(job)
    }

    /// A framed drawing area `height` tall over the side. Previews stack, each
    /// 10 above what follows. Returns the room to draw in.
    pub fn preview(&mut self, ui: &mut Ui, height: f32) -> Rect {
        let s = self.scale;
        let mut rect = self.parts.side;
        rect.min.y = self.side_top;
        rect.max.y = (rect.top() + height * s).min(self.parts.side.bottom());
        let well = well_fill(ui);
        ui.painter().rect_filled(rect, FRAME_RADIUS * s, well);
        outline(ui, rect, FRAME_RADIUS * s, 1.0);
        self.side_top = rect.bottom() + PREVIEW_GAP * s;
        rect
    }

    /// Framed wells side by side across the side, `height` tall, 14 apart. They
    /// share the side's width by their `labels` weights, and each has its
    /// muted label 14 in from its left and 8 down from its top. Returns the room
    /// under each label. Like [`Self::preview`], the side starts 10 under them.
    pub fn previews(&mut self, ui: &mut Ui, height: f32, labels: &[(&str, f32)]) -> Vec<Rect> {
        let s = self.scale;
        let side = self.parts.side;
        let top = self.side_top;
        let bottom = (top + height * s).min(side.bottom());
        let gap = GAP * s;
        let gaps = gap * labels.len().saturating_sub(1) as f32;
        let usable = (side.width() - gaps).max(0.0);
        let total: f32 = labels.iter().map(|l| l.1).sum();
        let well = well_fill(ui);
        let muted = muted_ink(ui);
        let mut left = side.left();
        let mut rooms = Vec::with_capacity(labels.len());
        for (label, weight) in labels {
            let share = if total > 0.0 { weight / total } else { 0.0 };
            let width = usable * share;
            let rect = Rect::from_min_max(Pos2::new(left, top), Pos2::new(left + width, bottom));
            ui.painter().rect_filled(rect, FRAME_RADIUS * s, well);
            outline(ui, rect, FRAME_RADIUS * s, 1.0);
            let font = FontId::proportional(PREVIEW_LABEL * s);
            let at = rect.min + Vec2::new(14.0 * s, 8.0 * s);
            ui.painter().text(at, Align2::LEFT_TOP, *label, font, muted);
            // Under the label: its line and the gap, then the frame's inset.
            let room_top = rect.top() + 26.0 * s;
            rooms.push(Rect::from_min_max(
                Pos2::new(rect.left() + SIDE_INSET * s, room_top),
                Pos2::new(
                    rect.right() - SIDE_INSET * s,
                    (rect.bottom() - SIDE_INSET * s).max(room_top),
                ),
            ));
            left += width + gap;
        }
        self.side_top = bottom + PREVIEW_GAP * s;
        rooms
    }

    /// Draws `add` between the previews and the side's frame: a row of
    /// controls that belongs to the side but not inside its frame (Units'
    /// "Use for the Current Dimension Style"). The row gets the side's width,
    /// and the frame starts one gap under it. Returns what `add` returned.
    /// An empty row moves nothing.
    pub fn between_preview_and_side<R>(
        &mut self,
        ui: &mut Ui,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let s = self.scale;
        let side = self.parts.side;
        let room = Rect::from_min_max(Pos2::new(side.left(), self.side_top), side.max);
        let drawn = ui.scope_builder(UiBuilder::new().max_rect(room), add);
        let used = drawn.response.rect;
        if used.height() > 0.0 {
            self.side_top = (used.bottom() + PREVIEW_GAP * s).min(side.bottom());
        }
        drawn.inner
    }

    /// The framed side, filling what the previews left. Its contents scroll up
    /// and down, with the bar inside the frame, and must fit its width; put a
    /// part that cannot in [`sideways`]. With [`ManagerWindow::even_margins`]
    /// on, this behaves as the even-margin side: they sit [`SIDE_INSET`] from
    /// the frame at the right too while nothing scrolls, and exactly as before
    /// while the bar shows.
    pub fn side<R>(&mut self, ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
        if self.even_margins {
            return self.side_even(ui, contents);
        }
        let s = self.scale;
        let mut frame = self.parts.side;
        frame.min.y = self.side_top.min(frame.bottom());
        outline(ui, frame, FRAME_RADIUS * s, 1.0);
        let inset = SIDE_INSET * s;
        let room = Rect::from_min_max(
            frame.min + Vec2::splat(inset),
            frame.max - Vec2::new(SCROLL_TO_FRAME * s, inset),
        );
        let id = self.id.with("side");
        ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
            self.scroll(ui, id, room, contents)
        })
        .inner
    }

    /// [`Self::side`] that gives back the bar's room while the contents fit:
    /// they sit [`SIDE_INSET`] from the frame at left, right, top, and bottom,
    /// and no bar is drawn, so the right margin matches the left. When they are
    /// taller than the room the bar appears exactly as in [`Self::side`].
    ///
    /// Whether the bar is needed is known only after drawing, so the choice is
    /// remembered in egui's temporary data under the side's id and a repaint is
    /// requested when it flips. Contents that fit in the bar's narrower room
    /// but grow taller when the bar is taken away try once; the room size and
    /// bar-mode height that failed are locked so they do not flicker, and a
    /// resize or a change of contents tries again. Contents within one point
    /// of the room count as fitting, with the bar and without it, because
    /// egui rounds their height up. The scroll area keeps the same id salt as
    /// [`Self::side`], so a side keeps its scroll position.
    fn side_even<R>(&mut self, ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
        let s = self.scale;
        let mut frame = self.parts.side;
        frame.min.y = self.side_top.min(frame.bottom());
        outline(ui, frame, FRAME_RADIUS * s, 1.0);
        let inset = SIDE_INSET * s;
        let id = self.id.with("side");
        let bar_key = id.with("scroll_bar");
        let mut bar = ui
            .data(|d| d.get_temp::<EvenSideBar>(bar_key))
            .unwrap_or_default();
        let had_bar = bar.shown;
        let room_height = (frame.height() - 2.0 * inset).max(0.0);
        let fitted_room = Vec2::new((frame.width() - 2.0 * inset).max(0.0), room_height);
        let (value, want_bar) = if had_bar {
            let room = Rect::from_min_max(
                frame.min + Vec2::splat(inset),
                frame.max - Vec2::new(SCROLL_TO_FRAME * s, inset),
            );
            let (value, height) = ui
                .scope_builder(UiBuilder::new().max_rect(room), |ui| {
                    scroll_in_measured(ui, id, room, s, contents)
                })
                .inner;
            if height <= room_height + 1.0 {
                if bar.locked(fitted_room, height) {
                    (value, true)
                } else {
                    bar.taken_height = Some(height);
                    (value, false)
                }
            } else {
                (value, true)
            }
        } else {
            let room = Rect::from_min_max(
                frame.min + Vec2::splat(inset),
                frame.max - Vec2::splat(inset),
            );
            let (value, height) = ui
                .scope_builder(UiBuilder::new().max_rect(room), |ui| {
                    fitted_in(ui, room, contents)
                })
                .inner;
            if height > room_height + 1.0 {
                if let Some(taken) = bar.taken_height.take() {
                    bar.lock = Some((fitted_room, taken));
                }
                (value, true)
            } else {
                bar.taken_height = None;
                bar.lock = None;
                (value, false)
            }
        };
        bar.shown = want_bar;
        if want_bar != had_bar {
            ui.ctx().request_repaint();
        }
        ui.data_mut(|d| d.insert_temp(bar_key, bar));
        value
    }

    /// [`Self::side`] with a search field in its first row: 8 in from the
    /// frame's edges and 22 tall. The contents scroll under it.
    pub fn side_with_search<R>(
        &mut self,
        ui: &mut Ui,
        query: &mut String,
        hint: &str,
        contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let row = SideRow {
            search: (query, hint),
            count: crate::search::SearchCount::Hidden,
            right: None,
            view: None,
            scroll_id: "side_search",
        };
        self.side_with_row(ui, row, contents)
    }

    /// [`Self::side`] with a first row that holds more than the search: the
    /// search field at the left, then the caller's own control, then a
    /// List / Thumbnails / Details switch, all in one control-height row 8 in
    /// from the frame's edges. Returns the room below the row, with the bar
    /// inside the frame at 6.5.
    pub fn side_with_row<R>(
        &mut self,
        ui: &mut Ui,
        row: SideRow<'_>,
        contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let SideRow {
            search: (query, hint),
            count,
            right,
            view,
            scroll_id,
        } = row;
        let s = self.scale;
        let mut frame = self.parts.side;
        frame.min.y = self.side_top.min(frame.bottom());
        outline(ui, frame, FRAME_RADIUS * s, 1.0);
        let control = control_height(ui);
        let inset = SEARCH_INSET * s;
        let top = frame.top() + inset;
        let mut right_edge = frame.right() - inset;
        // Right to left: the view switch keeps the row's corner, then the
        // caller's control, then the search takes the rest.
        if let Some((view, id)) = view {
            let natural = crate::choice_toggle::icon_choice_toggle_size(3, 1.0);
            let size = natural * (control / natural.y);
            let at = Rect::from_min_size(Pos2::new(right_edge - size.x, top), size);
            let views = [
                crate::style_list::ViewChoice::List,
                crate::style_list::ViewChoice::Thumbnails,
                crate::style_list::ViewChoice::Details,
            ];
            crate::style_list::view_choice_switch_at(ui, at, id, view, &views);
            right_edge = at.left() - 8.0 * s;
        }
        if let Some(add) = right {
            let room = Rect::from_min_max(
                Pos2::new(frame.left() + inset, top),
                Pos2::new(right_edge.max(frame.left() + inset), top + control),
            );
            let used = ui
                .scope_builder(
                    UiBuilder::new()
                        .max_rect(room)
                        .layout(Layout::right_to_left(Align::Center)),
                    |ui| {
                        add(ui);
                        ui.min_rect().width()
                    },
                )
                .inner;
            right_edge = (right_edge - used - 8.0 * s).max(frame.left() + inset);
        }
        let at = Rect::from_min_max(
            Pos2::new(frame.left() + inset, top),
            Pos2::new(right_edge, top + control),
        );
        ui.scope_builder(UiBuilder::new().max_rect(at), |ui| {
            let options = crate::search::SearchFieldOptions {
                hint,
                height: control,
                count,
            };
            crate::search::render_field(ui, query, options);
        });
        let below = at.bottom() + SEARCH_INSET * s;
        let side_inset = SIDE_INSET * s;
        let room = Rect::from_min_max(
            Pos2::new(frame.left() + side_inset, below),
            Pos2::new(
                frame.right() - SCROLL_TO_FRAME * s,
                (frame.bottom() - side_inset).max(below),
            ),
        );
        let id = self.id.with(scroll_id);
        ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
            self.scroll(ui, id, room, contents)
        })
        .inner
    }

    /// A framed column `width` wide (at 100%) cut off the right of the side,
    /// 14 from it, with a muted heading over it. Returns the room inside its
    /// outline. Called before [`Self::name`] and [`Self::side`]. If the side
    /// would fall under 240 (at 100%), the aside is narrower instead, never
    /// under 0.
    pub fn aside(&mut self, ui: &mut Ui, heading: &str, width: f32) -> Rect {
        let s = self.scale;
        let side = self.parts.side;
        let gap = GAP * s;
        let room_for_aside = side.width() - gap - SIDE_MIN_WIDTH * s;
        let w = (width * s).min(room_for_aside).max(0.0);
        let frame = Rect::from_min_max(
            Pos2::new(side.right() - w, side.top()),
            Pos2::new(side.right(), side.bottom()),
        );
        let muted = muted_ink(ui);
        self.heading(ui, frame, heading, LIST_TEXT, muted);
        outline(ui, frame, FRAME_RADIUS * s, 1.0);
        if w > 0.0 {
            self.parts.side.max.x = (frame.left() - gap).max(side.left());
        }
        frame.shrink(SIDE_INSET * s)
    }

    /// The framed side for a list of rows rather than settings: the same frame
    /// and inside scroll as [`Self::side`], but its contents start
    /// [`SIDE_ROW_INSET`] in from the frame, so a picked row's fill sits 7 from
    /// it, as the list's own rows do.
    pub fn side_list<R>(&mut self, ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
        let s = self.scale;
        let mut frame = self.parts.side;
        frame.min.y = self.side_top.min(frame.bottom());
        outline(ui, frame, FRAME_RADIUS * s, 1.0);
        let inset = SIDE_ROW_INSET * s;
        let room = Rect::from_min_max(
            frame.min + Vec2::splat(inset),
            frame.max - Vec2::new(SCROLL_TO_FRAME * s, inset),
        );
        let id = self.id.with("side_list");
        ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
            self.scroll(ui, id, room, contents)
        })
        .inner
    }

    /// [`Self::aside`] with a preview well above its frame: the well is the
    /// aside's width and `preview_height` tall from the frames' top, and the
    /// aside's frame starts [`PREVIEW_GAP`] under it. Returns the room inside
    /// the aside's frame.
    pub fn aside_with_preview(
        &mut self,
        ui: &mut Ui,
        heading: &str,
        width: f32,
        preview_height: f32,
    ) -> Rect {
        let s = self.scale;
        let side = self.parts.side;
        let gap = GAP * s;
        let room_for_aside = side.width() - gap - SIDE_MIN_WIDTH * s;
        let w = (width * s).min(room_for_aside).max(0.0);
        let column = Rect::from_min_max(
            Pos2::new(side.right() - w, side.top()),
            Pos2::new(side.right(), side.bottom()),
        );
        let muted = muted_ink(ui);
        self.heading(ui, column, heading, LIST_TEXT, muted);
        let well = Rect::from_min_max(
            column.min,
            Pos2::new(
                column.right(),
                (column.top() + preview_height * s).min(column.bottom()),
            ),
        );
        let fill = well_fill(ui);
        ui.painter().rect_filled(well, FRAME_RADIUS * s, fill);
        outline(ui, well, FRAME_RADIUS * s, 1.0);
        let frame = Rect::from_min_max(
            Pos2::new(column.left(), well.bottom() + PREVIEW_GAP * s),
            column.max,
        );
        outline(ui, frame, FRAME_RADIUS * s, 1.0);
        if w > 0.0 {
            self.parts.side.max.x = (column.left() - gap).max(side.left());
        }
        frame.shrink(SIDE_INSET * s)
    }

    /// Scrolls `add` up and down in `room`. The bar's room is always kept, so
    /// nothing moves sideways when the bar comes or goes.
    fn scroll<R>(&self, ui: &mut Ui, id: Id, room: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
        scroll_in(ui, id, room, self.scale, add)
    }
}

/// Scrolls `add` up and down in `room` at `scale`, the solid bar inside the frame.
/// The bar's room is always kept, so nothing moves sideways when the bar comes or goes.
pub(crate) fn scroll_in<R>(
    ui: &mut Ui,
    id: Id,
    room: Rect,
    scale: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    scroll_in_measured(ui, id, room, scale, add).0
}

/// [`scroll_in`], also reporting the contents' height so a caller can decide
/// whether the bar is needed next frame.
fn scroll_in_measured<R>(
    ui: &mut Ui,
    id: Id,
    room: Rect,
    scale: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> (R, f32) {
    let s = scale;
    let plain = ui.style().clone();
    scroll_style(ui, s);
    let width = room.width() - (SCROLL_BAR + SCROLL_TO_CONTENTS) * s;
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
            (value, height)
        })
        .inner
}

/// Draws `add` in `room` at its full width, with no scroll bar and none of the
/// bar's room kept, and reports the contents' height.
fn fitted_in<R>(ui: &mut Ui, room: Rect, add: impl FnOnce(&mut Ui) -> R) -> (R, f32) {
    let mut inside = ui.new_child(UiBuilder::new().max_rect(room));
    let mut clip = ui.clip_rect();
    clip.max.x = clip.max.x.min(room.right() + 1.0);
    clip.max.y = clip.max.y.min(room.bottom());
    inside.set_clip_rect(clip);
    let value = add(&mut inside);
    let height = inside.min_rect().height();
    ui.allocate_space(Vec2::new(room.width(), height));
    (value, height)
}

/// The fill of a framed well: the theme's well, or the built-in one.
pub(crate) fn well_fill(ui: &Ui) -> Color32 {
    crate::interface_tokens::theme_colors(ui).map_or(ui.visuals().extreme_bg_color, |c| c.well)
}

/// A part of a side that may scroll sideways, because it cannot get narrower
/// (Fill Styles' three panes under 780).
pub fn sideways<R>(ui: &mut Ui, id: Id, add: impl FnOnce(&mut Ui) -> R) -> R {
    let scale = crate::theme::current_text_scale(ui);
    ui.scope(|ui| {
        let plain = ui.style().clone();
        scroll_style(ui, scale);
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

/// One button in [`equal_buttons`]: its `label`, whether it can be pressed,
/// and a hover `hint` (none when empty).
#[derive(Clone, Copy, Debug)]
pub struct ListButton<'a> {
    pub label: &'a str,
    pub enabled: bool,
    pub hint: &'a str,
}

impl<'a> ListButton<'a> {
    /// An enabled button with no hint.
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            enabled: true,
            hint: "",
        }
    }

    /// Sets whether the button can be pressed.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the hover hint.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }
}

/// Draws `buttons` as [`crate::row_button`]s that share the width of the list
/// (the room `ui` has), 8 points apart, and returns the index of the one
/// clicked. As many as fit with every label's natural width go to a row; when
/// they do not all fit, fewer go to a row (3 becomes 2 and 1), every button
/// keeping the same width. Before it wraps, it tries one row with every button
/// at its natural width ([`natural_buttons`]). Call it inside the buttons of [`ManagerBody::list`]
/// or [`ManagerBody::list_buttons`].
pub fn equal_buttons(ui: &mut Ui, buttons: &[ListButton<'_>]) -> Option<usize> {
    if buttons.is_empty() {
        return None;
    }
    // Equal widths in one row when they fit; else each at its natural width in
    // one row; only then fewer to a row.
    let gap = 8.0 * crate::theme::current_text_scale(ui);
    let total = ui.max_rect().width();
    let widest = buttons
        .iter()
        .map(|b| crate::row_button::row_button_size(ui, b.label).x)
        .fold(0.0_f32, f32::max);
    let n = buttons.len() as f32;
    if widest * n + gap * (n - 1.0) <= total {
        return equal_buttons_wrapped(ui, buttons);
    }
    natural_buttons(ui, buttons)
}

/// Like [`equal_buttons`], but when every button fits one row at its own text
/// width (8 points apart, scaled), they are drawn that way, each as wide as its
/// label asks. When they do not all fit, it falls back to [`equal_buttons`]
/// (equal widths, wrapping to fewer per row). Returns the index clicked.
pub fn natural_buttons(ui: &mut Ui, buttons: &[ListButton<'_>]) -> Option<usize> {
    if buttons.is_empty() {
        return None;
    }
    let gap = 8.0 * crate::theme::current_text_scale(ui);
    let natural: f32 = buttons
        .iter()
        .map(|b| crate::row_button::row_button_size(ui, b.label).x)
        .sum::<f32>()
        + gap * (buttons.len() as f32 - 1.0);
    if natural > ui.max_rect().width() {
        return equal_buttons_wrapped(ui, buttons);
    }
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (i, b) in buttons.iter().enumerate() {
            let response = ui
                .add_enabled_ui(b.enabled, |ui| crate::row_button::row_button(ui, b.label))
                .inner;
            let response = match (b.hint.is_empty(), b.enabled) {
                (true, _) => response,
                (false, true) => response.hover_hint(b.hint),
                (false, false) => response.disabled_hover_hint(b.hint),
            };
            if response.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

fn equal_buttons_wrapped(ui: &mut Ui, buttons: &[ListButton<'_>]) -> Option<usize> {
    let s = crate::theme::current_text_scale(ui);
    let gap = 8.0 * s;
    let total = ui.max_rect().width();
    let widest = buttons
        .iter()
        .map(|b| crate::row_button::row_button_size(ui, b.label).x)
        .fold(0.0_f32, f32::max);
    let shared = |k: usize| (total - (k as f32 - 1.0) * gap) / k as f32;
    let per_row = (1..=buttons.len())
        .rev()
        .find(|&k| widest <= shared(k))
        .unwrap_or(1);
    let width = shared(per_row).max(0.0);

    let mut clicked = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(gap);
        for (row, chunk) in buttons.chunks(per_row).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (i, b) in chunk.iter().enumerate() {
                    let response = ui
                        .add_enabled_ui(b.enabled, |ui| {
                            crate::row_button::row_button_wide(ui, b.label, width)
                        })
                        .inner;
                    let response = match (b.hint.is_empty(), b.enabled) {
                        (true, _) => response,
                        (false, true) => response.hover_hint(b.hint),
                        (false, false) => response.disabled_hover_hint(b.hint),
                    };
                    if response.clicked() {
                        clicked = Some(row * per_row + i);
                    }
                }
            });
        }
    });
    clicked
}

/// A list's heading line: 12 muted, in the list's own column (for example
/// "Built in" over one group of styles, and "Yours" over the next).
pub fn list_heading(ui: &mut Ui, text: &str) {
    let scale = crate::theme::current_text_scale(ui);
    let muted = muted_ink(ui);
    let label = egui::Label::new(RichText::new(text).size(12.0 * scale).color(muted));
    ui.add(label.truncate());
}

/// The muted ink of a window's secondary text: the theme's, or the built-in
/// Light theme's weak text (its own palette, not Dark's `text_muted`).
pub(crate) fn muted_ink(ui: &Ui) -> Color32 {
    let raw = crate::interface_tokens::theme_colors(ui)
        .map_or_else(|| ui.visuals().weak_text_color(), |c| c.text_muted);
    // Quiet is never unreadable: 4.5 to 1 on the window, moving toward the
    // strong ink only as far as it takes.
    let surface = ui.visuals().panel_fill;
    let raw = crate::os_style::blend_over(raw, surface);
    crate::os_style::ensure_contrast(raw, surface, strong_ink(ui), 4.5)
}

/// The theme's strong text colour, or the built-in Light theme's.
fn strong_ink(ui: &Ui) -> Color32 {
    crate::interface_tokens::theme_colors(ui)
        .map_or_else(|| ui.visuals().strong_text_color(), |c| c.text_strong)
}

/// The search field's rect in a frame at `frame.top()`: 8 in from the left,
/// the same top, and `control` tall, the list's height. Used by both the list
/// and the side, so their fields match.
fn search_rect(frame: Rect, scale: f32, control: f32, right: f32) -> Rect {
    let top = frame.top() + SEARCH_INSET * scale;
    Rect::from_min_max(
        Pos2::new(frame.left() + SEARCH_INSET * scale, top),
        Pos2::new(right, top + control),
    )
}

fn control_height(ui: &Ui) -> f32 {
    let font = crate::spacing::row_text_font(ui);
    crate::spacing::row_control_height(ui, &font)
}

/// One row of a list: `label`, and a quiet `trailing` word ("Current") at its
/// right. A picked row is plain gray, with no highlight frame. It takes the
/// keyboard focus; the arrow keys move between rows and Enter picks.
pub fn list_row(ui: &mut Ui, label: &str, trailing: &str, picked: bool) -> Response {
    let scale = crate::theme::current_text_scale(ui);
    let (rect, response) = allocate_row(ui, LIST_ROW * scale, label, picked);
    let cut = paint_row(
        ui,
        rect,
        &response,
        label,
        trailing,
        picked,
        0.0,
        0.0,
        &[],
        NameStyle::default(),
        |_, _| {},
    );
    if cut {
        response.hover_hint(label)
    } else {
        response
    }
}

/// [`list_row`] with chips beside its name (a link's tags, a state that has a
/// word): the name is cut short of them, each chip is a small outlined word
/// with its own hover hint, and the quiet `trailing` word stays at the right.
/// A picked row is plain gray across the whole row, as [`list_row`]'s is.
pub fn list_row_with_chips(
    ui: &mut Ui,
    label: &str,
    chips: &[ListChip<'_>],
    trailing: &str,
    picked: bool,
) -> Response {
    let scale = crate::theme::current_text_scale(ui);
    let (rect, response) = allocate_row(ui, LIST_ROW * scale, label, picked);
    let cut = paint_row(
        ui,
        rect,
        &response,
        label,
        trailing,
        picked,
        0.0,
        0.0,
        chips,
        NameStyle::default(),
        |_, _| {},
    );
    if cut {
        response.hover_hint(label)
    } else {
        response
    }
}

/// [`list_row`] 26 tall, with `lead` points kept at its left for the caller's
/// drawing: `paint` gets the painter and that lead room (Themes' two small
/// swatches).
pub fn list_row_with(
    ui: &mut Ui,
    label: &str,
    trailing: &str,
    picked: bool,
    lead: f32,
    paint: impl FnOnce(&egui::Painter, Rect),
) -> Response {
    let scale = crate::theme::current_text_scale(ui);
    let (rect, response) = allocate_row(ui, ROW_WITH_HEIGHT * scale, label, picked);
    let cut = paint_row(
        ui,
        rect,
        &response,
        label,
        trailing,
        picked,
        lead * scale,
        0.0,
        &[],
        NameStyle::default(),
        paint,
    );
    if cut {
        response.hover_hint(label)
    } else {
        response
    }
}

/// The row of a style manager with a current style. When `current`, the muted
/// word "Current" sits at its right. Otherwise, while the pointer is over the
/// row, or the row or the pill has the keyboard focus, a blue "Set Current"
/// pill sits at its right. The bool is true on the frame the pill is pressed,
/// by mouse, Enter or Space; pressing it does not also click the row.
pub fn list_row_current(ui: &mut Ui, label: &str, picked: bool, current: bool) -> (Response, bool) {
    let scale = crate::theme::current_text_scale(ui);
    let (rect, response) = allocate_row(ui, LIST_ROW * scale, label, picked);
    let pill_id = response.id.with("set_current");
    let pill_w = pill_width(ui, scale);
    let pill = pill_rect(rect, scale, pill_w);
    // The row gave up the focus on the last frame: the pill is drawn this frame
    // too, so Tab from the row lands on it (egui only moves to what is drawn).
    let had_focus_key = pill_id.with("row_had_focus");
    let row_had_focus = ui
        .data(|d| d.get_temp::<bool>(had_focus_key))
        .unwrap_or(false);
    let has_focus_now = response.has_focus();
    ui.data_mut(|d| d.insert_temp(had_focus_key, has_focus_now));
    let show = !current
        && ui.is_enabled()
        && (ui.rect_contains_pointer(rect)
            || response.has_focus()
            || row_had_focus
            || ui.memory(|m| m.has_focus(pill_id)));
    let reserve = if show { pill_w + 8.0 * scale } else { 0.0 };
    let trailing = if current { "Current" } else { "" };
    let cut = paint_row(
        ui,
        rect,
        &response,
        label,
        trailing,
        picked,
        0.0,
        reserve,
        &[],
        NameStyle::default(),
        |_, _| {},
    );
    let mut pressed = false;
    if show {
        pressed = set_current_pill(ui, pill, pill_id, scale);
    }
    let response = if cut {
        response.hover_hint(label)
    } else {
        response
    };
    (response, pressed)
}

/// The width of the blue "Set Current" pill at `scale`.
pub(crate) fn pill_width(ui: &Ui, scale: f32) -> f32 {
    let font = FontId::proportional(12.0 * scale);
    let ink = colors(ui).text_strong;
    let caption_w = ui
        .ctx()
        .fonts_mut(|f| f.layout_no_wrap(PILL_TEXT.to_owned(), font, ink).size().x);
    caption_w + 2.0 * PILL_PAD * scale
}

/// The pill at the right of `rect`, 8 in from its edge and centred.
pub(crate) fn pill_rect(rect: Rect, scale: f32, width: f32) -> Rect {
    Rect::from_min_size(
        Pos2::new(
            rect.right() - 8.0 * scale - width,
            rect.center().y - PILL_HEIGHT * scale / 2.0,
        ),
        Vec2::new(width, PILL_HEIGHT * scale),
    )
}

/// Draws the "Set Current" pill in `pill` and returns whether it was pressed
/// this frame (mouse, Enter or Space). It takes the press from whatever lies
/// under it. Draw it after the thing beneath, and only from the frame after the
/// pointer is over it (see [`list_row_current`]).
pub(crate) fn set_current_pill(ui: &mut Ui, pill: Rect, id: Id, scale: f32) -> bool {
    let c = colors(ui);
    let font = FontId::proportional(12.0 * scale);
    let button = ui.interact(pill, id, Sense::click());
    let enabled = ui.is_enabled();
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, PILL_TEXT));
    let pressed = button.clicked();
    let (fill, strong, window) = match crate::interface_tokens::theme_colors(ui) {
        Some(t) => (t.primary, t.text_strong, t.popup_background),
        None => {
            let v = ui.visuals();
            // The footer's main button is this blue in Light too.
            (c.primary, v.strong_text_color(), v.window_fill)
        }
    };
    let ink = pill_ink(fill, strong, window);
    let painter = ui.painter();
    painter.rect_filled(pill, pill.height() / 2.0, fill);
    if ui.memory(|m| m.has_focus(id)) {
        let ring = ui.visuals().selection.stroke.color;
        let stroke = Stroke::new(2.0, ring);
        painter.rect_stroke(pill, pill.height() / 2.0, stroke, StrokeKind::Outside);
    }
    painter.text(pill.center(), Align2::CENTER_CENTER, PILL_TEXT, font, ink);
    pressed
}

/// The caption ink of a pill on `fill`: the theme's strong text or the window's
/// fill, whichever reads better (as in `slide_choice`).
pub(crate) fn pill_ink(fill: Color32, strong: Color32, window: Color32) -> Color32 {
    let contrast = |ink| crate::os_style::contrast_ratio(ink, fill);
    if contrast(strong) >= contrast(window) {
        strong
    } else {
        window
    }
}

/// The shared allocation of a list row of `height`: a click target, and its
/// name for a screen reader.
pub(crate) fn allocate_row(
    ui: &mut Ui,
    height: f32,
    label: &str,
    picked: bool,
) -> (Rect, Response) {
    let size = Vec2::new(ui.available_width(), height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::ListBoxOption, ui.is_enabled(), picked, label)
    });
    (rect, response)
}

/// How a row's name is set: in italics, and cut short of `right_limit` (a
/// sample sits beyond it). The default is the plain list row.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NameStyle {
    /// Italic name (a built-in the user cannot change).
    pub italic: bool,
    /// The name's right edge, in place of the row's own right padding.
    pub right_limit: Option<f32>,
}

/// One chip beside a list row's name: its words, and what they mean on hover.
#[derive(Clone, Copy, Debug)]
pub struct ListChip<'a> {
    pub label: &'a str,
    pub hint: &'a str,
}

impl<'a> ListChip<'a> {
    /// A chip with no hover hint.
    pub fn new(label: &'a str) -> Self {
        Self { label, hint: "" }
    }

    /// Sets the hover hint.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }
}

/// A chip's text size, its padding on each side, the gap after it, its height,
/// and its corner radius, at 100%: a small outlined word that stays well
/// inside a 22 row. The text is the note's size (11); the height leaves 3
/// above and below it.
const CHIP_TEXT: f32 = 11.0;
const CHIP_PAD: f32 = 4.0;
const CHIP_GAP: f32 = 6.0;
const CHIP_HEIGHT: f32 = 16.0;
const CHIP_RADIUS: f32 = 3.0;

/// Paints a row in `rect`: its fill, the `lead` room (for `paint`), the quiet
/// `trailing` word, the `chips` after the label, and the label cut short of
/// them and of `reserve` on the right. Returns whether the label was cut.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_row(
    ui: &mut Ui,
    rect: Rect,
    response: &Response,
    label: &str,
    trailing: &str,
    picked: bool,
    lead: f32,
    reserve: f32,
    chips: &[ListChip<'_>],
    name: NameStyle,
    paint: impl FnOnce(&egui::Painter, Rect),
) -> bool {
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let scale = crate::theme::current_text_scale(ui);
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
    let selection = v.selection.stroke;
    // The pill sits over the row, so the row's own hover is lost to it: the
    // pointer over the row's rectangle still counts.
    let hovered = response.hovered() || ui.rect_contains_pointer(rect);
    let painter = ui.painter().clone();
    let radius = 5.0 * scale;
    if picked {
        painter.rect_filled(rect, radius, gray);
    } else if hovered {
        painter.rect_filled(rect, radius, hover);
    }
    let lead_room = Rect::from_min_max(
        rect.left_top(),
        Pos2::new(rect.left() + lead, rect.bottom()),
    );
    if lead > 0.0 {
        paint(&painter, lead_room);
    }
    let pad = 8.0 * scale;
    let mut right = name.right_limit.unwrap_or(rect.right() - pad - reserve);
    if !trailing.is_empty() {
        let at = Pos2::new(right, rect.center().y);
        let font = FontId::proportional(12.0 * scale);
        // The word reads on the fill it is drawn on, picked, pointed, or neither.
        let panel = ui.visuals().panel_fill;
        let under = if picked {
            crate::os_style::blend_over(gray, panel)
        } else if hovered {
            crate::os_style::blend_over(hover, panel)
        } else {
            panel
        };
        let quiet = crate::os_style::ensure_contrast(
            crate::os_style::blend_over(quiet, under),
            under,
            ink,
            4.5,
        );
        let word = painter.text(at, Align2::RIGHT_CENTER, trailing, font, quiet);
        right = word.left() - pad;
    }
    // The chips, laid out after the name: their room comes off the name's
    // right, before the trailing word.
    let chip_font = FontId::proportional(CHIP_TEXT * scale);
    let chip_ink = ui.visuals().warn_fg_color;
    let chip_galleys: Vec<_> = chips
        .iter()
        .map(|chip| painter.layout_no_wrap(chip.label.to_owned(), chip_font.clone(), chip_ink))
        .collect();
    let chips_width: f32 = chip_galleys
        .iter()
        .map(|g| g.size().x + 2.0 * CHIP_PAD * scale)
        .sum::<f32>()
        + CHIP_GAP * scale * chips.len().saturating_sub(1) as f32;
    if !chips.is_empty() {
        right -= chips_width + CHIP_GAP * scale;
    }
    let left = rect.left() + pad + lead;
    let font = FontId::proportional(LIST_TEXT * scale);
    let format = egui::TextFormat {
        font_id: font,
        color: ink,
        italics: name.italic,
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::single_section(label.to_owned(), format);
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - left).max(0.0));
    let galley = painter.layout_job(job);
    let cut = galley.elided;
    let at = Pos2::new(left, rect.center().y - galley.size().y / 2.0);
    let name_right = at.x + galley.size().x;
    painter.galley(at, galley, ink);
    let mut chip_left = name_right + CHIP_GAP * scale;
    for (i, (chip, galley)) in chips.iter().zip(chip_galleys).enumerate() {
        let size = Vec2::new(
            galley.size().x + 2.0 * CHIP_PAD * scale,
            CHIP_HEIGHT * scale,
        );
        let chip_rect =
            Rect::from_min_size(Pos2::new(chip_left, rect.center().y - size.y / 2.0), size);
        painter.rect_stroke(
            chip_rect,
            CHIP_RADIUS * scale,
            Stroke::new(1.0, chip_ink),
            StrokeKind::Inside,
        );
        painter.galley(
            chip_rect.left_top() + Vec2::new(CHIP_PAD * scale, (size.y - galley.size().y) / 2.0),
            galley,
            chip_ink,
        );
        if !chip.hint.is_empty() {
            let hint = ui.interact(
                chip_rect,
                response.id.with(("list_chip", i)),
                Sense::hover(),
            );
            hint.hover_hint(chip.hint);
        }
        chip_left = chip_rect.right() + CHIP_GAP * scale;
    }
    if response.has_focus() {
        painter.rect_stroke(rect, radius, selection, StrokeKind::Inside);
    }
    cut
}

#[cfg(test)]
mod tests;
