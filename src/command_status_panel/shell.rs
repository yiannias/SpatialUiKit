use super::placement::{self, Cards, Margins, PanelFrame, PanelPlace, PlacementMut};
use crate::surface_snap::EdgeSnap;
use egui::{Id, Rect, Response, Ui, Vec2, Window};

const DEFAULT_SIZE: Vec2 = egui::vec2(placement::DEFAULT_WIDTH, 96.0);
const MIN_SIZE: Vec2 = egui::vec2(340.0, 78.0);
const MAX_SIZE: f32 = 10_000.0;
const HISTORY_LIMIT: usize = 100;

/// Host-owned persistence data. Measurements and active gestures are session-local.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelSnapshot {
    /// Expanded margins in left, top, right, bottom order.
    pub margins: Option<Margins>,
    /// Whether the bottom margin holds when the work area changes.
    pub anchor_bottom: bool,
    /// Preferred expanded outer size in logical points.
    pub size: Vec2,
    /// User-selected status column width, or automatic sizing.
    pub right_width: Option<f32>,
    /// Whether to show the full scrollback.
    pub show_history: bool,
    /// Whether only the status side is shown.
    pub collapsed: bool,
    /// Which horizontal edge folding preserves, or automatic selection.
    pub hold_right: Option<bool>,
    /// Stable ID of the card to follow when folded.
    pub attached_card: Option<u32>,
    /// User-selected folded outer width, or automatic sizing.
    pub folded_width: Option<f32>,
    /// Independent scale of the status controls.
    pub status_scale: f32,
    /// Submitted lines in newest-first order.
    pub history: Vec<String>,
}

impl Default for PanelSnapshot {
    fn default() -> Self {
        Self {
            margins: None,
            anchor_bottom: true,
            size: DEFAULT_SIZE,
            right_width: None,
            show_history: false,
            collapsed: false,
            hold_right: None,
            attached_card: None,
            folded_width: None,
            status_scale: 1.0,
            history: Vec::new(),
        }
    }
}

/// Per-instance shell state. The host supplies content dimensions and card geometry.
#[derive(Default)]
pub struct PanelState {
    saved: PanelSnapshot,
    measured: Option<Rect>,
    last_work: Option<Rect>,
    dragging: bool,
    pending_pos: Option<(f32, f32)>,
    pending_place: Option<PanelPlace>,
}

/// Content measurements used to place the shell, in logical points.
pub struct ShellLayout {
    /// Actual fold for this frame. A host may temporarily override the saved fold.
    pub collapsed: bool,
    /// Desired folded outer size.
    pub folded_size: Vec2,
    /// Expanded height to use before the first measurement.
    pub expanded_height: f32,
    /// Smallest outer size the current content allows in this frame's fold state.
    pub window_floor: Vec2,
    /// Smallest usable width when following a narrow card.
    pub min_folded_card_width: f32,
    /// Whether to seek the nearest free span when overlapping a card.
    pub seek_free_span: bool,
}

impl PanelState {
    /// Captures the preferences the host can persist in its own format.
    pub fn snapshot(&self) -> PanelSnapshot {
        self.saved.clone()
    }

    /// Installs saved preferences and clears the last measurement and queued placement.
    pub fn restore(&mut self, mut saved: PanelSnapshot) {
        fn dimension(value: f32, min: f32, default: f32) -> f32 {
            if value.is_finite() {
                value.clamp(min, MAX_SIZE)
            } else {
                default
            }
        }
        saved.size = egui::vec2(
            dimension(saved.size.x, MIN_SIZE.x, DEFAULT_SIZE.x),
            dimension(saved.size.y, MIN_SIZE.y, DEFAULT_SIZE.y),
        );
        saved.margins = saved.margins.and_then(|(l, t, r, b)| {
            [l, t, r, b]
                .into_iter()
                .all(f32::is_finite)
                .then(|| (l.max(0.0), t.max(0.0), r.max(0.0), b.max(0.0)))
        });
        saved.right_width = saved.right_width.filter(|w| *w > 0.0 && *w <= MAX_SIZE);
        saved.folded_width = saved.folded_width.filter(|w| w.is_finite() && *w > 0.0);
        if !crate::window_zoom::RANGE.contains(&saved.status_scale) {
            saved.status_scale = 1.0;
        }
        saved.history.truncate(HISTORY_LIMIT);
        *self = Self {
            saved,
            ..Self::default()
        };
    }

    /// The preferred open size, before fitting the frame to the current work area.
    pub fn size(&self) -> Vec2 {
        self.saved.size
    }

    /// Fits the expanded render size during a live resize without overwriting
    /// the preferred size. The content floor still applies in a tiny work area.
    pub fn expanded_outer_size(&self, work: Rect, floor: Vec2) -> Vec2 {
        let floor = floor.max(MIN_SIZE);
        let available = placement::panel_inset(work).size();
        self.saved.size.max(floor).min(available.max(floor))
    }

