//! The centered framed message box shown while the bottom panel is folded
//! (SDB TASK-974, TASK-921). It holds the running command's prompt and newest
//! line, a fading message, or a long-operation notice. [`paint`] is painted only,
//! never interacted with, so it takes no clicks from the drawing. A load with
//! steps and Cancel is [`loading_notice`].
//!
//! The host keeps the folded panel's rect, the cards to keep out of, and the
//! Escape key (it also dismisses its own notes). The kit keeps the line
//! choice, the fade, the repaint timing and the placement.

use std::collections::VecDeque;
use std::time::Instant;

use crate::command_status_panel::{FeedEntry, FEED_FADE_SECS, FEED_HOLD_SECS};
use crate::layers::Layer;

mod loading;
pub use loading::*;

#[cfg(test)]
mod tests;

const NOTICE_REPAINT: &str = "spatial_ui_kit.message_box.notice_repaint_at";
const COMMAND_REPAINT: &str = "spatial_ui_kit.message_box.command_repaint_at";
const HINT_REPAINT: &str = "spatial_ui_kit.message_box.hint_repaint_at";

/// One line of the box: its words, how opaque it is, and the moment it
/// finishes fading, for the one repaint that moment needs.
pub struct BoxLine {
    pub text: String,
    pub alpha: f32,
    pub repaint: Option<(&'static str, Instant)>,
}

/// The box's own state: whether Escape dismissed it, and the long-operation
/// notice and when it first showed. Changed notice words are a new showing,
/// so they clear a dismissal.
#[derive(Debug, Default)]
pub struct MessageBoxState {
    dismissed: bool,
    notice: Option<(String, Instant)>,
}

impl MessageBoxState {
    /// Escape: hide the notice and the message. A running prompt stays.
    pub fn dismiss(&mut self) {
        self.dismissed = true;
    }

    /// True after Escape, until the notice words change.
    pub fn is_dismissed(&self) -> bool {
        self.dismissed
    }

    /// The box's lines, top to bottom: the notice, then a running command's
    /// newest line and its prompt, or, with no command, the newest message.
    /// `options` are the labels of the running prompt's options (for example
    /// `["Radius"]`), and `step_prompt` is the app's own prompt for the step.
    /// Dismissed, the notice and the message are left out; the prompt stays.
    pub fn lines(
        &mut self,
        feed: &VecDeque<FeedEntry>,
        options: &[&str],
        step_prompt: Option<&str>,
        notice: Option<&str>,
    ) -> Vec<BoxLine> {
        let notice_line = self.notice_line(notice);
        let dismissed = self.dismissed;
        let mut lines = Vec::new();
        if !dismissed {
            if let Some(line) = notice_line {
                lines.push(line);
            }
        }
        if let Some((prompt, newest)) = active_collapsed_command_lines(feed, options, step_prompt) {
            if !dismissed {
                if let Some((text, at)) = newest {
                    lines.push(BoxLine {
                        text,
                        alpha: feed_line_alpha(at),
                        repaint: Some((COMMAND_REPAINT, at)),
                    });
                }
            }
            lines.push(BoxLine {
                text: prompt,
                alpha: 1.0,
                repaint: None,
            });
        } else if lines.is_empty() && !dismissed {
            if let Some((text, alpha)) = folded_hint(feed, options) {
                lines.push(BoxLine {
                    text,
                    alpha,
                    // One ask at the moment the newest line ages out, so the fade
                    // finishes without a mouse move and without repainting forever.
                    repaint: feed.back().map(|entry| (HINT_REPAINT, entry.at)),
                });
            }
        }
        lines
    }

