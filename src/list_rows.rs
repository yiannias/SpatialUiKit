//! The shared list-row parts (SDB One Look, 2026-12-12): the framed row with
//! its name, state dot, and optional glyph, the lock and hide state buttons,
//! the Navigator's capsule and elbow helpers, and the in-place rename field.
//!
//! Every measure is in points and scales with the caller's `scale` (the
//! window zoom times Text Size). The row's look is fixed here; the caller
//! decides which rows are picked, muted, or given a button. A row never
//! starts a rename, sets a lock, or runs a command: it reports what the
//! pointer did, and the caller acts on it.
//!
//! The Navigator's own rows (`sdb_ui::panels::navigator_row`) and its rename
//! field still draw in SDB until the switch-over. The kit's
//! `style_list` has its own rename field in its own look; it is not changed.

use crate::icon_button::{self, IconButtonState};
use crate::tree_branches;
use crate::value_field::ValueField;
use egui::{Color32, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

/// A glyph painter: one of the [`crate::glyphs`] functions, or any `fn` with the same
/// shape. It fills the rect it is given.
pub type GlyphPainter = fn(&Painter, Rect, Color32);

/// Row height at 100%: 30 points (One Look).
pub const ROW_HEIGHT: f32 = 30.0;
/// The row frame's corner radius at 100%.
pub const ROW_RADIUS: f32 = 6.0;
/// The gap a row's name keeps from the right edge when nothing follows it.
pub const ROW_RIGHT_PAD: f32 = 8.0;
/// The state dot's radius, and its center's distance in from the right edge
/// when no button sits at the right.
pub const DOT_RADIUS: f32 = 3.0;
pub const DOT_FROM_RIGHT: f32 = 14.0;
/// The name's right end sits this far left of the state dot's center.
pub const DOT_NAME_GAP: f32 = 16.0;
/// Room kept right of a name for a note such as "3D only".
pub const NOTE_ROOM: f32 = 42.0;
/// The leading slot before a glyph, and the gap from the glyph to the name.
/// A row without a glyph starts its name at the right pad instead.
pub const GLYPH_LEFT: f32 = 18.0;
pub const GLYPH_SIDE: f32 = 15.0;
pub const GLYPH_GAP: f32 = 4.0;
/// A state button's click box, and the glyph drawn in it.
pub const STATE_BOX: f32 = 22.0;
pub const STATE_GLYPH: f32 = 21.0;
/// The ring drawn in an empty state button (no glyph yet).
pub const STATE_RING_RADIUS: f32 = 5.0;
/// Width of the branch's rounded corner (the elbow), unscaled, as in SDB.
const BRANCH_RADIUS: f32 = 5.0;

/// The one row height at `scale`: 30 points at 100%.
pub fn row_height(scale: f32) -> f32 {
    ROW_HEIGHT * scale
}

/// Single-line tree row height matching `interact_size.y` and scaled body text.
pub fn tree_row_height(ui: &Ui) -> f32 {
    ui.spacing()
        .interact_size
        .y
        .max(ui.text_style_height(&egui::TextStyle::Body) + 2.0 * ui.spacing().button_padding.y)
}

/// The width a name can take before it shrinks: the base size while it fits,
/// else scaled down to fit, never under 9 points.
pub fn fit_font_size(base_size: f32, measured_width: f32, available_width: f32) -> f32 {
    if measured_width <= available_width || measured_width <= 0.0 {
        base_size
    } else {
        (base_size * available_width / measured_width).max(9.0)
    }
}

/// The capsule around a tree node's row, from the toggle (or the row's left
/// edge) to `right` or the row's own right edge, whichever is further. It
/// wraps the whole row, one point above and below.
pub fn capsule_rect(row: Rect, toggle: Option<Rect>, right: f32) -> Rect {
    let left = toggle.map_or(row.left(), |t| t.left().min(row.left()));
    Rect::from_min_max(
        Pos2::new(left, row.top() - 1.0),
        Pos2::new(right.max(row.right()), row.bottom() + 1.0),
    )
}

/// The thin neutral capsule outline. A `root` gets the slightly stronger 1.3
/// point stroke; the stroke sits inside `rect`, so it never grows past the row.
pub fn paint_capsule(ui: &Ui, rect: Rect, root: bool) {
    let v = ui.visuals();
    let stroke = if root {
        Stroke::new(1.3, v.widgets.noninteractive.bg_stroke.color.gamma_multiply(1.6))
    } else {
        Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color.gamma_multiply(1.5))
    };
    ui.painter()
        .rect_stroke(rect, 7.0, stroke, StrokeKind::Inside);
}

