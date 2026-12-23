//! A compact round-knob switch for on/off settings (TASK-488.1).
//!
//! Chris, 2026-11-26/27, from sketches of four styles: two segments, Off and
//! On, with the active one filled, about the size of the title bar's small
//! slider, the text at the 11 px minimum. The state reads by **position and
//! text** (which segment is filled, and the word in it) as well as colour: On
//! is filled with the theme's one blue (`switch_on`, which is `pill_active`, the same as the
//! knob switch's track), Off with a neutral chip grey.
//! One-shot actions ("Unhide all", "End temporary") stay buttons.
//!
//! Colours come from the theme ([`crate::interface_tokens::theme_colors`]);
//! the built-in Light look falls back to its own visuals.

use crate::tooltips::ResponseTooltipExt;
use egui::{Color32, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

/// Text size of the segment labels before the text scale (the 11 px minimum).
const LABEL_SIZE: f32 = 11.0;
/// The Body text is 13.8125 logical points tall at 100%; the round-knob switch
/// is 16 points tall there (Chris: 30 by 16 at 100% text). Its height stays
/// this ratio of the text height, so it scales with the text.
const HEIGHT_PER_TEXT: f32 = 16.0 / 13.8125;
/// The title pill's ratio (egui's 12 pt title-menu text is 15.6 points tall,
/// and the accepted pill there is 17.6 points). Kept unchanged for
/// [`position_switch_scale`].
const POSITION_HEIGHT_PER_TEXT: f32 = 22.0 * 0.8 / 15.6;
/// The round-knob switch is twice as wide as it is tall, less 2 points: 30 by
/// 16 at 100% text.
const KNOB_WIDTH_PER_HEIGHT: f32 = 30.0 / 16.0;
/// Horizontal padding inside a segment, each side, before the text scale.
/// Keep this compact at egui 0.37's wider default text metrics.
const SEGMENT_PAD: f32 = 2.5;
/// Inset of the filled segment inside the track.
const INSET: f32 = 1.5;

struct Palette {
    track: Color32,
    track_stroke: Stroke,
    on_fill: Color32,
    on_ink: Color32,
    off_fill: Color32,
    off_ink: Color32,
    idle_ink: Color32,
    focus: Color32,
}

fn palette(ui: &Ui) -> Palette {
    match crate::interface_tokens::theme_colors(ui) {
        Some(c) => Palette {
            track: c.well,
            track_stroke: Stroke::new(1.0, c.outline),
            on_fill: c.switch_on,
            // Dark ink on the bright highlight; the well is the darkest grey.
            on_ink: c.well,
            off_fill: c.chip_hover,
            off_ink: c.text_strong,
            idle_ink: c.text_muted,
            focus: c.text_strong,
        },
        None => {
            let v = ui.visuals();
            Palette {
                // The inactive control grey: the light look's text-field
                // white would leave the track invisible on a light panel.
                track: v.widgets.inactive.weak_bg_fill,
                track_stroke: v.widgets.inactive.bg_stroke,
                on_fill: v.selection.bg_fill,
                on_ink: v.strong_text_color(),
                off_fill: v.extreme_bg_color,
                off_ink: v.strong_text_color(),
                idle_ink: v.weak_text_color(),
                focus: v.strong_text_color(),
            }
        }
    }
}

/// Height of a switch beside text of `text_height` points.
///
/// Deriving this from the row label (rather than a fixed track size) keeps
/// switches in cards, settings, dialogs and chrome in proportion as text scales.
pub fn height_for_text_height(text_height: f32) -> f32 {
    text_height * HEIGHT_PER_TEXT
}

/// Size of a round-knob switch beside text of `text_height` points.
pub fn size_for_text_height(text_height: f32) -> Vec2 {
    let height = height_for_text_height(text_height);
    egui::vec2(height * KNOB_WIDTH_PER_HEIGHT, height)
}

/// The switch's size beside the current Body text, for layouts that need it
/// before drawing.
pub fn size(ui: &Ui) -> Vec2 {
    size_for_text_height(ui.text_style_height(&egui::TextStyle::Body))
}

/// The switch's size beside the current Body text, scaled to its own labels.
pub fn segmented_size(ui: &Ui) -> Vec2 {
    let text_height = ui.text_style_height(&egui::TextStyle::Body);
    let scale = crate::theme::current_text_scale(ui);
    let font = egui::FontId::proportional(LABEL_SIZE * scale);
    let widest = ["Off", "On"]
        .iter()
        .map(|t| {
            ui.painter()
                .layout_no_wrap((*t).to_owned(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let segment = widest + 2.0 * SEGMENT_PAD * scale;
    egui::vec2(
        segment * 2.0 + 2.0 * INSET * scale,
        height_for_text_height(text_height),
    )
}

/// Draws the backward-compatible segmented switch for `on`; a click, Space or Enter flips it, Left sets Off
/// and Right sets On while it has focus. `label` is what screen readers hear
/// (the setting's name). The response is `changed()` on the frame it flipped.
pub fn off_on_switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let s = crate::theme::current_text_scale(ui);
    let size = segmented_size(ui);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    let before = *on;
    if enabled {
        if response.clicked() {
            *on = !*on;
        }
        if response.has_focus() {
            ui.input(|i| {
                if i.key_pressed(egui::Key::ArrowLeft) {
                    *on = false;
                }
                if i.key_pressed(egui::Key::ArrowRight) {
                    *on = true;
                }
            });
        }
    }
    if *on != before {
        response.mark_changed();
    }
    let value = *on;
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, value, label));

    if ui.is_rect_visible(rect) {
        let p = palette(ui);
        let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
        let radius = (size.y * 0.3).round() as u8;
        let painter = ui.painter();
        painter.rect(
            rect,
            radius,
            fade(p.track),
            p.track_stroke,
            StrokeKind::Inside,
        );
        let inner = rect.shrink(INSET * s);
        let half = inner.width() / 2.0;
        let off_rect = egui::Rect::from_min_size(inner.min, egui::vec2(half, inner.height()));
        let on_rect = egui::Rect::from_min_size(
            egui::pos2(inner.min.x + half, inner.min.y),
            egui::vec2(half, inner.height()),
        );
        let (active, fill) = if value {
            (on_rect, p.on_fill)
        } else {
            (off_rect, p.off_fill)
        };
        painter.rect_filled(active, radius.saturating_sub(1), fade(fill));
        let font = egui::FontId::proportional(LABEL_SIZE * s);
        for (text, seg, is_active, ink) in [
            ("Off", off_rect, !value, p.off_ink),
            ("On", on_rect, value, p.on_ink),
        ] {
            let color = if is_active { ink } else { p.idle_ink };
            painter.text(
                seg.center(),
                egui::Align2::CENTER_CENTER,
                text,
                font.clone(),
                fade(color),
            );
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(1.5),
                radius + 1,
                Stroke::new(1.0, p.focus),
                StrokeKind::Outside,
            );
        }
    }
    response
}

/// A round-knob switch with a three-state visual for mixed selections.
/// `None` draws a centered dash; clicking a mixed switch turns it on.
pub fn knob_switch(ui: &mut Ui, on: &mut Option<bool>, label: &str) -> Response {
    let desired = size(ui);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    let enabled = ui.is_enabled();
    if enabled && response.clicked() {
        *on = Some(!on.unwrap_or(false));
        response.mark_changed();
    }
    if enabled && response.has_focus() {
        ui.input(|input| {
            if input.key_pressed(egui::Key::ArrowLeft) && *on != Some(false) {
                *on = Some(false);
                response.mark_changed();
            }
            if input.key_pressed(egui::Key::ArrowRight) && *on != Some(true) {
                *on = Some(true);
                response.mark_changed();
            }
        });
    }
    let state = *on;
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, state.unwrap_or(false), label)
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui
            .style()
            .interact_selectable(&response, state == Some(true));
        let how_on = state.map(|value| ui.ctx().animate_bool(response.id, value));
        paint_knob_switch(ui, rect, how_on, &visuals, !enabled);
        if response.has_focus() {
            let ring = rect.expand(2.0);
            ui.painter().rect_stroke(
                ring,
                0.5 * ring.height(),
                Stroke::new(1.0, palette(ui).focus),
                StrokeKind::Outside,
            );
        }
    }
    response
}

