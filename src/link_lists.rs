//! Two side-by-side scrolling lists joined by lines across a gap.
//!
//! This module holds the model and the geometry only: the rows, the links
//! between them, where each list's scroll window puts its rows, and the
//! curves that join them. It paints nothing and takes no `egui::Ui`, so the
//! host paints each [`Path`] and row itself, and every test runs headless.
//!
//! Left rows sit on the gap's left edge and right rows on its right edge. A
//! link whose row has scrolled out of view becomes a stub: a short curve that
//! leaves the visible node and runs to the gap's top or bottom edge, where the
//! host shows a count such as "3 more above".

use std::ops::Range;

use egui::{pos2, vec2, Pos2, Rect, Vec2};

pub mod key;
pub mod paint;
pub mod view;

/// Which of the two lists a row belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// The list on the gap's left edge.
    Left,
    /// The list on the gap's right edge.
    Right,
}

impl Side {
    /// The list on the other side of the gap.
    pub fn other(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

/// How a link is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkLook {
    /// A solid line: the match is confirmed.
    Confirmed,
    /// A dashed line: the match is only proposed.
    Proposed,
}

/// How a row is drawn. Every look also has its own frame pattern, so color is
/// never the only cue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RowLook {
    /// A solid frame in the confirmed color, a confirmed tint, and a node.
    Confirmed,
    /// A dashed frame in the proposed color, a proposed tint, and a node.
    Proposed,
    /// A dotted frame in the muted text color, no fill, and no node.
    Unlinked,
    /// A solid frame in the theme frame color and the field fill. A node
    /// appears only when a link touches the row.
    #[default]
    Plain,
}

/// One row in a list: its text, an optional right-edge tag, and its look.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkRow {
    /// The main text of the row.
    pub text: String,
    /// Short text drawn right-aligned inside the row, such as "87%".
    pub tag: Option<String>,
    /// How the row's frame and fill are drawn.
    pub look: RowLook,
    /// Whether the text is drawn in the muted color.
    pub muted: bool,
}

impl LinkRow {
    /// A plain row with no tag that is not muted.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tag: None,
            look: RowLook::Plain,
            muted: false,
        }
    }

    /// Sets the right-edge tag.
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// Sets the row's look.
    pub fn look(mut self, look: RowLook) -> Self {
        self.look = look;
        self
    }

    /// Sets whether the text is muted.
    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }
}

/// A link joining row `left` of the left list to row `right` of the right list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    /// Index of the row in the left list.
    pub left: usize,
    /// Index of the row in the right list.
    pub right: usize,
    /// Whether the line is solid or dashed.
    pub look: LinkLook,
}

/// Sizes in screen points at 100% text. Scale them with
/// `crate::theme::current_text_scale` before use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    /// Height of one row's frame.
    pub row_height: f32,
    /// Distance from one row's top to the next row's top.
    pub row_step: f32,
    /// Radius of the node ring on a row's edge facing the gap.
    pub node_radius: f32,
    /// Width of an ordinary link line.
    pub line_width: f32,
    /// Width of the picked link line.
    pub picked_line_width: f32,
    /// How far a pointer may be from a line and still hit it.
    pub hit_tolerance: f32,
    /// Length of each dash on a proposed line or frame.
    pub dash: f32,
    /// Gap between dashes on a proposed line or frame.
    pub dash_gap: f32,
    /// Distance between dots on an unlinked frame.
    pub dot_spacing: f32,
    /// Radius of each dot on an unlinked frame.
    pub dot_radius: f32,
    /// Corner radius of a row's frame.
    pub corner: f32,
    /// Horizontal padding inside a row's text.
    pub text_pad: f32,
    /// Default space between the two lists.
    pub gap_width: f32,
}

impl Default for Measures {
    fn default() -> Self {
        Self {
            row_height: 26.0,
            row_step: 30.0,
            node_radius: 3.5,
            line_width: 1.5,
            picked_line_width: 2.5,
            hit_tolerance: 7.0,
            dash: 6.0,
            dash_gap: 4.0,
            dot_spacing: 4.0,
            dot_radius: 0.8,
            corner: 4.0,
            text_pad: 14.0,
            gap_width: 300.0,
        }
    }
}

impl Measures {
    /// Every size multiplied by `by`, for example the current text scale.
    pub fn scaled(self, by: f32) -> Self {
        Self {
            row_height: self.row_height * by,
            row_step: self.row_step * by,
            node_radius: self.node_radius * by,
            line_width: self.line_width * by,
            picked_line_width: self.picked_line_width * by,
            hit_tolerance: self.hit_tolerance * by,
            dash: self.dash * by,
            dash_gap: self.dash_gap * by,
            dot_spacing: self.dot_spacing * by,
            dot_radius: self.dot_radius * by,
            corner: self.corner * by,
            text_pad: self.text_pad * by,
            gap_width: self.gap_width * by,
        }
    }
}

/// Where a row's center sits against its list's visible window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The center is above the window's top edge.
    Above,
    /// The center is inside the window.
    On,
    /// The center is below the window's bottom edge.
    Below,
}

/// One list's scroll window, in screen points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListWindow {
    /// Screen y of the window's top edge.
    pub top: f32,
    /// Height of the visible window.
    pub height: f32,
    /// How far the content has scrolled up.
    pub offset: f32,
    /// Distance from one row's top to the next row's top.
    pub step: f32,
    /// Height of one row's frame.
    pub row_height: f32,
    /// Number of rows in the list.
    pub count: usize,
}

