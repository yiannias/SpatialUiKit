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
use egui::{
    Align, Align2, Id, Margin, PointerButton, Pos2, Response, Sense, TextBuffer, TextEdit, Ui,
    Widget,
};

/// How far the pointer may move, in points, between pressing into an
/// unfocused field and releasing, and still count as a click (select all)
/// rather than a drag (select what it covers): the distance egui itself
/// allows for a click. A fixed 3 points was tighter than a hand: at a 75%
/// Interface Scale a 4-pixel wobble is over 5 points, so the click became a
/// drag, the selection ended up partial, and typing did not replace the value.
fn click_slop(ui: &Ui) -> f32 {
    ui.ctx().options(|o| o.input_options.max_click_dist)
}

/// A typed value box. Build with [`Self::singleline`] or [`Self::multiline`],
/// set egui's `TextEdit` options with [`Self::with`], then `ui.add(..)` it (or
/// [`Self::show`] for the full output).
pub struct ValueField<'t> {
    edit: TextEdit<'t>,
    singleline: bool,
    bare: bool,
    digits: bool,
    /// The text the field starts the frame with: it decides which middle the
    /// line is centred by (see [`crate::text_centre::middle_kind`]).
    sample: String,
    followed: bool,
}

/// The height of every one-line field: the one box the app's fields and
/// dropdowns share (Chris, 2026-12-12; provisional until the standard manager
/// window sheet fixes the heights).
pub const FIELD_HEIGHT: f32 = crate::spacing::ROW_CONTROL_HEIGHT;

impl<'t> ValueField<'t> {
    /// A one-line field.
    pub fn singleline(text: &'t mut dyn TextBuffer) -> Self {
        Self {
            // Centred across the field, as a button's text is: egui's default is
            // the top of the field (Chris, 2026-12-12). Text is left; numbers
            // are right (see `NumberField`).
            sample: text.as_str().to_owned(),
            edit: TextEdit::singleline(text).align(Align2::LEFT_CENTER),
            singleline: true,
            bare: false,
            digits: false,
            followed: false,
        }
    }

    /// The value follows its category or style: the text is the theme's
    /// followed gray (see [`crate::followed`]), at least 4.5 to 1 on the
    /// field's own fill. Clear it when the value is set on its own.
    pub fn followed(mut self, followed: bool) -> Self {
        self.followed = followed;
        self
    }

    /// A one-line field with no box of its own: the caller paints the frame
    /// (a search bar in a bar's own surface, say). The default is the one
    /// shared box, drawn by the field.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    /// The text sits by the middle of its digits, not its lowercase letters
    /// (a number field's rule, see `text_centre::digit_shift`). The shift is
    /// fractional, so it lands within half a physical pixel at any scale.
    pub(crate) fn digits(mut self, digits: bool) -> Self {
        self.digits = digits;
        self
    }

    /// A multi-line field: the same box as a one-line one (fill, 1 point outline,
    /// corner radius, side inset), as tall as its rows ask.
    pub fn multiline(text: &'t mut dyn TextBuffer) -> Self {
        Self {
            sample: String::new(),
            edit: TextEdit::multiline(text),
            singleline: false,
            bare: false,
            digits: false,
            followed: false,
        }
    }