/// Paint the round switch; `None` is the mixed state used by multi-selection.
///
/// The off track and its edge come from the theme (`switch_off_track`,
/// `switch_off_edge`), never from `visuals`' button fill: windows clear that
/// fill, which once left a bare knob (SDB TASK-768).
pub fn paint_knob_switch(
    ui: &Ui,
    rect: egui::Rect,
    how_on: Option<f32>,
    visuals: &egui::style::WidgetVisuals,
    dimmed: bool,
) {
    let tokens = crate::interface_tokens::theme_colors(ui);
    // A disabled `Ui` already fades its painter; only a switch dimmed inside an
    // enabled one is faded here.
    let fade = |color: Color32| {
        if dimmed && ui.is_enabled() {
            color.gamma_multiply(0.45)
        } else {
            color
        }
    };
    let hovered = !dimmed && ui.is_enabled() && ui.rect_contains_pointer(rect);
    let theme = ui.visuals();
    let (off_track, off_edge, hover_edge, track_on, knob) = match tokens {
        Some(c) => (
            c.switch_off_track,
            c.switch_off_edge,
            c.text_muted,
            c.pill_active,
            c.switch_knob,
        ),
        // The platform light look has no tokens.
        None => (
            theme.extreme_bg_color,
            theme.widgets.noninteractive.fg_stroke.color,
            theme.strong_text_color(),
            theme.selection.bg_fill,
            theme.widgets.noninteractive.fg_stroke.color,
        ),
    };
    let edge = if hovered { hover_edge } else { off_edge };
    let how_far = how_on.unwrap_or(0.0);
    let painter = ui.painter();
    let rect = rect.expand(visuals.expansion);
    let radius = 0.5 * rect.height();
    painter.rect(
        rect,
        radius,
        fade(off_track.lerp_to_gamma(track_on, how_far)),
        Stroke::new(1.0, fade(edge.lerp_to_gamma(track_on, how_far))),
        StrokeKind::Inside,
    );
    if let Some(value) = how_on {
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), value);
        painter.circle_filled(egui::pos2(x, rect.center().y), 0.75 * radius, fade(knob));
    } else {
        let half = egui::vec2(0.45 * radius.max(rect.width() * 0.2), 0.0);
        painter.line_segment(
            [rect.center() - half, rect.center() + half],
            Stroke::new(visuals.fg_stroke.width.max(1.5), fade(knob)),
        );
    }
}