impl ListWindow {
    /// Screen y of row `i`'s top edge.
    pub fn row_top(&self, i: usize) -> f32 {
        self.top + i as f32 * self.step - self.offset
    }

    /// Screen y of row `i`'s center.
    pub fn row_center_y(&self, i: usize) -> f32 {
        self.row_top(i) + self.row_height / 2.0
    }

    /// Where row `i`'s center sits, judged by the center alone.
    pub fn place(&self, i: usize) -> Place {
        let center = self.row_center_y(i);
        if center < self.top {
            Place::Above
        } else if center > self.top + self.height {
            Place::Below
        } else {
            Place::On
        }
    }

    /// Whether row `i`'s frame overlaps the window at all.
    fn overlaps(&self, i: usize) -> bool {
        let top = self.row_top(i);
        top < self.top + self.height && top + self.row_height > self.top
    }

    /// The rows whose frames overlap the window, including partly visible
    /// rows at either edge. Empty when the list has no rows or none show.
    pub fn on_screen(&self) -> Range<usize> {
        if self.count == 0 {
            return 0..0;
        }
        let step = self.step.max(f32::EPSILON);
        let start = ((self.offset - self.row_height) / step).floor().max(0.0) as usize;
        let end = ((self.offset + self.height) / step).ceil().max(0.0) as usize + 1;
        let start = start.saturating_sub(1).min(self.count);
        let end = end.min(self.count);
        let rows: Vec<usize> = (start..end).filter(|&i| self.overlaps(i)).collect();
        match (rows.first(), rows.last()) {
            (Some(&first), Some(&last)) => first..last + 1,
            _ => 0..0,
        }
    }

    /// The total height of the list's content.
    pub fn content_height(&self) -> f32 {
        self.count as f32 * self.step
    }

    /// The largest offset that still fills the window with content.
    pub fn max_offset(&self) -> f32 {
        (self.content_height() - self.height).max(0.0)
    }

    /// The offset that puts row `i`'s center at the window's middle, clamped
    /// to the scrollable range.
    pub fn offset_to_center(&self, i: usize) -> f32 {
        let wanted = i as f32 * self.step + self.row_height / 2.0 - self.height / 2.0;
        wanted.clamp(0.0, self.max_offset())
    }

    /// The offset that puts row `i`'s center at screen height `screen_y`,
    /// clamped to the scrollable range. Used to make one list follow the other.
    pub fn offset_to_align(&self, i: usize, screen_y: f32) -> f32 {
        let wanted = self.top + i as f32 * self.step + self.row_height / 2.0 - screen_y;
        wanted.clamp(0.0, self.max_offset())
    }

    /// The smallest change of offset that shows all of row `i`. The offset
    /// is returned unchanged when the row is already whole.
    pub fn offset_to_reveal(&self, i: usize) -> f32 {
        let relative_top = i as f32 * self.step - self.offset;
        let whole = relative_top >= 0.0 && relative_top + self.row_height <= self.height;
        if whole {
            return self.offset;
        }
        let wanted = if relative_top < 0.0 {
            i as f32 * self.step
        } else {
            i as f32 * self.step + self.row_height - self.height
        };
        wanted.clamp(0.0, self.max_offset())
    }
}

/// A horizontal-tangent S-curve from `start` to `end`. Each handle sits
/// 45% of the horizontal distance away, along the row direction.
pub fn connector_points(start: Pos2, end: Pos2) -> [Pos2; 4] {
    let handle = (end.x - start.x) * 0.45;
    [
        start,
        start + vec2(handle, 0.0),
        end - vec2(handle, 0.0),
        end,
    ]
}

/// A stub that leaves `start` horizontally and meets `end` vertically. `end`
/// sits on the gap's top or bottom edge.
pub fn stub_points(start: Pos2, end: Pos2) -> [Pos2; 4] {
    [
        start,
        pos2(start.x + (end.x - start.x) * 0.6, start.y),
        pos2(end.x, end.y + (start.y - end.y) * 0.6),
        end,
    ]
}

/// The point on a cubic curve at parameter `t` (0 at the start, 1 at the end).
pub fn cubic_point(p: &[Pos2; 4], t: f32) -> Pos2 {
    let u = 1.0 - t;
    let a = u * u * u;
    let b = 3.0 * u * u * t;
    let c = 3.0 * u * t * t;
    let d = t * t * t;
    pos2(
        a * p[0].x + b * p[1].x + c * p[2].x + d * p[3].x,
        a * p[0].y + b * p[1].y + c * p[2].y + d * p[3].y,
    )
}

/// `steps + 1` points along the curve, at `t = k / steps` for `k` in `0..=steps`.
pub fn sample(p: &[Pos2; 4], steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|k| {
            let t = if steps == 0 {
                0.0
            } else {
                k as f32 / steps as f32
            };
            cubic_point(p, t)
        })
        .collect()
}

/// How many straight segments approximate a curve when measuring distance.
const CURVE_SEGMENTS: usize = 24;

/// The shortest distance from `point` to the curve, measured to its polyline.
pub fn distance_to_curve(point: Pos2, p: &[Pos2; 4]) -> f32 {
    sample(p, CURVE_SEGMENTS)
        .windows(2)
        .map(|pair| distance_to_segment(point, pair[0], pair[1]))
        .fold(f32::INFINITY, f32::min)
}

/// The distance from `point` to the segment from `a` to `b`.
fn distance_to_segment(point: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab: Vec2 = b - a;
    let length_sq = ab.length_sq();
    let t = if length_sq == 0.0 {
        0.0
    } else {
        ((point - a).dot(ab) / length_sq).clamp(0.0, 1.0)
    };
    (a + ab * t - point).length()
}

