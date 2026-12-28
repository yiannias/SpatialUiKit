//! The help bubble (SDB TASK-832, docs/design/2026-12-07_help-bubble.md, look
//! 2, "tracing paper"): a rounded note of one sentence with a small diagram
//! under it, drawn beside the row it explains. A short wedge points back at
//! the row, and the bubble sits on whichever side of the row has room in the
//! window.
//!
//! The bubble holds still while the pointer goes from one row with help to
//! the next (SDB TASK-842): its body keeps its top-left corner (so the
//! sentence starts where it did; only the words and the picture change) and
//! only its wedge moves, stretching and leaning to the new row over
//! [`GLIDE_SECONDS`] (at once when motion is reduced). The body moves only
//! when it must: it would cover the row, the row is outside what the wedge can
//! reach ([`MIN_REACH_UNITS`], [`MAX_REACH_UNITS`], [`MIN_APEX_DEGREES`]), or
//! the window or text size changed.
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
    Color32, Context, Galley, Id, Key, LayerId, Painter, Pos2, Rect, Stroke, Vec2, Visuals,
};

use crate::layers::{popup_order, Layer};
use crate::os_style::contrast_ratio;

/// The bubble's fill: pale tracing-paper onionskin.
pub const ONIONSKIN: Color32 = crate::interface_tokens::HELP_ONIONSKIN;
/// How much of the fill shows: 86% (Blend, Chris 2026-12-07), so the rows
/// behind show faintly through.
pub const FILL_OPACITY: f32 = 0.86;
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
const NUB_LENGTH_UNITS: f32 = 1.1;
/// The wedge's base width, in body text heights (wider than its length).
const NUB_BASE_UNITS: f32 = 1.6;
/// The rounding of the wedge's tip, in body text heights.
const NUB_ROUND_UNITS: f32 = 0.15;
/// The corner radius, in body text heights.
const RADIUS_UNITS: f32 = 0.6;
/// The gap kept between the bubble and the window's edge, in points.
const EDGE_MARGIN: f32 = 4.0;
/// Rings of soft shadow drawn outside the bubble, each a step farther out.
const SHADOW_RINGS: usize = 4;
/// The ring alphas, from the bubble's edge outward: soft, fading.
const SHADOW_ALPHA: [f32; SHADOW_RINGS] = [0.16, 0.09, 0.045, 0.02];
/// How far the shadow falls below the bubble, in body text heights.
const SHADOW_FALL_UNITS: f32 = 0.14;
/// How long the wedge takes to glide to a new row, in seconds (eased out).
pub const GLIDE_SECONDS: f64 = 0.15;
/// The shortest the wedge may be, in body text heights: a stationary body
/// whose edge is nearer the new row than this has to move.
pub const MIN_REACH_UNITS: f32 = 0.6;
/// The longest the wedge may grow, in body text heights (it rests at
/// [`NUB_LENGTH_UNITS`]).
pub const MAX_REACH_UNITS: f32 = 3.0;
/// The sharpest the wedge's tip may get, in degrees, which limits how far it
/// may lean: a wedge leaning further than this would be a thin sliver.
pub const MIN_APEX_DEGREES: f32 = 26.0;

fn enabled_key() -> Id {
    Id::unique("spatial_ui_kit_help_bubbles_enabled")
}

fn fill_key() -> Id {
    Id::unique("spatial_ui_kit_help_bubble_fill")
}

fn open_key() -> Id {
    Id::unique("spatial_ui_kit_help_bubble_open")
}

/// Per viewport: a bubble's pass number means nothing in another window.
fn last_shown_key(ctx: &Context) -> Id {
    Id::unique(("spatial_ui_kit_help_bubble_last_shown", ctx.viewport_id()))
}

/// When a bubble was last drawn: egui's time and its pass number.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    time: f64,
    pass: u64,
}

fn shown_now(ctx: &Context) -> Shown {
    Shown {
        time: ctx.input(|i| i.time),
        pass: ctx.cumulative_pass_nr(),
    }
}

/// Whether a bubble drawn at `then` has "just shown": within egui's grace
/// time of it, or drawn in the pass right before this one. The second test is
/// for a pointer that rested on a row (egui draws no frames while nothing
/// happens, so the time since the bubble's last frame can be long) and then
/// moves on: the bubble was on screen when that move began.
fn just_shown(ctx: &Context, then: Shown) -> bool {
    let grace = f64::from(ctx.global_style().interaction.tooltip_grace_time);
    let now = shown_now(ctx);
    now.time - then.time < grace || now.pass <= then.pass + 1
}

/// Seconds a hover bubble still waits before it shows: the plain hints' open
/// delay (egui's `interaction.tooltip_delay`, counted from the last pointer
/// movement, click or scroll), and none when a bubble has just shown
/// ([`just_shown`]), so a move from one row to the next shows at once.
fn hover_wait(ctx: &Context) -> f32 {
    let delay = ctx.global_style().interaction.tooltip_delay;
    let key = last_shown_key(ctx);
    let last = ctx.data(|d| d.get_temp::<Shown>(key));
    if last.is_some_and(|t| just_shown(ctx, t)) {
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

/// What a diagram says about itself, returned from its paint closure.
/// `Still` is drawn once per frame the bubble is open, and costs nothing
/// extra: the bubble does not repaint for it. `Animated` asks the bubble to
/// repaint each frame while it is open, so the diagram moves; the request is
/// dropped while motion is reduced (see [`Clock::reduced`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Motion {
    #[default]
    Still,
    Animated,
}

/// What an animated diagram is drawn by: the seconds since its bubble opened
/// (the bubble starts over each time it opens), and whether motion is reduced.
/// Reduced motion means the app's reduce-motion setting
/// ([`crate::motion::reduce_motion`]) or egui's animations switched off
/// (`animation_time` of zero). The diagram then draws the still frame it
/// chooses, which is its own call, not the bubble's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    pub seconds: f32,
    pub reduced: bool,
}

/// Whether motion is reduced: the app's reduce-motion setting, or egui's
/// animations switched off.
fn motion_reduced(ctx: &Context) -> bool {
    crate::motion::reduce_motion(ctx) || ctx.global_style().animation_time <= 0.0
}

