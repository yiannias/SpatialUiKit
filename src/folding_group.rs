//! One folding group for lists and settings alike (One Look, Chris
//! 2026-12-12): an arrow, a title, and rows indented under it. A nested
//! group's title is smaller (12, not 13.7) and its rows go 16 further in. Each
//! row hangs from a rounded branch (see [`tree_branches`](crate::tree_branches)),
//! but a group with a single row draws no branch: that row keeps its indent. A
//! closed group draws no branch and no rows.
//!
//! Every size scales with the live text size ([`current_text_scale`]), so a
//! group grows with Text Size. Behaviour follows SDB's `sdb_ui::disclosure`,
//! which becomes a thin caller: a click on the arrow or the title folds; the
//! arrow takes Tab focus, Enter or Space toggles, Right opens and Left folds;
//! the header names itself and its state to a screen reader; and the open
//! state lasts for the session, under the caller's own id. A window that
//! stores the state itself uses [`header`] or [`header_styled`].

use egui::{
    Key, Modifiers, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, UiBuilder, Vec2, WidgetText,
};

use crate::glyphs::{self, Dir};
use crate::theme::current_text_scale;

/// A nested group sits this far right of the one it is in. 16 points at 100%
/// text; a group multiplies it by the text scale.
pub const INDENT: f32 = 16.0;
/// A row's contents start this far right of the group's left edge, a little in
/// from the title's own text. 28 points at 100% text; scaled like [`INDENT`].
pub const ROW_INDENT: f32 = 28.0;
/// Corner radius of each rounded branch. 6 points at 100% text; scaled.
pub const BRANCH_RADIUS: f32 = 6.0;
/// The title size of a top-level group. 13.7 points at 100% text; scaled.
pub const TITLE_SIZE: f32 = 13.7;
/// The title size of a group nested inside another. 12 points at 100% text;
/// scaled.
pub const NESTED_TITLE_SIZE: f32 = 12.0;
/// The arrow's square hit area; the trunk drops from its centre. 16 points at
/// 100% text; scaled.
pub(crate) const ARROW_SIDE: f32 = 16.0;
/// Space between a branch's end and the row's contents. 4 points at 100%
/// text; scaled.
pub(crate) const BRANCH_GAP: f32 = 4.0;
/// Space between the arrow and the title. 4 points at 100% text; scaled.
const TITLE_GAP: f32 = 4.0;
/// Size of the trailing count or status. 11 points at 100% text; scaled.
const TRAILING_SIZE: f32 = 11.0;
/// Size of a row's note. 11 points at 100% text; scaled.
const NOTE_SIZE: f32 = 11.0;

/// How a group's title is drawn.
#[derive(Clone, Debug)]
pub enum TitleStyle {
    /// Today's heading: 13.7 points (12 when nested), strong; scaled.
    Heading,
    /// A heading in the given face. The face's own size is used as given.
    HeadingFont(egui::FontId),
    /// The quiet section label: small, muted, upper-case, letter-spaced.
    Quiet,
    /// Body size in the weak text colour.
    Plain,
}

/// Collects the rows of an open group so each can get its branch.
pub struct GroupRows {
    /// Where each row's branch ends: its contents' left edge, and the middle
    /// of the row's first line (of the title, for a nested group).
    ends: Vec<Pos2>,
    /// The group these rows belong to. It is the scope of every row, so a row
    /// above another never moves its widget ids (a text field keeps its
    /// cursor when a row appears). `SettingRow` adds its label inside it, and
    /// counts only rows with the same label.
    group: egui::Id,
}

impl Default for GroupRows {
    fn default() -> Self {
        Self {
            ends: Vec::new(),
            group: egui::Id::NULL,
        }
    }
}

impl GroupRows {
    /// Adds one row, indented under the group's title. Its branch meets the
    /// middle of the row, however tall the row is.
    pub fn row<R>(&mut self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        ui.push_id(self.group, |ui| {
            let by = ROW_INDENT * current_text_scale(ui);
            let inner = indented(ui, by, |ui| ui.horizontal(add));
            let rect = inner.response.rect;
            self.ends.push(Pos2::new(rect.left(), rect.center().y));
            inner.inner
        })
        .inner
    }

