//! A compact round-knob switch for on/off settings (TASK-488.1).
//!
//! Chris, 2026-11-26/27, from sketches of four styles: two segments, Off and
//! On, with the active one filled, about the size of the title bar's small
//! slider, the text at the 11 px minimum. The state reads by **position and
//! text** (which segment is filled, and the word in it) as well as colour: On
//! is filled with the theme's switch-on blue (`switch_on`, the same bright blue as the knob switch's track), Off with a neutral chip grey.
//! One-shot actions ("Unhide all", "End temporary") stay buttons.
//!
//! Colours come from the theme ([`crate::interface_tokens::theme_colors`]);
//! the built-in Light look falls back to its own visuals.

use egui::{Color32, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

/// Text size of the segment labels before the text scale (the 11 px minimum).
const LABEL_SIZE: f32 = 11.0;
/// Track height before the text scale.
const HEIGHT: f32 = 16.0;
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

/// The switch's size at the current text scale, for layouts that need it
/// before drawing.
pub fn size(ui: &Ui) -> Vec2 {
    let s = crate::theme::current_text_scale(ui);
    let font = egui::FontId::proportional(LABEL_SIZE * s);
    let widest = ["Off", "On"]
        .iter()
        .map(|t| {
            ui.painter()
                .layout_no_wrap((*t).to_owned(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let segment = widest + 2.0 * SEGMENT_PAD * s;
    egui::vec2(segment * 2.0 + 2.0 * INSET * s, HEIGHT * s)
}

/// Draws the backward-compatible segmented switch for `on`; a click, Space or Enter flips it, Left sets Off
/// and Right sets On while it has focus. `label` is what screen readers hear
/// (the setting's name). The response is `changed()` on the frame it flipped.
pub fn off_on_switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let s = crate::theme::current_text_scale(ui);
    let size = size(ui);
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
    let desired = ui.spacing().interact_size.y * Vec2::new(2.0, 1.0);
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
    }
    response
}

/// Paint the round switch; `None` is the mixed state used by multi-selection.
pub fn paint_knob_switch(
    ui: &Ui,
    rect: egui::Rect,
    how_on: Option<f32>,
    visuals: &egui::style::WidgetVisuals,
    dimmed: bool,
) {
    let tokens = crate::interface_tokens::theme_colors(ui);
    let fade = |color: Color32| {
        if dimmed {
            color.gamma_multiply(0.5)
        } else {
            color
        }
    };
    let painter = ui.painter();
    let rect = rect.expand(visuals.expansion);
    let radius = 0.5 * rect.height();
    let track_on = tokens.as_ref().map_or(visuals.bg_fill, |c| c.pill_active);
    let knob = tokens
        .as_ref()
        .map_or(visuals.fg_stroke.color, |c| c.switch_knob);
    let track = how_on.map_or(visuals.bg_fill, |t| {
        visuals.bg_fill.lerp_to_gamma(track_on, t)
    });
    painter.rect(
        rect,
        radius,
        fade(track),
        egui::Stroke::new(visuals.bg_stroke.width, fade(visuals.bg_stroke.color)),
        egui::StrokeKind::Inside,
    );
    if let Some(value) = how_on {
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), value);
        painter.circle_filled(egui::pos2(x, rect.center().y), 0.75 * radius, fade(knob));
    } else {
        let half = egui::vec2(0.45 * radius.max(rect.width() * 0.2), 0.0);
        painter.line_segment(
            [rect.center() - half, rect.center() + half],
            egui::Stroke::new(
                visuals.fg_stroke.width.max(1.5),
                fade(visuals.fg_stroke.color),
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knob_switch_draws_off_on_and_mixed_states() {
        let ctx = egui::Context::default();
        for state in [None, Some(false), Some(true)] {
            ctx.run_ui(Default::default(), |ui| {
                let mut state = state;
                let response = knob_switch(ui, &mut state, "Selection");
                assert!(response.rect.width() > response.rect.height());
            })
            .drop_without_applying_deltas();
        }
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
        let mut on = false;
        let (rect, _) = run(&mut on, Vec::new(), &ctx);
        // `HEIGHT` at the kit's default text scale (a little over 1).
        assert!(
            (HEIGHT..HEIGHT * 1.2).contains(&rect.height()),
            "{}",
            rect.height()
        );
        assert!(
            rect.width() > 30.0 && rect.width() < 64.0,
            "{}",
            rect.width()
        );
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
