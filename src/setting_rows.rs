//! One setting row for a manager window's settings side (Dimension, Text,
//! Leader, Point, Units, and Fill Styles): a label, the changed dot, and the
//! control in one column.
//!
//! The control column starts at one x for the whole settings side, whatever a
//! row's depth: the host builds a [`SettingColumns`] once at the top of the
//! side and hands it to every row, inside a [`FoldingGroup`] (through
//! [`GroupRows::row`]) or outside one. The folding group indents the row's
//! label, never its control. Sizes are points at 100% text, times the text
//! scale, as in the one-look sheet's Measures: the row is 30 (45 with a
//! note), the control 22, a number field 90.
//!
//! The look is the manager's; [`crate::property_rows`] keeps the Properties
//! panel's. They share the mark rules ([`PropertyMark`]) and the label cut.
//!
//! A row whose control is a plain switch, number field, text field, or
//! dropdown does not need its own wrapper closure: [`SettingRow::switch`],
//! [`SettingRow::number`], [`SettingRow::text`], and [`SettingRow::choice`]
//! draw the row and the control together. Each returns the row output with
//! the new value (when the control committed a change; a text field reports
//! as it changes, below), the control's own response, and the reset flag
//! exactly as drawn, and the caller chooses what a reset means for it: stage
//! a reset action,
//! put the standard value back, or ignore the mark it never set. The response
//! rides along so a caller can hang its own hover hint on the control, as the
//! Units window does on its dropdowns. The kit itself never writes the
//! caller's value: every field method takes its value by copy or by reference
//! and reports.
//!
//! A row whose control wraps to more than one line sets [`SettingRow::grow`]
//! and takes that control's height. A caller that must act after the row is
//! drawn (a reset side effect, help over the row collecting the control's
//! responses) chains [`SettingRowOutput::after`] on the returned output.
//!
//! [`FoldingGroup`]: crate::folding_group::FoldingGroup
//! [`GroupRows::row`]: crate::folding_group::GroupRows::row

use egui::{Align, Layout, Pos2, Rect, RichText, Sense, Ui, UiBuilder, Vec2};

use crate::property_rows::{draw_mark, ellipsize, PropertyMark};
use crate::tooltips::ResponseTooltipExt;
use crate::{manager_window, spacing, text_centre, theme};

/// The row's height without a note.
pub const ROW_HEIGHT: f32 = 30.0;
/// What a note under the row adds.
pub const NOTE_HEIGHT: f32 = 15.0;
/// The note's text size.
pub(crate) const NOTE_SIZE: f32 = 11.0;
/// A number field's width: one width down the column so the numbers line up.
pub const NUMBER_WIDTH: f32 = 90.0;
/// How far the control column starts from the side's left edge.
const LABEL_COLUMN: f32 = 130.0;
/// The least room the control column keeps.
const CONTROL_MIN: f32 = 100.0;
/// The room the changed dot takes before the control column, and where its
/// centre sits in it (from the control's left edge).
pub(crate) const MARK_ROOM: f32 = 16.0;
pub(crate) const MARK_CENTRE: f32 = 8.0;
/// The label's gap before the control column, in a row with no dot.
const LABEL_GAP: f32 = 6.0;
/// Space kept between the reset arrow's painted end and the control.
pub(crate) const ARROW_CLEAR: f32 = 3.0;
/// The space between a field and its suffix.
const SUFFIX_GAP: f32 = 6.0;

/// Where a settings side's columns are: one control x for every row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingColumns {
    /// The settings side's left edge.
    pub left: f32,
    /// Where every row's control starts.
    pub control: f32,
    /// The right edge: where controls end.
    pub right: f32,
    scale: f32,
}

impl SettingColumns {
    /// The columns for the room `ui` has left, which must be the settings
    /// side's own contents (outside every group). The control column starts
    /// 130 points in, or where 100 points are left for it in a narrow side.
    pub fn for_ui(ui: &Ui) -> Self {
        let scale = theme::current_text_scale(ui);
        let room = ui.available_rect_before_wrap();
        let (left, right) = (room.left(), room.right());
        let control = (left + LABEL_COLUMN * scale)
            .min(right - CONTROL_MIN * scale)
            .max(left + 60.0 * scale)
            .min(right);
        Self {
            left,
            control,
            right,
            scale,
        }
    }

