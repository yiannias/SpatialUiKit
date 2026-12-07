//! The help bubble (SDB TASK-832, docs/design/2026-12-07_help-bubble.md, look
//! 2, "tracing paper"): a rounded note of one sentence with a small diagram
//! under it, drawn beside the row it explains. A short wedge points back at
//! the row, and the bubble moves to whichever side of the row has room in the
//! window.
//!
//! Two ways to open. On hover ([`super::ResponseTooltipExt::hover_hint_with_diagram`]):
//! when the app has turned bubbles on ([`set_help_bubbles`]) hovering the
//! widget shows the bubble, and when it is off the plain sentence shows as a
//! hover hint. On request ([`request_help_bubble`], [`show_help_bubble`]): for
//! a "Please explain" row, the bubble stays open until a click elsewhere or
//! Esc.
//!
//! The fill is see-through onionskin ([`FILL_OPACITY`] of [`ONIONSKIN`], or the
//! colour the app sets with [`set_help_bubble_fill`]). Text, lines and the
//! diagram's highlight are picked to read at 4.5:1 or better on the fill over
//! the window's own background, in both themes ([`bubble_ink`]). The shadow is
//! drawn only outside the bubble, so the translucent fill does not turn grey.
//! Sizes come from the body text height, so the bubble scales with zoom and
//! text size.

use std::sync::Arc;

use egui::{
    Color32, Context, Galley, Id, Key, LayerId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2,
    Visuals,
};

use crate::layers::{popup_order, Layer};
use crate::os_style::contrast_ratio;

/// The bubble's fill: pale tracing-paper onionskin.
pub const ONIONSKIN: Color32 = crate::interface_tokens::HELP_ONIONSKIN;
/// How much of the fill shows: 72%, so the rows behind show through.
pub const FILL_OPACITY: f32 = 0.72;
/// The diagram's highlighted part: a deep blue that reads on onionskin in both
/// themes (the design note's Q4 blue).
pub const DIAGRAM_HIGHLIGHT: Color32 = crate::interface_tokens::HELP_DIAGRAM_HIGHLIGHT;

/// The contrast every text, line and highlight in a bubble must reach.
const READABLE: f32 = 4.5;
/// Padding inside the bubble, in body text heights.
const PAD_UNITS: f32 = 0.6;
/// Width the sentence wraps at, in body text heights.
const TEXT_WIDTH_UNITS: f32 = 22.0;
/// Space between the sentence and the diagram, in body text heights.
const GAP_UNITS: f32 = 0.5;
/// The wedge's length (from the bubble to the row), in body text heights.
const NUB_LENGTH_UNITS: f32 = 0.7;
/// The wedge's base width, in body text heights.
const NUB_BASE_UNITS: f32 = 1.0;
/// The corner radius, in body text heights.
const RADIUS_UNITS: f32 = 0.6;
/// The gap kept between the bubble and the window's edge, in points.
const EDGE_MARGIN: f32 = 4.0;
/// Rings of shadow drawn outside the bubble, one point apart.
const SHADOW_RINGS: u32 = 3;

fn enabled_key() -> Id {
    Id::unique("spatial_ui_kit_help_bubbles_enabled")
}

fn fill_key() -> Id {
    Id::unique("spatial_ui_kit_help_bubble_fill")
}

fn open_key() -> Id {
    Id::unique("spatial_ui_kit_help_bubble_open")
}

fn last_shown_key() -> Id {
    Id::unique("spatial_ui_kit_help_bubble_last_shown")
}

/// Seconds a hover bubble still waits before it shows: the plain hints' open
/// delay (egui's `interaction.tooltip_delay`, counted from the last pointer
/// movement, click or scroll), and none within egui's grace time of a bubble
/// having just shown, so a move from one row to the next shows at once.
fn hover_wait(ctx: &Context) -> f32 {
    let (delay, grace) = {
        let style = ctx.global_style();
        (
            style.interaction.tooltip_delay,
            style.interaction.tooltip_grace_time,
        )
    };
    let now = ctx.input(|i| i.time);
    let last = ctx.data(|d| d.get_temp::<f64>(last_shown_key()));
    if last.is_some_and(|t| now - t < f64::from(grace)) {
        return 0.0;
    }
    let since = ctx.input(|i| {
        i.time_since_last_scroll()
            .min(i.pointer.time_since_last_movement())
            .min(i.pointer.time_since_last_click())
    });
    (delay - since).max(0.0)
}