/// A picked row's fill: plain gray, never the accent (One Look: "no green
/// fill or green outline"). The state dot marks the picked row.
pub fn picked_fill(ui: &Ui) -> Color32 {
    ui.visuals().widgets.hovered.weak_bg_fill
}

/// The state dot at `center`, in the caller's accent color.
pub fn paint_state_dot(ui: &Ui, center: Pos2, radius: f32, accent: Color32) {
    ui.painter().circle_filled(center, radius, accent);
}

/// Rounded elbow connectors from a parent's capsule to its children's: one
/// trunk leaves the parent's bottom edge and turns into each child's left
/// edge. `trunk_x` is the vertical line the elbows leave from, `kids` the child
/// capsules in row order. Does nothing when `kids` is empty. Each bend is
/// [`tree_branches::paint_elbow`], the same corner the other trees draw.
pub fn paint_branch(ui: &Ui, parent: Rect, trunk_x: f32, kids: &[Rect], stroke: Stroke) {
    let Some(last) = kids.last() else {
        return;
    };
    let painter = ui.painter();
    for kid in kids {
        let mid = kid.center().y;
        tree_branches::paint_elbow(painter, trunk_x, mid, kid.left(), BRANCH_RADIUS, stroke);
    }
    painter.line_segment(
        [
            Pos2::new(trunk_x, parent.bottom()),
            Pos2::new(trunk_x, last.center().y - BRANCH_RADIUS),
        ],
        stroke,
    );
}

/// The one frame around a row: a whole 1 line outline in the field border
/// color, radius 6. A picked row is plain gray; a hovered row takes the
/// same washed gray; any other row is the panel's fill.
pub fn paint_row_frame(ui: &Ui, rect: Rect, picked: bool, hovered: bool, scale: f32) {
    let fill = if picked {
        picked_fill(ui)
    } else if hovered {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        ui.visuals().panel_fill
    };
    let radius = egui::CornerRadius::same((ROW_RADIUS * scale).round() as u8);
    ui.painter().rect(
        rect,
        radius,
        fill,
        Stroke::new(1.0, crate::sketch::control_line(ui)),
        StrokeKind::Inside,
    );
}

/// One lock or hide button on a row: whether it takes clicks, and its glyph.
/// With no glyph it is an empty ring (the state is not set yet).
#[derive(Clone, Copy)]
pub struct StateCell {
    pub enabled: bool,
    pub glyph: Option<GlyphPainter>,
}

/// A state button: no chrome at rest, a wash on hover, the on-state tint and
/// frame when it has a glyph, and an empty ring when it has none. The glyph is
/// 21 points square and the ring 5 points out, both times `scale`. A disabled
/// button takes no click. The look comes from the kit's icon button.
#[allow(clippy::too_many_arguments)]
pub fn state_button(
    ui: &Ui,
    rect: Rect,
    id: egui::Id,
    enabled: bool,
    glyph: Option<GlyphPainter>,
    accent: Color32,
    faint: Color32,
    scale: f32,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, id, sense);
    if ui.is_rect_visible(rect) {
        let color = icon_button::paint_state(
            ui,
            rect,
            accent,
            IconButtonState {
                on: glyph.is_some(),
                enabled,
                hovered: response.hovered(),
            },
        );
        match glyph {
            Some(paint) => {
                let side = STATE_GLYPH * scale;
                paint(
                    ui.painter(),
                    Rect::from_center_size(rect.center(), Vec2::splat(side)),
                    color,
                );
            }
            None => {
                ui.painter().circle_stroke(
                    rect.center(),
                    STATE_RING_RADIUS * scale,
                    Stroke::new(1.0, faint),
                );
            }
        }
    }
    response
}

