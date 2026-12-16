//! The tall collapse pill (TASK-921, Chris's 2026-12-16 mock-up): a
//! scroll-bar-wide sliver in the panel's side margin that folds the panel's
//! text side away, or brings it back. It paints no layout: it sits inside
//! the frame margin the panel already has, so nothing moves when it
//! appears, and it shows only while the pointer is over the panel.

use egui::{Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::tooltips::ResponseTooltipExt;

/// The pill's width: one scroll bar (7.5 points).
pub const COLLAPSE_PILL_WIDTH: f32 = crate::manager_window::SCROLL_BAR;
/// How far the pill stands from the panel's top and bottom edges.
pub const COLLAPSE_PILL_END_INSET: f32 = 12.0;
/// How far the pill's near edge stands from the panel's side edge. The
/// pill is centred in the part of the side margin inside the 6-point
/// resize edge: 6.75 + 7.5/2 = 10.5 from the edge, the margin's centre.
pub const COLLAPSE_PILL_EDGE_INSET: f32 = 6.75;
/// The click area's width: the whole margin inside the resize edge's
/// 6 points (the frame margin is [`FRAME_PAD.x`](super::FRAME_PAD) / 2 =
/// 15, so 15 - 6 = 9), and the pill's height.
pub const COLLAPSE_PILL_CLICK_WIDTH: f32 = 9.0;
/// The chevron's box, square.
pub const COLLAPSE_PILL_CHEVRON: f32 = 12.0;
/// How deep the panel's resize handles reach in from its edges. The
/// pill's click area starts where they end.
pub const COLLAPSE_PILL_RESIZE_DEPTH: f32 = 6.0;

/// Which side of the panel the pill hugs: the right while the panel is
/// open (it folds away to the right), the left while folded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollapsePillSide {
    Left,
    Right,
}

impl CollapsePillSide {
    /// The side for a panel folded (`true`) or open (`false`).
    pub fn for_collapsed(collapsed: bool) -> Self {
        if collapsed { Self::Left } else { Self::Right }
    }

    /// The chevron the pill carries: left while folded (it unfolds back
    /// to the left), right while open.
    fn dir(self) -> crate::glyphs::Dir {
        match self {
            Self::Left => crate::glyphs::Dir::Left,
            Self::Right => crate::glyphs::Dir::Right,
        }
    }
}

/// The pill's own rect inside `outer` (the panel's whole rect, frame
/// included): [`COLLAPSE_PILL_WIDTH`] wide, the panel's height less
/// [`COLLAPSE_PILL_END_INSET`] at each end, its near edge
/// [`COLLAPSE_PILL_EDGE_INSET`] from the chosen side's edge. Its far
/// edge stops 0.75 short of the frame margin's inner edge
/// (`FRAME_PAD.x / 2` = 15 from the panel edge), so it never touches the
/// nearest aid cap, which ends at that inner edge.
pub fn collapse_pill_rect(outer: Rect, side: CollapsePillSide) -> Rect {
    let height = (outer.height() - 2.0 * COLLAPSE_PILL_END_INSET).max(0.0);
    let x = match side {
        CollapsePillSide::Left => outer.left() + COLLAPSE_PILL_EDGE_INSET,
        CollapsePillSide::Right => outer.right() - COLLAPSE_PILL_EDGE_INSET - COLLAPSE_PILL_WIDTH,
    };
    Rect::from_min_size(
        egui::pos2(x, outer.top() + COLLAPSE_PILL_END_INSET),
        Vec2::new(COLLAPSE_PILL_WIDTH, height),
    )
}

/// The pill's click area: [`COLLAPSE_PILL_CLICK_WIDTH`] wide between the
/// resize edge and the frame margin's inner edge, the pill's height.
/// Centred on the pill.
pub fn collapse_pill_click_rect(outer: Rect, side: CollapsePillSide) -> Rect {
    let pill = collapse_pill_rect(outer, side);
    let x = match side {
        CollapsePillSide::Left => outer.left() + COLLAPSE_PILL_RESIZE_DEPTH,
        CollapsePillSide::Right => {
            outer.right() - COLLAPSE_PILL_RESIZE_DEPTH - COLLAPSE_PILL_CLICK_WIDTH
        }
    };
    Rect::from_min_size(
        egui::pos2(x, pill.top()),
        Vec2::new(COLLAPSE_PILL_CLICK_WIDTH, pill.height()),
    )
}