    /// Sets egui `TextEdit` options (width, hint, font, id, frame and so on).
    pub fn with(mut self, f: impl FnOnce(TextEdit<'t>) -> TextEdit<'t>) -> Self {
        self.edit = f(self.edit);
        self
    }

    /// Draws the field and returns egui's full output. A one-line field keeps
    /// its text clear of the capsule's rounded ends (see [`FIELD_EDGE_POINTS`]).
    pub fn show(mut self, ui: &mut Ui) -> TextEditOutput {
        if self.followed {
            let ink = crate::followed::followed_ink(ui, crate::sketch::field_fill(ui));
            self.edit = self.edit.text_color(ink);
        }
        if self.bare {
            let edit = if self.singleline {
                self.edit.margin(field_margin(ui))
            } else {
                self.edit
            };
            let mut output = edit.show(ui);
            if self.singleline {
                caret_by_x(ui, &mut output);
            }
            select_all_on_focus(ui, &mut output);
            return output;
        }
        // The one box: the fill is painted before the text (a placeholder
        // keeps its place in the paint order), the text is drawn with no frame
        // of its own, and the outline is painted last, whole all the way round.
        let radius = field_radius(ui);
        let fill_at = ui.painter().add(egui::Shape::Noop);
        let font = ui
            .style()
            .override_font_id
            .clone()
            .unwrap_or_else(|| crate::spacing::row_text_font(ui));
        let height = crate::spacing::row_control_height(ui, &font);
        let edit = self.edit.min_size(egui::vec2(0.0, height)).frame(
            egui::Frame::new()
                .inner_margin(field_margin_for(ui, true))
                .corner_radius(egui::CornerRadius::same(radius)),
        );
        let (mut output, rect) = {
            // The field's margins are whole points, so the fractional shift
            // that centres the text by its own middle (its digits, its
            // lowercase letters, or the mark: see `text_centre::middle_kind`)
            // moves the edit's own area instead: the edit is laid out from
            // the cursor, moved down by the shift, and the box (painted
            // below) stays where the cursor was.
            // While the field has the keyboard it keeps the shift it had when
            // editing began, so the first digit typed does not move the text.
            let held = ui
                .memory(|m| m.focused())
                .and_then(|f| ui.data(|d| d.get_temp::<f32>(f.with("value_field_held_shift"))));
            let shift = held.unwrap_or_else(|| {
                if !self.singleline {
                    0.0
                } else if self.digits {
                    crate::text_centre::digit_shift(ui, &font)
                } else {
                    crate::text_centre::shift_for(ui, &font, &self.sample)
                }
            });
            // The room the layout has left, not `ui.cursor()`: a right-to-left
            // layout's cursor runs to -inf, and a child built from it panicked
            // on a NaN rectangle. The field is one row tall, whatever height
            // the parent gives it (inside `ui.put` it used to take it all).
            let shift = if shift.is_finite() { shift } else { 0.0 };
            let mut outer = ui.available_rect_before_wrap();
            // Only in the centred, justified layout `ui.put` uses (the rect
            // is the field's slot, and the field would fill it) is the field
            // cut to one row, centred. Any other layout keeps its own
            // placement of the field in the room it gives.
            let layout = ui.layout();
            if self.singleline
                && layout.main_justify
                && layout.cross_justify
                && outer.height() > height
            {
                let top = outer.center().y - height / 2.0;
                outer = egui::Rect::from_min_max(
                    egui::pos2(outer.min.x, top),
                    egui::pos2(outer.max.x, top + height),
                );
            }
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(outer.translate(egui::vec2(0.0, shift)))
                    .layout(ui.layout().clone()),
            );
            let mut output = edit.show(&mut child);
            let held_key = output.response.id.with("value_field_held_shift");
            if output.response.has_focus() {
                ui.data_mut(|d| d.insert_temp(held_key, shift));
            } else {
                ui.data_mut(|d| d.remove_temp::<f32>(held_key));
            }
            let rect = output
                .response
                .response
                .rect
                .translate(egui::vec2(0.0, -shift));
            // The response is the painted box, not the lowered edit area, so
            // callers (hover, drag overlay) see the box the user sees.
            output.response.response.rect = rect;
            output.response.response.interact_rect = output
                .response
                .response
                .interact_rect
                .translate(egui::vec2(0.0, -shift));
            ui.advance_cursor_after_rect(rect);
            (output, rect)
        };
        ui.painter().set(
            fill_at,
            egui::Shape::rect_filled(rect, radius, crate::sketch::field_fill(ui)),
        );
        if self.singleline {
            caret_by_x(ui, &mut output);
        }
        select_all_on_focus(ui, &mut output);
        ui.painter().rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, crate::sketch::control_line(ui)),
            egui::StrokeKind::Inside,
        );
        output
    }
}

