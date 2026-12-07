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

/// The clock for a bubble that opened at `opened` (seconds of egui time).
fn clock_at(ctx: &Context, opened: f64) -> Clock {
    let now = ctx.input(|i| i.time);
    let reduced = crate::motion::reduce_motion(ctx) || ctx.global_style().animation_time <= 0.0;
    Clock {
        seconds: (now - opened).max(0.0) as f32,
        reduced,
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

/// The wedge on a bubble: the side of the row it sits on, the two corners of
/// its base on the bubble's edge (`start` first in the outline's clockwise
/// order), the outward direction, and the visible length (up to the row).
struct Nub {
    start: Pos2,
    end: Pos2,
    outward: Vec2,
    length: f32,
    round: f32,
    base_half: f32,
}

/// The wedge's outline from `start` out to its rounded tip and back to `end`:
/// straight sides, tangent to a circle of `round` at the tip. The sides' apex
/// lies past the visible tip by the rounding, so the rounded tip reaches
/// exactly `length` from the bubble.
fn nub_outline(nub: &Nub) -> Vec<Pos2> {
    use std::f32::consts::FRAC_PI_2;
    let across = (nub.end - nub.start).normalized();
    let along = nub.outward;
    let base = nub.start + (nub.end - nub.start) * 0.5;
    let (h, r) = (nub.base_half, nub.round);
    // The apex, where the straight sides meet, sits past the visible tip: the
    // rounded tip reaches `length` from the base line (a short fixed-point solve).
    let mut apex = nub.length + r;
    for _ in 0..32 {
        let sin_a = h / (h * h + apex * apex).sqrt();
        apex = nub.length + r / sin_a - r;
    }
    let sin_a = h / (h * h + apex * apex).sqrt();
    let alpha = sin_a.asin();
    // The circle of the rounded tip, tangent to both sides.
    let centre = base + along * (apex - r / sin_a);
    let sweep = FRAC_PI_2 - alpha;
    const ARC: usize = 8;
    let mut pts = vec![nub.start];
    for k in 0..=ARC {
        let phi = -sweep + 2.0 * sweep * k as f32 / ARC as f32;
        pts.push(centre + (along * phi.cos() + across * phi.sin()) * r);
    }
    pts.push(nub.end);
    pts
}

/// The bubble's outline, clockwise on screen, with its corners rounded by
/// `radius`, and the wedge (if any) spliced into the straight edge it sits on,
/// so the bubble and wedge are one closed shape.
fn bubble_outline(bubble: Rect, radius: f32, nub: Option<&Nub>) -> Vec<Pos2> {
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
            let mut out = Vec::with_capacity(n + 16);
            out.extend_from_slice(&pts[..=i]);
            out.extend(nub_outline(nub));
            out.extend_from_slice(&pts[i + 1..]);
            return out;
        }
    }
    pts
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

/// Draws the bubble for `placement`, beside `row`, in `layer`. The bubble and
/// its wedge are one filled shape (no overlapping fills, so no seams), with a
/// soft darker outline and a soft shadow outside it that falls a little below.
fn paint(
    ctx: &Context,
    layer: LayerId,
    m: &Measured,
    placement: Placement,
    row: Rect,
    ink: &HelpInk,
    fill: Color32,
    clock: Clock,
    paint_diagram: impl FnOnce(&Painter, Rect, &HelpInk, Clock) -> Motion,
) -> Motion {
    let painter = ctx.layer_painter(layer);
    let bubble = placement.bubble;
    let radius = RADIUS_UNITS * m.unit;
    let pad = PAD_UNITS * m.unit;

    let nub = nub_for(placement.side, bubble, row.center(), m.unit);

    let outline = bubble_outline(bubble, radius, Some(&nub));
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

    // The fill: one shape, fanned from the bubble's centre (its outline is
    // star-shaped about that point, so the fan covers it exactly once).
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(bubble.center(), shown);
    for &p in &outline {
        mesh.colored_vertex(p, shown);
    }
    let n = outline.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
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

/// The wedge on `bubble` for a bubble on `side` of its row: its base on the
/// bubble's edge that faces the row, its tip reaching the row's edge.
fn nub_for(side: Side, bubble: Rect, centre: Pos2, unit: f32) -> Nub {
    let base_half = NUB_BASE_UNITS * unit / 2.0;
    let gap = NUB_LENGTH_UNITS * unit;
    let round = NUB_ROUND_UNITS * unit;
    let edge_reach = base_half + RADIUS_UNITS * unit;
    match side {
        Side::Right | Side::Left => {
            let x = if side == Side::Right {
                bubble.left()
            } else {
                bubble.right()
            };
            let y = clamp_centre(centre.y, bubble.top(), bubble.bottom(), edge_reach);
            // Traversal is clockwise: the left edge runs up (so its base starts
            // at the lower corner), the right edge runs down.
            let (start, end) = if side == Side::Right {
                (Pos2::new(x, y + base_half), Pos2::new(x, y - base_half))
            } else {
                (Pos2::new(x, y - base_half), Pos2::new(x, y + base_half))
            };
            let outward = Vec2::new(if side == Side::Right { -1.0 } else { 1.0 }, 0.0);
            Nub {
                start,
                end,
                outward,
                length: gap,
                round,
                base_half,
            }
        }
        Side::Below | Side::Above => {
            // A bubble below its row has its wedge on its top edge, pointing up;
            // one above its row has it on the bottom edge, pointing down.
            let below = side == Side::Below;
            let y = if below { bubble.top() } else { bubble.bottom() };
            let x = clamp_centre(centre.x, bubble.left(), bubble.right(), edge_reach);
            // Clockwise: the top edge runs right (its base starts at the left
            // corner), the bottom edge runs left.
            let (start, end) = if below {
                (Pos2::new(x - base_half, y), Pos2::new(x + base_half, y))
            } else {
                (Pos2::new(x + base_half, y), Pos2::new(x - base_half, y))
            };
            let outward = Vec2::new(0.0, if below { -1.0 } else { 1.0 });
            Nub {
                start,
                end,
                outward,
                length: gap,
                round,
                base_half,
            }
        }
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
    ctx.data_mut(|d| d.insert_temp(last_shown_key(), now));
    let opened = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(hover_opened_key(id), || now));
    let clock = clock_at(ctx, opened);
    let m = measure(ctx, text, diagram_units);
    let placement = place(row, m.size, ctx.content_rect(), NUB_LENGTH_UNITS * m.unit);
    let order = ctx
        .layer_id_at(row.center())
        .map_or(Layer::Floating.order(), popup_order);
    let ink = bubble_ink(&ctx.global_style().visuals, help_bubble_fill(ctx));
    let layer = LayerId::new(order, id.with("spatial_ui_kit_help_bubble"));
    let motion = paint(
        ctx,
        layer,
        &m,
        placement,
        row,
        &ink,
        help_bubble_fill(ctx),
        clock,
        paint_diagram,
    );
    repaint_for(ctx, motion, clock);
}

/// Asks for the next frame when an animated diagram is drawn, unless motion is
/// reduced. Still diagrams ask for nothing, so they cost nothing extra.
fn repaint_for(ctx: &Context, motion: Motion, clock: Clock) {
    if motion == Motion::Animated && !clock.reduced {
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
    let clock = clock_at(ctx, open.opened);
    let motion = paint(
        ctx,
        layer,
        &m,
        placement,
        open.anchor,
        &ink,
        help_bubble_fill(ctx),
        clock,
        paint_diagram,
    );
    repaint_for(ctx, motion, clock);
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
                Rect::from_min_size(Pos2::new(60.0, 135.0), Vec2::new(100.0, 20.0)),
                Vec2::new(-1.0, 0.0),
            ),
            (
                Side::Left,
                Rect::from_min_size(Pos2::new(560.0, 135.0), Vec2::new(20.0, 20.0)),
                Vec2::new(1.0, 0.0),
            ),
            (
                Side::Below,
                Rect::from_min_size(Pos2::new(300.0, 60.0), Vec2::new(40.0, 20.0)),
                Vec2::new(0.0, -1.0),
            ),
            (
                Side::Above,
                Rect::from_min_size(Pos2::new(300.0, 240.0), Vec2::new(40.0, 20.0)),
                Vec2::new(0.0, 1.0),
            ),
        ];
        for (side, row, outward) in cases {
            let nub = nub_for(side, bubble, row.center(), unit);
            assert!(nub.outward == outward, "{side:?} outward {:?}", nub.outward);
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
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                events,
                screen_rect: Some(window()),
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
            outward: Vec2::new(-1.0, 0.0),
            length: 1.1 * unit,
            round: 0.15 * unit,
            base_half: 0.8 * unit,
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
            outward: Vec2::new(-1.0, 0.0),
            length: 15.0,
            round: 2.0,
            base_half: 11.0,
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
}
