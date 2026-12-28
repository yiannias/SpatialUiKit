//! Questions for an owner-provided window or modal card.
//!
//! Behavior reference: the file-window extraction plan and the offscreen
//! contracts in SpatialDrawingBoard's window_confirm and prompt modules.
//! The host retains the owner, window lifetime, wording, and action dispatch.

use crate::tooltips::ResponseTooltipExt;
use crate::value_field::ValueField;
use egui::{vec2, Button, Context, Id, Key, Modifiers, Rect, RichText, Ui};

mod prompt;
pub use prompt::{prompt_body, prompt_on, Prompt, PromptChoice, PromptRow};

/// Keep the same inset in a standalone prompt and an embedded card.
pub const INSET: f32 = 24.0;
/// Shared minimum target at normal scale, including Cancel and OK.
pub const BUTTON: egui::Vec2 = vec2(120.0, 34.0);
const SHORT_CARD: f32 = 148.0;

/// Keeps permanent window state and product styling out of transient questions.
pub trait DialogHost {
    /// Draw the owner-scoped surface and call the body exactly once inside it.
    fn card<R>(
        &self,
        ui: &mut Ui,
        id: Id,
        heading: &str,
        height: f32,
        body: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Construct the suggested action in the host's accent style.
    fn accent(&self, ui: &Ui, label: &str) -> Button<'static>;

    /// Finish a choice button with the host's footer border.
    fn footer_frame(&self, ui: &Ui, rect: Rect);

    /// Supply context-specific wording for a list with no choices.
    fn empty_list_hint(&self) -> RichText;

    /// Use the same scrollbars as the rest of the owner's lists.
    fn scroll_style(&self, ui: &mut Ui) {
        crate::manager_window::scroll_style(ui, crate::theme::current_text_scale(ui));
    }

    /// Opt in to reclaiming focus on every quiet frame. By default Tab can
    /// move from the name field to a button and stay there.
    fn refocus_name_on_idle(&self) -> bool {
        false
    }

    /// Style the lead question in a multi-item prompt.
    fn title(&self, text: &str) -> RichText;

    /// Style the explanation below the question.
    fn note(&self, text: &str) -> RichText;

    /// Draw the host's document glyph beside a prompt item.
    fn row_icon(&self, ui: &Ui, rect: Rect);

    /// Override when another surface owns the keyboard. Consume only handled keys.
    fn consume(&self, ctx: &Context, key: Key) -> bool {
        ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key))
    }

    /// Share the host's shortcut policy with prompts in standalone windows.
    fn prompt_key(&self, ctx: &Context) -> Option<PromptChoice> {
        if self.consume(ctx, Key::Enter) {
            return Some(PromptChoice::Primary);
        }
        self.consume(ctx, Key::Escape)
            .then_some(PromptChoice::Cancel)
    }

    /// Resolve Enter before Escape so callers can route both to the same action.
    fn answer(&self, ctx: &Context, enter: usize, escape: usize) -> Option<usize> {
        if self.consume(ctx, Key::Enter) {
            return Some(enter);
        }
        self.consume(ctx, Key::Escape).then_some(escape)
    }
}

/// Presentation choices independent of the default keyboard action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderChoicesOptions<'a> {
    /// Index of the emphasized button, if any.
    pub accent_choice: Option<usize>,
    /// Unavailable index and the explanation to show on hover.
    pub disabled_choice: Option<(usize, &'a str)>,
    /// Omit the message and its spacing for title-only questions.
    pub body: Option<&'a str>,
    /// Height requested from the enclosing card, in points.
    pub height: f32,
}

impl Default for RenderChoicesOptions<'_> {
    fn default() -> Self {
        Self {
            height: SHORT_CARD,
            body: None,
            disabled_choice: None,
            accent_choice: None,
        }
    }
}

/// A conventional question emphasizes the Enter target.
#[allow(clippy::too_many_arguments)]
pub fn render_choices_with_id(
    host: &impl DialogHost,
    ui: &mut Ui,
    id: Id,
    heading: &str,
    message: &str,
    labels: &[&str],
    enter: usize,
    escape: usize,
) -> Option<usize> {
    let options = RenderChoicesOptions {
        body: Some(message),
        accent_choice: Some(enter),
        ..Default::default()
    };
    choices_on(host, ui, id, heading, labels, enter, escape, options)
}