/// Points from a one-line field's edge to its text at 100% text. It is past
/// the box's corner radius, so a right-aligned value or unit ("0.000 mm") does
/// not touch the rounded end (Chris, 2026-12-10, TASK-876). It scales with the
/// text (see [`field_edge`]).
pub const FIELD_EDGE_POINTS: f32 = 8.0;

/// The corner radius of a one-line field's box at 100% text, in points.
pub const FIELD_RADIUS: f32 = 5.0;

/// The corner radius of a one-line field's box at the current text scale.
fn field_radius(ui: &Ui) -> u8 {
    (FIELD_RADIUS * crate::theme::current_text_scale(ui)).round() as u8
}

/// The text's inset from a one-line field's side, at the current text scale.
fn field_edge(ui: &Ui) -> i8 {
    (FIELD_EDGE_POINTS * crate::theme::current_text_scale(ui))
        .round()
        .min(f32::from(i8::MAX)) as i8
}

/// The inner margin of a one-line field: the left and right sides are
/// [`field_edge`] in from the outer edge; the top and bottom keep the theme's
/// button padding. egui's `TextEdit` lays its stroke inside the margin, so the
/// text sits the full margin in from the field's outer edge.
fn field_margin(ui: &Ui) -> Margin {
    field_margin_for(ui, false)
}

/// [`field_margin`] for a field whose text is `digits` (the top and bottom
/// stay even: the digit shift is applied to the field's area instead).
fn field_margin_for(ui: &Ui, digits: bool) -> Margin {
    let side = field_edge(ui);
    // The text sits by its lowercase middle (see `text_centre`): the top
    // margin grows and the bottom one shrinks by the same whole-point shift,
    // so the frame keeps its height and only the text moves.
    let font = ui
        .style()
        .override_font_id
        .clone()
        .unwrap_or_else(|| crate::spacing::row_text_font(ui));
    let shift = if digits {
        0
    } else {
        crate::text_centre::lowercase_shift(ui, &font).round() as i8
    };
    let padding = Margin::from(ui.spacing().button_padding);
    Margin {
        left: side,
        right: side,
        top: padding.top.saturating_add(shift),
        bottom: padding.bottom.saturating_sub(shift),
    }
}

impl Widget for ValueField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response.response
    }
}

