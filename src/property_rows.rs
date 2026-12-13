//! Rows of a properties panel: a mark column, a label column, and a control
//! column that runs to the right edge. Sizes are points at 100% text, times
//! the text scale (see the Measures table in the Properties study sheet).

use egui::{
    Align, Color32, FontId, Id, Key, Layout, Modifiers, Pos2, Rect, Sense, Shape, Ui, UiBuilder,
    Vec2,
};

use crate::folding_group::{self, ARROW_SIDE, BRANCH_RADIUS, TITLE_SIZE};
use crate::glyphs::{self, Dir};
use crate::tooltips::ResponseTooltipExt;
use crate::{form, settings, spacing, text_centre, theme, tree_branches};

const ROW_HEIGHT: f32 = 30.0;
const TWO_LINE_HEIGHT: f32 = 40.0;
const LINE_GAP: f32 = 15.0;
const MARK_X: f32 = 6.0;
const LABEL_X: f32 = 23.0;
const NESTED_LABEL_X: f32 = 39.0;
const TRUNK_X: f32 = 27.0;
const BRANCH_END_GAP: f32 = 4.0;
const LABEL_TO_CONTROL: f32 = 8.0;
const CONTROL_SHARE: f32 = 0.43;
const CONTROL_MIN: f32 = 108.0;
/// What a row keeps above and below its control, together.
const CONTROL_ROOM: f32 = 8.0;
const HEADING_GAP: f32 = 6.0;
const MAX_LABEL_LINES: usize = 2;

/// The x positions of one panel's columns, in points from the contents' left
/// edge at 100% text. The control column starts at 43% of the width, never
/// under 108 points, and never past the right edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropertyColumns {
    pub left: f32,
    /// Centre of the mark column.
    pub mark: f32,
    pub label: f32,
    pub nested_label: f32,
    pub control: f32,
    pub right: f32,
}

impl PropertyColumns {
    /// The columns for the space `ui` has left before its contents wrap.
    pub fn for_ui(ui: &Ui) -> Self {
        let s = theme::current_text_scale(ui);
        let left = ui.available_rect_before_wrap().left();
        let width = ui.available_width();
        let right = left + width;
        let control = (left + (CONTROL_SHARE * width).max(CONTROL_MIN * s)).min(right);
        Self {
            left,
            mark: left + MARK_X * s,
            label: left + LABEL_X * s,
            nested_label: left + NESTED_LABEL_X * s,
            control,
            right,
        }
    }
}

/// What the mark in front of a row says about its value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropertyMark<'a> {
    /// No mark: the value follows the category or style.
    None,
    /// A dot while the value is set here, the reset arrow while the pointer
    /// is on the row. `reset_to` names the default in the hint.
    Set { reset_to: Option<&'a str> },
    /// A still dot, with no click: the value is set but can't be changed now.
    Locked,
}

/// One row: a label, a mark, and a control drawn by the caller.
#[derive(Clone, Copy, Debug)]
pub struct PropertyRow<'a> {
    label: &'a str,
    mark: PropertyMark<'a>,
    nested: bool,
    at_edge: bool,
    hint: Option<&'a str>,
}

/// What a drawn row reports back.
pub struct PropertyRowOutput<R> {
    /// What the control's closure returned.
    pub inner: R,
    /// The mark was clicked this frame.
    pub reset: bool,
    /// The whole row.
    pub row: Rect,
    /// The control's rectangle: the control column, 22 points tall.
    pub control: Rect,
}