/// The clock for a bubble that opened at `opened` (seconds of egui time).
fn clock_at(ctx: &Context, opened: f64) -> Clock {
    let now = ctx.input(|i| i.time);
    Clock {
        seconds: (now - opened).max(0.0) as f32,
        reduced: motion_reduced(ctx),
    }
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

/// A bubble's size in points, with what it needs to draw.
struct Measured {
    text: Arc<Galley>,
    diagram: Vec2,
    unit: f32,
    size: Vec2,
}

fn measure(ctx: &Context, text: &str, diagram_units: Vec2) -> Measured {
    let font = egui::TextStyle::Body.resolve(&ctx.global_style());
    let unit = ctx.fonts_mut(|f| f.row_height(&font));
    let wrap = TEXT_WIDTH_UNITS * unit;
    // The layout takes its colour from the paint call (`ink.text`).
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

/// The wedge on a bubble: the two corners of its base on the bubble's edge
/// (`start` first in the outline's clockwise order), and the point of its
/// rounded tip, which may lie to one side of the base (a leaning wedge).
struct Nub {
    start: Pos2,
    end: Pos2,
    tip: Pos2,
    round: f32,
}

/// The wedge's outline from `start` out to its rounded tip and back to `end`:
/// straight sides, tangent to a circle of `round` at the tip. The sides' apex
/// lies past the visible tip by the rounding, so the rounded tip reaches
/// exactly `nub.tip`, on the axis that halves the angle between the sides
/// (which is straight out from the base when the wedge does not lean).
fn nub_outline(nub: &Nub) -> Vec<Pos2> {
    use std::f32::consts::PI;
    let (p0, p1, tip, r) = (nub.start, nub.end, nub.tip, nub.round);
    // The apex, where the straight sides meet, sits past the visible tip by
    // r / sin(half) - r (a short fixed-point solve: the half angle depends on
    // where the apex is).
    let half_and_axis = |apex: Pos2| {
        let d0 = (p0 - apex).normalized();
        let d1 = (p1 - apex).normalized();
        let half = (d0.dot(d1).clamp(-1.0, 1.0).acos() / 2.0).max(1e-3);
        (d0, d1, half, (d0 + d1).normalized())
    };
    let mut apex = tip;
    for _ in 0..40 {
        let (_, _, half, axis) = half_and_axis(apex);
        apex = tip - axis * (r / half.sin() - r);
    }
    let (d0, d1, half, axis) = half_and_axis(apex);
    // The circle of the rounded tip, tangent to both sides.
    let centre = apex + axis * (r / half.sin());
    let tangent = r / half.tan();
    let (t0, _t1) = (apex + d0 * tangent, apex + d1 * tangent);
    let out = -axis;
    let sweep = PI - 2.0 * half;
    let side = out.x * (t0 - centre).y - out.y * (t0 - centre).x;
    let sign = if side > 0.0 { 1.0 } else { -1.0 };
    let mid = out.y.atan2(out.x);
    const ARC: usize = 8;
    let mut pts = vec![p0];
    for k in 0..=ARC {
        let phi = mid + sign * (sweep / 2.0 - sweep * k as f32 / ARC as f32);
        pts.push(centre + Vec2::new(phi.cos(), phi.sin()) * r);
    }
    pts.push(p1);
    pts
}

/// A bubble's outline and the two pieces it is filled in: the body (its
/// rounded rectangle, with the wedge's base corners on its edge) and the wedge.
/// The pieces meet only along the wedge's base, so a see-through fill covers
/// each point once.
struct Shape {
    outline: Vec<Pos2>,
    body: Vec<Pos2>,
    wedge: Vec<Pos2>,
}

/// The bubble's outline, clockwise on screen, with its corners rounded by
/// `radius`, and the wedge (if any) spliced into the straight edge it sits on,
/// so the bubble and wedge are one closed shape.
#[cfg(test)]
fn bubble_outline(bubble: Rect, radius: f32, nub: Option<&Nub>) -> Vec<Pos2> {
    bubble_shape(bubble, radius, nub).outline
}

/// [`bubble_outline`] with the pieces it is filled in.
fn bubble_shape(bubble: Rect, radius: f32, nub: Option<&Nub>) -> Shape {
    use std::f32::consts::{FRAC_PI_2, PI};
    let r = radius.min(bubble.width() / 2.0).min(bubble.height() / 2.0);
    const CORNER: usize = 6;
    let mut pts = Vec::new();
    let corners = [
        (Pos2::new(bubble.right() - r, bubble.top() + r), -FRAC_PI_2),
        (Pos2::new(bubble.right() - r, bubble.bottom() - r), 0.0),
        (Pos2::new(bubble.left() + r, bubble.bottom() - r), FRAC_PI_2),
        (Pos2::new(bubble.left() + r, bubble.top() + r), PI),
    ];
    for (c, start) in corners {
        for k in 0..=CORNER {
            let t = start + FRAC_PI_2 * k as f32 / CORNER as f32;
            pts.push(c + Vec2::new(t.cos(), t.sin()) * r);
        }
    }
    if let Some(nub) = nub {
        // Find the straight edge segment that holds the wedge's base.
        let n = pts.len();
        let on_segment = |p: Pos2, a: Pos2, b: Pos2| {
            let d = b - a;
            let t = ((p - a).dot(d)) / d.length_sq().max(f32::EPSILON);
            (0.0..=1.0).contains(&t) && ((a + d * t) - p).length() < 1e-3
        };
        let mut at = None;
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            if (a - b).length() > 1e-3 && on_segment(nub.start, a, b) && on_segment(nub.end, a, b) {
                at = Some(i);
                break;
            }
        }
        if let Some(i) = at {
            let wedge = nub_outline(nub);
            let mut outline = Vec::with_capacity(n + wedge.len());
            outline.extend_from_slice(&pts[..=i]);
            outline.extend_from_slice(&wedge);
            outline.extend_from_slice(&pts[i + 1..]);
            let mut body = Vec::with_capacity(n + 2);
            body.extend_from_slice(&pts[..=i]);
            body.extend([nub.start, nub.end]);
            body.extend_from_slice(&pts[i + 1..]);
            return Shape {
                outline,
                body,
                wedge,
            };
        }
    }
    Shape {
        outline: pts.clone(),
        body: pts,
        wedge: Vec::new(),
    }
}

/// Ring `i` of the soft shadow (0 is the innermost): the outline pushed out
/// along its normals by a half point, growing a step per ring, so the first
/// ring starts at the bubble's edge with no gap. Its push falls below the
/// bubble, growing outward, so the shadow drops a little under the bubble
/// and never leaves a strip between it and the edge.
fn shadow_ring(outline: &[Pos2], normals: &[Vec2], unit: f32, i: usize, fall: f32) -> Vec<Pos2> {
    let d = 0.5 + unit * 0.05 * i as f32;
    let share = i as f32 / (SHADOW_RINGS - 1).max(1) as f32;
    outline
        .iter()
        .zip(normals)
        .map(|(p, n)| *p + *n * d + Vec2::new(0.0, fall * share * n.y.max(0.0)))
        .collect()
}

/// The outward unit normal at each point of a clockwise closed outline.
fn outward_normals(pts: &[Pos2]) -> Vec<Vec2> {
    let n = pts.len();
    let edge_normal = |i: usize| {
        let t = pts[(i + 1) % n] - pts[i];
        if t.length() < 1e-6 {
            Vec2::ZERO
        } else {
            let t = t.normalized();
            Vec2::new(t.y, -t.x)
        }
    };
    (0..n)
        .map(|i| {
            let prev = if i == 0 { n - 1 } else { i - 1 };
            let v = edge_normal(prev) + edge_normal(i);
            if v.length() < 1e-6 {
                Vec2::ZERO
            } else {
                v.normalized()
            }
        })
        .collect()
}

/// Draws the bubble for `placement`, its wedge reaching out to `tip`, in
/// `layer`. The bubble and its wedge are one filled shape (the two pieces
/// meet along the wedge's base and overlap nowhere, so no seams), with a soft
/// darker outline and a soft shadow outside it that falls a little below.
fn paint(
    ctx: &Context,
    layer: LayerId,
    m: &Measured,
    placement: Placement,
    tip: Pos2,
    ink: &HelpInk,
    fill: Color32,
    clock: Clock,
    paint_diagram: impl FnOnce(&Painter, Rect, &HelpInk, Clock) -> Motion,
) -> Motion {
    let painter = ctx.layer_painter(layer);
    let bubble = placement.bubble;
    let radius = RADIUS_UNITS * m.unit;
    let pad = PAD_UNITS * m.unit;

    let nub = nub_toward(placement.side, bubble, tip, m.unit);

    let Shape {
        outline,
        body,
        wedge,
    } = bubble_shape(bubble, radius, Some(&nub));
    let shown = Color32::from_rgba_unmultiplied(
        fill.r(),
        fill.g(),
        fill.b(),
        (ink.opacity * 255.0).round() as u8,
    );

    // The soft shadow: rings stepping outward, each stroked on the outside
    // only, and pushed a little further down than up.
    let normals = outward_normals(&outline);
    let fall = SHADOW_FALL_UNITS * m.unit;
    for i in 0..SHADOW_RINGS {
        let ring = shadow_ring(&outline, &normals, m.unit, i, fall);
        let alpha = SHADOW_ALPHA[i];
        painter.add(egui::epaint::PathShape::closed_line(
            ring,
            Stroke::new(1.0, ink.ink.gamma_multiply(alpha)),
        ));
    }

    // The fill, in two convex pieces that share only the wedge's base: the
    // body fanned from its centre, and the wedge fanned from its first corner.
    // (A leaning wedge is not star-shaped about the body's centre, so one fan
    // over the whole outline would paint parts twice.)
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(bubble.center(), shown);
    for &p in &body {
        mesh.colored_vertex(p, shown);
    }
    let n = body.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    if wedge.len() >= 3 {
        let first = mesh.vertices.len() as u32;
        for &p in &wedge {
            mesh.colored_vertex(p, shown);
        }
        for i in 1..wedge.len() as u32 - 1 {
            mesh.add_triangle(first, first + i, first + i + 1);
        }
    }
    painter.add(egui::Shape::mesh(mesh));

    // The outline: a soft, darker shade of the fill, not near-black.
    painter.add(egui::epaint::PathShape::closed_line(
        outline,
        Stroke::new(1.0, fill.lerp_to_gamma(ink.ink, 0.5)),
    ));

    // The sentence, then the diagram in its fixed box.
    painter.galley(bubble.min + egui::vec2(pad, pad), m.text.clone(), ink.text);
    if m.diagram.x > 0.0 && m.diagram.y > 0.0 {
        let top = bubble.top() + pad + m.text.size().y + GAP_UNITS * m.unit;
        let box_rect = Rect::from_min_size(Pos2::new(bubble.left() + pad, top), m.diagram);
        paint_diagram(&painter.with_clip_rect(box_rect), box_rect, ink, clock)
    } else {
        Motion::Still
    }
}

/// A bubble's edge that faces its row, with coordinates measured from it: `d`
/// is the distance out from the edge toward the row, `u` the position along
/// the edge. (A bubble below its row has its wedge on its top edge, pointing
/// up; one above its row, on its bottom edge, pointing down.)
#[derive(Clone, Copy)]
struct Facing {
    side: Side,
    body: Rect,
}

impl Facing {
    fn to_local(self, p: Pos2) -> (f32, f32) {
        match self.side {
            Side::Right => (self.body.left() - p.x, p.y),
            Side::Left => (p.x - self.body.right(), p.y),
            Side::Below => (self.body.top() - p.y, p.x),
            Side::Above => (p.y - self.body.bottom(), p.x),
        }
    }

    fn from_local(self, d: f32, u: f32) -> Pos2 {
        match self.side {
            Side::Right => Pos2::new(self.body.left() - d, u),
            Side::Left => Pos2::new(self.body.right() + d, u),
            Side::Below => Pos2::new(u, self.body.top() - d),
            Side::Above => Pos2::new(u, self.body.bottom() + d),
        }
    }

    /// The facing edge's extent along `u`.
    fn span(self) -> (f32, f32) {
        match self.side {
            Side::Right | Side::Left => (self.body.top(), self.body.bottom()),
            Side::Below | Side::Above => (self.body.left(), self.body.right()),
        }
    }

    /// The row's edge nearest the bubble: its distance `d`, and its extent
    /// along `u`.
    fn row_edge(self, row: Rect) -> (f32, f32, f32) {
        match self.side {
            Side::Right => (self.body.left() - row.right(), row.top(), row.bottom()),
            Side::Left => (row.left() - self.body.right(), row.top(), row.bottom()),
            Side::Below => (self.body.top() - row.bottom(), row.left(), row.right()),
            Side::Above => (row.top() - self.body.bottom(), row.left(), row.right()),
        }
    }

    /// Which way the wedge's base runs: the outline is clockwise, so the left
    /// edge runs up (its base starts at the lower corner), the right edge
    /// down, the top edge right, the bottom edge left. `start` is at
    /// `u + sign * half`.
    fn start_sign(self) -> f32 {
        match self.side {
            Side::Right | Side::Above => 1.0,
            Side::Left | Side::Below => -1.0,
        }
    }
}

/// The wedge's measures for text height `unit`.
struct NubSize {
    /// Half the base's width.
    half: f32,
    /// How far from a corner along the edge the base's centre stays.
    edge_reach: f32,
    round: f32,
    min: f32,
    max: f32,
}

fn nub_size(unit: f32) -> NubSize {
    let half = NUB_BASE_UNITS * unit / 2.0;
    NubSize {
        half,
        edge_reach: half + RADIUS_UNITS * unit,
        round: NUB_ROUND_UNITS * unit,
        min: MIN_REACH_UNITS * unit,
        max: MAX_REACH_UNITS * unit,
    }
}

/// The farthest a wedge of `length` and base half-width `half` may lean (the
/// tip's offset beyond where its base's centre can slide to) before its tip
/// is sharper than [`MIN_APEX_DEGREES`].
fn lean_limit(length: f32, half: f32) -> f32 {
    let least = MIN_APEX_DEGREES.to_radians();
    let apex = |o: f32| ((o + half) / length).atan() - ((o - half) / length).atan();
    if apex(0.0) < least {
        return 0.0;
    }
    // The tip's angle only narrows as the lean grows.
    let (mut lo, mut hi) = (0.0_f32, (length + half) * 100.0);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if apex(mid) >= least {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// A tip as `(d, u)` brought inside what a wedge of text height `unit` can
/// reach, with the centre of the base that goes with it. A tip already inside
/// comes back unchanged.
fn reachable(face: Facing, tip: Pos2, unit: f32) -> (f32, f32, f32) {
    let n = nub_size(unit);
    let (d, u) = face.to_local(tip);
    let d = d.clamp(n.min, n.max);
    let (lo, hi) = face.span();
    let base = clamp_centre(u, lo, hi, n.edge_reach);
    let lean = lean_limit(d, n.half);
    (d, base + (u - base).clamp(-lean, lean), base)
}

/// The wedge on `body` for a bubble on `side` of its row: its base on the
/// edge that faces the row, its tip at `tip` (brought inside the wedge's
/// reach, which only matters part-way through a glide).
fn nub_toward(side: Side, body: Rect, tip: Pos2, unit: f32) -> Nub {
    let face = Facing { side, body };
    let n = nub_size(unit);
    let (d, u, base) = reachable(face, tip, unit);
    let s = face.start_sign();
    Nub {
        start: face.from_local(0.0, base + s * n.half),
        end: face.from_local(0.0, base - s * n.half),
        tip: face.from_local(d, u),
        round: n.round,
    }
}

/// Where a wedge from `body` would point at `row`, and whether that is within
/// its reach.
struct Aim {
    tip: Pos2,
    within: bool,
}

/// The point on `row`'s edge nearest `body` that the wedge on `side` aims at:
/// where the base would sit if it followed the row's centre, kept to the
/// row's extent, so a row opposite the bubble gets a straight wedge and one
/// beyond its end gets a leaning one.
fn aim(side: Side, body: Rect, row: Rect, unit: f32) -> Aim {
    let face = Facing { side, body };
    let n = nub_size(unit);
    let (d, r0, r1) = face.row_edge(row);
    let (lo, hi) = face.span();
    let (_, centre) = face.to_local(row.center());
    let u = clamp_centre(centre, lo, hi, n.edge_reach).clamp(r0, r1);
    let tip = face.from_local(d, u);
    let (d2, u2, _) = reachable(face, tip, unit);
    Aim {
        tip,
        within: (d2 - d).abs() < 1e-3 && (u2 - u).abs() < 1e-3,
    }
}

/// Whether a body kept as it is (`body`, at its old corner but the new
/// content's size) still serves `row` inside `window`, and if so the side its
/// wedge is on (`prefer`, the side it was on, when that still works) and the
/// point the wedge aims at. `None` when the body must move: it would stick out
/// of the window, cover the row, or the row is beyond the wedge's reach.
fn keep(body: Rect, row: Rect, window: Rect, unit: f32, prefer: Side) -> Option<(Side, Pos2)> {
    if !window.shrink(EDGE_MARGIN).contains_rect(body) {
        return None;
    }
    [prefer, Side::Right, Side::Left, Side::Below, Side::Above]
        .into_iter()
        .find_map(|side| {
            let a = aim(side, body, row, unit);
            a.within.then_some((side, a.tip))
        })
}

/// A tip pushed out of `row` if it lies inside it (the glide can sweep a
/// tip across a row whose edge is nearer than the one it left).
fn off_row(side: Side, body: Rect, row: Rect, tip: Pos2) -> Pos2 {
    let face = Facing { side, body };
    let (edge, r0, r1) = face.row_edge(row);
    let (d, u) = face.to_local(tip);
    if d < edge && u > r0 && u < r1 {
        face.from_local(edge, u)
    } else {
        tip
    }
}

/// Which bubble a [`Perch`] belongs to: bubbles on hover and on request are
/// separate, so one cannot take the other's place.
#[derive(Clone, Copy)]
enum Seat {
    Hover,
    Request,
}

fn perch_key(seat: Seat) -> Id {
    Id::unique((
        "spatial_ui_kit_help_bubble_perch",
        matches!(seat, Seat::Request),
    ))
}

/// Where a bubble is, kept between frames so the next row's bubble can stay
/// there: its body, the side its wedge is on, the window and text height it
/// was placed for, the wedge's glide (from `from` to `to`, started at
/// `start`), and when it was last drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Perch {
    body: Rect,
    side: Side,
    window: Rect,
    unit: f32,
    from: Pos2,
    to: Pos2,
    start: f64,
    shown: Shown,
}

impl Perch {
    fn gliding(&self, now: f64) -> bool {
        (self.to - self.from).length() > 0.01 && now - self.start < GLIDE_SECONDS
    }

    /// The wedge's tip at `now`: eased out from `from` to `to`.
    fn tip_at(&self, now: f64, reduced: bool) -> Pos2 {
        if reduced || !self.gliding(now) {
            return self.to;
        }
        let t = ((now - self.start) / GLIDE_SECONDS) as f32;
        self.from + (self.to - self.from) * crate::motion::ease_out_cubic(t)
    }
}

/// Where this frame's bubble goes: its [`Placement`], and the wedge's tip.
struct Stage {
    placement: Placement,
    tip: Pos2,
    /// Whether the wedge is still gliding, so the next frame is wanted.
    gliding: bool,
}

/// Settles where the bubble for `row` goes this frame. If a bubble just
/// showed with the same window and text height, the body stays where it was
/// (at its old top-left corner, whatever the new content's size) as long as
/// [`keep`] allows, and only the wedge's tip glides to the new row; otherwise
/// the body is placed fresh by [`place`] and the tip starts on the row.
fn settle(ctx: &Context, seat: Seat, row: Rect, size: Vec2, unit: f32) -> Stage {
    let window = ctx.content_rect();
    let now = ctx.input(|i| i.time);
    let reduced = motion_reduced(ctx);
    let key = perch_key(seat);
    let kept = ctx
        .data(|d| d.get_temp::<Perch>(key))
        .filter(|p| p.window == window && (p.unit - unit).abs() < 1e-3 && just_shown(ctx, p.shown))
        .and_then(|p| {
            let body = Rect::from_min_size(p.body.min, size);
            keep(body, row, window, unit, p.side).map(|(side, tip)| (p, body, side, tip))
        });
    let (body, side, fits, from, to, start) = if let Some((p, body, side, tip)) = kept {
        let (from, start) = if side != p.side {
            (tip, now)
        } else if (tip - p.to).length() <= 0.01 {
            (p.from, p.start)
        } else if reduced {
            (tip, now)
        } else {
            (p.tip_at(now, false), now)
        };
        (body, side, true, from, tip, start)
    } else {
        let placed = place(row, size, window, NUB_LENGTH_UNITS * unit);
        let tip = aim(placed.side, placed.bubble, row, unit).tip;
        (placed.bubble, placed.side, placed.fits, tip, tip, now)
    };
    let perch = Perch {
        body,
        side,
        window,
        unit,
        from,
        to,
        start,
        shown: shown_now(ctx),
    };
    ctx.data_mut(|d| d.insert_temp(key, perch));
    Stage {
        placement: Placement {
            side,
            bubble: body,
            fits,
        },
        tip: off_row(side, body, row, perch.tip_at(now, reduced)),
        gliding: !reduced && perch.gliding(now),
    }
}

/// A centre along an edge `lo..hi` for a wedge of half-length `edge`: kept
/// clear of the bubble's corners where the edge allows.
fn clamp_centre(centre: f32, lo: f32, hi: f32, edge: f32) -> f32 {
    let (a, b) = (lo + edge, hi - edge);
    if a <= b {
        centre.clamp(a, b)
    } else {
        (lo + hi) / 2.0
    }
}

/// The egui time a hover bubble on `id` opened at: set when it first shows,
/// cleared when the pointer leaves (see the hover path), so each time it opens
/// the bubble starts over.
fn hover_opened_key(id: Id) -> Id {
    id.with("spatial_ui_kit_help_bubble_opened")
}

/// Forgets a hover bubble's opening time, so its next opening starts over.
pub(super) fn forget_hover_opened(ctx: &Context, id: Id) {
    ctx.data_mut(|d| d.remove::<f64>(hover_opened_key(id)));
}

/// Draws a hover bubble for the widget at `row` (see
/// [`super::ResponseTooltipExt::hover_hint_with_animation`]).
pub(super) fn draw_hover(
    ctx: &Context,
    row: Rect,
    id: Id,
    text: &str,
    diagram_units: Vec2,
    paint_diagram: impl FnOnce(&Painter, Rect, &HelpInk, Clock) -> Motion,
) {
    let wait = hover_wait(ctx);
    if wait > 0.0 {
        ctx.request_repaint_after_secs(wait);
        return;
    }
    let now = ctx.input(|i| i.time);
    let shown = shown_now(ctx);
    let key = last_shown_key(ctx);
    ctx.data_mut(|d| d.insert_temp(key, shown));
    let opened = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(hover_opened_key(id), || now));
    let clock = clock_at(ctx, opened);
    let m = measure(ctx, text, diagram_units);
    let stage = settle(ctx, Seat::Hover, row, m.size, m.unit);
    let order = ctx
        .layer_id_at(row.center())
        .map_or(Layer::Floating.order(), popup_order);
    let ink = bubble_ink(&ctx.global_style().visuals, help_bubble_fill(ctx));
    let layer = LayerId::new(order, id.with("spatial_ui_kit_help_bubble"));
    let motion = paint(
        ctx,
        layer,
        &m,
        stage.placement,
        stage.tip,
        &ink,
        help_bubble_fill(ctx),
        clock,
        paint_diagram,
    );
    repaint_for(ctx, motion, clock, stage.gliding);
}

/// Asks for the next frame while the wedge glides, or when an animated
/// diagram is drawn (unless motion is reduced). A still bubble at rest asks
/// for nothing, so it costs nothing extra.
fn repaint_for(ctx: &Context, motion: Motion, clock: Clock, gliding: bool) {
    if gliding || (motion == Motion::Animated && !clock.reduced) {
        ctx.request_repaint();
    }
}

/// An open on-request bubble: what it explains, and where its row was.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Open {
    key: Id,
    anchor: Rect,
    /// The egui time it opened at: its animation starts from here.
    opened: f64,
}

