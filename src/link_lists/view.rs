//! The interactive two-list widget: draws both scrolling lists, the links
//! between them, and the "N more above" and "N more below" counts, and takes
//! clicks and arrow keys on the rows, lines, and counts.
//!
//! The caller keeps a [`LinkListsState`] between frames. It holds the picked
//! row or link and the scroll requests that the next frame applies. Each frame
//! the caller passes the rows, the links, and the state to [`LinkLists::show`]
//! and reads back the [`LinkListsResponse`].
//!
//! Keyboard: each list is one Tab stop. With a list focused, Up and Down move
//! the pick, Page Up and Page Down move a window of rows, Home and End go to
//! the ends, Space toggles the pick of the cursor row, and Enter follows the
//! cursor row to its first partner on the other list.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use egui::{pos2, vec2, FontId, Key, Modifiers, Painter, Rect, Role, Sense, Stroke, StrokeKind, UiBuilder, WidgetInfo};

use super::paint::{paint_more, paint_node, paint_path, paint_row, LinkColors, RowPaint};
use super::{
    hit, lay_out_indexed, nearest_off_screen_indexed, partner, Layout, Link, RowLinkIndex, LinkLook,
    LinkRow, ListWindow, Measures, RowLook, Side,
};
use crate::list_nav;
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
#[derive(Clone, Debug, Default)]
pub struct LinkListsState {
    /// The row or link the user picked, if any.
    pub picked: Option<Picked>,
    /// Scroll offsets to apply on the next show: `[left, right]`.
    pending: [Option<f32>; 2],
    /// Last frame's windows: `[left, right]`.
    last: [Option<ListWindow>; 2],
    /// The keyboard cursor row of each list: `[left, right]`.
    cursor: [Option<usize>; 2],
    /// The context of the last show, so a scroll asked for between frames
    /// can ask for the frame that applies it.
    ctx: Option<egui::Context>,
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
    /// before the first shown frame. The next [`LinkLists::show`] applies it,
    /// and this asks the context for a repaint so that frame comes at once.
    pub fn scroll_to_center(&mut self, side: Side, row: usize) {
        let i = slot(side);
        if let Some(window) = self.last[i] {
            self.pending[i] = Some(window.offset_to_center(row));
            self.request_repaint();
        }
    }

    /// Asks the list on `side` to scroll the least that shows the whole `row`.
    /// Does nothing before the first shown frame. The next [`LinkLists::show`]
    /// applies it, and this asks the context for a repaint so that frame comes
    /// at once.
    pub fn reveal(&mut self, side: Side, row: usize) {
        let i = slot(side);
        if let Some(window) = self.last[i] {
            self.pending[i] = Some(window.offset_to_reveal(row));
            self.request_repaint();
        }
    }