/// One link's shape for this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Path {
    /// Both ends are on screen: a curve from the left node to the right node.
    Line([Pos2; 4]),
    /// One end is on screen. The curve runs from the visible node on the
    /// `from` side to the gap's top edge (`up` is true) or bottom edge.
    Stub {
        /// The side whose node is on screen.
        from: Side,
        /// Whether the stub runs up to the gap's top edge.
        up: bool,
        /// The four control points of the curve.
        points: [Pos2; 4],
    },
}

impl Path {
    /// The four control points of the curve.
    pub fn points(&self) -> &[Pos2; 4] {
        match self {
            Path::Line(points) => points,
            Path::Stub { points, .. } => points,
        }
    }
}

/// Every link's shape for one frame, plus the counts for the gap.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Layout {
    /// Each drawn link's index and its shape, in link order. Links with both
    /// ends off screen are left out.
    pub paths: Vec<(usize, Path)>,
    /// How many stubs run up to the gap's top edge.
    pub more_above: usize,
    /// How many stubs run down to the gap's bottom edge.
    pub more_below: usize,
    /// How many links the layout looked at: every link for [`lay_out`], or the
    /// index entries of the visible rows for [`lay_out_indexed`].
    pub visited: usize,
}

/// The gap's stub end x positions, spread so stubs in one group never meet.
fn stub_end_x(gap: Rect, side: Side, k: usize, n: usize) -> f32 {
    let t = if n > 1 {
        k as f32 / (n - 1) as f32
    } else {
        0.5
    };
    let inset = gap.width() * (0.12 + 0.22 * t);
    match side {
        Side::Left => gap.left() + inset,
        Side::Right => gap.right() - inset,
    }
}

/// Lays out every link for this frame. `gap` is the band between the lists:
/// left nodes sit at `gap.left()`, right nodes at `gap.right()`, and stubs end
/// on `gap.top()` or `gap.bottom()`. A link to a row index out of range is
/// skipped. Every link is looked at; [`lay_out_indexed`] looks only at the
/// visible rows.
pub fn lay_out(links: &[Link], left: &ListWindow, right: &ListWindow, gap: Rect) -> Layout {
    let mut layout = lay_out_candidates(links, 0..links.len(), left, right, gap);
    layout.visited = links.len();
    layout
}

/// As [`lay_out`], but looks only at the links of rows in each window's
/// [`ListWindow::on_screen`] range, so the cost follows the visible rows, not
/// the total. Gives the same paths and counts as `lay_out`. `index` must be
/// built from `links` with [`RowLinkIndex::new`].
pub fn lay_out_indexed(
    links: &[Link],
    index: &RowLinkIndex,
    left: &ListWindow,
    right: &ListWindow,
    gap: Rect,
) -> Layout {
    let (visited, candidates) = visible_candidates(index, left, right);
    let mut layout = lay_out_candidates(links, candidates.into_iter(), left, right, gap);
    layout.visited = visited;
    layout
}

/// The links of the visible rows on both sides, in link order without
/// repeats, and how many index entries were read to find them.
fn visible_candidates(index: &RowLinkIndex, left: &ListWindow, right: &ListWindow) -> (usize, Vec<usize>) {
    let mut visited = 0;
    let mut found = Vec::new();
    for row in left.on_screen() {
        let of_row = index.of(Side::Left, row);
        visited += of_row.len();
        found.extend_from_slice(of_row);
    }
    for row in right.on_screen() {
        let of_row = index.of(Side::Right, row);
        visited += of_row.len();
        found.extend_from_slice(of_row);
    }
    found.sort_unstable();
    found.dedup();
    (visited, found)
}

/// The rules shared by [`lay_out`] and [`lay_out_indexed`]. `candidates` are
/// link indices, each at most once; the paths come back in link order.
fn lay_out_candidates(
    links: &[Link],
    candidates: impl Iterator<Item = usize>,
    left: &ListWindow,
    right: &ListWindow,
    gap: Rect,
) -> Layout {
    let mut layout = Layout::default();
    let mut paths: Vec<(usize, Path)> = Vec::new();
    // (link index, side with the visible node, runs up, node point)
    let mut stubs: Vec<(usize, Side, bool, Pos2)> = Vec::new();

    for index in candidates {
        // A stale index can name a link that is gone: skip it.
        let Some(link) = links.get(index) else {
            continue;
        };
        if link.left >= left.count || link.right >= right.count {
            continue;
        }
        let left_place = left.place(link.left);
        let right_place = right.place(link.right);
        match (left_place == Place::On, right_place == Place::On) {
            (true, true) => {
                let start = pos2(gap.left(), left.row_center_y(link.left));
                let end = pos2(gap.right(), right.row_center_y(link.right));
                paths.push((index, Path::Line(connector_points(start, end))));
            }
            (true, false) => {
                let up = right_place == Place::Above;
                count_stub(&mut layout, up);
                let node = pos2(gap.left(), left.row_center_y(link.left));
                stubs.push((index, Side::Left, up, node));
            }
            (false, true) => {
                let up = left_place == Place::Above;
                count_stub(&mut layout, up);
                let node = pos2(gap.right(), right.row_center_y(link.right));
                stubs.push((index, Side::Right, up, node));
            }
            (false, false) => {}
        }
    }

    // Group index: side and direction, so stubs in one group spread apart.
    let group = |side: Side, up: bool| (side == Side::Right) as usize * 2 + up as usize;
    let mut totals = [0usize; 4];
    for &(_, side, up, _) in &stubs {
        totals[group(side, up)] += 1;
    }
    let mut seen = [0usize; 4];
    for &(index, side, up, node) in &stubs {
        let g = group(side, up);
        let k = seen[g];
        seen[g] += 1;
        let x = stub_end_x(gap, side, k, totals[g]);
        let y = if up { gap.top() } else { gap.bottom() };
        let end = pos2(x, y);
        paths.push((
            index,
            Path::Stub {
                from: side,
                up,
                points: stub_points(node, end),
            },
        ));
    }

    paths.sort_unstable_by_key(|(index, _)| *index);
    layout.paths = paths;
    layout
}