/// The one on/off control for a setting: [`knob_switch`] for a plain `bool`
/// (moved from SDB's `sdb_ui::controls::switch`, SDB TASK-488 step 4; Chris,
/// SDB TASK-418). Use it wherever a setting is turned on or off. A checkbox
/// stays only for picking items from a list, for "don't show again" ticks,
/// and inside right-click menus; one-shot actions stay buttons. `label` is the
/// setting's name for screen readers: draw it beside the switch with
/// [`setting_switch`], or let the row that already names it do so (a form
/// row's label column, `crate::form::row_with`).
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let mut state = Some(*on);
    let response = knob_switch(ui, &mut state, label);
    if let Some(value) = state {
        *on = value;
    }
    response
}

/// [`switch`] with its name written before it on one line, for a row with no
/// label column: the drop-in for a labelled `ui.checkbox(value, "Name")`.
pub fn setting_switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    ui.horizontal(|ui| {
        ui.label(label);
        // Its own gap: some rows set item spacing to zero, which left the
        // name touching the switch ("CenterOff", found in SDB at 125%).
        ui.add_space(6.0);
        switch(ui, on, label)
    })
    .inner
}

// ---- Position switch ------------------------------------------------------
//
// A pill with one stop per setting and a knob on the current one, so the state
// reads from the knob's position and not from colour (SDB's title-bar Menu and
// Help switches, SDB TASK-354; moved here unchanged in SDB TASK-488 step 5).
// Hover or keyboard focus names the control and its current setting; Left /
// Right change it from the keyboard. Its track is still painted from the
// window's button fill; painting it from the switch-off tokens is a separate,
// pending design decision.

/// What a [`position_switch`] knob carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PositionGlyph {
    /// A plain knob.
    None,
    /// A short text, such as "?".
    Text(&'static str),
    /// Three short horizontal lines (a menu glyph).
    Lines,
}

/// SDB TASK-485: SDB's two title-bar switches are drawn at 80% of their original
/// size (Chris, 2026-11-28, markup
/// `docs/design/2026-11-28_titlebar-switch-size.png`). One factor scales the
/// pill, stops, knob and spacing together so they cannot drift apart while
/// the title bar's own height stays put.
const POSITION_SCALE: f32 = 0.8;

#[cfg(test)]
/// Height of the pill (also the rounding radius of its ends).
const POSITION_PILL_HEIGHT: f32 = 22.0 * POSITION_SCALE;
#[cfg(test)]
const POSITION_STOP_PITCH: f32 = 22.0 * POSITION_SCALE;
#[cfg(test)]
/// Room beyond the last stop at either end of the pill.
const POSITION_END_ALLOWANCE: f32 = 8.0 * POSITION_SCALE;
const POSITION_FOCUS_PAD: f32 = 3.0 * POSITION_SCALE;

/// The pill's width for `positions` stops.
#[cfg(test)]
fn position_width(positions: usize) -> f32 {
    POSITION_PILL_HEIGHT
        + POSITION_STOP_PITCH * positions.saturating_sub(1) as f32
        + POSITION_END_ALLOWANCE
}

/// The title controls use Button text; their pill height follows that text by
/// the same ratio as every other shared switch.
pub fn position_switch_scale(ui: &egui::Ui) -> f32 {
    let text_height = ui.text_style_height(&egui::TextStyle::Button);
    text_height * POSITION_HEIGHT_PER_TEXT / 22.0
}

/// Size of the title switch at this UI's text scale.
pub fn position_switch_size(ui: &egui::Ui, positions: usize) -> egui::Vec2 {
    let scale = position_switch_scale(ui);
    egui::vec2(
        22.0 * scale + 22.0 * scale * positions.saturating_sub(1) as f32 + 8.0 * scale,
        22.0 * scale,
    )
}

/// What the hover / focus card says for one setting of a [`position_switch`].
pub struct PositionStop {
    /// "Help: Brief"
    pub title: &'static str,
    /// "Show brief tooltips"
    pub detail: &'static str,
}

/// The x of stop `index` inside `rect`.
fn position_stop_x(rect: egui::Rect, index: usize, positions: usize) -> f32 {
    let first = rect.left() + rect.height() / 2.0;
    let last = rect.right() - rect.height() / 2.0;
    if positions < 2 {
        first
    } else {
        first + (last - first) * index as f32 / (positions - 1) as f32
    }
}

/// The stop nearest a click at `x`.
fn position_stop_at(rect: egui::Rect, x: f32, positions: usize) -> usize {
    (0..positions)
        .min_by(|a, b| {
            (position_stop_x(rect, *a, positions) - x)
                .abs()
                .total_cmp(&(position_stop_x(rect, *b, positions) - x).abs())
        })
        .unwrap_or(0)
}

