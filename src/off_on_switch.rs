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

use egui::{Color32, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

/// Text size of the segment labels before the text scale (the 11 px minimum).
const LABEL_SIZE: f32 = 11.0;
/// egui's 12 pt title-menu text occupies 15.6 logical points at the default
/// style; its accepted 80%-scale pill is 17.6 points. Keep that ratio as the
/// single sizing rule for every switch.
const HEIGHT_PER_TEXT: f32 = 22.0 * 0.8 / 15.6;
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
    egui::vec2(height * 2.0, height)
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
            assert!((size.x - size.y * 2.0).abs() < 1e-6);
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
            assert!(
                rect.width() > 30.0 && rect.width() < 64.0,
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
