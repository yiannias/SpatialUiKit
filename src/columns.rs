//! Fixed columns shared by a header row and every item row (SDB TASK-819,
//! the Clean Unused window: checkbox, Name, Source, Use). Each column's width
//! is set in body-text heights, so the columns line up row to row at every
//! zoom and text size; a cell's content never widens its column (long text
//! is cut with an ellipsis, the full text belongs in a hover hint).
//!
//! ```ignore
//! use spatial_ui_kit::columns::{Column, Columns};
//! let cols = Columns::new(&[Column::Units(1.5), Column::Units(14.0), Column::Units(9.0), Column::Fill]);
//! cols.header(ui, &["", "Name", "Source", "Use"]);
//! for item in items {
//!     cols.row(ui, |row| {
//!         row.cell(|ui| ui.checkbox(&mut item.on, ""));
//!         row.cell(|ui| ui.label(&item.name));
//!         row.cell(|ui| ui.label(&item.source));
//!         row.cell(|ui| ui.label(format!("Used by {}", item.uses)));
//!     });
//! }
//! ```
//!
//! For a table whose rows are one name (a style list), use
//! [`crate::style_list`]; for a label beside one value, [`crate::form`].

use crate::outline::{paint_outline, OutlineStyle};
use egui::layers::ShapeIdx;
use egui::{
    Align, CornerRadius, CursorIcon, Layout, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    TextWrapMode, Ui, UiBuilder, Vec2,
};
use std::hash::Hash;
use std::ops::Range;

/// The frame drawn round a whole row by [`Columns::row_framed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowFrame {
    /// No frame.
    None,
    /// A dotted rounded outline in the weak text colour.
    Dotted,
    /// A dashed rounded outline in the weak text colour.
    Dashed,
    /// A solid rounded outline in the selection colour.
    Accent,
}

/// One column's width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Column {
    /// A fixed width, in body-text heights (so it follows zoom and text size).
    Units(f32),
    /// Whatever width is left after the fixed columns and gaps (never less
    /// than nothing). Use at most one, normally last.
    Fill,
}

/// A set of columns shared by a header and its rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Columns {
    columns: Vec<Column>,
    /// The gap between columns, in body-text heights.
    gap: f32,
}

/// The default gap between columns, in body-text heights.
const GAP_UNITS: f32 = 0.6;

impl Columns {
    /// Columns of these widths, left to right.
    pub fn new(columns: &[Column]) -> Self {
        Self {
            columns: columns.to_vec(),
            gap: GAP_UNITS,
        }
    }

    /// The gap between columns, in body-text heights (default 0.6).
    pub fn gap(mut self, units: f32) -> Self {
        self.gap = units.max(0.0);
        self
    }

    /// Each column's width in points for `ui`'s text size and the width
    /// available to it now.
    pub fn widths(&self, ui: &Ui) -> Vec<f32> {
        let unit = unit(ui);
        let gaps = self.gap * unit * self.columns.len().saturating_sub(1) as f32;
        let fixed: f32 = self
            .columns
            .iter()
            .map(|c| match c {
                Column::Units(u) => u * unit,
                Column::Fill => 0.0,
            })
            .sum();
        let fills = self
            .columns
            .iter()
            .filter(|c| matches!(c, Column::Fill))
            .count()
            .max(1) as f32;
        let rest = ((ui.available_width() - fixed - gaps) / fills).max(0.0);
        self.columns
            .iter()
            .map(|c| match c {
                Column::Units(u) => u * unit,
                Column::Fill => rest,
            })
            .collect()
    }

    /// A header row: each title in its column, in the weak text colour.
    pub fn header(&self, ui: &mut Ui, titles: &[&str]) -> Response {
        let color = ui.visuals().weak_text_color();
        self.row(ui, |row| {
            for title in titles {
                row.cell(|ui| ui.label(egui::RichText::new(*title).color(color)));
            }
        })
    }