    /// Asks the context of the last show for a frame, when it has one.
    fn request_repaint(&self) {
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    /// Picks row `row` of `side`: the one way a click, an arrow key, Space or
    /// Enter picks a row. It makes the row the keyboard cursor, scrolls its
    /// list the least that shows it, and, when `follow` is on and the row has a
    /// partner, lines the other list's partner up with it. Scrolling applies on
    /// the next show. Before the first shown frame it only sets the pick and
    /// the cursor.
    pub fn pick(&mut self, side: Side, row: usize, index: &RowLinkIndex, links: &[Link], follow: bool) {
        let s = slot(side);
        self.picked = Some(Picked::Row(side, row));
        self.cursor[s] = Some(row);
        let Some(last) = self.last[s] else {
            return;
        };
        let revealed = last.offset_to_reveal(row);
        self.pending[s] = Some(revealed);
        self.request_repaint();
        if !follow {
            return;
        }
        let Some(partner_row) = index.partner(links, side, row) else {
            return;
        };
        let other = slot(side.other());
        if let Some(other_last) = self.last[other] {
            // The picked row's center once this list has scrolled to `revealed`.
            let moved = ListWindow {
                offset: revealed,
                ..last
            };
            self.pending[other] =
                Some(other_last.offset_to_align(partner_row, moved.row_center_y(row)));
        }
    }

    /// The row the keyboard acts on in `side`: its cursor, else the picked row
    /// when that row is on this side.
    fn cursor_row(&self, side: Side) -> Option<usize> {
        self.cursor[slot(side)].or(match self.picked {
            Some(Picked::Row(s, row)) if s == side => Some(row),
            _ => None,
        })
    }

    /// Show Match. For a picked row, centers its first partner in the other
    /// list and returns that side and row. For a picked link, centers both of
    /// its ends and returns the right end. Returns `None` when nothing is picked
    /// or there is no partner. The scroll applies on the next frame, and this
    /// asks for that frame at once.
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
    index: Option<&'a RowLinkIndex>,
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
            index: None,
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

    /// The link index for `links`, built once by the caller. Build it when the
    /// links change, not every frame. Without it the widget builds one each
    /// frame, which costs every link.
    pub fn index(mut self, index: &'a RowLinkIndex) -> Self {
        self.index = Some(index);
        self
    }

    /// Draws the widget in the space `ui` has left, handles clicks and keys,
    /// and returns what this frame drew.
    pub fn show(self, ui: &mut egui::Ui, state: &mut LinkListsState) -> LinkListsResponse {
        // A pick set from outside (the host, a line click, a gap click) also
        // moves the keyboard cursor, so arrows continue from the picked row.
        if let Some(Picked::Row(side, row)) = state.picked {
            state.cursor[slot(side)] = Some(row);
        }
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
        let cols = [left_col, right_col];

        // The caller's index when it matches these links. Otherwise a cached
        // index in egui's memory: rebuilt once per change, not every frame.
        let (left_len, right_len) = (self.left.len(), self.right.len());
        let owned: Arc<RowLinkIndex>;
        let index: &RowLinkIndex = match self
            .index
            .filter(|index| index.matches(self.links, left_len, right_len))
        {
            Some(index) => index,
            None => {
                let key = id.with("link_index");
                let cached: Option<Arc<RowLinkIndex>> = ui.data(|d| d.get_temp(key));
                owned = match cached {
                    Some(index) if index.matches(self.links, left_len, right_len) => index,
                    _ => {
                        let fresh =
                            Arc::new(RowLinkIndex::new(self.links, left_len, right_len));
                        ui.data_mut(|d| d.insert_temp(key, Arc::clone(&fresh)));
                        fresh
                    }
                };
                &*owned
            }
        };
        let rows_of = |side: Side| match side {
            Side::Left => self.left,
            Side::Right => self.right,
        };
        state.ctx = Some(ui.ctx().clone());

        // One Tab stop per list. Focusable, but it paints nothing and takes no clicks.
        let list_ids = [id.with(("list", 0usize)), id.with(("list", 1usize))];
        let list_stops = [
            ui.interact(left_col, list_ids[0], Sense::focusable_noninteractive()),
            ui.interact(right_col, list_ids[1], Sense::focusable_noninteractive()),
        ];

        // Keys for the focused list. They use last frame's windows and this
        // frame's pick, and a pick scrolls in this same frame.
        let before = state.picked;
        for side in [Side::Left, Side::Right] {
            let s = slot(side);
            if !list_stops[s].has_focus() {
                continue;
            }
            // Up and Down belong to the list, so they never move focus to a
            // neighbor. Left and Right stay free: they move between the lists.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    list_ids[s],
                    egui::EventFilter {
                        vertical_arrows: true,
                        ..Default::default()
                    },
                )
            });
            let count = rows_of(side).len();
            let keys = list_nav::consume_keys(ui);
            let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            let space = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space));
            if keys.any() && count > 0 {
                let nav: Vec<usize> = (0..count).collect();
                let page = state
                    .last[s]
                    .map_or(1, |w| (w.height / w.step).floor().max(1.0) as isize);
                if let Some(row) = list_nav::apply(&nav, state.cursor_row(side), keys, page) {
                    state.pick(side, row, index, self.links, self.follow);
                }
            }
            if enter {
                if let Some(row) = state.cursor_row(side) {
                    if let Some(partner_row) = index.partner(self.links, side, row) {
                        // Follow: the partner is picked and centered, and the
                        // row it came from lines up with it.
                        let other = side.other();
                        let o = slot(other);
                        state.pick(other, partner_row, index, self.links, false);
                        state.scroll_to_center(other, partner_row);
                        if let Some(other_last) = state.last[o] {
                            let centered = ListWindow {
                                offset: other_last.offset_to_center(partner_row),
                                ..other_last
                            };
                            let y = centered.row_center_y(partner_row);
                            if let Some(this_last) = state.last[s] {
                                state.pending[s] = Some(this_last.offset_to_align(row, y));
                            }
                        }
                        ui.memory_mut(|m| m.request_focus(list_ids[o]));
                    }
                }
            }
            if space {
                if let Some(row) = state.cursor_row(side) {
                    if state.picked == Some(Picked::Row(side, row)) {
                        state.picked = None;
                    } else {
                        state.pick(side, row, index, self.links, self.follow);
                    }
                }
            }
        }
        let focused = [list_stops[0].has_focus(), list_stops[1].has_focus()];

        let shared = Shared {
            id,
            m,
            scale,
            font: font.clone(),
            colors,
            index,
            picked: state.picked,
        };

        // Lists. Each one reports a row click; the first click this frame wins.
        let mut clicked: [Option<usize>; 2] = [None, None];
        let pending_left = state.pending[0].take();
        let pending_right = state.pending[1].take();
        let ring = [0, 1].map(|s| {
            if focused[s] {
                state.cursor_row(if s == 0 { Side::Left } else { Side::Right })
            } else {
                None
            }
        });
        let left_window = show_list(
            ui,
            Side::Left,
            left_col,
            self.left,
            &shared,
            pending_left,
            ring[0],
            &mut clicked[0],
        );
        let right_window = show_list(
            ui,
            Side::Right,
            right_col,
            self.right,
            &shared,
            pending_right,
            ring[1],
            &mut clicked[1],
        );
        let windows = [left_window, right_window];
        state.last = [Some(left_window), Some(right_window)];
        left_bar(
            ui,
            id,
            left_col,
            &left_window,
            scale,
            &mut state.pending[0],
        );

        for side in [Side::Left, Side::Right] {
            if let Some(row) = clicked[slot(side)] {
                state.pick(side, row, index, self.links, self.follow);
                ui.memory_mut(|m| m.request_focus(list_ids[slot(side)]));
                break;
            }
        }

        // Lines, unpicked first so the picked one draws on top.
        let layout = lay_out_indexed(self.links, index, &left_window, &right_window, gap);
        let painter = ui
            .painter()
            .with_clip_rect(gap.expand2(vec2(m.node_radius, 0.0)));
        for pass_picked in [false, true] {
            for (k, path) in &layout.paths {
                let picked = link_picked(state.picked, index, *k);
                if picked == pass_picked {
                    if let Some(link) = self.links.get(*k) {
                        paint_path(&painter, path, link.look, picked, &colors, &m);
                    }
                }
            }
        }

        // Node rings: painted over the gap, not inside each scroll area, so a
        // ring at the gap's edge is whole.
        let node_painter = ui.painter().with_clip_rect(Rect::from_min_max(
            pos2(gap.left() - m.node_radius - 1.0, rect.top()),
            pos2(gap.right() + m.node_radius + 1.0, rect.bottom()),
        ));
        for side in [Side::Left, Side::Right] {
            let window = windows[slot(side)];
            let rows = rows_of(side);
            let x = match side {
                Side::Left => gap.left(),
                Side::Right => gap.right(),
            };
            for i in window.on_screen() {
                let Some(link_row) = rows.get(i) else {
                    continue;
                };
                if let Some((_, look)) = node_of(index, self.links, side, i, link_row) {
                    paint_node(
                        &node_painter,
                        pos2(x, window.row_center_y(i)),
                        look,
                        &colors,
                        &m,
                    );
                }
            }
        }

        // Gap: first the gap itself, then the counts, so the counts win.
        let gap_response = ui.interact(gap, id.with("gap"), Sense::CLICK);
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
                let response = ui.interact(block, id.with(name), Sense::CLICK);
                if response.clicked() {
                    count_clicked = true;
                    if let Some((side, row)) = nearest_off_screen_indexed(
                        self.links,
                        index,
                        &left_window,
                        &right_window,
                        up,
                    ) {
                        state.scroll_to_center(side, row);
                    }
                }
            }
        }
        if !count_clicked && gap_response.clicked() {
            state.picked = gap_response
                .interact_pointer_pos()
                .and_then(|p| hit(&layout, p, m.hit_tolerance))
                .map(Picked::Link);
        }

        // Focus rings, and an accessible name for each list.
        for side in [Side::Left, Side::Right] {
            let s = slot(side);
            let focus_now = list_stops[s].has_focus();
            if focus_now {
                ui.painter().rect_stroke(
                    cols[s].shrink(1.0),
                    m.corner,
                    Stroke::new(1.0, colors.focus),
                    StrokeKind::Inside,
                );
            }
            let name = state
                .cursor_row(side)
                .and_then(|row| rows_of(side).get(row))
                .map_or(String::new(), |row| row.text.clone());
            list_stops[s].widget_info(|| WidgetInfo::labeled(Role::List, true, name.clone()));
        }

        if state.pending.iter().any(Option::is_some) {
            // The scroll applies on the next frame; ask for that frame now.
            ui.ctx().request_repaint();
        }

        let response = ui.allocate_rect(rect, Sense::hover());
        LinkListsResponse {
            response,
            picked_changed: state.picked != before,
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
    /// Whether the picked row or link changed this frame, by a click, a key, or a count.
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
    index: &'b RowLinkIndex,
    picked: Option<Picked>,
}

