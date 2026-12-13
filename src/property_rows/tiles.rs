//! The two-by-two block (Properties study, "B, two by two"): each tile is a
//! label over ONE framed control, with the changed mark at the label's right
//! end and no third line. Sizes are points at 100% text, times the text scale.

use egui::{Align, Layout};
use egui::{Pos2, Rect, Sense, Ui, UiBuilder, Vec2};

use super::{ellipsize, label_colour, PropertyColumns, PropertyMark};
use crate::tooltips::ResponseTooltipExt;
use crate::{settings, spacing, text_centre, theme};

/// A tile: 52 points tall at 100% text (a control 22 tall and the room around it).
const TILE_HEIGHT: f32 = 52.0;
/// The label's lowercase middle, and the mark's centre, below the tile's top.
const LABEL_MIDDLE: f32 = 9.0;
/// The control's centre below the tile's top: 22 below the label's middle,
/// whatever the control's height.
const CONTROL_CENTRE: f32 = 31.0;
/// What a tile keeps below its control.
const BELOW_CONTROL: f32 = 10.0;
/// Between the two columns.
const COLUMN_GAP: f32 = 12.0;
/// The mark's centre, in from the tile's right edge: its 12 point arrow ends on the edge.
const MARK_INSET: f32 = 6.0;
/// What the label leaves free at its right end when the tile has a mark: the
/// arrow's 12 points from the edge, and 2 of air.
const MARK_ROOM: f32 = 14.0;

/// A control is never narrower than this (points at 100% text) in a two
/// column block; under it the block goes to one column. The study named about
/// 120, but its approved 300 wide pictures hold two columns of 109 at 100% and
/// 84 at 125% text, so a limit of 120 would never show two columns at 300.
pub const TWO_COLUMN_MIN: f32 = 80.0;

/// One tile of the block: its label, the mark, and a hint on the label.
#[derive(Clone, Copy, Debug)]
pub struct PropertyTile<'a> {
    label: &'a str,
    mark: PropertyMark<'a>,
    hint: Option<&'a str>,
}

impl<'a> PropertyTile<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            mark: PropertyMark::None,
            hint: None,
        }
    }

    pub fn mark(mut self, mark: PropertyMark<'a>) -> Self {
        self.mark = mark;
        self
    }

    /// A hover hint on the label. A label that had to be cut shows in full.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }
}

/// What a drawn tile reports back.
pub struct PropertyTileOutput<R> {
    /// What the control's closure returned.
    pub inner: R,
    /// The mark was clicked this frame.
    pub reset: bool,
    /// The whole tile.
    pub tile: Rect,
    /// The control's rectangle: the tile's width, 22 points tall.
    pub control: Rect,
}

/// The tiles of one block, drawn by [`property_tiles`].
pub struct PropertyTiles {
    left: f32,
    cell: f32,
    gap: f32,
    columns: usize,
    index: usize,
    /// The row's rectangle, allocated by its first tile.
    row: Rect,
    /// Where the row's tallest control is remembered.
    row_key: egui::Id,
}

