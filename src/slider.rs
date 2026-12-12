//! The one slider look (One Look, Chris 2026-12-12): a line 4 tall, filled up
//! to a round handle 12 across. egui's own slider does the work underneath
//! (dragging, arrow keys, the screen-reader value); only the paint is ours,
//! because egui gives the line and the resting handle one colour.

use egui::{Pos2, Rect, Response, Stroke, StrokeKind, Ui, Vec2};
use std::ops::RangeInclusive;

/// The line's height.
pub const LINE_HEIGHT: f32 = 4.0;
/// The handle's width.
pub const HANDLE_SIZE: f32 = 12.0;

/// A slider over `range`, as wide as the style's slider width. `step` rounds
/// the value. It has no value box; see
/// [`crate::number_slider::NumberSlider`] for the one with a number beside it.
pub fn round_slider(
    ui: &mut Ui,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: Option<f64>,
) -> Response {
    let scale = crate::theme::current_text_scale(ui);
    let handle = HANDLE_SIZE * scale;
    let response = ui
        .scope(|ui| {
            // egui's handle is 2 / 2.5 of the widget's height across, so this
            // height makes its handle, and the travel it allows, match ours.
            let style = ui.style_mut();
            style.spacing.interact_size.y = handle * 1.25;
            for font in style.text_styles.values_mut() {
                font.size = 1.0;
            }
            style.visuals.handle_shape = egui::style::HandleShape::Circle;
            let mut slider = egui::Slider::new(value, range.clone()).show_value(false);
            if let Some(step) = step {
                slider = slider.step_by(step);
            }
            ui.set_opacity(0.0);
            ui.add(slider)
        })
        .inner;

    let (line, knob, fill) = match crate::interface_tokens::theme_colors(ui) {
        Some(c) => (c.field_border, c.switch_knob, c.primary),
        None => {
            let v = ui.visuals();
            let line = v.widgets.noninteractive.bg_stroke.color;
            (line, v.extreme_bg_color, v.selection.bg_fill)
        }
    };
    let rect = response.rect;
    let travel = rect.x_range().shrink(handle / 2.0);
    let span = range.end() - range.start();
    let share = if span == 0.0 {
        0.0
    } else {
        ((*value - range.start()) / span).clamp(0.0, 1.0) as f32
    };
    let x = egui::lerp(travel.min..=travel.max, share);
    let y = rect.center().y;
    let half = LINE_HEIGHT * scale / 2.0;
    let rail =
        |from: f32, to: f32| Rect::from_min_max(Pos2::new(from, y - half), Pos2::new(to, y + half));
    let painter = ui.painter();
    painter.rect_filled(rail(rect.left(), rect.right()), half, line);
    painter.rect_filled(rail(rect.left(), x), half, fill);
    // The thin edge keeps a white handle visible on a light window.
    let disc = Rect::from_center_size(Pos2::new(x, y), Vec2::splat(handle));
    let edge = Stroke::new(1.0, line);
    painter.rect(disc, handle / 2.0, knob, edge, StrokeKind::Inside);
    if response.has_focus() {
        let ring = ui.visuals().selection.stroke;
        painter.rect_stroke(
            disc.expand(2.0),
            handle / 2.0 + 2.0,
            ring,
            StrokeKind::Inside,
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput, Shape};

    fn frame(ctx: &egui::Context, events: Vec<Event>, value: &mut f64) -> (Response, Vec<Rect>) {
        let mut response = None;
        let out = crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(300.0))),
                events,
                ..Default::default()
            },
            |ui| response = Some(round_slider(ui, value, 0.0..=100.0, None)),
        ));
        let rects = out.shapes.iter().filter_map(|s| match &s.shape {
            Shape::Rect(r) if r.fill != egui::Color32::TRANSPARENT => Some(r.rect),
            _ => None,
        });
        (response.expect("drawn"), rects.collect())
    }

    #[test]
    fn the_line_is_4_tall_and_the_handle_a_12_point_circle() {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let (_, rects) = frame(&ctx, Vec::new(), &mut 50.0);
        let tail = &rects[rects.len() - 3..];
        assert!((tail[0].height() - LINE_HEIGHT).abs() < 0.01);
        assert!((tail[1].height() - LINE_HEIGHT).abs() < 0.01);
        assert_eq!(tail[2].size(), Vec2::splat(HANDLE_SIZE));
        assert!((tail[2].center().x - tail[0].center().x).abs() < 0.01);
    }

    /// The painted handle is where egui's is: pressing at a spot puts the
    /// handle's middle under the pointer.
    #[test]
    fn the_handle_goes_to_the_pointer() {
        for percent in [100_u16, 150] {
            handle_under_pointer_at(percent);
        }
    }

    fn handle_under_pointer_at(percent: u16) {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
        let mut value = 0.0;
        let (response, _) = frame(&ctx, Vec::new(), &mut value);
        let at = response.rect.lerp_inside(Vec2::new(0.7, 0.5));
        let press = Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, vec![Event::PointerMoved(at)], &mut value);
        frame(&ctx, vec![press], &mut value);
        let (_, rects) = frame(&ctx, Vec::new(), &mut value);
        let handle = rects.last().expect("handle").center().x;
        assert!(
            (handle - at.x).abs() < 1.5,
            "at {percent}%: handle {handle}, pointer {}",
            at.x
        );
    }

    /// The line and handle grow with the text (4 and 12 at 100%, 6 and 18 at
    /// 150%), and the handle's travel with them.
    #[test]
    fn the_line_and_handle_scale_with_the_text() {
        for (percent, line, handle) in [(100_u16, 4.0, 12.0), (150, 6.0, 18.0)] {
            let ctx = egui::Context::default();
            crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
            let (_, rects) = frame(&ctx, Vec::new(), &mut 50.0);
            let tail = &rects[rects.len() - 3..];
            assert!((tail[0].height() - line).abs() < 0.01, "{percent}%: line");
            assert!((tail[1].height() - line).abs() < 0.01, "{percent}%: fill");
            assert_eq!(tail[2].size(), Vec2::splat(handle), "{percent}%: handle");
        }
    }
}
