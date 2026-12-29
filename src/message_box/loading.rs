//! The message box's clickable form: what a long load is doing, step by step,
//! with a Cancel button (SDB and SketchPad TASK-156). It is a quiet notice in
//! the message box's place, never a window: only Cancel takes clicks, and it
//! never takes the keyboard. Every word comes from the app.

use std::time::Duration;

use egui::{pos2, vec2, Color32, FontId, Rect, Sense, Ui, Vec2};

use crate::layers::Layer;

#[cfg(test)]
mod tests;

/// The space the box keeps from the area's bottom and from an open panel.
const GAP: f32 = 8.0;
// Sizes in multiples of the text size, so the box grows with the text.
const WIDTH: f32 = 30.0;
/// The narrowest box: it still holds a long count beside Cancel.
const MIN_WIDTH: f32 = 24.0;
const PAD: Vec2 = vec2(1.15, 0.75);
const MARK: f32 = 1.75;
const ROW: f32 = 1.5;
/// The room under the running step, where its thin line goes.
const LINE_ROOM: f32 = 0.6;
const BUTTON: f32 = 1.8;

/// How far a step of a load has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    /// Marked with a check.
    Done,
    /// Numbered, and the only step that shows a line or seconds.
    Now,
    /// Numbered and dimmed.
    ToCome,
}

/// One step of a load.
#[derive(Clone, Copy, Debug)]
pub struct LoadingStep<'a> {
    pub name: &'a str,
    pub state: StepState,
    /// The count in the app's words ("26,500 of 100,000", or "100,000"), or
    /// empty. The running step with no count shows the seconds instead.
    pub count: &'a str,
    /// The part done, 0 to 1, only when the count has a true total: the thin
    /// line under the running step.
    pub share: Option<f32>,
}

/// What [`loading_notice`] shows.
#[derive(Clone, Copy, Debug)]
pub struct LoadingNotice<'a> {
    /// The heading (what is loading), or empty for none.
    pub name: &'a str,
    pub steps: &'a [LoadingStep<'a>],
    /// How long the running step has taken.
    pub elapsed: Duration,
    /// The word on the button.
    pub cancel: &'a str,
}

/// Where the loading notice was drawn, and whether Cancel was pressed.
#[derive(Clone, Copy, Debug)]
pub struct LoadingResponse {
    pub rect: Rect,
    pub cancel_rect: Rect,
    pub cancelled: bool,
}

/// Where a loading notice of `size` goes: centered on `area`, the clear drawing
/// area, at the height of the message box. A `panel` closer than the usual gap
/// moves it straight up, never sideways, and never above the area's top.
pub fn loading_notice_rect(area: Rect, panel: Option<Rect>, size: Vec2) -> Rect {
    let mut rect = super::folded_hint_rect(Rect::NOTHING, area, size, &[]);
    if let Some(panel) = panel {
        let near = panel.expand(GAP);
        let touches = rect.left() < near.right()
            && rect.right() > near.left()
            && rect.top() < near.bottom()
            && rect.bottom() > near.top();
        if touches {
            let top = (panel.top() - GAP - size.y).max(area.top());
            rect = rect.translate(vec2(0.0, top - rect.top()));
        }
    }
    rect
}