/// Draws one scrolling list in `col`, reports a row click in `clicked`, and
/// returns the list's window for this frame. `ring_row` is the keyboard cursor
/// row to outline, when the list has the focus.
#[allow(clippy::too_many_arguments)]
fn show_list(
    ui: &mut egui::Ui,
    side: Side,
    col: Rect,
    rows: &[LinkRow],
    shared: &Shared<'_>,
    pending: Option<f32>,
    ring_row: Option<usize>,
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
        // egui always draws its bar on the right of the content, so the left
        // list hides it and `left_bar` paints one on the outer (left) edge.
        area = area.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
    }
    if let Some(offset) = pending {
        area = area.vertical_scroll_offset(offset);
    }

    area.show_viewport(&mut child, |ui, viewport| {
        ui.set_min_height(rows.len() as f32 * m.row_step);
        // The content starts `offset` above the viewport, so its top plus the
        // offset is the window's top, even inside another scroll area.
        let window = ListWindow {
            top: ui.max_rect().top() + viewport.min.y,
            height: viewport.height(),
            offset: viewport.min.y,
            step: m.row_step,
            row_height: m.row_height,
            count: rows.len(),
        };
        for i in window.on_screen() {
            let Some(row) = rows.get(i) else {
                continue;
            };
            let row_rect =
                Rect::from_min_size(pos2(x0, window.row_top(i)), vec2(row_w, m.row_height));
            let response =
                ui.interact(row_rect, shared.id.with((side_number, i)), Sense::CLICK);
            if response.clicked() {
                *clicked = Some(i);
            }
            let response = if row_is_cut(ui.painter(), row, shared, row_w) {
                response.hover_hint(row.text.clone())
            } else {
                response
            };
            // Nodes are painted over the gap by the caller, not here.
            paint_row(
                ui.painter(),
                &RowPaint {
                    row,
                    rect: row_rect,
                    node: None,
                    picked: row_picked(shared.picked, shared.index, side, i),
                    hovered: response.hovered(),
                },
                &shared.colors,
                &m,
                shared.font.clone(),
            );
            if ring_row == Some(i) {
                ui.painter().rect_stroke(
                    row_rect.expand(2.0),
                    m.corner,
                    Stroke::new(1.0, shared.colors.focus),
                    StrokeKind::Outside,
                );
            }
        }
        window
    })
    .inner
}

