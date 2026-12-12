//! The sliding choice (One Look, Chris 2026-12-12: "sliding, like Help"), for
//! levels such as Simple / Advanced / Developer. A track with round ends holds
//! the words; a light thumb covers the picked one and slides to the next. The
//! track's colour gets stronger with the level, as the title bar's Help switch
//! does. Use [`crate::choice_toggle`] for a choice that has no order.

use egui::{Align2, Color32, Key, Modifiers, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui};
use egui::{Pos2, Vec2, WidgetInfo};

/// Space each side of a word.
pub const WORD_PAD: f32 = 12.0;
/// The thumb's inset from the frame.
const THUMB_INSET: f32 = 2.0;
/// How much of the highlight the top level mixes into the track (the Help
/// switch's top tier).
const TOP_TINT: f32 = 0.62;
/// Seconds for the thumb to slide.
const SLIDE_SECONDS: f32 = 0.12;

/// The ink, of two, that reads better on `fill`.
fn readable(fill: Color32, a: Color32, b: Color32) -> Color32 {
    let contrast = |ink| crate::os_style::contrast_ratio(ink, fill);
    if contrast(a) >= contrast(b) {
        a
    } else {
        b
    }
}

/// Draws the choice with `levels` in order, weakest first; `current` indexes
/// them. The track takes the theme's highlight as its tint; the built-in Light
/// theme has none, so it takes the title bar's mint (`InterfaceColors::DARK`
/// highlight), as the Help switch does. A click picks a word; with the focus
/// on it, Left and Right step. The response is `changed()` on the frame the
/// level changed.
pub fn slide_choice(ui: &mut Ui, id: egui::Id, current: &mut usize, levels: &[&str]) -> Response {
    let tint = match crate::interface_tokens::theme_colors(ui) {
        Some(colors) => colors.highlight,
        None => crate::interface_tokens::InterfaceColors::DARK.highlight,
    };
    slide_choice_tinted(ui, id, current, levels, tint)
}