    /// Adds one row indented like [`Self::row`] but with no branch of its own:
    /// it hangs under the row above it (a second line of that row's control,
    /// a button that belongs to it). The trunk still runs to the last row that
    /// has a branch.
    pub fn row_without_branch<R>(&mut self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        ui.push_id(self.group, |ui| {
            let by = ROW_INDENT * current_text_scale(ui);
            indented(ui, by, |ui| ui.horizontal(add)).inner
        })
        .inner
    }

    /// Adds a row of one horizontal `line`, with a wrapped, muted `note` under
    /// it at the line's left edge. The branch meets the middle of `line`, not
    /// of the pair.
    pub fn row_with_note<R>(
        &mut self,
        ui: &mut Ui,
        line: impl FnOnce(&mut Ui) -> R,
        note: &str,
    ) -> R {
        ui.push_id(self.group, |ui| {
            let s = current_text_scale(ui);
            let (value, first) = indented(ui, ROW_INDENT * s, |ui| {
                let mut first = Rect::NOTHING;
                let value = ui.vertical(|ui| {
                    let inner = ui.horizontal(line);
                    first = inner.response.rect;
                    ui.add(egui::Label::new(RichText::new(note).size(NOTE_SIZE * s).weak()).wrap());
                    inner.inner
                });
                (value.inner, first)
            });
            self.ends.push(Pos2::new(first.left(), first.center().y));
            value
        })
        .inner
    }

    /// Adds a nested group as a row. Its branch ends at its title, however
    /// tall it is when open. Returns whether it is open.
    pub fn group(
        &mut self,
        ui: &mut Ui,
        id: egui::Id,
        title: &str,
        default_open: bool,
        add_rows: impl FnOnce(&mut GroupRows, &mut Ui),
    ) -> bool {
        self.group_with(
            ui,
            FoldingGroup::new(id, title).default_open(default_open),
            add_rows,
        )
    }

    /// [`Self::group`] for a group built up with [`FoldingGroup`]'s methods (a
    /// trailing count, another title style). It is drawn nested whatever
    /// `group` says. Returns whether it is open.
    pub fn group_with(
        &mut self,
        ui: &mut Ui,
        group: FoldingGroup<'_>,
        add_rows: impl FnOnce(&mut GroupRows, &mut Ui),
    ) -> bool {
        let by = INDENT * current_text_scale(ui);
        let (open, header) = indented(ui, by, |ui| group.nested(true).draw(ui, add_rows));
        self.ends.push(Pos2::new(header.left(), header.center().y));
        open
    }
}

/// Runs `add` with its left edge `by` further in.
fn indented<R>(ui: &mut Ui, by: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut room = ui.available_rect_before_wrap();
    room.min.x += by;
    ui.scope_builder(UiBuilder::new().max_rect(room), add).inner
}

/// A folding group, built up one setting at a time. `show` draws it and
/// returns whether it is open.
pub struct FoldingGroup<'a> {
    id: egui::Id,
    title: &'a str,
    trailing: Option<&'a str>,
    style: TitleStyle,
    nested: bool,
    default_open: bool,
}

impl<'a> FoldingGroup<'a> {
    /// A top-level group, closed unless [`default_open`](Self::default_open).
    /// `id` must be the same each frame and unique in its window.
    pub fn new(id: egui::Id, title: &'a str) -> Self {
        Self {
            id,
            title,
            trailing: None,
            style: TitleStyle::Heading,
            nested: false,
            default_open: false,
        }
    }

    /// The title's style (default [`TitleStyle::Heading`]).
    pub fn style(mut self, style: TitleStyle) -> Self {
        self.style = style;
        self
    }

    /// A quiet count or status at the right of the title.
    pub fn trailing(mut self, trailing: &'a str) -> Self {
        self.trailing = Some(trailing);
        self
    }

    /// Whether the group sits inside another (a smaller title, 16 further in).
    pub fn nested(mut self, nested: bool) -> Self {
        self.nested = nested;
        self
    }

    /// Whether the group is open the first time it is drawn.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Draws the header and, while open, the rows that `add_rows` adds.
    /// Returns whether the group is open.
    pub fn show(self, ui: &mut Ui, add_rows: impl FnOnce(&mut GroupRows, &mut Ui)) -> bool {
        self.draw(ui, add_rows).0
    }