/// What one list row shows.
pub struct ListRow<'a> {
    /// The row's stable id; the buttons take `id.with("lock")` and
    /// `id.with("hide")`.
    pub id: egui::Id,
    pub name: &'a str,
    /// The leading glyph, or none.
    pub glyph: Option<GlyphPainter>,
    /// The picked row: the state dot at its right, and the picked fill.
    pub active: bool,
    /// A row that cannot be used: the name in weak text.
    pub muted: bool,
    /// A short note at the right, such as "3D only" (weak text, small).
    pub note: Option<&'a str>,
    /// The accent for the state dot and an on-state button.
    pub accent: Color32,
    /// The color of an empty state ring.
    pub faint: Color32,
    /// The zoom and Text Size scale: 1.0 at 100%.
    pub scale: f32,
    /// The trailing lock button, or none.
    pub lock: Option<StateCell>,
    /// The trailing hide button, or none. It sits right of the lock.
    pub hide: Option<StateCell>,
    /// Whether a right click on this row claims the dock card's menu, so the
    /// card does not open its own menu over the row's menu.
    pub card_menu: bool,
}

/// What a row did this frame. A click on a button is reported only in its
/// own flag: `clicked` is the row's body, never a button.
pub struct ListRowResponse {
    /// The row body's response: the caller hangs its menu and hover hint here.
    pub row: Response,
    /// The row body was clicked.
    pub clicked: bool,
    /// The pointer went down on the row body, or the row was clicked.
    pub pressed: bool,
    /// The lock button's response, when there is a lock.
    pub lock: Option<Response>,
    pub lock_clicked: bool,
    /// The hide button's response, when there is a hide.
    pub hide: Option<Response>,
    pub hide_clicked: bool,
}

/// Claims this frame's secondary click for the dock card when it lands in
/// `rect`, so the card's own menu does not open over the row's menu. Call it
/// from the card's body while it draws.
pub fn claim_card_menu(ui: &Ui, rect: Rect) {
    let ctx = ui.ctx();
    let hit = ctx.input(|input| {
        input.pointer.button_clicked(egui::PointerButton::Secondary)
            && input
                .pointer
                .latest_pos()
                .is_some_and(|pos| rect.contains(pos))
    });
    if hit {
        crate::dock_cards::shell::claim_secondary_click(ctx);
    }
}

