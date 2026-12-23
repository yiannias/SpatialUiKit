//! The path strip: a small see-through strip over the drawing that says where
//! you are inside a group, as "Editing  Corner Tower > Corner Building >
//! Upper Floors". Earlier names are buttons that step back out to them; the
//! last name is where you are and does nothing when clicked.
//!
//! Long paths shorten from the middle: the first name and the last stay, the
//! later names before the last stay as far as they fit, and an ellipsis marks
//! what was dropped. A name too long for the strip is cut with an ellipsis.
//! When anything was cut, pointing at the strip shows the whole path.
//!
//! The look is the kit's floating look ([`crate::floating_surface`]) with an
//! accent edge. The strip draws in [`Layer::Floating`] and takes every click
//! over its rectangle, between the names too, so nothing under it is hit. It
//! never moves by itself: its top left is the position the host passes.

use crate::floating_backdrop;
use crate::floating_surface::{self, FloatingColors};
use crate::glyphs::{self, Dir};
use crate::layers::Layer;
use crate::tooltips::ResponseTooltipExt;
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

/// The word that opens the strip, in weak text.
const LABEL: &str = "Editing";
/// The mark that stands in for dropped or cut text.
const ELLIPSIS: &str = "\u{2026}";
/// How names are joined in the hover hint that shows the whole path.
const HINT_SEPARATOR: &str = " > ";
/// The strip's height in points.
const HEIGHT: f32 = 26.0;
/// Space inside the strip on each side of its content.
const PAD_X: f32 = 10.0;
/// Space between "Editing" and the first name.
const LABEL_GAP: f32 = 8.0;
/// Chevron box width, height and the space on each side of it.
const CHEVRON_W: f32 = 6.0;
const CHEVRON_H: f32 = 9.0;
const CHEVRON_GAP: f32 = 6.0;

/// How the strip looks. The colours are optional: `None` takes the matching
/// colour from the app's visuals, so a host sets only what it wants to change.
#[derive(Clone, Debug, PartialEq)]
pub struct PathStripStyle {
    /// The accent edge, as the host's accent. `None`: the visuals' selection
    /// colour.
    pub accent: Option<Color32>,
    /// The last name's colour. `None`: the visuals' strong text colour.
    pub strong: Option<Color32>,
    /// "Editing", the chevrons and earlier names. `None`: the visuals' weak
    /// text colour. Hovering an earlier name lightens it toward `strong`.
    pub weak: Option<Color32>,
    /// The fill before translucency. `None`: the visuals' window fill.
    pub surface: Option<Color32>,
    /// Shadow, hairline and rim. `None`: taken from the visuals.
    pub colors: Option<FloatingColors>,
    /// 0 is solid, 1 is fully see-through (the card translucency curve).
    pub translucency: f32,
    /// The widest the strip may be, in points. Infinity means no limit.
    pub max_width: f32,
    /// The font for every name and for "Editing".
    pub font: FontId,
    /// Ask for the blur behind the strip (see [`floating_backdrop::request`]).
    pub backdrop: bool,
}

impl Default for PathStripStyle {
    fn default() -> Self {
        Self {
            accent: None,
            strong: None,
            weak: None,
            surface: None,
            colors: None,
            translucency: 0.15,
            max_width: f32::INFINITY,
            font: FontId::proportional(13.0),
            backdrop: true,
        }
    }
}

/// What the strip reports after a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathStripResponse {
    /// The index of the earlier name clicked this frame, so the app can step
    /// out to that level. `None` when nothing was clicked.
    pub clicked: Option<usize>,
    /// The strip's rectangle this frame.
    pub rect: Rect,
}

/// Draws the strip at `pos` (its top left, every frame) listing `names`, from
/// the outermost to the innermost. Empty `names` draws nothing.
///
/// `id_salt` keeps this strip's widgets apart from any other strip's.
pub fn show(
    ctx: &egui::Context,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    pos: Pos2,
    names: &[&str],
    style: &PathStripStyle,
) -> PathStripResponse {
    show_on_layer(ctx, id_salt, pos, names, style, Layer::Floating)
}

