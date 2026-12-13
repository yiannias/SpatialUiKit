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
}

/// What a drawn row reports back.
pub struct SettingRowOutput<R> {
    /// What the control's closure returned.
    pub inner: R,
    /// The mark was clicked this frame: the value goes back to its default.
    pub reset: bool,
    /// The whole row.
    pub row: Rect,
    /// The control's rectangle: the control column, 22 tall.
    pub control: Rect,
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
        let line_h = (ROW_HEIGHT * s).max(control_h + 8.0 * s);

        // One allocation to the right edge, with no gap after it: the host's
        // item spacing must not add to the 30 points.
        let width = (columns.right - label_x).max(0.0);
        let gap = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        let (row, _) = ui.allocate_exact_size(Vec2::new(width, line_h + note_h), Sense::hover());
        ui.spacing_mut().item_spacing.y = gap;
        let centre_y = row.top() + line_h / 2.0;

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
                egui::Label::new(RichText::new(suffix).font(font.clone()).color(muted)).extend(),
            );
        }

        // The mark sits in the gutter before the control column, so it never
        // meets a group's branch at the label's left.
        let mark_centre = Pos2::new(columns.control - (MARK_ROOM - MARK_CENTRE) * s, centre_y);
        // The reset arrow reaches further right than the dot: it moves left,
        // the dot stays, so its end keeps 3 points clear of the control.
        let clear = ARROW_CLEAR * s + crate::settings::reset_arrow_reach(ui);
        let arrow_centre = Pos2::new(mark_centre.x.min(columns.control - clear), centre_y);
        let mark_id = ui.scope_id().with(("setting_mark", self.label));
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
        let label_id = ui.scope_id().with(("setting_label", self.label));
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
            let id = ui.scope_id().with(("setting_disabled", self.label));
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
}

#[cfg(test)]
pub(crate) mod tests;
