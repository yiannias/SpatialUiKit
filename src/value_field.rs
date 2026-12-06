//! The one typed value box: an egui `TextEdit` that behaves the usual desktop
//! way (SDB TASK-800, Chris 2026-12-06). A click or Tab into an *unfocused*
//! field selects its whole value, so typing replaces it (Settings' "120%"
//! took a click as a caret, so typing 120 gave thousands); a click in a field
//! that already has focus places the caret where it lands (by how far across,
//! at any height in the box); a double-click selects a word; a
//! drag selects what it covers.
//!
//! ```ignore
//! ui.add(ValueField::singleline(&mut text).with(|e| e.desired_width(80.0)));
//! let output = ValueField::singleline(&mut text).show(ui); // the full output
//! ```
//!
//! Every kit text box goes through here (kit guard rule "value field"); an
//! app's own fields should too.

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditOutput;
use egui::{Id, Pos2, Response, TextBuffer, TextEdit, Ui, Widget};

/// How far the pointer may move, in points, between pressing into an
/// unfocused field and releasing, and still count as a click (select all)
/// rather than a drag (select what it covers).
const CLICK_SLOP: f32 = 3.0;

/// A typed value box. Build with [`Self::singleline`] or [`Self::multiline`],
/// set egui's `TextEdit` options with [`Self::with`], then `ui.add(..)` it (or
/// [`Self::show`] for the full output).
pub struct ValueField<'t> {
    edit: TextEdit<'t>,
    singleline: bool,
}

impl<'t> ValueField<'t> {
    /// A one-line field.
    pub fn singleline(text: &'t mut dyn TextBuffer) -> Self {
        Self {
            edit: TextEdit::singleline(text),
            singleline: true,
        }
    }

    /// A multi-line field.
    pub fn multiline(text: &'t mut dyn TextBuffer) -> Self {
        Self {
            edit: TextEdit::multiline(text),
            singleline: false,
        }
    }

    /// Sets egui `TextEdit` options (width, hint, font, id, frame and so on).
    pub fn with(mut self, f: impl FnOnce(TextEdit<'t>) -> TextEdit<'t>) -> Self {
        self.edit = f(self.edit);
        self
    }

    /// Draws the field and returns egui's full output.
    pub fn show(self, ui: &mut Ui) -> TextEditOutput {
        let mut output = self.edit.show(ui);
        if self.singleline {
            caret_by_x(ui, &mut output);
        }
        select_all_on_focus(ui, &mut output);
        output
    }
}

impl Widget for ValueField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response.response
    }
}

/// A one-line field places the caret by how far across the click is, at any
/// height in the box. egui reads a click more than a few points above the
/// text line as "the start" and below it as "the end" (correct for a multi-line
/// box), so in a box taller than its text a click near the end of "40" could
/// put the caret before the 4 (Reviewer, real mouse, 2026-12-06). This redoes
/// egui's own press, shift-click, and drag placement with the click's height
/// moved onto the line; double- and triple-clicks are left to egui.
fn caret_by_x(ui: &Ui, output: &mut TextEditOutput) {
    let response = &output.response.response;
    if !response.has_focus() {
        return;
    }
    let Some(pointer) = response.interact_pointer_pos() else {
        return;
    };
    let (pressed, shift) = ui.input(|i| (i.pointer.any_pressed(), i.modifiers.shift));
    let pressing = response.hovered() && pressed;
    // Whether this press places a caret (not a double- or triple-click,
    // which egui answers with a word or line), kept for the drag after it.
    let key = Id::unique(("spatial_ui_kit_value_field_caret", response.id));
    let by_char = if pressing {
        let caret = shift
            || output
                .state
                .cursor
                .char_range()
                .is_none_or(|r| r.is_empty());
        ui.data_mut(|d| d.insert_temp(key, caret));
        caret
    } else if ui.is_being_dragged(response.id) {
        ui.data(|d| d.get_temp(key)).unwrap_or(false)
    } else {
        false
    };
    if !by_char {
        return;
    }
    let Some(row) = output.galley.rows.first() else {
        return;
    };
    let mut at = pointer - output.galley_pos;
    at.y = (row.min_y() + row.max_y()) / 2.0;
    let caret = output.galley.cursor_from_pos(at);
    let range = match output.state.cursor.char_range() {
        Some(mut range) if !pressing || shift => {
            range.primary = caret;
            range
        }
        _ => CCursorRange::one(caret),
    };
    if output.state.cursor.char_range() == Some(range) {
        return;
    }
    output.state.cursor.set_char_range(Some(range));
    output.cursor_range = Some(range);
    output.state.clone().store(ui.ctx(), response.id);
}

/// What the field remembers between frames.
#[derive(Clone, Copy, Default)]
struct Focus {
    /// It had focus at the end of the last frame.
    focused: bool,
    /// It gained focus from a press that is still a click: where it started.
    pressed_at: Option<Pos2>,
}