impl<'a> PropertyRow<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            mark: PropertyMark::None,
            nested: false,
            at_edge: false,
            hint: None,
        }
    }

    pub fn mark(mut self, mark: PropertyMark<'a>) -> Self {
        self.mark = mark;
        self
    }

    /// A row under another, with its label at the nested indent.
    pub fn nested(mut self, nested: bool) -> Self {
        self.nested = nested;
        self
    }

    /// A row outside a foldable group (Category, ID): its label starts at the
    /// panel's left edge, not in the indented label column. The control stays
    /// in the control column.
    pub fn label_at_edge(mut self, at_edge: bool) -> Self {
        self.at_edge = at_edge;
        self
    }

    /// A hover hint on the label.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Draws the row and runs `add` in the control column.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> PropertyRowOutput<R> {
        let s = theme::current_text_scale(ui);
        let cols = PropertyColumns::for_ui(ui);
        let font = spacing::row_text_font(ui);
        let colour = label_colour(ui, self.label);
        let label_x = if self.at_edge {
            cols.left
        } else if self.nested {
            cols.nested_label
        } else {
            cols.label
        };
        let room = (cols.control - LABEL_TO_CONTROL * s - label_x).max(0.0);
        let (lines, cut) = wrap_label(ui, self.label, room, &font, colour);
        let two_lines = lines.len() > 1;
        let block_h = if two_lines {
            TWO_LINE_HEIGHT * s
        } else {
            ROW_HEIGHT * s
        };

        // A control taller than its 22 points is remembered, so the row
        // grows to fit it from the first frame on (see the discard below).
        let standard_control = spacing::row_control_height(ui, &font);
        let memory_id = ui.scope_id().with(("property_control_height", self.label));
        let remembered = ui.data(|d| d.get_temp::<f32>(memory_id)).unwrap_or(0.0);
        let control_h = standard_control.max(remembered);
        // The room 22 points has above and below in a row of 30.
        let row_h = block_h.max(control_h + CONTROL_ROOM * s);

        // The row is one allocation with no gap after it: the host's item
        // spacing must not add to the 30 points.
        let width = ui.available_width();
        let gap = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        let (row, _) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::hover());
        ui.spacing_mut().item_spacing.y = gap;

        let centre_y = row.center().y;
        let control_rect = Rect::from_min_max(
            Pos2::new(cols.control, centre_y - control_h / 2.0),
            Pos2::new(cols.right, centre_y + control_h / 2.0),
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(control_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let inner = add(&mut child);
        let needed = standard_control.max(child.min_rect().height());
        if (needed - control_h).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(memory_id, needed));
            ui.ctx()
                .request_discard("property row control height changed");
        }

        let mark_centre = Pos2::new(cols.mark, centre_y);
        let id = ui.scope_id().with(("property_mark", self.label));
        let reset = draw_mark(ui, self.mark, id, mark_centre, mark_centre, row);

        // A one-line label sits by its lowercase middle, like the control
        // beside it; a two-line label is centred on the row's centre line.
        let mids: Vec<f32> = if two_lines {
            vec![centre_y - LINE_GAP * s / 2.0, centre_y + LINE_GAP * s / 2.0]
        } else {
            vec![centre_y]
        };
        for (line, mid) in lines.iter().zip(mids) {
            let galley = ui
                .painter()
                .layout_no_wrap(line.clone(), font.clone(), colour);
            let top = text_centre::line_top_for_lowercase_middle(ui, &font, mid);
            ui.painter().galley(Pos2::new(label_x, top), galley, colour);
        }

        let label_rect = Rect::from_min_max(
            Pos2::new(label_x, centre_y - block_h / 2.0),
            Pos2::new(label_x + room, centre_y + block_h / 2.0),
        );
        let label_id = ui.scope_id().with(("property_label", self.label));
        let label_response = ui.interact(label_rect, label_id, Sense::hover());
        let hint = if cut { Some(self.label) } else { self.hint };
        if let Some(hint) = hint {
            label_response.hover_hint(hint);
        }

        PropertyRowOutput {
            inner,
            reset,
            row,
            control: control_rect,
        }
    }
}

/// Draws a row's mark: the one rule for Properties rows and manager setting
/// rows. A set value shows the dot, which becomes the reset arrow while the
/// pointer is on `row`; a locked one a still dot. Returns whether the mark was
/// clicked (the value should go back to its default).
pub(crate) fn draw_mark(
    ui: &mut Ui,
    mark: PropertyMark<'_>,
    id: Id,
    centre: Pos2,
    arrow_centre: Pos2,
    row: Rect,
) -> bool {
    match mark {
        PropertyMark::None => false,
        PropertyMark::Set { reset_to } => {
            settings::changed_mark_with_arrow_at(ui, id, centre, arrow_centre, row, reset_to)
                .clicked()
        }
        PropertyMark::Locked => {
            settings::paint_changed_dot(ui, centre);
            false
        }
    }
}

/// The label's colour: the one [`form::label_job`] gives form labels.
pub(crate) fn label_colour(ui: &Ui, label: &str) -> Color32 {
    let job = form::label_job(ui, label, &form::FormMetrics::for_ui(ui));
    job.sections
        .first()
        .map_or_else(|| ui.visuals().text_color(), |s| s.format.color)
}

pub(crate) fn text_width(ui: &Ui, text: &str, font: &FontId, colour: Color32) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font.clone(), colour)
        .size()
        .x
}

