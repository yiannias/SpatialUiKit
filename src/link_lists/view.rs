//! The interactive two-list widget: draws both scrolling lists, the links
//! between them, and the "N more above" and "N more below" counts, and takes
//! clicks on rows, lines, and counts.
//!
//! The caller keeps a [`LinkListsState`] between frames. It holds the picked
//! row or link and the scroll requests that the next frame applies. Each frame
//! the caller passes the rows, the links, and the state to [`LinkLists::show`]
//! and reads back the [`LinkListsResponse`].

use std::hash::{Hash, Hasher};

use egui::{pos2, vec2, FontId, Painter, Rect, Sense, UiBuilder};

use super::paint::{paint_more, paint_path, paint_row, LinkColors, RowPaint};
use super::{
    hit, lay_out, links_of, nearest_off_screen, partner, Layout, Link, LinkLook, LinkRow,
    ListWindow, Measures, RowLook, Side,
};
use crate::manager_window::{scroll_style, SCROLL_BAR, SCROLL_TO_CONTENTS};
use crate::tooltips::ResponseTooltipExt;

/// What the user has picked: one row of either list, or one link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    /// A row on `Side`, by its index in that list.
    Row(Side, usize),
    /// A link, by its index in the link slice.
    Link(usize),
}

/// What the caller keeps between frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkListsState {
    /// The row or link the user picked, if any.
    pub picked: Option<Picked>,
    /// Scroll offsets to apply on the next show: `[left, right]`.
    pending: [Option<f32>; 2],
    /// Last frame's windows: `[left, right]`.
    last: [Option<ListWindow>; 2],
}

/// The list index for `side`: 0 for the left list, 1 for the right.
fn slot(side: Side) -> usize {
    match side {
        Side::Left => 0,
        Side::Right => 1,
    }
}

impl LinkListsState {
    /// Last frame's windows `[left, right]`, or `None` for a list not yet shown.
    pub fn windows(&self) -> [Option<ListWindow>; 2] {
        self.last
    }

    /// Asks the list on `side` to center `row` on the next show. Does nothing
    /// before the first shown frame.
    pub fn scroll_to_center(&mut self, side: Side, row: usize) {
        let i = slot(side);
        if let Some(window) = self.last[i] {
            self.pending[i] = Some(window.offset_to_center(row));
        }
    }

    /// Asks the list on `side` to scroll the least that shows the whole `row`.
    /// Does nothing before the first shown frame.
    pub fn reveal(&mut self, side: Side, row: usize) {
        let i = slot(side);
        if let Some(window) = self.last[i] {
            self.pending[i] = Some(window.offset_to_reveal(row));
        }
    }

    /// Show Match. For a picked row, centers its first partner in the other
    /// list and returns that side and row. For a picked link, centers both of
    /// its ends and returns the right end. Returns `None` when nothing is picked
    /// or there is no partner.
    pub fn show_match(&mut self, links: &[Link]) -> Option<(Side, usize)> {
        match self.picked? {
            Picked::Row(side, index) => {
                let row = partner(links, side, index)?;
                self.scroll_to_center(side.other(), row);
                Some((side.other(), row))
            }
            Picked::Link(k) => {
                let link = *links.get(k)?;
                self.scroll_to_center(Side::Left, link.left);
                self.scroll_to_center(Side::Right, link.right);
                Some((Side::Right, link.right))
            }
        }
    }
}

/// A two-list widget for one frame: the rows, the links, and the look.
pub struct LinkLists<'a> {
    id: u64,
    left: &'a [LinkRow],
    right: &'a [LinkRow],
    links: &'a [Link],
    measures: Option<Measures>,
    follow: bool,
}

impl<'a> LinkLists<'a> {
    /// A widget with the given id salt and rows. Follow is on by default.
    pub fn new(
        id_salt: impl Hash,
        left: &'a [LinkRow],
        right: &'a [LinkRow],
        links: &'a [Link],
    ) -> Self {
        // egui::Id::new wants Debug too, so hash the salt to a number here.
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        id_salt.hash(&mut hasher);
        Self {
            id: hasher.finish(),
            left,
            right,
            links,
            measures: None,
            follow: true,
        }
    }