    /// Draws a group; returns whether it is open, and its header's rectangle.
    fn draw(self, ui: &mut Ui, add_rows: impl FnOnce(&mut GroupRows, &mut Ui)) -> (bool, Rect) {
        // The group's id is the scope of everything it draws: two groups with
        // one title, or one row label, get two sets of widget ids. The open
        // state stays in `ui.data` under the group's id, exactly as before.
        ui.push_id(self.id, |ui| {
            let mut open = ui
                .data(|d| d.get_temp::<bool>(self.id))
                .unwrap_or(self.default_open);
            let (toggled, rect) =
                header_styled(ui, self.title, self.trailing, self.nested, open, self.style);
            if toggled {
                open = !open;
                ui.data_mut(|d| d.insert_temp(self.id, open));
                ui.ctx().request_repaint();
            }
            if open {
                let mut rows = GroupRows {
                    group: self.id,
                    ..Default::default()
                };
                add_rows(&mut rows, ui);
                paint_branches(ui, rect, &rows.ends);
            }
            (open, rect)
        })
        .inner
    }
}

/// A top-level folding group with the Heading title. `id` must be the same
/// each frame and unique in its window. `trailing` is a quiet count or status
/// at the right of the title. `add_rows` adds the rows while the group is
/// open. Returns whether it is open.
pub fn folding_group(
    ui: &mut Ui,
    id: egui::Id,
    title: &str,
    trailing: Option<&str>,
    default_open: bool,
    add_rows: impl FnOnce(&mut GroupRows, &mut Ui),
) -> bool {
    FoldingGroup {
        id,
        title,
        trailing,
        style: TitleStyle::Heading,
        nested: false,
        default_open,
    }
    .show(ui, add_rows)
}

/// The arrow and a Heading title on their own, for a caller that keeps the
/// open state. Returns whether it was toggled (by click or key), and its
/// rectangle.
pub fn header(
    ui: &mut Ui,
    title: &str,
    trailing: Option<&str>,
    nested: bool,
    open: bool,
) -> (bool, Rect) {
    header_styled(ui, title, trailing, nested, open, TitleStyle::Heading)
}

/// The arrow and title in the given [`TitleStyle`], for a caller that keeps
/// the open state. Returns whether it was toggled (by click or key), and its
/// rectangle.
pub fn header_styled(
    ui: &mut Ui,
    title: &str,
    trailing: Option<&str>,
    nested: bool,
    open: bool,
    style: TitleStyle,
) -> (bool, Rect) {
    let s = current_text_scale(ui);
    let strong = crate::interface_tokens::theme_colors(ui)
        .map_or_else(|| ui.visuals().strong_text_color(), |c| c.text_strong);
    let text: WidgetText = match style {
        TitleStyle::Heading => {
            let (base, ink) = if nested {
                (NESTED_TITLE_SIZE, ui.visuals().text_color())
            } else {
                (TITLE_SIZE, strong)
            };
            RichText::new(title).size(base * s).color(ink).into()
        }
        TitleStyle::HeadingFont(font) => RichText::new(title).font(font).color(strong).into(),
        TitleStyle::Quiet => crate::theme::section_label_job(ui, title).into(),
        TitleStyle::Plain => RichText::new(title)
            .color(ui.visuals().weak_text_color())
            .into(),
    };
    let arrow_side = ARROW_SIDE * s;
    let inner = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = TITLE_GAP * s;
        let (arrow, hit) = ui.allocate_exact_size(Vec2::splat(arrow_side), Sense::click());
        hit.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), open, title)
        });
        let dir = if open { Dir::Down } else { Dir::Right };
        let weak = ui.visuals().weak_text_color();
        glyphs::chevron(ui.painter(), arrow.shrink(4.0 * s), dir, weak);
        if hit.has_focus() {
            let ring = ui.visuals().selection.stroke;
            ui.painter()
                .rect_stroke(arrow, 4.0 * s, ring, egui::StrokeKind::Inside);
        }
        let label = ui.add(egui::Label::new(text).sense(Sense::click()));
        if let Some(trailing) = trailing {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(trailing).size(TRAILING_SIZE * s).weak());
            });
        }
        if hit.hovered() || label.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let mut toggled = hit.clicked() || label.clicked();
        if hit.has_focus() {
            let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
            toggled |= (!open && key(Key::ArrowRight)) || (open && key(Key::ArrowLeft));
        }
        toggled
    });
    (inner.inner, inner.response.rect)
}