/// Adds one stub to the count for its direction.
fn count_stub(layout: &mut Layout, up: bool) {
    if up {
        layout.more_above += 1;
    } else {
        layout.more_below += 1;
    }
}

/// Index of the drawn link nearest `pointer` within `tolerance`, or `None`.
pub fn hit(layout: &Layout, pointer: Pos2, tolerance: f32) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (index, path) in &layout.paths {
        let distance = distance_to_curve(pointer, path.points());
        if distance <= tolerance && best.map_or(true, |(_, d)| distance < d) {
            best = Some((*index, distance));
        }
    }
    best.map(|(index, _)| index)
}

/// The row index a link uses on `side`.
fn row_of(link: &Link, side: Side) -> usize {
    match side {
        Side::Left => link.left,
        Side::Right => link.right,
    }
}

/// Indices of the links that touch row `index` on `side`.
pub fn links_of(links: &[Link], side: Side, index: usize) -> Vec<usize> {
    links
        .iter()
        .enumerate()
        .filter(|(_, link)| row_of(link, side) == index)
        .map(|(link_index, _)| link_index)
        .collect()
}

/// The first partner row on the other side of row `index`: the row Show Match
/// scrolls to.
pub fn partner(links: &[Link], side: Side, index: usize) -> Option<usize> {
    links
        .iter()
        .find(|link| row_of(link, side) == index)
        .map(|link| row_of(link, side.other()))
}

/// A fingerprint of `links` and the two list lengths: an FNV-1a fold over the
/// counts and over each link's `left`, `right`, and look (0 or 1). It makes one
/// pass over the links and allocates nothing, so it is cheap enough to check
/// every frame. A rebuild of a [`RowLinkIndex`] costs far more.
pub fn links_fingerprint(links: &[Link], left_count: usize, right_count: usize) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET;
    let mut fold = |value: u64| {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(PRIME);
        }
    };
    fold(left_count as u64);
    fold(right_count as u64);
    fold(links.len() as u64);
    for link in links {
        fold(link.left as u64);
        fold(link.right as u64);
        fold(match link.look {
            LinkLook::Confirmed => 0,
            LinkLook::Proposed => 1,
        });
    }
    hash
}

/// Links indexed by row on each side. Build it once when the links change
/// (not every frame); lookups then cost only the links of one row. Check it
/// with [`RowLinkIndex::matches`] before use: an index built for other links
/// draws wrong lines, so the widget rebuilds it instead.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowLinkIndex {
    by_left: Vec<Vec<usize>>,
    by_right: Vec<Vec<usize>>,
    fingerprint: u64,
}

impl RowLinkIndex {
    /// Indexes `links` for lists of `left_count` and `right_count` rows. Links
    /// to rows out of range are left out.
    pub fn new(links: &[Link], left_count: usize, right_count: usize) -> Self {
        let mut by_left = vec![Vec::new(); left_count];
        let mut by_right = vec![Vec::new(); right_count];
        for (index, link) in links.iter().enumerate() {
            if link.left >= left_count || link.right >= right_count {
                continue;
            }
            by_left[link.left].push(index);
            by_right[link.right].push(index);
        }
        Self {
            by_left,
            by_right,
            fingerprint: links_fingerprint(links, left_count, right_count),
        }
    }

    /// Whether this index was built for `links` and lists of these lengths.
    /// One pass over the links with no allocation, so it is cheap every frame.
    pub fn matches(&self, links: &[Link], left_count: usize, right_count: usize) -> bool {
        self.fingerprint == links_fingerprint(links, left_count, right_count)
    }

    /// The link indices touching row `row` on `side`, in link order (empty for
    /// an unknown row).
    pub fn of(&self, side: Side, row: usize) -> &[usize] {
        let rows = match side {
            Side::Left => &self.by_left,
            Side::Right => &self.by_right,
        };
        match rows.get(row) {
            Some(indices) => indices.as_slice(),
            None => &[],
        }
    }

    /// The first partner row on the other side of row `row` (as [`partner`],
    /// but by lookup).
    pub fn partner(&self, links: &[Link], side: Side, row: usize) -> Option<usize> {
        let &index = self.of(side, row).first()?;
        let link = links.get(index)?;
        Some(row_of(link, side.other()))
    }
}

/// How far row `i` of `window` sits beyond the visible band, in the
/// direction given. Larger means farther away.
fn distance_beyond_band(window: &ListWindow, i: usize, up: bool) -> f32 {
    if up {
        window.top - (window.row_top(i) + window.row_height)
    } else {
        window.row_top(i) - (window.top + window.height)
    }
}

/// For a click on "N more above" (`up` true) or "N more below": the off-screen
/// partner row nearest the visible band in that direction. Only links whose
/// other end is on screen count. Returns the partner row's side and index.
pub fn nearest_off_screen(
    links: &[Link],
    left: &ListWindow,
    right: &ListWindow,
    up: bool,
) -> Option<(Side, usize)> {
    nearest_among(links, 0..links.len(), left, right, up)
}