    /// Sizes to use, already scaled. The default is
    /// `Measures::default()` scaled by the current text scale.
    pub fn measures(mut self, m: Measures) -> Self {
        self.measures = Some(m);
        self
    }

    /// When on (the default), picking a row scrolls the other list so the
    /// row's first partner lines up with it.
    pub fn follow(mut self, on: bool) -> Self {
        self.follow = on;
        self
    }

    /// Draws the widget in the space `ui` has left, handles clicks, and
    /// returns what this frame drew.
    pub fn show(self, ui: &mut egui::Ui, state: &mut LinkListsState) -> LinkListsResponse {
        let id = ui.make_persistent_id(self.id);
        let rect = ui.available_rect_before_wrap();
        let scale = crate::theme::current_text_scale(ui);
        let m = self
            .measures
            .unwrap_or_else(|| Measures::default().scaled(scale));
        let font = egui::TextStyle::Body.resolve(ui.style());
        let colors = LinkColors::for_ui(ui);

        let width = rect.width().max(0.0);
        let gap_w = m.gap_width.clamp(width * 0.15, width * 0.5);
        let col_w = (width - gap_w) / 2.0;
        let left_col = Rect::from_min_max(rect.min, pos2(rect.left() + col_w, rect.bottom()));
        let right_col = Rect::from_min_max(pos2(rect.right() - col_w, rect.top()), rect.max);
        let gap = Rect::from_min_max(
            pos2(left_col.right(), rect.top()),
            pos2(right_col.left(), rect.bottom()),
        );

        let shared = Shared {
            id,
            m,
            scale,
            font: font.clone(),
            colors,
            links: self.links,
            picked: state.picked,
        };

        // Lists. Each one reports a row click; the first click this frame wins.
        let mut clicked: [Option<usize>; 2] = [None, None];
        let pending_left = state.pending[0].take();
        let pending_right = state.pending[1].take();
        let left_window = show_list(
            ui,
            Side::Left,
            left_col,
            self.left,
            &shared,
            pending_left,
            &mut clicked[0],
        );
        let right_window = show_list(
            ui,
            Side::Right,
            right_col,
            self.right,
            &shared,
            pending_right,
            &mut clicked[1],
        );
        let windows = [left_window, right_window];

        let mut picked_changed = false;
        if let Some(index) = clicked[0] {
            state.picked = Some(Picked::Row(Side::Left, index));
            picked_changed = true;
        } else if let Some(index) = clicked[1] {
            state.picked = Some(Picked::Row(Side::Right, index));
            picked_changed = true;
        }

        // Lines, unpicked first so the picked one draws on top.
        let layout = lay_out(self.links, &left_window, &right_window, gap);
        let painter = ui
            .painter()
            .with_clip_rect(gap.expand2(vec2(m.node_radius, 0.0)));
        for pass_picked in [false, true] {
            for (k, path) in &layout.paths {
                let picked = link_picked(state.picked, self.links, *k);
                if picked == pass_picked {
                    paint_path(&painter, path, self.links[*k].look, picked, &colors, &m);
                }
            }
        }

        // Gap: first the gap itself, then the counts, so the counts win.
        let gap_response = ui.interact(gap, id.with("gap"), Sense::click());
        let anchor_x = gap.center().x;
        let above = paint_more(
            &painter,
            pos2(anchor_x, gap.top() + font.size),
            layout.more_above,
            true,
            &colors,
            font.clone(),
        );
        let below = paint_more(
            &painter,
            pos2(anchor_x, gap.bottom() - font.size),
            layout.more_below,
            false,
            &colors,
            font.clone(),
        );
        let mut count_clicked = false;
        for (block, up, name) in [(above, true, "more_above"), (below, false, "more_below")] {
            if block.is_positive() {
                let response = ui.interact(block, id.with(name), Sense::click());
                if response.clicked() {
                    count_clicked = true;
                    if let Some((side, row)) =
                        nearest_off_screen(self.links, &left_window, &right_window, up)
                    {
                        state.scroll_to_center(side, row);
                    }
                }
            }
        }
        if !count_clicked && gap_response.clicked() {
            let new = gap_response
                .interact_pointer_pos()
                .and_then(|p| hit(&layout, p, m.hit_tolerance))
                .map(Picked::Link);
            if new != state.picked {
                picked_changed = true;
            }
            state.picked = new;
        }

        // Follow: the other list lines up the picked row's first partner.
        if picked_changed && self.follow {
            if let Some(Picked::Row(side, index)) = state.picked {
                if let Some(partner_row) = partner(self.links, side, index) {
                    let this = windows[slot(side)];
                    let other = slot(side.other());
                    state.pending[other] =
                        Some(windows[other].offset_to_align(partner_row, this.row_center_y(index)));
                    ui.ctx().request_repaint();
                }
            }
        }

        state.last = [Some(left_window), Some(right_window)];
        let response = ui.allocate_rect(rect, Sense::hover());
        LinkListsResponse {
            response,
            picked_changed,
            layout,
            windows,
        }
    }
}

