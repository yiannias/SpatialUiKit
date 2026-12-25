//! Pictures for the file, Modify, Edit and sheet commands, drawn on the 0..100
//! unit square. Copied from the plain arms of SDB's `icons.rs`.

use egui::Rect;

use super::pen::Pen;

/// Draws the picture for `key`. Returns false when this file has no such key.
pub(super) fn draw(p: &Pen<'_>, key: &str) -> bool {
    let m = p.muted();
    match key {
        // Save As: the disk with a pencil, saving a copy under a new name.
        "file.save_as" => {
            p.path(
                &[
                    (10.0, 10.0),
                    (60.0, 10.0),
                    (72.0, 22.0),
                    (72.0, 72.0),
                    (10.0, 72.0),
                ],
                true,
            );
            p.path_in(
                &[(24.0, 10.0), (24.0, 32.0), (56.0, 32.0), (56.0, 10.0)],
                false,
                m,
            );
            p.path_in(
                &[(22.0, 72.0), (22.0, 54.0), (60.0, 54.0), (60.0, 72.0)],
                false,
                m,
            );
            // The pencil's tip points down-left, over the disk's lower-right corner.
            p.path(
                &[
                    (52.0, 90.0),
                    (56.0, 76.0),
                    (82.0, 50.0),
                    (92.0, 60.0),
                    (66.0, 86.0),
                ],
                true,
            );
            p.line((52.0, 90.0), (66.0, 86.0));
            p.line((76.0, 56.0), (86.0, 66.0));
        }
        "scale" => {
            p.path_in(
                &[(16.0, 52.0), (48.0, 52.0), (48.0, 84.0), (16.0, 84.0)],
                true,
                m,
            );
            p.path(
                &[(16.0, 20.0), (80.0, 20.0), (80.0, 84.0), (16.0, 84.0)],
                true,
            );
            p.arrow((40.0, 60.0), (70.0, 30.0), 17.0);
        }
        // Undo and redo: a chevron, a shaft, and a half turn (Lucide undo-2 and redo-2).
        "undo" => {
            p.path(&[(39.5, 57.0), (22.0, 39.5), (39.5, 22.0)], false);
            p.line((22.0, 39.5), (58.75, 39.5));
            p.arc((58.75, 58.75), 19.25, -90.0, 90.0);
            p.line((58.75, 78.0), (46.5, 78.0));
        }
        "redo" => {
            p.path(&[(60.5, 57.0), (78.0, 39.5), (60.5, 22.0)], false);
            p.line((78.0, 39.5), (41.25, 39.5));
            p.arc((41.25, 58.75), 19.25, 90.0, 270.0);
            p.line((41.25, 78.0), (53.5, 78.0));
        }
        "delete" => {
            p.line((16.0, 26.0), (84.0, 26.0));
            p.path(
                &[(26.0, 26.0), (32.0, 88.0), (68.0, 88.0), (74.0, 26.0)],
                false,
            );
            p.path(
                &[(38.0, 26.0), (38.0, 14.0), (62.0, 14.0), (62.0, 26.0)],
                false,
            );
            p.line_in((44.0, 42.0), (46.0, 74.0), m);
            p.line_in((56.0, 42.0), (54.0, 74.0), m);
        }
        // Group: a box with gaps round a dot and a shape.
        "group" => {
            p.dot((30.0, 34.0), 9.0);
            p.path(
                &[(52.0, 26.0), (74.0, 26.0), (74.0, 46.0), (52.0, 46.0)],
                true,
            );
            p.path(&[(28.0, 62.0), (48.0, 78.0), (68.0, 62.0)], false);
            for seg in [
                (12.0, 14.0, 40.0, 14.0),
                (60.0, 14.0, 88.0, 14.0),
                (88.0, 14.0, 88.0, 42.0),
                (88.0, 60.0, 88.0, 88.0),
                (88.0, 88.0, 60.0, 88.0),
                (40.0, 88.0, 12.0, 88.0),
                (12.0, 88.0, 12.0, 60.0),
                (12.0, 42.0, 12.0, 14.0),
            ] {
                p.path(&[(seg.0, seg.1), (seg.2, seg.3)], false);
            }
        }
        // Ungroup: the same box, broken open.
        "ungroup" => {
            p.dot((30.0, 34.0), 9.0);
            p.path(
                &[(52.0, 26.0), (74.0, 26.0), (74.0, 46.0), (52.0, 46.0)],
                true,
            );
            p.path(&[(28.0, 62.0), (48.0, 78.0), (68.0, 62.0)], false);
            for seg in [
                (12.0, 14.0, 34.0, 14.0),
                (12.0, 14.0, 12.0, 36.0),
                (88.0, 88.0, 66.0, 88.0),
                (88.0, 88.0, 88.0, 66.0),
            ] {
                p.path(&[(seg.0, seg.1), (seg.2, seg.3)], false);
            }
        }
        "text.done" => {
            p.path(&[(18.0, 54.0), (40.0, 76.0), (84.0, 26.0)], false);
        }
        "text.cancel" => {
            crate::glyphs::close_x(
                p.painter,
                Rect::from_min_max(p.at(22.0, 22.0), p.at(78.0, 78.0)),
                p.color,
            );
        }
        "sheet.model" => {
            // A floor plan with one interior wall, not a generic drawing frame.
            p.path(
                &[
                    (8.0, 30.0),
                    (48.0, 30.0),
                    (48.0, 12.0),
                    (92.0, 12.0),
                    (92.0, 84.0),
                    (28.0, 84.0),
                    (28.0, 66.0),
                    (8.0, 66.0),
                ],
                true,
            );
            p.line((48.0, 50.0), (70.0, 50.0));
        }
        // A crossing window: dashes, because selection is provisional until
        // committed, and the gaps are what make a dashed box read at 16 px.
        "select" => {
            for (x0, y0, x1, y1) in [
                (18.0, 18.0, 42.0, 18.0),
                (58.0, 18.0, 82.0, 18.0),
                (18.0, 82.0, 42.0, 82.0),
                (58.0, 82.0, 82.0, 82.0),
                (18.0, 30.0, 18.0, 52.0),
                (18.0, 68.0, 18.0, 70.0),
                (82.0, 30.0, 82.0, 52.0),
                (82.0, 68.0, 82.0, 70.0),
            ] {
                p.line((x0, y0), (x1, y1));
            }
            p.dot((50.0, 50.0), 6.0);
        }
        _ => return false,
    }
    true
}