    /// Sizes the folded column for content measurement. A followed card takes
    /// precedence over the free panel's width preference and viewport clamp.
    pub fn folded_outer_width(
        &self,
        work: Rect,
        attached: Option<Rect>,
        default_width: f32,
        minimum: f32,
    ) -> f32 {
        attached.map_or_else(
            || {
                let available = placement::panel_inset(work).width().max(minimum);
                self.saved
                    .folded_width
                    .unwrap_or(default_width)
                    .clamp(minimum, available)
            },
            |card| card.width(),
        )
    }

    /// The actual outer window rect, including frame and content overflow.
    pub fn measured_rect(&self) -> Option<Rect> {
        self.measured
    }

    /// Whether a move or resize is active.
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Whether the text side is folded by preference.
    pub fn is_collapsed(&self) -> bool {
        self.saved.collapsed
    }

    /// Sets the user's fold preference.
    pub fn set_collapsed(&mut self, collapsed: bool) {
        self.saved.collapsed = collapsed;
    }

    /// Reads the preferred folded width without changing the expanded size.
    pub fn folded_width(&self) -> Option<f32> {
        self.saved.folded_width
    }

    /// The divider width that overrides automatic status column sizing.
    pub fn right_width(&self) -> Option<f32> {
        self.saved.right_width
    }

    /// Records a divider position. Pass None to resume automatic sizing.
    pub fn set_right_width(&mut self, width: Option<f32>) {
        self.saved.right_width = width.filter(|w| *w > 0.0 && *w <= MAX_SIZE);
    }

    /// Defers a named placement until the next frame has valid work and card rects.
    pub fn request_placement(&mut self, place: PanelPlace) {
        self.pending_place = Some(place);
    }

    fn with_placement<T>(&mut self, f: impl FnOnce(&mut PlacementMut<'_>) -> T) -> T {
        let mut size = (self.saved.size.x, self.saved.size.y);
        let result = f(&mut PlacementMut {
            margins: &mut self.saved.margins,
            anchor_bottom: &mut self.saved.anchor_bottom,
            hold_right: &mut self.saved.hold_right,
            attached_card: &mut self.saved.attached_card,
            collapsed_width: &mut self.saved.folded_width,
            size: &mut size,
        });
        self.saved.size = egui::vec2(size.0, size.1);
        result
    }

    /// Applies a queued place and updates card following before sizing folded content.
    pub fn prepare_placement(
        &mut self,
        work: Rect,
        cards: Cards<'_>,
        collapsed: bool,
        unmeasured: Vec2,
    ) -> Option<Rect> {
        if !valid_work(work) {
            return None;
        }
        if let Some(place) = self.pending_place.take() {
            if !self.with_placement(|p| placement::apply_place(p, place, work, cards, MIN_SIZE.x)) {
                self.saved.margins = None;
                self.saved.anchor_bottom = true;
                self.saved.size = DEFAULT_SIZE;
                self.saved.right_width = None;
                self.saved.hold_right = None;
                self.saved.attached_card = None;
                self.measured = None;
                self.pending_pos = None;
            }
            self.last_work = None;
        }
        let (dragging, measured) = (self.dragging, self.measured);
        self.with_placement(|p| {
            placement::follow_card(p, work, cards, collapsed, dragging, measured, unmeasured)
        })
    }

    /// Fits the shell to the work area after folded and expanded content are measured.
    /// The target is passed back to [Self::finish_frame] to distinguish a move from click travel.
    pub fn place_frame(
        &mut self,
        work: Rect,
        cards: Cards<'_>,
        attached: Option<Rect>,
        layout: ShellLayout,
    ) -> Option<Rect> {
        if !valid_work(work) {
            return None;
        }
        let frame = PanelFrame {
            collapsed: layout.collapsed,
            stored_collapsed: self.saved.collapsed,
            dragging: self.dragging,
            folded_size: layout.folded_size,
            expanded_height: layout.expanded_height,
            measured: self.measured,
            window_floor: layout.window_floor,
            min_width: MIN_SIZE.x,
            min_folded_card_width: layout.min_folded_card_width,
            seek_free_span: layout.seek_free_span,
        };
        let target =
            self.with_placement(|p| placement::target_rect(p, work, cards.rects, attached, frame));
        if self.last_work != Some(work)
            || (!self.dragging && placement::needs_move(self.measured, target))
        {
            self.pending_pos = Some((target.left(), target.top()));
        }
        self.last_work = Some(work);
        Some(target)
    }

    /// Builds one movable window using the host's stable instance ID.
    /// Pass the content size, excluding the frame margins.
    pub fn window(&mut self, id: Id, content_size: Vec2, frame: egui::Frame) -> Window<'static> {
        super::panel_window_with_id(id, content_size, frame, self.pending_pos.take())
    }