/// Per-stop looks for [`position_switch_styled`] (the help level's tier fills
/// and darker stop dots on the Light theme). The default keeps the switch's own
/// colours, so [`position_switch`] is unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PositionLook<'a> {
    /// One track fill per stop, in stop order, shown while the knob is on that
    /// stop. A missing entry keeps the switch's own track.
    pub fills: Option<&'a [egui::Color32]>,
    /// The colour of the dots at the stops the knob is not on. `None` keeps the
    /// switch's own edge colour.
    pub stop_dot: Option<egui::Color32>,
}

/// Draws the switch centred vertically at `rect` and returns the newly chosen
/// stop, when the user clicked another one or moved it with the arrow keys.
/// `stops` has one entry per position; `current` indexes it; `glyph` is drawn
/// inside the moving knob.
pub fn position_switch(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    current: usize,
    stops: &[PositionStop],
    glyph: PositionGlyph,
) -> Option<usize> {
    position_switch_styled(
        ui,
        rect,
        id,
        current,
        stops,
        glyph,
        &PositionLook::default(),
    )
}

/// [`position_switch`] with per-stop fills and stop dots; see [`PositionLook`].
pub fn position_switch_styled(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    current: usize,
    stops: &[PositionStop],
    glyph: PositionGlyph,
    look: &PositionLook<'_>,
) -> Option<usize> {
    position_switch_styled_with_unavailable(ui, rect, id, current, stops, glyph, look, &[], "")
}