/// Turns help bubbles on or off for the whole app (default: off, so a hover
/// hint shows the plain sentence as it always has). SDB turns them on only at
/// its Guided help level. Held in egui's temporary memory: set it from the
/// app's own setting each frame.
pub fn set_help_bubbles(ctx: &Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(enabled_key(), on));
}

/// Whether hover hints draw a help bubble ([`set_help_bubbles`]).
pub fn help_bubbles_enabled(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(enabled_key()))
        .unwrap_or(false)
}

/// Sets the bubble's fill colour (`None` for [`ONIONSKIN`]). Separate from the
/// interface highlight, which the diagram's highlighted part does not follow.
pub fn set_help_bubble_fill(ctx: &Context, fill: Option<Color32>) {
    ctx.data_mut(|d| d.insert_temp(fill_key(), fill));
}

/// The bubble's fill colour before its opacity ([`FILL_OPACITY`]).
pub fn help_bubble_fill(ctx: &Context) -> Color32 {
    ctx.data(|d| d.get_temp::<Option<Color32>>(fill_key()))
        .flatten()
        .unwrap_or(ONIONSKIN)
}

/// The side of its row a bubble sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Right,
    Left,
    Below,
    Above,
}

/// Where a bubble goes: its side, its rectangle, and whether that rectangle
/// fits in the window with the wedge still reaching the row. `fits == false`
/// means no side had room; the bubble is then the least-overflowing side,
/// moved inside the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub side: Side,
    pub bubble: Rect,
    pub fits: bool,
}

/// Chooses the side for a bubble of `size` beside `row` inside `window`, with
/// a wedge `nub` long. The order of preference is right, left, below, above;
/// the first side that fits wins. The bubble never overlaps `row`. Along the
/// row's edge the bubble slides to stay in the window; the wedge is then drawn
/// at the nearest point of the bubble's edge.
pub fn place(row: Rect, size: Vec2, window: Rect, nub: f32) -> Placement {
    let inner = window.shrink(EDGE_MARGIN);
    let beside = |side: Side| -> (Rect, bool) {
        let rect = match side {
            Side::Right | Side::Left => {
                let x = if side == Side::Right {
                    row.right() + nub
                } else {
                    row.left() - nub - size.x
                };
                let y = slide(
                    row.center().y - size.y / 2.0,
                    size.y,
                    inner.top(),
                    inner.bottom(),
                );
                Rect::from_min_size(Pos2::new(x, y), size)
            }
            Side::Below | Side::Above => {
                let y = if side == Side::Below {
                    row.bottom() + nub
                } else {
                    row.top() - nub - size.y
                };
                let x = slide(
                    row.center().x - size.x / 2.0,
                    size.x,
                    inner.left(),
                    inner.right(),
                );
                Rect::from_min_size(Pos2::new(x, y), size)
            }
        };
        // The wedge must still reach the row: the row's centre lies along the
        // bubble's edge facing it.
        let reaches = match side {
            Side::Right | Side::Left => (rect.top()..=rect.bottom()).contains(&row.center().y),
            Side::Below | Side::Above => (rect.left()..=rect.right()).contains(&row.center().x),
        };
        (rect, reaches && inner.contains_rect(rect))
    };
    let candidates = [Side::Right, Side::Left, Side::Below, Side::Above].map(|s| (s, beside(s)));
    if let Some(&(side, (bubble, _))) = candidates.iter().find(|(_, (_, ok))| *ok) {
        return Placement {
            side,
            bubble,
            fits: true,
        };
    }
    let &(side, (rect, _)) = candidates
        .iter()
        .min_by(|a, b| overflow(a.1 .0, inner).total_cmp(&overflow(b.1 .0, inner)))
        .expect("four candidates");
    Placement {
        side,
        bubble: fit_into(rect, inner),
        fits: false,
    }
}

/// `start` moved along an axis so a span of `len` stays inside `[lo, hi]`
/// when it can.
fn slide(start: f32, len: f32, lo: f32, hi: f32) -> f32 {
    start.clamp(lo, (hi - len).max(lo))
}