/// [`slide_choice`] with its own `tint` for the track, for an app with a
/// highlight of its own. The words keep at least 4.5 to 1 against what is
/// under them.
pub fn slide_choice_tinted(
    ui: &mut Ui,
    id: egui::Id,
    current: &mut usize,
    levels: &[&str],
    tint: Color32,
) -> Response {
    let scale = crate::theme::current_text_scale(ui);
    let font = crate::spacing::row_text_font(ui);
    let height = crate::spacing::row_control_height(ui, &font);
    let widths: Vec<f32> = levels
        .iter()
        .map(|word| {
            let text =
                ui.painter()
                    .layout_no_wrap((*word).to_owned(), font.clone(), Color32::PLACEHOLDER);
            text.size().x + 2.0 * WORD_PAD * scale
        })
        .collect();
    let size = Vec2::new(widths.iter().sum(), height);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::hover());
    let enabled = ui.is_enabled();
    let last = levels.len().saturating_sub(1);
    let shown_before = (*current).min(last);

    let mut left = rect.left();
    let words: Vec<Rect> = widths
        .iter()
        .map(|w| {
            let word = Rect::from_min_size(Pos2::new(left, rect.top()), Vec2::new(*w, height));
            left += w;
            word
        })
        .collect();
    let mut picked = shown_before;
    let mut focused = false;
    for (index, word) in words.iter().enumerate() {
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let part = ui.interact(*word, id.with(index), sense);
        part.widget_info(|| {
            let on = index == shown_before;
            WidgetInfo::selected(Role::RadioButton, enabled, on, levels[index])
        });
        if part.clicked() {
            picked = index;
        }
        if part.has_focus() {
            focused = true;
            let filter = egui::EventFilter {
                horizontal_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(part.id, filter));
            let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
            if key(Key::ArrowLeft) {
                picked = shown_before.saturating_sub(1);
            } else if key(Key::ArrowRight) {
                picked = (shown_before + 1).min(last);
            }
            if picked != shown_before {
                ui.memory_mut(|m| m.request_focus(id.with(picked)));
            }
        }
    }
    if picked != *current {
        *current = picked;
        response.mark_changed();
    }

    let visuals = ui.visuals();
    let (track, thumb) = match crate::interface_tokens::theme_colors(ui) {
        Some(c) => (c.switch_off_track, c.switch_knob),
        None => (visuals.widgets.inactive.bg_fill, visuals.extreme_bg_color),
    };
    // The words take whichever of the theme's dark and light reads better on
    // what is under them: the track's tint runs from one to the other.
    let strong = visuals.strong_text_color();
    let (dark, light) = if visuals.dark_mode {
        (track, strong)
    } else {
        (strong, thumb)
    };
    let share = TOP_TINT * picked as f32 / last.max(1) as f32;
    let fill = track.lerp_to_gamma(tint, share);
    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
    let slide = if crate::motion::reduce_motion(ui.ctx()) {
        0.0
    } else {
        SLIDE_SECONDS
    };
    let Some(target) = words.get(picked) else {
        return response;
    };
    let edge = |name: &str, to: f32| {
        // Relative to the control, so a scrolled or moved window does not slide it.
        let at = to - rect.left();
        rect.left() + ui.ctx().animate_value_with_time(id.with(name), at, slide)
    };
    let knob = Rect::from_min_max(
        Pos2::new(edge("left", target.left()), rect.top()),
        Pos2::new(edge("right", target.right()), rect.bottom()),
    )
    .shrink(THUMB_INSET * scale);
    let painter = ui.painter();
    painter.rect_filled(rect, height / 2.0, fade(fill));
    painter.rect_filled(knob, knob.height() / 2.0, fade(thumb));
    for (index, word) in words.iter().enumerate() {
        let under = if index == picked { thumb } else { fill };
        let ink = readable(under, dark, light);
        painter.text(
            word.center(),
            Align2::CENTER_CENTER,
            levels[index],
            font.clone(),
            fade(ink),
        );
    }
    painter.rect_stroke(
        rect,
        height / 2.0,
        Stroke::new(1.0, crate::sketch::control_line(ui)),
        StrokeKind::Inside,
    );
    if focused {
        painter.rect_stroke(
            rect.expand(2.0),
            height / 2.0 + 2.0,
            visuals.selection.stroke,
            StrokeKind::Inside,
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput, Shape};

    const LEVELS: [&str; 3] = ["Simple", "Advanced", "Developer"];

    struct Drawn {
        rect: Rect,
        changed: bool,
        rects: Vec<egui::epaint::RectShape>,
    }

    fn frame(ctx: &egui::Context, events: Vec<Event>, level: &mut usize) -> Drawn {
        let mut seen = None;
        let out = crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0))),
                events,
                ..Default::default()
            },
            |ui| seen = Some(slide_choice(ui, egui::Id::unique("level"), level, &LEVELS)),
        ));
        let response = seen.expect("drawn");
        Drawn {
            rect: response.rect,
            changed: response.changed(),
            rects: out
                .shapes
                .into_iter()
                .filter_map(|s| match s.shape {
                    Shape::Rect(r) => Some(r),
                    _ => None,
                })
                .collect(),
        }
    }

    fn key(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    /// At 150% text the word padding and the thumb inset grow with the text:
    /// the track is then 1.5 times as wide as at 100%, and the thumb sits 3 in.
    #[test]
    fn the_padding_and_thumb_inset_follow_the_text_size() {
        let width = |percent: u16| {
            let ctx = egui::Context::default();
            crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
            let mut level = 0;
            frame(&ctx, Vec::new(), &mut level)
        };
        let (base, big) = (width(100), width(150));
        assert!(
            (big.rect.width() - 1.5 * base.rect.width()).abs() < 2.0,
            "150%: {} against 1.5 x {}",
            big.rect.width(),
            base.rect.width()
        );
        let [track, thumb, _] = &big.rects[..] else {
            panic!("{} rectangles", big.rects.len());
        };
        assert_eq!(track.rect, big.rect);
        assert!((thumb.rect.left() - big.rect.left() - 3.0).abs() < 0.01);
    }

    #[test]
    fn it_is_22_tall_with_the_thumb_2_in_and_the_frame_last() {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let mut level = 0;
        let drawn = frame(&ctx, Vec::new(), &mut level);
        assert_eq!(drawn.rect.height(), crate::spacing::ROW_CONTROL_HEIGHT);
        let [track, thumb, edge] = &drawn.rects[..] else {
            panic!("{} rectangles", drawn.rects.len());
        };
        assert_eq!(track.rect, drawn.rect);
        assert!((thumb.rect.left() - drawn.rect.left() - 2.0).abs() < 0.01);
        assert!((thumb.rect.height() - 18.0).abs() < 0.01);
        assert_eq!((edge.rect, edge.stroke.width), (drawn.rect, 1.0));
    }

    #[test]
    fn the_track_gets_stronger_with_each_level() {
        let fills: Vec<Color32> = (0..3)
            .map(|mut level| frame(&egui::Context::default(), Vec::new(), &mut level).rects[0].fill)
            .collect();
        let tint = crate::interface_tokens::InterfaceColors::DARK.highlight;
        let far = |c: &Color32| (i32::from(tint.g()) - i32::from(c.g())).abs();
        assert!(far(&fills[0]) > far(&fills[1]) && far(&fills[1]) > far(&fills[2]));
    }

    /// Every word keeps at least 4.5 to 1 against what is under it, at every
    /// level, in Dark and in Light (the built-in Light theme has no theme
    /// colours, so it takes the mint tint).
    #[test]
    fn every_word_keeps_4_5_to_1_in_dark_and_light() {
        for dark in [true, false] {
            for level in 0..LEVELS.len() {
                let ctx = egui::Context::default();
                if !dark {
                    ctx.set_visuals(egui::Visuals::light());
                }
                let mut current = level;
                let out = crate::layout_output(ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0))),
                        ..Default::default()
                    },
                    |ui| {
                        slide_choice(ui, egui::Id::unique("contrast"), &mut current, &LEVELS);
                    },
                ));
                let track = out.shapes.iter().find_map(|s| match &s.shape {
                    Shape::Rect(r) => Some(r.fill),
                    _ => None,
                });
                let thumb = out.shapes.iter().filter_map(|s| match &s.shape {
                    Shape::Rect(r) => Some(r.fill),
                    _ => None,
                });
                let thumb = thumb.clone().nth(1).expect("the thumb is painted");
                let track = track.expect("the track is painted");
                let words: Vec<_> = out
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        Shape::Text(t) => Some(t.fallback_color),
                        _ => None,
                    })
                    .collect();
                assert_eq!(words.len(), LEVELS.len());
                for (index, ink) in words.iter().enumerate() {
                    let under = if index == level { thumb } else { track };
                    let ratio = crate::os_style::contrast_ratio(*ink, under);
                    assert!(
                        ratio >= 4.5,
                        "dark {dark}, level {level}, word {index}: {ratio:.2} to 1"
                    );
                }
            }
        }
    }

    #[test]
    fn a_click_picks_a_word_and_the_arrows_step() {
        let ctx = egui::Context::default();
        let mut level = 0;
        let rect = frame(&ctx, Vec::new(), &mut level).rect;
        let at = rect.right_center() - Vec2::new(20.0, 0.0);
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, vec![Event::PointerMoved(at)], &mut level);
        frame(&ctx, vec![button(true)], &mut level);
        assert!(frame(&ctx, vec![button(false)], &mut level).changed);
        assert_eq!(level, 2);
        ctx.memory_mut(|m| m.request_focus(egui::Id::unique("level").with(2)));
        frame(&ctx, Vec::new(), &mut level);
        frame(&ctx, vec![key(Key::ArrowLeft)], &mut level);
        assert_eq!(level, 1);
        frame(&ctx, Vec::new(), &mut level);
        frame(&ctx, vec![key(Key::ArrowRight)], &mut level);
        assert_eq!(level, 2, "the focus followed the thumb");
    }
}