/// [`position_switch_styled`] with some stops out of reach. `unavailable[i]` is
/// `true` for a stop that cannot be chosen; stops past the end of the slice are
/// available. Such a stop is drawn dimmed, a click or arrow key that would
/// choose it reports nothing and the knob stays put, and hovering it shows
/// `hint` in place of the stop's own card.
#[allow(clippy::too_many_arguments)]
pub fn position_switch_styled_with_unavailable(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    current: usize,
    stops: &[PositionStop],
    glyph: PositionGlyph,
    look: &PositionLook<'_>,
    unavailable: &[bool],
    hint: &str,
) -> Option<usize> {
    let positions = stops.len();
    let scale = rect.height() / 22.0;
    let current = current.min(positions.saturating_sub(1));
    let is_out = |index: usize| unavailable.get(index).copied().unwrap_or(false);
    let dim = |index: usize, color: egui::Color32| {
        if is_out(index) {
            color.gamma_multiply(0.45)
        } else {
            color
        }
    };
    let response = ui.interact(rect, id, egui::Sense::click());
    let mut chosen = None;
    if let Some(pointer) = response
        .clicked()
        .then(|| response.interact_pointer_pos())
        .flatten()
    {
        chosen = Some(position_stop_at(rect, pointer.x, positions));
        response.request_focus();
    }
    if response.has_focus() {
        // Left / Right belong to the switch while it has the focus.
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
        let (left, right) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
            )
        });
        if left && current > 0 {
            chosen = Some(current - 1);
        }
        if right && current + 1 < positions {
            chosen = Some(current + 1);
        }
    }

    // A stop out of reach reports nothing, and the knob stays where it was.
    chosen = chosen.filter(|index| !is_out(*index));
    let shown = chosen.unwrap_or(current);
    let visuals = ui.visuals();
    // The track and edge are the on/off switch's own off colours (S1,
    // `switch_off_track` / `switch_off_edge`; SDB TASK-488 step 5b), so every
    // knob-in-a-track switch reads as one family; the knob is their
    // `switch_knob` too, so a light theme's grey track keeps a white knob. The
    // platform light look has no tokens and keeps the button fill, weak text
    // and strong text.
    let (track, edge, knob) = match crate::interface_tokens::theme_colors(ui) {
        Some(c) => (c.switch_off_track, c.switch_off_edge, c.switch_knob),
        None => (
            visuals.widgets.inactive.bg_fill,
            visuals.weak_text_color(),
            visuals.strong_text_color(),
        ),
    };
    let fill = look
        .fills
        .and_then(|fills| fills.get(shown).copied())
        .unwrap_or(track);
    let dot = look.stop_dot.unwrap_or(edge);
    let painter = ui.painter();
    painter.rect_filled(rect, rect.height() / 2.0, fill);
    painter.rect_stroke(
        rect,
        rect.height() / 2.0,
        egui::Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
    for index in 0..positions {
        let at = egui::pos2(position_stop_x(rect, index, positions), rect.center().y);
        if index == shown {
            painter.circle_filled(at, 8.0 * scale, dim(index, knob));
            if glyph == PositionGlyph::Lines {
                for dy in [-2.5, 0.0, 2.5] {
                    painter.line_segment(
                        [
                            egui::pos2(at.x - 3.5 * scale, at.y + dy * scale),
                            egui::pos2(at.x + 3.5 * scale, at.y + dy * scale),
                        ],
                        egui::Stroke::new(0.8 * scale, track),
                    );
                }
            } else if let PositionGlyph::Text(glyph) = glyph {
                painter.text(
                    at,
                    egui::Align2::CENTER_CENTER,
                    glyph,
                    egui::FontId::proportional(12.0 * scale),
                    track,
                );
            }
        } else {
            painter.circle_filled(at, 2.0 * scale, dim(index, dot));
        }
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(POSITION_FOCUS_PAD / POSITION_SCALE * scale),
            rect.height() / 2.0 + POSITION_FOCUS_PAD * scale,
            visuals.selection.stroke,
            egui::StrokeKind::Outside,
        );
    }
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, stops[shown].title));

    // The card that names the control is how a switch that sets the help level
    // is read, so it is not subject to the app-wide tooltip switch.
    let card = |ui: &mut egui::Ui, detail: &str| {
        ui.label(egui::RichText::new(stops[shown].title).strong());
        ui.label(detail);
    };
    let hovered_out = response
        .hover_pos()
        .is_some_and(|at| is_out(position_stop_at(rect, at.x, positions)));
    if response.has_focus() && !response.hovered() {
        response.show_tooltip_ui(|ui| card(ui, "Use arrow keys to change"));
    } else if hovered_out {
        // The switch itself is enabled (only this stop is dimmed), so the hint
        // is a plain hover hint. It says why the stop cannot be chosen.
        let _ = response.clone().hover_hint(hint);
    } else {
        response.on_hover_ui(|ui| card(ui, stops[shown].detail));
    }
    chosen.filter(|index| *index != current)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click_at(pos: egui::Pos2) -> Vec<egui::Event> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![egui::Event::PointerMoved(pos), button(true), button(false)]
    }

    /// `switch` flips its `bool` on a click, and `setting_switch` writes its
    /// name to the left of the switch on the same line.
    #[test]
    fn switch_flips_a_bool_and_setting_switch_names_it_on_the_left() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 120.0));
        let mut on = false;
        let mut rect = egui::Rect::NOTHING;
        let mut events = Vec::new();
        for frame in 0..3 {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events: std::mem::take(&mut events),
                    ..Default::default()
                },
                |ui| rect = setting_switch(ui, &mut on, "Snap").rect,
            );
            if frame == 0 {
                let label = output
                    .shapes
                    .iter()
                    .find_map(|c| match &c.shape {
                        egui::Shape::Text(t) if t.galley.text() == "Snap" => {
                            Some(t.galley.rect.translate(t.pos.to_vec2()))
                        }
                        _ => None,
                    })
                    .expect("the name is drawn");
                assert!(
                    label.right() < rect.left(),
                    "the name is left of the switch"
                );
                assert!((label.center().y - rect.center().y).abs() < 3.0, "one line");
                events = click_at(rect.center());
            }
            output.drop_without_applying_deltas();
        }
        assert!(on, "a click turns the setting on");
    }

    #[test]
    fn knob_switch_draws_off_on_and_mixed_states() {
        let ctx = egui::Context::default();
        for state in [None, Some(false), Some(true)] {
            ctx.run_ui(Default::default(), |ui| {
                let mut state = state;
                let response = knob_switch(ui, &mut state, "Selection");
                let expected = size_for_text_height(ui.text_style_height(&egui::TextStyle::Body));
                assert!((response.rect.width() - expected.x).abs() < 0.2);
                assert!((response.rect.height() - expected.y).abs() < 0.2);
            })
            .drop_without_applying_deltas();
        }
    }

    /// The style managers clear the button fill so value fields can sit in
    /// their own frames; the off switch must not go with it (SDB TASK-768).
    #[test]
    fn a_window_that_clears_its_button_fill_still_draws_the_off_track() {
        let ctx = egui::Context::default();
        let mut rect = egui::Rect::NOTHING;
        let output = ctx.run_ui(Default::default(), |ui| {
            let widgets = &mut ui.visuals_mut().widgets;
            for w in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                w.bg_fill = Color32::TRANSPARENT;
                w.weak_bg_fill = Color32::TRANSPARENT;
                w.bg_stroke = Stroke::NONE;
            }
            let mut off = Some(false);
            rect = knob_switch(ui, &mut off, "Selection").rect;
        });
        let track = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(r) if (r.rect.width() - rect.width()).abs() < 0.5 => {
                    Some(r.clone())
                }
                _ => None,
            })
            .expect("the track is painted");
        let dark = crate::interface_tokens::InterfaceColors::DARK;
        assert_eq!(track.fill, dark.well, "dark well track");
        assert_eq!(track.stroke.color, dark.pill, "thin grey edge");
        assert!(track.stroke.width >= 1.0);
        output.drop_without_applying_deltas();
    }

    #[test]
    fn switch_size_tracks_the_row_text_height() {
        for text_height in [10.0, 12.0, 16.0, 20.0] {
            let size = size_for_text_height(text_height);
            let ratio = size.y / text_height;
            assert!((ratio - HEIGHT_PER_TEXT).abs() < 1e-6);
            // 30 by 16 at 100% text, so 1.875 wide per point of height (this
            // was 2.0 before the measure, which gave 31.2 by 15.6).
            assert!((size.x - size.y * KNOB_WIDTH_PER_HEIGHT).abs() < 1e-6);
        }

        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| {
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(18.0));
        });
        ctx.run_ui(Default::default(), |ui| {
            let text_height = ui.text_style_height(&egui::TextStyle::Body);
            let size = size(ui);
            assert!((size.y / text_height - HEIGHT_PER_TEXT).abs() < 1e-6);
        })
        .drop_without_applying_deltas();
    }

    #[test]
    fn clicking_a_mixed_knob_sets_it_on() {
        let ctx = egui::Context::default();
        let mut rect = egui::Rect::NOTHING;
        ctx.run_ui(Default::default(), |ui| {
            let mut mixed = None;
            rect = knob_switch(ui, &mut mixed, "Selection").rect;
        })
        .drop_without_applying_deltas();
        let mut value = None;
        ctx.run_ui(
            egui::RawInput {
                events: vec![
                    egui::Event::PointerMoved(rect.center()),
                    egui::Event::PointerButton {
                        pos: rect.center(),
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: Default::default(),
                    },
                    egui::Event::PointerButton {
                        pos: rect.center(),
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: Default::default(),
                    },
                ],
                ..Default::default()
            },
            |ui| {
                let _ = knob_switch(ui, &mut value, "Selection");
            },
        )
        .drop_without_applying_deltas();
        assert_eq!(value, Some(true));
    }

    fn run(on: &mut bool, events: Vec<egui::Event>, ctx: &egui::Context) -> (egui::Rect, bool) {
        let mut out = (egui::Rect::NOTHING, false);
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let r = off_on_switch(ui, on, "Reveal hidden");
                out = (r.rect, r.changed());
            },
        )
        .drop_without_applying_deltas();
        out
    }

    /// Small, as Chris asked: about the title bar slider's size, text at the
    /// 11 px minimum.
    #[test]
    fn the_switch_is_compact() {
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |ui| {
            let body_height = ui.text_style_height(&egui::TextStyle::Body);
            let mut on = false;
            let rect = off_on_switch(ui, &mut on, "Reveal hidden").rect;
            assert!((rect.height() - height_for_text_height(body_height)).abs() < 0.2);
            // 30 wide at 100% text (see `knob_size_tests`): the measure, not the
            // old 31.2 the 2:1 ratio gave.
            assert!(
                rect.width() >= 30.0 && rect.width() < 64.0,
                "{}",
                rect.width()
            );
        })
        .drop_without_applying_deltas();
    }

    /// A click flips it and reports the change.
    #[test]
    fn a_click_flips_it() {
        let ctx = egui::Context::default();
        let mut on = false;
        let (rect, _) = run(&mut on, Vec::new(), &ctx);
        let at = rect.center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        run(
            &mut on,
            vec![egui::Event::PointerMoved(at), press(true)],
            &ctx,
        );
        let (_, changed) = run(&mut on, vec![press(false)], &ctx);
        assert!(on && changed);
    }
}

