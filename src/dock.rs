//! Docking/tabbing/floating-panel mechanics, generic over an app-supplied
//! tab identity type `T`, shared between the host application and
//! the host application.
//!
//! Ported from the host application's `ssp-app::window` + the drag-to-detach/
//! redock mechanism documented in its
//! `docs/design/2026-07-20-panel-drag-dock-redock-design-brief.md`. Two
//! prior attempts to build this gesture failed by mutating dock state
//! mid-drag, racing egui_dock's own internal drag lifecycle -- confirmed by
//! reading `egui_dock 0.20.1`'s `widgets/dock_area/show/leaf.rs`: once a
//! tab's own drag engages, egui_dock swaps in a *second*,
//! `id.with("dragged")` interact response, but egui keeps attributing the
//! whole drag to the *original* tab-title response throughout -- so a
//! `TabViewer::on_tab_button` response never reports `dragged()`/
//! `drag_started()`. [`detect_tab_drag`] therefore tracks drags passively
//! via raw pointer state, and all dock-state mutation happens on the release
//! frame via [`classify_drag_release`]/[`move_panel`] -- which callers must
//! run **after both dock areas have shown**, once egui_dock has fully
//! resolved its own same-frame drag handling. Do not "simplify" this
//! ordering; it's the entire fix, not an implementation detail.
//!
//! What stays app-specific: everything about *what a tab is* beyond its bare
//! identity -- title text and content rendering go through [`DockHost`];
//! detached-OS-window lifecycle (`eframe::show_viewport_deferred`, boot-vs-
//! live geometry, action dispatch) is main-loop code that stays in each app,
//! since a shared crate can't own per-app viewport state. `egui_dock` is
//! this crate's first non-`egui` dependency, pinned to an exact patch
//! (`=0.22.0`) since the fix above depends on that patch's specific internal
//! behavior -- an incidental minor bump could silently change or fix it out
//! from under `detect_tab_drag`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Bound set for a tab's identity type: cheap to copy, usable as a map key,
/// and hashable into a stable [`egui::ViewportId`] for its detached window.
pub trait TabId: Copy + Eq + std::hash::Hash + std::fmt::Debug {}
impl<T: Copy + Eq + std::hash::Hash + std::fmt::Debug> TabId for T {}

/// Which of the two docks a tab lives in. Fixed at two sides -- nothing in
/// either app's design asks for more, and the drag-release classification
/// below is written specifically in terms of "own side / opposite side".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockSide {
    Left,
    Right,
}

impl DockSide {
    pub fn opposite(self) -> DockSide {
        match self {
            DockSide::Left => DockSide::Right,
            DockSide::Right => DockSide::Left,
        }
    }
}

/// Where a panel should be placed. Mirrors each app's own persisted
/// placement enum (e.g. the host app's `PanelPlacement`), but stays deliberately
/// smaller and non-serializable -- it's the vocabulary [`move_panel`]
/// operates on, not a storage format. Apps keep their own enum for
/// persistence and convert to/from this at the call site.
///
/// Deliberately *not* extended with a `Central` variant alongside the new
/// [`DockRegion`] below: [`move_panel`] only ever mutates the two persistent
/// `left`/`right` `DockState`s it's handed, the same as before this change.
/// A central pane tree is a third `DockState` this crate has no handle to
/// and no opinion about (mirroring the module doc's point that detached-
/// window lifecycle stays app-side) -- so a drag that resolves to the
/// central region is something the caller (the host app) places into its own
/// `DockState` itself, the same way it already owns floating/hidden
/// bookkeeping this enum's other variants don't touch either.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockTarget {
    Side(DockSide),
    Floating,
    Hidden,
}

/// A drop region's role within whichever window it lives in. `Left`/`Right`
/// mirror [`DockSide`]; `Central` is the pane tree over the drawing canvas
/// that only some apps (currently the host app) have.
///
/// Kept separate from `DockSide` rather than adding a third variant there:
/// `DockSide` is still exactly what [`move_panel`], [`DockMenuAction`], and
/// `TabViewerAdapter`'s side-relative menu logic want for the two
/// *persistent* docks, and every one of those call sites is unconditional
/// two-arm logic (`opposite()`, "move to the other side") that a `Central`
/// arm would either have to panic on or silently mishandle. Forcing the host app --
/// which has no central tree at all -- to reckon with that arm for code it
/// never touches would be exactly the wart the task brief warned against.
/// `DockRegion` exists only in the drag-classification vocabulary below,
/// where a third, dock-tree-less role is exactly what's needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DockRegion {
    Left,
    Right,
    Central,
    /// An in-window free-floating card, identified by the host's stable id.
    Card(u32),
}

impl From<DockSide> for DockRegion {
    fn from(side: DockSide) -> Self {
        match side {
            DockSide::Left => DockRegion::Left,
            DockSide::Right => DockRegion::Right,
        }
    }
}

/// Full identity of a drop region: which OS window it's in, plus its role
/// within that window. Window identity reuses `egui`'s own [`egui::ViewportId`]
/// rather than a crate-invented generic parameter -- this crate already
/// depends on `egui`, both apps already address their detached windows by
/// `ViewportId` (`show_viewport_deferred`), and a parallel window-id type
/// here would just be another thing to keep in sync with theirs for no
/// benefit, violating the constraint that this crate must not depend on
/// either app's own types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DockRegionId {
    pub window: egui::ViewportId,
    pub role: DockRegion,
}

/// Live state of an in-progress docked-tab drag, tracked passively by
/// [`detect_tab_drag`] and consumed only on pointer release, by
/// [`classify_drag_release`].
#[derive(Clone, Copy, Debug)]
pub struct TabDrag<T: TabId> {
    pub tab: T,
    /// The region (window + role) the drag started from, so release can
    /// tell "dropped back on my own region" (egui_dock already handled the
    /// reorder) from "a different region" from "open space". `None` for a
    /// drag with no originating dock region to speak of.
    pub source: Option<DockRegionId>,
    /// Accumulated drag path length in points, to ignore twitchy clicks.
    pub dist: f32,
}

/// Default minimum accumulated drag path (points) before a tab drag counts
/// as a deliberate drag-out rather than a twitchy click on the tab.
pub const DETACH_MIN_DRAG_PX: f32 = 30.0;

