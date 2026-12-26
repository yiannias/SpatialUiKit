use egui::{pos2, vec2, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2};

const SIDE: f32 = 4.0;
const TOP: f32 = 4.0;
const CAPTION_GAP: f32 = 3.0;
const BOTTOM: f32 = 4.0;
const ROW_GAP: f32 = 2.0;
const MIN_CELL: f32 = 72.0;
const CAPTION_LINES: usize = 3;
pub(super) const CAPTION_SIZE: f32 = 12.0;

/// One row's layout in a grid of wide picture cards. Callers allocate bands
/// and can skip cells outside the scroll area before drawing a picture.
pub struct WideTiles {
    cell: Vec2,
    columns: usize,
    picture_height: f32,
    line: f32,
    scale: f32,
    font: FontId,
}

impl WideTiles {
    /// Fits up to three cards across. A narrow list uses fewer columns so
    /// there is room for whole words. The picture height is unscaled.
    pub fn new(ui: &Ui, scale: f32, picture_height: f32) -> Self {
        let width = ui.available_width();
        let columns = ((width / (MIN_CELL * scale).max(1.0)).floor() as usize).clamp(1, 3);
        let font = FontId::proportional(CAPTION_SIZE * scale);
        let line = ui.ctx().fonts_mut(|fonts| fonts.row_height(&font));
        let picture_height = picture_height * scale;
        let height =
            (TOP + CAPTION_GAP + BOTTOM) * scale + picture_height + CAPTION_LINES as f32 * line;
        Self {
            cell: vec2((width / columns as f32).max(1.0), height),
            columns,
            picture_height,
            line,
            scale,
            font,
        }
    }

    /// The number of cards that fit on one row.
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// Reserves a row and the gap below it. Returns the bounds of the cards.
    pub fn allocate_row(&self, ui: &mut Ui) -> Rect {
        let (band, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), self.cell.y + ROW_GAP * self.scale),
            Sense::hover(),
        );
        band.with_max_y(band.top() + self.cell.y)
    }

    /// Places a card from its row's top left, including for a partial last row.
    pub fn cell_rect(&self, band: Rect, column: usize) -> Rect {
        Rect::from_min_size(band.min + vec2(column as f32 * self.cell.x, 0.0), self.cell)
    }

    fn side(&self) -> f32 {
        (SIDE * self.scale).min((self.cell.x - 1.0) / 2.0)
    }

    /// The picture within the card, inset from its sides.
    pub fn picture_rect(&self, cell: Rect) -> Rect {
        let start = cell.min + vec2(self.side(), TOP * self.scale);
        Rect::from_min_size(
            start,
            vec2(cell.width() - 2.0 * self.side(), self.picture_height),
        )
    }

    /// Fills the picked or hovered card, then draws its visible picture.
    /// The picture painter is clipped to the sample.
    pub fn paint_picture(
        &self,
        ui: &mut Ui,
        cell: Rect,
        highlighted: bool,
        paint: impl FnOnce(&Ui, Rect),
    ) {
        if highlighted {
            ui.painter()
                .rect_filled(cell, 6.0 * self.scale, crate::list_rows::picked_fill(ui));
        }
        let picture = self.picture_rect(cell);
        if !picture.is_positive() || !ui.is_rect_visible(picture) {
            return;
        }
        let radius = 4.0 * self.scale;
        ui.painter()
            .rect_filled(picture, radius, crate::manager_window::well_fill(ui));
        let mut child = ui.new_child(UiBuilder::new().max_rect(picture));
        child.set_clip_rect(picture.intersect(ui.clip_rect()));
        paint(&child, picture);
        ui.painter().rect_stroke(
            picture,
            radius,
            Stroke::new(1.0, crate::sketch::control_line(ui)),
            StrokeKind::Inside,
        );
    }

    pub(super) fn caption_start(&self, cell: Rect) -> Pos2 {
        let picture = self.picture_rect(cell);
        pos2(picture.left(), picture.bottom() + CAPTION_GAP * self.scale)
    }

    pub(super) fn line_height(&self) -> f32 {
        self.line
    }

    /// Wraps a left-aligned caption to three lines. Returns the end of the
    /// visible caption, if any, for a caller's status mark.
    pub fn paint_caption(&self, ui: &Ui, cell: Rect, text: &str, trailing: f32) -> Option<Pos2> {
        let ink = ui.visuals().text_color();
        let start = self.caption_start(cell);
        let mut job =
            egui::text::LayoutJob::simple_singleline(text.to_owned(), self.font.clone(), ink);
        job.wrap.max_width = (cell.right() - self.side() - start.x - trailing).max(0.0);
        job.wrap.max_rows = CAPTION_LINES;
        job.wrap.break_anywhere = false;
        job.wrap.overflow_character = Some('…');
        let painter = ui.painter().with_clip_rect(cell.intersect(ui.clip_rect()));
        let galley = painter.layout_job(job);
        let end = galley.rows.last().and_then(|row| {
            let glyph = row.glyphs.last()?;
            Some(
                start
                    + vec2(
                        row.pos.x + glyph.pos.x + glyph.advance_width,
                        row.pos.y + self.line / 2.0,
                    ),
            )
        });
        painter.galley(start, galley, ink);
        end
    }
}