impl PropertyTiles {
    /// 2 when two controls fit side by side, else 1.
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// Draws the next tile, left to right and then down, and runs `add` in its
    /// control, whose width is the whole tile.
    pub fn tile<R>(
        &mut self,
        ui: &mut Ui,
        tile: PropertyTile,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> PropertyTileOutput<R> {
        let s = theme::current_text_scale(ui);
        let font = spacing::row_text_font(ui);
        let colour = label_colour(ui, tile.label);
        let column = self.index % self.columns;
        self.index += 1;

        // A control taller than 22 points is remembered for its whole row, so
        // the row grows to fit it from the first frame on.
        let standard = spacing::row_control_height(ui, &font);
        if column == 0 {
            self.row_key = ui.scope_id().with(("property_tile_row", tile.label));
        }
        let remembered = ui.data(|d| d.get_temp::<f32>(self.row_key)).unwrap_or(0.0);
        let control_h = standard.max(remembered);
        // The control hangs from a fixed centre line, so a standard one is 22 points
        // (times the zoom) under the label's middle, and a taller one grows down.
        let control_top = CONTROL_CENTRE * s - standard / 2.0;
        let tile_h = (TILE_HEIGHT * s).max(control_top + control_h + BELOW_CONTROL * s);
        if column == 0 {
            // One allocation with no gap after it, as a row's.
            let gap = ui.spacing().item_spacing.y;
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = ui.available_width();
            self.row = ui
                .allocate_exact_size(Vec2::new(width, tile_h), Sense::hover())
                .0;
            ui.spacing_mut().item_spacing.y = gap;
        }

        let x = self.left + column as f32 * (self.cell + self.gap);
        let top = self.row.top();
        let rect = Rect::from_min_size(Pos2::new(x, top), Vec2::new(self.cell, tile_h));
        let control_rect = Rect::from_min_size(
            Pos2::new(x, top + control_top),
            Vec2::new(self.cell, control_h),
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(control_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let inner = add(&mut child);
        let needed = standard.max(child.min_rect().height());
        if needed > control_h + 0.5 {
            ui.data_mut(|d| d.insert_temp(self.row_key, needed));
            ui.ctx()
                .request_discard("property tile control height changed");
        }

        let mark_centre = Pos2::new(x + self.cell - MARK_INSET * s, top + LABEL_MIDDLE * s);
        let mut reset = false;
        match tile.mark {
            PropertyMark::None => {}
            PropertyMark::Set { reset_to } => {
                let id = ui.scope_id().with(("property_tile_mark", tile.label));
                // The dot stays where the study draws it; the arrow's right end,
                // as painted, stays inside the control's edge.
                let arrow_x = mark_centre
                    .x
                    .min(control_rect.right() - settings::reset_arrow_reach(ui));
                let arrow_centre = Pos2::new(arrow_x, mark_centre.y);
                reset = settings::changed_mark_with_arrow_at(
                    ui,
                    id,
                    mark_centre,
                    arrow_centre,
                    rect,
                    reset_to,
                )
                .clicked();
            }
            PropertyMark::Locked => settings::paint_changed_dot(ui, mark_centre),
        }

        // The label sits by its lowercase middle, like the text in the control below it.
        // A tile with no mark lets its label use the whole width.
        let room = match tile.mark {
            PropertyMark::None => self.cell,
            _ => (self.cell - MARK_ROOM * s).max(0.0),
        };
        let shown = ellipsize(ui, tile.label, room, &font, colour);
        let cut = shown != tile.label;
        let galley = ui.painter().layout_no_wrap(shown, font.clone(), colour);
        let label_top =
            text_centre::line_top_for_lowercase_middle(ui, &font, top + LABEL_MIDDLE * s);
        ui.painter().galley(Pos2::new(x, label_top), galley, colour);
        let label_rect = Rect::from_min_size(
            Pos2::new(x, top),
            Vec2::new(room, (CONTROL_CENTRE - 12.0) * s),
        );
        let label_id = ui.scope_id().with(("property_tile_label", tile.label));
        let label_response = ui.interact(label_rect, label_id, Sense::hover());
        let hint = if cut { Some(tile.label) } else { tile.hint };
        if let Some(hint) = hint {
            label_response.hover_hint(hint);
        }

        PropertyTileOutput {
            inner,
            reset,
            tile: rect,
            control: control_rect,
        }
    }
}

/// Draws a block of tiles: two columns from the label column to the right
/// edge, or one when two controls would each be under [`TWO_COLUMN_MIN`]
/// points. Call [`PropertyTiles::tile`] for each, in reading order.
pub fn property_tiles<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui, &mut PropertyTiles) -> R) -> R {
    let s = theme::current_text_scale(ui);
    let cols = PropertyColumns::for_ui(ui);
    let width = (cols.right - cols.label).max(0.0);
    let gap = COLUMN_GAP * s;
    let two = (width - gap) / 2.0 >= TWO_COLUMN_MIN * s;
    let mut tiles = PropertyTiles {
        left: cols.label,
        cell: if two { (width - gap) / 2.0 } else { width },
        gap,
        columns: if two { 2 } else { 1 },
        index: 0,
        row: Rect::NOTHING,
        row_key: egui::Id::NULL,
    };
    add(ui, &mut tiles)
}