#[cfg(test)]
mod position_switch_tests {
    use super::*;

    fn rect(positions: usize) -> egui::Rect {
        egui::Rect::from_min_size(
            egui::pos2(100.0, 5.0),
            egui::vec2(position_width(positions), POSITION_PILL_HEIGHT),
        )
    }

    #[test]
    fn a_click_picks_the_nearest_stop() {
        for positions in [2, 3] {
            let r = rect(positions);
            for index in 0..positions {
                assert_eq!(
                    position_stop_at(r, position_stop_x(r, index, positions) + 3.0, positions),
                    index
                );
            }
            assert_eq!(position_stop_at(r, r.left() - 40.0, positions), 0);
            assert_eq!(
                position_stop_at(r, r.right() + 40.0, positions),
                positions - 1
            );
        }
    }

    /// The knob never leaves the pill and the stops are evenly spaced.
    #[test]
    fn the_stops_are_inside_the_pill_and_evenly_spaced() {
        let r = rect(3);
        let xs: Vec<f32> = (0..3).map(|i| position_stop_x(r, i, 3)).collect();
        assert!(
            xs[0] - 8.0 * POSITION_SCALE >= r.left() && xs[2] + 8.0 * POSITION_SCALE <= r.right()
        );
        assert!(((xs[1] - xs[0]) - (xs[2] - xs[1])).abs() < 1e-3);
    }