/// Passive drag tracking for one tab's `TabViewer::on_tab_button` call --
/// see this module's doc comment for why this can't use
/// `response.dragged()`. Returns `Some` only once a real drag is confirmed
/// (press origin inside the tab's rect, egui "decidedly dragging"); the
/// caller should store it into whatever `Option<TabDrag<T>>` it threads
/// through the frame.
pub fn detect_tab_drag<T: TabId>(
    tab: T,
    response: &egui::Response,
    source: Option<DockRegionId>,
) -> Option<TabDrag<T>> {
    let (down, origin, latest, decided) = response.ctx.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.press_origin(),
            i.pointer.latest_pos(),
            i.pointer.is_decidedly_dragging(),
        )
    });
    if down && decided {
        if let (Some(origin), Some(latest)) = (origin, latest) {
            if response.rect.contains(origin) {
                return Some(TabDrag {
                    tab,
                    source,
                    dist: (latest - origin).length(),
                });
            }
        }
    }
    None
}

/// Where a released tab drag implies moving to.
#[derive(Clone, Copy, Debug)]
pub enum DragTarget {
    /// Dropped on a named region -- `Left`/`Right` mean exactly what they
    /// did before (call [`move_panel`] with `DockTarget::Side`); `Central`
    /// (or any region in a window other than the one the drag started in)
    /// is the caller's own `DockState` to place into, per [`DockTarget`]'s
    /// doc comment.
    Region(DockRegionId),
    /// Open-space drop, clear of every candidate region in every window --
    /// caller should detach to a brand-new OS window spawned at this
    /// position (position handling itself stays app-side, since it's tied
    /// to each app's own `show_viewport_deferred`/boot-geometry setup).
    ///
    /// This position is in the *shared coordinate space* [`classify_drag_release`]
    /// is called with (see its doc comment) -- for a single-window caller
    /// that's just window-local pixels as before; a cross-window caller
    /// must convert to that same space before using it to place the new
    /// window.
    FloatingAt(egui::Pos2),
}

/// What a released drag resolved to.
#[derive(Clone, Copy, Debug)]
pub enum ReleaseAction<T: TabId> {
    /// A click (never exceeded the distance threshold), or dropped back on
    /// its own source dock -- egui_dock already resolved the reorder/split.
    NoOp,
    MoveTo {
        tab: T,
        target: DragTarget,
    },
}

/// Result of [`classify_drag_release`] for the current frame.
#[derive(Clone, Copy, Debug)]
pub enum DragReleaseOutcome<T: TabId> {
    /// Not yet released; still mid-drag. `ghost_at` is the pointer position
    /// over open space (outside both docks), if any -- pass it to
    /// [`draw_detach_ghost`] for "release here to float" feedback. `None`
    /// while hovering a dock, where egui_dock's own reorder/split feedback
    /// already covers it.
    StillDragging { ghost_at: Option<egui::Pos2> },
    /// The pointer vanished mid-drag without a release event reaching us
    /// (window focus loss, etc.) -- caller should drop the tracked
    /// `TabDrag` without acting on it.
    Lost,
    /// Released this frame. Caller should always clear the tracked
    /// `TabDrag` here, then act on `action`.
    Released { action: ReleaseAction<T> },
}

/// One candidate drop target for the current frame: a named region's
/// on-screen rect. A caller with the historical two side docks supplies two
/// of these (`Left`, `Right`) tagged with its single window; a caller with a
/// central pane tree adds a third (`Central`); cross-window dragging falls
/// out of the same list by including regions tagged with other windows'
/// `ViewportId`s -- there's no separate "which window" parameter, because
/// the region list already says, per candidate, which window it belongs to.
///
/// `rect` must be in the same shared coordinate space `pointer_pos` is given
/// in to [`classify_drag_release`] -- see that function's doc comment.
#[derive(Clone, Copy, Debug)]
pub struct DropRegion {
    pub id: DockRegionId,
    pub rect: egui::Rect,
}

/// Classify a drag-in-progress or just-released tab drag against this
/// frame's candidate drop regions. Must be called **once per frame, after
/// every dock area (in every window) has shown** -- see the module doc
/// comment for why; this function itself doesn't and can't enforce that
/// ordering, since it has no visibility into when the caller invoked it.
///
/// `pointer_pos` and every `regions[_].rect` must be given in one shared
/// coordinate space. Egui's own pointer positions are local to whichever
/// viewport reported them, so a cross-window caller must translate both the
/// pointer position and each other window's region rects into a common
/// frame (e.g. each viewport's own screen-space `inner_rect.min` offset,
/// which a multi-viewport caller already has on hand to place detached
/// windows) before calling this. A single-window caller with no central
/// region can ignore this entirely and keep passing window-local pixels, as
/// before.
pub fn classify_drag_release<T: TabId>(
    drag: &TabDrag<T>,
    released: bool,
    pointer_down: bool,
    pointer_pos: Option<egui::Pos2>,
    regions: &[DropRegion],
    min_drag_px: f32,
) -> DragReleaseOutcome<T> {
    let region_at = |pos: egui::Pos2| regions.iter().find(|r| r.rect.contains(pos));

    if !released {
        if !pointer_down {
            return DragReleaseOutcome::Lost;
        }
        if drag.dist > min_drag_px {
            if let Some(pos) = pointer_pos {
                if region_at(pos).is_none() {
                    return DragReleaseOutcome::StillDragging {
                        ghost_at: Some(pos),
                    };
                }
            }
        }
        return DragReleaseOutcome::StillDragging { ghost_at: None };
    }

    if drag.dist <= min_drag_px {
        return DragReleaseOutcome::Released {
            action: ReleaseAction::NoOp,
        };
    }
    let Some(pos) = pointer_pos else {
        return DragReleaseOutcome::Released {
            action: ReleaseAction::NoOp,
        };
    };
    let action = match region_at(pos) {
        // Dropped back on exactly the region it started from -- egui_dock
        // already resolved the reorder/split for that dock area itself.
        Some(hit) if drag.source == Some(hit.id) => ReleaseAction::NoOp,
        Some(hit) => ReleaseAction::MoveTo {
            tab: drag.tab,
            target: DragTarget::Region(hit.id),
        },
        None => ReleaseAction::MoveTo {
            tab: drag.tab,
            target: DragTarget::FloatingAt(pos),
        },
    };
    DragReleaseOutcome::Released { action }
}