/// Draws one row across the available width and reports what the pointer did.
///
/// Layout, left to right: the glyph (if any) in its leading slot, the name
/// (shrinking to fit), and at the right the note or the state dot. The lock
/// and hide buttons sit at the far right, lock then hide, with the dot just
/// left of them.
pub fn list_row(ui: &mut Ui, row: ListRow<'_>) -> ListRowResponse {
    let s = row.scale;
    let height = row_height(s);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let body = ui.interact(rect, row.id, Sense::click());
    let mid = rect.center().y;
    let inner_right = rect.right() - ROW_RIGHT_PAD * s;
    let box_side = STATE_BOX * s;

    // The trailing buttons, right to left: hide, then lock.
    let hide_rect = row.hide.map(|_| {
        Rect::from_center_size(Pos2::new(inner_right - box_side / 2.0, mid), Vec2::splat(box_side))
    });
    let lock_right = hide_rect.map_or(inner_right, |r| r.left());
    let lock_rect = row.lock.map(|_| {
        Rect::from_center_size(
            Pos2::new(lock_right - box_side / 2.0, mid),
            Vec2::splat(box_side),
        )
    });
    let buttons_left = lock_rect.or(hide_rect).map(|r| r.left());

    if ui.is_rect_visible(rect) {
        paint_row_frame(ui, rect, row.active, body.hovered(), s);
        let text_color = if row.muted {
            ui.visuals().weak_text_color()
        } else if row.active {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };
        let glyph_color = if row.active {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };

        // The dot sits left of the buttons when there are any, else at the right.
        let dot_x = row.active.then(|| {
            buttons_left.map_or(rect.right() - DOT_FROM_RIGHT * s, |l| l - ROW_RIGHT_PAD * s)
        });
        if let Some(x) = dot_x {
            paint_state_dot(ui, Pos2::new(x, mid), DOT_RADIUS * s, row.accent);
        }

        let mut text_right = match dot_x {
            Some(x) => x - DOT_NAME_GAP * s,
            None => buttons_left.map_or(inner_right, |l| l - ROW_RIGHT_PAD * s),
        };
        if row.note.is_some() {
            text_right = text_right.min(rect.right() - NOTE_ROOM * s);
        }

        let text_x = if let Some(paint) = row.glyph {
            let side = GLYPH_SIDE * s;
            let glyph_rect = Rect::from_min_size(
                Pos2::new(rect.left() + GLYPH_LEFT * s, mid - side / 2.0),
                Vec2::splat(side),
            );
            paint(ui.painter(), glyph_rect, glyph_color);
            rect.left() + (GLYPH_LEFT + GLYPH_SIDE + GLYPH_GAP) * s
        } else {
            rect.left() + ROW_RIGHT_PAD * s
        };

        let text_width = (text_right - text_x).max(12.0);
        let base_font = egui::TextStyle::Body.resolve(ui.style());
        let measured = ui
            .painter()
            .layout_no_wrap(row.name.to_owned(), base_font.clone(), text_color)
            .size()
            .x;
        let font = egui::FontId::new(
            fit_font_size(base_font.size, measured, text_width),
            base_font.family,
        );
        let text_rect = Rect::from_min_max(
            Pos2::new(text_x, rect.top()),
            Pos2::new(text_right, rect.bottom()),
        );
        ui.painter_at(text_rect).text(
            Pos2::new(text_x, mid),
            egui::Align2::LEFT_CENTER,
            row.name,
            font,
            text_color,
        );

        if let Some(note) = row.note {
            ui.painter().text(
                Pos2::new(rect.right() - ROW_RIGHT_PAD * s, mid),
                egui::Align2::RIGHT_CENTER,
                note,
                egui::TextStyle::Small.resolve(ui.style()),
                ui.visuals().weak_text_color(),
            );
        }
    }

    // Buttons after the body, so a click on a button reaches the button.
    let lock = row.lock.zip(lock_rect).map(|(cell, r)| {
        state_button(
            ui,
            r,
            row.id.with("lock"),
            cell.enabled,
            cell.glyph,
            row.accent,
            row.faint,
            s,
        )
    });
    let hide = row.hide.zip(hide_rect).map(|(cell, r)| {
        state_button(
            ui,
            r,
            row.id.with("hide"),
            cell.enabled,
            cell.glyph,
            row.accent,
            row.faint,
            s,
        )
    });
    if row.card_menu {
        claim_card_menu(ui, rect);
    }
    let lock_clicked = lock.as_ref().is_some_and(|r| r.clicked());
    let hide_clicked = hide.as_ref().is_some_and(|r| r.clicked());
    ListRowResponse {
        pressed: body.is_pointer_button_down_on() || body.clicked(),
        clicked: body.clicked(),
        row: body,
        lock,
        lock_clicked,
        hide,
        hide_clicked,
    }
}

/// What one frame of an inline rename did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenameOutcome {
    /// Still editing; nothing to apply yet.
    Editing,
    /// The field lost focus with this name (Enter, Tab, or a click away).
    Committed(String),
    /// Escape was pressed: the edit is discarded.
    Cancelled,
}

/// Draws `text` as the in-place rename field for one row.
///
/// `id` must be stable for the row being renamed, so the field keeps its
/// keyboard state across frames. `focus_pending` is set by whoever opens the
/// editor (or reopens it after a refusal); it is cleared once focus is asked
/// for, and the value field then selects the whole name. Enter, Tab, or a
/// click away commits, Escape cancels. Validation stays with the caller: a
/// committed name is handed back, and a refused one reopens the editor.
pub fn rename_field(
    ui: &mut Ui,
    id: egui::Id,
    text: &mut String,
    focus_pending: &mut bool,
    desired_width: f32,
) -> (RenameOutcome, Response) {
    let response = ui.add(
        ValueField::singleline(text).with(|edit| edit.id(id).desired_width(desired_width)),
    );
    if std::mem::take(focus_pending) {
        response.request_focus();
    }
    if response.lost_focus() {
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            return (RenameOutcome::Cancelled, response);
        }
        return (RenameOutcome::Committed(text.trim().to_string()), response);
    }
    (RenameOutcome::Editing, response)
}

#[cfg(test)]
mod tests;