/// The left list's scroll bar: a strip on the list's outer (left) edge, painted
/// only when the content is taller than the window. A drag on the strip moves
/// the list by the pointer's movement; a click on the track outside the handle
/// pages one window toward the click. Writes the new offset to `pending` for
/// the next frame.
fn left_bar(
    ui: &mut egui::Ui,
    id: egui::Id,
    col: Rect,
    window: &ListWindow,
    scale: f32,
    pending: &mut Option<f32>,
) {
    if window.content_height() <= window.height {
        return;
    }
    let bar = Rect::from_min_max(
        pos2(col.left(), col.top()),
        pos2(col.left() + SCROLL_BAR * scale, col.bottom()),
    );
    let response = ui.interact(bar, id.with("left_bar"), Sense::CLICK | Sense::DRAG);
    let handle = bar_handle(bar, window, 24.0 * scale);
    let max = window.max_offset();
    let spare = bar.height() - handle.height();
    if response.dragged() && spare > 0.0 {
        let per_point = max / spare;
        *pending = Some((window.offset + response.drag_delta().y * per_point).clamp(0.0, max));
    } else if response.clicked() {
        if let Some(p) = response.interact_pointer_pos() {
            if !handle.contains(p) {
                let step = if p.y < handle.top() {
                    -window.height
                } else {
                    window.height
                };
                *pending = Some((window.offset + step).clamp(0.0, max));
            }
        }
    }

    let painter = ui.painter();
    let active = response.hovered() || response.dragged();
    match crate::interface_tokens::theme_colors(ui) {
        Some(c) => {
            painter.rect_filled(bar, bar.width() / 2.0, c.well);
            let grip = if active { c.text_label } else { c.grip };
            painter.rect_filled(handle, bar.width() / 2.0, grip);
        }
        None => {
            let visuals = ui.visuals();
            painter.rect_filled(bar, bar.width() / 2.0, visuals.extreme_bg_color);
            painter.rect_filled(handle, bar.width() / 2.0, visuals.weak_text_color());
        }
    }
}

