//! The List and Thumbnails drawing of a style list inside a manager window
//! ([`crate::manager_window::ManagerBody::style_list`]). Rename, F2, the menu
//! and the events are the shared code in the parent module; this file only
//! draws. Every length is a window measure times the window's scale, once.

use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2,
};

use super::{rename_field, wide_tiles::WideTiles, FieldLook, ListEditor};
use crate::manager_window::{self, NameStyle, LIST_ROW, LIST_TEXT};
use crate::property_rows::text_width;
use crate::sketch::{
    colors, control_line, field_fill, style_list_thumbnail_cell, truncate_middle,
    StyleListResponse, StyleListRow,
};
use crate::tooltips::ResponseTooltipExt as _;

/// Where a window's list is drawn: the room its rows fill, the scroll area's id,
/// and the window's scale.
pub(crate) struct Space {
    pub(crate) scale: f32,
    pub(crate) room: Rect,
    pub(crate) scroll: Id,
}

/// The "Set Current" state of a list in a window ([`super::StyleList::current_style`]).
pub(crate) struct Marks {
    /// The current row, if one is.
    pub(crate) current: Option<usize>,
    /// The row whose pill was pressed this frame.
    pub(crate) pressed: Option<usize>,
    /// Which rows are named entries (placeholders are not).
    pub(crate) named: Vec<bool>,
}

impl Marks {
    /// Whether row `index` can be made current.
    fn has(&self, index: usize) -> bool {
        self.named.get(index).copied().unwrap_or(false)
    }
}

/// Whether the pointer or the keyboard is on a row: its pill shows. The row
/// gave up the focus on the last frame, so the pill is drawn this frame too
/// and Tab from the row lands on it (egui only moves to what is drawn).
fn pill_wanted(ui: &Ui, area: Rect, row: &egui::Response, pill: Id) -> bool {
    let had_key = pill.with("row_had_focus");
    let had = ui.data(|d| d.get_temp::<bool>(had_key)).unwrap_or(false);
    let now = row.has_focus();
    ui.data_mut(|d| d.insert_temp(had_key, now));
    ui.is_enabled()
        && (ui.rect_contains_pointer(area) || now || had || ui.memory(|m| m.has_focus(pill)))
}

/// The height of a row with a wide sample.
const SAMPLE_ROW: f32 = 32.0;
/// The sample's inset from the row's top and bottom, and from its right edge.
const SAMPLE_INSET_Y: f32 = 4.0;
const SAMPLE_INSET_RIGHT: f32 = 8.0;
/// Where the sample starts, as a share of the row's width. A share, not a
/// fixed x, so a wider list ([`crate::manager_window::ManagerWindow::list_width`])
/// gives the name and the sample the extra width together.
const SAMPLE_START: f32 = 0.52;
/// A row's text inset. Rows touch: their pitch is the row's height.
const PAD: f32 = 8.0;
/// The gap between two rows of tiles.
const TILE_GAP: f32 = 2.0;
/// A tile's rename field, in from the cell's sides, and any rename field's height.
/// In a row the field starts at the row's edge, so its text stays where the name was.
const FIELD_EDGE: f32 = 2.0;
const FIELD_HEIGHT: f32 = 22.0;
/// The rename field's and a row's corner radius.
const RADIUS: f32 = 5.0;
/// A tile's square, its cell's width, and the gaps that frame the square and name.
const TILE_SQUARE: f32 = 80.0;
const TILE_CELL: f32 = 104.0;
const TILE_TOP: f32 = 8.0;
const TILE_TO_NAME: f32 = 6.0;
const TILE_BOTTOM: f32 = 8.0;
const TILE_TEXT: f32 = super::wide_tiles::CAPTION_SIZE;
/// A tile square's corner radius, and the picked tile's outline.
const TILE_RADIUS: f32 = 6.0;
const TILE_PICKED: f32 = 3.0;
/// How far a tile's pill or tag sits above the square's bottom edge.
const TILE_PILL_UP: f32 = 6.0;

/// Where a row's name is cut: the sample's left edge less a gap, or the row's
/// right padding.
fn name_right(rect: Rect, samples: bool, scale: f32) -> f32 {
    if samples {
        sample_area(rect, scale).left() - PAD * scale
    } else {
        rect.right() - PAD * scale
    }
}