/// The stroke of a row's branch: the group's own line colour and width.
pub(crate) fn branch_stroke(ui: &Ui) -> Stroke {
    Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.6))
}

/// The trunk down from the arrow and one rounded branch to each row; nothing
/// for a group of one.
fn paint_branches(ui: &Ui, header: Rect, ends: &[Pos2]) {
    let Some(last) = ends.last().filter(|_| ends.len() >= 2) else {
        return;
    };
    let s = current_text_scale(ui);
    let arrow = ARROW_SIDE * s;
    let x = header.left() + arrow / 2.0;
    let top = header.center().y + arrow / 2.0;
    let bottom = (last.y - BRANCH_RADIUS * s).max(top);
    paint_trunk(ui, x, top, bottom);
    for end in ends {
        paint_branch(ui, x, end.y, end.x - BRANCH_GAP * s);
    }
}

/// The trunk line at `x` from `top` down to `bottom`.
pub(crate) fn paint_trunk(ui: &Ui, x: f32, top: f32, bottom: f32) {
    ui.painter().add(Shape::line_segment(
        [Pos2::new(x, top), Pos2::new(x, bottom)],
        branch_stroke(ui),
    ));
}

/// One rounded branch from the trunk at `trunk_x` to a row whose first line
/// is at `y`, ending exactly at `end_x`.
pub(crate) fn paint_branch(ui: &Ui, trunk_x: f32, y: f32, end_x: f32) {
    let radius = BRANCH_RADIUS * current_text_scale(ui);
    crate::tree_branches::paint_elbow(ui.painter(), trunk_x, y, end_x, radius, branch_stroke(ui));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Id, RawInput};

    fn key(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    /// One frame on an 400 x 400 screen; the fonts are already warm.
    fn frame(
        ctx: &egui::Context,
        events: Vec<Event>,
        body: &mut dyn FnMut(&mut Ui),
    ) -> egui::FullOutput {
        crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0))),
                events,
                ..Default::default()
            },
            |ui| body(ui),
        ))
    }

    /// The trunks (top, bottom) and the branch ends among the painted shapes.
    fn branches(out: &egui::FullOutput) -> (Vec<[Pos2; 2]>, Vec<Pos2>) {
        fn walk(shape: &Shape, trunks: &mut Vec<[Pos2; 2]>, ends: &mut Vec<Pos2>) {
            match shape {
                Shape::LineSegment { points, .. } if points[0].x == points[1].x => {
                    trunks.push(*points)
                }
                Shape::Path(p) if p.points.len() == 6 => ends.push(p.points[5]),
                Shape::Vec(v) => v.iter().for_each(|s| walk(s, trunks, ends)),
                _ => {}
            }
        }
        let (mut trunks, mut ends) = (Vec::new(), Vec::new());
        for s in &out.shapes {
            walk(&s.shape, &mut trunks, &mut ends);
        }
        (trunks, ends)
    }

    fn draw(default_open: bool, count: usize) -> egui::FullOutput {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let mut body = |ui: &mut Ui| {
            folding_group(
                ui,
                Id::unique("g"),
                "Layers",
                None,
                default_open,
                |rows, ui| {
                    for i in 0..count {
                        rows.row(ui, |ui| ui.label(format!("Row {i}")));
                    }
                },
            );
        };
        frame(&ctx, Vec::new(), &mut body);
        frame(&ctx, Vec::new(), &mut body)
    }

    #[test]
    fn each_row_of_two_or_more_gets_a_branch_from_one_trunk() {
        let (trunks, ends) = branches(&draw(true, 3));
        assert_eq!((trunks.len(), ends.len()), (1, 3));
    }

    #[test]
    fn a_row_without_a_branch_keeps_its_indent_and_draws_no_elbow() {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let mut lefts = Vec::new();
        let mut body = |ui: &mut Ui| {
            lefts.clear();
            folding_group(ui, Id::unique("g"), "Layers", None, true, |rows, ui| {
                lefts.push(rows.row(ui, |ui| ui.label("A")).rect.left());
                lefts.push(rows.row_without_branch(ui, |ui| ui.label("B")).rect.left());
                lefts.push(rows.row(ui, |ui| ui.label("C")).rect.left());
            });
        };
        frame(&ctx, Vec::new(), &mut body);
        let out = frame(&ctx, Vec::new(), &mut body);
        let (trunks, ends) = branches(&out);
        assert_eq!((trunks.len(), ends.len()), (1, 2), "two elbows, one trunk");
        assert!(
            lefts.iter().all(|l| (l - lefts[0]).abs() < 0.01),
            "{lefts:?}"
        );
    }

    #[test]
    fn a_group_of_one_and_a_closed_group_draw_no_branch() {
        for (open, count) in [(true, 1), (false, 3)] {
            let (trunks, ends) = branches(&draw(open, count));
            assert!(trunks.is_empty() && ends.is_empty(), "open {open}, {count}");
        }
    }

    /// Nested rows go a further 16 in, and the branch to an open nested group
    /// ends at its title, not at the middle of everything inside it.
    #[test]
    fn a_nested_group_indents_again_and_its_branch_meets_its_title() {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let (mut plain, mut deep, mut title) = (Rect::NOTHING, Rect::NOTHING, 0.0);
        let mut body = |ui: &mut Ui| {
            folding_group(ui, Id::unique("a"), "Walls", None, true, |rows, ui| {
                plain = rows.row(ui, |ui| ui.label("Exterior").rect);
                rows.group(ui, Id::unique("b"), "Interior", true, |rows, ui| {
                    for name in ["Rated", "Glazed", "Low"] {
                        deep = rows.row(ui, |ui| ui.label(name).rect);
                    }
                });
                title = rows.ends[1].y;
            });
        };
        frame(&ctx, Vec::new(), &mut body);
        let out = frame(&ctx, Vec::new(), &mut body);
        assert!((deep.left() - plain.left() - INDENT).abs() < 0.5);
        let (trunks, ends) = branches(&out);
        assert_eq!((trunks.len(), ends.len()), (2, 5));
        assert!(ends.iter().any(|e| (e.y - title).abs() < 0.5));
        assert!(
            title < deep.top() - 30.0,
            "title {title}, last row {deep:?}"
        );
    }

    /// The group is part of every widget id: the same row label in two groups,
    /// and twice in one group, gives ids that differ. The open state stays
    /// under the group's own id, so it is remembered as before (see
    /// `two_groups_with_one_title_fold_separately`).
    #[test]
    fn the_same_row_label_in_two_groups_gets_two_widget_ids() {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let mut ids = Vec::new();
        let mut body = |ui: &mut Ui| {
            ids.clear();
            for key in ["a", "b"] {
                folding_group(
                    ui,
                    ui.scope_id().with(key),
                    "Notes",
                    None,
                    true,
                    |rows, ui| {
                        for _ in 0..2 {
                            rows.row(ui, |ui| ids.push(ui.scope_id().with("setting_label")));
                        }
                    },
                );
            }
        };
        frame(&ctx, Vec::new(), &mut body);
        frame(&ctx, Vec::new(), &mut body);
        assert_eq!(ids.len(), 4);
        assert_ne!(ids[0], ids[2], "one row label in two groups");
        assert_ne!(ids[1], ids[3]);
        // Two rows with one label in one group share the row scope: the group
        // is the scope, deliberately, so a row above never moves it.
        // `SettingRow` tells same-label rows apart by its own count.
        assert_eq!(
            ids[0], ids[1],
            "the row's scope does not move with its place"
        );
    }

    /// The review's point 3: a row appearing above a field must not move the
    /// field's id. Someone is typing in it, the row above appears, and the
    /// next letter lands at the cursor, not at the start.
    #[test]
    fn a_row_appearing_above_a_field_while_typing_keeps_its_cursor() {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let text = std::cell::RefCell::new(String::new());
        let field = std::cell::Cell::new(Id::NULL);
        let extra = std::cell::Cell::new(false);
        let mut body = |ui: &mut Ui| {
            folding_group(ui, Id::unique("g"), "Notes", None, true, |rows, ui| {
                if extra.get() {
                    rows.row(ui, |ui| ui.label("Appeared"));
                }
                rows.row(ui, |ui| {
                    let id = ui.scope_id().with("field");
                    field.set(id);
                    let mut text = text.borrow_mut();
                    let response = ui.add(egui::TextEdit::singleline(&mut *text).id(id));
                    if !extra.get() && !response.has_focus() {
                        response.request_focus();
                    }
                });
            });
        };
        frame(&ctx, Vec::new(), &mut body);
        frame(&ctx, Vec::new(), &mut body);
        frame(&ctx, vec![Event::Text("ab".to_owned())], &mut body);
        assert_eq!(*text.borrow(), "ab");
        let before = field.get();
        extra.set(true);
        frame(&ctx, Vec::new(), &mut body);
        frame(&ctx, vec![Event::Text("c".to_owned())], &mut body);
        assert_eq!(field.get(), before, "the field keeps its id");
        assert_eq!(*text.borrow(), "abc", "the cursor stayed at the end");
    }

    /// The keys SDB's disclosure has: Tab to it, Left folds, Right opens,
    /// Enter toggles.
    #[test]
    fn the_keyboard_folds_and_opens_it() {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let open = std::cell::Cell::new(true);
        let mut body = |ui: &mut Ui| {
            open.set(folding_group(
                ui,
                Id::unique("k"),
                "Keys",
                None,
                true,
                |rows, ui| {
                    rows.row(ui, |ui| ui.label("Body"));
                },
            ));
        };
        frame(&ctx, Vec::new(), &mut body);
        for (press, want) in [
            (Key::Tab, true),
            (Key::ArrowLeft, false),
            (Key::ArrowRight, true),
            (Key::Enter, false),
        ] {
            frame(&ctx, vec![key(press)], &mut body);
            frame(&ctx, Vec::new(), &mut body);
            assert_eq!(open.get(), want, "after {press:?}");
        }
    }

    #[test]
    fn the_header_names_itself_to_a_screen_reader() {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        ctx.enable_accesskit();
        let mut body = |ui: &mut Ui| {
            folding_group(ui, Id::unique("s"), "Appearance", None, true, |_, _| {});
        };
        frame(&ctx, Vec::new(), &mut body);
        let out = frame(&ctx, Vec::new(), &mut body);
        let tree = out.platform_output.accesskit_update.expect("accesskit on");
        assert!(tree.nodes.iter().any(|(_, n)| {
            n.role() == egui::accesskit::Role::Button && n.label() == Some("Appearance")
        }));
    }
}