/// Cuts `text` with an ellipsis so it fits in `room`.
pub(crate) fn ellipsize(ui: &Ui, text: &str, room: f32, font: &FontId, colour: Color32) -> String {
    if text_width(ui, text, font, colour) <= room {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    for keep in (0..chars.len()).rev() {
        let candidate: String = chars[..keep].iter().chain(['…'].iter()).collect();
        if text_width(ui, &candidate, font, colour) <= room {
            return candidate;
        }
    }
    "…".to_owned()
}

/// Wraps a label at spaces into at most two lines. A word too long for a line
/// is cut with an ellipsis. Returns the lines and whether any text was cut.
fn wrap_label(
    ui: &Ui,
    text: &str,
    room: f32,
    font: &FontId,
    colour: Color32,
) -> (Vec<String>, bool) {
    if text_width(ui, text, font, colour) <= room {
        return (vec![text.to_owned()], false);
    }
    let mut cut = false;
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let joined = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if text_width(ui, &joined, font, colour) <= room {
            current = joined;
            continue;
        }
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        if text_width(ui, word, font, colour) <= room {
            current = word.to_owned();
        } else {
            cut = true;
            lines.push(ellipsize(ui, word, room, font, colour));
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.len() > MAX_LABEL_LINES {
        let rest = lines[1..].join(" ");
        lines.truncate(MAX_LABEL_LINES);
        lines[1] = ellipsize(ui, &rest, room, font, colour);
        cut = true;
    }
    (lines, cut)
}

/// The rows under one parent, drawn by [`nested_rows`].
#[derive(Default)]
pub struct NestedRows {
    /// Where each row's branch ends: x just before its label, and its centre y.
    ends: Vec<Pos2>,
}

impl NestedRows {
    /// Draws a nested row. Its branch joins the trunk when there are two or
    /// more rows in the block.
    pub fn row<R>(
        &mut self,
        ui: &mut Ui,
        row: PropertyRow,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> PropertyRowOutput<R> {
        let s = theme::current_text_scale(ui);
        let end_x = PropertyColumns::for_ui(ui).nested_label - BRANCH_END_GAP * s;
        let out = row.nested(true).show(ui, add);
        self.ends.push(Pos2::new(end_x, out.row.center().y));
        out
    }
}

/// Draws nested rows under the row just drawn. The trunk starts just under
/// that row's label, and each nested row hangs from it on a rounded branch.
/// A single nested row gets no branch.
pub fn nested_rows<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui, &mut NestedRows) -> R) -> R {
    let s = theme::current_text_scale(ui);
    let trunk_top = ui.cursor().top() - 6.0 * s;
    let trunk_x = PropertyColumns::for_ui(ui).left + TRUNK_X * s;
    // The branches are painted after the rows, into a slot reserved first.
    let slot = ui.painter().add(Shape::Noop);
    let mut rows = NestedRows::default();
    let out = add(ui, &mut rows);
    let shapes = branch_shapes(ui, Pos2::new(trunk_x, trunk_top), &rows.ends, s);
    ui.painter().set(slot, Shape::Vec(shapes));
    out
}

fn branch_shapes(ui: &Ui, trunk: Pos2, ends: &[Pos2], s: f32) -> Vec<Shape> {
    let Some(last) = ends.last().filter(|_| ends.len() >= 2) else {
        return Vec::new();
    };
    let stroke = folding_group::branch_stroke(ui);
    let radius = BRANCH_RADIUS * s;
    let x = trunk.x;
    let bottom = (last.y - radius).max(trunk.y);
    let mut shapes = vec![Shape::line_segment([trunk, Pos2::new(x, bottom)], stroke)];
    for end in ends {
        shapes.push(Shape::line(
            tree_branches::elbow_points(x, end.y, end.x, radius),
            stroke,
        ));
    }
    shapes
}

/// A group heading: a fold arrow at the mark column and a bold title at the
/// label column, 6 points of space above a 30 point row. Click, Enter or
/// Space toggles it. Returns whether it is open.
pub fn property_heading(ui: &mut Ui, id: Id, title: &str, default_open: bool) -> bool {
    let s = theme::current_text_scale(ui);
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(default_open);
    ui.add_space(HEADING_GAP * s);
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    let (row, _) = ui.allocate_exact_size(Vec2::new(width, ROW_HEIGHT * s), Sense::hover());
    ui.spacing_mut().item_spacing.y = gap;

    let response = ui.interact(row, id, Sense::click());
    let state = open;
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), state, title)
    });
    let mut toggled = response.clicked();
    if response.has_focus() {
        let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let space = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space));
        toggled |= enter || space;
    }
    if toggled {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
        ui.ctx().request_repaint();
    }

    let arrow = Rect::from_center_size(
        Pos2::new(row.left() + MARK_X * s, row.center().y),
        Vec2::splat(ARROW_SIDE * s),
    );
    let weak = ui.visuals().weak_text_color();
    let dir = if open { Dir::Down } else { Dir::Right };
    glyphs::chevron(ui.painter(), arrow.shrink(4.0 * s), dir, weak);
    if response.has_focus() {
        let ring = ui.visuals().selection.stroke;
        ui.painter()
            .rect_stroke(arrow, 4.0 * s, ring, egui::StrokeKind::Inside);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let strong = crate::interface_tokens::theme_colors(ui)
        .map_or_else(|| ui.visuals().strong_text_color(), |c| c.text_strong);
    // Centred by the lowercase middle, like every label and field.
    let title_font = FontId::proportional(TITLE_SIZE * s);
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_owned(), title_font.clone(), strong);
    let top = text_centre::line_top_for_lowercase_middle(ui, &title_font, row.center().y);
    ui.painter()
        .galley(Pos2::new(row.left() + LABEL_X * s, top), galley, strong);
    open
}

mod tiles;
pub use tiles::{property_tiles, PropertyTile, PropertyTileOutput, PropertyTiles, TWO_COLUMN_MIN};

#[cfg(test)]
mod slip_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tile_tests;