/// The character under screen point `p`, by how far across it is: for a
/// one-line field, at any height. A galley's own x starts at `rect.left()`,
/// which is negative for text aligned right or to the centre (egui paints it
/// at `galley_pos - rect.left()`), so that has to be added back: without it
/// every click in a right-aligned number box landed past the end, and the
/// caret could never be placed inside the number.
fn cursor_on_line(output: &TextEditOutput, p: Pos2) -> CCursor {
    let galley = &output.galley;
    let mut at = p - output.galley_pos + egui::vec2(galley.rect.left(), 0.0);
    if let [row] = galley.rows.as_slice() {
        at.y = (row.min_y() + row.max_y()) / 2.0;
    }
    galley.cursor_from_pos(at)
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
    let caret = cursor_on_line(output, pointer);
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
            let still = pointer.is_none_or(|p| p.distance(origin) <= click_slop(ui));
            if !still {
                // A drag: egui selects what it covers, from where it began.
                st.pressed_at = None;
                if let Some(pointer) = pointer {
                    let range = CCursorRange::two(
                        cursor_on_line(output, origin),
                        cursor_on_line(output, pointer),
                    );
                    output.state.cursor.set_char_range(Some(range));
                    output.cursor_range = Some(range);
                    output.state.clone().store(ui.ctx(), response.id);
                }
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

/// What a text box remembers while it has focus: the text it showed when
/// focus came, the text now, whether the text was ever changed, and the pass
/// it was last held in (a draft not held in the pass before this one is
/// stale: its box was not drawn). Only a changed text is committed, so a
/// click away without typing changes nothing, even if the value moved on
/// underneath or the shown text was rounded.
#[derive(Clone)]
struct Editing {
    original: String,
    text: String,
    touched: bool,
    pass: u64,
}

/// What a held text draft did on one frame: see [`draft_text`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum DraftEdit {
    /// Nothing ended: the box keeps its draft, or holds none.
    #[default]
    None,
    /// The box left focus with changed text (Enter, Tab, or a click away):
    /// the caller may send this text once.
    Commit(String),
    /// Escape ended the edit: the caller keeps its old value.
    Cancel,
}

/// Draws a one-line [`ValueField`] at `id` that holds its text as a draft
/// while focused, and reports the draft ending once: `Commit(text)` on Enter,
/// Tab, or a click away when the text changed, or `Cancel` on Escape.
///
/// `shown` is the value the box shows while it holds no draft, so a value
/// changed from elsewhere appears as soon as the box is not focused. The
/// draft lives in egui memory under `id`: give each box its own stable id, or
/// two boxes share one draft. A draft whose box was not drawn in the pass
/// before this one (its window closed, its page changed) is dropped without a
/// commit. The response never has `changed()` set; `Commit` is the only edit.
pub(crate) fn draft_text(
    ui: &mut Ui,
    id: Id,
    shown: &str,
    width: f32,
    align: Option<Align2>,
    hint: Option<&str>,
) -> (Response, DraftEdit) {
    draft_text_with(ui, id, shown, width, align, hint, false, false)
}

/// [`draft_text`] for a box whose text is `digits` (a number field).
pub(crate) fn draft_text_with(
    ui: &mut Ui,
    id: Id,
    shown: &str,
    width: f32,
    align: Option<Align2>,
    hint: Option<&str>,
    digits: bool,
    followed: bool,
) -> (Response, DraftEdit) {
    let draft_key = Id::unique(("spatial_ui_kit_value_field_draft", id));
    let pass = ui.ctx().cumulative_pass_nr();
    let stored: Option<Editing> = ui.data(|d| d.get_temp(draft_key));
    // A draft held in the pass before this one means the box had focus then.
    // An older one is stale: the box was not drawn (window closed, page
    // changed), so drop it and send nothing.
    let held = stored.clone().filter(|held| held.pass + 1 >= pass);
    if held.is_none() && stored.is_some() {
        ui.data_mut(|d| d.remove::<Editing>(draft_key));
    }
    let (mut text, original, mut touched) = match &held {
        Some(held) => (held.text.clone(), held.original.clone(), held.touched),
        None => (shown.to_owned(), shown.to_owned(), false),
    };
    // A followed value turns to full color while it is being edited.
    let followed = followed && !ui.memory(|m| m.has_focus(id));
    let mut response = ui.add(
        ValueField::singleline(&mut text)
            .digits(digits)
            .followed(followed)
            .with(|e| {
                let e = e.id(id).desired_width(width);
                let e = match align {
                    Some(align) => e.align(align),
                    None => e,
                };
                match hint {
                    Some(hint) => e.hint_text(hint),
                    None => e,
                }
            }),
    );
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    // Typing changes the text, not the value: `changed()` means a commit.
    response.flags.set(egui::response::Flags::CHANGED, false);
    touched |= text != original;
    let mut edit = DraftEdit::None;
    if response.has_focus() {
        let held = Editing {
            original,
            text,
            touched,
            pass,
        };
        ui.data_mut(|d| d.insert_temp(draft_key, held));
    } else if held.is_some() {
        // The box held the draft last pass and not now: the edit ended
        // (Enter, Tab, a click away, or Escape).
        ui.data_mut(|d| d.remove::<Editing>(draft_key));
        if touched {
            edit = if escape {
                DraftEdit::Cancel
            } else {
                DraftEdit::Commit(text)
            };
        }
    }
    (response, edit)
}

/// What a frame of a [`NumberField`] (or a
/// [`NumberSlider`](crate::number_slider::NumberSlider)) did to the number,
/// so a caller can make one Undo step per edit: apply [`Self::Live`] as a
/// preview, step on [`Self::Done`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NumberEdit {
    /// Nothing was edited this frame.
    #[default]
    None,
    /// A drag is still going: the variable holds the new number. Show it, but
    /// do not make an Undo step yet.
    Live,
    /// One edit is finished (Enter, Tab, or a click away with a typed number;
    /// or the mouse released after a drag): the variable holds the new number.
    /// `changed()` is set on the response too.
    Done,
    /// Escape during a drag: the variable is back to what it was when the drag
    /// began. A caller that applied [`Self::Live`] values puts that back, with
    /// no Undo step.
    Cancelled,
}