/// Like [`classify_drag_release`], but a drop over open space (beyond every
/// region, so it would float the tab) counts as nothing: the result is a
/// `NoOp`, and no ghost is asked for while the pointer is there. Use it when
/// an app wants drops only on its own tab rows and panes. Drops on a region
/// classify exactly as before.
pub fn classify_drag_release_ignoring_open_space<T: TabId>(
    drag: &TabDrag<T>,
    released: bool,
    pointer_down: bool,
    pointer_pos: Option<egui::Pos2>,
    regions: &[DropRegion],
    min_drag_px: f32,
) -> DragReleaseOutcome<T> {
    match classify_drag_release(drag, released, pointer_down, pointer_pos, regions, min_drag_px) {
        DragReleaseOutcome::StillDragging { .. } => {
            DragReleaseOutcome::StillDragging { ghost_at: None }
        }
        DragReleaseOutcome::Released {
            action: ReleaseAction::MoveTo {
                target: DragTarget::FloatingAt(_),
                ..
            },
        } => DragReleaseOutcome::Released {
            action: ReleaseAction::NoOp,
        },
        other => other,
    }
}

/// Cursor-following outline shown while a tab drag is over open space --
/// egui_dock's own ghost-tab preview is clipped to the dock panel and gives
/// no feedback once the pointer leaves it.
pub fn draw_detach_ghost(ctx: &egui::Context, pos: egui::Pos2, title: &str) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("tab_detach_ghost"),
    ));
    let rect = egui::Rect::from_min_size(pos + egui::vec2(14.0, 10.0), egui::vec2(180.0, 110.0));
    let colors = crate::interface_tokens::interface_colors(ctx);
    painter.rect_filled(rect, 4.0, colors.drop_target);
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, colors.drop_target_border),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.min + egui::vec2(8.0, 6.0),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(12.0),
        colors.drop_target_text,
    );
}

/// Text room inside a tab on each side, the same as a connected tab's.
const GHOST_TEXT_PADDING: f32 = 16.0;
/// Opacity of the dragged tab: nearly solid, so its name reads over a drawing.
const GHOST_ALPHA: u8 = 236;

/// The floating-surface look of the dragged tab: the shared shadow and edge,
/// with the theme's ghost outline as the hairline.
fn ghost_floating_colors(colors: &crate::interface_tokens::InterfaceColors) -> crate::floating_surface::FloatingColors {
    crate::floating_surface::FloatingColors {
        card_shadow: colors.card_shadow,
        border_width: 1.0,
        border: colors.drop_target_border,
        rim_width: 0.0,
        rim_color: egui::Color32::TRANSPARENT,
    }
}

/// The shared drop shadow under the dragged tab's box.
fn ghost_shadow(rect: egui::Rect, colors: &crate::interface_tokens::InterfaceColors) -> egui::Shape {
    egui::Shape::Rect(
        crate::floating_surface::shadow(&ghost_floating_colors(colors))
            .as_shape(rect, crate::floating_surface::corner_radius()),
    )
}

/// The fill of the dragged tab: `base` at the ghost's opacity.
pub fn detach_tab_ghost_fill(base: egui::Color32) -> egui::Color32 {
    base.gamma_multiply(f32::from(GHOST_ALPHA) / 255.0)
}

/// The name the dragged tab shows: cut at the widest tab, with the suffix
/// (such as a sheet number) kept whole.
pub fn detach_tab_ghost_label(
    name: &str,
    suffix: &str,
    widest: f32,
    measure: impl Fn(&str) -> f32,
) -> String {
    crate::connected_tabs::cut_tab_name(
        name,
        suffix,
        widest - 2.0 * GHOST_TEXT_PADDING,
        measure,
    )
}

/// The dragged tab's box: a tab's height, and its text plus padding wide.
pub fn detach_tab_ghost_rect(pos: egui::Pos2, text_width: f32) -> egui::Rect {
    egui::Rect::from_min_size(
        pos,
        egui::vec2(
            text_width + 2.0 * GHOST_TEXT_PADDING,
            crate::spacing::ROW_HEIGHT_COMPACT,
        ),
    )
}

/// The font a connected tab's name uses: the app's Button text style, with the
/// same 14 point fallback the connected tabs use.
fn ghost_tab_font(style: &egui::Style) -> egui::FontId {
    style
        .text_styles
        .get(&egui::TextStyle::Button)
        .cloned()
        .unwrap_or_else(|| egui::FontId::proportional(14.0))
}

/// The room for a picture, just after the name inside a ghost tab.
fn ghost_picture_slot(tab: egui::Rect, text_width: f32, picture_width: f32) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(tab.left() + GHOST_TEXT_PADDING + text_width, tab.top()),
        egui::vec2(picture_width, tab.height()),
    )
}

/// Cursor-following tab, drawn like a connected tab (rounded top corners,
/// the name at the tab's padding) but see-through. Use it for a tab dragged
/// over open space. [`draw_detach_ghost`] stays as it was.
pub fn draw_detach_tab_ghost(
    ctx: &egui::Context,
    pos: egui::Pos2,
    name: &str,
    suffix: &str,
) {
    draw_detach_tab_ghost_with_picture(ctx, pos, name, suffix, 0.0, |_, _| {});
}

/// [`draw_detach_tab_ghost`] with a small picture after the name, as a
/// connected tab has. `picture_width` is the room in points (0 for none), and
/// `paint_picture` draws into the room it reserved, like
/// `ConnectedTabsContent::paint_picture`.
pub fn draw_detach_tab_ghost_with_picture(
    ctx: &egui::Context,
    pos: egui::Pos2,
    name: &str,
    suffix: &str,
    picture_width: f32,
    paint_picture: impl FnOnce(&egui::Painter, egui::Rect),
) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        crate::layers::Layer::DragFeedback.order(),
        egui::Id::unique("tab_detach_tab_ghost"),
    ));
    let font = ghost_tab_font(&ctx.global_style());
    let picture_width = picture_width.max(0.0);
    let colors = crate::interface_tokens::interface_colors(ctx);
    let label = detach_tab_ghost_label(
        name,
        suffix,
        crate::connected_tabs::WIDEST_TAB_WIDTH - picture_width,
        |text| {
            painter
                .layout_no_wrap(text.to_owned(), font.clone(), colors.drop_target_text)
                .size()
                .x
        },
    );
    let galley = painter.layout_no_wrap(label, font, colors.drop_target_text);
    let text_width = galley.size().x;
    let rect = detach_tab_ghost_rect(
        pos + egui::vec2(14.0, 10.0),
        text_width + picture_width,
    );
    let radius = crate::floating_surface::corner_radius();
    painter.add(ghost_shadow(rect, &colors));
    painter.rect_filled(rect, radius, detach_tab_ghost_fill(colors.popup_background));
    painter.rect_stroke(
        rect,
        radius,
        crate::floating_surface::edge_stroke(&ghost_floating_colors(&colors)),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        egui::pos2(
            rect.left() + GHOST_TEXT_PADDING,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        colors.drop_target_text,
    );
    if picture_width > 0.0 {
        paint_picture(&painter, ghost_picture_slot(rect, text_width, picture_width));
    }
}