/// The handle of a scroll bar drawn in `track`, for `window`. Its length is the
/// share of the content the window shows, but never under `min_len` or over the
/// track. At offset 0 it sits at the track's top; at the largest offset, at the
/// bottom.
fn bar_handle(track: Rect, window: &ListWindow, min_len: f32) -> Rect {
    let track_h = track.height().max(0.0);
    let content = window.content_height();
    let share = if content > 0.0 {
        track_h * window.height / content
    } else {
        track_h
    };
    let len = share.max(min_len).min(track_h);
    let max = window.max_offset();
    let t = if max > 0.0 {
        (window.offset / max).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let top = track.top() + (track_h - len) * t;
    Rect::from_min_size(pos2(track.left(), top), vec2(track.width(), len))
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

/// Whether row `row` of `side` is picked: it is the picked row, or it is an
/// end of the picked link. Looks only at the row's own links.
fn row_picked(picked: Option<Picked>, index: &RowLinkIndex, side: Side, row: usize) -> bool {
    match picked {
        Some(Picked::Row(s, i)) => s == side && i == row,
        Some(Picked::Link(k)) => index.of(side, row).contains(&k),
        None => false,
    }
}

/// Whether link `k` is picked: it is the picked link, or it touches the picked row.
fn link_picked(picked: Option<Picked>, index: &RowLinkIndex, k: usize) -> bool {
    match picked {
        Some(Picked::Link(p)) => p == k,
        Some(Picked::Row(side, row)) => index.of(side, row).contains(&k),
        None => false,
    }
}

/// The node drawn on row `row` of `side`: the look of its first link, else
/// the row's own look for a confirmed or proposed row, else no node.
fn node_of(
    index: &RowLinkIndex,
    links: &[Link],
    side: Side,
    row: usize,
    link_row: &LinkRow,
) -> Option<(Side, LinkLook)> {
    if let Some(link) = index.of(side, row).first().and_then(|&k| links.get(k)) {
        return Some((side, link.look));
    }
    match link_row.look {
        RowLook::Confirmed => Some((side, LinkLook::Confirmed)),
        RowLook::Proposed => Some((side, LinkLook::Proposed)),
        RowLook::Unlinked | RowLook::Plain => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interface_tokens::InterfaceColors;
    use std::time::Duration;
    use crate::link_lists::{cubic_point, distance_to_curve, Path, Place};
    use egui::epaint::ClippedShape;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Visuals};

    /// One test context kept across frames, with the data: 100 rows per list.
    struct Harness {
        ctx: egui::Context,
        left: Vec<LinkRow>,
        right: Vec<LinkRow>,
        links: Vec<Link>,
        index: RowLinkIndex,
    }

    impl Harness {
        fn new() -> Self {
            let ctx = egui::Context::default();
            ctx.set_visuals(Visuals::dark());
            let links: Vec<Link> = (0..100)
                .map(|i| Link {
                    left: i,
                    right: (i * 7) % 100,
                    look: if i % 2 == 0 {
                        LinkLook::Confirmed
                    } else {
                        LinkLook::Proposed
                    },
                })
                .collect();
            let index = RowLinkIndex::new(&links, 100, 100);
            Self {
                ctx,
                left: (0..100)
                    .map(|i| LinkRow::new(format!("Row L{i:03}")))
                    .collect(),
                right: (0..100)
                    .map(|i| LinkRow::new(format!("Row R{i:03}")))
                    .collect(),
                links,
                index,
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
                                .index(&self.index)
                                .show(ui, state),
                        );
                    },
                )
                .drop_without_applying_deltas();
            out.expect("the frame ran")
        }

        /// Runs one frame and returns the shapes it painted, for paint checks.
        fn frame_shapes(&self, events: Vec<Event>, state: &mut LinkListsState) -> Vec<ClippedShape> {
            let output = self.ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 400.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    LinkLists::new("t", &self.left, &self.right, &self.links)
                        .index(&self.index)
                        .show(ui, state);
                },
            );
            let shapes = output.shapes.clone();
            output.drop_without_applying_deltas();
            shapes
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

    /// One key press, for one frame.
    fn key(k: Key) -> Vec<Event> {
        vec![Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]
    }

    /// The id of the widget that has keyboard focus, if any.
    fn focused(h: &Harness) -> Option<egui::Id> {
        h.ctx.memory(|m| m.focused())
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
        let (side, row) = nearest_off_screen_indexed(
            &h.links,
            &h.index,
            &warm.windows[0],
            &warm.windows[1],
            false,
        )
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
        h.index = RowLinkIndex::new(&h.links, 100, 100);
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        let r = h.frame(vec![], &mut s);
        assert!(r.layout.paths.iter().all(|(k, _)| *k != 100));
    }

    #[test]
    fn tab_reaches_each_list_once_and_never_the_gap() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        h.frame(key(Key::Tab), &mut s);
        let first = focused(&h).expect("Tab focuses the left list");
        h.frame(vec![], &mut s);
        h.frame(key(Key::Tab), &mut s);
        let second = focused(&h).expect("a second Tab focuses the right list");
        assert_ne!(first, second, "both Tabs landed on the same widget");
        h.frame(vec![], &mut s);
        h.frame(key(Key::Tab), &mut s);
        assert_ne!(focused(&h), Some(second), "the third Tab stayed on the right list");
        assert_ne!(focused(&h), Some(first), "the third Tab went back to the left list");
    }

    #[test]
    fn arrow_keys_move_the_pick_and_the_other_list_follows() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        h.frame(key(Key::Tab), &mut s);
        for _ in 0..3 {
            h.frame(key(Key::ArrowDown), &mut s);
        }
        let r = h.frame(vec![], &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 2)));
        let diff = (r.windows[1].row_center_y(14) - r.windows[0].row_center_y(2)).abs();
        assert!(diff < 1.0, "partner is {diff} points off the picked row");
    }

    #[test]
    fn the_cursor_follows_a_pick_set_from_outside() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        h.frame(key(Key::Tab), &mut s);
        h.frame(key(Key::ArrowDown), &mut s);
        h.frame(key(Key::ArrowDown), &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 1)));
        s.picked = Some(Picked::Row(Side::Left, 40));
        h.frame(vec![], &mut s);
        h.frame(key(Key::ArrowDown), &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 41)));
    }

    #[test]
    fn home_end_page_keys() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        h.frame(key(Key::Tab), &mut s);
        h.frame(key(Key::End), &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 99)));
        let r = h.frame(vec![], &mut s);
        assert!(r.windows[0].on_screen().contains(&99), "row 99 is not on screen");

        h.frame(key(Key::Home), &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 0)));
        h.frame(vec![], &mut s);

        h.frame(key(Key::PageDown), &mut s);
        // A page is one window of rows: the window is a little under 400 points tall.
        let page = match s.picked {
            Some(Picked::Row(Side::Left, row)) => row,
            other => panic!("PageDown picked {other:?}"),
        };
        assert!((12..=13).contains(&page), "a page moved {page} rows");
    }

    #[test]
    fn enter_follows_the_match() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        h.frame(vec![], &mut s);
        s.picked = Some(Picked::Row(Side::Left, 5));
        h.frame(key(Key::Tab), &mut s);
        h.frame(key(Key::Enter), &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Right, 35)));
        let right_id = focused(&h);
        h.frame(vec![], &mut s);
        let r = h.frame(vec![], &mut s);
        assert!(right_id.is_some(), "Enter left no focus");
        assert!(r.windows[1].on_screen().contains(&35), "the partner is not on screen");
    }

    #[test]
    fn space_toggles_the_pick() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        h.frame(key(Key::Tab), &mut s);
        h.frame(key(Key::ArrowDown), &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 0)));
        h.frame(key(Key::Space), &mut s);
        assert_eq!(s.picked, None, "Space on the picked cursor row clears the pick");
        h.frame(key(Key::Space), &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 0)), "Space picks it again");
    }

    #[test]
    fn enter_with_nothing_focused_or_on_the_gap_keeps_the_pick() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        s.picked = Some(Picked::Row(Side::Left, 3));
        h.frame(vec![], &mut s);
        h.frame(key(Key::Enter), &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 3)));

        h.frame(key(Key::Tab), &mut s);
        let f = focused(&h).expect("a list has the focus");
        h.ctx.memory_mut(|m| m.surrender_focus(f));
        h.frame(key(Key::Enter), &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 3)));
    }

    #[test]
    fn a_focused_list_paints_a_focus_ring() {
        let h = Harness::new();
        // The dark test context paints with the interface colors.
        let focus = LinkColors::from_interface(&InterfaceColors::DARK).focus;
        // The ring is the list's column inset by 1 point, so it is about the
        // full viewport height (400) less 2.
        let ring = |shapes: &[ClippedShape]| {
            shapes.iter().any(|c| match &c.shape {
                egui::Shape::Rect(r) => {
                    r.stroke.color == focus
                        && r.stroke.width == 1.0
                        && (r.rect.height() - 398.0).abs() < 1.0
                        && (r.rect.min.y - 1.0).abs() < 1.0
                }
                _ => false,
            })
        };
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        assert!(!ring(&h.frame_shapes(vec![], &mut s)), "a ring with nothing focused");
        h.frame(key(Key::Tab), &mut s);
        assert!(ring(&h.frame_shapes(vec![], &mut s)), "no ring on the focused list");
    }

    #[test]
    fn a_count_click_asks_for_a_repaint() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        let warm = h.frame(vec![], &mut s);
        assert!(warm.layout.more_below > 0, "no stub runs down");
        let size = egui::TextStyle::Body
            .resolve(&h.ctx.style_of(egui::Theme::Dark))
            .size;
        h.click(pos2(450.0, 400.0 - size), &mut s);
        assert!(h.ctx.has_requested_repaint(), "the count click asked for no repaint");
    }

    #[test]
    fn nodes_are_painted_whole_in_the_gap() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        let shapes = h.frame_shapes(vec![], &mut s);
        let well = LinkColors::from_interface(&InterfaceColors::DARK).well;
        let mut centers = Vec::new();
        for c in &shapes {
            if let egui::Shape::Circle(circle) = &c.shape {
                if circle.fill != well || circle.stroke.width != 1.0 {
                    continue;
                }
                let r = circle.radius;
                let center = circle.center;
                // Across the gap a node is never cut: its clip reaches past the ring.
                assert!(
                    c.clip_rect.left() <= center.x - r && c.clip_rect.right() >= center.x + r,
                    "node at {center:?} is cut across the gap by {:?}",
                    c.clip_rect
                );
                // Up and down, only a row whose whole ring is inside the lists is checked.
                if center.y - r >= 0.0 && center.y + r <= 400.0 {
                    assert!(
                        c.clip_rect.contains(pos2(center.x - r, center.y - r))
                            && c.clip_rect.contains(pos2(center.x + r, center.y + r)),
                        "node at {center:?} is cut off by {:?}",
                        c.clip_rect
                    );
                }
                centers.push(center.x);
            }
        }
        // Left nodes share the gap's left edge, right nodes its right edge.
        let (lefts, rights): (Vec<f32>, Vec<f32>) = centers.iter().partition(|x| **x < 450.0);
        assert!(!lefts.is_empty() && !rights.is_empty(), "nodes on both edges: {centers:?}");
        assert!(lefts.iter().all(|x| *x == lefts[0]), "left nodes off one edge: {lefts:?}");
        assert!(rights.iter().all(|x| *x == rights[0]), "right nodes off one edge: {rights:?}");
        assert!(lefts[0] < rights[0], "the gap edges are in the wrong order");
    }

    #[test]
    fn a_ten_thousand_row_frame_visits_only_visible_links() {
        const ROWS: usize = 10_000;
        let left: Vec<LinkRow> = (0..ROWS).map(|i| LinkRow::new(format!("L{i}"))).collect();
        let right: Vec<LinkRow> = (0..ROWS).map(|i| LinkRow::new(format!("R{i}"))).collect();
        let links: Vec<Link> = (0..ROWS)
            .map(|i| Link {
                left: i,
                right: (i * 37) % ROWS,
                look: LinkLook::Confirmed,
            })
            .collect();
        let index = RowLinkIndex::new(&links, ROWS, ROWS);
        let per_row = 1;
        let ctx = egui::Context::default();
        ctx.set_visuals(Visuals::dark());
        let mut state = LinkListsState::default();
        let mut visited = 0;
        let mut visible = 0;
        for _ in 0..2 {
            ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 400.0))),
                    ..Default::default()
                },
                |ui| {
                    let r = LinkLists::new("big", &left, &right, &links)
                        .index(&index)
                        .show(ui, &mut state);
                    visited = r.layout.visited;
                    visible = r.windows[0].on_screen().len() + r.windows[1].on_screen().len();
                },
            )
            .drop_without_applying_deltas();
        }
        assert!(
            visited <= visible * per_row,
            "visited {visited} links for {visible} visible rows"
        );
        assert!(visited > 0 && visited < 100, "visited {visited}");
    }

    #[test]
    fn the_left_scroll_bar_sits_on_the_outer_edge() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        let warm = h.frame(vec![], &mut s);
        let shapes = h.frame_shapes(vec![], &mut s);
        let rects: Vec<Rect> = shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) => Some(r.rect),
                _ => None,
            })
            .collect();
        // The strip is SCROLL_BAR times the text scale (about 1.08 here), so
        // allow a little more than the unscaled width.
        let strip = SCROLL_BAR * 1.25;
        // Our handle: as wide as the strip, at the column's left edge.
        assert!(
            rects.iter().any(|r| r.width() > SCROLL_BAR - 0.5
                && r.left() >= -0.5
                && r.right() <= strip
                && r.height() >= 24.0),
            "no handle on the outer edge of the left column"
        );
        // egui's own bar would be a strip-wide rect near the gap's left edge (x 300).
        let gap_left = 300.0;
        assert!(
            !rects.iter().any(|r| r.width() < strip
                && r.width() > SCROLL_BAR - 0.5
                && r.center().x > gap_left - 60.0),
            "egui drew a bar near the gap"
        );
        assert!(warm.windows[0].content_height() > warm.windows[0].height);
    }

    #[test]
    fn dragging_the_left_bar_scrolls_the_left_list() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        let warm = h.frame(vec![], &mut s);
        assert_eq!(warm.windows[0].offset, 0.0);
        let handle = bar_handle(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(SCROLL_BAR, 400.0)),
            &warm.windows[0],
            24.0,
        );
        let p = handle.center();
        let press = |pos: Pos2, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        h.frame(vec![Event::PointerMoved(p)], &mut s);
        h.frame(vec![press(p, true)], &mut s);
        h.frame(vec![Event::PointerMoved(p + vec2(0.0, 25.0))], &mut s);
        h.frame(vec![Event::PointerMoved(p + vec2(0.0, 50.0))], &mut s);
        let r = h.frame(vec![press(p + vec2(0.0, 50.0), false)], &mut s);
        assert!(
            r.windows[0].offset > 0.0,
            "the drag left the list at offset {}",
            r.windows[0].offset
        );
    }

    #[test]
    fn bar_handle_math() {
        let track = Rect::from_min_size(pos2(0.0, 0.0), vec2(SCROLL_BAR, 400.0));
        let window = |count: usize, offset: f32| ListWindow {
            top: 0.0,
            height: 400.0,
            offset,
            step: 30.0,
            row_height: 26.0,
            count,
        };
        // 100 rows: content 3000, max offset 2600, handle 400 * 400 / 3000.
        let w = window(100, 0.0);
        let top = bar_handle(track, &w, 24.0);
        assert_eq!(top.top(), 0.0, "offset 0 is the top");
        assert!((top.height() - 400.0 * 400.0 / 3000.0).abs() < 1e-3);
        let end = bar_handle(track, &window(100, w.max_offset()), 24.0);
        assert!((end.bottom() - 400.0).abs() < 1e-3, "max offset is the bottom");
        // 1000 rows: the share is under the minimum, so the minimum holds.
        let long = bar_handle(track, &window(1000, 0.0), 24.0);
        assert_eq!(long.height(), 24.0);
        assert_eq!(long.width(), SCROLL_BAR);
    }

    /// Draws the widget between a button above it and one below it, with a
    /// button beside it, so arrow keys have neighbors to move focus to. Returns
    /// the response and the left list's focus id.
    fn frame_with_neighbors(
        h: &Harness,
        events: Vec<Event>,
        state: &mut LinkListsState,
    ) -> (LinkListsResponse, egui::Id) {
        let mut out = None;
        let mut left_id = None;
        h.ctx
            .run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 400.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let _ = ui.button("Above");
                    ui.horizontal(|ui| {
                        ui.allocate_ui(vec2(600.0, 300.0), |ui| {
                            let lists = LinkLists::new("nb", &h.left, &h.right, &h.links)
                                .index(&h.index);
                            left_id = Some(ui.make_persistent_id(lists.id).with(("list", 0usize)));
                            out = Some(lists.show(ui, state));
                        });
                        let _ = ui.button("Beside");
                    });
                    let _ = ui.button("Below");
                },
            )
            .drop_without_applying_deltas();
        (out.expect("the frame ran"), left_id.expect("the list ran"))
    }

    #[test]
    fn arrow_keys_keep_focus_on_the_list_with_neighbors() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        let (_, left) = frame_with_neighbors(&h, vec![], &mut s);
        h.ctx.memory_mut(|m| m.request_focus(left));
        // The first frame gives the focus; the second lets the list set its lock.
        frame_with_neighbors(&h, vec![], &mut s);
        frame_with_neighbors(&h, vec![], &mut s);
        assert_eq!(focused(&h), Some(left), "the list did not take the focus");
        for _ in 0..3 {
            frame_with_neighbors(&h, key(Key::ArrowDown), &mut s);
        }
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 2)));
        assert_eq!(focused(&h), Some(left), "Down moved the focus off the list");

        frame_with_neighbors(&h, key(Key::End), &mut s);
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 99)));
        for _ in 0..3 {
            frame_with_neighbors(&h, key(Key::ArrowUp), &mut s);
        }
        assert_eq!(s.picked, Some(Picked::Row(Side::Left, 96)));
        assert_eq!(focused(&h), Some(left), "Up moved the focus off the list");
    }

    /// The paths a fresh widget draws for `links`, with the index given or not.
    fn layout_of(links: &[Link], index: Option<&RowLinkIndex>) -> Layout {
        let rows: Vec<LinkRow> = (0..100).map(|i| LinkRow::new(format!("Row {i:03}"))).collect();
        let ctx = egui::Context::default();
        ctx.set_visuals(Visuals::dark());
        let mut state = LinkListsState::default();
        let mut out = None;
        for _ in 0..2 {
            ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 400.0))),
                    ..Default::default()
                },
                |ui| {
                    let mut lists = LinkLists::new("stale", &rows, &rows, links);
                    if let Some(index) = index {
                        lists = lists.index(index);
                    }
                    out = Some(lists.show(ui, &mut state).layout);
                },
            )
            .drop_without_applying_deltas();
        }
        out.expect("a frame ran")
    }

    #[test]
    fn a_stale_index_with_the_same_count_draws_the_new_links() {
        let h = Harness::new();
        let old = &h.links;
        let new: Vec<Link> = old
            .iter()
            .map(|link| Link {
                right: (link.right * 11 + 3) % 100,
                ..*link
            })
            .collect();
        assert_ne!(old, &new);
        let stale = RowLinkIndex::new(old, 100, 100);
        let fresh = layout_of(&new, None);
        assert!(!fresh.paths.is_empty(), "no line is on screen");
        let got = layout_of(&new, Some(&stale));
        assert_eq!(got.paths, fresh.paths, "the stale index drew the old lines");
        assert_eq!(got.more_above, fresh.more_above);
        assert_eq!(got.more_below, fresh.more_below);
    }

    #[test]
    fn a_stale_index_after_links_shrink_does_not_panic() {
        let h = Harness::new();
        let index = RowLinkIndex::new(&h.links, 100, 100);
        let ten = layout_of(&h.links[..10], Some(&index));
        assert!(ten.paths.iter().all(|(k, _)| *k < 10), "a link past the end was drawn");
        let none = layout_of(&[], Some(&index));
        assert!(none.paths.is_empty());
    }

    /// One frame of the widget with rows and links given, returning the index
    /// it cached in memory (under the id `link_index`) after the frame.
    fn cached_after_frame(
        ctx: &egui::Context,
        rows: &[LinkRow],
        links: &[Link],
        state: &mut LinkListsState,
    ) -> Option<Arc<RowLinkIndex>> {
        let mut cached = None;
        ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 400.0))),
                ..Default::default()
            },
            |ui| {
                let lists = LinkLists::new("cache", rows, rows, links);
                let key = ui.make_persistent_id(lists.id).with("link_index");
                lists.show(ui, state);
                cached = ui.data(|d| d.get_temp::<Arc<RowLinkIndex>>(key));
            },
        )
        .drop_without_applying_deltas();
        cached
    }

    #[test]
    fn the_fallback_index_is_built_once_per_change() {
        let h = Harness::new();
        let rows: Vec<LinkRow> = (0..100).map(|i| LinkRow::new(format!("Row {i:03}"))).collect();
        let other: Vec<Link> = h
            .links
            .iter()
            .map(|link| Link {
                right: (link.right * 11 + 3) % 100,
                ..*link
            })
            .collect();
        let ctx = egui::Context::default();
        ctx.set_visuals(Visuals::dark());
        let mut state = LinkListsState::default();
        let first = cached_after_frame(&ctx, &rows, &h.links, &mut state).expect("a first index");
        let second = cached_after_frame(&ctx, &rows, &h.links, &mut state).expect("a second index");
        assert!(Arc::ptr_eq(&first, &second), "a frame with the same links rebuilt the index");
        let changed = cached_after_frame(&ctx, &rows, &other, &mut state).expect("a third index");
        assert!(!Arc::ptr_eq(&second, &changed), "changed links kept the old index");
        assert!(changed.matches(&other, 100, 100));
    }

    #[test]
    fn show_match_requests_a_repaint_by_itself() {
        let h = Harness::new();
        let mut s = LinkListsState::default();
        h.frame(vec![], &mut s);
        // The observer sees every request, the widget's own delayed ones too,
        // so look only at what Show Match adds: an immediate (zero delay) one.
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        h.ctx.set_repaint_observer(move |info| sink.lock().unwrap().push(info.delay));
        seen.lock().unwrap().clear();
        s.picked = Some(Picked::Row(Side::Left, 5));
        assert_eq!(s.show_match(&h.links), Some((Side::Right, 35)));
        let asked = seen.lock().unwrap().clone();
        assert!(
            asked.contains(&Duration::ZERO),
            "Show Match asked for no immediate repaint: {asked:?}"
        );
        assert!(h.ctx.has_requested_repaint());
    }
}