/// The part of `rect` outside `inner`, in square points.
fn overflow(rect: Rect, inner: Rect) -> f32 {
    let inside = rect.intersect(inner);
    rect.area()
        - if inside.is_positive() {
            inside.area()
        } else {
            0.0
        }
}

/// `rect` moved so it lies inside `inner` (when it is no larger than it).
fn fit_into(rect: Rect, inner: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(
            slide(rect.left(), rect.width(), inner.left(), inner.right()),
            slide(rect.top(), rect.height(), inner.top(), inner.bottom()),
        ),
        rect.size(),
    )
}

/// The colours a bubble's sentence and diagram are drawn in, picked against
/// the fill as it shows over the worst background it can sit on, and the
/// opacity the fill is drawn at (the default [`FILL_OPACITY`], raised only as
/// far as the contrast needs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HelpInk {
    /// The sentence's colour.
    pub text: Color32,
    /// The diagram's lines and ticks.
    pub ink: Color32,
    /// The diagram's highlighted part ([`DIAGRAM_HIGHLIGHT`], adjusted to read).
    pub highlight: Color32,
    /// The fill's opacity, from [`FILL_OPACITY`] up.
    pub opacity: f32,
}

/// The fields a bubble can sit over, in both themes: white and black (the
/// worst case for the fill's text), the window's own background, and a
/// switched-on toggle (the highlight and the selection colour).
fn grounds(visuals: &Visuals) -> [Color32; 5] {
    use crate::interface_tokens::{HELP_INK_BLACK, HELP_INK_LIGHT};
    [
        HELP_INK_LIGHT,
        HELP_INK_BLACK,
        visuals.window_fill,
        crate::interface_tokens::InterfaceColors::DARK.highlight,
        visuals.selection.bg_fill,
    ]
}

/// The colours for a bubble with fill `fill` over `visuals`' backgrounds, at
/// the lowest opacity from [`FILL_OPACITY`] up that gives every colour
/// [`READABLE`] (4.5:1) or better on the fill over every ground in
/// [`grounds`]. The text and lines take black or white, whichever reads better
/// over the worst ground; the highlight is moved toward that colour only as far
/// as it needs.
pub fn bubble_ink(visuals: &Visuals, fill: Color32) -> HelpInk {
    let mut opacity = FILL_OPACITY;
    loop {
        let ink = ink_at(visuals, fill, opacity);
        if ink.1 >= READABLE || opacity >= 1.0 {
            return HelpInk {
                text: ink.0.text,
                ink: ink.0.ink,
                highlight: ink.0.highlight,
                opacity,
            };
        }
        opacity = (opacity + 0.01).min(1.0);
    }
}

/// The colours at `opacity`, and the lowest contrast any of them reaches.
fn ink_at(visuals: &Visuals, fill: Color32, opacity: f32) -> (HelpInk, f32) {
    use crate::interface_tokens::{HELP_INK_BLACK, HELP_INK_DARK, HELP_INK_LIGHT};
    let shown: Vec<Color32> = grounds(visuals)
        .iter()
        .map(|&g| shown_over(fill, g, opacity))
        .collect();
    let worst = |base: Color32| {
        shown
            .iter()
            .map(|&c| contrast_ratio(base, c))
            .fold(f32::INFINITY, f32::min)
    };
    let base = [HELP_INK_DARK, HELP_INK_BLACK, HELP_INK_LIGHT]
        .into_iter()
        .max_by(|a, b| worst(*a).total_cmp(&worst(*b)))
        .expect("three inks");
    let highlight = (0..=255u16)
        .map(|i| DIAGRAM_HIGHLIGHT.lerp_to_gamma(base, i as f32 / 255.0))
        .find(|h| shown.iter().all(|&c| contrast_ratio(*h, c) >= READABLE))
        .unwrap_or(base);
    let lowest = worst(base).min(
        shown
            .iter()
            .map(|&c| contrast_ratio(highlight, c))
            .fold(f32::INFINITY, f32::min),
    );
    (
        HelpInk {
            text: base,
            ink: base,
            highlight,
            opacity,
        },
        lowest,
    )
}

/// `fill` at `opacity` over `under`: the colour the fill shows as.
fn shown_over(fill: Color32, under: Color32, opacity: f32) -> Color32 {
    let a = opacity;
    let mix = |f: u8, u: u8| (f as f32 * a + u as f32 * (1.0 - a)).round() as u8;
    Color32::from_rgb(
        mix(fill.r(), under.r()),
        mix(fill.g(), under.g()),
        mix(fill.b(), under.b()),
    )
}

