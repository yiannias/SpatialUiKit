//! One window's own zoom: Ctrl +, Ctrl -, Ctrl 0 and Ctrl+wheel while the
//! pointer is over it. The rules are SDB's `panels::tab_zoom`, so a window
//! moved to the kit zooms as it did: 50% to 150%, a tenth per key, a wheel that
//! stops at 100% on the way past, and no snap back while the host saves.

use egui::{Context, Id, Key, Modifiers, Rect, Ui};

/// The smallest and largest zoom.
pub const RANGE: std::ops::RangeInclusive<f32> = 0.5..=1.5;
/// One Ctrl +/- press.
const KEY_STEP: f32 = 0.1;
/// How long a wheel that landed on 100% stays there while it keeps turning.
const HOLD_SECS: f64 = 0.3;

fn claim_id() -> Id {
    Id::unique("spatial_ui_kit_window_zoom_claim")
}

/// Whether a zooming window was under the pointer in this pass or the last:
/// the host's own Ctrl +/- (the drawing, the whole interface) stands down.
pub fn claimed(ctx: &Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(claim_id()))
        .is_some_and(|p| p + 1 >= pass)
}

/// The zoom after `steps` key presses and a wheel factor. A wheel or key that
/// would cross 100% lands on it.
fn next(base: f32, steps: i32, wheel: f32) -> f32 {
    let to = (base + KEY_STEP * steps as f32) * wheel;
    let to = (to.clamp(*RANGE.start(), *RANGE.end()) * 1000.0).round() / 1000.0;
    if (base - 1.0) * (to - 1.0) < 0.0 {
        1.0
    } else {
        to
    }
}

/// Reads this frame's zoom input for the window `id` filling `region`, whose
/// saved zoom is `saved`. Returns the zoom to draw at; when it differs from
/// `saved` the host saves it.
pub fn input(ui: &mut Ui, id: Id, region: Rect, saved: f32) -> f32 {
    input_with_ids(
        ui,
        region,
        saved,
        id.with("zoom"),
        id.with("zoom_hold"),
        false,
    )
}

/// Let migrated windows keep their original in-memory zoom and wheel state.
pub(crate) fn input_with_ids(
    ui: &mut Ui,
    region: Rect,
    saved: f32,
    last_id: Id,
    hold_id: Id,
    keyboard_taken: bool,
) -> f32 {
    read_input(ui, region, saved, (last_id, hold_id), keyboard_taken, false)
}

/// Full-frame panel zoom preserves the wheel detent during a simultaneous key
/// step, so the key can leave the detent without replaying that wheel event.
pub(crate) fn input_for_frame(
    ui: &mut Ui,
    id: Id,
    region: Rect,
    saved: f32,
    keyboard_taken: bool,
) -> f32 {
    read_input(
        ui,
        region,
        saved,
        (id.with("zoom"), id.with("zoom_hold")),
        keyboard_taken,
        true,
    )
}

fn read_input(
    ui: &mut Ui,
    region: Rect,
    saved: f32,
    (last_id, hold_id): (Id, Id),
    keyboard_taken: bool,
    whole_frame: bool,
) -> f32 {
    let saved = if saved > 0.0 { saved } else { 1.0 };
    // The save reaches us a few frames later; build on our own latest until
    // the saved value itself changes.
    let (seen, latest) = ui
        .data(|d| d.get_temp::<(f32, f32)>(last_id))
        .unwrap_or((saved, saved));
    let base = if seen == saved { latest } else { saved };

    let over = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| region.contains(p));
    let mut zoom = if whole_frame {
        next(base, 0, 1.0)
    } else {
        base
    };
    if over {
        let pass = ui.ctx().cumulative_pass_nr();
        ui.data_mut(|d| d.insert_temp(claim_id(), pass));
        let (mut steps, mut reset) = (0, false);
        if !keyboard_taken && !ui.ctx().egui_wants_keyboard_input() {
            ui.input_mut(|i| {
                for (key, step) in [(Key::Minus, -1), (Key::Equals, 1), (Key::Plus, 1)] {
                    while i.consume_key(Modifiers::COMMAND, key) {
                        steps += step;
                    }
                }
                reset = i.consume_key(Modifiers::COMMAND, Key::Num0);
            });
        }
        let (now, mut wheel) = ui.input(|i| (i.time, i.zoom_delta()));
        if let Some(at) = ui.data(|d| d.get_temp::<f64>(hold_id)) {
            if now - at >= HOLD_SECS || (!whole_frame && steps != 0) || reset {
                ui.data_mut(|d| d.remove::<f64>(hold_id));
            } else if wheel != 1.0 {
                ui.data_mut(|d| d.insert_temp(hold_id, now));
                wheel = 1.0;
            }
        }
        zoom = if reset { 1.0 } else { next(base, steps, wheel) };
        if zoom == 1.0 && base != 1.0 && wheel != 1.0 && !(whole_frame && reset) {
            ui.data_mut(|d| d.insert_temp(hold_id, now));
        } else if whole_frame && zoom != 1.0 {
            ui.data_mut(|d| d.remove::<f64>(hold_id));
        }
    }
    ui.data_mut(|d| d.insert_temp(last_id, (saved, zoom)));
    zoom
}

/// Scales the text and spacing inside `ui` together.
pub fn apply(ui: &mut Ui, zoom: f32) {
    if (zoom - 1.0).abs() < 0.001 {
        return;
    }
    let style = ui.style_mut();
    for font in style.text_styles.values_mut() {
        font.size *= zoom;
    }
    style.spacing.item_spacing *= zoom;
    style.spacing.interact_size *= zoom;
    style.spacing.button_padding *= zoom;
    style.spacing.indent *= zoom;
}

/// The zoom `ui` is drawn at, read back from its style: how much bigger its
/// body text and its control size are than the app's. Both must agree, so a
/// panel that only changes one of them is not taken for a zoomed window.
pub fn current(ui: &Ui) -> f32 {
    let app = ui.ctx().global_style();
    let body = |s: &egui::Style| s.text_styles.get(&egui::TextStyle::Body).map(|f| f.size);
    let (Some(here), Some(base)) = (body(ui.style()), body(&app)) else {
        return 1.0;
    };
    let text = here / base;
    let control = ui.spacing().interact_size.y / app.spacing.interact_size.y;
    if text.is_finite() && (text - control).abs() < 0.01 {
        text
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zoom_that_would_cross_100_percent_lands_on_it() {
        assert_eq!(next(0.95, 1, 1.0), 1.0);
        assert_eq!(next(1.05, 0, 0.8), 1.0);
        assert_eq!(next(1.0, 1, 1.0), 1.1);
        assert_eq!(next(1.45, 2, 1.0), 1.5);
    }

    #[test]
    fn the_zoom_is_read_back_and_a_lone_font_change_is_not_a_zoom() {
        let ctx = Context::default();
        ctx.run_ui(Default::default(), |ui| {
            assert_eq!(current(ui), 1.0);
            ui.scope(|ui| {
                apply(ui, 1.25);
                assert!((current(ui) - 1.25).abs() < 0.001);
                let font = crate::spacing::row_text_font(ui);
                let height = crate::spacing::row_control_height(ui, &font);
                assert!(height >= 27.5, "a 22 point control at 125% is {height}");
            });
            ui.scope(|ui| {
                let styles = &mut ui.style_mut().text_styles;
                styles.get_mut(&egui::TextStyle::Body).unwrap().size *= 0.8;
                assert_eq!(current(ui), 1.0);
            });
        })
        .drop_without_applying_deltas();
    }
}