    /// The notice as a fading line. It shows once when its words start, then
    /// fades, and does not show again while the same words stay up. It never
    /// holds the box or asks for a repaint after it has faded.
    fn notice_line(&mut self, notice: Option<&str>) -> Option<BoxLine> {
        let Some(text) = notice else {
            self.notice = None;
            return None;
        };
        let at = match &self.notice {
            Some((shown, at)) if shown == text => *at,
            _ => {
                let at = Instant::now();
                self.notice = Some((text.to_owned(), at));
                // Changed words are a new showing: Escape dismissed the last one,
                // not this one.
                self.dismissed = false;
                at
            }
        };
        let alpha = feed_line_alpha(at);
        (alpha > 0.0).then(|| BoxLine {
            text: text.to_owned(),
            alpha,
            repaint: Some((NOTICE_REPAINT, at)),
        })
    }
}

/// What the folded hint says, and how opaque. A result or message is the
/// newest row, which fades. While the running step offers options the hint is
/// that step's prompt, with its options in brackets, and it stays: the
/// buttons are folded away, so this is where the options are read. A newer
/// row (what an option just changed) shows under it until it would have faded.
pub fn folded_hint(feed: &VecDeque<FeedEntry>, options: &[&str]) -> Option<(String, f32)> {
    let newest = feed.back()?;
    let age = newest.at.elapsed().as_secs_f32();
    let lifetime = FEED_HOLD_SECS + FEED_FADE_SECS;
    let prompt = if options.is_empty() {
        None
    } else {
        feed.iter().rev().find(|entry| {
            options
                .iter()
                .all(|option| entry.text.contains(&format!("[{option}")))
        })
    };
    if let Some(prompt) = prompt {
        let mut text = prompt.text.trim().to_string();
        if !std::ptr::eq(prompt, newest) && age < lifetime {
            text.push('\n');
            text.push_str(newest.text.trim());
        }
        return Some((text, 1.0));
    }
    let alpha = feed_line_alpha(newest.at);
    (alpha > 0.0).then(|| (newest.text.clone(), alpha))
}

/// Where the folded box of `size` goes: centered along the bottom edge of the
/// work area, lifted above the folded panel and above any card in the way
/// (TASK-974: the box never covers the panel or the cards above it).
pub fn folded_hint_rect(
    folded: egui::Rect,
    work: egui::Rect,
    size: egui::Vec2,
    keep_out: &[egui::Rect],
) -> egui::Rect {
    const GAP: f32 = 8.0;
    let width = size.x.min(work.width());
    let x = (work.center().x - width / 2.0).max(work.left());
    let mut rect = egui::Rect::from_min_size(
        egui::pos2(x, work.bottom() - GAP - size.y),
        egui::vec2(width, size.y),
    );
    // Lift above each obstacle in turn; a few passes settle a box that lands
    // over two stacked cards, and the work area's top is the floor.
    for _ in 0..keep_out.len() + 1 {
        let Some(hit) = keep_out
            .iter()
            .chain(std::iter::once(&folded))
            .filter(|obstacle| rect.intersects(**obstacle))
            .min_by(|a, b| a.top().total_cmp(&b.top()))
        else {
            break;
        };
        rect = rect.translate(egui::vec2(0.0, hit.top() - GAP - rect.bottom()));
    }
    rect.translate(egui::vec2(0.0, (work.top() - rect.top()).max(0.0)))
}

/// The running command's lines while folded: the step prompt the app is
/// showing for it, or, failing that, the prompt row of the options it is
/// offering. `None` when no command is running (TASK-921): a plain result or
/// message row is not a command, so it stays the fading hint's business.
///
/// The second value is the newest feed line, while it is fresh and comes from
/// this command (what an option just changed, "Multiple: on"), with its
/// timestamp for fading and for one repaint at the moment it ages out.
pub fn active_collapsed_command_lines(
    feed: &VecDeque<FeedEntry>,
    options: &[&str],
    step_prompt: Option<&str>,
) -> Option<(String, Option<(String, Instant)>)> {
    let step = step_prompt.filter(|t| !t.trim().is_empty());
    if step.is_none() && options.is_empty() {
        return None;
    }
    let prompt_entry = if step.is_none() {
        feed.iter().rev().find(|entry| {
            options
                .iter()
                .all(|option| entry.text.contains(&format!("[{option}")))
        })
    } else {
        None
    };
    let prompt = match (step, prompt_entry) {
        (Some(text), _) => text.trim().to_owned(),
        (None, Some(entry)) => entry.text.trim().to_owned(),
        (None, None) => return None,
    };
    if prompt.is_empty() {
        return None;
    }
    // The prompt row marks where this command's own lines start: anything
    // above it belongs to an earlier command, however fresh it still looks
    // (P3D item 1). Without that row there is no proof the newest line is
    // this command's, so only the prompt shows.
    let anchor = match (step, prompt_entry) {
        (Some(text), _) => feed.iter().rposition(|entry| entry.text.trim() == text),
        (None, Some(entry)) => feed.iter().rposition(|e| std::ptr::eq(e, entry)),
        (None, None) => None,
    };
    let newest_index = feed.len().checked_sub(1);
    let Some(newest) = feed.back() else {
        return Some((prompt, None));
    };
    let newest_text = newest.text.trim();
    let fresh = newest.at.elapsed().as_secs_f32() < FEED_HOLD_SECS + FEED_FADE_SECS;
    let from_this_command = anchor
        .zip(newest_index)
        .is_some_and(|(anchor, newest)| newest > anchor);
    if !fresh || !from_this_command || newest_text.is_empty() {
        return Some((prompt, None));
    }
    Some((prompt, Some((newest_text.to_owned(), newest.at))))
}

/// How opaque a feed line `at` is now: solid through the hold, then fading.
pub fn feed_line_alpha(at: Instant) -> f32 {
    let age = at.elapsed().as_secs_f32();
    if age <= FEED_HOLD_SECS {
        1.0
    } else {
        (1.0 - (age - FEED_HOLD_SECS) / FEED_FADE_SECS).clamp(0.0, 1.0)
    }
}

/// Asks for one repaint at the moment a fading line goes, once per line and
/// never every frame: a running command with no mouse movement must not keep
/// the app painting (TASK-974).
pub fn request_repaint_when_faded(ctx: &egui::Context, key: &'static str, at: Instant) {
    let id = egui::Id::unique(key);
    let already: Option<Instant> = ctx.data(|d| d.get_temp(id));
    if already != Some(at) {
        ctx.data_mut(|d| d.insert_temp(id, at));
        let remaining = FEED_HOLD_SECS + FEED_FADE_SECS - at.elapsed().as_secs_f32();
        ctx.request_repaint_after(std::time::Duration::from_secs_f32(remaining.max(0.0)));
    }
}

/// The layer the box paints in: `layer`'s order, with a fixed id of its own.
fn box_layer(layer: Layer) -> egui::LayerId {
    egui::LayerId::new(
        layer.order(),
        egui::Id::unique("spatial_ui_kit.message_box.layer"),
    )
}

/// Paints the box for `lines`, centered in `work` and clear of `folded` and
/// `keep_out`, in `layer`'s order. `text_size` is the points the lines are set
/// in (the host applies its own zoom). Returns the box's rect, or `None` when
/// there are no lines (nothing is painted).
pub fn paint(
    ui: &egui::Ui,
    lines: &[BoxLine],
    folded: egui::Rect,
    work: egui::Rect,
    keep_out: &[egui::Rect],
    text_size: f32,
    layer: Layer,
) -> Option<egui::Rect> {
    if lines.is_empty() {
        return None;
    }
    let ctx = ui.ctx();
    for line in lines {
        if let Some((key, at)) = line.repaint {
            request_repaint_when_faded(ctx, key, at);
        }
    }
    let visuals = ui.visuals();
    let font = egui::FontId::monospace(text_size);
    let wrap_width = (work.width() - 40.0).clamp(80.0, 480.0);
    let ink = visuals.text_color();
    let galleys: Vec<_> = lines
        .iter()
        .map(|line| {
            (
                ctx.fonts_mut(|fonts| {
                    fonts.layout(line.text.clone(), font.clone(), ink, wrap_width)
                }),
                line.alpha,
            )
        })
        .collect();
    let row_gap = 2.0;
    let text_h: f32 = galleys
        .iter()
        .map(|(galley, _)| galley.size().y)
        .sum::<f32>()
        + row_gap * galleys.len().saturating_sub(1) as f32;
    let text_w = galleys
        .iter()
        .map(|(galley, _)| galley.size().x)
        .fold(0.0, f32::max);
    let size = egui::vec2(text_w, text_h) + egui::vec2(16.0, 10.0);
    let rect = folded_hint_rect(folded, work, size, keep_out);
    let alpha = lines.iter().map(|line| line.alpha).fold(0.0_f32, f32::max);
    let painter = ctx.layer_painter(box_layer(layer));
    painter.rect_filled(rect, 4.0, visuals.window_fill.gamma_multiply(alpha));
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(
            1.0,
            visuals
                .widgets
                .noninteractive
                .bg_stroke
                .color
                .gamma_multiply(alpha),
        ),
        egui::StrokeKind::Inside,
    );
    let mut y = rect.min.y + 5.0;
    for (galley, alpha) in galleys {
        let h = galley.size().y;
        painter.galley(
            egui::pos2(rect.min.x + 8.0, y),
            galley,
            ink.gamma_multiply(alpha),
        );
        y += h + row_gap;
    }
    Some(rect)
}