/// Removes `panel` from both docks (if present) and forgets its proximity-
/// redock history, then re-places it per `target`. The `redock_watch`
/// removal is unconditional and happens for every call, not just a move to
/// `Floating` -- a freshly (re)placed panel must never inherit an
/// `ever_moved` flag from a previous detached life, or a window re-detached
/// near the main window's edge could auto-redock itself moments after
/// spawning. `Floating`/`Hidden` targets don't touch either `DockState`;
/// the caller owns whatever set/map tracks which panels are currently
/// floating (this crate doesn't own that collection -- see the module doc).
pub fn move_panel<T: TabId>(
    panel: T,
    target: DockTarget,
    left: &mut egui_dock::DockState<T>,
    right: &mut egui_dock::DockState<T>,
    redock_watch: &mut HashMap<T, RedockWatch>,
) {
    if let Some(loc) = left.find_tab(&panel) {
        left.remove_tab(loc);
    }
    if let Some(loc) = right.find_tab(&panel) {
        right.remove_tab(loc);
    }
    redock_watch.remove(&panel);

    if let DockTarget::Side(side) = target {
        match side {
            DockSide::Left => left.push_to_first_leaf(panel),
            DockSide::Right => right.push_to_first_leaf(panel),
        }
    }
}

// ---------------------------------------------------------------------------
// Redock-by-proximity: drag a detached OS window near the main window's
// edge and hold it there briefly to redock it. Pure proximity/stability
// math, callable every frame a detached window is visible.
// ---------------------------------------------------------------------------

/// Default screen-pixel distance from the main window's edge that arms
/// auto-redock.
pub const REDOCK_SNAP_PX: f32 = 40.0;
/// Default duration (ms) a detached window must stay put once armed before
/// it actually redocks.
pub const REDOCK_STABLE_MS: u64 = 400;

/// Per-tab bookkeeping for [`poll_redock`].
#[derive(Clone, Copy, Debug)]
pub struct RedockWatch {
    rect: egui::Rect,
    last_change: Instant,
    /// Precondition for auto-redock: an actual drag must have moved this
    /// window at some point, so a window merely resting near the edge (at
    /// boot, or freshly spawned there by drag-detach) never self-redocks.
    ever_moved: bool,
}

/// Outcome of one [`poll_redock`] check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedockPollOutcome {
    /// Not near an edge (or near but never actually dragged there) -- no
    /// action.
    Idle,
    /// Near an edge but hasn't been stable long enough yet -- caller should
    /// keep repainting (egui is reactive; once the OS drag stops emitting
    /// Moved events, no more frames run on their own, so the stability
    /// timer needs a nudge to get re-checked).
    Watching,
    /// Near an edge and stable for the required duration -- caller should
    /// redock to `side` and remove this tab's watch entry.
    Redock { side: DockSide },
}

/// Proximity + stability check for one detached window's on-screen rect
/// against the main window's rect, called every frame a detached window is
/// visible. There's no OS-level "window drag stopped" signal to hook (unlike
/// an egui-internal `Response::drag_stopped()`), so "stopped" is
/// approximated as "this rect hasn't changed in `stable`".
pub fn poll_redock<T: TabId>(
    tab: T,
    current_rect: egui::Rect,
    main_window_rect: egui::Rect,
    watch: &mut HashMap<T, RedockWatch>,
    snap_px: f32,
    stable: Duration,
) -> RedockPollOutcome {
    let now = Instant::now();
    let entry = watch.entry(tab).or_insert(RedockWatch {
        rect: current_rect,
        last_change: now,
        ever_moved: false,
    });
    if (entry.rect.min - current_rect.min).length() >= 1.0
        || (entry.rect.max - current_rect.max).length() >= 1.0
    {
        *entry = RedockWatch {
            rect: current_rect,
            last_change: now,
            ever_moved: true,
        };
    }
    let vertical_overlap =
        current_rect.min.y < main_window_rect.max.y && current_rect.max.y > main_window_rect.min.y;
    let near_left = (current_rect.left() - main_window_rect.left()).abs() < snap_px;
    let near_right = (current_rect.right() - main_window_rect.right()).abs() < snap_px;
    if vertical_overlap && (near_left || near_right) && entry.ever_moved {
        if now.duration_since(entry.last_change) >= stable {
            let side = if near_left {
                DockSide::Left
            } else {
                DockSide::Right
            };
            return RedockPollOutcome::Redock { side };
        }
        return RedockPollOutcome::Watching;
    }
    RedockPollOutcome::Idle
}

// ---------------------------------------------------------------------------
// TabViewer adapter
// ---------------------------------------------------------------------------

/// App-specific rendering hooks a docked tab needs but this crate can't
/// provide generically: what to draw for a tab's content, and its title.
/// Deliberately built fresh each frame by the caller (so it can freely
/// borrow that frame's panel-content data) rather than owning it long-term
/// -- same reasoning as `menu::MenuHost`.
pub trait DockHost<T: TabId> {
    /// Human-readable title for a tab. Centralizing this in one `DockHost`
    /// impl (rather than re-matching the tab type at every call site) is
    /// itself a correctness win: the host app's pre-extraction code had this same
    /// match duplicated 4 times, and a fifth call site was easy to forget.
    fn title(&self, tab: T) -> String;

    /// Render this tab's content into `ui`.
    ///
    /// The caller ([`TabViewerAdapter::ui`]) wraps this in `ScrollArea::both()`,
    /// so content does not need to provide its own scrolling to stay reachable
    /// in a narrow or short dock -- it can simply lay itself out at natural
    /// size. A content fn that wants to fill the dock exactly (a canvas, a
    /// splitter) rather than scroll should say so in its own doc comment,
    /// since it now sits inside a `ScrollArea` implicitly.
    fn content(&mut self, ui: &mut egui::Ui, tab: T);

    /// Which scroll contract this tab needs inside its host. `Both` preserves
    /// the historical adapter behavior; `Vertical` avoids horizontal bars;
    /// `Own` lets a bounded host (such as a card) provide its own scrollers.
    fn scroll_mode(&self, _tab: T) -> TabScroll {
        TabScroll::Both
    }

