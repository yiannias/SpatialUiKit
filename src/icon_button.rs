//! The one icon button: a square-ish button that shows a glyph or a letter,
//! with no chrome at rest, a faint wash on hover, and, when on, the content in
//! the highlight colour over a 16% tint of it inside a 1 px frame (SDB's TEXT
//! pod look, lifted from its ribbon for TASK-738.2).
//!
//! Two layers, so a host that paints its own content (the ribbon's glyph,
//! caption and fly-out cue) still takes the one state look:
//! - [`paint_state`] paints the state chrome into a rect and returns the colour
//!   the content is drawn in;
//! - [`IconButton`] is the whole widget: allocate, sense, state look, content
//!   (a glyph painter or a letter), and a hover hint through the app-wide
//!   tooltip switch.

use crate::interface_tokens::InterfaceColors;
use crate::tooltips::ResponseTooltipExt;
use egui::{
    Color32, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetText,
};

/// Corner radius of the hover wash and the on-state tint and frame.
pub const RADIUS: f32 = 6.0;
/// How much of the highlight colour the on-state tint keeps.
pub const ON_TINT: f32 = 0.16;
/// How much of the highlight colour the on-state 1 px frame keeps.
pub const ON_FRAME: f32 = 0.7;
/// How much of the weak text colour a disabled button's content keeps.
pub const DISABLED_FADE: f32 = 0.6;

/// The state a button is drawn in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IconButtonState {
    /// On (armed, chosen, toggled on).
    pub on: bool,
    /// Can be clicked. A disabled button never shows the hover wash.
    pub enabled: bool,
    /// The pointer is over it.
    pub hovered: bool,
}

/// The content colour at rest: a step below the text colour in dark mode, so
/// a row of tools stays quiet until hovered; the inactive widget text colour
/// in light mode. Dark visuals that have been given dark ink (a light surface
/// under a dark theme) take the normal text colour instead of the fixed light
/// label.
pub fn rest_color(visuals: &egui::Visuals) -> Color32 {
    if visuals.dark_mode {
        if crate::theme::is_dark(visuals.strong_text_color()) {
            visuals.text_color()
        } else {
            InterfaceColors::DARK.text_label
        }
    } else {
        visuals.widgets.inactive.fg_stroke.color
    }
}

/// The colour the content is drawn in for `state`; `highlight` is the
/// app's highlight (SDB: `appearance::tool_accent()`).
pub fn content_color(
    visuals: &egui::Visuals,
    highlight: Color32,
    state: IconButtonState,
) -> Color32 {
    if !state.enabled {
        visuals.weak_text_color().gamma_multiply(DISABLED_FADE)
    } else if state.on {
        on_color(visuals, highlight)
    } else if state.hovered {
        visuals.strong_text_color()
    } else {
        rest_color(visuals)
    }
}

/// The contrast an on button's content keeps against its own tint: the text
/// floor, since B, I, and U are letters.
pub const ON_MIN_CONTRAST: f32 = 4.5;

/// The on-state content (and, at [`ON_FRAME`], frame) colour: `highlight`
/// itself when it reads at [`ON_MIN_CONTRAST`] against its [`ON_TINT`] tint,
/// else `highlight` mixed toward the strong text colour just far enough to
/// (Chris 2026-12-05, option A of the Designer's light-scheme note). One rule
/// for every scheme: in Neutral White it darkens Mint and Yellow; in Dark it
/// leaves Mint, Orange, and Yellow as they are. The tint is measured over the
/// window fill: the floating surface icon buttons sit on (SDB sets it to the
/// theme's popup background, which matches its surfaces; the mini ribbon sets
/// it to its own surface).
pub fn on_color(visuals: &egui::Visuals, highlight: Color32) -> Color32 {
    mix(
        highlight,
        visuals.strong_text_color(),
        readable_mix(visuals, highlight),
    )
}

/// How far (0 to 1, in 1/255 steps) [`on_color`] mixes `highlight` toward
/// the strong text colour.
fn readable_mix(visuals: &egui::Visuals, highlight: Color32) -> f32 {
    let ground = mix(visuals.window_fill, highlight, ON_TINT);
    let strong = visuals.strong_text_color();
    (0..=255u16)
        .map(|i| i as f32 / 255.0)
        .find(|&t| {
            let c = mix(highlight, strong, t);
            crate::os_style::contrast_ratio(c, ground) >= ON_MIN_CONTRAST
        })
        .unwrap_or(1.0)
}