/// [`show`], drawn in `layer` instead of [`Layer::Floating`], for a host whose
/// strip must sit above or below the usual floating furniture.
pub fn show_on_layer(
    ctx: &egui::Context,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    pos: Pos2,
    names: &[&str],
    style: &PathStripStyle,
    layer: Layer,
) -> PathStripResponse {
    show_detailed_on_layer(ctx, id_salt, pos, names, style, layer).0
}

/// [`show`], also returning each name's rectangle by index (for the tests,
/// which read the name rectangles).
#[cfg(test)]
pub(crate) fn show_detailed(
    ctx: &egui::Context,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    pos: Pos2,
    names: &[&str],
    style: &PathStripStyle,
) -> (PathStripResponse, Vec<(usize, Rect)>) {
    show_detailed_on_layer(ctx, id_salt, pos, names, style, Layer::Floating)
}

/// [`show_detailed`] drawn in `layer`.
fn show_detailed_on_layer(
    ctx: &egui::Context,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    pos: Pos2,
    names: &[&str],
    style: &PathStripStyle,
    layer: Layer,
) -> (PathStripResponse, Vec<(usize, Rect)>) {
    let empty = PathStripResponse {
        clicked: None,
        rect: Rect::from_min_size(pos, Vec2::ZERO),
    };
    if names.is_empty() {
        return (empty, Vec::new());
    }
    let id = Id::unique(("path_strip", id_salt));
    // The area is fixed at `pos` and never pushed back on screen, so a long
    // path cannot move the strip.
    egui::Area::new(id)
        .order(layer.order())
        .fixed_pos(pos)
        .constrain(false)
        .show(ctx, |ui| paint(ui, id, names, style))
        .inner
}