    /// The columns with the control column at `x` (a window that lines two
    /// sides up on one x).
    pub fn with_control_at(mut self, x: f32) -> Self {
        self.control = x.clamp(self.left, self.right);
        self
    }

    /// The width of a number field in this column: 90 points, never more than
    /// the column has.
    pub fn number_width(&self) -> f32 {
        (NUMBER_WIDTH * self.scale).min((self.right - self.control).max(0.0))
    }

    /// The width of a control that fills the column.
    pub fn control_width(&self) -> f32 {
        (self.right - self.control).max(0.0)
    }
}

/// One row: a label, a mark, and a control drawn by the caller.
#[derive(Clone, Copy, Debug)]
pub struct SettingRow<'a> {
    label: &'a str,
    mark: PropertyMark<'a>,
    suffix: Option<&'a str>,
    note: Option<&'a str>,
    hint: Option<&'a str>,
    disabled: Option<&'a str>,
    grow: bool,
}

/// What a drawn row reports back.
pub struct SettingRowOutput<R> {
    /// What the control's closure returned.
    pub inner: R,
    /// The mark was clicked this frame: the value goes back to its default.
    pub reset: bool,
    /// The whole row.
    pub row: Rect,
    /// The control's rectangle: the control column, 22 tall (in a
    /// [`SettingRow::grow`] row, the grown line). See [`SettingRow::grow`].
    pub control: Rect,
}

impl<R> SettingRowOutput<R> {
    /// Runs `hook(ui, &output)` once, after the row and its control have been
    /// drawn this frame, and returns the output unchanged, so the hook can be
    /// chained on any row, [`SettingRow::show`] or a field method alike. The
    /// Dimension window hangs its reset side effect and its row help (over
    /// the whole row, collecting the inner responses) on it, exactly where
    /// its own row wrapper does today; the kit draws, the caller decides.
    pub fn after(self, ui: &mut Ui, hook: impl FnOnce(&mut Ui, &Self)) -> Self {
        hook(ui, &self);
        self
    }
}

/// The place of this row among rows with the same label in this scope, this
/// frame: 0 for the first, 1 for the next. It restarts every frame, and it
/// counts only that label, so a row with another label appearing above never
/// moves this one's id.
fn same_label_index(ui: &mut Ui, label: &str) -> usize {
    let scope = ui.scope_id();
    let frame = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| {
        let key = scope.with(("setting_row_same_label", label));
        let (stamp, n) = d.get_temp::<(u64, usize)>(key).unwrap_or((frame, 0));
        let n = if stamp == frame { n } else { 0 };
        d.insert_temp(key, (frame, n + 1));
        n
    })
}