    #[test]
    fn arrow_keys_move_a_focused_switch_one_stop() {
        let stops = [
            PositionStop {
                title: "a",
                detail: "a",
            },
            PositionStop {
                title: "b",
                detail: "b",
            },
            PositionStop {
                title: "c",
                detail: "c",
            },
        ];
        let ctx = egui::Context::default();
        let id = egui::Id::unique("switch_test");
        let frame = |events: Vec<egui::Event>, current: usize| {
            let mut chosen = None;
            ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.memory_mut(|m| m.request_focus(id));
                    chosen = position_switch(ui, rect(3), id, current, &stops, PositionGlyph::None);
                },
            )
            .drop_without_applying_deltas();
            chosen
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        assert_eq!(frame(Vec::new(), 1), None);
        assert_eq!(frame(vec![key(egui::Key::ArrowRight)], 1), Some(2));
        assert_eq!(frame(vec![key(egui::Key::ArrowLeft)], 1), Some(0));
        assert_eq!(frame(vec![key(egui::Key::ArrowLeft)], 0), None);
        assert_eq!(frame(vec![key(egui::Key::ArrowRight)], 2), None);
    }

    /// SDB TASK-488 step 5b: with theme tokens the track and the knob's
    /// lines are `switch_off_track`, and the edge and stop dots are
    /// `switch_off_edge`, and the knob is `switch_knob`; the platform light look
    /// (no tokens) keeps the button fill, weak text and strong text.
    #[test]
    fn the_track_and_edge_are_the_switch_off_colours() {
        let stops = [
            PositionStop {
                title: "a",
                detail: "a",
            },
            PositionStop {
                title: "b",
                detail: "b",
            },
        ];
        let paint =
            |visuals: egui::Visuals,
             published: Option<crate::interface_tokens::InterfaceColors>| {
                let ctx = egui::Context::default();
                ctx.set_visuals(visuals);
                crate::interface_tokens::set_interface_colors(&ctx, published);
                let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    position_switch(
                        ui,
                        rect(2),
                        egui::Id::unique("track_test"),
                        0,
                        &stops,
                        PositionGlyph::Lines,
                    );
                });
                let mut rects = Vec::new();
                let mut dots = Vec::new();
                let mut lines = Vec::new();
                let mut knobs = Vec::new();
                for clipped in &out.shapes {
                    match &clipped.shape {
                        egui::Shape::Rect(r) => rects.push((r.fill, r.stroke.color)),
                        egui::Shape::Circle(c) if c.radius < 3.0 => dots.push(c.fill),
                        egui::Shape::Circle(c) => knobs.push(c.fill),
                        egui::Shape::LineSegment { stroke, .. } => lines.push(stroke.color),
                        _ => {}
                    }
                }
                out.drop_without_applying_deltas();
                (rects, dots, lines, knobs)
            };
        let fill_and_edge = |rects: &[(Color32, Color32)]| {
            let fill = rects
                .iter()
                .find(|r| r.0 != Color32::TRANSPARENT)
                .unwrap()
                .0;
            let edge = rects
                .iter()
                .find(|r| r.0 == Color32::TRANSPARENT)
                .unwrap()
                .1;
            (fill, edge)
        };

        let dark = crate::interface_tokens::InterfaceColors::DARK;
        let (rects, dots, lines, knobs) = paint(egui::Visuals::dark(), None);
        assert_eq!(knobs, vec![dark.switch_knob]);
        assert_eq!(
            fill_and_edge(&rects),
            (dark.switch_off_track, dark.switch_off_edge)
        );
        assert_eq!(dots, vec![dark.switch_off_edge]);
        assert_eq!(lines, vec![dark.switch_off_track; 3]);

        let light = egui::Visuals::light();
        // A light theme with tokens: its knob is the white `switch_knob`, not
        // the theme's black strong text.
        let (rects, _, _, knobs) = paint(light.clone(), Some(dark));
        assert_eq!(
            fill_and_edge(&rects),
            (dark.switch_off_track, dark.switch_off_edge)
        );
        assert_eq!(knobs, vec![dark.switch_knob]);
        assert_ne!(dark.switch_knob, light.strong_text_color());

        let (rects, dots, lines, knobs) = paint(light.clone(), None);
        assert_eq!(knobs, vec![light.strong_text_color()]);
        assert_eq!(
            fill_and_edge(&rects),
            (light.widgets.inactive.bg_fill, light.weak_text_color())
        );
        assert_eq!(dots, vec![light.weak_text_color()]);
        assert_eq!(lines, vec![light.widgets.inactive.bg_fill; 3]);
    }

    /// SDB TASK-485: the whole control scales together. Pre-change sizes were
    /// 52 pt for two stops and 74 pt for three; Chris asked for 80%.
    #[test]
    fn the_switches_are_eighty_percent_of_their_original_size() {
        assert!((position_width(2) - 52.0 * 0.8).abs() < 1e-3);
        assert!((position_width(3) - 74.0 * 0.8).abs() < 1e-3);
        assert!((POSITION_PILL_HEIGHT - 22.0 * 0.8).abs() < 1e-3);
        assert!((8.0 * POSITION_SCALE - 8.0 * 0.8).abs() < 1e-3);
        assert!((2.0 * POSITION_SCALE - 2.0 * 0.8).abs() < 1e-3);
    }
}

#[cfg(test)]
mod position_look_tests {
    use super::*;

    fn stops() -> [PositionStop; 3] {
        [
            PositionStop {
                title: "Off",
                detail: "",
            },
            PositionStop {
                title: "Brief",
                detail: "",
            },
            PositionStop {
                title: "Guided",
                detail: "",
            },
        ]
    }