/// What one frame of [`LinkLists::show`] produced.
#[derive(Clone, Debug)]
pub struct LinkListsResponse {
    /// The whole area the widget filled.
    pub response: egui::Response,
    /// Whether the picked row or link changed this frame by a click.
    pub picked_changed: bool,
    /// This frame's paths and counts.
    pub layout: Layout,
    /// This frame's windows: `[left, right]`.
    pub windows: [ListWindow; 2],
}

/// Values every list needs in one frame.
struct Shared<'b> {
    id: egui::Id,
    m: Measures,
    scale: f32,
    font: FontId,
    colors: LinkColors,
    links: &'b [Link],
    picked: Option<Picked>,
}

/// Draws one scrolling list in `col`, reports a row click in `clicked`, and
/// returns the list's window for this frame.
fn show_list(
    ui: &mut egui::Ui,
    side: Side,
    col: Rect,
    rows: &[LinkRow],
    shared: &Shared<'_>,
    pending: Option<f32>,
    clicked: &mut Option<usize>,
) -> ListWindow {
    let side_number = slot(side);
    let m = shared.m;
    let bar_room = (SCROLL_BAR + SCROLL_TO_CONTENTS) * shared.scale;
    let (x0, x1) = match side {
        Side::Left => (col.left() + bar_room, col.right()),
        Side::Right => (col.left(), col.right() - bar_room),
    };
    let row_w = (x1 - x0).max(0.0);

    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(col)
            .id_salt(shared.id.with(("column", side_number))),
    );
    scroll_style(&mut child, shared.scale);

    let mut area = egui::ScrollArea::vertical()
        .id_salt(shared.id.with(("scroll", side_number)))
        .auto_shrink([false, false]);
    if side == Side::Left {
        // The bar sits on the outer (left) edge of the left column.
        area = area.scroll_bar_rect(Rect::from_min_max(
            col.left_top(),
            pos2(col.left() + SCROLL_BAR * shared.scale, col.bottom()),
        ));
    }
    if let Some(offset) = pending {
        area = area.vertical_scroll_offset(offset);
    }

    area.show_viewport(&mut child, |ui, viewport| {
        ui.set_min_height(rows.len() as f32 * m.row_step);
        let window = ListWindow {
            top: ui.clip_rect().top(),
            height: viewport.height(),
            offset: viewport.min.y,
            step: m.row_step,
            row_height: m.row_height,
            count: rows.len(),
        };
        for i in window.on_screen() {
            let row = &rows[i];
            let row_rect =
                Rect::from_min_size(pos2(x0, window.row_top(i)), vec2(row_w, m.row_height));
            let response = ui.interact(row_rect, shared.id.with((side_number, i)), Sense::click());
            if response.clicked() {
                *clicked = Some(i);
            }
            let response = if row_is_cut(ui.painter(), row, shared, row_w) {
                response.hover_hint(row.text.clone())
            } else {
                response
            };
            paint_row(
                ui.painter(),
                &RowPaint {
                    row,
                    rect: row_rect,
                    node: node_of(shared.links, side, i, row),
                    picked: row_picked(shared.picked, shared.links, side, i),
                    hovered: response.hovered(),
                },
                &shared.colors,
                &m,
                shared.font.clone(),
            );
        }
        window
    })
    .inner
}