/// `a` mixed toward `b` by `t`, per sRGB channel (as egui blends a faded
/// colour over an opaque fill).
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t)
}

/// Paints the state chrome into `rect` (on: tint and frame; hovered: the
/// wash; at rest: nothing) and returns the colour to draw the content in.
pub fn paint_state(ui: &Ui, rect: Rect, highlight: Color32, state: IconButtonState) -> Color32 {
    let visuals = ui.visuals();
    let hovered = state.enabled && state.hovered;
    if state.on {
        ui.painter()
            .rect_filled(rect, RADIUS, highlight.gamma_multiply(ON_TINT));
        ui.painter().rect_stroke(
            rect,
            RADIUS,
            Stroke::new(1.0, on_color(visuals, highlight).gamma_multiply(ON_FRAME)),
            StrokeKind::Inside,
        );
    } else if hovered {
        ui.painter()
            .rect_filled(rect, RADIUS, visuals.widgets.hovered.weak_bg_fill);
    }
    content_color(visuals, highlight, IconButtonState { hovered, ..state })
}

/// What an [`IconButton`] shows.
pub enum IconContent<'a> {
    /// A glyph: called with the painter, the button's content box, and the
    /// colour to draw in.
    Glyph(&'a dyn Fn(&Painter, Rect, Color32)),
    /// A letter or short word (B, I, U, a size): its own font, weight,
    /// slant and underline; the colour comes from the state.
    Letter(egui::RichText),
}

/// The whole icon button. Build, configure, [`Self::show`].
pub struct IconButton<'a> {
    content: IconContent<'a>,
    size: Vec2,
    highlight: Color32,
    on: bool,
    enabled: bool,
    pad: f32,
    hint: Option<WidgetText>,
    disabled_hint: Option<WidgetText>,
}

impl<'a> IconButton<'a> {
    /// A button `size` points showing `content`, drawn with `highlight` when
    /// on (SDB: `appearance::tool_accent()`).
    pub fn new(content: IconContent<'a>, size: Vec2, highlight: Color32) -> Self {
        Self {
            content,
            size,
            highlight,
            on: false,
            enabled: true,
            pad: 6.0,
            hint: None,
            disabled_hint: None,
        }
    }

    /// A glyph button.
    pub fn glyph(
        paint: &'a dyn Fn(&Painter, Rect, Color32),
        size: Vec2,
        highlight: Color32,
    ) -> Self {
        Self::new(IconContent::Glyph(paint), size, highlight)
    }

    /// A letter button.
    pub fn letter(text: impl Into<egui::RichText>, size: Vec2, highlight: Color32) -> Self {
        Self::new(IconContent::Letter(text.into()), size, highlight)
    }

    /// Drawn on (default off).
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Can be clicked (default yes). Disabled, it still hovers so its hint
    /// can say why, but never reports a click.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Inset of the glyph box from the button's edge (default 6).
    pub fn pad(mut self, pad: f32) -> Self {
        self.pad = pad;
        self
    }

    /// The hover hint (through the app-wide tooltip switch).
    pub fn hint(mut self, text: impl Into<WidgetText>) -> Self {
        self.hint = Some(text.into());
        self
    }

    /// The hover hint while disabled (through the tooltip switch).
    pub fn disabled_hint(mut self, text: impl Into<WidgetText>) -> Self {
        self.disabled_hint = Some(text.into());
        self
    }

    /// Draws the button.
    pub fn show(self, ui: &mut Ui) -> Response {
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(self.size, sense);
        let label = match &self.content {
            IconContent::Letter(text) => text.text().to_owned(),
            IconContent::Glyph(_) => self
                .hint
                .as_ref()
                .map(|h| h.text().to_owned())
                .unwrap_or_default(),
        };
        let (on, enabled) = (self.on, self.enabled);
        response
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, &label));
        if ui.is_rect_visible(rect) {
            let state = IconButtonState {
                on,
                enabled,
                hovered: response.hovered(),
            };
            let fg = paint_state(ui, rect, self.highlight, state);
            match self.content {
                IconContent::Glyph(paint) => paint(ui.painter(), rect.shrink(self.pad), fg),
                IconContent::Letter(text) => {
                    let galley = WidgetText::from(text).into_galley(
                        ui,
                        Some(egui::TextWrapMode::Extend),
                        f32::INFINITY,
                        egui::TextStyle::Button,
                    );
                    let pos = rect.center() - galley.size() / 2.0;
                    ui.painter().galley(pos, galley, fg);
                }
            }
        }
        if let Some(hint) = self.hint {
            response = response.hover_hint(hint);
        }
        if let Some(hint) = self.disabled_hint {
            response = response.disabled_hover_hint(hint);
        }
        response
    }
}