/// `text` on one line, cut with an ellipsis at `width`.
fn line(
    ui: &Ui,
    text: &str,
    font: &FontId,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font.clone(), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// How far under its top a one-line galley's baseline lies.
fn baseline(galley: &egui::Galley) -> f32 {
    galley
        .rows
        .first()
        .and_then(|row| row.glyphs.first().map(|glyph| row.pos.y + glyph.pos.y))
        .unwrap_or(0.0)
}

/// Draws `galley` from `x` on the baseline `y`, so words and figures of the two
/// fonts stand on one line.
fn put(painter: &egui::Painter, galley: std::sync::Arc<egui::Galley>, x: f32, y: f32) {
    let top = y - baseline(&galley);
    painter.galley(pos2(x, top), galley, Color32::PLACEHOLDER);
}

/// Draws the loading notice and reads its Cancel button. Call it each frame in
/// place of [`super::paint`] while a load runs; messages come back after it.
///
/// `area` is the clear drawing area, `panel` the open bottom panel if it is
/// open, `text_size` the points the words are set in (the host applies its own
/// zoom), and `layer` the message box's. The app asks for its own frames when a
/// count changes; the box asks for one each second while it shows seconds.
pub fn loading_notice(
    ui: &Ui,
    notice: &LoadingNotice<'_>,
    area: Rect,
    panel: Option<Rect>,
    text_size: f32,
    layer: Layer,
) -> LoadingResponse {
    let ctx = ui.ctx();
    let visuals = ui.visuals();
    let t = text_size;
    let words = FontId::proportional(t);
    // Figures are fixed width, so a running count does not jitter.
    let figures = FontId::monospace(t);
    let ink = visuals.text_color();
    let strong = visuals.strong_text_color();
    let dim = ink.gamma_multiply(0.45);
    let pad = PAD * t;
    let (mark, row, gap) = (MARK * t, ROW * t, t);

    // Where the words' baseline lies under a row's middle.
    let drop = {
        let sample = line(ui, "x", &words, ink, f32::INFINITY);
        crate::text_centre::line_top_for_text(ui, &words, "x", 0.0) + baseline(&sample)
    };

    let label = line(ui, notice.cancel, &words, ink, f32::INFINITY);
    let button = vec2(label.size().x + 2.0 * t, BUTTON * t);
    let seconds = format!("{} s", notice.elapsed.as_secs());
    let mut shows_seconds = false;
    let counts: Vec<_> = notice
        .steps
        .iter()
        .map(|step| {
            let text = if step.count.is_empty() && step.state == StepState::Now {
                shows_seconds = true;
                seconds.as_str()
            } else {
                step.count
            };
            let color = if step.state == StepState::Now {
                strong
            } else {
                ink
            };
            line(ui, text, &figures, color, f32::INFINITY)
        })
        .collect();
    if shows_seconds {
        ctx.request_repaint_after(Duration::from_secs_f32(
            1.0 - notice.elapsed.as_secs_f32().fract(),
        ));
    }

    // The counts and Cancel are never cut; Cancel shares the last step's row.
    let needed = counts
        .iter()
        .enumerate()
        .map(|(i, count)| {
            let beside = if i + 1 == counts.len() {
                button.x + gap
            } else {
                0.0
            };
            2.0 * pad.x + mark + count.size().x + beside
        })
        .fold(MIN_WIDTH * t, f32::max);
    let width = (WIDTH * t).min(area.width() - 2.0 * GAP).max(needed);
    let heading = if notice.name.is_empty() { 0.0 } else { row };
    // The room under the running step for its line. The last step has it only
    // with a line, so a step with no total leaves no gap at the box's foot.
    let rooms: Vec<f32> = notice
        .steps
        .iter()
        .enumerate()
        .map(|(i, step)| {
            let last = i + 1 == notice.steps.len();
            if step.state == StepState::Now && (!last || step.share.is_some()) {
                LINE_ROOM * t
            } else {
                0.0
            }
        })
        .collect();
    let heights: Vec<f32> = rooms
        .iter()
        .enumerate()
        .map(|(i, room)| {
            let last = i + 1 == notice.steps.len();
            let base = if last { row.max(button.y) } else { row };
            base + room
        })
        .collect();
    let body: f32 = heights.iter().sum();
    let body = body.max(button.y);
    let mut rect = loading_notice_rect(area, panel, vec2(width, heading + body + 2.0 * pad.y));
    // An area too narrow or short for the box must not push it off the window.
    let screen = ctx.content_rect();
    let inside = |at: f32, size: f32, low: f32, high: f32| at.min(high - size).max(low);
    rect = Rect::from_min_size(
        pos2(
            inside(rect.left(), rect.width(), screen.left(), screen.right()),
            inside(rect.top(), rect.height(), screen.top(), screen.bottom()),
        ),
        rect.size(),
    );

    let right = rect.right() - pad.x;
    // Centered on the last step's words, above the room for its line.
    let below = rooms.last().copied().unwrap_or(0.0);
    let cancel_rect = Rect::from_min_size(
        pos2(
            right - button.x,
            rect.bottom() - pad.y - below - row.max(button.y) / 2.0 - button.y / 2.0,
        ),
        button,
    );
    // Only the button is an area, so every other click reaches the drawing.
    let id = egui::Id::unique("spatial_ui_kit.message_box.loading_cancel");
    let area_shown = egui::Area::new(id)
        .order(layer.order())
        .fixed_pos(cancel_rect.min)
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            // Clickable and not focusable: the keyboard stays where it is.
            ui.allocate_exact_size(button, Sense::CLICK).1
        });
    // The box is painted over its order's areas, so the button is kept on top
    // of them for clicks too.
    ctx.move_to_top(area_shown.response.layer_id);
    let pressed = area_shown.inner;

    let painter = ctx.layer_painter(super::box_layer(layer));
    let edge = visuals.widgets.noninteractive.bg_stroke.color;
    painter.rect_filled(rect, 4.0, visuals.window_fill);
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );

    let left = rect.left() + pad.x;
    let name_left = left + mark;
    let mut top = rect.top() + pad.y;
    if heading > 0.0 {
        let name = line(ui, notice.name, &words, strong, right - left);
        put(&painter, name, left, top + row / 2.0 + drop);
        top += row;
    }
    let fill = crate::interface_tokens::theme_colors(ui)
        .map_or(visuals.selection.bg_fill, |c| c.pill_active);
    for (i, (step, count)) in notice.steps.iter().zip(counts).enumerate() {
        let last = i + 1 == notice.steps.len();
        let base = if last { row.max(button.y) } else { row };
        let middle = top + base / 2.0;
        let end = if last {
            cancel_rect.left() - gap
        } else {
            right
        };
        let (mark_ink, name_ink) = match step.state {
            StepState::Done => (ink, ink),
            StepState::Now => (strong, strong),
            StepState::ToCome => (dim, dim),
        };
        if step.state == StepState::Done {
            let side = 0.75 * t;
            let at = Rect::from_min_size(pos2(left, middle - side / 2.0), Vec2::splat(side));
            crate::glyphs::check(&painter, at, crate::theme::ok_color(visuals));
        } else {
            let number = line(ui, &(i + 1).to_string(), &figures, mark_ink, mark);
            put(&painter, number, left, middle + drop);
        }
        let count_width = count.size().x;
        let taken = if count_width > 0.0 {
            count_width + gap
        } else {
            0.0
        };
        let name = line(ui, step.name, &words, name_ink, end - taken - name_left);
        put(&painter, name, name_left, middle + drop);
        if count_width > 0.0 {
            put(&painter, count, end - count_width, middle + drop);
        }
        if step.state == StepState::Now {
            if let Some(share) = step.share {
                let track = Rect::from_min_max(
                    pos2(name_left, top + base),
                    pos2(end, top + base + 0.22 * t),
                );
                painter.rect_filled(track, 0.0, ink.gamma_multiply(0.15));
                let done = track.width() * share.clamp(0.0, 1.0);
                let done = Rect::from_min_size(track.min, vec2(done, track.height()));
                painter.rect_filled(done, 0.0, fill);
            }
        }
        top += heights[i];
    }

    let state = if pressed.is_pointer_button_down_on() {
        &visuals.widgets.active
    } else if pressed.hovered() {
        &visuals.widgets.hovered
    } else {
        &visuals.widgets.inactive
    };
    let radius = crate::row_button::ROW_BUTTON_RADIUS;
    painter.rect_filled(cancel_rect, radius, state.weak_bg_fill);
    painter.rect_stroke(
        cancel_rect,
        radius,
        egui::Stroke::new(1.0, crate::sketch::control_line(ui)),
        egui::StrokeKind::Inside,
    );
    let label = line(
        ui,
        notice.cancel,
        &words,
        state.fg_stroke.color,
        f32::INFINITY,
    );
    let x = cancel_rect.center().x - label.size().x / 2.0;
    put(&painter, label, x, cancel_rect.center().y + drop);

    LoadingResponse {
        rect,
        cancel_rect,
        cancelled: pressed.clicked(),
    }
}