/// Opens the on-request bubble `key` beside `anchor` (the row it explains,
/// such as a "Please explain" menu row). It stays open until a click outside
/// both it and the row, or Esc, and [`show_help_bubble`] draws it each frame.
/// Opening one bubble closes another.
pub fn request_help_bubble(ctx: &Context, key: Id, anchor: Rect) {
    let opened = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        d.insert_temp(
            open_key(),
            Some(Open {
                key,
                anchor,
                opened,
            }),
        )
    });
}

/// Closes the open on-request bubble, if any.
pub fn close_help_bubble(ctx: &Context) {
    ctx.data_mut(|d| {
        d.insert_temp::<Option<Open>>(open_key(), None);
        d.remove::<Perch>(perch_key(Seat::Request));
    });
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
    show_help_bubble_animated(ctx, key, text, diagram_units, move |p, r, i, _| {
        paint_diagram(p, r, i);
        Motion::Still
    })
}

/// [`show_help_bubble`] for a diagram that may animate: the paint closure is
/// given the [`Clock`] (seconds since the bubble opened, and whether motion is
/// reduced) and says whether it is [`Motion::Animated`]. While the bubble is
/// open and the diagram animates (and motion is not reduced), the bubble asks
/// for a repaint each frame; it asks for nothing otherwise.
pub fn show_help_bubble_animated(
    ctx: &Context,
    key: Id,
    text: &str,
    diagram_units: Vec2,
    paint_diagram: impl FnOnce(&Painter, Rect, &HelpInk, Clock) -> Motion,
) -> Option<Placement> {
    let open = ctx
        .data(|d| d.get_temp::<Option<Open>>(open_key()))
        .flatten()
        .filter(|o| o.key == key)?;
    let m = measure(ctx, text, diagram_units);
    let stage = settle(ctx, Seat::Request, open.anchor, m.size, m.unit);
    let placement = stage.placement;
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
    let clock = clock_at(ctx, open.opened);
    let motion = paint(
        ctx,
        layer,
        &m,
        placement,
        stage.tip,
        &ink,
        help_bubble_fill(ctx),
        clock,
        paint_diagram,
    );
    repaint_for(ctx, motion, clock, stage.gliding);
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

    /// On every side, the wedge's tip reaches the row: it lies `NUB_LENGTH`
    /// from the bubble toward the row, and inside the row's span. (A bubble
    /// below its row has its wedge on the top edge, pointing up.)
    #[test]
    fn the_wedge_points_back_at_its_row_on_every_side() {
        let unit = 14.0;
        let bubble = Rect::from_min_size(Pos2::new(200.0, 120.0), Vec2::new(300.0, 100.0));
        let gap = NUB_LENGTH_UNITS * unit;
        let cases = [
            (
                Side::Right,
                Rect::from_min_size(
                    Pos2::new(200.0 - gap - 100.0, 135.0),
                    Vec2::new(100.0, 20.0),
                ),
                Vec2::new(-1.0, 0.0),
            ),
            (
                Side::Left,
                Rect::from_min_size(Pos2::new(500.0 + gap, 135.0), Vec2::new(20.0, 20.0)),
                Vec2::new(1.0, 0.0),
            ),
            (
                Side::Below,
                Rect::from_min_size(Pos2::new(300.0, 120.0 - gap - 20.0), Vec2::new(40.0, 20.0)),
                Vec2::new(0.0, -1.0),
            ),
            (
                Side::Above,
                Rect::from_min_size(Pos2::new(300.0, 220.0 + gap), Vec2::new(40.0, 20.0)),
                Vec2::new(0.0, 1.0),
            ),
        ];
        for (side, row, outward) in cases {
            let aimed = aim(side, bubble, row, unit);
            assert!(aimed.within, "{side:?} is within reach");
            let nub = nub_toward(side, bubble, aimed.tip, unit);
            // The visible tip: the wedge's point farthest toward the row,
            // measured from the base line along the outward direction.
            let base_mid = nub.start + (nub.end - nub.start) * 0.5;
            let reach = nub_outline(&nub)
                .into_iter()
                .map(|p| (p - base_mid).dot(outward))
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(
                (reach - gap).abs() < 0.5,
                "{side:?} reach {reach} vs gap {gap}"
            );
            // And it ends on the row's edge.
            assert!(
                row.expand(0.5).contains(nub.tip),
                "{side:?}: tip {:?} on {row:?}",
                nub.tip
            );
            // The wedge is on the bubble's edge that faces the row.
            let edge_point = base_mid;
            match side {
                Side::Below => assert!((edge_point.y - bubble.top()).abs() < 1e-3),
                Side::Above => assert!((edge_point.y - bubble.bottom()).abs() < 1e-3),
                Side::Right => assert!((edge_point.x - bubble.left()).abs() < 1e-3),
                Side::Left => assert!((edge_point.x - bubble.right()).abs() < 1e-3),
            }
            // And the row sits on that side of the bubble.
            let toward_row = (row.center() - bubble.center()).dot(outward) > 0.0;
            assert!(toward_row, "{side:?}: the row lies on the wedge's side");
        }
    }

    /// One frame at `time`; returns how soon egui asked to repaint (zero for
    /// a request for the next frame, the maximum for none).
    fn frame_out(
        ctx: &Context,
        time: f64,
        events: Vec<Event>,
        body: impl FnMut(&mut egui::Ui),
    ) -> std::time::Duration {
        frame_in(ctx, time, window(), events, body)
    }

    /// [`frame_out`] in a window of the given size.
    fn frame_in(
        ctx: &Context,
        time: f64,
        screen: Rect,
        events: Vec<Event>,
        body: impl FnMut(&mut egui::Ui),
    ) -> std::time::Duration {
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                events,
                screen_rect: Some(screen),
                ..Default::default()
            },
            body,
        );
        let delay = out
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|v| v.repaint_delay)
            .unwrap_or(std::time::Duration::MAX);
        out.textures_delta.clear();
        delay
    }

    /// A context past egui's first frames (which ask for repaints of their own).
    fn warmed_up() -> Context {
        let ctx = Context::default();
        ctx.set_pixels_per_point(1.0);
        frame_out(&ctx, 0.0, Vec::new(), |_| {});
        frame_out(&ctx, 0.05, Vec::new(), |_| {});
        ctx
    }

    fn open_row() -> Rect {
        Rect::from_min_size(Pos2::new(200.0, 40.0), Vec2::new(90.0, 20.0))
    }

    /// An animated diagram asks for the next frame while its bubble is open; a
    /// still one asks for nothing (so it costs nothing extra); a closed bubble
    /// draws nothing and asks for nothing. Each case runs in its own context,
    /// so one frame's request cannot leak into the next.
    #[test]
    fn an_animated_diagram_repaints_only_while_its_bubble_is_open() {
        use std::time::Duration;
        let animated = |_: &egui::Painter, _: Rect, _: &HelpInk, _: Clock| Motion::Animated;
        let still = |_: &egui::Painter, _: Rect, _: &HelpInk, _: Clock| Motion::Still;
        let open_and_draw = |paint: fn(&egui::Painter, Rect, &HelpInk, Clock) -> Motion| {
            let key = Id::unique("anim_repaint");
            let ctx = warmed_up();
            let mut first = true;
            frame_out(&ctx, 1.0, Vec::new(), |ui| {
                if first {
                    request_help_bubble(ui.ctx(), key, open_row());
                    first = false;
                }
                show_help_bubble_animated(ui.ctx(), key, "Moves.", Vec2::new(4.0, 3.0), paint);
            })
        };
        assert_eq!(
            open_and_draw(animated),
            Duration::ZERO,
            "an animated open bubble asks for the next frame"
        );
        assert_eq!(
            open_and_draw(still),
            Duration::MAX,
            "a still diagram asks for nothing"
        );
        // Closed: nothing is drawn, so nothing repaints.
        let key = Id::unique("anim_closed");
        let ctx = warmed_up();
        let closed = frame_out(&ctx, 1.0, Vec::new(), |ui| {
            show_help_bubble_animated(ui.ctx(), key, "Gone.", Vec2::new(4.0, 3.0), animated);
        });
        assert_eq!(closed, Duration::MAX, "a closed bubble does not repaint");
    }

    /// The clock counts from when the bubble opened, and starts over when it
    /// opens again.
    #[test]
    fn the_animation_starts_over_each_time_the_bubble_opens() {
        let key = Id::unique("anim_clock");
        let ctx = warmed_up();
        let seen = Cell::new(-1.0_f32);
        let paint = |_: &egui::Painter, _: Rect, _: &HelpInk, c: Clock| {
            seen.set(c.seconds);
            Motion::Animated
        };
        let mut first = true;
        frame_out(&ctx, 10.0, Vec::new(), |ui| {
            if first {
                request_help_bubble(ui.ctx(), key, open_row());
                first = false;
            }
            show_help_bubble_animated(ui.ctx(), key, "x", Vec2::new(4.0, 3.0), paint);
        });
        assert!(seen.get().abs() < 1e-3, "starts at zero: {}", seen.get());
        frame_out(&ctx, 11.5, Vec::new(), |ui| {
            show_help_bubble_animated(ui.ctx(), key, "x", Vec2::new(4.0, 3.0), paint);
        });
        assert!(
            (seen.get() - 1.5).abs() < 1e-3,
            "counts from opening: {}",
            seen.get()
        );
        close_help_bubble(&ctx);
        let mut again = true;
        frame_out(&ctx, 20.0, Vec::new(), |ui| {
            if again {
                request_help_bubble(ui.ctx(), key, open_row());
                again = false;
            }
            show_help_bubble_animated(ui.ctx(), key, "x", Vec2::new(4.0, 3.0), paint);
        });
        assert!(
            seen.get().abs() < 1e-3,
            "reopening starts over: {}",
            seen.get()
        );
    }

    /// With the app's reduce-motion setting on, or egui's animations off, the
    /// diagram is told to draw its still frame, and the bubble does not repaint
    /// for an animated diagram.
    #[test]
    fn reduced_motion_gives_a_still_frame_and_no_repaints() {
        use std::time::Duration;
        let cases = [
            ("reduce-motion setting", true, true),
            ("animations off", false, false),
        ];
        for (name, reduce, animations_on) in cases {
            let key = Id::unique("anim_reduced");
            let ctx = warmed_up();
            crate::motion::set_reduce_motion(&ctx, reduce);
            if !animations_on {
                ctx.global_style_mut(|s| s.animation_time = 0.0);
            }
            let reduced_seen = Cell::new(false);
            let mut first = true;
            let delay = frame_out(&ctx, 1.0, Vec::new(), |ui| {
                if first {
                    request_help_bubble(ui.ctx(), key, open_row());
                    first = false;
                }
                show_help_bubble_animated(
                    ui.ctx(),
                    key,
                    "Moves.",
                    Vec2::new(4.0, 3.0),
                    |_, _, _, c: Clock| {
                        reduced_seen.set(c.reduced);
                        Motion::Animated
                    },
                );
            });
            assert!(
                reduced_seen.get(),
                "{name}: the diagram is told motion is reduced"
            );
            assert_eq!(
                delay,
                Duration::MAX,
                "{name}: no repaint for an animated diagram"
            );
        }
        // With motion on, the diagram is not reduced.
        let key = Id::unique("anim_full");
        let ctx = warmed_up();
        let reduced_seen = Cell::new(true);
        let mut first = true;
        frame_out(&ctx, 1.0, Vec::new(), |ui| {
            if first {
                request_help_bubble(ui.ctx(), key, open_row());
                first = false;
            }
            show_help_bubble_animated(
                ui.ctx(),
                key,
                "x",
                Vec2::new(4.0, 3.0),
                |_, _, _, c: Clock| {
                    reduced_seen.set(c.reduced);
                    Motion::Still
                },
            );
        });
        assert!(!reduced_seen.get());
    }

    /// A hover bubble's animation starts when it shows, and starts over when
    /// the pointer leaves and comes back.
    #[test]
    fn a_hover_animation_starts_when_shown_and_again_on_return() {
        let ctx = warmed_up();
        set_help_bubbles(&ctx, true);
        let delay = ctx.global_style().interaction.tooltip_delay as f64;
        let seen = Cell::new(-1.0_f32);
        let at = Pos2::new(140.0, 112.0);
        let away = Pos2::new(390.0, 290.0);
        let run = |time: f64, events: Vec<Event>| {
            frame_out(&ctx, time, events, |ui| {
                let rect = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(80.0, 24.0));
                ui.put(rect, egui::Button::new("Lines"))
                    .hover_hint_with_animation(
                        "Draws a line.",
                        Vec2::new(4.0, 3.0),
                        |_, _, _, c: Clock| {
                            seen.set(c.seconds);
                            Motion::Animated
                        },
                    );
            });
        };
        run(1.0, vec![Event::PointerMoved(at)]);
        // Shown once the plain hint's delay has passed; the clock starts then.
        let shown = 1.0 + delay + 0.1;
        run(shown, Vec::new());
        run(shown + 0.5, Vec::new());
        assert!(
            (seen.get() - 0.5).abs() < 1e-3,
            "counts from when it showed: {}",
            seen.get()
        );
        // Leaving closes it; coming back starts it over.
        run(shown + 1.0, vec![Event::PointerMoved(away)]);
        let back = shown + 2.0;
        run(back, vec![Event::PointerMoved(at)]);
        let showing_again = back + delay + 0.1;
        run(showing_again, Vec::new());
        run(showing_again + 0.2, Vec::new());
        assert!(
            (seen.get() - 0.2).abs() < 1e-3,
            "starts over on return: {}",
            seen.get()
        );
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

    /// The wedge's base is 1.6 text heights across and its visible length is
    /// 1.1: wider at the base than long, reaching exactly `length` from the
    /// bubble with a round tip.
    #[test]
    fn the_wedge_is_wider_at_its_base_than_long_with_a_round_tip() {
        let unit = 14.0;
        let (start, end) = (
            Pos2::new(100.0, 100.0 - 0.8 * unit),
            Pos2::new(100.0, 100.0 + 0.8 * unit),
        );
        let nub = Nub {
            start,
            end,
            tip: Pos2::new(100.0 - 1.1 * unit, 100.0),
            round: 0.15 * unit,
        };
        let pts = nub_outline(&nub);
        let tip_x = pts.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
        assert!(
            (100.0 - tip_x - 1.1 * unit).abs() < 0.05,
            "visible tip at {tip_x}"
        );
        assert!(
            pts.iter().all(|p| p.x <= 100.0 + 1e-3),
            "outside the bubble only"
        );
        assert!(((end - start).length() - 1.6 * unit).abs() < 1e-3);
        // Straight sides: the points nearest each base corner lie on a line through the corner.
        let first = pts[1];
        let along_side = (first - start).normalized();
        assert!(
            along_side.x < 0.0,
            "the side leaves the base toward the row"
        );
    }

    /// The outline of a bubble with its wedge is one closed shape: it holds the
    /// wedge's base corners and stays clockwise.
    #[test]
    fn the_bubble_and_wedge_are_one_outline_with_the_base_on_the_edge() {
        let bubble = Rect::from_min_size(Pos2::new(200.0, 100.0), Vec2::new(300.0, 120.0));
        let nub = Nub {
            start: Pos2::new(200.0, 130.0),
            end: Pos2::new(200.0, 152.0),
            tip: Pos2::new(185.0, 141.0),
            round: 2.0,
        };
        let pts = bubble_outline(bubble, 8.0, Some(&nub));
        assert!(pts.contains(&nub.start) && pts.contains(&nub.end));
        // Clockwise on screen: the signed area is positive in screen space.
        let area: f32 = pts
            .iter()
            .zip(pts.iter().cycle().skip(1))
            .map(|(a, b)| a.x * b.y - b.x * a.y)
            .sum();
        assert!(area > 0.0, "clockwise on screen: {area}");
    }

    /// The shadow rings start at the bubble's edge (no gap) and lie outside
    /// it, and their fall shows below the bubble, not above.
    #[test]
    fn the_shadow_starts_at_the_edge_and_falls_below() {
        let bubble = Rect::from_min_size(Pos2::new(50.0, 50.0), Vec2::new(200.0, 80.0));
        let outline = bubble_outline(bubble, 8.0, None);
        let normals = outward_normals(&outline);
        let unit = 14.0;
        let fall = SHADOW_FALL_UNITS * unit;
        let gap = |ring: &[Pos2]| {
            ring.iter()
                .zip(&outline)
                .zip(&normals)
                .map(|((q, p), n)| (*q - *p).dot(*n))
                .fold(f32::INFINITY, f32::min)
        };
        let first = shadow_ring(&outline, &normals, unit, 0, fall);
        assert!(
            gap(&first) < 1.0,
            "the first ring starts at the edge: {}",
            gap(&first)
        );
        for i in 0..SHADOW_RINGS {
            let ring = shadow_ring(&outline, &normals, unit, i, fall);
            for ((q, p), n) in ring.iter().zip(&outline).zip(&normals) {
                assert!((*q - *p).dot(*n) >= 0.5 - 1e-3, "{q:?} not outside {p:?}");
            }
        }
        let last = shadow_ring(&outline, &normals, unit, SHADOW_RINGS - 1, fall);
        let below = last
            .iter()
            .map(|q| q.y - bubble.bottom())
            .fold(f32::NEG_INFINITY, f32::max);
        let above = last
            .iter()
            .map(|q| bubble.top() - q.y)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(below > above, "falls below: below {below} above {above}");
    }

    #[test]
    fn the_fill_is_onionskin_at_86_percent_by_default() {
        let ctx = Context::default();
        assert_eq!(help_bubble_fill(&ctx), ONIONSKIN);
        assert!((FILL_OPACITY - 0.86).abs() < f32::EPSILON);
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

    // ---- The body stays put and the wedge glides (SDB TASK-842) ----

    fn row_at(y: f32) -> Rect {
        Rect::from_min_size(Pos2::new(20.0, y), Vec2::new(80.0, 22.0))
    }

    const LINE: &str = "Draws a line.";

    /// One frame with a help-bubble button per row; returns the repaint delay.
    fn show_rows(
        ctx: &Context,
        time: f64,
        events: Vec<Event>,
        rows: &[(Rect, &str)],
    ) -> std::time::Duration {
        frame_out(ctx, time, events, |ui| {
            for &(rect, text) in rows {
                ui.put(rect, egui::Button::new("Row"))
                    .hover_hint_with_diagram(text, Vec2::new(4.0, 3.0), |_, _, _| {});
            }
        })
    }

    fn hover_perch(ctx: &Context) -> Option<Perch> {
        ctx.data(|d| d.get_temp::<Perch>(perch_key(Seat::Hover)))
    }

    /// A context with bubbles on and the bubble open on row `i`, settled; and
    /// the time to carry on from.
    fn open_on(rows: &[(Rect, &str)], i: usize) -> (Context, f64) {
        let ctx = warmed_up();
        set_help_bubbles(&ctx, true);
        let delay = f64::from(ctx.global_style().interaction.tooltip_delay);
        show_rows(
            &ctx,
            1.0,
            vec![Event::PointerMoved(rows[i].0.center())],
            rows,
        );
        show_rows(&ctx, 1.0 + delay + 0.1, Vec::new(), rows);
        show_rows(&ctx, 1.0 + delay + 0.2, Vec::new(), rows);
        (ctx, 1.0 + delay + 0.5)
    }

    /// The outline of what is drawn for `perch` at `now`: body and wedge.
    fn drawn_outline(p: &Perch, row: Rect, now: f64, reduced: bool) -> Vec<Pos2> {
        let tip = off_row(p.side, p.body, row, p.tip_at(now, reduced));
        let nub = nub_toward(p.side, p.body, tip, p.unit);
        bubble_outline(p.body, RADIUS_UNITS * p.unit, Some(&nub))
    }

    /// Whether two segments properly cross (not merely touch or run along
    /// each other).
    fn crosses(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> bool {
        let o = |p: Pos2, q: Pos2, r: Pos2| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
        o(c, d, a) * o(c, d, b) < 0.0 && o(a, b, c) * o(a, b, d) < 0.0
    }

    fn assert_simple(pts: &[Pos2], what: &str) {
        let n = pts.len();
        for i in 0..n {
            for j in i + 2..n {
                if i == 0 && j == n - 1 {
                    continue;
                }
                assert!(
                    !crosses(pts[i], pts[(i + 1) % n], pts[j], pts[(j + 1) % n]),
                    "{what}: edge {i} crosses edge {j}"
                );
            }
        }
    }

    fn inside_row(pts: &[Pos2], row: Rect) -> bool {
        pts.iter().any(|p| row.shrink(0.5).contains(*p))
    }

    /// Going from one row to the next, the body's rectangle is the same on
    /// every frame, the wedge glides from the old row to the new, and ends
    /// with its tip on the new row. Neither the body nor the wedge covers the
    /// row it explains at any frame, and the outline never crosses itself.
    #[test]
    fn the_body_stays_still_and_the_wedge_glides_to_the_new_row() {
        let rows = [(row_at(100.0), LINE), (row_at(150.0), LINE)];
        let (ctx, t) = open_on(&rows, 0);
        let rest = hover_perch(&ctx).expect("open on the first row");
        assert!(rows[0].0.expand(0.5).contains(rest.to), "starts on row 0");

        let mut tips = Vec::new();
        let move_to = vec![Event::PointerMoved(rows[1].0.center())];
        for k in 0..20 {
            let now = t + 0.016 * k as f64;
            let events = if k == 0 { move_to.clone() } else { Vec::new() };
            show_rows(&ctx, now, events, &rows);
            let p = hover_perch(&ctx).expect("still open");
            assert_eq!(p.body, rest.body, "frame {k}: the body did not move");
            let row = if p.to == rest.to {
                rows[0].0
            } else {
                rows[1].0
            };
            let outline = drawn_outline(&p, row, now, false);
            assert_simple(&outline, &format!("frame {k}"));
            assert!(!inside_row(&outline, row), "frame {k}: covers its row");
            tips.push(off_row(p.side, p.body, row, p.tip_at(now, false)));
        }
        let end = hover_perch(&ctx).unwrap();
        assert!(
            rows[1].0.expand(0.5).contains(end.to),
            "ends on row 1: {:?}",
            end.to
        );
        assert_ne!(end.to, rest.to, "the point moved");
        assert!(!end.gliding(t + 0.4), "arrived");
        assert_eq!(*tips.last().unwrap(), end.to, "the last frame is arrived");
        // It started where it was and moved only toward the new row, easing.
        assert!(
            (tips[0] - rest.to).length() < 0.5,
            "first frame at the old tip"
        );
        assert!(tips.windows(2).all(|w| w[1].y >= w[0].y - 1e-3), "one way");
        assert!(
            tips.iter()
                .any(|p| p.y > rest.to.y + 1.0 && p.y < end.to.y - 1.0),
            "mid-stretch frames lie between the two rows"
        );
        // The first steps are the biggest (eased out).
        let first = tips[2].y - tips[1].y;
        let last = tips[9].y - tips[8].y;
        assert!(first > last, "eases out: {first} then {last}");
    }

    /// Different sentences give different sizes, but the body keeps its
    /// top-left corner, so the text starts where it did.
    #[test]
    fn a_longer_sentence_keeps_the_text_where_it_started() {
        let long = "Draws a line between two points.";
        let rows = [(row_at(100.0), LINE), (row_at(150.0), long)];
        let (ctx, t) = open_on(&rows, 0);
        let rest = hover_perch(&ctx).unwrap();
        show_rows(
            &ctx,
            t,
            vec![Event::PointerMoved(rows[1].0.center())],
            &rows,
        );
        show_rows(&ctx, t + 0.016, Vec::new(), &rows);
        let p = hover_perch(&ctx).unwrap();
        assert_eq!(
            p.body.min, rest.body.min,
            "the text starts in the same place"
        );
        assert_ne!(
            p.body.size(),
            rest.body.size(),
            "the body fits its sentence"
        );
        assert!(rows[1].0.expand(0.5).contains(p.to));
    }

    /// A row too far for the wedge to reach makes the body move; it is then
    /// placed beside that row, the wedge starts on it, and nothing glides.
    #[test]
    fn the_body_moves_when_the_row_is_out_of_reach() {
        let rows = [(row_at(100.0), LINE), (row_at(235.0), LINE)];
        let (ctx, t) = open_on(&rows, 0);
        let rest = hover_perch(&ctx).unwrap();
        show_rows(
            &ctx,
            t,
            vec![Event::PointerMoved(rows[1].0.center())],
            &rows,
        );
        let p = hover_perch(&ctx).unwrap();
        assert_ne!(p.body, rest.body, "the body moved");
        assert!(!p.body.intersects(rows[1].0), "and does not cover the row");
        assert!(!p.gliding(t), "the wedge starts on the new row");
        assert!(rows[1].0.expand(0.5).contains(p.to));
    }

    /// Changing the window re-places the body.
    #[test]
    fn the_body_moves_when_the_window_changes() {
        let rows = [(row_at(100.0), LINE), (row_at(150.0), LINE)];
        let (ctx, t) = open_on(&rows, 0);
        let rest = hover_perch(&ctx).unwrap();
        let narrow = Rect::from_min_size(Pos2::ZERO, Vec2::new(190.0, 300.0));
        frame_in(&ctx, t, narrow, Vec::new(), |ui| {
            for &(rect, text) in &rows {
                ui.put(rect, egui::Button::new("Row"))
                    .hover_hint_with_diagram(text, Vec2::new(4.0, 3.0), |_, _, _| {});
            }
        });
        let p = hover_perch(&ctx).unwrap();
        assert_eq!(p.window, narrow);
        assert_ne!(p.body, rest.body, "the old place no longer fits");
        assert!(!p.gliding(t));
    }

    /// When the app's motion is reduced the wedge is on the new row at once,
    /// and the bubble asks for nothing more.
    #[test]
    fn reduced_motion_moves_the_wedge_at_once() {
        let rows = [(row_at(100.0), LINE), (row_at(150.0), LINE)];
        let (ctx, t) = open_on(&rows, 0);
        crate::motion::set_reduce_motion(&ctx, true);
        let rest = hover_perch(&ctx).unwrap();
        show_rows(
            &ctx,
            t,
            vec![Event::PointerMoved(rows[1].0.center())],
            &rows,
        );
        let p = hover_perch(&ctx).unwrap();
        assert_eq!(p.body, rest.body);
        assert_eq!(p.from, p.to, "no glide");
        assert!(
            rows[1].0.expand(0.5).contains(p.to),
            "on the new row at once"
        );
        assert!(!p.gliding(t));
        for k in 1..3 {
            show_rows(&ctx, t + 0.05 * k as f64, Vec::new(), &rows);
        }
        let quiet = show_rows(&ctx, t + 0.2, Vec::new(), &rows);
        assert_eq!(quiet, std::time::Duration::MAX, "nothing more is asked for");
    }

    /// A bubble at rest asks for no frames; it asks for each next frame only
    /// while the wedge glides.
    #[test]
    fn the_bubble_repaints_only_while_the_wedge_moves() {
        use std::time::Duration;
        let rows = [(row_at(100.0), LINE), (row_at(150.0), LINE)];
        let (ctx, t) = open_on(&rows, 0);
        let rest = show_rows(&ctx, t - 0.1, Vec::new(), &rows);
        assert_eq!(rest, Duration::MAX, "at rest");
        let mut asked = Vec::new();
        for k in 0..20 {
            let now = t + 0.016 * k as f64;
            let events = if k == 0 {
                vec![Event::PointerMoved(rows[1].0.center())]
            } else {
                Vec::new()
            };
            let delay = show_rows(&ctx, now, events, &rows);
            let gliding = hover_perch(&ctx).unwrap().gliding(now);
            asked.push((gliding, delay));
        }
        assert!(asked.iter().any(|a| a.0), "it glided");
        for (k, (gliding, delay)) in asked.iter().enumerate() {
            if *gliding {
                assert_eq!(
                    *delay,
                    Duration::ZERO,
                    "frame {k}: moving asks for the next"
                );
            }
        }
        // Arrived: egui adds one more repaint after the last request, then
        // nothing.
        show_rows(&ctx, t + 0.4, Vec::new(), &rows);
        let after = show_rows(&ctx, t + 0.5, Vec::new(), &rows);
        assert_eq!(after, Duration::MAX, "arrived and still");
    }

    /// The bubble is only painted: a click on the row it explains still lands
    /// on the row.
    #[test]
    fn the_bubble_does_not_block_clicks_on_its_row() {
        let rows = [(row_at(100.0), LINE), (row_at(150.0), LINE)];
        let (ctx, t) = open_on(&rows, 0);
        assert!(hover_perch(&ctx).is_some(), "the bubble is up");
        let at = rows[0].0.center();
        let click = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut clicked = false;
        for (k, events) in [vec![click(true)], vec![click(false)]]
            .into_iter()
            .enumerate()
        {
            frame_out(&ctx, t + 0.05 * k as f64, events, |ui| {
                for &(rect, text) in &rows {
                    let r = ui.put(rect, egui::Button::new("Row"));
                    clicked |= r.clicked() && rect == rows[0].0;
                    r.hover_hint_with_diagram(text, Vec2::new(4.0, 3.0), |_, _, _| {});
                }
            });
        }
        assert!(clicked, "the row got its click");
    }

    /// The same holds for a requested bubble: opening it on the next row
    /// keeps the body and glides the wedge.
    #[test]
    fn a_requested_bubble_also_stays_while_the_wedge_glides() {
        let key = Id::unique("explain_glide");
        let (a, b) = (row_at(100.0), row_at(150.0));
        let ctx = warmed_up();
        let show = |time: f64, anchor: Option<Rect>| {
            frame_out(&ctx, time, Vec::new(), |ui| {
                if let Some(anchor) = anchor {
                    request_help_bubble(ui.ctx(), key, anchor);
                }
                show_help_bubble(ui.ctx(), key, LINE, Vec2::new(4.0, 3.0), |_, _, _| {});
            });
            ctx.data(|d| d.get_temp::<Perch>(perch_key(Seat::Request)))
        };
        let rest = show(1.0, Some(a)).expect("open");
        show(1.05, None);
        let p = show(1.1, Some(b)).expect("moved to the next row");
        assert_eq!(p.body, rest.body, "the body stays");
        assert!(p.gliding(1.1), "the wedge glides");
        let end = show(1.4, None).unwrap();
        assert!(b.expand(0.5).contains(end.to), "and ends on the new row");
        close_help_bubble(&ctx);
        assert!(ctx
            .data(|d| d.get_temp::<Perch>(perch_key(Seat::Request)))
            .is_none());
    }

    /// What makes the body move, one at a time.
    #[test]
    fn the_body_moves_only_when_it_must() {
        let unit = 14.0;
        let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0));
        let body = Rect::from_min_size(Pos2::new(200.0, 100.0), Vec2::new(150.0, 90.0));
        let gap = NUB_LENGTH_UNITS * unit;
        let row = Rect::from_min_size(Pos2::new(200.0 - gap - 80.0, 130.0), Vec2::new(80.0, 22.0));
        let kept = |row, window, prefer| keep(body, row, window, unit, prefer);
        // A row beside the body: kept, on the side it was.
        assert_eq!(
            kept(row, window, Side::Right).map(|k| k.0),
            Some(Side::Right)
        );
        // A neighbouring row: kept, and the wedge leans to reach it.
        let next = row.translate(Vec2::new(0.0, 60.0));
        assert!(kept(next, window, Side::Right).is_some(), "a row nearby");
        // The row is under the body: it would be covered.
        let under = Rect::from_min_size(Pos2::new(220.0, 120.0), Vec2::new(80.0, 22.0));
        assert!(kept(under, window, Side::Right).is_none(), "covered");
        // The row is too close for a wedge, or too far for one.
        let touching = row.translate(Vec2::new(gap - 0.5 * MIN_REACH_UNITS * unit, 0.0));
        assert!(kept(touching, window, Side::Right).is_none(), "too close");
        let far_off = row.translate(Vec2::new(-(MAX_REACH_UNITS * unit), 0.0));
        assert!(
            kept(far_off, window, Side::Right).is_none(),
            "too far sideways"
        );
        let far_down = row.translate(Vec2::new(0.0, 200.0));
        assert!(
            kept(far_down, window, Side::Right).is_none(),
            "too far along"
        );
        // The window no longer holds the body.
        let small = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 400.0));
        assert!(
            kept(row, small, Side::Right).is_none(),
            "outside the window"
        );
    }

    /// At long and leaning shapes, on all four sides, the outline never
    /// crosses itself, the wedge stays outside the body, and its tip stays
    /// where the reach limits put it.
    #[test]
    fn the_outline_never_crosses_itself_at_long_and_leaning_shapes() {
        let unit = 14.0;
        let body = Rect::from_min_size(Pos2::new(200.0, 150.0), Vec2::new(300.0, 100.0));
        for side in [Side::Right, Side::Left, Side::Below, Side::Above] {
            let face = Facing { side, body };
            let (lo, hi) = face.span();
            let mut shapes = 0;
            for dk in 0..=12 {
                // Lengths from far too short to far too long.
                let d = unit * (0.0 + 4.0 * dk as f32 / 12.0);
                let mut u = lo - 120.0;
                while u <= hi + 120.0 {
                    let nub = nub_toward(side, body, face.from_local(d, u), unit);
                    let outline = bubble_outline(body, RADIUS_UNITS * unit, Some(&nub));
                    assert_simple(&outline, &format!("{side:?} d {d} u {u}"));
                    let wedge = nub_outline(&nub);
                    assert!(
                        wedge.iter().all(|p| !body.shrink(0.01).contains(*p)),
                        "{side:?} d {d} u {u}: the wedge is outside the body"
                    );
                    let (dt, _) = face.to_local(nub.tip);
                    assert!(
                        dt >= MIN_REACH_UNITS * unit - 1e-3 && dt <= MAX_REACH_UNITS * unit + 1e-3,
                        "{side:?}: length {dt}"
                    );
                    shapes += 1;
                    u += 7.0;
                }
            }
            assert!(shapes > 100, "{side:?}: {shapes} shapes tried");
        }
    }

    /// A leaning wedge at the reach limit keeps a tip no sharper than the
    /// limit, so it never turns into a sliver.
    #[test]
    fn a_leaning_wedge_keeps_its_tip_from_getting_too_sharp() {
        let unit = 14.0;
        let half = NUB_BASE_UNITS * unit / 2.0;
        for length in [MIN_REACH_UNITS, NUB_LENGTH_UNITS, 2.0, MAX_REACH_UNITS].map(|l| l * unit) {
            let lean = lean_limit(length, half);
            let apex = ((lean + half) / length).atan() - ((lean - half) / length).atan();
            assert!(
                apex.to_degrees() >= MIN_APEX_DEGREES - 0.1,
                "length {length}: tip {} degrees",
                apex.to_degrees()
            );
            assert!(lean > 0.0, "length {length} can lean");
        }
        // At rest it is straight and as before: 1.6 wide, 1.1 long.
        assert!(
            lean_limit(NUB_LENGTH_UNITS * unit, half) > unit,
            "room to lean"
        );
    }

    /// The last-shown stamp is per viewport: a bubble drawn in the main window
    /// must not look "just shown" in a second window, whose pass count differs.
    #[test]
    fn the_last_shown_stamp_is_per_viewport() {
        use egui::ViewportId;
        let ctx = Context::default();
        let main = ViewportId::ROOT;
        let picker = ViewportId::from_hash_of("picker_window");
        let raw = |vp: ViewportId| RawInput {
            viewport_id: vp,
            viewports: [(vp, Default::default())].into_iter().collect(),
            time: Some(1.0),
            ..Default::default()
        };
        ctx.run_ui(raw(main), |ui| {
            let key = last_shown_key(ui.ctx());
            ui.ctx().data_mut(|d| d.insert_temp(key, Shown { time: 1.0, pass: 1 }));
        })
        .drop_without_applying_deltas();

        let mut seen_in_picker = true;
        ctx.run_ui(raw(picker), |ui| {
            let key = last_shown_key(ui.ctx());
            seen_in_picker = ui.ctx().data(|d| d.get_temp::<Shown>(key)).is_some();
        })
        .drop_without_applying_deltas();
        assert!(!seen_in_picker, "the main window's bubble stamp must not reach the picker");
    }
}