/// Whether the row's text is wider than the room `paint_row` leaves for it.
fn row_is_cut(painter: &Painter, row: &LinkRow, shared: &Shared<'_>, row_w: f32) -> bool {
    let tag_room = match &row.tag {
        Some(tag) => {
            painter
                .layout_no_wrap(tag.clone(), shared.font.clone(), shared.colors.muted_text)
                .size()
                .x
                + shared.m.text_pad
        }
        None => 0.0,
    };
    let room = (row_w - 2.0 * shared.m.text_pad - tag_room).max(0.0);
    let text_width = painter
        .layout_no_wrap(row.text.clone(), shared.font.clone(), shared.colors.text)
        .size()
        .x;
    text_width > room
}

/// Whether row `index` of `side` is picked: it is the picked row, or it is an
/// end of the picked link.
fn row_picked(picked: Option<Picked>, links: &[Link], side: Side, index: usize) -> bool {
    match picked {
        Some(Picked::Row(s, i)) => s == side && i == index,
        Some(Picked::Link(k)) => links.get(k).is_some_and(|link| {
            let row = match side {
                Side::Left => link.left,
                Side::Right => link.right,
            };
            row == index
        }),
        None => false,
    }
}

/// Whether link `k` is picked: it is the picked link, or it touches the picked row.
fn link_picked(picked: Option<Picked>, links: &[Link], k: usize) -> bool {
    match picked {
        Some(Picked::Link(p)) => p == k,
        Some(Picked::Row(side, index)) => links_of(links, side, index).contains(&k),
        None => false,
    }
}