impl NumberEdit {
    /// The variable holds a different number than before this frame.
    pub fn value_changed(self) -> bool {
        self != Self::None
    }
}

/// A [`NumberField`]'s response together with what it did to the number.
pub struct NumberOutput {
    /// The field's response. `changed()` is set on [`NumberEdit::Done`] only.
    pub response: Response,
    /// What this frame did to the number.
    pub edit: NumberEdit,
}

impl std::ops::Deref for NumberOutput {
    type Target = Response;
    fn deref(&self) -> &Response {
        &self.response
    }
}

type Parser<'a> = Box<dyn Fn(&str) -> Option<f64> + 'a>;

/// A drag in progress on an unfocused field.
#[derive(Clone, Copy)]
struct Scrub {
    /// The number when the drag began (what Escape restores).
    start: f64,
    /// The unrounded number the pointer has dragged to.
    acc: f64,
    /// The last number reported.
    last: f64,
}

/// A number field's width at 100% text, in points.
pub const NUMBER_FIELD_WIDTH: f32 = 90.0;

/// A typed number box: a [`ValueField`] that holds what is typed while it has
/// focus and commits only on Enter, Tab, or a click away, so a value the
/// app applies at once (Interface Scale re-zooms the window) is never applied
/// half typed. egui's `DragValue` commits and clamps on every keystroke, so
/// typing 120 into a 75-200% box went 1 -> 75, then 752 -> 200 (SDB TASK-800,
/// Reviewer 2026-12-06).
///
/// One edit, always: Escape, empty text, or text that is not a number keeps
/// the old value; leaving the box without typing changes nothing (even when
/// the shown text was rounded, or the value moved underneath while the box
/// had focus: the typed text is held and never disturbed). The committed
/// value is clamped to the range and, with [`Self::step`], snapped to it. The
/// response is `changed()` on the commit frame only.
///
/// Pass [`Self::id`] with a stable id. Without one the box takes
/// `ui.next_auto_id()`, which counts every widget added before it in the
/// same `ui`: if one appears or goes while the box has focus (a hover button,
/// a "changed" mark), the box's id changes, egui drops the focus, and typing
/// goes nowhere.
///
/// Opt-in extras, none of which change a box that does not use them:
/// [`Self::drag`] (left-drag scrubbing), [`Self::formatter`],
/// [`Self::parser`], [`Self::hint`], [`Self::align`], [`Self::prefix`], and
/// [`Self::trim_decimals`].
pub struct NumberField<'a> {
    value: &'a mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: Option<f64>,
    decimals: Option<usize>,
    trim_decimals: bool,
    prefix: &'a str,
    suffix: &'a str,
    width: Option<f32>,
    id: Option<Id>,
    align: Align,
    drag: Option<f64>,
    hint: Option<String>,
    formatter: Option<Box<dyn Fn(f64) -> String + 'a>>,
    parser: Option<Parser<'a>>,
    followed: bool,
}

impl<'a> NumberField<'a> {
    /// A box editing `value` within `range`.
    pub fn new(value: &'a mut f64, range: std::ops::RangeInclusive<f64>) -> Self {
        Self {
            value,
            range,
            step: None,
            decimals: None,
            trim_decimals: false,
            prefix: "",
            suffix: "",
            width: None,
            id: None,
            align: Align::RIGHT,
            drag: None,
            hint: None,
            formatter: None,
            parser: None,
            followed: false,
        }
    }