    /// Optional natural body height in points, if the panel already knows it
    /// without relying on the adapter's scroll measurement.
    fn natural_height(&self, _tab: T) -> Option<f32> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabScroll {
    Both,
    Vertical,
    Own,
}

/// Last measured natural tab height, if that tab has been shown.
pub fn measured_natural_height<T: TabId>(ctx: &egui::Context, tab: T) -> Option<f32> {
    ctx.data(|d| {
        d.get_temp::<f32>(egui::Id::unique((
            "spatial_ui_kit_dock_natural_height",
            tab,
        )))
    })
}

/// Requested from a tab's right-click context menu -- caller applies it via
/// [`move_panel`] after the dock area has shown, the same way a resolved
/// drag is applied.
#[derive(Clone, Copy, Debug)]
pub enum DockMenuAction<T: TabId> {
    Detach(T),
    MoveTo(T, DockSide),
}

/// Wraps a [`DockHost`] as an `egui_dock::TabViewer`, owning the fixed
/// policy every consuming app needs identically: real OS windows only for
/// floating panels (`allowed_in_windows` fixed to `false` -- egui_dock's own
/// same-window floating surfaces are explicitly not an option here, see the
/// module doc), tabs always closeable, drag tracked passively via
/// [`detect_tab_drag`] rather than through `egui_dock`'s own drag response.
pub struct TabViewerAdapter<'h, T: TabId, H: DockHost<T>> {
    pub host: &'h mut H,
    pub tab_drag: &'h mut Option<TabDrag<T>>,
    pub side: Option<DockSide>,
    /// Region identity used for card-to-card tab drags. Existing consumers
    /// continue to get their Left/Right identity from `side`.
    pub region: Option<DockRegion>,
    /// Which window this dock area is showing in, so a drag it detects can
    /// be tagged with a full [`DockRegionId`] (window + role) rather than
    /// just a bare side -- required for [`classify_drag_release`] to tell
    /// "dropped back on my own region" apart across windows. A single-
    /// window caller just passes its one `ViewportId` (`egui::ViewportId::ROOT`
    /// for the main window) and never notices the extra field mattering.
    pub window: egui::ViewportId,
    pub closed_tabs: Vec<T>,
    pub menu_action: Option<DockMenuAction<T>>,
    /// Tabs that are alone in their pane. They draw as a plain title, with no
    /// tab shape, since there is nothing to tell apart or switch between.
    pub lone_tabs: Vec<T>,
}

impl<'h, T: TabId, H: DockHost<T>> TabViewerAdapter<'h, T, H> {
    pub fn new(
        host: &'h mut H,
        tab_drag: &'h mut Option<TabDrag<T>>,
        side: Option<DockSide>,
        window: egui::ViewportId,
    ) -> Self {
        Self {
            host,
            tab_drag,
            side,
            region: side.map(DockRegion::from),
            window,
            closed_tabs: Vec::new(),
            menu_action: None,
            lone_tabs: Vec::new(),
        }
    }

    pub fn for_card(
        host: &'h mut H,
        tab_drag: &'h mut Option<TabDrag<T>>,
        card_id: u32,
        window: egui::ViewportId,
    ) -> Self {
        let mut adapter = Self::new(host, tab_drag, None, window);
        adapter.region = Some(DockRegion::Card(card_id));
        adapter
    }
}

impl<'h, T: TabId, H: DockHost<T>> egui_dock::TabViewer for TabViewerAdapter<'h, T, H> {
    type Tab = T;

    fn id(&mut self, tab: &mut Self::Tab) -> egui::Id {
        egui::Id::unique(self.title(tab).text())
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        let host = &mut self.host;
        let tab = *tab;
        let measured = match host.scroll_mode(tab) {
            TabScroll::Both => {
                egui::ScrollArea::both()
                    .id_salt(("dock_tab_scroll", tab))
                    .show(ui, |ui| host.content(ui, tab))
                    .content_size
                    .y
            }
            TabScroll::Vertical => {
                egui::ScrollArea::vertical()
                    .id_salt(("dock_tab_scroll", tab))
                    .show(ui, |ui| host.content(ui, tab))
                    .content_size
                    .y
            }
            TabScroll::Own => {
                let start = ui.cursor().top();
                host.content(ui, tab);
                (ui.min_rect().bottom() - start).max(0.0)
            }
        };
        let measured = host.natural_height(tab).unwrap_or(measured);
        ui.ctx().data_mut(|d| {
            d.insert_temp(
                egui::Id::unique(("spatial_ui_kit_dock_natural_height", tab)),
                measured,
            )
        });
    }

    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        // Three no-break spaces of room on the right for the hover-only close X.
        format!("{}\u{a0}\u{a0}\u{a0}", self.host.title(*tab)).into()
    }

    fn closeable(&mut self, _tab: &mut Self::Tab) -> bool {
        true
    }

    fn on_close(&mut self, tab: &mut Self::Tab) -> egui_dock::widgets::tab_viewer::OnCloseResponse {
        self.closed_tabs.push(*tab);
        egui_dock::widgets::tab_viewer::OnCloseResponse::Close
    }

    fn allowed_in_windows(&self, _tab: &mut Self::Tab) -> bool {
        false
    }

    fn tab_style_override(
        &self,
        tab: &Self::Tab,
        global_style: &egui_dock::TabStyle,
    ) -> Option<egui_dock::TabStyle> {
        if !self.lone_tabs.contains(tab) {
            return None;
        }
        // No fill, no outline, in every state: just the title text.
        let mut style = global_style.clone();
        let title_color = style.active.text_color;
        for state in [
            &mut style.active,
            &mut style.inactive,
            &mut style.focused,
            &mut style.hovered,
            &mut style.active_with_kb_focus,
            &mut style.inactive_with_kb_focus,
            &mut style.focused_with_kb_focus,
        ] {
            state.bg_fill = egui::Color32::TRANSPARENT;
            state.outline_color = egui::Color32::TRANSPARENT;
            state.text_color = title_color;
        }
        Some(style)
    }

    fn context_menu(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab, _node: egui_dock::NodePath) {
        if ui.button("Detach to Floating Window").clicked() {
            self.menu_action = Some(DockMenuAction::Detach(*tab));
            ui.close();
        }
        let target_side = match self.side {
            Some(DockSide::Left) => DockSide::Right,
            _ => DockSide::Left,
        };
        let label = match target_side {
            DockSide::Left => "Move to Left Side",
            DockSide::Right => "Move to Right Side",
        };
        if ui.button(label).clicked() {
            self.menu_action = Some(DockMenuAction::MoveTo(*tab, target_side));
            ui.close();
        }
    }

    /// See the module doc comment for why this uses [`detect_tab_drag`]'s
    /// raw-pointer-state approach instead of `response.dragged()`.
    fn on_tab_button(&mut self, tab: &mut Self::Tab, response: &egui::Response) {
        let source = self.region.map(|role| DockRegionId {
            window: self.window,
            role,
        });
        if let Some(drag) = detect_tab_drag(*tab, response, source) {
            *self.tab_drag = Some(drag);
        }
        // The host turns egui_dock's own close buttons off (`show_close_buttons
        // (false)`), which frees their 24 pt per tab; the X is drawn, and its
        // click handled, here.
        if hover_close_x(response) {
            self.closed_tabs.push(*tab);
        }
        // Where this tab's button was drawn this frame, for a host that paints
        // the pane outline itself and must leave a gap under the active tab.
        response
            .ctx
            .data_mut(|d| d.insert_temp(tab_rect_id(*tab), response.rect));
    }
}