    /// One row: `add_cells` fills the columns left to right with
    /// [`Row::cell`]. The row is at least one control high; its cells are
    /// centred on its height. Returns the whole row's response (hover).
    pub fn row(&self, ui: &mut Ui, add_cells: impl FnOnce(&mut Row<'_>)) -> Response {
        let height = ui.spacing().interact_size.y;
        self.row_inner(ui, RowFrame::None, height, add_cells)
    }

    /// [`Columns::row`] with a frame drawn round the whole row, under its
    /// cells. The frame sits 1 point wider than the row on each side.
    pub fn row_framed(
        &self,
        ui: &mut Ui,
        frame: RowFrame,
        add_cells: impl FnOnce(&mut Row<'_>),
    ) -> Response {
        let height = ui.spacing().interact_size.y;
        self.row_inner(ui, frame, height, add_cells)
    }

    /// Virtual rows of one fixed `row_height` inside the caller's scroll
    /// area (no scroll area is made here). Only the rows near the visible
    /// part are drawn, through `add_row(index, row)`; blank space stands in
    /// for the rest, so the content is `count * row_height` plus the gaps
    /// between rows. Each cell must fit `row_height`. `id_salt` scopes the
    /// rows' widget ids. Returns the indices drawn (one extra row each side
    /// of the visible part). Selection and hover painting are the caller's.
    pub fn rows(
        &self,
        ui: &mut Ui,
        id_salt: impl Hash,
        count: usize,
        row_height: f32,
        mut add_row: impl FnMut(usize, &mut Row<'_>),
    ) -> Range<usize> {
        if count == 0 {
            return 0..0;
        }
        let gap = ui.spacing().item_spacing.y;
        let pitch = (row_height + gap).max(f32::EPSILON);
        let origin = ui.cursor().min.y;
        let clip = ui.clip_rect();
        let from = (clip.min.y - origin) / pitch;
        let to = (clip.max.y - origin) / pitch;
        let first = (from.floor().max(0.0) as usize).min(count);
        let last = (to.ceil().max(0.0) as usize).min(count);
        let start = first.saturating_sub(1);
        let end = (last.max(first) + 1).min(count);
        let key = {
            use std::hash::Hasher;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            id_salt.hash(&mut hasher);
            hasher.finish()
        };
        ui.push_id(("sdb_columns_rows", key), |ui| {
            let saved = ui.spacing().item_spacing.y;
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(start as f32 * pitch);
            for i in start..end {
                if i > start {
                    ui.add_space(gap);
                }
                self.row_inner(ui, RowFrame::None, row_height, |row| add_row(i, row));
            }
            ui.add_space((count - end) as f32 * pitch);
            ui.spacing_mut().item_spacing.y = saved;
        });
        start..end
    }

    /// The shared body of [`Columns::row`], [`Columns::row_framed`] and
    /// [`Columns::rows`]: `height` is the row's least height.
    fn row_inner(
        &self,
        ui: &mut Ui,
        frame: RowFrame,
        height: f32,
        add_cells: impl FnOnce(&mut Row<'_>),
    ) -> Response {
        let widths = self.widths(ui);
        let gap = self.gap * unit(ui);
        let top_left = ui.cursor().min;
        // Reserved before the cells so the frame paints under them.
        let slot = (frame != RowFrame::None).then(|| ui.painter().add(Shape::Noop));
        let mut row = Row {
            ui,
            widths,
            gap,
            x: top_left.x,
            top: top_left.y,
            height,
            next: 0,
            bottom: top_left.y + height,
        };
        add_cells(&mut row);
        let Row {
            ui,
            widths,
            gap,
            bottom,
            ..
        } = row;
        let width = widths.iter().sum::<f32>() + gap * widths.len().saturating_sub(1) as f32;
        let rect = Rect::from_min_size(top_left, Vec2::new(width, bottom - top_left.y));
        if let Some(slot) = slot {
            paint_frame(ui, slot, frame, rect);
        }
        ui.allocate_rect(rect, Sense::hover())
    }
}

/// A column's drag-to-resize result, from [`Columns::resize_handle`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnResize {
    /// The column's index, in the order given to [`Columns::new`].
    pub column: usize,
    /// The column's new width in points.
    pub points: f32,
    /// The same width in body-text heights (the `Column::Units` value).
    pub units: f32,
    /// True on the release frame only: the app saves the width then.
    pub done: bool,
}

/// The width of a resize handle's hit zone, in points (centred on the gap).
const HANDLE_WIDTH: f32 = 6.0;

/// Where a column drag began: the column's width and the press's x.
#[derive(Clone, Copy)]
struct ResizeGrab {
    start: f32,
    press_x: f32,
}

impl Columns {
    /// A drag handle on the gap just after `column`, for an app that resizes
    /// the column. Call it after drawing the header row(s); `header` is the
    /// rectangle the header occupies (its left edge is where column 0 starts,
    /// and it may span several header lines). `id_salt` scopes the handle's
    /// state. Stateless: the app owns the width, feeds `units` (or `points`)
    /// back as the next `Column::Units`, and saves it when `done` is true.
    ///
    /// Returns `None` when the handle is neither hovered nor dragged, and
    /// for a `column` out of range. The drag's width is the width at its
    /// start plus the pointer's travel since the press, never less than
    /// `min_points`. The release frame returns `Some` with `done` true, once.
    pub fn resize_handle(
        &self,
        ui: &mut Ui,
        id_salt: impl Hash,
        header: Rect,
        column: usize,
        min_points: f32,
    ) -> Option<ColumnResize> {
        let widths = self.widths(ui);
        let width = *widths.get(column)?;
        let unit = unit(ui);
        let gap = self.gap * unit;
        let before: f32 = widths[..column].iter().sum::<f32>() + gap * column as f32;
        let edge = header.left() + before + width + gap / 2.0;
        let hit = Rect::from_min_max(
            egui::pos2(edge - HANDLE_WIDTH / 2.0, header.top()),
            egui::pos2(edge + HANDLE_WIDTH / 2.0, header.bottom()),
        );
        let key = {
            use std::hash::Hasher;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            id_salt.hash(&mut hasher);
            hasher.finish()
        };
        let id = ui.scope_id().with(("sdb_columns_resize", key, column));
        let response = ui.interact(hit, id, Sense::drag());
        // egui's hit test reaches `interact_radius` past a widget's rect, so
        // the zone is checked here to keep it exactly `HANDLE_WIDTH` wide.
        let pointer_in_zone = ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| hit.contains(p));
        if response.dragged() || (response.hovered() && pointer_in_zone) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            let line = Stroke::new(1.0, ui.visuals().widgets.hovered.fg_stroke.color);
            ui.painter().line_segment(
                [
                    egui::pos2(edge, header.top()),
                    egui::pos2(edge, header.bottom()),
                ],
                line,
            );
        }
        let grab_id = id.with("grab");
        if response.drag_started() {
            if let Some(press) = ui
                .input(|i| i.pointer.press_origin())
                .filter(|p| hit.contains(*p))
            {
                ui.data_mut(|d| {
                    d.insert_temp(
                        grab_id,
                        ResizeGrab {
                            start: width,
                            press_x: press.x,
                        },
                    )
                });
            }
        }
        let done = response.drag_stopped();
        if !(response.dragged() || done) {
            return None;
        }
        let grab = ui.data(|d| d.get_temp::<ResizeGrab>(grab_id))?;
        let travel = ui
            .input(|i| i.pointer.latest_pos())
            .map_or(0.0, |p| p.x - grab.press_x);
        let points = (grab.start + travel).max(min_points);
        if done {
            ui.data_mut(|d| d.remove::<ResizeGrab>(grab_id));
        }
        Some(ColumnResize {
            column,
            points,
            units: points / unit,
            done,
        })
    }
}

/// Paints `frame` round `rect` (1 point wider each side) into the reserved
/// `slot`. The frame is painted at the end of the paint list, then moved into
/// the slot, so it sits under the cells drawn after the slot was reserved.
fn paint_frame(ui: &mut Ui, slot: ShapeIdx, frame: RowFrame, rect: Rect) {
    const ROUNDING: u8 = 4;
    let layer = ui.layer_id();
    let clip = ui.painter().clip_rect();
    let rect = rect.expand2(Vec2::new(1.0, 0.0));
    let weak = ui.visuals().weak_text_color();
    let selection = ui.visuals().selection.stroke.color;
    let from = ui.ctx().graphics_mut(|g| g.entry(layer).next_idx());
    match frame {
        RowFrame::None => return,
        RowFrame::Dotted => paint_outline(
            ui.painter(),
            rect,
            ROUNDING,
            OutlineStyle::Dotted,
            Stroke::new(1.0, weak),
        ),
        RowFrame::Dashed => paint_outline(
            ui.painter(),
            rect,
            ROUNDING,
            OutlineStyle::Dashed,
            Stroke::new(1.0, weak),
        ),
        RowFrame::Accent => {
            ui.painter().add(Shape::rect_stroke(
                rect,
                CornerRadius::same(ROUNDING),
                Stroke::new(1.0, selection),
                StrokeKind::Inside,
            ));
        }
    }
    let shapes: Vec<Shape> = ui.ctx().graphics_mut(|g| {
        let list = g.entry(layer);
        let to = list.next_idx();
        (from.0..to.0)
            .map(|i| {
                let mut shape = Shape::Noop;
                list.mutate_shape(ShapeIdx(i), |cs| {
                    shape = std::mem::replace(&mut cs.shape, Shape::Noop);
                });
                shape
            })
            .collect()
    });
    ui.ctx()
        .graphics_mut(|g| g.entry(layer).set(slot, clip, Shape::Vec(shapes)));
}

/// The row being filled by [`Columns::row`].
pub struct Row<'u> {
    ui: &'u mut Ui,
    widths: Vec<f32>,
    gap: f32,
    x: f32,
    top: f32,
    height: f32,
    next: usize,
    bottom: f32,
}