/// The node drawn on row `index` of `side`: the look of its first link, else
/// the row's own look for a confirmed or proposed row, else no node.
fn node_of(links: &[Link], side: Side, index: usize, row: &LinkRow) -> Option<(Side, LinkLook)> {
    if let Some(&k) = links_of(links, side, index).first() {
        return Some((side, links[k].look));
    }
    match row.look {
        RowLook::Confirmed => Some((side, LinkLook::Confirmed)),
        RowLook::Proposed => Some((side, LinkLook::Proposed)),
        RowLook::Unlinked | RowLook::Plain => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link_lists::{cubic_point, distance_to_curve, Path, Place};
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Visuals};

    /// One test context kept across frames, with the data: 100 rows per list.
    struct Harness {
        ctx: egui::Context,
        left: Vec<LinkRow>,
        right: Vec<LinkRow>,
        links: Vec<Link>,
    }

    impl Harness {
        fn new() -> Self {
            let ctx = egui::Context::default();
            ctx.set_visuals(Visuals::dark());
            Self {
                ctx,
                left: (0..100)
                    .map(|i| LinkRow::new(format!("Row L{i:03}")))
                    .collect(),
                right: (0..100)
                    .map(|i| LinkRow::new(format!("Row R{i:03}")))
                    .collect(),
                links: (0..100)
                    .map(|i| Link {
                        left: i,
                        right: (i * 7) % 100,
                        look: if i % 2 == 0 {
                            LinkLook::Confirmed
                        } else {
                            LinkLook::Proposed
                        },
                    })
                    .collect(),
            }
        }

        /// Runs one frame with `events` and returns what the widget produced.
        fn frame(&self, events: Vec<Event>, state: &mut LinkListsState) -> LinkListsResponse {
            let mut out = None;
            self.ctx
                .run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 400.0))),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        out = Some(
                            LinkLists::new("t", &self.left, &self.right, &self.links)
                                .show(ui, state),
                        );
                    },
                )
                .drop_without_applying_deltas();
            out.expect("the frame ran")
        }

        /// A click at `p`: move, press, then release. Returns the release frame.
        fn click(&self, p: Pos2, state: &mut LinkListsState) -> LinkListsResponse {
            self.frame(vec![Event::PointerMoved(p)], state);
            let press = |pressed| Event::PointerButton {
                pos: p,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![press(true)], state);
            self.frame(vec![press(false)], state)
        }
    }

    #[test]
    fn only_rows_on_screen_get_lines() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        let r = h.frame(vec![], &mut s);
        assert!(r.layout.paths.len() < h.links.len());
        for (k, _) in &r.layout.paths {
            let link = h.links[*k];
            let on = r.windows[0].place(link.left) == Place::On
                || r.windows[1].place(link.right) == Place::On;
            assert!(on, "link {k} has no end on screen");
        }
        let shown = r.windows[0].on_screen().len();
        assert!((12..=16).contains(&shown), "{shown} rows on screen");
    }

    #[test]
    fn picking_a_row_lines_up_its_partner() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        let warm = h.frame(vec![], &mut s);
        let p = pos2(150.0, warm.windows[0].row_center_y(2));
        h.click(p, &mut s);
        h.frame(vec![], &mut s);
        let r = h.frame(vec![], &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 2)));
        let partner_row = partner(&h.links, Side::Left, 2).expect("row 2 has a partner");
        let diff = (r.windows[1].row_center_y(partner_row) - r.windows[0].row_center_y(2)).abs();
        assert!(diff < 1.0, "partner is {diff} points off the picked row");
    }

    #[test]
    fn show_match_centers_the_partner() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        s.picked = Some(Picked::Row(Side::Left, 5));
        assert_eq!(s.show_match(&h.links), Some((Side::Right, 35)));
        h.frame(vec![], &mut s);
        let r = h.frame(vec![], &mut s);
        let middle = r.windows[1].top + r.windows[1].height / 2.0;
        let diff = (r.windows[1].row_center_y(35) - middle).abs();
        assert!(diff < 1.0, "partner is {diff} points off the middle");
    }

    #[test]
    fn clicking_a_line_picks_it_and_clicking_empty_gap_clears() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        let r = h.frame(vec![], &mut s);
        let (k, path) = r
            .layout
            .paths
            .iter()
            .find(|(_, p)| matches!(p, Path::Line(_)))
            .copied()
            .expect("a line is on screen");
        h.click(cubic_point(path.points(), 0.5), &mut s);
        assert_eq!(s.picked, Some(Picked::Link(k)));

        let empty = (40..360)
            .step_by(5)
            .flat_map(|y| (310..590).step_by(5).map(move |x| pos2(x as f32, y as f32)))
            .find(|p| {
                r.layout
                    .paths
                    .iter()
                    .all(|(_, path)| distance_to_curve(*p, path.points()) > 20.0)
            })
            .expect("the gap has a point clear of every line");
        h.click(empty, &mut s);
        assert_eq!(s.picked, None);
    }

    #[test]
    fn clicking_more_below_brings_that_row_into_view() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        let warm = h.frame(vec![], &mut s);
        assert!(warm.layout.more_below > 0, "no stub runs down");
        let (side, row) = nearest_off_screen(&h.links, &warm.windows[0], &warm.windows[1], false)
            .expect("a partner lies below");
        let size = egui::TextStyle::Body
            .resolve(&h.ctx.style_of(egui::Theme::Dark))
            .size;
        h.click(pos2(450.0, 400.0 - size), &mut s);
        let r = h.frame(vec![], &mut s);
        let window = r.windows[slot(side)];
        assert_eq!(
            window.place(row),
            Place::On,
            "row {row} is still off screen"
        );
    }

    #[test]
    fn a_link_to_a_missing_row_does_not_panic() {
        let mut h = Harness::new();
        h.links.push(Link {
            left: 500,
            right: 0,
            look: LinkLook::Confirmed,
        });
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        let r = h.frame(vec![], &mut s);
        assert!(r.layout.paths.iter().all(|(k, _)| *k != 100));
    }
}