    /// Reads zoom input over the complete last frame, including its border.
    /// Call before drawing the content. Compare the result with the saved zoom to persist changes.
    pub fn zoom_input(&self, ui: &mut Ui, id: Id, saved: f32, keyboard_taken: bool) -> f32 {
        let saved = if saved.is_finite() {
            saved.clamp(
                *crate::window_zoom::RANGE.start(),
                *crate::window_zoom::RANGE.end(),
            )
        } else {
            1.0
        };
        crate::window_zoom::input_for_frame(
            ui,
            id,
            self.measured.unwrap_or(Rect::NOTHING),
            saved,
            keyboard_taken,
        )
    }

    /// Adds invisible resize handles to the full outer rect inferred from the content UI.
    /// Use a frame with the kit's standard panel padding.
    /// Folded panels resize horizontally and detach from their card during a resize.
    pub fn resize_all_edges(
        &mut self,
        ui: &mut Ui,
        min_outer: Vec2,
        collapsed: bool,
        min_folded_width: f32,
    ) -> Response {
        let outer = ui.max_rect().expand2(super::FRAME_PAD / 2.0);
        super::edges::full_resize(
            ui,
            outer,
            self.saved.size,
            collapsed,
            |grab, delta, edge| {
                let grab_rect = grab.outer;
                if collapsed {
                    let width = (grab_rect.width() + delta.x * edge.x).max(min_folded_width);
                    self.saved.folded_width = Some(width);
                    self.saved.attached_card = None;
                    if edge.x < 0.0 {
                        self.pending_pos = Some((grab_rect.right() - width, grab_rect.top()));
                    }
                } else {
                    let mut size = grab.size;
                    if edge.x != 0.0 {
                        size.x = (size.x + edge.x * delta.x).max(min_outer.x);
                        self.saved.size.x = size.x;
                    }
                    if edge.y != 0.0 {
                        size.y = (size.y + edge.y * delta.y).max(min_outer.y);
                        self.saved.size.y = size.y;
                    }
                    if edge.x < 0.0 || edge.y < 0.0 {
                        let x = if edge.x < 0.0 {
                            grab_rect.right() - size.x
                        } else {
                            grab_rect.left()
                        };
                        let y = if edge.y < 0.0 {
                            grab_rect.bottom() - size.y
                        } else {
                            grab_rect.top()
                        };
                        self.pending_pos = Some((x, y));
                    }
                }
            },
        )
    }

    /// Records actual geometry after layout. Resize takes priority over body movement.
    /// A quiet overflow requests a fresh layout pass. A live body move returns snap guides.
    pub fn finish_frame(
        &mut self,
        work: Rect,
        cards: Cards<'_>,
        collapsed: bool,
        target: Option<Rect>,
        window: &Response,
        resize: Option<&Response>,
    ) -> Option<EdgeSnap> {
        let rect = window.rect;
        self.measured = Some(rect);
        let resizing = resize.is_some_and(Response::dragged);
        self.dragging = resizing || window.dragged();
        if !valid_work(work) {
            return None;
        }
        if placement::hangs_over(rect, work) && window.ctx.input(|i| i.events.is_empty()) {
            window.ctx.request_discard("Panel grew past its work area");
        }
        if resizing || resize.is_some_and(Response::drag_stopped) {
            self.with_placement(|p| {
                if collapsed {
                    resized_folded(p, rect, work);
                } else {
                    placement::resized(p, rect, work);
                }
            });
        } else if placement::is_body_drag(window.dragged() || window.drag_stopped(), target, rect) {
            let snap = self.with_placement(|p| {
                placement::moved(
                    p,
                    rect,
                    work,
                    cards,
                    collapsed,
                    window.drag_stopped(),
                    MIN_SIZE.x,
                )
            });
            return window.dragged().then_some(snap);
        }
        None
    }
}

/// Records a folded resize. The stored margins stay the open panel's, so the
/// open width survives; only the held edge follows the folded frame.
fn resized_folded(p: &mut PlacementMut<'_>, rect: Rect, work: Rect) {
    let open_width = p
        .margins
        .map_or(p.size.0, |m| (work.width() - m.0 - m.2).max(MIN_SIZE.x));
    let hold_right = p
        .hold_right
        .unwrap_or_else(|| p.margins.is_some_and(placement::holds_right_edge));
    placement::resized(p, rect, work);
    if let Some((left, top, right, bottom)) = *p.margins {
        let other = |held: f32| (work.width() - held - open_width).max(placement::EDGE_MARGIN);
        *p.margins = Some(if hold_right {
            (other(right), top, right, bottom)
        } else {
            (left, top, other(left), bottom)
        });
    }
    *p.hold_right = Some(hold_right);
}

fn valid_work(work: Rect) -> bool {
    work.is_finite() && work.is_positive()
}

#[cfg(test)]
mod tests;