    /// The value follows its category or style: the number is the theme's
    /// followed gray, at least 4.5 to 1 on the field's fill. It turns to full
    /// color while the field is being edited; clear it once the value is set.
    pub fn followed(mut self, followed: bool) -> Self {
        self.followed = followed;
        self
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

    /// Drops trailing zeros from the shown number: 2.5, not 2.50, and 3, not
    /// 3.00. [`Self::decimals`] is then the most that show.
    pub fn trim_decimals(mut self, trim: bool) -> Self {
        self.trim_decimals = trim;
        self
    }

    /// Text shown before the number ("$"); a typed prefix is ignored.
    pub fn prefix(mut self, prefix: &'a str) -> Self {
        self.prefix = prefix;
        self
    }

    /// Text shown after the number ("%"); a typed suffix is ignored.
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// The box's width. Default: 90 points at 100% text, scaled by the text
    /// scale. An explicit width is used as given.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Where the text sits in the box (default: right).
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// A stable id (default: the next automatic id in `ui`, which is not
    /// stable: see the type's docs).
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Left-drag scrubbing, as `DragValue` has: dragging an unfocused box
    /// left or right changes its number by `speed` per point (Shift: a tenth
    /// of that), clamped to the range, snapped to [`Self::step`], and rounded
    /// to the shown decimals. The left button only; the cursor shows a
    /// resize arrow. A plain click still focuses the box and selects all.
    ///
    /// The drag is one edit: see [`NumberEdit`] and [`Self::show_edit`].
    /// Escape during the drag puts the old number back.
    pub fn drag(mut self, speed: f64) -> Self {
        self.drag = (speed.is_finite() && speed != 0.0).then_some(speed);
        self
    }

    /// Hint text shown while the box holds no text (the user cleared it).
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Writes a number as the box's whole text (so a sentinel can read
    /// "auto"); [`Self::prefix`], [`Self::suffix`], and [`Self::decimals`] do
    /// not apply to it. Pair it with [`Self::parser`].
    pub fn formatter(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.formatter = Some(Box::new(format));
        self
    }

    /// Reads typed text (trimmed) as a number, or `None` to commit nothing.
    /// The result is still snapped and clamped, so a sentinel ("auto" as 0)
    /// must lie inside the range.
    pub fn parser(mut self, parse: impl Fn(&str) -> Option<f64> + 'a) -> Self {
        self.parser = Some(Box::new(parse));
        self
    }

    fn shown_decimals(&self) -> usize {
        self.decimals.unwrap_or(match self.step {
            Some(s) if s.fract() == 0.0 => 0,
            Some(_) => 2,
            None => 0,
        })
    }

    fn format(&self, v: f64) -> String {
        if let Some(format) = &self.formatter {
            return format(v);
        }
        let decimals = self.shown_decimals();
        let mut number = format!("{v:.decimals$}");
        if self.trim_decimals && number.contains('.') {
            number.truncate(number.trim_end_matches('0').trim_end_matches('.').len());
        }
        if number == "-0" {
            number = "0".to_owned();
        }
        format!("{}{number}{}", self.prefix, self.suffix)
    }

    fn parse(&self, text: &str) -> Option<f64> {
        let v = match &self.parser {
            Some(parse) => parse(text.trim()),
            None => {
                let t = text.trim().replace('\u{2212}', "-");
                let t = t.trim();
                let t = t.strip_prefix(self.prefix.trim()).unwrap_or(t).trim();
                let t = t.strip_suffix(self.suffix.trim()).unwrap_or(t).trim();
                t.parse::<f64>().ok()
            }
        };
        let v = v.filter(|v| v.is_finite())?;
        let v = match self.step {
            Some(s) => (v / s).round() * s,
            None => v,
        };
        Some(v.clamp(*self.range.start(), *self.range.end()))
    }

    /// A scrubbed number: snapped to the step, else rounded to the shown
    /// decimals, and clamped.
    fn settle(&self, v: f64) -> f64 {
        let v = match self.step {
            Some(s) => egui::emath::round_to_decimals((v / s).round() * s, 12),
            None => egui::emath::round_to_decimals(v, self.shown_decimals()),
        };
        v.clamp(*self.range.start(), *self.range.end())
    }

    /// Draws the box; `changed()` on the frame a typed value is committed (or
    /// a drag ends).
    pub fn show(self, ui: &mut Ui) -> Response {
        self.show_edit(ui).response
    }

    /// Like [`Self::show`], also saying what the frame did to the number, so
    /// a drag can be previewed live and still make one Undo step.
    pub fn show_edit(self, ui: &mut Ui) -> NumberOutput {
        let id = self.id.unwrap_or_else(|| ui.next_auto_id());
        let scrub_key = Id::unique(("spatial_ui_kit_number_scrub", id));
        let shown = self.format(*self.value);
        let width = self
            .width
            .unwrap_or(NUMBER_FIELD_WIDTH * crate::theme::current_text_scale(ui));
        let (mut response, draft) = draft_text_with(
            ui,
            id,
            &shown,
            width,
            Some(Align2([self.align, Align::Center])),
            self.hint.as_deref(),
            true,
            self.followed,
        );
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let mut edit = NumberEdit::None;
        let mut value = *self.value;
        if let DraftEdit::Commit(text) = draft {
            if let Some(v) = self.parse(&text) {
                if v != value {
                    value = v;
                    edit = NumberEdit::Done;
                }
            }
        }

        if let Some(speed) = self.drag.filter(|_| ui.is_enabled()) {
            if !response.has_focus() {
                let over = ui.interact(
                    response.rect,
                    Id::unique(("spatial_ui_kit_number_drag", id)),
                    Sense::click_and_drag(),
                );
                if over.hovered() || over.dragged() {
                    // The drag's overlay sits over the text box, so egui no
                    // longer calls the box hovered: draw its hover frame.
                    let hovered = &ui.visuals().widgets.hovered;
                    ui.painter().rect_stroke(
                        response.rect,
                        hovered.corner_radius,
                        hovered.bg_stroke,
                        egui::StrokeKind::Inside,
                    );
                    ui.set_cursor_icon(if value <= *self.range.start() {
                        egui::CursorIcon::ResizeEast
                    } else if value >= *self.range.end() {
                        egui::CursorIcon::ResizeWest
                    } else {
                        egui::CursorIcon::ResizeHorizontal
                    });
                }
                let held: Option<Scrub> = ui.data(|d| d.get_temp(scrub_key));
                if over.dragged_by(PointerButton::Primary) {
                    let fresh = Scrub {
                        start: value,
                        acc: value,
                        last: value,
                    };
                    let mut scrub = held.filter(|_| !over.drag_started()).unwrap_or(fresh);
                    let fine = ui.input(|i| i.modifiers.shift);
                    let moved = over.drag_delta().x as f64 * speed * if fine { 0.1 } else { 1.0 };
                    scrub.acc = (scrub.acc + moved).clamp(*self.range.start(), *self.range.end());
                    let now = self.settle(scrub.acc);
                    if now != scrub.last {
                        scrub.last = now;
                        edit = NumberEdit::Live;
                    }
                    value = scrub.last;
                    ui.data_mut(|d| d.insert_temp(scrub_key, scrub));
                } else if let Some(scrub) = held {
                    ui.data_mut(|d| d.remove::<Scrub>(scrub_key));
                    // Only a drag that ended here reports; a drag that was
                    // dropped (the box left the screen) just goes quiet.
                    if over.drag_stopped() {
                        if escape {
                            value = scrub.start;
                            if scrub.last != scrub.start {
                                edit = NumberEdit::Cancelled;
                            }
                        } else if scrub.last != scrub.start {
                            value = scrub.last;
                            edit = NumberEdit::Done;
                        }
                    }
                }
                if over.clicked() {
                    ui.memory_mut(|m| m.request_focus(id));
                    ui.ctx().request_repaint();
                }
                response = response.union(over);
            }
        }

        *self.value = value;
        if edit == NumberEdit::Done {
            response.mark_changed();
        }
        if edit != NumberEdit::None {
            ui.ctx().request_repaint();
        }
        NumberOutput { response, edit }
    }
}

#[cfg(test)]
mod box_tests;
#[cfg(test)]
mod digit_tests;
#[cfg(test)]
mod draft_tests;
#[cfg(test)]
mod number_tests;
#[cfg(test)]
mod tests;