/// Return a clicked or keyboard-selected index. An empty set opens no card.
/// An unavailable shortcut is consumed without substituting another choice.
#[allow(clippy::too_many_arguments)]
pub fn choices_on(
    host: &impl DialogHost,
    ui: &mut Ui,
    id: Id,
    heading: &str,
    labels: &[&str],
    enter: usize,
    escape: usize,
    options: RenderChoicesOptions<'_>,
) -> Option<usize> {
    if labels.is_empty() {
        return None;
    }
    let blocked = options.disabled_choice.filter(|(i, _)| *i < labels.len());
    let clicked = host.card(ui, id, heading, options.height, |ui| {
        if let Some(message) = options.body {
            ui.add_space(8.0);
            ui.label(message);
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let mut selected = None;
            for (i, &label) in labels.iter().enumerate() {
                let button = if Some(i) == options.accent_choice {
                    host.accent(ui, label)
                } else {
                    Button::new(label)
                };
                let button = button.min_size(BUTTON).stroke(egui::Stroke::NONE);
                let reason = blocked.filter(|(index, _)| *index == i);
                let response = ui.add_enabled(reason.is_none(), button);
                host.footer_frame(ui, response.rect);
                if let Some((_, hint)) = reason {
                    response.disabled_hover_hint(hint);
                    continue;
                }
                if i == enter {
                    response.request_focus();
                }
                if response.has_focus() {
                    let color = crate::interface_tokens::interface_colors(ui.ctx()).highlight;
                    ui.painter().rect_stroke(
                        response.rect.expand(1.0),
                        6.0,
                        egui::Stroke::new(2.0, color),
                        egui::StrokeKind::Inside,
                    );
                }
                if response.clicked() {
                    selected = Some(i);
                }
            }
            selected
        })
        .inner
    });
    clicked
        .or_else(|| host.answer(ui.ctx(), enter, escape))
        .filter(|&index| !blocked.is_some_and(|(i, _)| i == index))
}

/// Distinguishes cancellation from a list that is still awaiting input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChoiceListAnswer {
    /// Zero-based position in the supplied labels.
    Chosen(usize),
    /// The Cancel button or Escape.
    Cancelled,
}

/// Size the card for up to eight rows and scroll the remaining choices.
pub fn choice_list_on(
    host: &impl DialogHost,
    ui: &mut Ui,
    id: Id,
    heading: &str,
    message: &str,
    labels: &[String],
) -> Option<ChoiceListAnswer> {
    let height = 160.0 + list_height(labels);
    host.card(ui, id, heading, height, |ui| {
        ui.add_space(6.0);
        list_body(host, ui, message, labels)
    })
}

fn list_height(labels: &[String]) -> f32 {
    30.0 * labels.len().min(8) as f32
}

/// The same picker for hosts that already have their own surface.
/// Escape has priority here. Enter selects the first item when one exists.
pub fn list_body(
    host: &impl DialogHost,
    ui: &mut Ui,
    message: &str,
    labels: &[String],
) -> Option<ChoiceListAnswer> {
    use ChoiceListAnswer::{Cancelled, Chosen};
    ui.label(message);
    ui.add_space(10.0);
    let mut result = None;
    if labels.is_empty() {
        ui.label(host.empty_list_hint());
    } else {
        let previous = ui.style().clone();
        host.scroll_style(ui);
        egui::ScrollArea::vertical()
            .max_height(list_height(labels))
            .show(ui, |ui| {
                for (i, label) in labels.iter().enumerate() {
                    let size = vec2(ui.available_width(), 22.0);
                    if ui.add(Button::new(label.as_str()).min_size(size)).clicked() {
                        result = Some(Chosen(i));
                    }
                }
            });
        ui.set_style(previous);
    }
    ui.add_space(8.0);
    if ui.add(Button::new("Cancel").min_size(BUTTON)).clicked() {
        return Some(Cancelled);
    }
    result.or_else(|| {
        if host.consume(ui.ctx(), Key::Escape) {
            Some(Cancelled)
        } else if host.consume(ui.ctx(), Key::Enter) && !labels.is_empty() {
            Some(Chosen(0))
        } else {
            None
        }
    })
}

/// Edit the caller's draft in place. True accepts it and false cancels.
/// A newly opened field retries focus until it has held it on a quiet frame.
pub fn name_on(
    host: &impl DialogHost,
    ui: &mut Ui,
    id: Id,
    heading: &str,
    draft: &mut String,
) -> Option<bool> {
    let click = host.card(ui, id, heading, SHORT_CARD, |ui| {
        let edit = id.with("name");
        let history = id.with("name_focus");
        let now = ui.ctx().cumulative_frame_nr();
        let previous = ui.data(|data| data.get_temp::<(Option<u64>, bool)>(history));
        let held = matches!(previous, Some((Some(frame), true)) if now <= frame + 1);
        let quiet = ui.input(|input| {
            !(input.pointer.any_pressed()
                || input.pointer.any_released()
                || input.key_pressed(Key::Enter)
                || input.key_pressed(Key::Escape))
        });
        if quiet && (!held || host.refocus_name_on_idle()) {
            ui.memory_mut(|memory| memory.request_focus(edit));
        }
        let width = ui.available_width();
        let field = ui.add(ValueField::singleline(draft).with(|e| e.id(edit).desired_width(width)));
        let focused = held || (quiet && field.has_focus());
        ui.data_mut(|data| data.insert_temp(history, (Some(now), focused)));
        ui.horizontal(|ui| {
            let cancel = ui.add(Button::new("Cancel").min_size(BUTTON)).clicked();
            let accept = ui.add(host.accent(ui, "OK").min_size(BUTTON)).clicked();
            (cancel || accept).then_some(accept)
        })
        .inner
    });
    click.or_else(|| host.answer(ui.ctx(), 0, 1).map(|index| index == 0))
}

#[cfg(test)]
mod tests;