fn tab_rect_id<T: TabId>(tab: T) -> egui::Id {
    egui::Id::unique(("spatial_ui_kit_dock_tab_rect", tab))
}

/// The rectangle the adapter last drew `tab`'s button in, if it has been drawn.
pub fn tab_rect<T: TabId>(ctx: &egui::Context, tab: T) -> Option<egui::Rect> {
    ctx.data(|d| d.get_temp(tab_rect_id(tab)))
}

/// Draws the tab's close X, only while the tab is hovered, over the right-hand
/// padding the title leaves for it (see `TabViewerAdapter::title`). Returns
/// true on the frame the X itself is clicked.
/// Context-data key for the close X's left shift, set by a styled connected
/// dock before its tabs are drawn. Absent means no shift.
pub fn close_x_shift_id() -> egui::Id {
    egui::Id::NULL.with("spatial_ui_kit.dock.close_x_shift")
}

fn hover_close_x(response: &egui::Response) -> bool {
    const CLOSE_SLOT: f32 = 18.0;
    const X_SIZE: f32 = 8.0;
    if !response.hovered() {
        return false;
    }
    let side = CLOSE_SLOT.min(response.rect.height());
    // A styled dock with reserved close room draws the X further left.
    let shift = response
        .ctx
        .data(|d| d.get_temp::<f32>(close_x_shift_id()))
        .unwrap_or(0.0);
    let slot = egui::Rect::from_center_size(
        egui::pos2(
            response.rect.right() - side / 2.0 - shift,
            response.rect.center().y,
        ),
        egui::Vec2::splat(side),
    );
    let over_x = response
        .ctx
        .pointer_hover_pos()
        .is_some_and(|p| slot.contains(p));
    let style = response.ctx.global_style();
    let visuals = &style.visuals;
    let color = if over_x {
        visuals.strong_text_color()
    } else {
        visuals.weak_text_color()
    };
    let painter = response
        .ctx
        .layer_painter(response.layer_id)
        .with_clip_rect(response.rect);
    if over_x {
        painter.rect_filled(slot.shrink(2.0), 4.0, visuals.widgets.hovered.weak_bg_fill);
    }
    crate::glyphs::close_x(
        &painter,
        egui::Rect::from_center_size(slot.center(), egui::vec2(X_SIZE, X_SIZE)),
        color,
    );
    over_x && response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
    }

    fn win(n: u64) -> egui::ViewportId {
        egui::ViewportId(egui::Id::unique(("test_window", n)))
    }

    fn region(window: egui::ViewportId, role: DockRegion, r: egui::Rect) -> DropRegion {
        DropRegion {
            id: DockRegionId { window, role },
            rect: r,
        }
    }

    fn drag(tab: u32, source: Option<DockRegionId>, dist: f32) -> TabDrag<u32> {
        TabDrag { tab, source, dist }
    }

    #[test]
    fn sub_threshold_release_is_a_click_no_op() {
        let main = win(0);
        let d = drag(
            1,
            Some(DockRegionId {
                window: main,
                role: DockRegion::Left,
            }),
            5.0,
        );
        let regions = [region(main, DockRegion::Left, rect(0.0, 0.0, 100.0, 100.0))];
        let outcome = classify_drag_release(
            &d,
            true,
            false,
            Some(egui::pos2(50.0, 50.0)),
            &regions,
            30.0,
        );
        assert!(matches!(
            outcome,
            DragReleaseOutcome::Released {
                action: ReleaseAction::NoOp
            }
        ));
    }

    #[test]
    fn drop_on_own_source_region_is_no_op() {
        let main = win(0);
        let source = DockRegionId {
            window: main,
            role: DockRegion::Left,
        };
        let d = drag(1, Some(source), 50.0);
        let regions = [region(main, DockRegion::Left, rect(0.0, 0.0, 100.0, 100.0))];
        let outcome = classify_drag_release(
            &d,
            true,
            false,
            Some(egui::pos2(50.0, 50.0)),
            &regions,
            30.0,
        );
        assert!(matches!(
            outcome,
            DragReleaseOutcome::Released {
                action: ReleaseAction::NoOp
            }
        ));
    }

    #[test]
    fn drop_on_opposite_dock_moves_there() {
        let main = win(0);
        let source = DockRegionId {
            window: main,
            role: DockRegion::Left,
        };
        let d = drag(1, Some(source), 50.0);
        let regions = [
            region(main, DockRegion::Left, rect(0.0, 0.0, 100.0, 100.0)),
            region(main, DockRegion::Right, rect(200.0, 0.0, 100.0, 100.0)),
        ];
        let outcome = classify_drag_release(
            &d,
            true,
            false,
            Some(egui::pos2(250.0, 50.0)),
            &regions,
            30.0,
        );
        match outcome {
            DragReleaseOutcome::Released {
                action:
                    ReleaseAction::MoveTo {
                        tab,
                        target:
                            DragTarget::Region(DockRegionId {
                                window,
                                role: DockRegion::Right,
                            }),
                    },
            } => {
                assert_eq!(tab, 1);
                assert_eq!(window, main);
            }
            other => panic!("expected move to right side, got {other:?}"),
        }
    }

    #[test]
    fn drop_on_central_region_docks_there_instead_of_floating() {
        // The whole point of the redesign: the central canvas area used to
        // be indistinguishable from open space (-> float). With a tagged
        // `Central` region, the same drop now resolves to that region.
        let main = win(0);
        let source = DockRegionId {
            window: main,
            role: DockRegion::Left,
        };
        let d = drag(1, Some(source), 50.0);
        let regions = [
            region(main, DockRegion::Left, rect(0.0, 0.0, 100.0, 100.0)),
            region(main, DockRegion::Right, rect(300.0, 0.0, 100.0, 100.0)),
            region(main, DockRegion::Central, rect(100.0, 0.0, 200.0, 100.0)),
        ];
        let outcome = classify_drag_release(
            &d,
            true,
            false,
            Some(egui::pos2(150.0, 50.0)),
            &regions,
            30.0,
        );
        match outcome {
            DragReleaseOutcome::Released {
                action:
                    ReleaseAction::MoveTo {
                        tab,
                        target:
                            DragTarget::Region(DockRegionId {
                                role: DockRegion::Central,
                                ..
                            }),
                    },
            } => assert_eq!(tab, 1),
            other => panic!("expected dock to central region, got {other:?}"),
        }
    }

    #[test]
    fn drop_on_a_region_in_another_window_moves_cross_window() {
        let main = win(0);
        let detached = win(1);
        let source = DockRegionId {
            window: main,
            role: DockRegion::Left,
        };
        let d = drag(1, Some(source), 50.0);
        // Both windows' regions given in one shared coordinate space, as
        // documented on `classify_drag_release`; here the detached window's
        // region just happens to be laid out far to the right.
        let regions = [
            region(main, DockRegion::Left, rect(0.0, 0.0, 100.0, 100.0)),
            region(
                detached,
                DockRegion::Central,
                rect(1000.0, 0.0, 100.0, 100.0),
            ),
        ];
        let outcome = classify_drag_release(
            &d,
            true,
            false,
            Some(egui::pos2(1050.0, 50.0)),
            &regions,
            30.0,
        );
        match outcome {
            DragReleaseOutcome::Released {
                action:
                    ReleaseAction::MoveTo {
                        tab,
                        target:
                            DragTarget::Region(DockRegionId {
                                window,
                                role: DockRegion::Central,
                            }),
                    },
            } => {
                assert_eq!(tab, 1);
                assert_eq!(window, detached);
            }
            other => panic!("expected cross-window move, got {other:?}"),
        }
    }

    #[test]
    fn drop_in_open_space_floats_at_cursor() {
        let main = win(0);
        let source = DockRegionId {
            window: main,
            role: DockRegion::Left,
        };
        let d = drag(1, Some(source), 50.0);
        let regions = [
            region(main, DockRegion::Left, rect(0.0, 0.0, 100.0, 100.0)),
            region(main, DockRegion::Right, rect(200.0, 0.0, 100.0, 100.0)),
        ];
        let pos = egui::pos2(500.0, 500.0);
        let outcome = classify_drag_release(&d, true, false, Some(pos), &regions, 30.0);
        match outcome {
            DragReleaseOutcome::Released {
                action:
                    ReleaseAction::MoveTo {
                        tab,
                        target: DragTarget::FloatingAt(p),
                    },
            } => {
                assert_eq!(tab, 1);
                assert_eq!(p, pos);
            }
            other => panic!("expected floating drop, got {other:?}"),
        }
    }

    #[test]
    fn still_dragging_over_open_space_reports_ghost_position() {
        let main = win(0);
        let source = DockRegionId {
            window: main,
            role: DockRegion::Left,
        };
        let d = drag(1, Some(source), 50.0);
        let regions = [region(main, DockRegion::Left, rect(0.0, 0.0, 100.0, 100.0))];
        let pos = egui::pos2(500.0, 500.0);
        let outcome = classify_drag_release(&d, false, true, Some(pos), &regions, 30.0);
        assert!(
            matches!(outcome, DragReleaseOutcome::StillDragging { ghost_at: Some(p) } if p == pos)
        );
    }

    #[test]
    fn still_dragging_over_a_dock_has_no_ghost() {
        let main = win(0);
        let source = DockRegionId {
            window: main,
            role: DockRegion::Left,
        };
        let d = drag(1, Some(source), 50.0);
        let regions = [region(main, DockRegion::Left, rect(0.0, 0.0, 100.0, 100.0))];
        let outcome = classify_drag_release(
            &d,
            false,
            true,
            Some(egui::pos2(50.0, 50.0)),
            &regions,
            30.0,
        );
        assert!(matches!(
            outcome,
            DragReleaseOutcome::StillDragging { ghost_at: None }
        ));
    }

    #[test]
    fn pointer_up_without_release_event_is_lost() {
        let main = win(0);
        let source = DockRegionId {
            window: main,
            role: DockRegion::Left,
        };
        let d = drag(1, Some(source), 50.0);
        let outcome = classify_drag_release(&d, false, false, None, &[], 30.0);
        assert!(matches!(outcome, DragReleaseOutcome::Lost));
    }

    #[test]
    fn poll_redock_is_idle_far_from_any_edge() {
        let mut watch = HashMap::new();
        let main = rect(0.0, 0.0, 800.0, 600.0);
        let far = rect(2000.0, 2000.0, 300.0, 400.0);
        let outcome = poll_redock(
            1u32,
            far,
            main,
            &mut watch,
            40.0,
            Duration::from_millis(400),
        );
        assert_eq!(outcome, RedockPollOutcome::Idle);
    }

    #[test]
    fn poll_redock_never_fires_for_a_window_that_was_never_dragged() {
        let mut watch = HashMap::new();
        let main = rect(0.0, 0.0, 800.0, 600.0);
        // Spawned already resting right at the left edge, but never moved.
        let resting = rect(-5.0, 100.0, 300.0, 400.0);
        for _ in 0..3 {
            let outcome = poll_redock(
                1u32,
                resting,
                main,
                &mut watch,
                40.0,
                Duration::from_millis(0),
            );
            assert_eq!(
                outcome,
                RedockPollOutcome::Idle,
                "must not redock without ever_moved"
            );
        }
    }

    #[test]
    fn poll_redock_watches_then_redocks_once_stable_after_a_real_move() {
        let mut watch = HashMap::new();
        let main = rect(0.0, 0.0, 800.0, 600.0);
        let start = rect(2000.0, 100.0, 300.0, 400.0);
        assert_eq!(
            poll_redock(
                1u32,
                start,
                main,
                &mut watch,
                40.0,
                Duration::from_millis(400)
            ),
            RedockPollOutcome::Idle
        );

        // Drags near the left edge -- rect changed, so `ever_moved` latches true.
        let near = rect(-5.0, 100.0, 300.0, 400.0);
        assert_eq!(
            poll_redock(
                1u32,
                near,
                main,
                &mut watch,
                40.0,
                Duration::from_millis(400)
            ),
            RedockPollOutcome::Watching,
            "just arrived, not yet stable"
        );

        // Same rect, but pretend enough time has passed by using a zero
        // stability requirement on the next poll.
        let outcome = poll_redock(1u32, near, main, &mut watch, 40.0, Duration::from_millis(0));
        assert_eq!(
            outcome,
            RedockPollOutcome::Redock {
                side: DockSide::Left
            }
        );
    }
}