/// As [`nearest_off_screen`], looking only at the links of visible rows, so
/// the cost follows the visible rows, not the total. `index` must be built from
/// `links` with [`RowLinkIndex::new`].
pub fn nearest_off_screen_indexed(
    links: &[Link],
    index: &RowLinkIndex,
    left: &ListWindow,
    right: &ListWindow,
    up: bool,
) -> Option<(Side, usize)> {
    let (_, candidates) = visible_candidates(index, left, right);
    nearest_among(links, candidates.into_iter(), left, right, up)
}

/// The rules shared by [`nearest_off_screen`] and its indexed twin.
/// `candidates` are link indices in increasing order.
fn nearest_among(
    links: &[Link],
    candidates: impl Iterator<Item = usize>,
    left: &ListWindow,
    right: &ListWindow,
    up: bool,
) -> Option<(Side, usize)> {
    let beyond = if up { Place::Above } else { Place::Below };
    let mut best: Option<(f32, Side, usize)> = None;
    let mut consider = |distance: f32, side: Side, index: usize| {
        if best.map_or(true, |(d, _, _)| distance < d) {
            best = Some((distance, side, index));
        }
    };
    for index in candidates {
        // A stale index can name a link that is gone: skip it.
        let Some(link) = links.get(index) else {
            continue;
        };
        if link.left >= left.count || link.right >= right.count {
            continue;
        }
        let left_place = left.place(link.left);
        let right_place = right.place(link.right);
        if left_place == Place::On && right_place == beyond {
            consider(
                distance_beyond_band(right, link.right, up),
                Side::Right,
                link.right,
            );
        }
        if right_place == Place::On && left_place == beyond {
            consider(
                distance_beyond_band(left, link.left, up),
                Side::Left,
                link.left,
            );
        }
    }
    best.map(|(_, side, index)| (side, index))
}