/// The shadow's rectangles: the bubble's edge, then one ring farther out per
/// step. Each is drawn as a one-point stroke on the outside of its rectangle,
/// so no shadow lies under the translucent fill.
fn shadow_rings(bubble: Rect) -> Vec<Rect> {
    (0..SHADOW_RINGS).map(|i| bubble.expand(i as f32)).collect()
}

/// A bubble's size in points, with what it needs to draw.
struct Measured {
    text: Arc<Galley>,
    diagram: Vec2,
    unit: f32,
    size: Vec2,
}

fn measure(ctx: &Context, text: &str, diagram_units: Vec2) -> Measured {
    let font = egui::TextStyle::Body.resolve(&ctx.global_style());
    // The layout takes its colour from the paint call (`ink.text`).
    let unit = ctx.fonts_mut(|f| f.row_height(&font));
    let wrap = TEXT_WIDTH_UNITS * unit;
    let galley = ctx.fonts_mut(|f| f.layout(text.to_owned(), font, Color32::PLACEHOLDER, wrap));
    let diagram = diagram_units * unit;
    let pad = PAD_UNITS * unit;
    let gap = if diagram.y > 0.0 {
        GAP_UNITS * unit + diagram.y
    } else {
        0.0
    };
    let size = Vec2::new(
        galley.size().x.max(diagram.x) + 2.0 * pad,
        pad + galley.size().y + gap + pad,
    );
    Measured {
        text: galley,
        diagram,
        unit,
        size,
    }
}

/// Draws the bubble for `placement`, beside `row`, in `layer`.
fn paint(
    ctx: &Context,
    layer: LayerId,
    m: &Measured,
    placement: Placement,
    row: Rect,
    ink: &HelpInk,
    fill: Color32,
    paint_diagram: impl FnOnce(&Painter, Rect, &HelpInk),
) {
    let painter = ctx.layer_painter(layer);
    let bubble = placement.bubble;
    let radius = RADIUS_UNITS * m.unit;
    let base = NUB_BASE_UNITS * m.unit;
    let pad = PAD_UNITS * m.unit;
    let centre = row.center();

    // The shadow, outside the bubble only.
    for (i, ring) in shadow_rings(bubble).into_iter().enumerate() {
        let alpha = [40u8, 22, 10][i.min(2)];
        painter.rect_stroke(
            ring,
            radius + i as f32,
            Stroke::new(1.0, Color32::from_black_alpha(alpha)),
            StrokeKind::Outside,
        );
    }

    // The bubble's body, then its wedge back to the row.
    let shown = Color32::from_rgba_unmultiplied(
        fill.r(),
        fill.g(),
        fill.b(),
        (ink.opacity * 255.0).round() as u8,
    );
    painter.rect_filled(bubble, radius, shown);
    let wedge = match placement.side {
        Side::Right => {
            let (a, b) = span(centre.y, base / 2.0, bubble.top(), bubble.bottom());
            vec![
                Pos2::new(bubble.left(), a),
                Pos2::new(bubble.left(), b),
                Pos2::new(row.right(), centre.y),
            ]
        }
        Side::Left => {
            let (a, b) = span(centre.y, base / 2.0, bubble.top(), bubble.bottom());
            vec![
                Pos2::new(bubble.right(), a),
                Pos2::new(bubble.right(), b),
                Pos2::new(row.left(), centre.y),
            ]
        }
        Side::Below => {
            let (a, b) = span(centre.x, base / 2.0, bubble.left(), bubble.right());
            vec![
                Pos2::new(a, bubble.top()),
                Pos2::new(b, bubble.top()),
                Pos2::new(centre.x, row.bottom()),
            ]
        }
        Side::Above => {
            let (a, b) = span(centre.x, base / 2.0, bubble.left(), bubble.right());
            vec![
                Pos2::new(a, bubble.bottom()),
                Pos2::new(b, bubble.bottom()),
                Pos2::new(centre.x, row.top()),
            ]
        }
    };
    painter.add(egui::Shape::convex_polygon(wedge, shown, Stroke::NONE));
    painter.rect_stroke(
        bubble,
        radius,
        Stroke::new(1.0, ink.ink.gamma_multiply(0.35)),
        StrokeKind::Inside,
    );

    // The sentence, then the diagram in its fixed box.
    painter.galley(bubble.min + egui::vec2(pad, pad), m.text.clone(), ink.text);
    if m.diagram.x > 0.0 && m.diagram.y > 0.0 {
        let top = bubble.top() + pad + m.text.size().y + GAP_UNITS * m.unit;
        let box_rect = Rect::from_min_size(Pos2::new(bubble.left() + pad, top), m.diagram);
        paint_diagram(&painter.with_clip_rect(box_rect), box_rect, ink);
    }
}

