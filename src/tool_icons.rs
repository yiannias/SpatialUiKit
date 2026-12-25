//! Tool pictures copied from SDB's icon set (`crates/sdb_ui_shared/src/icons*.rs`):
//! the ribbon, Modify, file, edit and zoom commands, and the five Arc entry modes.
//!
//! Each key draws the same picture SDB shows for it. SDB tries its grid, ribbon
//! and settings pictures before its plain `icons.rs` arms, and this module keeps
//! that order, so a key with two pictures in SDB shows the same one here.
//!
//! Callers pass the rect and the ink colour. Nothing is painted for an unknown
//! key, and the call returns false so the caller can fall back to text.

mod edit;
mod grid;
mod pen;
mod ribbon;
#[cfg(test)]
mod tests;

use egui::{Color32, Rect};

/// Every key this module draws.
pub const KEYS: &[&str] = &[
    "file.new",
    "file.open",
    "file.save",
    "file.save_as",
    "line",
    "arc",
    "circle",
    "rectangle",
    "polyline",
    "ellipse",
    "spline",
    "move",
    "copy",
    "rotate",
    "mirror",
    "scale",
    "offset",
    "trim",
    "extend",
    "fillet",
    "stretch",
    "break",
    "array_rect",
    "group",
    "ungroup",
    "undo",
    "redo",
    "delete",
    "zoom_extents",
    "zoom_window",
    "sheet.model",
    "select",
    "text.done",
    "text.cancel",
    "sketch",
    "dot",
    "arc.three_point",
    "arc.start_center_end",
    "arc.center_start_end",
    "arc.start_end_angle",
    "arc.start_end_radius",
];

/// Draws the picture for `key` into `rect`, in `color`. Returns false, and draws
/// nothing, for a key this module does not know.
pub fn draw(painter: &egui::Painter, rect: Rect, key: &str, color: Color32) -> bool {
    let p = pen::Pen::new(painter, rect, color);
    grid::draw(&p, key) || ribbon::draw(&p, key) || edit::draw(&p, key)
}