/// The wide sample of a row.
fn sample_area(rect: Rect, scale: f32) -> Rect {
    Rect::from_min_max(
        Pos2::new(
            rect.left() + rect.width() * SAMPLE_START,
            rect.top() + SAMPLE_INSET_Y * scale,
        ),
        Pos2::new(
            rect.right() - SAMPLE_INSET_RIGHT * scale,
            rect.bottom() - SAMPLE_INSET_Y * scale,
        ),
    )
}

/// The strong text colour of the theme, or the built-in Light theme's.
fn strong_ink(ui: &Ui) -> Color32 {
    crate::interface_tokens::theme_colors(ui)
        .map_or_else(|| ui.visuals().strong_text_color(), |c| c.text_strong)
}

/// The rename field's look in a window: `text` size, the field fill, a 1 point
/// strong outline and the list's corner radius.
fn field_look(ui: &Ui, scale: f32, text: f32) -> FieldLook {
    FieldLook {
        font: FontId::proportional(text * scale),
        fill: field_fill(ui),
        outline: Stroke::new(1.0, strong_ink(ui)),
        radius: CornerRadius::same((RADIUS * scale).round().clamp(0.0, 255.0) as u8),
        inset: PAD * scale,
        ink: strong_ink(ui),
    }
}

/// A child of `ui` that draws only inside `area`, so a host's thumbnail never
/// runs over the next one.
fn clipped(ui: &mut Ui, area: Rect) -> Ui {
    let mut child = ui.new_child(UiBuilder::new().max_rect(area));
    child.set_clip_rect(area.intersect(ui.clip_rect()));
    child
}

/// Records a visible row in `out.shown`, the first and last row shown.
fn note_visible(out: &mut StyleListResponse, index: usize) {
    out.shown = Some(match out.shown {
        Some((first, _)) => (first.min(index), index),
        None => (index, index),
    });
}