/// The count text for stubs: "{n} more above" or "{n} more below".
pub fn more_text(n: usize, up: bool) -> String {
    let direction = if up { "above" } else { "below" };
    format!("{n} more {direction}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window at screen y 100 to 200, 30 points per row, 100 rows.
    fn window(offset: f32, count: usize) -> ListWindow {
        ListWindow {
            top: 100.0,
            height: 100.0,
            offset,
            step: 30.0,
            row_height: 26.0,
            count,
        }
    }

    /// A window at screen y 0 to `height`, used with the gap below.
    fn list(offset: f32, height: f32, count: usize) -> ListWindow {
        ListWindow {
            top: 0.0,
            height,
            offset,
            step: 30.0,
            row_height: 26.0,
            count,
        }
    }

    fn gap() -> Rect {
        Rect::from_min_max(pos2(200.0, 0.0), pos2(500.0, 400.0))
    }

    fn path_of(layout: &Layout, index: usize) -> Path {
        layout
            .paths
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, path)| *path)
            .unwrap_or_else(|| panic!("no path for link {index}"))
    }

    #[test]
    fn on_screen_at_zero_offset_lists_the_first_rows() {
        assert_eq!(window(0.0, 100).on_screen(), 0..4);
    }

    #[test]
    fn on_screen_mid_scroll_includes_partly_visible_rows_at_both_edges() {
        // Row 1 is cut off at the top and row 4 at the bottom.
        assert_eq!(window(45.0, 100).on_screen(), 1..5);
    }

    #[test]
    fn on_screen_at_max_offset_lists_the_last_rows() {
        let w = window(2900.0, 100);
        assert_eq!(w.max_offset(), 2900.0);
        assert_eq!(w.on_screen(), 96..100);
    }

    #[test]
    fn on_screen_of_an_empty_list_is_empty() {
        assert_eq!(window(0.0, 0).on_screen(), 0..0);
    }

    #[test]
    fn place_judges_by_the_row_center() {
        // Row 0's center is at 100 when the offset is 13: on the top edge, so On.
        assert_eq!(window(13.0, 100).place(0), Place::On);
        // Center at 93 is above the top edge.
        assert_eq!(window(20.0, 100).place(0), Place::Above);
        // Row 7's center is at 323, below the bottom edge (200).
        assert_eq!(window(0.0, 100).place(7), Place::Below);
    }

    #[test]
    fn offset_to_center_clamps_at_both_ends() {
        let w = window(0.0, 100);
        assert_eq!(w.offset_to_center(0), 0.0);
        assert_eq!(w.offset_to_center(99), 2900.0);
        let middle = w.offset_to_center(10);
        assert_eq!(middle, 263.0);
        let centered = ListWindow {
            offset: middle,
            ..w
        };
        assert_eq!(centered.row_center_y(10), 150.0);
    }

    #[test]
    fn offset_to_align_puts_the_row_center_at_the_asked_y() {
        let w = window(0.0, 100);
        let offset = w.offset_to_align(10, 150.0);
        assert_eq!(offset, 263.0);
        let moved = ListWindow { offset, ..w };
        assert_eq!(moved.row_center_y(10), 150.0);
        assert_eq!(w.offset_to_align(0, 500.0), 0.0);
    }

    #[test]
    fn offset_to_reveal_moves_the_least_and_keeps_whole_rows() {
        // Row 5 sits below the window: scroll just enough to bottom-align it.
        assert_eq!(window(0.0, 100).offset_to_reveal(5), 76.0);
        // Row 5 sits above the window: scroll so it is at the top.
        assert_eq!(window(200.0, 100).offset_to_reveal(5), 150.0);
        // Row 5 is already whole: nothing changes.
        assert_eq!(window(100.0, 100).offset_to_reveal(5), 100.0);
    }

    #[test]
    fn connector_hits_on_its_curve_and_misses_twenty_points_away() {
        let p = connector_points(pos2(0.0, 0.0), pos2(100.0, 0.0));
        assert!(distance_to_curve(cubic_point(&p, 0.5), &p) < 1e-3);
        assert!(distance_to_curve(pos2(50.0, 20.0), &p) > 7.0);
        let layout = Layout {
            paths: vec![(0, Path::Line(p))],
            ..Layout::default()
        };
        assert_eq!(hit(&layout, pos2(50.0, 0.0), 7.0), Some(0));
        assert_eq!(hit(&layout, pos2(50.0, 20.0), 7.0), None);
    }

    #[test]
    fn of_two_nearby_lines_the_nearer_one_wins() {
        let layout = Layout {
            paths: vec![
                (
                    0,
                    Path::Line(connector_points(pos2(0.0, 0.0), pos2(100.0, 0.0))),
                ),
                (
                    1,
                    Path::Line(connector_points(pos2(0.0, 40.0), pos2(100.0, 40.0))),
                ),
            ],
            ..Layout::default()
        };
        assert_eq!(hit(&layout, pos2(50.0, 12.0), 15.0), Some(0));
        assert_eq!(hit(&layout, pos2(50.0, 33.0), 15.0), Some(1));
    }

    #[test]
    fn a_stub_can_be_hit() {
        let points = stub_points(pos2(0.0, 0.0), pos2(100.0, 50.0));
        let layout = Layout {
            paths: vec![(
                3,
                Path::Stub {
                    from: Side::Left,
                    up: false,
                    points,
                },
            )],
            ..Layout::default()
        };
        let on_stub = cubic_point(&points, 0.5);
        assert_eq!(hit(&layout, on_stub, 7.0), Some(3));
    }

    #[test]
    fn both_rows_on_screen_make_a_line_between_the_gap_edges() {
        let left = list(100.0, 400.0, 100);
        let right = list(100.0, 400.0, 100);
        let links = [Link {
            left: 3,
            right: 4,
            look: LinkLook::Confirmed,
        }];
        let layout = lay_out(&links, &left, &right, gap());
        assert_eq!(layout.paths.len(), 1);
        match path_of(&layout, 0) {
            Path::Line(p) => {
                assert_eq!(p[0], pos2(200.0, left.row_center_y(3)));
                assert_eq!(p[3], pos2(500.0, right.row_center_y(4)));
            }
            other => panic!("expected a line, got {other:?}"),
        }
    }

    #[test]
    fn left_on_and_right_below_is_a_stub_to_the_bottom_edge() {
        let left = list(100.0, 400.0, 100);
        let right = list(0.0, 100.0, 100);
        let links = [Link {
            left: 3,
            right: 10,
            look: LinkLook::Proposed,
        }];
        let layout = lay_out(&links, &left, &right, gap());
        assert_eq!(layout.more_below, 1);
        assert_eq!(layout.more_above, 0);
        match path_of(&layout, 0) {
            Path::Stub { from, up, points } => {
                assert_eq!(from, Side::Left);
                assert!(!up);
                assert_eq!(points[0], pos2(200.0, left.row_center_y(3)));
                assert_eq!(points[3].y, 400.0);
            }
            other => panic!("expected a stub, got {other:?}"),
        }
    }

    #[test]
    fn right_on_and_left_above_is_a_stub_to_the_top_edge() {
        let left = list(100.0, 100.0, 100);
        let right = list(100.0, 400.0, 100);
        let links = [Link {
            left: 0,
            right: 3,
            look: LinkLook::Confirmed,
        }];
        let layout = lay_out(&links, &left, &right, gap());
        assert_eq!(layout.more_above, 1);
        assert_eq!(layout.more_below, 0);
        match path_of(&layout, 0) {
            Path::Stub { from, up, points } => {
                assert_eq!(from, Side::Right);
                assert!(up);
                assert_eq!(points[0], pos2(500.0, right.row_center_y(3)));
                assert_eq!(points[3].y, 0.0);
            }
            other => panic!("expected a stub, got {other:?}"),
        }
    }

    #[test]
    fn both_rows_off_screen_is_skipped_and_not_counted() {
        let left = list(100.0, 100.0, 100);
        let right = list(0.0, 100.0, 100);
        let links = [Link {
            left: 0,
            right: 10,
            look: LinkLook::Confirmed,
        }];
        let layout = lay_out(&links, &left, &right, gap());
        assert!(layout.paths.is_empty());
        assert_eq!(layout.more_above, 0);
        assert_eq!(layout.more_below, 0);
    }

    #[test]
    fn counts_and_stub_ends_with_fourteen_rows_showing() {
        // Rows 3 to 16 show on both sides.
        let left = list(100.0, 400.0, 100);
        let right = list(100.0, 400.0, 100);
        assert_eq!(left.on_screen(), 3..17);
        let mut links = Vec::new();
        for i in 0..3 {
            links.push(Link {
                left: i,
                right: 3 + i,
                look: LinkLook::Confirmed,
            });
        }
        for j in 0..10 {
            links.push(Link {
                left: 17 + j,
                right: 3 + j,
                look: LinkLook::Proposed,
            });
        }
        let layout = lay_out(&links, &left, &right, gap());
        assert_eq!(layout.more_above, 3);
        assert_eq!(layout.more_below, 10);
        assert_eq!(layout.paths.len(), 13);

        let up_ends: Vec<f32> = (0..3).map(|i| path_of(&layout, i).points()[3].x).collect();
        assert!(up_ends[0] != up_ends[1] && up_ends[1] != up_ends[2] && up_ends[0] != up_ends[2]);
        let down_ends: Vec<f32> = (3..13).map(|i| path_of(&layout, i).points()[3].x).collect();
        for (a, x) in down_ends.iter().enumerate() {
            for y in &down_ends[a + 1..] {
                assert!(x != y, "two bottom stubs end at the same x");
            }
        }
    }

    #[test]
    fn links_to_out_of_range_rows_are_skipped_without_panic() {
        let left = list(100.0, 400.0, 100);
        let right = list(100.0, 400.0, 100);
        let links = [
            Link {
                left: 999,
                right: 0,
                look: LinkLook::Confirmed,
            },
            Link {
                left: 3,
                right: 3,
                look: LinkLook::Confirmed,
            },
        ];
        let layout = lay_out(&links, &left, &right, gap());
        assert_eq!(layout.paths.len(), 1);
        assert_eq!(layout.paths[0].0, 1);
    }

    #[test]
    fn nearest_off_screen_picks_the_closest_row_above_and_below() {
        let left = list(100.0, 400.0, 100);
        let right = list(100.0, 400.0, 100);
        let links = [
            Link {
                left: 0,
                right: 3,
                look: LinkLook::Confirmed,
            },
            Link {
                left: 2,
                right: 4,
                look: LinkLook::Confirmed,
            },
            Link {
                left: 17,
                right: 5,
                look: LinkLook::Proposed,
            },
            Link {
                left: 20,
                right: 6,
                look: LinkLook::Proposed,
            },
            Link {
                left: 40,
                right: 40,
                look: LinkLook::Proposed,
            },
        ];
        assert_eq!(
            nearest_off_screen(&links, &left, &right, true),
            Some((Side::Left, 2))
        );
        assert_eq!(
            nearest_off_screen(&links, &left, &right, false),
            Some((Side::Left, 17))
        );
        assert_eq!(nearest_off_screen(&[], &left, &right, true), None);
    }

    #[test]
    fn partner_and_links_of_handle_two_rows_into_one() {
        // Right row 0 has two left partners: rows 0 and 1.
        let links = [
            Link {
                left: 0,
                right: 0,
                look: LinkLook::Confirmed,
            },
            Link {
                left: 1,
                right: 0,
                look: LinkLook::Proposed,
            },
            Link {
                left: 1,
                right: 1,
                look: LinkLook::Confirmed,
            },
        ];
        assert_eq!(partner(&links, Side::Right, 0), Some(0));
        assert_eq!(partner(&links, Side::Left, 1), Some(0));
        assert_eq!(partner(&links, Side::Left, 2), None);
        assert_eq!(links_of(&links, Side::Right, 0), vec![0, 1]);
        assert_eq!(links_of(&links, Side::Left, 1), vec![1, 2]);
        assert!(links_of(&links, Side::Right, 5).is_empty());
    }

    #[test]
    fn more_text_wording() {
        assert_eq!(more_text(3, true), "3 more above");
        assert_eq!(more_text(10, false), "10 more below");
    }

    #[test]
    fn measures_default_and_scale_every_field() {
        let m = Measures::default();
        assert_eq!(m.row_height, 26.0);
        assert_eq!(m.gap_width, 300.0);
        let doubled = m.scaled(2.0);
        assert_eq!(doubled.row_step, 60.0);
        assert_eq!(doubled.text_pad, 28.0);
        assert_eq!(doubled.dot_radius, 1.6);
    }

    /// One hundred rows a side, each left row linked to a right row by the
    /// formula `(i * 7) % 100`, plus a pair of left rows into one right row,
    /// and a link to a row out of range.
    fn wide_links() -> Vec<Link> {
        let mut links: Vec<Link> = (0..100usize)
            .map(|i| Link {
                left: i,
                right: (i * 7) % 100,
                look: LinkLook::Confirmed,
            })
            .collect();
        links.push(Link {
            left: 10,
            right: 50,
            look: LinkLook::Proposed,
        });
        links.push(Link {
            left: 11,
            right: 50,
            look: LinkLook::Proposed,
        });
        links.push(Link {
            left: 100,
            right: 3,
            look: LinkLook::Confirmed,
        });
        links
    }

    #[test]
    fn indexed_layout_matches_the_full_layout() {
        let links = wide_links();
        let index = RowLinkIndex::new(&links, 100, 100);
        for height in [100.0, 400.0] {
            for left_offset in [0.0, 45.0, 1000.0, 2900.0] {
                for right_offset in [0.0, 45.0, 1000.0, 2900.0] {
                    let left = list(left_offset, height, 100);
                    let right = list(right_offset, height, 100);
                    let full = lay_out(&links, &left, &right, gap());
                    let fast = lay_out_indexed(&links, &index, &left, &right, gap());
                    let case = format!("height {height}, offsets {left_offset} and {right_offset}");
                    assert_eq!(fast.paths, full.paths, "{case}");
                    assert_eq!(fast.more_above, full.more_above, "{case}");
                    assert_eq!(fast.more_below, full.more_below, "{case}");
                }
            }
        }
    }

    #[test]
    fn ten_thousand_rows_cost_only_the_visible_rows() {
        const ROWS: usize = 10_000;
        let mut links: Vec<Link> = (0..ROWS)
            .map(|i| Link {
                left: i,
                right: (i * 37) % ROWS,
                look: LinkLook::Confirmed,
            })
            .collect();
        for k in 0..3 {
            links.push(Link {
                left: 5000,
                right: k,
                look: LinkLook::Proposed,
            });
        }
        let index = RowLinkIndex::new(&links, ROWS, ROWS);
        let per_row = (0..ROWS)
            .flat_map(|row| [Side::Left, Side::Right].map(|side| index.of(side, row).len()))
            .max()
            .unwrap_or(0);
        assert_eq!(per_row, 4);

        let window = |offset: f32| ListWindow {
            top: 0.0,
            height: 400.0,
            offset,
            step: 30.0,
            row_height: 26.0,
            count: ROWS,
        };
        let max = window(0.0).max_offset();
        for offset in [0.0, 150_000.0, max] {
            let left = window(offset);
            let right = window(offset);
            let layout = lay_out_indexed(&links, &index, &left, &right, gap());
            let rows = left.on_screen().len() + right.on_screen().len();
            assert!(
                layout.visited <= rows * per_row,
                "offset {offset}: visited {} of a {rows}-row bound",
                layout.visited
            );
            assert!(layout.visited < 200, "offset {offset}: visited {}", layout.visited);
            let full = lay_out(&links, &left, &right, gap());
            assert_eq!(layout.paths, full.paths, "offset {offset}");
        }
    }

    #[test]
    fn link_index_lookups() {
        // Right row 0 has two left partners: rows 0 and 1.
        let links = [
            Link {
                left: 0,
                right: 0,
                look: LinkLook::Confirmed,
            },
            Link {
                left: 1,
                right: 0,
                look: LinkLook::Proposed,
            },
            Link {
                left: 1,
                right: 1,
                look: LinkLook::Confirmed,
            },
        ];
        let index = RowLinkIndex::new(&links, 3, 2);
        assert!(index.matches(&links, 3, 2));
        assert!(!index.matches(&links[..2], 3, 2));
        assert_eq!(index.of(Side::Right, 0).to_vec(), vec![0, 1]);
        assert_eq!(index.of(Side::Left, 1).to_vec(), vec![1, 2]);
        assert!(index.of(Side::Right, 5).is_empty());
        assert!(index.of(Side::Left, 99).is_empty());
        for side in [Side::Left, Side::Right] {
            for row in 0..4 {
                assert_eq!(
                    index.partner(&links, side, row),
                    partner(&links, side, row),
                    "{side:?} row {row}"
                );
            }
        }
    }

    #[test]
    fn nearest_off_screen_indexed_matches() {
        let links = wide_links();
        let index = RowLinkIndex::new(&links, 100, 100);
        for height in [100.0, 400.0] {
            for left_offset in [0.0, 45.0, 1000.0, 2900.0] {
                for right_offset in [0.0, 45.0, 1000.0, 2900.0] {
                    let left = list(left_offset, height, 100);
                    let right = list(right_offset, height, 100);
                    for up in [true, false] {
                        assert_eq!(
                            nearest_off_screen_indexed(&links, &index, &left, &right, up),
                            nearest_off_screen(&links, &left, &right, up),
                            "height {height}, offsets {left_offset} and {right_offset}, up {up}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn fingerprint_changes_with_pairs_looks_and_counts() {
        let a = wide_links();
        let base = links_fingerprint(&a, 100, 100);
        assert_eq!(base, links_fingerprint(&a.clone(), 100, 100), "same input, same print");
        let mut moved = a.clone();
        moved[3].right = (moved[3].right + 1) % 100;
        assert_ne!(base, links_fingerprint(&moved, 100, 100), "a moved end");
        let mut restyled = a.clone();
        restyled[3].look = match restyled[3].look {
            LinkLook::Confirmed => LinkLook::Proposed,
            LinkLook::Proposed => LinkLook::Confirmed,
        };
        assert_ne!(base, links_fingerprint(&restyled, 100, 100), "a changed look");
        assert_ne!(base, links_fingerprint(&a, 101, 100), "a longer left list");
        assert_ne!(base, links_fingerprint(&a, 100, 99), "a shorter right list");
        assert_ne!(base, links_fingerprint(&a[..a.len() - 1], 100, 100), "a dropped link");
    }

    #[test]
    fn index_matches_only_its_own_links_and_counts() {
        let a = wide_links();
        let index = RowLinkIndex::new(&a, 100, 100);
        assert!(index.matches(&a, 100, 100));
        let mut b = a.clone();
        b[0].left = 1;
        assert!(!index.matches(&b, 100, 100), "same count, other pairs");
        assert!(!index.matches(&a[..10], 100, 100), "fewer links");
        assert!(!index.matches(&a, 100, 50), "fewer right rows");
    }

    #[test]
    fn indexed_layout_with_a_stale_index_is_safe() {
        // An index built for 103 links, used with only the first 10: no panic,
        // and no link past the end is drawn.
        let big = wide_links();
        let index = RowLinkIndex::new(&big, 100, 100);
        let small = &big[..10];
        let left = list(0.0, 400.0, 100);
        let right = list(0.0, 400.0, 100);
        let layout = lay_out_indexed(small, &index, &left, &right, gap());
        assert!(layout.paths.iter().all(|(k, _)| *k < small.len()));
        let empty = lay_out_indexed(&[], &index, &left, &right, gap());
        assert!(empty.paths.is_empty());
        let _ = nearest_off_screen_indexed(small, &index, &left, &right, true);
        let _ = nearest_off_screen_indexed(&[], &index, &left, &right, false);
    }
}