/// Paints the strip at the area's position and reports its clicks.
fn paint(
    ui: &mut egui::Ui,
    id: Id,
    names: &[&str],
    style: &PathStripStyle,
) -> (PathStripResponse, Vec<(usize, Rect)>) {
    let visuals = ui.visuals().clone();
    let painter = ui.painter().clone();
    let font = style.font.clone();
    let strong = style.strong.unwrap_or(visuals.strong_text_color());
    let weak = style.weak.unwrap_or(visuals.weak_text_color());
    let accent = style.accent.unwrap_or(visuals.selection.stroke.color);
    let surface = style.surface.unwrap_or(visuals.window_fill);
    let colors = style.colors.unwrap_or(FloatingColors {
        card_shadow: visuals.window_shadow.color,
        border_width: 1.0,
        border: visuals.widgets.noninteractive.bg_stroke.color,
        rim_width: 0.0,
        rim_color: Color32::TRANSPARENT,
    });
    let measure = |text: &str| {
        painter
            .layout_no_wrap(text.to_string(), font.clone(), strong)
            .size()
            .x
    };
    let label_w = measure(LABEL);
    let m = Metrics {
        chrome: 2.0 * PAD_X + label_w + LABEL_GAP,
        sep: 2.0 * CHEVRON_GAP + CHEVRON_W,
        ellipsis: measure(ELLIPSIS),
    };
    let shape = plan(names, style.max_width, m, &measure);
    let origin = ui.max_rect().min;
    let rect = Rect::from_min_size(origin, Vec2::new(shape.width, HEIGHT));
    let corner = floating_surface::corner_radius();

    floating_backdrop::request(ui, style.backdrop, rect);
    painter.add(floating_surface::shadow(&colors).as_shape(rect, corner));
    painter.rect_filled(
        rect,
        corner,
        floating_surface::fill(surface, style.translucency),
    );
    floating_surface::paint_rim(&painter, rect, &colors);
    painter.rect_stroke(
        rect,
        corner,
        Stroke::new(floating_surface::card_hairline_width(&colors), accent),
        StrokeKind::Inside,
    );

    // The whole strip takes clicks first, so a click between names is
    // consumed here. Each earlier name is laid over it afterwards, on top.
    let hint = shape.shortened.then(|| names.join(HINT_SEPARATOR));
    let background = ui.interact(rect, id.with("strip"), Sense::click());
    if let Some(text) = &hint {
        background.hover_hint(text.clone());
    }

    let centre_y = rect.center().y;
    let mut x = rect.left() + PAD_X;
    painter.text(
        Pos2::new(x, centre_y),
        Align2::LEFT_CENTER,
        LABEL,
        font.clone(),
        weak,
    );
    x += label_w + LABEL_GAP;

    let mut clicked = None;
    let mut name_rects = Vec::new();
    for (position, item) in shape.items.iter().enumerate() {
        if position > 0 {
            x += CHEVRON_GAP;
            let chevron = Rect::from_center_size(
                Pos2::new(x + CHEVRON_W / 2.0, centre_y),
                Vec2::new(CHEVRON_W, CHEVRON_H),
            );
            glyphs::chevron(&painter, chevron, Dir::Right, weak);
            x += CHEVRON_W + CHEVRON_GAP;
        }
        match item {
            Shown::Gap { width } => {
                painter.text(
                    Pos2::new(x, centre_y),
                    Align2::LEFT_CENTER,
                    ELLIPSIS,
                    font.clone(),
                    weak,
                );
                x += width;
            }
            Shown::Name { index, text, width } => {
                let slot = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(*width, HEIGHT));
                name_rects.push((*index, slot));
                let is_last = index + 1 == names.len();
                let color = if is_last {
                    strong
                } else {
                    let mut response = ui.interact(slot, id.with(("name", *index)), Sense::click());
                    if let Some(hint) = &hint {
                        response = response.hover_hint(hint.clone());
                    }
                    if response.clicked() {
                        clicked = Some(*index);
                    }
                    if response.hovered() {
                        weak.lerp_to_gamma(strong, 0.5)
                    } else {
                        weak
                    }
                };
                painter.text(
                    Pos2::new(x, centre_y),
                    Align2::LEFT_CENTER,
                    text,
                    font.clone(),
                    color,
                );
                x += width;
            }
        }
    }

    (PathStripResponse { clicked, rect }, name_rects)
}

