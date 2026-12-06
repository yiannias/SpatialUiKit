//! The one typed value box: an egui `TextEdit` that behaves the usual desktop
//! way (SDB TASK-800, Chris 2026-12-06). A click or Tab into an *unfocused*
//! field selects its whole value, so typing replaces it (Settings' "120%"
//! took a click as a caret, so typing 120 gave thousands); a click in a field
//! that already has focus places the caret; a double-click selects a word; a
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
}

impl<'t> ValueField<'t> {
    /// A one-line field.
    pub fn singleline(text: &'t mut dyn TextBuffer) -> Self {
        Self {
            edit: TextEdit::singleline(text),
        }
    }

    /// A multi-line field.
    pub fn multiline(text: &'t mut dyn TextBuffer) -> Self {
        Self {
            edit: TextEdit::multiline(text),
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
        select_all_on_focus(ui, &mut output);
        output
    }
}

impl Widget for ValueField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response.response
    }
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

#[cfg(test)]
mod tests;
