//! A slider whose number box is a [`NumberField`] (SDB TASK-846). egui's own
//! `Slider` draws a `DragValue` for its value, and a `DragValue` commits and
//! clamps on every keystroke, so typing 120 into a 75-200% slider applied 1,
//! then 12, then 120 as three different values (SDB TASK-800). This one draws
//! egui's track with no value box, then the kit's `NumberField` beside it: a
//! click selects the whole value, typing is held, and Enter, Tab, or a click
//! away applies it once.
//!
//! ```ignore
//! let mut scale = 100.0;
//! let out = NumberSlider::new(&mut scale, 75.0..=200.0)
//!     .step(5.0)
//!     .suffix("%")
//!     .id(egui::Id::unique("scale"))
//!     .show_edit(ui);
//! if out.edit == NumberEdit::Done {
//!     apply_with_one_undo_step(scale);
//! }
//! ```
//!
//! The number is one edit however it is made: a drag on the track is
//! [`NumberEdit::Live`] while it goes and [`NumberEdit::Done`] when the mouse
//! is released (a click on the track is a short drag); a key on the track or a
//! typed number is `Done` at once. While a drag goes the slider keeps its own number and ignores the
//! caller's, so an app that waits for `Done` before applying a value (a zoom)
//! does not pull the track from under the pointer.

use crate::value_field::{NumberEdit, NumberField, NumberOutput};
use egui::{Id, Ui};

/// What a drag on the track remembers.
#[derive(Clone, Copy)]
struct Held {
    /// The number before the drag began (what Escape restores).
    start: f64,
    /// The number the drag has reached.
    now: f64,
}

type FieldTweak<'a> = Box<dyn for<'b> FnOnce(NumberField<'b>) -> NumberField<'b> + 'a>;

/// A slider track with a typed number box beside it. See the module docs.
pub struct NumberSlider<'a> {
    value: &'a mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: Option<f64>,
    decimals: Option<usize>,
    suffix: &'a str,
    slider_width: Option<f32>,
    box_width: f32,
    id: Option<Id>,
    box_id: Option<Id>,
    tweak: Option<FieldTweak<'a>>,
}

impl<'a> NumberSlider<'a> {
    /// A slider editing `value` within `range`.
    pub fn new(value: &'a mut f64, range: std::ops::RangeInclusive<f64>) -> Self {
        Self {
            value,
            range,
            step: None,
            decimals: None,
            suffix: "",
            slider_width: None,
            box_width: 56.0,
            id: None,
            box_id: None,
            tweak: None,
        }
    }

    /// Snaps the value to multiples of `step`, for the track and the box.
    pub fn step(mut self, step: f64) -> Self {
        self.step = (step > 0.0).then_some(step);
        self
    }

    /// Decimals the box shows (see [`NumberField::decimals`]).
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// Text after the number in the box ("%").
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// The track's length (default: egui's `slider_width`).
    pub fn slider_width(mut self, width: f32) -> Self {
        self.slider_width = Some(width);
        self
    }

    /// The number box's width (default 56).
    pub fn box_width(mut self, width: f32) -> Self {
        self.box_width = width;
        self
    }

    /// A stable id for the slider's own memory (default: the next automatic
    /// id in `ui`, which moves when a widget before it comes or goes).
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// A stable id for the number box (default: made from [`Self::id`]).
    pub fn box_id(mut self, id: Id) -> Self {
        self.box_id = Some(id);
        self
    }

    /// Sets any other [`NumberField`] option on the box (a drag speed, a
    /// formatter, an alignment).
    pub fn field(
        mut self,
        tweak: impl for<'b> FnOnce(NumberField<'b>) -> NumberField<'b> + 'a,
    ) -> Self {
        self.tweak = Some(Box::new(tweak));
        self
    }

    /// Draws the track and the box; `changed()` when one edit is finished.
    pub fn show(self, ui: &mut Ui) -> egui::Response {
        self.show_edit(ui).response
    }

    /// Like [`Self::show`], also saying what the frame did to the number.
    pub fn show_edit(self, ui: &mut Ui) -> NumberOutput {
        let id = self.id.unwrap_or_else(|| ui.next_auto_id());
        let hold_key = Id::unique(("spatial_ui_kit_number_slider", id));
        let box_id = self
            .box_id
            .unwrap_or_else(|| Id::unique(("spatial_ui_kit_number_slider_box", id)));
        let mut hold: Option<Held> = ui.data(|d| d.get_temp(hold_key));
        let mut val = hold.map_or(*self.value, |h| h.now);
        let (pointer_down, escape) =
            ui.input(|i| (i.pointer.primary_down(), i.key_pressed(egui::Key::Escape)));
        let mut edit = NumberEdit::None;

        let mut response = ui
            .horizontal(|ui| {
                if let Some(width) = self.slider_width {
                    ui.spacing_mut().slider_width = width;
                } else {
                    // The default track grows with the text, as its handle does.
                    let scale = crate::theme::current_text_scale(ui);
                    ui.spacing_mut().slider_width *= scale;
                }
                let before = val;
                let track =
                    crate::slider::round_slider(ui, &mut val, self.range.clone(), self.step);
                if track.changed() {
                    if hold.is_some() || track.dragged() || track.is_pointer_button_down_on() {
                        let start = hold.map_or(before, |h| h.start);
                        hold = Some(Held { start, now: val });
                        edit = NumberEdit::Live;
                    } else {
                        // A key on the track.
                        edit = NumberEdit::Done;
                    }
                }

                let mut typed = val;
                let mut field = NumberField::new(&mut typed, self.range.clone())
                    .suffix(self.suffix)
                    .width(self.box_width)
                    .id(box_id);
                if let Some(step) = self.step {
                    field = field.step(step);
                }
                if let Some(decimals) = self.decimals {
                    field = field.decimals(decimals);
                }
                if let Some(tweak) = self.tweak {
                    field = tweak(field);
                }
                let boxed = field.show_edit(ui);
                if boxed.edit != NumberEdit::None {
                    val = typed;
                    edit = boxed.edit;
                }
                track
            })
            .inner;

        if let Some(h) = hold {
            if escape {
                val = h.start;
                hold = None;
                edit = if h.now != h.start {
                    NumberEdit::Cancelled
                } else {
                    NumberEdit::None
                };
            } else if !pointer_down {
                hold = None;
                if val != h.start {
                    edit = NumberEdit::Done;
                } else {
                    edit = NumberEdit::None;
                }
            }
        }
        ui.data_mut(|d| match hold {
            Some(h) => {
                d.insert_temp(hold_key, h);
            }
            None => d.remove::<Held>(hold_key),
        });

        if edit != NumberEdit::None {
            *self.value = val;
            ui.ctx().request_repaint();
        }
        response
            .flags
            .set(egui::response::Flags::CHANGED, edit == NumberEdit::Done);
        NumberOutput { response, edit }
    }
}

#[cfg(test)]
mod tests;