/// The two ends of a wedge's base: `half` either side of `centre`, kept
/// within `start..end` where the bubble's edge allows.
fn span(centre: f32, half: f32, start: f32, end: f32) -> (f32, f32) {
    let a = slide(centre - half, 2.0 * half, start, end);
    (a, a + 2.0 * half)
}

/// Draws a hover bubble for the widget at `row` (see
/// [`super::ResponseTooltipExt::hover_hint_with_diagram`]).
pub(super) fn draw_hover(
    ctx: &Context,
    row: Rect,
    id: Id,
    text: &str,
    diagram_units: Vec2,
    paint_diagram: impl FnOnce(&Painter, Rect, &HelpInk),
) {
    let wait = hover_wait(ctx);
    if wait > 0.0 {
        ctx.request_repaint_after_secs(wait);
        return;
    }
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(last_shown_key(), now));
    let m = measure(ctx, text, diagram_units);
    let placement = place(row, m.size, ctx.content_rect(), NUB_LENGTH_UNITS * m.unit);
    let order = ctx
        .layer_id_at(row.center())
        .map_or(Layer::Floating.order(), popup_order);
    let ink = bubble_ink(&ctx.global_style().visuals, help_bubble_fill(ctx));
    let layer = LayerId::new(order, id.with("spatial_ui_kit_help_bubble"));
    paint(
        ctx,
        layer,
        &m,
        placement,
        row,
        &ink,
        help_bubble_fill(ctx),
        paint_diagram,
    );
}

/// An open on-request bubble: what it explains, and where its row was.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Open {
    key: Id,
    anchor: Rect,
}

/// Opens the on-request bubble `key` beside `anchor` (the row it explains,
/// such as a "Please explain" menu row). It stays open until a click outside
/// both it and the row, or Esc, and [`show_help_bubble`] draws it each frame.
/// Opening one bubble closes another.
pub fn request_help_bubble(ctx: &Context, key: Id, anchor: Rect) {
    ctx.data_mut(|d| d.insert_temp(open_key(), Some(Open { key, anchor })));
}

/// Closes the open on-request bubble, if any.
pub fn close_help_bubble(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp::<Option<Open>>(open_key(), None));
}