#[cfg(test)]
mod tab_ghost_tests {
    use super::*;

    fn measure(text: &str) -> f32 {
        text.chars().count() as f32 * 7.0
    }

    #[test]
    fn a_short_name_is_not_cut_and_keeps_its_suffix() {
        let label = detach_tab_ghost_label("Steel: S-101", "*", 212.0, measure);
        assert_eq!(label, "Steel: S-101*");
    }

    #[test]
    fn a_long_name_is_cut_with_an_ellipsis_and_the_suffix_stays() {
        let label = detach_tab_ghost_label(
            "Library-Structural: S-101 with a very long tail",
            "*",
            120.0,
            measure,
        );
        assert!(label.ends_with("\u{2026}*"), "got {label:?}");
        assert!(measure(&label) <= 120.0, "got {label:?}");
    }

    #[test]
    fn the_ghost_is_as_high_as_a_tab_and_as_wide_as_its_text() {
        let rect = detach_tab_ghost_rect(egui::pos2(10.0, 20.0), 100.0);
        assert_eq!(rect.height(), crate::spacing::ROW_HEIGHT_COMPACT);
        assert_eq!(rect.width(), 100.0 + 2.0 * 16.0);
        assert_eq!(rect.min, egui::pos2(10.0, 20.0));
    }