/// Gap between a group's outline and the buttons inside it, and between
/// neighbouring buttons in a group.
pub const GROUP_GAP: f32 = 2.0;
/// Corner radius of a group's outline: the buttons' [`RADIUS`] plus the gap,
/// so the corners nest.
pub const GROUP_RADIUS: f32 = RADIUS + GROUP_GAP;

/// The small framed plus's box, corner radius, the + across it, and its click
/// area, at 100% (One Look, 2026-12-12: box 16 x 16, the + 8 across, the
/// clickable area 22 x 22).
pub const PLUS_BOX: f32 = 16.0;
pub const PLUS_RADIUS: f32 = 4.0;
pub const PLUS_ARM: f32 = 8.0;
pub const PLUS_CLICK: f32 = 22.0;

/// The small framed plus (Commands & Shortcuts' add): a [`PLUS_BOX`] square,
/// 1 point line, [`PLUS_RADIUS`] corners, the + [`PLUS_ARM`] across, inside a
/// [`PLUS_CLICK`] click area. It is [`IconButton`] with the box as its glyph,
/// not a new kind of button: hover, disabled, and the hint are the icon
/// button's own.
pub fn plus_button(ui: &mut Ui, hint: impl Into<WidgetText>) -> Response {
    let s = crate::theme::current_text_scale(ui);
    let highlight = crate::interface_tokens::theme_colors(ui)
        .map_or(ui.visuals().selection.stroke.color, |c| c.highlight);
    let paint = move |p: &Painter, rect: Rect, color: Color32| {
        let box_rect = Rect::from_center_size(rect.center(), Vec2::splat(PLUS_BOX * s));
        p.rect_stroke(
            box_rect,
            (PLUS_RADIUS * s).round() as u8,
            Stroke::new(1.0, color),
            StrokeKind::Inside,
        );
        let arm = PLUS_ARM * s / 2.0;
        let c = box_rect.center();
        let stroke = Stroke::new(1.0, color);
        p.line_segment(
            [Pos2::new(c.x - arm, c.y), Pos2::new(c.x + arm, c.y)],
            stroke,
        );
        p.line_segment(
            [Pos2::new(c.x, c.y - arm), Pos2::new(c.x, c.y + arm)],
            stroke,
        );
    };
    IconButton::glyph(&paint, Vec2::splat(PLUS_CLICK * s), highlight)
        .hint(hint)
        .show(ui)
}

/// The outline colour of a group: the theme's `frame` token (framed regions),
/// else the egui separator colour.
pub fn group_stroke_color(ui: &Ui) -> Color32 {
    crate::interface_tokens::theme_colors(ui)
        .map_or(ui.visuals().widgets.noninteractive.bg_stroke.color, |c| {
            c.frame
        })
}

/// A frame that visually groups related icon buttons (alignment; bold,
/// italic, underline): a 1 px outline in the theme's `frame` colour, no
/// fill, its corners nesting around the buttons' own, the buttons laid out
/// in a row [`GROUP_GAP`] apart. It groups only; it has no state or input of
/// its own (Chris 2026-12-05, the text editor bar).
///
/// ```ignore
/// icon_button::group(ui, |ui| {
///     IconButton::letter(RichText::new("B").strong(), size, accent).on(bold).show(ui);
///     IconButton::letter(RichText::new("I").italics(), size, accent).on(italic).show(ui);
/// });
/// ```
pub fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let stroke = Stroke::new(1.0, group_stroke_color(ui));
    egui::Frame::NONE
        .stroke(stroke)
        .corner_radius(GROUP_RADIUS)
        .inner_margin(GROUP_GAP)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GROUP_GAP;
                add(ui)
            })
            .inner
        })
}

#[cfg(test)]
mod tests;