/// A name's text, with the widths the strip needs.
fn fit_text(text: &str, cap: f32, measure: &dyn Fn(&str) -> f32) -> (String, f32) {
    let whole = measure(text);
    if whole <= cap {
        return (text.to_string(), whole);
    }
    let ellipsis_w = measure(ELLIPSIS);
    if ellipsis_w > cap {
        return (String::new(), 0.0);
    }
    // The longest prefix that still fits with the ellipsis after it.
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate: String = chars[..mid].iter().collect::<String>() + ELLIPSIS;
        if measure(&candidate) <= cap {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let kept: String = chars[..lo].iter().collect();
    let shown = format!("{}{ELLIPSIS}", kept.trim_end());
    let width = measure(&shown);
    (shown, width)
}

impl Shown {
    fn width(&self) -> f32 {
        match self {
            Shown::Name { width, .. } | Shown::Gap { width } => *width,
        }
    }
}

/// The full width of `items`: the chrome, every item, and one separator
/// between each pair of neighbours.
fn width_of(items: &[Shown], m: Metrics) -> f32 {
    if items.is_empty() {
        return m.chrome;
    }
    let inside: f32 = items.iter().map(Shown::width).sum();
    m.chrome + inside + m.sep * (items.len() - 1) as f32
}

/// The first name, an ellipsis, then `items[start..]` of the full path.
fn with_gap(full: &[Shown], start: usize, m: Metrics) -> Vec<Shown> {
    let mut items = vec![full[0].clone(), Shown::Gap { width: m.ellipsis }];
    items.extend_from_slice(&full[start..]);
    items
}

/// Cuts the names in `items` so the strip fits `max_width`. The widest names
/// are cut first, to one shared cap, so short names keep their full text.
fn fit_names(items: &mut [Shown], max_width: f32, m: Metrics, measure: &dyn Fn(&str) -> f32) {
    let fixed = {
        let gaps: f32 = items
            .iter()
            .filter(|i| matches!(i, Shown::Gap { .. }))
            .map(Shown::width)
            .sum();
        m.chrome + m.sep * (items.len().saturating_sub(1)) as f32 + gaps
    };
    let available = max_width - fixed;
    let widths: Vec<f32> = items
        .iter()
        .filter_map(|i| match i {
            Shown::Name { width, .. } => Some(*width),
            Shown::Gap { .. } => None,
        })
        .collect();
    let widest = widths.iter().copied().fold(0.0_f32, f32::max);
    // Binary search for the largest cap whose clipped widths still fit.
    let (mut lo, mut hi) = (0.0_f32, widest);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        let total: f32 = widths.iter().map(|w| w.min(mid)).sum();
        if total <= available {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    for item in items.iter_mut() {
        if let Shown::Name { text, width, .. } = item {
            if *width > lo {
                let (shown, shown_width) = fit_text(text, lo, measure);
                *text = shown;
                *width = shown_width;
            }
        }
    }
}

/// Decides what to show for `names` within `max_width`. `measure` gives a
/// text's width in points.
pub(crate) fn plan(
    names: &[&str],
    max_width: f32,
    m: Metrics,
    measure: &dyn Fn(&str) -> f32,
) -> Plan {
    if names.is_empty() {
        return Plan {
            items: Vec::new(),
            shortened: false,
            width: 0.0,
        };
    }
    let full: Vec<Shown> = names
        .iter()
        .enumerate()
        .map(|(index, text)| Shown::Name {
            index,
            text: (*text).to_string(),
            width: measure(text),
        })
        .collect();
    if width_of(&full, m) <= max_width {
        let width = width_of(&full, m);
        return Plan {
            items: full,
            shortened: false,
            width,
        };
    }

    let n = names.len();
    let mut items = if n < 3 {
        full.clone()
    } else {
        // The longest run of later names that fits beside the first name and
        // one ellipsis. Start from the last name alone and add one name at a
        // time toward the front; stop at the first that does not fit.
        let mut best = with_gap(&full, n - 1, m);
        for start in (2..n - 1).rev() {
            let candidate = with_gap(&full, start, m);
            if width_of(&candidate, m) <= max_width {
                best = candidate;
            } else {
                break;
            }
        }
        best
    };
    fit_names(&mut items, max_width, m, measure);

    let shortened = items.iter().any(|item| match item {
        Shown::Gap { .. } => true,
        Shown::Name { index, text, .. } => text != names[*index],
    });
    let width = width_of(&items, m);
    Plan {
        items,
        shortened,
        width,
    }
}

/// The widths the plan works with, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Metrics {
    /// Padding, "Editing" and its gap: everything that is not a name or a
    /// separator.
    pub chrome: f32,
    /// Space taken by one chevron, with its gaps on both sides.
    pub sep: f32,
    /// Width of the ellipsis.
    pub ellipsis: f32,
}

/// One thing the strip shows, in order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Shown {
    /// A name, by its index in the path, with the text shown and its width.
    Name {
        index: usize,
        text: String,
        width: f32,
    },
    /// The ellipsis that stands for dropped names.
    Gap { width: f32 },
}