/// The value-box rule, for a field shown with egui's own `TextEdit::show`:
/// call it right after, every frame. When the field gains focus it selects
/// the whole value; when that focus came from a pointer press, the selection
/// holds through the release unless the pointer moves into a drag.
pub fn select_all_on_focus(ui: &Ui, output: &mut TextEditOutput) {
    let response = &output.response.response;
    let key = Id::unique(("spatial_ui_kit_value_field", response.id));
    let mut st: Focus = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let focused = response.has_focus();
    let (down, pointer, released) = ui.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.interact_pos(),
            i.pointer.primary_released(),
        )
    });

    let mut select = false;
    if focused && !st.focused {
        select = true;
        st.pressed_at = if down { pointer } else { None };
    } else if focused {
        if let Some(origin) = st.pressed_at {
            let still = pointer.is_none_or(|p| p.distance(origin) <= CLICK_SLOP);
            if !still {
                // A drag: egui selects what it covers.
                st.pressed_at = None;
            } else {
                select = true;
                if released || !down {
                    st.pressed_at = None;
                }
            }
        }
    } else {
        st.pressed_at = None;
    }
    st.focused = focused;
    ui.data_mut(|d| d.insert_temp(key, st));

    if select {
        let end = output.galley.text().chars().count();
        let all = CCursorRange::two(CCursor::new(0), CCursor::new(end));
        output.state.cursor.set_char_range(Some(all));
        output.cursor_range = Some(all);
        output.state.clone().store(ui.ctx(), response.id);
        ui.ctx().request_repaint();
    }
}

/// A typed number box: a [`ValueField`] that holds what is typed while it has
/// focus and commits only on Enter or when focus leaves it, so a value the
/// app applies at once (Interface Scale re-zooms the window) is never applied
/// half typed. egui's `DragValue` commits and clamps on every keystroke, so
/// typing 120 into a 75-200% box went 1 -> 75, then 752 -> 200 (SDB TASK-800,
/// Reviewer 2026-12-06). Escape, or text that is not a number, keeps the old
/// value. The committed value is clamped to the range and, with
/// [`Self::step`], snapped to it. The response is `changed()` on the commit
/// frame only.
pub struct NumberField<'a> {
    value: &'a mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: Option<f64>,
    decimals: Option<usize>,
    suffix: &'a str,
    width: f32,
    id: Option<Id>,
}

impl<'a> NumberField<'a> {
    /// A box editing `value` within `range`.
    pub fn new(value: &'a mut f64, range: std::ops::RangeInclusive<f64>) -> Self {
        Self {
            value,
            range,
            step: None,
            decimals: None,
            suffix: "",
            width: 56.0,
            id: None,
        }
    }

    /// Snaps a committed value to multiples of `step` (as a slider's step).
    pub fn step(mut self, step: f64) -> Self {
        self.step = (step > 0.0).then_some(step);
        self
    }

    /// Decimals shown (default: none for a whole-number step, else 2).
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// Text shown after the number ("%"); a typed suffix is ignored.
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// The box's width (default 56).
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// A stable id (default: the next automatic id in `ui`).
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    fn format(&self, v: f64) -> String {
        let decimals = self.decimals.unwrap_or(match self.step {
            Some(s) if s.fract() == 0.0 => 0,
            Some(_) => 2,
            None => 0,
        });
        format!("{v:.decimals$}{}", self.suffix)
    }

    fn parse(&self, text: &str) -> Option<f64> {
        let t = text.trim();
        let t = t.strip_suffix(self.suffix.trim()).unwrap_or(t).trim();
        let v: f64 = t.parse().ok().filter(|v: &f64| v.is_finite())?;
        let v = match self.step {
            Some(s) => (v / s).round() * s,
            None => v,
        };
        Some(v.clamp(*self.range.start(), *self.range.end()))
    }

    /// Draws the box; `changed()` on the frame a typed value is committed.
    pub fn show(self, ui: &mut Ui) -> Response {
        let id = self.id.unwrap_or_else(|| ui.next_auto_id());
        let text_key = Id::unique(("spatial_ui_kit_number_field", id));
        let editing: Option<String> = ui.data(|d| d.get_temp(text_key));
        let was_focused = ui.memory(|m| m.has_focus(id));
        let mut text = match (&editing, was_focused) {
            (Some(t), true) => t.clone(),
            _ => self.format(*self.value),
        };
        let width = self.width;
        let mut response = ui.add(ValueField::singleline(&mut text).with(|e| {
            e.id(id)
                .desired_width(width)
                .align(egui::Align2::RIGHT_CENTER)
        }));
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        // Typing changes the text, not the value: `changed()` means a commit.
        response.flags.set(egui::response::Flags::CHANGED, false);
        if response.has_focus() {
            ui.data_mut(|d| d.insert_temp(text_key, text.clone()));
        } else if was_focused || response.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(text_key));
            if !escape {
                if let Some(v) = self.parse(&text) {
                    if v != *self.value {
                        *self.value = v;
                        response.mark_changed();
                    }
                }
            }
        }
        response
    }
}

#[cfg(test)]
mod tests;