/// Draws the on-request bubble `key` if it is open, and returns where it was
/// drawn. Call it every frame, from anywhere in the app: it closes the bubble
/// on Esc or on a click outside it and its row, and reports `None` after that.
/// The sentence and diagram are as for [`super::ResponseTooltipExt::hover_hint_with_diagram`].
pub fn show_help_bubble(
    ctx: &Context,
    key: Id,
    text: &str,
    diagram_units: Vec2,
    paint_diagram: impl FnOnce(&Painter, Rect, &HelpInk),
) -> Option<Placement> {
    let open = ctx
        .data(|d| d.get_temp::<Option<Open>>(open_key()))
        .flatten()
        .filter(|o| o.key == key)?;
    let m = measure(ctx, text, diagram_units);
    let placement = place(
        open.anchor,
        m.size,
        ctx.content_rect(),
        NUB_LENGTH_UNITS * m.unit,
    );
    let (escape, pressed, at) = ctx.input(|i| {
        (
            i.key_pressed(Key::Escape),
            i.pointer.any_pressed(),
            i.pointer.interact_pos(),
        )
    });
    let clicked_away =
        pressed && at.is_some_and(|p| !placement.bubble.contains(p) && !open.anchor.contains(p));
    if escape || clicked_away {
        close_help_bubble(ctx);
        return None;
    }
    let ink = bubble_ink(&ctx.global_style().visuals, help_bubble_fill(ctx));
    let layer = LayerId::new(
        Layer::Floating.order(),
        key.with("spatial_ui_kit_help_bubble"),
    );
    paint(
        ctx,
        layer,
        &m,
        placement,
        open.anchor,
        &ink,
        help_bubble_fill(ctx),
        paint_diagram,
    );
    Some(placement)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tooltips::ResponseTooltipExt;
    use egui::{Event, Modifiers, PointerButton, RawInput, Vec2};
    use std::cell::Cell;

    fn window() -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))
    }

    const NUB: f32 = 10.0;

    fn bubble_size() -> Vec2 {
        Vec2::new(120.0, 60.0)
    }

    #[test]
    fn a_row_with_room_on_the_right_gets_the_bubble_on_the_right() {
        let row = Rect::from_min_size(Pos2::new(150.0, 100.0), Vec2::new(20.0, 20.0));
        let p = place(row, bubble_size(), window(), NUB);
        assert_eq!(p.side, Side::Right);
        assert!(p.fits);
        assert!(p.bubble.left() >= row.right() + NUB - 0.01);
    }

    #[test]
    fn a_row_at_the_right_edge_gets_the_bubble_on_the_left() {
        let row = Rect::from_min_size(Pos2::new(378.0, 100.0), Vec2::new(18.0, 20.0));
        let p = place(row, bubble_size(), window(), NUB);
        assert_eq!(p.side, Side::Left);
        assert!(p.fits);
        assert!(p.bubble.right() <= row.left() - NUB + 0.01);
    }

    #[test]
    fn a_row_across_the_window_gets_the_bubble_below_it() {
        let row = Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(400.0, 20.0));
        let p = place(row, bubble_size(), window(), NUB);
        assert_eq!(p.side, Side::Below);
        assert!(p.fits);
        assert!(p.bubble.top() >= row.bottom() + NUB - 0.01);
    }

    #[test]
    fn a_row_near_the_bottom_across_the_window_gets_the_bubble_above_it() {
        let row = Rect::from_min_size(Pos2::new(0.0, 250.0), Vec2::new(400.0, 20.0));
        let p = place(row, bubble_size(), window(), NUB);
        assert_eq!(p.side, Side::Above);
        assert!(p.fits);
        assert!(p.bubble.bottom() <= row.top() - NUB + 0.01);
    }

    #[test]
    fn a_row_in_the_top_left_corner_still_gets_a_side_that_reaches_it() {
        let row = Rect::from_min_size(Pos2::new(2.0, 2.0), Vec2::new(18.0, 18.0));
        let p = place(row, bubble_size(), window(), NUB);
        assert_eq!(p.side, Side::Right);
        assert!(p.fits);
        assert!(p.bubble.top() <= row.center().y && row.center().y <= p.bubble.bottom());
    }

    #[test]
    fn a_row_in_the_bottom_right_corner_gets_the_bubble_on_the_left() {
        let row = Rect::from_min_size(Pos2::new(380.0, 280.0), Vec2::new(18.0, 18.0));
        let p = place(row, bubble_size(), window(), NUB);
        assert_eq!(p.side, Side::Left);
        assert!(p.fits);
        assert!(p.bubble.top() <= row.center().y && row.center().y <= p.bubble.bottom());
    }

    #[test]
    fn the_bubble_never_covers_its_own_row_on_any_side() {
        let rows = [
            Rect::from_min_size(Pos2::new(150.0, 100.0), Vec2::new(20.0, 20.0)),
            Rect::from_min_size(Pos2::new(378.0, 100.0), Vec2::new(18.0, 20.0)),
            Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(400.0, 20.0)),
            Rect::from_min_size(Pos2::new(0.0, 250.0), Vec2::new(400.0, 20.0)),
            Rect::from_min_size(Pos2::new(2.0, 2.0), Vec2::new(18.0, 18.0)),
        ];
        for row in rows {
            let p = place(row, bubble_size(), window(), NUB);
            assert!(
                !p.bubble.intersect(row).is_positive(),
                "{row:?} covered by {:?}",
                p.bubble
            );
        }
    }

    #[test]
    fn with_no_room_on_any_side_the_bubble_is_moved_inside_the_window() {
        let row = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0));
        let p = place(row, bubble_size(), window(), NUB);
        assert!(!p.fits);
        assert!(window().shrink(EDGE_MARGIN).contains_rect(p.bubble));
    }

    #[test]
    fn the_shadow_lies_outside_the_bubble() {
        let bubble = Rect::from_min_size(Pos2::new(50.0, 50.0), Vec2::new(120.0, 60.0));
        let rings = shadow_rings(bubble);
        assert_eq!(rings.len(), SHADOW_RINGS as usize);
        for ring in rings {
            // Each ring is drawn Outside its rectangle, so its rectangle must
            // enclose the bubble, never cut into it.
            assert!(ring.contains_rect(bubble), "{ring:?}");
        }
    }

    fn readable_on(c: Color32, ground: Color32) -> f32 {
        contrast_ratio(c, ground)
    }

    #[test]
    fn text_lines_and_highlight_read_at_4_5_over_every_ground_in_both_themes() {
        let fills = [
            ONIONSKIN,
            Color32::from_rgb(20, 20, 60),
            Color32::from_rgb(128, 128, 128),
            Color32::from_rgb(255, 255, 0),
        ];
        for visuals in [Visuals::light(), Visuals::dark()] {
            for fill in fills {
                let ink = bubble_ink(&visuals, fill);
                assert!(ink.opacity >= FILL_OPACITY && ink.opacity <= 1.0);
                for ground in grounds(&visuals) {
                    let shown = shown_over(fill, ground, ink.opacity);
                    for (name, c) in [
                        ("text", ink.text),
                        ("ink", ink.ink),
                        ("highlight", ink.highlight),
                    ] {
                        assert!(
                            readable_on(c, shown) >= READABLE,
                            "{name} {c:?} on {shown:?} (ground {ground:?}, fill {fill:?}, dark {})",
                            visuals.dark_mode
                        );
                    }
                }
            }
        }
    }

    /// The contrast the default look reaches over its worst ground, and that
    /// it keeps the default opacity (no raise needed for onionskin).
    #[test]
    fn onionskin_keeps_the_default_opacity_over_every_ground() {
        for visuals in [Visuals::light(), Visuals::dark()] {
            let ink = bubble_ink(&visuals, ONIONSKIN);
            assert_eq!(ink.opacity, FILL_OPACITY, "dark {}", visuals.dark_mode);
        }
    }

    /// The highlight keeps the design's blue where it already reads, and only
    /// darkens toward the ink when a ground needs it.
    #[test]
    fn the_highlight_only_moves_toward_the_ink() {
        let ink = bubble_ink(&Visuals::light(), ONIONSKIN);
        let d = DIAGRAM_HIGHLIGHT;
        assert!(
            ink.highlight.r() <= d.r() && ink.highlight.g() <= d.g() && ink.highlight.b() <= d.b()
        );
    }

    #[test]
    fn the_fill_is_onionskin_at_72_percent_by_default() {
        let ctx = Context::default();
        assert_eq!(help_bubble_fill(&ctx), ONIONSKIN);
        assert!((FILL_OPACITY - 0.72).abs() < f32::EPSILON);
        set_help_bubble_fill(&ctx, Some(Color32::RED));
        assert_eq!(help_bubble_fill(&ctx), Color32::RED);
        set_help_bubble_fill(&ctx, None);
        assert_eq!(help_bubble_fill(&ctx), ONIONSKIN);
    }

    fn frame(ctx: &Context, events: Vec<Event>, body: impl FnMut(&mut egui::Ui)) {
        frame_at(ctx, None, events, body);
    }

    fn frame_at(
        ctx: &Context,
        time: Option<f64>,
        events: Vec<Event>,
        body: impl FnMut(&mut egui::Ui),
    ) {
        let mut out = ctx.run_ui(
            RawInput {
                time,
                events,
                screen_rect: Some(window()),
                ..Default::default()
            },
            body,
        );
        out.textures_delta.clear();
    }

    /// The hover gate: with bubbles off, hovering draws no bubble; with them
    /// on, the hovered widget's bubble is drawn.
    fn bubble_draws_on_hover(bubbles: bool) -> usize {
        let ctx = Context::default();
        ctx.set_pixels_per_point(1.0);
        set_help_bubbles(&ctx, bubbles);
        let calls = Cell::new(0);
        let at = Pos2::new(140.0, 112.0);
        for f in 0..4 {
            let events = if f == 2 {
                vec![Event::PointerMoved(at)]
            } else {
                Vec::new()
            };
            // A second between frames, so the plain hints' delay has passed by
            // the frames after the pointer moved.
            frame_at(&ctx, Some(f as f64), events, |ui| {
                let rect = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(80.0, 24.0));
                ui.put(rect, egui::Button::new("Lines"))
                    .hover_hint_with_diagram("Draws a line.", Vec2::new(4.0, 3.0), |_, _, _| {
                        calls.set(calls.get() + 1)
                    });
            });
        }
        calls.get()
    }

    /// The hover bubble waits the plain hints' open delay after the pointer
    /// arrives, as a plain hint does, and then shows.
    #[test]
    fn a_hover_bubble_waits_for_the_plain_hint_delay() {
        let ctx = Context::default();
        ctx.set_pixels_per_point(1.0);
        set_help_bubbles(&ctx, true);
        let delay = ctx.global_style().interaction.tooltip_delay as f64;
        let calls = Cell::new(0);
        let at = Pos2::new(140.0, 112.0);
        let run = |time: f64, events: Vec<Event>| {
            frame_at(&ctx, Some(time), events, |ui| {
                let rect = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(80.0, 24.0));
                ui.put(rect, egui::Button::new("Lines"))
                    .hover_hint_with_diagram("Draws a line.", Vec2::new(4.0, 3.0), |_, _, _| {
                        calls.set(calls.get() + 1)
                    });
            });
        };
        run(0.0, vec![Event::PointerMoved(at)]);
        run(delay * 0.5, Vec::new());
        assert_eq!(calls.get(), 0, "still waiting at half the delay");
        run(delay + 0.1, Vec::new());
        assert_eq!(calls.get(), 1, "shows once the delay has passed");
    }

    #[test]
    fn the_hover_bubble_draws_only_when_bubbles_are_on() {
        assert_eq!(bubble_draws_on_hover(false), 0, "off: plain hint only");
        assert!(bubble_draws_on_hover(true) > 0, "on: the bubble draws");
    }

    /// The on-request bubble stays open across frames, closes on Esc, closes on
    /// a click outside it and its row, and stays open on a click in its row.
    #[test]
    fn a_requested_bubble_stays_open_until_a_click_elsewhere_or_escape() {
        let key = Id::unique("explain");
        let row = Rect::from_min_size(Pos2::new(200.0, 40.0), Vec2::new(90.0, 20.0));
        let show = |ctx: &Context, events: Vec<Event>| -> Option<Placement> {
            let mut got = None;
            frame(ctx, events, |ui| {
                got = show_help_bubble(
                    ui.ctx(),
                    key,
                    "Explains.",
                    Vec2::new(4.0, 3.0),
                    |_, _, _| {},
                );
            });
            got
        };
        let press = |pos: Pos2| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        };
        let esc = Event::Key {
            key: Key::Escape,
            physical_key: Some(Key::Escape),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };

        // Stays open across frames while nothing happens.
        let ctx = Context::default();
        ctx.set_pixels_per_point(1.0);
        request_help_bubble(&ctx, key, row);
        assert!(show(&ctx, Vec::new()).is_some());
        assert!(show(&ctx, Vec::new()).is_some());

        // A click on its own row leaves it open.
        assert!(show(&ctx, vec![press(row.center())]).is_some(), "row click");

        // Esc closes it, and it stays closed.
        assert!(show(&ctx, vec![esc.clone()]).is_none(), "esc");
        assert!(show(&ctx, Vec::new()).is_none());

        // A click elsewhere closes it.
        request_help_bubble(&ctx, key, row);
        assert!(show(&ctx, Vec::new()).is_some());
        assert!(
            show(&ctx, vec![press(Pos2::new(390.0, 290.0))]).is_none(),
            "click away"
        );
    }

    #[test]
    fn a_bubble_for_another_key_is_not_drawn() {
        let ctx = Context::default();
        request_help_bubble(
            &ctx,
            Id::unique("other"),
            Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(10.0, 10.0)),
        );
        let mut got = Some(());
        frame(&ctx, Vec::new(), |ui| {
            got = show_help_bubble(
                ui.ctx(),
                Id::unique("explain"),
                "x",
                Vec2::ZERO,
                |_, _, _| {},
            )
            .map(|_| ());
        });
        assert!(got.is_none());
    }
}