/// What the strip shows and how wide it is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plan {
    pub items: Vec<Shown>,
    /// True when a name was dropped or cut.
    pub shortened: bool,
    /// The strip's full width with these items.
    pub width: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// The test screen, wide enough that nothing near the test positions is
    /// clipped by it.
    fn screen() -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 900.0))
    }

    /// Where the strip sits in these tests.
    const POS: Pos2 = Pos2::new(40.0, 60.0);

    /// One frame with `events`, then `body`, as the app would run it.
    fn frame(ctx: &egui::Context, events: Vec<egui::Event>, body: &mut dyn FnMut(&mut egui::Ui)) {
        let input = egui::RawInput {
            screen_rect: Some(screen()),
            events,
            ..Default::default()
        };
        let _ = crate::layout_output(ctx.run_ui(input, |ui| body(ui)));
    }

    fn press(at: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Moves the pointer to `at`, then presses and releases there, one frame
    /// each, so every frame's hit test sees the layout of the frame before.
    fn click(ctx: &egui::Context, at: Pos2, body: &mut dyn FnMut(&mut egui::Ui)) {
        frame(ctx, vec![egui::Event::PointerMoved(at)], body);
        frame(ctx, vec![press(at, true)], body);
        frame(ctx, vec![press(at, false)], body);
    }

    fn centre(rect: Rect) -> Pos2 {
        rect.center()
    }

    fn rect_of(rects: &[(usize, Rect)], index: usize) -> Rect {
        rects
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, r)| *r)
            .unwrap_or_else(|| panic!("no rectangle for name {index} in {rects:?}"))
    }

    const PATH: [&str; 3] = ["Corner Tower", "Corner Building", "Upper Floors"];

    /// A width of seven points per character: easy to reason about.
    fn seven_per_char(text: &str) -> f32 {
        text.chars().count() as f32 * 7.0
    }

    fn metrics() -> Metrics {
        Metrics {
            chrome: 60.0,
            sep: 17.0,
            ellipsis: 7.0,
        }
    }

    #[test]
    fn a_click_on_an_earlier_name_reports_its_index() {
        let ctx = egui::Context::default();
        let style = PathStripStyle::default();
        let rects = RefCell::new(Vec::new());
        let clicks = RefCell::new(Vec::new());
        let mut body = |ui: &mut egui::Ui| {
            let (response, at) = show_detailed(ui.ctx(), "path", POS, &PATH, &style);
            *rects.borrow_mut() = at;
            clicks.borrow_mut().push(response.clicked);
        };
        frame(&ctx, Vec::new(), &mut body);
        let at = centre(rect_of(&rects.borrow(), 1));
        click(&ctx, at, &mut body);
        assert!(
            clicks.borrow().contains(&Some(1)),
            "clicking the earlier name at index 1 should report Some(1); frames reported {:?}",
            clicks.borrow()
        );
    }

    #[test]
    fn a_click_on_the_last_name_does_nothing() {
        let ctx = egui::Context::default();
        let style = PathStripStyle::default();
        let rects = RefCell::new(Vec::new());
        let clicks = RefCell::new(Vec::new());
        let mut body = |ui: &mut egui::Ui| {
            let (response, at) = show_detailed(ui.ctx(), "path", POS, &PATH, &style);
            *rects.borrow_mut() = at;
            clicks.borrow_mut().push(response.clicked);
        };
        frame(&ctx, Vec::new(), &mut body);
        let at = centre(rect_of(&rects.borrow(), PATH.len() - 1));
        click(&ctx, at, &mut body);
        assert!(
            clicks.borrow().iter().all(Option::is_none),
            "clicking the last name should report nothing; frames reported {:?}",
            clicks.borrow()
        );
    }

    #[test]
    fn a_click_between_names_is_consumed_and_the_layer_under_is_not_hit() {
        let ctx = egui::Context::default();
        let style = PathStripStyle::default();
        let rects = RefCell::new(Vec::new());
        let clicks = RefCell::new(Vec::new());
        let under_clicked = RefCell::new(false);
        let mut body = |ui: &mut egui::Ui| {
            // A plain clickable area under the whole screen, below the strip.
            let under = egui::Area::new(Id::unique("path_strip.test.under"))
                .order(Layer::Backdrop.order())
                .fixed_pos(Pos2::ZERO)
                .constrain(false)
                .show(ui.ctx(), |ui| {
                    ui.interact(
                        screen(),
                        Id::unique("path_strip.test.under_hit"),
                        Sense::click(),
                    )
                })
                .inner;
            if under.clicked() {
                *under_clicked.borrow_mut() = true;
            }
            let (response, at) = show_detailed(ui.ctx(), "path", POS, &PATH, &style);
            *rects.borrow_mut() = at;
            clicks.borrow_mut().push(response.clicked);
        };
        frame(&ctx, Vec::new(), &mut body);
        let first = rect_of(&rects.borrow(), 0);
        let second = rect_of(&rects.borrow(), 1);
        let between = Pos2::new((first.right() + second.left()) / 2.0, first.center().y);
        assert!(
            between.x > first.right() && between.x < second.left(),
            "the test point must sit between the two names"
        );
        click(&ctx, between, &mut body);
        assert!(
            clicks.borrow().iter().all(Option::is_none),
            "a click between names reports nothing; frames reported {:?}",
            clicks.borrow()
        );
        assert!(
            !*under_clicked.borrow(),
            "the layer under the strip must not be hit by a click between names"
        );

        // The same harness does hit the layer under when nothing covers it,
        // so the check above proves something.
        click(&ctx, Pos2::new(900.0, 700.0), &mut body);
        assert!(
            *under_clicked.borrow(),
            "the control click outside the strip should reach the layer under"
        );
    }

    #[test]
    fn the_strip_stays_at_the_passed_position_for_1_3_and_12_names() {
        for count in [1usize, 3, 12] {
            let ctx = egui::Context::default();
            let style = PathStripStyle::default();
            let names: Vec<String> = (0..count)
                .map(|i| format!("A long group name number {i} with a long tail"))
                .collect();
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            // Near the right edge, so a strip that could be pushed back on
            // screen would show it.
            let pos = Pos2::new(1400.0, 300.0);
            let mut first_x = None;
            for _ in 0..3 {
                let rects = RefCell::new(Vec::new());
                let seen = RefCell::new(None);
                let mut body = |ui: &mut egui::Ui| {
                    let (response, at) = show_detailed(ui.ctx(), "path", pos, &refs, &style);
                    *seen.borrow_mut() = Some(response.rect);
                    *rects.borrow_mut() = at;
                };
                frame(&ctx, Vec::new(), &mut body);
                let rect = seen.borrow().expect("the strip drew");
                assert_eq!(rect.min, pos, "{count} names: the strip's top left");
                let x = rect_of(&rects.borrow(), 0).left();
                assert!(
                    x > pos.x,
                    "{count} names: the first name is inside the strip"
                );
                match first_x {
                    None => first_x = Some(x),
                    Some(previous) => assert_eq!(
                        previous, x,
                        "{count} names: the first name moved between frames"
                    ),
                }
                let area = ctx.memory(|m| m.area_rect(Id::unique(("path_strip", "path"))));
                assert_eq!(
                    area.map(|r| r.min),
                    Some(pos),
                    "{count} names: the area itself must stay at the passed position"
                );
            }
        }
    }

    #[test]
    fn a_long_path_keeps_the_first_and_last_names_and_shortens_the_middle() {
        let names = [
            "Corner Tower",
            "Corner Building",
            "Upper Floors",
            "Penthouse Level",
            "Roof Access",
        ];
        let max = 230.0;
        let shape = plan(&names, max, metrics(), &seven_per_char);
        assert!(shape.shortened, "a path wider than the limit is shortened");
        assert!(
            shape.width <= max + 0.01,
            "the plan is {} wide, limit {max}",
            shape.width
        );
        let first = shape.items.first().expect("something is shown");
        let last = shape.items.last().expect("something is shown");
        assert!(
            matches!(first, Shown::Name { index: 0, .. }),
            "the first name stays: {first:?}"
        );
        assert!(
            matches!(last, Shown::Name { index, .. } if *index == names.len() - 1),
            "the last name stays: {last:?}"
        );
        assert!(
            shape.items.iter().any(|i| matches!(i, Shown::Gap { .. })),
            "an ellipsis marks the dropped middle: {:?}",
            shape.items
        );
    }

    #[test]
    fn a_path_that_fits_is_shown_whole() {
        let shape = plan(&PATH, 10_000.0, metrics(), &seven_per_char);
        assert!(!shape.shortened);
        assert_eq!(shape.items.len(), PATH.len());
        assert!(!shape.items.iter().any(|i| matches!(i, Shown::Gap { .. })));
    }

    #[test]
    fn a_very_long_single_name_is_cut_with_an_ellipsis() {
        let names = ["A very very long single group name that will never fit in the strip"];
        let max = 200.0;
        let shape = plan(&names, max, metrics(), &seven_per_char);
        assert!(shape.shortened);
        assert!(shape.width <= max + 0.01, "width {}", shape.width);
        match shape.items.as_slice() {
            [Shown::Name { index: 0, text, .. }] => {
                assert!(
                    text.ends_with(ELLIPSIS),
                    "cut name ends with an ellipsis: {text:?}"
                );
            }
            other => panic!("one name, cut: {other:?}"),
        }
    }

    #[test]
    fn the_plan_is_never_wider_than_the_limit() {
        let paths: [&[&str]; 3] = [
            &PATH,
            &[
                "Corner Tower",
                "Corner Building",
                "Upper Floors",
                "Penthouse Level",
                "Roof Access",
                "Mechanical Screen Room",
                "Final Check Room For The Long Path",
            ],
            &["Only one name that is quite long and goes on and on"],
        ];
        for path in paths {
            for max in (150..=700).step_by(23) {
                let shape = plan(path, max as f32, metrics(), &seven_per_char);
                assert!(
                    shape.width <= max as f32 + 0.01,
                    "{path:?} at limit {max}: width {}",
                    shape.width
                );
            }
        }
    }

    /// The order of the layer the strip's area was drawn in, after one frame
    /// that draws the strip with `draw`. The area is found by its id in the
    /// memory's layer list (a painted strip has no size that a hit test could
    /// find, so `layer_id_at` cannot be used here).
    fn strip_order(draw: fn(&egui::Context, &PathStripStyle) -> PathStripResponse) -> egui::Order {
        let ctx = egui::Context::default();
        let style = PathStripStyle::default();
        let mut body = |ui: &mut egui::Ui| {
            draw(ui.ctx(), &style);
        };
        frame(&ctx, Vec::new(), &mut body);
        let area_id = Id::unique(("path_strip", "path"));
        ctx.memory(|m| m.layer_ids().find(|layer| layer.id == area_id).map(|layer| layer.order))
            .expect("the strip's area is registered on a layer")
    }

    #[test]
    fn show_on_layer_puts_the_strip_on_the_requested_layer() {
        let order = strip_order(|ctx, style| {
            show_on_layer(ctx, "path", POS, &PATH, style, Layer::Modal)
        });
        assert_eq!(
            order,
            Layer::Modal.order(),
            "show_on_layer(Modal) must draw the strip in Modal's order"
        );
    }

    #[test]
    fn show_stays_on_the_floating_layer() {
        let order = strip_order(|ctx, style| show(ctx, "path", POS, &PATH, style));
        assert_eq!(
            order,
            Layer::Floating.order(),
            "show must keep drawing the strip in Floating's order"
        );
    }

    #[test]
    fn empty_names_draw_nothing() {
        let ctx = egui::Context::default();
        let style = PathStripStyle::default();
        let seen = RefCell::new(None);
        let mut body = |ui: &mut egui::Ui| {
            let (response, _) = show_detailed(ui.ctx(), "path", POS, &[], &style);
            *seen.borrow_mut() = Some(response);
        };
        frame(&ctx, Vec::new(), &mut body);
        let response = seen.borrow().expect("the strip ran");
        assert_eq!(response.clicked, None);
        assert_eq!(response.rect.width(), 0.0);
    }
}