/// The rows of a list in a window: one row each, the picked one on the gray
/// fill, its name cut in the middle with the full name as a hover hint. With
/// `samples`, each row is 32 tall and its thumbnail is drawn at its right.
pub(super) fn rows(
    ui: &mut Ui,
    space: &Space,
    rows: &[StyleListRow<'_>],
    selected: Option<usize>,
    samples: bool,
    editor: Option<ListEditor<'_>>,
    out: &mut StyleListResponse,
    marks: Option<&mut Marks>,
) {
    let s = space.scale;
    ui.scope_builder(UiBuilder::new().max_rect(space.room), |ui| {
        manager_window::scroll_in(ui, space.scroll, space.room, s, |ui| {
            rows_inline(ui, s, rows, selected, samples, editor, out, marks);
        });
    });
}

pub(super) fn rows_inline(
    ui: &mut Ui,
    s: f32,
    rows: &[StyleListRow<'_>],
    selected: Option<usize>,
    samples: bool,
    editor: Option<ListEditor<'_>>,
    out: &mut StyleListResponse,
    mut marks: Option<&mut Marks>,
) {
    let font = FontId::proportional(LIST_TEXT * s);
    let pill_w = manager_window::pill_width(ui, s);
    let ink = ui.visuals().text_color();
    let current_w = text_width(ui, "Current", &FontId::proportional(12.0 * s), ink);
    let mut editor = editor;
    let mut found = false;
    ui.spacing_mut().item_spacing.y = 0.0;
    let row_h = (if samples { SAMPLE_ROW } else { LIST_ROW }) * s;
    for (index, row) in rows.iter().enumerate() {
        let editing = !found
            && editor
                .as_ref()
                .is_some_and(|e| (e.is_edited)(index, &e.edit.original));
        let picked = selected == Some(index) || editing;
        let (rect, response) = manager_window::allocate_row(ui, row_h, row.name, picked);
        crate::style_list::reveal(ui, index, rect);
        let visible = ui.is_rect_visible(rect);
        if visible {
            note_visible(out, index);
        }
        // A row scrolled out of view costs nothing, unless its editor is open.
        if !visible && !editing {
            continue;
        }
        let right = name_right(rect, samples, s);
        let marked = marks.as_deref().filter(|m| m.has(index));
        let is_current = marked.is_some_and(|m| m.current == Some(index));
        // Only the current row (room for its word) and the row that shows
        // the pill keep room on the right; every other name has the row.
        let pill_id = response.id.with("set_current");
        let show_pill = !editing
            && marked.is_some()
            && !is_current
            && pill_wanted(ui, rect, &response, pill_id);
        let name_limit = if is_current {
            right - current_w - PAD * s
        } else {
            right
        };
        if editing {
            found = true;
            let e = editor.as_mut().expect("this row is being edited");
            manager_window::paint_row(
                ui,
                rect,
                &response,
                "",
                "",
                true,
                0.0,
                0.0,
                &[],
                NameStyle::default(),
                |_, _| {},
            );
            let field = Rect::from_min_max(
                Pos2::new(rect.left(), rect.center().y - FIELD_HEIGHT * s / 2.0),
                Pos2::new(right, rect.center().y + FIELD_HEIGHT * s / 2.0),
            );
            let look = field_look(ui, s, LIST_TEXT);
            *e.result = rename_field(ui, &look, field, e.key, e.edit, false);
            if let Some(error) = &e.edit.error {
                *e.message = Some((field, error.clone()));
            }
            continue;
        }
        let sample = samples.then(|| sample_area(rect, s));
        let text_left = rect.left() + PAD * s;
        // An unsaved row's dot sits after its name, so the name leaves
        // it room: short of the pill and of the "Current" word alike.
        let dot_room = if row.unsaved {
            super::DOT_ROOM * s
        } else {
            0.0
        };
        let shown = truncate_middle(ui, row.name, &font, name_limit - dot_room - text_left);
        // The pill takes the right end of the name, which is cut
        // shorter there; the rest of it stays where it was.
        let pill_left = manager_window::pill_rect(rect, s, pill_w).left() - PAD * s;
        let name_w = text_width(ui, &shown, &font, ink);
        let trimmed = show_pill && text_left + name_w > pill_left - dot_room;
        let cut = shown != row.name || trimmed;
        // The pill cuts the name paint_row shows, so the dot follows
        // the name as painted, not the longer string above.
        let painted_w = if show_pill {
            name_w.min((pill_left - dot_room - text_left).max(0.0))
        } else {
            name_w
        };
        let dot_center = row
            .unsaved
            .then(|| Pos2::new(text_left + painted_w + super::DOT_GAP * s, rect.center().y));
        let over_dot = dot_center.is_some_and(|c| {
            ui.rect_contains_pointer(Rect::from_center_size(c, Vec2::splat(super::DOT_SLOT * s)))
        });
        let response = if cut && !over_dot {
            response.hover_hint(row.name)
        } else {
            response
        };
        let name = NameStyle {
            italic: row.italic,
            right_limit: Some(if show_pill { pill_left } else { right } - dot_room),
        };
        manager_window::paint_row(
            ui,
            rect,
            &response,
            &shown,
            if is_current { "Current" } else { "" },
            selected == Some(index),
            0.0,
            0.0,
            &[],
            name,
            |_, _| {},
        );
        if let Some(center) = dot_center {
            super::paint_unsaved_dot(ui, index, center, super::DOT_SLOT * s);
        }
        if let (Some(area), Some(paint)) = (sample, &row.thumbnail) {
            paint(&clipped(ui, area), area);
        }
        if show_pill {
            let pill = manager_window::pill_rect(rect, s, pill_w);
            if manager_window::set_current_pill(ui, pill, pill_id, s) {
                if let Some(m) = marks.as_deref_mut() {
                    m.pressed = Some(index);
                }
            }
        }
        if response.clicked() {
            out.clicked = Some(index);
        }
        if response.double_clicked() {
            out.double_clicked = Some(index);
        }
        if response.secondary_clicked() {
            out.secondary_clicked = Some(index);
        }
    }
}

/// The "Set Current" pill of a tile, centred over the bottom of its `square`
/// (never wider than the square).
fn tile_pill(ui: &Ui, square: Rect, s: f32) -> Rect {
    let w = manager_window::pill_width(ui, s).min(square.width());
    let h = manager_window::PILL_HEIGHT * s;
    Rect::from_center_size(
        Pos2::new(
            square.center().x,
            square.bottom() - TILE_PILL_UP * s - h / 2.0,
        ),
        Vec2::new(w, h),
    )
}

/// The "Current" tag of the current tile: the pill's place and shape, outlined,
/// with the muted word, on the window's fill so it reads over any thumbnail.
fn current_tag(ui: &Ui, square: Rect, s: f32) {
    let tag = tile_pill(ui, square, s);
    let painter = ui.painter();
    painter.rect_filled(tag, tag.height() / 2.0, ui.visuals().window_fill);
    painter.rect_stroke(
        tag,
        tag.height() / 2.0,
        Stroke::new(1.0, control_line(ui)),
        StrokeKind::Inside,
    );
    painter.text(
        tag.center(),
        Align2::CENTER_CENTER,
        "Current",
        FontId::proportional(12.0 * s),
        manager_window::muted_ink(ui),
    );
}

/// The thumbnails of a list in a window: square tiles with the name under each,
/// centred in rows. A tile is 104 wide with an 80 square, and both shrink to the
/// room when it is narrower; there is always one per row.
pub(super) fn tiles(
    ui: &mut Ui,
    space: &Space,
    rows: &[StyleListRow<'_>],
    selected: Option<usize>,
    editor: Option<ListEditor<'_>>,
    out: &mut StyleListResponse,
    marks: Option<&mut Marks>,
) {
    let s = space.scale;
    ui.scope_builder(UiBuilder::new().max_rect(space.room), |ui| {
        manager_window::scroll_in(ui, space.scroll, space.room, s, |ui| {
            tiles_inline(ui, s, rows, selected, editor, out, marks, None);
        });
    });
}

pub(super) fn tiles_inline(
    ui: &mut Ui,
    s: f32,
    rows: &[StyleListRow<'_>],
    selected: Option<usize>,
    editor: Option<ListEditor<'_>>,
    out: &mut StyleListResponse,
    mut marks: Option<&mut Marks>,
    tile_height: Option<f32>,
) {
    let name_font = FontId::proportional(TILE_TEXT * s);
    let mut editor = editor;
    let mut found = false;
    ui.spacing_mut().item_spacing.y = if tile_height.is_some() {
        0.0
    } else {
        TILE_GAP * s
    };
    let width = ui.available_width();
    let wide = tile_height.map(|height| WideTiles::new(ui, s, height));
    let cell_w = (TILE_CELL * s).min(width).max(1.0);
    let side = (TILE_SQUARE * s).min(cell_w);
    let line = wide.as_ref().map_or_else(
        || ui.ctx().fonts_mut(|f| f.row_height(&name_font)),
        WideTiles::line_height,
    );
    let cell_h = TILE_TOP * s + side + TILE_TO_NAME * s + line + TILE_BOTTOM * s;
    let per_row = wide.as_ref().map_or(
        ((width / cell_w).floor() as usize).max(1),
        WideTiles::columns,
    );
    for chunk_start in (0..rows.len()).step_by(per_row) {
        let count = (rows.len() - chunk_start).min(per_row);
        let band = if let Some(wide) = &wide {
            wide.allocate_row(ui)
        } else {
            ui.allocate_exact_size(Vec2::new(width, cell_h), Sense::hover())
                .0
        };
        for (offset, row) in rows[chunk_start..].iter().take(count).enumerate() {
            let index = chunk_start + offset;
            let cell = wide.as_ref().map_or_else(
                || style_list_thumbnail_cell(band, Vec2::new(cell_w, cell_h), offset, count),
                |wide| wide.cell_rect(band, offset),
            );
            crate::style_list::reveal(ui, index, cell);
            let editing = !found
                && editor
                    .as_ref()
                    .is_some_and(|e| (e.is_edited)(index, &e.edit.original));
            let visible = ui.is_rect_visible(cell);
            if visible {
                note_visible(out, index);
            }
            if !visible && !editing {
                continue;
            }
            let sample = wide.as_ref().map_or_else(
                || {
                    Rect::from_center_size(
                        Pos2::new(cell.center().x, cell.top() + TILE_TOP * s + side / 2.0),
                        Vec2::splat(side),
                    )
                },
                |wide| wide.picture_rect(cell),
            );
            let response = ui.interact(
                cell,
                ui.scope_id().with(("style_thumb", index)),
                Sense::click(),
            );
            let picked = selected == Some(index) || editing;
            let name_top = if let Some(wide) = &wide {
                wide.paint_picture(ui, cell, picked || response.hovered(), |ui, rect| {
                    if let Some(paint) = &row.thumbnail {
                        paint(ui, rect);
                    }
                });
                wide.caption_start(cell).y
            } else {
                if let Some(paint) = &row.thumbnail {
                    ui.painter().rect_filled(
                        sample,
                        TILE_RADIUS * s,
                        manager_window::well_fill(ui),
                    );
                    paint(&clipped(ui, sample), sample);
                }
                let outline = if picked {
                    Stroke::new(TILE_PICKED * s, colors(ui).primary)
                } else if response.hovered() {
                    Stroke::new(1.0, strong_ink(ui))
                } else {
                    Stroke::new(1.0, control_line(ui))
                };
                ui.painter()
                    .rect_stroke(sample, TILE_RADIUS * s, outline, StrokeKind::Inside);
                sample.bottom() + TILE_TO_NAME * s
            };
            if editing {
                found = true;
                let e = editor.as_mut().expect("this tile is being edited");
                let mid = name_top + line / 2.0;
                let field = Rect::from_min_size(
                    Pos2::new(cell.left() + FIELD_EDGE * s, mid - FIELD_HEIGHT * s / 2.0),
                    Vec2::new(
                        (cell.width() - 2.0 * FIELD_EDGE * s).max(1.0),
                        FIELD_HEIGHT * s,
                    ),
                );
                let mut look = field_look(ui, s, TILE_TEXT);
                if let Some(wide) = &wide {
                    look.inset = (wide.caption_start(cell).x - field.left()).max(0.0);
                }
                *e.result = rename_field(ui, &look, field, e.key, e.edit, wide.is_none());
                if let Some(error) = &e.edit.error {
                    *e.message = Some((field, error.clone()));
                }
                continue;
            }
            if marks.as_deref().is_some_and(|m| m.has(index)) {
                let is_current = marks.as_deref().is_some_and(|m| m.current == Some(index));
                let pill_id = response.id.with("set_current");
                if is_current {
                    current_tag(ui, sample, s);
                } else if pill_wanted(ui, cell, &response, pill_id) {
                    let pill = tile_pill(ui, sample, s);
                    if manager_window::set_current_pill(ui, pill, pill_id, s) {
                        if let Some(m) = marks.as_deref_mut() {
                            m.pressed = Some(index);
                        }
                    }
                }
            }
            let dot_room = if row.unsaved {
                super::DOT_ROOM * s
            } else {
                0.0
            };
            let caption_end = if let Some(wide) = &wide {
                wide.paint_caption(ui, cell, row.name, dot_room)
            } else {
                let shown = truncate_middle(ui, row.name, &name_font, cell_w - 4.0 * s - dot_room);
                let name_w = text_width(ui, &shown, &name_font, ui.visuals().text_color());
                let painted = ui.painter().text(
                    Pos2::new(cell.center().x, name_top),
                    Align2::CENTER_TOP,
                    shown,
                    name_font.clone(),
                    manager_window::muted_ink(ui),
                );
                Some(Pos2::new(
                    cell.center().x + name_w / 2.0,
                    painted.center().y,
                ))
            };
            let over_dot = row.unsaved
                && caption_end.is_some_and(|end| {
                    let center = end + Vec2::new(super::DOT_GAP * s, 0.0);
                    super::paint_unsaved_dot(ui, index, center, super::DOT_SLOT * s).hovered()
                });
            let response = if over_dot {
                response
            } else {
                response.hover_hint(row.name)
            };
            if response.clicked() {
                out.clicked = Some(index);
            }
            if response.double_clicked() {
                out.double_clicked = Some(index);
            }
            if response.secondary_clicked() {
                out.secondary_clicked = Some(index);
            }
        }
    }
}

#[cfg(test)]
mod tests;