impl Row<'_> {
    /// Draws the next column's cell, laid out left to right and centred on
    /// the row's height, clipped to the column. A cell past the last column
    /// is drawn nowhere. Returns the cell's rectangle and `add`'s result.
    pub fn cell<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<Option<R>> {
        let Some(&width) = self.widths.get(self.next) else {
            let id = self.ui.next_auto_id();
            let response = self.ui.interact(Rect::NOTHING, id, Sense::hover());
            return egui::InnerResponse::new(None, response);
        };
        self.next += 1;
        let rect = Rect::from_min_size(egui::pos2(self.x, self.top), Vec2::new(width, self.height));
        self.x += width + self.gap;
        let mut child = self.ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        // Clipped to the column's width (a cell may grow downward),
        // widened by the widest focus ring reach on the left, right,
        // and top so a focused control filling its cell shows its
        // whole ring instead of having the ring's corners cut at the
        // column edges (F10). The widest kit ring reaches 2.5 points
        // past its control (the switch: expand 2.0 plus half its
        // 1-point stroke); the dropdown's reaches 1.5. Widening the
        // clip does not change unfocused pictures: cell text is truncated by
        // layout to the cell width, so nothing paints into the extra
        // band except rings and other shapes that overflow by design.
        const RING_REACH: f32 = 2.5;
        child.set_clip_rect(
            rect.expand2(Vec2::new(RING_REACH, RING_REACH))
                .with_max_y(f32::INFINITY)
                .intersect(self.ui.clip_rect()),
        );
        child.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
        let inner = add(&mut child);
        let used = child.min_rect();
        self.bottom = self.bottom.max(used.bottom());
        let cell = Rect::from_min_max(
            rect.min,
            egui::pos2(rect.right(), used.bottom().max(rect.bottom())),
        );
        let response = self.ui.interact(cell, child.unique_id(), Sense::hover());
        egui::InnerResponse::new(Some(inner), response)
    }
}

/// One body-text height.
fn unit(ui: &Ui) -> f32 {
    ui.text_style_height(&egui::TextStyle::Body)
}

#[cfg(test)]
mod tests;