/// Measures at 100% and 150% text: where rows sit, where branches meet, the
/// title styles, and two groups with one title.
#[cfg(test)]
mod measures {
    use super::*;
    use egui::{Event, PointerButton, RawInput};

    fn frame(
        ctx: &egui::Context,
        events: Vec<Event>,
        body: &mut dyn FnMut(&mut Ui),
    ) -> egui::FullOutput {
        crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(500.0))),
                events,
                ..Default::default()
            },
            |ui| body(ui),
        ))
    }

    /// A context at `percent` text, with its fonts warm after two frames.
    fn warm(percent: u16, body: &mut dyn FnMut(&mut Ui)) -> (egui::Context, egui::FullOutput) {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
        frame(&ctx, Vec::new(), body);
        let out = frame(&ctx, Vec::new(), body);
        (ctx, out)
    }

    fn branch_ends(out: &egui::FullOutput) -> (Vec<Pos2>, Vec<[Pos2; 2]>) {
        fn walk(shape: &Shape, trunks: &mut Vec<[Pos2; 2]>, ends: &mut Vec<Pos2>) {
            match shape {
                Shape::LineSegment { points, .. } if points[0].x == points[1].x => {
                    trunks.push(*points)
                }
                Shape::Path(p) if p.points.len() == 6 => ends.push(p.points[5]),
                Shape::Vec(v) => v.iter().for_each(|s| walk(s, trunks, ends)),
                _ => {}
            }
        }
        let (mut trunks, mut ends) = (Vec::new(), Vec::new());
        for s in &out.shapes {
            walk(&s.shape, &mut trunks, &mut ends);
        }
        (ends, trunks)
    }

    fn text_of<'a>(
        shape: &'a Shape,
        want: &dyn Fn(&str) -> bool,
    ) -> Option<&'a egui::epaint::TextShape> {
        match shape {
            Shape::Text(t) if want(t.galley.text()) => Some(t),
            Shape::Vec(v) => v.iter().find_map(|s| text_of(s, want)),
            _ => None,
        }
    }

    fn centre_of(out: &egui::FullOutput, word: &str) -> Pos2 {
        let t = out
            .shapes
            .iter()
            .find_map(|s| text_of(&s.shape, &|t| t == word))
            .unwrap_or_else(|| panic!("{word:?} is painted"));
        t.pos + t.galley.size() * 0.5
    }

    fn click(ctx: &egui::Context, at: Pos2, body: &mut dyn FnMut(&mut Ui)) {
        let press = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(ctx, vec![Event::PointerMoved(at)], body);
        frame(ctx, vec![press(true)], body);
        frame(ctx, vec![press(false)], body);
        frame(ctx, Vec::new(), body);
    }

    #[test]
    fn rows_sit_in_and_nested_rows_go_further_at_100_and_150_percent() {
        for (percent, row_in, nested_in) in [(100_u16, 28.0, 16.0), (150, 42.0, 24.0)] {
            let (mut group_left, mut row, mut deep) = (0.0, Rect::NOTHING, Rect::NOTHING);
            let mut body = |ui: &mut Ui| {
                group_left = ui.max_rect().left();
                folding_group(
                    ui,
                    ui.scope_id().with("a"),
                    "Walls",
                    None,
                    true,
                    |rows, ui| {
                        row = rows.row(ui, |ui| ui.label("Exterior").rect);
                        rows.group(ui, ui.scope_id().with("b"), "Interior", true, |rows, ui| {
                            deep = rows.row(ui, |ui| ui.label("Rated").rect);
                        });
                    },
                );
            };
            warm(percent, &mut body);
            assert!((row.left() - group_left - row_in).abs() < 0.5, "{percent}%");
            assert!(
                (deep.left() - row.left() - nested_in).abs() < 0.5,
                "{percent}%"
            );
        }
    }

    /// Every branch meets the middle of its row's first line: a plain label, a
    /// 32 tall sample, a row with a note, and an open nested group (its title).
    /// Its two rows get branches of their own, and the trunks end at the last.
    #[test]
    fn each_branch_meets_the_middle_of_its_first_line() {
        for percent in [100_u16, 150] {
            let s = f32::from(percent) / 100.0;
            let mut want: Vec<f32> = Vec::new();
            let mut inner_last = 0.0;
            let mut body = |ui: &mut Ui| {
                want.clear();
                folding_group(
                    ui,
                    ui.scope_id().with("w"),
                    "Walls",
                    None,
                    true,
                    |rows, ui| {
                        let plain = rows.row(ui, |ui| ui.label("Plain").rect);
                        let sample = rows.row(ui, |ui| {
                            ui.allocate_exact_size(Vec2::new(60.0, 32.0), Sense::hover())
                                .0
                        });
                        let line = rows.row_with_note(
                            ui,
                            |ui| {
                                ui.label("Thick");
                                ui.label("5").rect
                            },
                            "A note that is long enough to wrap onto a second line",
                        );
                        want.extend([plain.center().y, sample.center().y, line.center().y]);
                        rows.group(ui, ui.scope_id().with("i"), "Interior", true, |rows, ui| {
                            for name in ["Rated", "Glazed"] {
                                let r = rows.row(ui, |ui| ui.label(name).rect);
                                inner_last = r.center().y;
                                want.push(inner_last);
                            }
                        });
                    },
                );
            };
            let (_, out) = warm(percent, &mut body);
            // The nested title is the outer group's last row.
            let title_y = centre_of(&out, "Interior").y;
            want.push(title_y);
            let (ends, trunks) = branch_ends(&out);
            assert_eq!(ends.len(), 6, "{percent}%: 4 outer, 2 inner: {ends:?}");
            for end in &ends {
                assert!(
                    want.iter().any(|w| (w - end.y).abs() < 0.5),
                    "{percent}%: branch at {} misses every first line {want:?}",
                    end.y
                );
            }
            let bottoms: Vec<f32> = trunks.iter().map(|t| t[1].y).collect();
            let edge = BRANCH_RADIUS * s;
            assert!(
                bottoms.iter().any(|b| (b - (title_y - edge)).abs() < 0.5),
                "{percent}%: outer trunk ends at the title branch {bottoms:?}"
            );
            assert!(
                bottoms
                    .iter()
                    .any(|b| (b - (inner_last - edge)).abs() < 0.5),
                "{percent}%: inner trunk ends at its last branch {bottoms:?}"
            );
        }
    }

    /// Each title style paints at its own size: Heading 13.7, a HeadingFont
    /// at the size it was given, Quiet 10, Plain at body size; all times the
    /// text scale except the given face.
    #[test]
    fn each_title_style_paints_at_its_size() {
        for percent in [100_u16, 150] {
            let s = f32::from(percent) / 100.0;
            let cases = [
                (TitleStyle::Heading, 13.7 * s),
                (
                    TitleStyle::HeadingFont(egui::FontId::proportional(20.0)),
                    20.0,
                ),
                (TitleStyle::Quiet, 10.0 * s),
            ];
            for (style, size) in cases {
                let mut body = |ui: &mut Ui| {
                    FoldingGroup::new(ui.scope_id().with("t"), "Sized")
                        .style(style.clone())
                        .default_open(false)
                        .show(ui, |_, _| {});
                };
                let (_, out) = warm(percent, &mut body);
                let t = out
                    .shapes
                    .iter()
                    .find_map(|s| text_of(&s.shape, &|t| t.eq_ignore_ascii_case("Sized")))
                    .expect("the title is painted");
                let got = t.galley.job.sections[0].format.font_id.size;
                assert!((got - size).abs() < 0.05, "{style:?} at {percent}%: {got}");
            }
            let mut body = |ui: &mut Ui| {
                FoldingGroup::new(ui.scope_id().with("p"), "Sized")
                    .style(TitleStyle::Plain)
                    .show(ui, |_, _| {});
            };
            let (ctx, out) = warm(percent, &mut body);
            let body_size = ctx
                .global_style()
                .text_styles
                .get(&egui::TextStyle::Body)
                .map(|f| f.size)
                .expect("body");
            let t = out
                .shapes
                .iter()
                .find_map(|s| text_of(&s.shape, &|t| t == "Sized"))
                .expect("the plain title is painted");
            let got = t.galley.job.sections[0].format.font_id.size;
            assert!((got - body_size).abs() < 0.05, "Plain at {percent}%: {got}");
        }
    }

    /// Space toggles a focused header, as Enter does.
    #[test]
    fn space_toggles_the_focused_header() {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let open = std::cell::Cell::new(true);
        let mut body = |ui: &mut Ui| {
            open.set(folding_group(
                ui,
                ui.scope_id().with("sp"),
                "Space",
                None,
                true,
                |rows, ui| {
                    rows.row(ui, |ui| ui.label("Body"));
                },
            ));
        };
        frame(&ctx, Vec::new(), &mut body);
        let space = |pressed| Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let tab = Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, vec![tab], &mut body);
        frame(&ctx, Vec::new(), &mut body);
        frame(&ctx, vec![space(true)], &mut body);
        frame(&ctx, vec![space(false)], &mut body);
        frame(&ctx, Vec::new(), &mut body);
        assert!(!open.get(), "Space folds");
        frame(&ctx, vec![space(true)], &mut body);
        frame(&ctx, vec![space(false)], &mut body);
        frame(&ctx, Vec::new(), &mut body);
        assert!(open.get(), "Space opens again");
    }

    /// Two groups with one title and different ids fold separately.
    #[test]
    fn two_groups_with_one_title_fold_separately() {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let mut body = |ui: &mut Ui| {
            folding_group(
                ui,
                ui.scope_id().with("first"),
                "Notes",
                None,
                true,
                |rows, ui| {
                    rows.row(ui, |ui| ui.label("First body"));
                    rows.row(ui, |ui| ui.label("First more"));
                },
            );
            folding_group(
                ui,
                ui.scope_id().with("second"),
                "Notes",
                None,
                true,
                |rows, ui| {
                    rows.row(ui, |ui| ui.label("Second body"));
                    rows.row(ui, |ui| ui.label("Second more"));
                },
            );
        };
        let (_, out) = warm(100, &mut body);
        let first = out
            .shapes
            .iter()
            .find_map(|s| text_of(&s.shape, &|t| t == "Notes"))
            .expect("the first title");
        let at = first.pos + first.galley.size() * 0.5;
        click(&ctx, at, &mut body);
        let out = frame(&ctx, Vec::new(), &mut body);
        let shown = |word: &str| {
            out.shapes
                .iter()
                .any(|s| text_of(&s.shape, &|t| t == word).is_some())
        };
        assert!(!shown("First body"), "the first group folded");
        assert!(shown("Second body"), "the second group stayed open");
    }
}