    #[test]
    fn the_ghost_fill_is_see_through_and_keeps_its_colour() {
        let solid = egui::Color32::from_rgb(40, 60, 90);
        let ghost = detach_tab_ghost_fill(solid);
        assert!(ghost.a() < 255, "the ghost must be semi-transparent");
        // egui stores colours premultiplied, so compare after unmultiplying.
        let [r, g, b, _] = ghost.to_srgba_unmultiplied();
        assert!((i32::from(r) - 40).abs() <= 2, "red {r}");
        assert!((i32::from(g) - 60).abs() <= 2, "green {g}");
        assert!((i32::from(b) - 90).abs() <= 2, "blue {b}");
    }
}

#[cfg(test)]
mod ignore_open_space_tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
    }

    #[test]
    fn a_drop_over_open_space_is_nothing_and_a_region_drop_is_unchanged() {
        let main = egui::ViewportId::ROOT;
        let region = DropRegion {
            id: DockRegionId { window: main, role: DockRegion::Left },
            rect: rect(0.0, 0.0, 100.0, 100.0),
        };
        let drag = TabDrag { tab: 7u32, source: None, dist: 80.0 };
        let open = egui::pos2(500.0, 500.0);
        let out = classify_drag_release_ignoring_open_space(&drag, true, false, Some(open), &[region], 30.0);
        assert!(matches!(out, DragReleaseOutcome::Released { action: ReleaseAction::NoOp }));
        let out = classify_drag_release_ignoring_open_space(&drag, false, true, Some(open), &[region], 30.0);
        assert!(matches!(out, DragReleaseOutcome::StillDragging { ghost_at: None }));
        let inside = egui::pos2(50.0, 50.0);
        let out = classify_drag_release_ignoring_open_space(&drag, true, false, Some(inside), &[region], 30.0);
        assert!(matches!(out, DragReleaseOutcome::Released { action: ReleaseAction::MoveTo { .. } }));
    }
}

#[cfg(test)]
mod ghost_look_tests {
    use super::*;

    /// A light palette for the contrast test. The app publishes its own light
    /// tokens at runtime; this fixture only checks the text against a light fill.
    fn light_colors() -> crate::interface_tokens::InterfaceColors {
        crate::interface_tokens::InterfaceColors {
            popup_background: egui::Color32::from_gray(245),
            drop_target_text: egui::Color32::from_rgb(20, 30, 50),
            ..crate::interface_tokens::InterfaceColors::DARK
        }
    }

    #[test]
    fn the_ghost_corners_are_eight_points() {
        assert_eq!(crate::floating_surface::corner_radius(), egui::CornerRadius::same(8));
    }

    #[test]
    fn the_ghost_paints_the_shared_floating_shadow() {
        let colors = crate::interface_tokens::InterfaceColors::DARK;
        let rect = detach_tab_ghost_rect(egui::pos2(10.0, 20.0), 100.0);
        let shape = ghost_shadow(rect, &colors);
        assert!(!matches!(shape, egui::Shape::Noop), "no shadow was painted");
        assert!(
            shape.visual_bounding_rect().contains_rect(rect),
            "the shadow must reach the ghost's edge"
        );
    }

    #[test]
    fn the_ghost_fill_is_solid_enough_to_read_over_a_drawing() {
        assert!(GHOST_ALPHA >= 230, "alpha {GHOST_ALPHA} is under 230");
        let fill = detach_tab_ghost_fill(egui::Color32::from_gray(27));
        assert!(fill.a() >= 230, "fill alpha {} is under 230", fill.a());
    }

    #[test]
    fn the_ghost_text_contrasts_with_its_fill_in_dark_and_light() {
        for colors in [
            crate::interface_tokens::InterfaceColors::DARK,
            light_colors(),
        ] {
            let fill = colors.popup_background.to_srgba_unmultiplied();
            let text = colors.drop_target_text.to_srgba_unmultiplied();
            let fill = egui::Color32::from_rgb(fill[0], fill[1], fill[2]);
            let text = egui::Color32::from_rgb(text[0], text[1], text[2]);
            let ratio = crate::os_style::contrast_ratio(text, fill);
            assert!(ratio >= 4.5, "text on fill contrast {ratio:.2} is under 4.5");
        }
    }
}

#[cfg(test)]
mod ghost_font_and_picture_tests {
    use super::*;

    #[test]
    fn the_ghost_uses_the_connected_tabs_font() {
        let mut style = egui::Style::default();
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
        assert_eq!(ghost_tab_font(&style).size, 13.0);
    }

    #[test]
    fn the_ghost_picture_sits_after_the_name_inside_the_tab() {
        let tab = detach_tab_ghost_rect(egui::pos2(10.0, 20.0), 124.0);
        let slot = ghost_picture_slot(tab, 100.0, 24.0);
        assert_eq!(slot.left(), 10.0 + GHOST_TEXT_PADDING + 100.0);
        assert_eq!(slot.width(), 24.0);
        assert!(slot.right() <= tab.right());
        assert_eq!(slot.top(), tab.top());
        assert_eq!(slot.height(), tab.height());
    }
}