/// Draws the pill in `ui` (the panel window's own `Ui`, whose rects are
/// the panel's) at `outer`, and returns its click response, or `None`
/// while it is not shown: it shows only while the pointer is over the
/// panel (`outer` contains the pointer). It allocates no layout, so the
/// panel does not move when it appears.
///
/// `enabled: false` paints the pill dimmed, takes no click, and hangs
/// `hint` as a disabled hover hint. Hover fill is the hovered widget's
/// weak fill, press is the active widget's, the outline is the 1 px
/// sketch control line, and the chevron is [`COLLAPSE_PILL_CHEVRON`]
/// square in the strong text colour, pointing away from the panel's
/// centre on its side.
pub fn collapse_pill(
    ui: &mut Ui,
    outer: Rect,
    side: CollapsePillSide,
    enabled: bool,
    hint: &str,
) -> Option<Response> {
    let pointer_over = ui
        .ctx()
        .input(|i| i.pointer.latest_pos())
        .is_some_and(|pos| outer.contains(pos));
    if !pointer_over {
        return None;
    }
    let click_rect = collapse_pill_click_rect(outer, side);
    let pill = collapse_pill_rect(outer, side);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(click_rect, ui.scope_id().with("collapse_pill"), sense);
    if ui.is_rect_visible(pill) {
        let visuals = ui.visuals();
        let fill = if !enabled {
            visuals.widgets.inactive.weak_bg_fill
        } else if response.is_pointer_button_down_on() {
            visuals.widgets.active.weak_bg_fill
        } else {
            visuals.widgets.hovered.weak_bg_fill
        };
        let painter = ui.painter();
        let radius = COLLAPSE_PILL_WIDTH / 2.0;
        painter.rect_filled(pill, radius, fill);
        let ink = if enabled {
            visuals.strong_text_color()
        } else {
            visuals.weak_text_color()
        };
        crate::glyphs::chevron(
            painter,
            Rect::from_center_size(pill.center(), Vec2::splat(COLLAPSE_PILL_CHEVRON)),
            side.dir(),
            ink,
        );
        painter.rect_stroke(
            pill,
            radius,
            Stroke::new(1.0, crate::sketch::control_line(ui)),
            StrokeKind::Inside,
        );
    }
    Some(if enabled {
        response.hover_hint(hint)
    } else {
        response.disabled_hover_hint(hint)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2};

    fn outer(w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))
    }

    #[test]
    fn the_pill_is_a_scroll_bar_wide_with_round_ends_inside_the_margin() {
        let o = outer(560.0, 120.0);
        let right = collapse_pill_rect(o, CollapsePillSide::Right);
        assert_eq!(right.size(), Vec2::new(7.5, 96.0));
        assert_eq!(right.right(), o.right() - 6.75);
        assert_eq!(right.top(), o.top() + 12.0);
        assert_eq!(right.bottom(), o.bottom() - 12.0);
        let left = collapse_pill_rect(o, CollapsePillSide::Left);
        assert_eq!(left.left(), o.left() + 6.75);
        assert_eq!(left.center(), Pos2::new(10.5, 60.0));
        // The edge toward the contents stops 0.75 short of it (15 from
        // the panel edge), so the pill never touches the nearest aid cap.
        let content_right = o.right() - super::super::FRAME_PAD.x / 2.0;
        assert_eq!(right.left() - content_right, 0.75, "{right:?}");
        assert_eq!(super::super::FRAME_PAD.x / 2.0 - left.right(), 0.75);
    }

    #[test]
    fn the_click_area_is_the_margin_inside_the_resize_edge() {
        let o = outer(560.0, 120.0);
        let right = collapse_pill_click_rect(o, CollapsePillSide::Right);
        assert_eq!(right.size(), Vec2::new(9.0, 96.0));
        // Starts where the 6-point resize edge ends, ends at the
        // contents, centred on the pill.
        assert_eq!(right.right(), o.right() - 6.0);
        assert_eq!(right.left(), o.right() - super::super::FRAME_PAD.x / 2.0);
        assert_eq!(
            right.center().x,
            collapse_pill_rect(o, CollapsePillSide::Right).center().x
        );
        let left = collapse_pill_click_rect(o, CollapsePillSide::Left);
        assert_eq!(left.left(), o.left() + 6.0);
    }

    #[test]
    fn the_side_follows_the_fold_state() {
        assert_eq!(
            CollapsePillSide::for_collapsed(true),
            CollapsePillSide::Left
        );
        assert_eq!(
            CollapsePillSide::for_collapsed(false),
            CollapsePillSide::Right
        );
    }

    struct Run {
        pill: Option<Response>,
        shapes: Vec<egui::epaint::ClippedShape>,
    }

    fn run(ctx: &egui::Context, events: Vec<Event>, enabled: bool, time: f64) -> Run {
        let o = outer(400.0, 200.0);
        let mut pill = None;
        let mut out = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 300.0))),
                events,
                ..Default::default()
            },
            |ui| {
                pill = collapse_pill(ui, o, CollapsePillSide::Right, enabled, "Fold");
            },
        );
        out.textures_delta.clear();
        // Response::clicked is frame-local; re-read it through the
        // returned response's rect by checking the next frame in tests
        // that need it -- here the shapes carry the look.
        Run {
            pill,
            shapes: out.shapes,
        }
    }

    fn pill_shape(shapes: &[egui::epaint::ClippedShape]) -> Option<Rect> {
        shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Rect(s) if s.rect.width() == COLLAPSE_PILL_WIDTH => Some(s.rect),
            _ => None,
        })
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn the_pill_shows_only_while_the_pointer_is_over_the_panel() {
        let ctx = egui::Context::default();
        let o = outer(400.0, 200.0);
        let at = collapse_pill_rect(o, CollapsePillSide::Right).center();
        // Pointer elsewhere: nothing drawn, no response.
        let away = run(
            &ctx,
            vec![Event::PointerMoved(Pos2::new(450.0, 250.0))],
            true,
            0.0,
        );
        assert!(away.pill.is_none(), "hidden while the pointer is away");
        assert_eq!(pill_shape(&away.shapes), None);
        // Pointer over the panel: the pill is drawn and takes the click.
        // (One settle frame: egui reports a widget hovered from the
        // frame after the pointer arrives, as with the fold button.)
        run(&ctx, vec![Event::PointerMoved(at)], true, 0.1);
        let over = run(&ctx, vec![Event::PointerMoved(at)], true, 0.15);
        assert!(over.pill.is_some_and(|r| r.hovered()), "shown on hover");
        assert_eq!(
            pill_shape(&over.shapes),
            Some(collapse_pill_rect(o, CollapsePillSide::Right))
        );
        run(&ctx, vec![button(at, true)], true, 0.2);
        let clicked = run(&ctx, vec![button(at, false)], true, 0.3);
        assert!(clicked.pill.is_some_and(|r| r.clicked()), "a real click");
    }

    #[test]
    fn the_disabled_pill_takes_no_click() {
        let ctx = egui::Context::default();
        let o = outer(400.0, 200.0);
        let at = collapse_pill_rect(o, CollapsePillSide::Right).center();
        run(&ctx, vec![Event::PointerMoved(at)], false, 1.0);
        run(&ctx, vec![button(at, true)], false, 1.1);
        let released = run(&ctx, vec![button(at, false)], false, 1.2);
        let resp = released.pill.expect("still shown, only disabled");
        assert!(!resp.clicked(), "disabled: no click");
        assert!(pill_shape(&released.shapes).is_some(), "still drawn");
    }
}