    /// Draws the switch once and returns the shapes the frame painted.
    fn painted(current: usize, look: PositionLook<'_>) -> Vec<egui::epaint::Shape> {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(120.0, 22.0));
        let stops = stops();
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 100.0),
                )),
                ..Default::default()
            },
            |ui| {
                let _ = position_switch_styled(
                    ui,
                    rect,
                    egui::Id::unique("help_switch"),
                    current,
                    &stops,
                    PositionGlyph::None,
                    &look,
                );
            },
        );
        out.textures_delta.clear();
        out.shapes.into_iter().map(|s| s.shape).collect()
    }

    fn rect_fills(shapes: &[egui::epaint::Shape]) -> Vec<egui::Color32> {
        shapes
            .iter()
            .filter_map(|s| match s {
                egui::epaint::Shape::Rect(r) => Some(r.fill),
                _ => None,
            })
            .collect()
    }

    fn dot_fills(shapes: &[egui::epaint::Shape]) -> Vec<egui::Color32> {
        shapes
            .iter()
            .filter_map(|s| match s {
                egui::epaint::Shape::Circle(c) if c.radius == 2.0 => Some(c.fill),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_track_takes_the_fill_of_the_stop_the_knob_is_on() {
        let fills = [
            egui::Color32::RED,
            egui::Color32::GREEN,
            egui::Color32::BLUE,
        ];
        let look = PositionLook {
            fills: Some(&fills),
            stop_dot: None,
        };
        let shapes = painted(1, look);
        assert!(
            rect_fills(&shapes).contains(&egui::Color32::GREEN),
            "the track of stop 1 is its fill"
        );
        assert!(!rect_fills(&shapes).contains(&egui::Color32::RED));
    }

    #[test]
    fn the_default_look_keeps_the_switch_own_track() {
        let shapes = painted(0, PositionLook::default());
        let fills = rect_fills(&shapes);
        assert!(!fills.is_empty());
        assert!(!fills.contains(&egui::Color32::RED));
    }

    #[test]
    fn stop_dots_take_the_stop_dot_colour_and_the_knob_is_not_a_dot() {
        let look = PositionLook {
            fills: None,
            stop_dot: Some(egui::Color32::BLACK),
        };
        let shapes = painted(0, look);
        let dots = dot_fills(&shapes);
        assert_eq!(dots.len(), 2, "two stops are not the knob's: {dots:?}");
        assert!(dots.iter().all(|c| *c == egui::Color32::BLACK));
    }
}

#[cfg(test)]
mod knob_size_tests {
    //! The round-knob `switch` at 100% and 150% text: 30 by 16 points at 100%,
    //! scaled with the text.
    use super::*;

    fn knob_size(pct: u16) -> Vec2 {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(pct));
        let mut size = Vec2::ZERO;
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let mut on = false;
                size = switch(ui, &mut on, "Reveal hidden").rect.size();
            });
            out.textures_delta.clear();
        }
        size
    }

    #[test]
    fn the_round_knob_switch_is_30_by_16_at_100_and_scales_with_the_text() {
        // Text heights are rounded by egui's layout, so allow a tenth of a point.
        let at_100 = knob_size(100);
        assert!(
            (at_100.x - 30.0).abs() < 0.1 && (at_100.y - 16.0).abs() < 0.1,
            "at 100% the switch is {:.4} by {:.4}",
            at_100.x,
            at_100.y
        );
        let at_150 = knob_size(150);
        assert!(
            (at_150.x - 45.0).abs() < 0.1 && (at_150.y - 24.0).abs() < 0.1,
            "at 150% the switch is {:.4} by {:.4}",
            at_150.x,
            at_150.y
        );
    }

    /// One frame of a three-stop position switch (Off, Brief, Guided) with the
    /// knob on Brief. Returns the stop the frame chose, if any.
    fn stop_frame(ctx: &egui::Context, unavailable: &[bool], events: Vec<egui::Event>) -> Option<usize> {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(100.0, 22.0));
        let stops = [
            PositionStop { title: "Help: Off", detail: "" },
            PositionStop { title: "Help: Brief", detail: "" },
            PositionStop { title: "Help: Guided", detail: "" },
        ];
        let mut chosen = None;
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(200.0, 60.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                chosen = position_switch_styled_with_unavailable(
                    ui,
                    rect,
                    egui::Id::NULL.with("stop_test"),
                    1,
                    &stops,
                    PositionGlyph::None,
                    &PositionLook::default(),
                    unavailable,
                    "Needs the Pro plan",
                );
            },
        );
        let _ = crate::layout_output(output);
        chosen
    }

    /// A stop marked unavailable takes no click and no arrow key: the frame
    /// reports nothing, so the knob stays on Brief. The same arrow key, with
    /// the stop available, chooses it, so the key path itself works.
    #[test]
    fn an_unavailable_stop_takes_no_click_or_arrow_key_and_the_knob_stays() {
        use egui::{Event, Key, Modifiers, PointerButton, Pos2};
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let guided_out = [false, false, true];
        let guided = Pos2::new(99.0, 21.0);
        let brief = Pos2::new(60.0, 21.0);
        let press = |at: Pos2, pressed: bool| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        stop_frame(&ctx, &guided_out, Vec::new());
        stop_frame(&ctx, &guided_out, Vec::new());

        stop_frame(&ctx, &guided_out, vec![Event::PointerMoved(guided)]);
        stop_frame(&ctx, &guided_out, vec![Event::PointerMoved(guided), press(guided, true)]);
        let clicked = stop_frame(&ctx, &guided_out, vec![press(guided, false)]);
        assert_eq!(clicked, None, "a click on the unavailable Guided stop reports nothing");

        // A click on Brief, the knob's own stop, gives the switch the focus.
        stop_frame(&ctx, &guided_out, vec![Event::PointerMoved(brief)]);
        stop_frame(&ctx, &guided_out, vec![Event::PointerMoved(brief), press(brief, true)]);
        stop_frame(&ctx, &guided_out, vec![press(brief, false)]);
        let right = Event::Key {
            key: Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let keyed = stop_frame(&ctx, &guided_out, vec![right.clone()]);
        assert_eq!(keyed, None, "the arrow key takes no unavailable stop");

        let control = stop_frame(&ctx, &[], vec![right]);
        assert_eq!(control, Some(2), "with Guided available the same arrow key chooses it");
    }
}
