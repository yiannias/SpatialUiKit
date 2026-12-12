//! One folding group for lists and settings alike (One Look, Chris
//! 2026-12-12): an arrow, a title, and rows indented 16 under it. A nested
//! group's title is smaller (12, not 13.7). Each row hangs from a rounded
//! branch (see [`tree_branches`](crate::tree_branches)), but a group with a
//! single row draws no branch: that row keeps its 16 indent. A closed group
//! draws no branch and no rows.
//!
//! The open state is kept by egui per group title, so the same title in the
//! same place opens and closes the same way across frames.

use egui::{Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};

use crate::glyphs::{self, Dir};

/// Rows sit this far right of the group's title edge.
pub const INDENT: f32 = 16.0;
/// Corner radius of each rounded branch.
pub const BRANCH_RADIUS: f32 = 6.0;
/// The title size of a top-level group.
pub const TITLE_SIZE: f32 = 13.7;
/// The title size of a group nested inside another.
pub const NESTED_TITLE_SIZE: f32 = 12.0;
/// The arrow's square hit area.
const ARROW_SIDE: f32 = 16.0;

/// Collects the rows of an open group so each can get its branch.
pub struct GroupRows {
    /// Each row's rectangle, in the order the rows were added.
    rects: Vec<Rect>,
}

impl GroupRows {
    /// Adds one row, indented under the group's title. The row's own
    /// contents come from `add`.
    pub fn row<R>(&mut self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let inner = ui.horizontal(|ui| {
            ui.add_space(INDENT);
            let start = ui.cursor().left();
            (start, add(ui))
        });
        let (start, value) = inner.inner;
        let r = inner.response.rect;
        // The row starts where its contents do, 16 in from the title edge.
        self.rects.push(Rect::from_min_max(Pos2::new(start, r.top()), r.max));
        value
    }
}

/// A folding group with `title`. `add_rows` adds its rows when the group is
/// open. Returns whether the group is open after this frame's click.
pub fn folding_group(
    ui: &mut Ui,
    title: &str,
    nested: bool,
    default_open: bool,
    add_rows: impl FnOnce(&mut GroupRows, &mut Ui),
) -> bool {
    let id = ui.scope_id().with(("folding_group", title));
    let mut open = ui.data_mut(|d| *d.get_persisted_mut_or(id, default_open));
    let size = if nested { NESTED_TITLE_SIZE } else { TITLE_SIZE };
    let text = ui.visuals().text_color();
    let mut arrow_centre_x = 0.0;
    let header = ui.horizontal(|ui| {
        let (arrow, arrow_hit) =
            ui.allocate_exact_size(Vec2::splat(ARROW_SIDE), Sense::click());
        arrow_centre_x = arrow.center().x;
        let dir = if open { Dir::Down } else { Dir::Right };
        glyphs::chevron(ui.painter(), arrow.shrink(4.0), dir, text);
        let label = ui.add(
            egui::Label::new(egui::RichText::new(title).size(size).color(text))
                .sense(Sense::click()),
        );
        arrow_hit.clicked() || label.clicked()
    });
    if header.inner {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(id, open));
    }
    if !open {
        return false;
    }
    let mut rows = GroupRows { rects: Vec::new() };
    ui.vertical(|ui| add_rows(&mut rows, ui));
    if rows.rects.len() >= 2 {
        paint_branches(ui, &header.response.rect, arrow_centre_x, &rows.rects);
    }
    open
}

/// Draws the trunk down the arrow and one rounded branch to each row.
fn paint_branches(ui: &Ui, header: &Rect, trunk_x: f32, rows: &[Rect]) {
    let stroke = Stroke::new(1.0, ui.visuals().weak_text_color());
    let painter = ui.painter();
    let child_y = |rect: &Rect| rect.top() + ui.spacing().interact_size.y / 2.0;
    let last = rows.last().map(child_y).unwrap_or(header.bottom());
    let trunk_end = (last - BRANCH_RADIUS).max(header.bottom());
    painter.add(Shape::line_segment(
        [Pos2::new(trunk_x, header.bottom()), Pos2::new(trunk_x, trunk_end)],
        stroke,
    ));
    for rect in rows {
        let y = child_y(rect);
        let child_x = rect.left();
        crate::tree_branches::paint_elbow(painter, trunk_x, y, child_x, BRANCH_RADIUS, stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (vertical trunks, six-point branches) among the painted shapes.
    fn count_shapes(out: &egui::FullOutput) -> (usize, usize) {
        fn walk(shape: &Shape, lines: &mut usize, paths: &mut usize) {
            match shape {
                Shape::LineSegment { points, .. } if points[0].x == points[1].x => *lines += 1,
                Shape::Path(p) if p.points.len() == 6 => *paths += 1,
                Shape::Vec(v) => v.iter().for_each(|s| walk(s, lines, paths)),
                _ => {}
            }
        }
        let (mut lines, mut paths) = (0, 0);
        for s in &out.shapes {
            walk(&s.shape, &mut lines, &mut paths);
        }
        (lines, paths)
    }

    fn frame(default_open: bool, rows: usize) -> egui::FullOutput {
        let ctx = egui::Context::default();
        let body = |ui: &mut Ui| {
            folding_group(ui, "Layers", false, default_open, |rows_out, ui| {
                for i in 0..rows {
                    rows_out.row(ui, |ui| {
                        ui.label(format!("Row {i}"));
                    });
                }
            });
        };
        // Warm-up frames load the font atlas; the last frame is the one read.
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| body(ui))
                .drop_without_applying_deltas();
        }
        crate::layout_output(ctx.run_ui(egui::RawInput::default(), |ui| body(ui)))
    }

    /// Two or more rows each get a rounded branch and the trunk.
    #[test]
    fn two_rows_each_get_a_branch_and_a_trunk() {
        let (lines, paths) = count_shapes(&frame(true, 2));
        assert_eq!(paths, 2, "one rounded branch per row");
        assert_eq!(lines, 1, "one trunk down the arrow");
    }

    /// A group of one has no branch: the row keeps its indent only.
    #[test]
    fn a_group_of_one_draws_no_branch() {
        let (lines, paths) = count_shapes(&frame(true, 1));
        assert_eq!((lines, paths), (0, 0));
    }

    /// A closed group draws no branch and no rows.
    #[test]
    fn a_closed_group_draws_nothing_under_its_title() {
        let (lines, paths) = count_shapes(&frame(false, 3));
        assert_eq!((lines, paths), (0, 0));
    }

    /// Rows sit 16 under the title, so a child's left edge is past the arrow.
    #[test]
    fn rows_are_indented_sixteen_under_the_title() {
        let ctx = egui::Context::default();
        let mut row_left = f32::NAN;
        let mut title_left = f32::NAN;
        let mut body = |ui: &mut Ui| {
            title_left = ui.min_rect().left();
            folding_group(ui, "Grid", false, true, |rows, ui| {
                rows.row(ui, |ui| {
                    ui.label("Child");
                });
                row_left = rows.rects[0].left();
            });
        };
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| body(ui))
                .drop_without_applying_deltas();
        }
        assert!(
            row_left - title_left >= INDENT - 0.5,
            "row at {row_left}, title at {title_left}"
        );
    }
}