impl<'a> SettingRow<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            mark: PropertyMark::None,
            suffix: None,
            note: None,
            hint: None,
            disabled: None,
            grow: false,
        }
    }

    /// The changed dot: [`PropertyMark::Set`] while the value differs from its
    /// default (the hover names `reset_to`, a click resets), or
    /// [`PropertyMark::Locked`] for a value set but not changeable now.
    pub fn mark(mut self, mark: PropertyMark<'a>) -> Self {
        self.mark = mark;
        self
    }

    /// A quiet word after the control, such as "x text" or "px".
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = Some(suffix);
        self
    }

    /// A line of 11 point text under the row, at the label's left edge.
    pub fn note(mut self, note: &'a str) -> Self {
        self.note = Some(note);
        self
    }

    /// A hover hint on the label.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// The row can't be changed now: its label and control are gray, and
    /// pointing at the row says `why`.
    pub fn disabled(mut self, why: &'a str) -> Self {
        self.disabled = Some(why);
        self
    }

    /// The row grows to its control's height (plus 8 points) when the control
    /// is taller than one line, as a wrapping trigger list is in the Mouse
    /// window. The control is drawn first, at the one-line height, and the
    /// row then takes the taller of one line and what the control used, so
    /// the next row starts below it. Off by default: a plain row allocates
    /// its fixed line first, exactly as before.
    pub fn grow(mut self) -> Self {
        self.grow = true;
        self
    }

    /// Draws the row in `ui`, whose left edge is the label's (a group's rows
    /// are already indented by their group), and runs `add` in the control
    /// column.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        columns: &SettingColumns,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> SettingRowOutput<R> {
        let s = theme::current_text_scale(ui);
        let font = spacing::row_text_font(ui);
        let enabled = self.disabled.is_none() && ui.is_enabled();
        // A manager's labels are the muted ink; a row that can't change fades it toward the
        // surface (gray_out goes near-white in Light).
        let muted_label = manager_window::muted_ink(ui);
        let colour = if enabled {
            muted_label
        } else {
            crate::os_style::faded_ink(muted_label, ui.visuals().panel_fill, 3.0)
        };
        let label_x = ui.available_rect_before_wrap().left();
        let note_h = if self.note.is_some() {
            NOTE_HEIGHT * s
        } else {
            0.0
        };
        let control_h = spacing::row_control_height(ui, &font);
        let min_line_h = (ROW_HEIGHT * s).max(control_h + 8.0 * s);

        // One allocation to the right edge, with no gap after it: the host's
        // item spacing must not add to the 30 points.
        let width = (columns.right - label_x).max(0.0);
        let gap = ui.spacing().item_spacing.y;
        let (line_h, row, control, inner) = if self.grow {
            // Draw the control first, at the one-line height, and measure it:
            // a wrapping control (a trigger list) takes more lines than the
            // one allocated here, and the row grows to what it used.
            let top_y = ui.cursor().min.y;
            let first = Rect::from_min_size(
                Pos2::new(columns.control, top_y + (min_line_h - control_h) / 2.0),
                Vec2::new((columns.right - columns.control).max(0.0), control_h),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(first)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            if !enabled {
                child.disable();
            }
            let inner = add(&mut child);
            if let Some(suffix) = self.suffix {
                child.add_space(SUFFIX_GAP * s);
                let muted = manager_window::muted_ink(&child);
                child.add(
                    egui::Label::new(RichText::new(suffix).font(font.clone()).color(muted))
                        .extend(),
                );
            }
            let line_h = min_line_h.max(child.min_rect().height() + 8.0 * s);
            ui.spacing_mut().item_spacing.y = 0.0;
            let (row, _) =
                ui.allocate_exact_size(Vec2::new(width, line_h + note_h), Sense::hover());
            ui.spacing_mut().item_spacing.y = gap;
            let control = Rect::from_min_max(
                Pos2::new(columns.control, row.top()),
                Pos2::new(columns.right.max(columns.control), row.top() + line_h),
            );
            (line_h, row, control, inner)
        } else {
            ui.spacing_mut().item_spacing.y = 0.0;
            let (row, _) =
                ui.allocate_exact_size(Vec2::new(width, min_line_h + note_h), Sense::hover());
            ui.spacing_mut().item_spacing.y = gap;
            let centre_y = row.top() + min_line_h / 2.0;

            // The control: 22 tall, centred on the line, in the one column.
            let control = Rect::from_min_max(
                Pos2::new(columns.control, centre_y - control_h / 2.0),
                Pos2::new(
                    columns.right.max(columns.control),
                    centre_y + control_h / 2.0,
                ),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(control)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            if !enabled {
                child.disable();
            }
            let inner = add(&mut child);
            if let Some(suffix) = self.suffix {
                child.add_space(SUFFIX_GAP * s);
                let muted = manager_window::muted_ink(&child);
                child.add(
                    egui::Label::new(RichText::new(suffix).font(font.clone()).color(muted))
                        .extend(),
                );
            }
            (min_line_h, row, control, inner)
        };
        let centre_y = row.top() + line_h / 2.0;

        // The mark sits in the gutter before the control column, so it never
        // meets a group's branch at the label's left.
        let mark_centre = Pos2::new(columns.control - (MARK_ROOM - MARK_CENTRE) * s, centre_y);
        // The count of rows with this label, in this scope, this frame: it
        // keeps two same-label rows apart, while a row with another label
        // appearing above moves nothing (the 2026-12-16 review: a field lost
        // its cursor when a row above it appeared).
        let same = same_label_index(ui, self.label);
        // The reset arrow reaches further right than the dot: it moves left,
        // the dot stays, so its end keeps 3 points clear of the control.
        let clear = ARROW_CLEAR * s + crate::settings::reset_arrow_reach(ui);
        let arrow_centre = Pos2::new(mark_centre.x.min(columns.control - clear), centre_y);
        let mark_id = ui.scope_id().with(("setting_mark", self.label, same));
        let reset = if enabled {
            draw_mark(ui, self.mark, mark_id, mark_centre, arrow_centre, row)
        } else {
            if self.mark != PropertyMark::None {
                crate::settings::paint_changed_dot(ui, mark_centre);
            }
            false
        };

        // The label, cut with an ellipsis to the room before the dot; the full
        // label is the hint when it was cut.
        // A row with no dot lets its label use the dot's room.
        let kept = if self.mark == PropertyMark::None {
            LABEL_GAP
        } else {
            MARK_ROOM
        };
        let room = (columns.control - kept * s - label_x).max(0.0);
        let shown = ellipsize(ui, self.label, room, &font, colour);
        let cut = shown != self.label;
        let galley = ui.painter().layout_no_wrap(shown, font.clone(), colour);
        let top = text_centre::line_top_for_lowercase_middle(ui, &font, centre_y);
        ui.painter().galley(Pos2::new(label_x, top), galley, colour);
        let label_rect = Rect::from_min_max(
            Pos2::new(label_x, row.top()),
            Pos2::new(label_x + room, row.top() + line_h),
        );
        let label_id = ui.scope_id().with(("setting_label", self.label, same));
        let label_response = ui.interact(label_rect, label_id, Sense::hover());
        match (cut, self.hint) {
            (true, _) => {
                label_response.hover_hint(self.label);
            }
            (false, Some(hint)) => {
                label_response.hover_hint(hint);
            }
            (false, None) => {}
        }

        if let Some(note) = self.note {
            let size = NOTE_SIZE * s;
            let note_font = egui::FontId::proportional(size);
            let muted = manager_window::muted_ink(ui);
            let note_room = (columns.right - label_x).max(0.0);
            let text = ellipsize(ui, note, note_room, &note_font, muted);
            let galley = ui.painter().layout_no_wrap(text, note_font.clone(), muted);
            let mid = row.top() + line_h + note_h / 2.0 - 1.0 * s;
            let top = text_centre::line_top_for_lowercase_middle(ui, &note_font, mid);
            ui.painter().galley(Pos2::new(label_x, top), galley, muted);
        }

        // Why a disabled row can't be changed: pointing anywhere on its line.
        if let Some(why) = self.disabled {
            let line = Rect::from_min_size(row.min, Vec2::new(row.width(), line_h));
            let id = ui.scope_id().with(("setting_disabled", self.label, same));
            let response = ui.interact(line, id, Sense::hover());
            response.clone().hover_hint(why);
            response.disabled_hover_hint(why);
        }

        SettingRowOutput {
            inner,
            reset,
            row,
            control,
        }
    }

    /// This row with the on/off switch in the control column, named by the
    /// row's own label. `inner.0` is the flipped value when the switch was
    /// flipped this frame, `None` otherwise, and `inner.1` is the switch's
    /// own response; `reset` is the changed mark's click, for the caller to
    /// act on as its window does today. This is the Text and Point windows'
    /// switch row, and the control half of the Units window's.
    pub fn switch(
        self,
        ui: &mut Ui,
        columns: &SettingColumns,
        value: bool,
    ) -> SettingRowOutput<(Option<bool>, egui::Response)> {
        let label = self.label;
        self.show(ui, columns, |ui| {
            let mut next = value;
            let response = crate::off_on_switch::switch(ui, &mut next, label);
            let changed = response.changed();
            (changed.then_some(next), response)
        })
    }

    /// This row with one number field in the control column, at the column's
    /// shared number width. `inner.0` is the value when the field committed
    /// one this frame (Enter, Tab, or a click away), `None` otherwise, and
    /// `inner.1` is the field's own response. The caller passes the field's
    /// stable `id` and says whether the value follows another setting
    /// (`followed`, drawn gray), as the Text window's number row does;
    /// neither is defaulted here, because the windows that share this field
    /// differ on both. `reset` is the changed mark's click, for the caller to
    /// act on.
    #[allow(clippy::too_many_arguments)]
    pub fn number(
        self,
        ui: &mut Ui,
        columns: &SettingColumns,
        id: egui::Id,
        value: f64,
        range: std::ops::RangeInclusive<f64>,
        decimals: usize,
        followed: bool,
    ) -> SettingRowOutput<(Option<f64>, egui::Response)> {
        self.show(ui, columns, |ui| {
            let mut next = value;
            let response = crate::value_field::NumberField::new(&mut next, range)
                .id(id)
                .decimals(decimals)
                .width(columns.number_width())
                .followed(followed)
                .show(ui);
            let changed = response.changed();
            (changed.then_some(next), response)
        })
    }

    /// This row with a number field that writes and reads through the
    /// caller's `format` and `parse`, at the shared number width: the
    /// Dimension window's line-weight field, shown "0.25 mm" and read back
    /// with or without the "mm" either way. `inner.0` is the value when the
    /// field committed one this frame (the same Done the plain
    /// [`Self::number`] reports), `inner.1` is the field's own response, and
    /// the caller's value is never written. A field whose text is in the
    /// document's units is the caller's own, drawn through [`Self::show`]:
    /// the kit formats only what the caller hands it.
    #[allow(clippy::too_many_arguments)]
    pub fn formatted_number(
        self,
        ui: &mut Ui,
        columns: &SettingColumns,
        id: egui::Id,
        value: f64,
        range: std::ops::RangeInclusive<f64>,
        followed: bool,
        format: impl Fn(f64) -> String + 'a,
        parse: impl Fn(&str) -> Option<f64> + 'a,
    ) -> SettingRowOutput<(Option<f64>, egui::Response)> {
        self.show(ui, columns, |ui| {
            let mut next = value;
            let out = crate::value_field::NumberField::new(&mut next, range)
                .id(id)
                .width(columns.number_width())
                .followed(followed)
                .formatter(format)
                .parser(parse)
                .show_edit(ui);
            let committed = (out.edit == crate::value_field::NumberEdit::Done).then_some(next);
            (committed, out.response)
        })
    }

    /// This row with a dropdown over `items` filling the control column.
    /// `inner.0` is the picked item when one was picked this frame, `None`
    /// otherwise, and `inner.1` is the dropdown's own response, for a caller
    /// to hang a hover hint on the closed control as the Units window does on
    /// its choice rows; `current` is shown selected and each item is named by
    /// `label`. This is the Units window's choice control, with the row
    /// around it. `reset` is the changed mark's click, for the caller to act
    /// on. The caller passes the dropdown's id salt explicitly, as it stands
    /// today.
    pub fn choice<T: Clone + PartialEq>(
        self,
        ui: &mut Ui,
        columns: &SettingColumns,
        id: impl std::hash::Hash + std::fmt::Debug,
        current: &T,
        items: &[T],
        label: impl Fn(&T) -> String,
    ) -> SettingRowOutput<(Option<T>, egui::Response)> {
        self.show(ui, columns, |ui| {
            let mut dropdown = crate::dropdown::Dropdown::new(id)
                .width(ui.available_width())
                .selected_text(label(current))
                .selected(items.iter().position(|item| item == current));
            for item in items {
                dropdown = dropdown.option(crate::dropdown::DropdownOption::new(label(item)));
            }
            let picked = dropdown.show(ui);
            (
                picked.chosen.map(|index| items[index].clone()),
                picked.response,
            )
        })
    }

    /// This row with a styled dropdown: [`Self::choice`] with the caller's
    /// `followed` and `truncate` choices, a thumbnail painter per item
    /// (`thumb` returns `None` for a plain entry), and `configure` applied to
    /// the built dropdown with the control's own `Ui`, so a caller keeps its
    /// exact font, bounds, placement, and custom face (the Dimension
    /// window's choices and its end-mark dropdown, which paints its face by
    /// hand). `inner.0` is the picked item when one was picked this frame,
    /// `inner.1` is the dropdown's own response, and `reset` is the changed
    /// mark's click, as in [`Self::choice`].
    #[allow(clippy::too_many_arguments)]
    pub fn choice_with<T: Clone + PartialEq>(
        self,
        ui: &mut Ui,
        columns: &SettingColumns,
        id: impl std::hash::Hash + std::fmt::Debug,
        current: &T,
        items: &[T],
        label: impl Fn(&T) -> String,
        followed: bool,
        truncate: bool,
        thumb: impl Fn(&T) -> Option<crate::dropdown::ThumbPaint<'a>>,
        configure: impl FnOnce(crate::dropdown::Dropdown<'a>, &Ui) -> crate::dropdown::Dropdown<'a>,
    ) -> SettingRowOutput<(Option<T>, egui::Response)> {
        self.show(ui, columns, |ui| {
            let mut dropdown: crate::dropdown::Dropdown<'a> = crate::dropdown::Dropdown::new(id)
                .width(ui.available_width())
                .selected_text(label(current))
                .selected(items.iter().position(|item| item == current))
                .followed(followed);
            if truncate {
                dropdown = dropdown.truncate();
            }
            for item in items {
                let mut option = crate::dropdown::DropdownOption::new(label(item));
                option.thumb = thumb(item);
                dropdown = dropdown.option(option);
            }
            let dropdown = configure(dropdown, ui);
            let picked = dropdown.show(ui);
            (
                picked.chosen.map(|index| items[index].clone()),
                picked.response,
            )
        })
    }

    /// This row with a colour swatch in the control column: the shared
    /// [`crate::swatch::color_swatch`], the changed mark, and the row's
    /// [`hint`](Self::hint) on both the label and the swatch. `inner` is the
    /// swatch's own response -- the caller opens its picker when it was
    /// clicked -- and `reset` is the changed mark's click, for the caller to
    /// put its default colour back. The kit never writes the colour.
    pub fn color(
        self,
        ui: &mut Ui,
        columns: &SettingColumns,
        color: egui::Color32,
    ) -> SettingRowOutput<egui::Response> {
        let hint = self.hint;
        self.show(ui, columns, |ui| {
            let response = crate::swatch::color_swatch(ui, color);
            if let Some(hint) = hint {
                response.clone().hover_hint(hint);
            }
            response
        })
    }

    /// This row with a one-line text field filling the control column.
    /// `inner.0` is the field's text on a frame it changed, `None` otherwise,
    /// and `inner.1` is the field's own response. Unlike the number field a
    /// text field has no commit step: the text is reported as it changes,
    /// every keystroke, exactly as the Units window's inline fields write
    /// their string live (there, `ValueField::singleline(&mut style.prefix)`
    /// and its five siblings). This is that control with the row around it:
    /// the same [`crate::value_field::ValueField`], filling the column. The
    /// caller passes the field's stable `id`, as it stands there today.
    /// `reset` is the changed mark's click, for the caller to act on.
    pub fn text(
        self,
        ui: &mut Ui,
        columns: &SettingColumns,
        id: egui::Id,
        value: &str,
    ) -> SettingRowOutput<(Option<String>, egui::Response)> {
        self.show(ui, columns, |ui| {
            let mut next = value.to_owned();
            let width = ui.available_width();
            let output = crate::value_field::ValueField::singleline(&mut next)
                .with(|edit| edit.id(id).desired_width(width))
                .show(ui);
            let response = output.response.response;
            let changed = response.changed();
            (changed.then_some(next), response)
        })
    }
}

#[cfg(test)]
pub(crate) mod tests;
