//! One folding group for lists and settings alike (One Look, Chris
//! 2026-12-12): an arrow, a title, and rows indented under it. A nested
//! group's title is smaller (12, not 13.7) and its rows go 16 further in. Each
//! row hangs from a rounded branch (see [`tree_branches`](crate::tree_branches)),
//! but a group with a single row draws no branch: that row keeps its indent. A
//! closed group draws no branch and no rows.
//!
//! Behaviour follows SDB's `sdb_ui::disclosure`, which becomes a thin caller:
//! a click on the arrow or the title folds; the arrow takes Tab focus, Enter or
//! Space toggles, Right opens and Left folds; the header names itself and its
//! state to a screen reader; and the open state lasts for the session, under
//! the caller's own id. A window that stores the state itself uses [`header`].

use egui::{Key, Modifiers, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, UiBuilder, Vec2};

use crate::glyphs::{self, Dir};

/// A nested group sits this far right of the one it is in.
pub const INDENT: f32 = 16.0;
/// A row's contents start this far right of the group's left edge, a little in
/// from the title's own text.
pub const ROW_INDENT: f32 = 28.0;
/// Corner radius of each rounded branch.
pub const BRANCH_RADIUS: f32 = 6.0;
/// The title size of a top-level group.
pub const TITLE_SIZE: f32 = 13.7;
/// The title size of a group nested inside another.
pub const NESTED_TITLE_SIZE: f32 = 12.0;
/// The arrow's square hit area; the trunk drops from its centre.
const ARROW_SIDE: f32 = 16.0;
/// Space between a branch's end and the row's contents.
const BRANCH_GAP: f32 = 4.0;

/// Collects the rows of an open group so each can get its branch.
#[derive(Default)]
pub struct GroupRows {
    /// Where each row's branch ends: its contents' left edge, and the middle
    /// of the row (of the title, for a nested group).
    ends: Vec<Pos2>,
}

impl GroupRows {
    /// Adds one row, indented under the group's title.
    pub fn row<R>(&mut self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let inner = indented(ui, ROW_INDENT, |ui| ui.horizontal(add));
        let rect = inner.response.rect;
        self.ends.push(Pos2::new(rect.left(), rect.center().y));
        inner.inner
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
        let (open, header) = indented(ui, INDENT, |ui| {
            show(ui, id, title, None, true, default_open, add_rows)
        });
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

/// A top-level folding group. `id` must be the same each frame and unique in
/// its window. `trailing` is a quiet count or status at the right of the title.
/// `add_rows` adds the rows while the group is open. Returns whether it is open.
pub fn folding_group(
    ui: &mut Ui,
    id: egui::Id,
    title: &str,
    trailing: Option<&str>,
    default_open: bool,
    add_rows: impl FnOnce(&mut GroupRows, &mut Ui),
) -> bool {
    show(ui, id, title, trailing, false, default_open, add_rows).0
}

/// Draws a group; returns whether it is open, and its header's rectangle.
fn show(
    ui: &mut Ui,
    id: egui::Id,
    title: &str,
    trailing: Option<&str>,
    nested: bool,
    default_open: bool,
    add_rows: impl FnOnce(&mut GroupRows, &mut Ui),
) -> (bool, Rect) {
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(default_open);
    let (toggled, rect) = header(ui, title, trailing, nested, open);
    if toggled {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
        ui.ctx().request_repaint();
    }
    if open {
        let mut rows = GroupRows::default();
        add_rows(&mut rows, ui);
        paint_branches(ui, rect, &rows.ends);
    }
    (open, rect)
}

/// The arrow and title on their own, for a caller that keeps the open state.
/// Returns whether it was toggled (by click or key), and its rectangle.
pub fn header(
    ui: &mut Ui,
    title: &str,
    trailing: Option<&str>,
    nested: bool,
    open: bool,
) -> (bool, Rect) {
    let strong = crate::interface_tokens::theme_colors(ui)
        .map_or_else(|| ui.visuals().strong_text_color(), |c| c.text_strong);
    let (size, ink) = if nested {
        (NESTED_TITLE_SIZE, ui.visuals().text_color())
    } else {
        (TITLE_SIZE, strong)
    };
    let inner = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (arrow, hit) = ui.allocate_exact_size(Vec2::splat(ARROW_SIDE), Sense::click());
        hit.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), open, title)
        });
        let dir = if open { Dir::Down } else { Dir::Right };
        let weak = ui.visuals().weak_text_color();
        glyphs::chevron(ui.painter(), arrow.shrink(4.0), dir, weak);
        if hit.has_focus() {
            let ring = ui.visuals().selection.stroke;
            ui.painter()
                .rect_stroke(arrow, 4.0, ring, egui::StrokeKind::Inside);
        }
        let text = RichText::new(title).size(size).color(ink);
        let label = ui.add(egui::Label::new(text).sense(Sense::click()));
        if let Some(trailing) = trailing {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(trailing).size(11.0).weak());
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

/// The trunk down from the arrow and one rounded branch to each row; nothing
/// for a group of one.
fn paint_branches(ui: &Ui, header: Rect, ends: &[Pos2]) {
    let Some(last) = ends.last().filter(|_| ends.len() >= 2) else {
        return;
    };
    let stroke = Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.6));
    let x = header.left() + ARROW_SIDE / 2.0;
    let top = header.center().y + ARROW_SIDE / 2.0;
    let bottom = (last.y - BRANCH_RADIUS).max(top);
    let painter = ui.painter();
    painter.add(Shape::line_segment(
        [Pos2::new(x, top), Pos2::new(x, bottom)],
        stroke,
    ));
    for end in ends {
        let end_x = end.x - BRANCH_GAP;
        crate::tree_branches::paint_elbow(painter, x, end.y, end_x, BRANCH_RADIUS, stroke);
    }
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

    /// The keys SDB's disclosure has: Tab to it, Left folds, Right opens,
    /// Enter toggles.
    #[test]
    fn the_keyboard_folds_and_opens_it() {
        let ctx = egui::Context::default();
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
