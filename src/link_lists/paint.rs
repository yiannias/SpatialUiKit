//! Painting for the two link lists: row frames, fills, tags, node rings, link
//! lines, and the "N more above" and "N more below" counts.
//!
//! The parent module lays out the geometry and takes no clicks. This module
//! paints what that layout describes and takes no clicks either: the host
//! decides what is picked or hovered and passes that in. Every color comes
//! from the theme (or the platform look when the theme gives none).

use egui::text::{LayoutJob, TextFormat};
use egui::{pos2, vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Visuals};

use super::{more_text, sample, LinkLook, LinkRow, Measures, Path, RowLook, Side};
use crate::interface_tokens::{theme_colors, InterfaceColors};

/// The colors the matching parts paint with, from the theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkColors {
    /// The line and frame color of a confirmed link.
    pub confirmed_line: Color32,
    /// The fill of a confirmed row.
    pub confirmed_fill: Color32,
    /// The line and frame color of a proposed link.
    pub proposed_line: Color32,
    /// The fill of a proposed row.
    pub proposed_fill: Color32,
    /// The frame color of a plain row.
    pub frame: Color32,
    /// The fill of a plain row.
    pub fill: Color32,
    /// The main text color.
    pub text: Color32,
    /// The color of muted text, tags, and counts.
    pub muted_text: Color32,
    /// The color of the picked row's frame and the picked link.
    pub picked: Color32,
    /// The fill of a node ring.
    pub well: Color32,
    /// The keyboard focus ring and the keyboard cursor's outline.
    pub focus: Color32,
}

impl LinkColors {
    /// The colors for `ui`: the theme's interface colors when it has them,
    /// otherwise the platform visuals of `ui`.
    pub fn for_ui(ui: &egui::Ui) -> Self {
        match theme_colors(ui) {
            Some(colors) => Self::from_interface(&colors),
            None => Self::from_visuals(ui.visuals()),
        }
    }

    /// The colors taken from the theme's interface colors.
    pub fn from_interface(c: &InterfaceColors) -> Self {
        Self {
            confirmed_line: c.pill_active.lerp_to_gamma(c.text_strong, 0.25),
            confirmed_fill: c.row_selected,
            proposed_line: c.attention,
            proposed_fill: c.attention.gamma_multiply(0.22),
            frame: c.frame,
            fill: c.field,
            text: c.text,
            muted_text: c.text_muted,
            picked: c.pill_active.lerp_to_gamma(c.text_strong, 0.5),
            well: c.well,
            focus: c.text_strong,
        }
    }

    /// The colors taken from the platform visuals (the light look with no
    /// interface colors).
    pub fn from_visuals(v: &Visuals) -> Self {
        Self {
            confirmed_line: v.hyperlink_color,
            confirmed_fill: v.selection.bg_fill.gamma_multiply(0.5),
            proposed_line: v.warn_fg_color,
            proposed_fill: v.warn_fg_color.gamma_multiply(0.15),
            frame: v.widgets.noninteractive.bg_stroke.color,
            fill: v.faint_bg_color,
            text: v.text_color(),
            muted_text: v.weak_text_color(),
            picked: v.selection.stroke.color,
            well: v.extreme_bg_color,
            focus: v.strong_text_color(),
        }
    }

    /// The line color of a link with this look.
    pub fn line(&self, look: LinkLook) -> Color32 {
        match look {
            LinkLook::Confirmed => self.confirmed_line,
            LinkLook::Proposed => self.proposed_line,
        }
    }
}

/// The stroke pattern of a row's frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramePattern {
    /// An unbroken line.
    Solid,
    /// Short strokes with gaps between them.
    Dashed,
    /// Small dots spaced along the outline.
    Dotted,
}

/// The frame pattern for a row's look. Confirmed and Plain are solid, Proposed
/// is dashed, and Unlinked is dotted, so the look never depends on color alone.
pub fn frame_pattern(look: RowLook) -> FramePattern {
    match look {
        RowLook::Confirmed | RowLook::Plain => FramePattern::Solid,
        RowLook::Proposed => FramePattern::Dashed,
        RowLook::Unlinked => FramePattern::Dotted,
    }
}

/// A closed outline of a rounded rectangle, with the first point repeated at
/// the end, for dashing or dotting a row's frame. The corners are egui's own
/// rounded-rectangle path, so they match a solid frame of the same radius
/// (clamped to half the shorter side).
pub fn rounded_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let mut points = Vec::new();
    egui::epaint::tessellator::path::rounded_rectangle(
        &mut points,
        egui::epaint::RoundedRect::new(rect, radius.max(0.0)),
    );
    if let Some(&first) = points.first() {
        points.push(first);
    }
    points
}

/// The length of an open polyline: the sum of its segment lengths.
fn outline_length(points: &[Pos2]) -> f32 {
    points.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

/// One row to paint.
pub struct RowPaint<'a> {
    /// The row's text, tag, look, and muting.
    pub row: &'a LinkRow,
    /// The row's frame on screen.
    pub rect: Rect,
    /// The row's own side and the look of its node. `None` draws no node.
    pub node: Option<(Side, LinkLook)>,
    /// Whether the host has this row picked.
    pub picked: bool,
    /// Whether the pointer is over this row.
    pub hovered: bool,
}

/// A one-section, unwrapped text layout in `font` and `color`.
fn one_line(text: &str, font: &FontId, color: Color32) -> LayoutJob {
    LayoutJob::single_section(text.to_owned(), TextFormat::simple(font.clone(), color))
}

/// Paints one row: fill, frame, tag, text, and node ring.
pub fn paint_row(
    painter: &Painter,
    p: &RowPaint<'_>,
    colors: &LinkColors,
    m: &Measures,
    font: FontId,
) {
    let row = p.row;
    let rect = p.rect;
    let look = row.look;

    // 1. Fill. Hover mixes it a little toward the text color.
    let base = match look {
        RowLook::Confirmed => Some(colors.confirmed_fill),
        RowLook::Proposed => Some(colors.proposed_fill),
        RowLook::Unlinked => None,
        RowLook::Plain => Some(colors.fill),
    };
    let fill = if p.hovered {
        match base {
            Some(base) => Some(base.lerp_to_gamma(colors.text, 0.06)),
            None => Some(colors.text.gamma_multiply(0.06)),
        }
    } else {
        base
    };
    if let Some(fill) = fill {
        painter.rect_filled(rect, m.corner, fill);
    }

    // 2. Frame. Picked changes the color only; the pattern stays.
    let frame_color = if p.picked {
        colors.picked
    } else {
        match look {
            RowLook::Confirmed => colors.confirmed_line,
            RowLook::Proposed => colors.proposed_line,
            RowLook::Unlinked => colors.muted_text,
            RowLook::Plain => colors.frame,
        }
    };
    // A picked frame is twice as wide; its pattern stays.
    let stroke = Stroke::new(if p.picked { 2.0 } else { 1.0 }, frame_color);
    match frame_pattern(look) {
        FramePattern::Solid => {
            painter.rect_stroke(rect, m.corner, stroke, StrokeKind::Inside);
        }
        FramePattern::Dashed => {
            // The stroke is centered on the outline, so the outline sits half a
            // stroke width inside the row and the dashes stay within it.
            // Stretch the dash and gap so the outline holds a whole number of
            // periods, so the loop closes without a seam.
            let outline = rounded_outline(rect.shrink(stroke.width / 2.0), m.corner);
            let len = outline_length(&outline);
            let period = m.dash + m.dash_gap;
            let factor = if len > 0.0 {
                let n = (len / period).round().max(1.0);
                len / (n * period)
            } else {
                1.0
            };
            painter.extend(Shape::dashed_line(
                &outline,
                stroke,
                m.dash * factor,
                m.dash_gap * factor,
            ));
        }
        FramePattern::Dotted => {
            let radius = if p.picked {
                m.dot_radius * 1.6
            } else {
                m.dot_radius
            };
            // Each dot is centered on the outline, so the outline sits one dot
            // radius inside the row and every dot stays within it.
            let outline = rounded_outline(rect.shrink(radius), m.corner);
            // Space the dots so the outline holds a whole number of them.
            let len = outline_length(&outline);
            let spacing = if len > 0.0 {
                len / (len / m.dot_spacing).round().max(1.0)
            } else {
                m.dot_spacing
            };
            painter.extend(Shape::dotted_line(&outline, frame_color, spacing, radius));
        }
    }

    // 3. Tag, right-aligned inside the row.
    let mut tag_width = 0.0;
    if let Some(tag) = &row.tag {
        let galley = painter.layout_job(one_line(tag, &font, colors.muted_text));
        let size = galley.size();
        tag_width = size.x;
        let pos = pos2(
            rect.right() - m.text_pad - size.x,
            rect.center().y - size.y / 2.0,
        );
        painter.galley(pos, galley, colors.muted_text);
    }

    // 4. Text, cut to one line with an ellipsis so it never runs into the tag.
    let text_color = if row.muted || look == RowLook::Unlinked {
        colors.muted_text
    } else {
        colors.text
    };
    let tag_room = if row.tag.is_some() {
        tag_width + m.text_pad
    } else {
        0.0
    };
    let room = (rect.width() - 2.0 * m.text_pad - tag_room).max(0.0);
    let mut job = one_line(&row.text, &font, text_color);
    job.wrap.max_width = room;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('\u{2026}');
    let galley = painter.layout_job(job);
    let pos = pos2(
        rect.left() + m.text_pad,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(pos, galley, text_color);

    // 5. Node ring on the edge that faces the gap.
    if let Some((side, node_look)) = p.node {
        let x = match side {
            Side::Left => rect.right(),
            Side::Right => rect.left(),
        };
        paint_node(painter, pos2(x, rect.center().y), node_look, colors, m);
    }
}

/// Paints one node ring centered on `center`: a circle filled with the well
/// color and stroked in the color of `look`. The host decides where the node
/// goes, so it can clip the ring to the gap.
pub fn paint_node(
    painter: &Painter,
    center: Pos2,
    look: LinkLook,
    colors: &LinkColors,
    m: &Measures,
) {
    painter.circle(
        center,
        m.node_radius,
        colors.well,
        Stroke::new(1.0, colors.line(look)),
    );
}

/// Paints one link's curve. A confirmed link is solid and a proposed link is
/// dashed. A picked link takes the picked color and the picked width.
pub fn paint_path(
    painter: &Painter,
    path: &Path,
    look: LinkLook,
    picked: bool,
    colors: &LinkColors,
    m: &Measures,
) {
    let points = sample(path.points(), 32);
    let width = if picked {
        m.picked_line_width
    } else {
        m.line_width
    };
    let color = if picked {
        colors.picked
    } else {
        colors.line(look)
    };
    let stroke = Stroke::new(width, color);
    match look {
        LinkLook::Confirmed => {
            painter.add(Shape::line(points, stroke));
        }
        LinkLook::Proposed => {
            painter.extend(Shape::dashed_line(&points, stroke, m.dash, m.dash_gap));
        }
    }
}

/// "N more above" or "N more below", with a small filled triangle before it,
/// centered on `anchor`. Paints nothing and returns [`Rect::NOTHING`] when
/// `n` is zero. Otherwise returns the block's rect, for clicks.
pub fn paint_more(
    painter: &Painter,
    anchor: Pos2,
    n: usize,
    up: bool,
    colors: &LinkColors,
    font: FontId,
) -> Rect {
    if n == 0 {
        return Rect::NOTHING;
    }
    let side = font.size * 0.55;
    let gap = font.size * 0.4;
    let galley = painter.layout_job(one_line(&more_text(n, up), &font, colors.muted_text));
    let text_size = galley.size();
    let height = side.max(text_size.y);
    let width = side + gap + text_size.x;
    let block = Rect::from_center_size(anchor, vec2(width, height));
    let cy = block.center().y;
    let x0 = block.left();

    let points = if up {
        vec![
            pos2(x0 + side / 2.0, cy - side / 2.0),
            pos2(x0 + side, cy + side / 2.0),
            pos2(x0, cy + side / 2.0),
        ]
    } else {
        vec![
            pos2(x0, cy - side / 2.0),
            pos2(x0 + side, cy - side / 2.0),
            pos2(x0 + side / 2.0, cy + side / 2.0),
        ]
    };
    painter.add(Shape::convex_polygon(
        points,
        colors.muted_text,
        Stroke::NONE,
    ));
    painter.galley(
        pos2(x0 + side + gap, cy - text_size.y / 2.0),
        galley,
        colors.muted_text,
    );
    block
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link_lists::{connector_points, stub_points};
    use egui::RawInput;

    /// Hex text for a color, as mini_ribbon's record prints it.
    fn hex(c: Color32) -> String {
        format!("{:?}", c)
    }

    fn pt(p: Pos2) -> String {
        format!("({:.1} {:.1})", p.x, p.y)
    }

    fn rect_text(r: Rect) -> String {
        format!(
            "[{:.1} {:.1} {:.1} {:.1}]",
            r.min.x, r.min.y, r.max.x, r.max.y
        )
    }

    /// Flattens nested `Shape::Vec` groups into one list, dropping no-ops.
    fn flatten<'a>(shapes: &'a [Shape], out: &mut Vec<&'a Shape>) {
        for shape in shapes {
            match shape {
                Shape::Vec(v) => flatten(v, out),
                Shape::Noop => {}
                other => out.push(other),
            }
        }
    }

    /// One text line per shape. Dashes and dots are grouped into one line each.
    fn describe(shapes: &[Shape]) -> Vec<String> {
        let mut flat = Vec::new();
        flatten(shapes, &mut flat);
        let mut lines = Vec::new();
        let mut i = 0;
        while i < flat.len() {
            match flat[i] {
                Shape::LineSegment { stroke, .. } => {
                    let mut n = 0;
                    while let Some(Shape::LineSegment { stroke: next, .. }) = flat.get(i + n) {
                        if next != stroke {
                            break;
                        }
                        n += 1;
                    }
                    lines.push(format!(
                        "dashes {n} width {:.1} {}",
                        stroke.width,
                        hex(stroke.color)
                    ));
                    i += n;
                }
                Shape::Circle(c) if c.stroke.width == 0.0 => {
                    let mut n = 0;
                    while let Some(Shape::Circle(next)) = flat.get(i + n) {
                        if next.radius != c.radius
                            || next.fill != c.fill
                            || next.stroke.width != 0.0
                        {
                            break;
                        }
                        n += 1;
                    }
                    lines.push(format!("dots {n} r {:.1} {}", c.radius, hex(c.fill)));
                    i += n;
                }
                Shape::Rect(r) => {
                    lines.push(format!(
                        "rect {} {:?} fill {} stroke {:.1} {}",
                        rect_text(r.rect),
                        r.corner_radius,
                        hex(r.fill),
                        r.stroke.width,
                        hex(r.stroke.color)
                    ));
                    i += 1;
                }
                Shape::Text(t) => {
                    lines.push(format!(
                        "text {:?} at {} {}",
                        t.galley.text(),
                        pt(t.pos),
                        hex(t.fallback_color)
                    ));
                    i += 1;
                }
                Shape::Circle(c) => {
                    lines.push(format!(
                        "circle {} r {:.1} fill {} stroke {:.1} {}",
                        pt(c.center),
                        c.radius,
                        hex(c.fill),
                        c.stroke.width,
                        hex(c.stroke.color)
                    ));
                    i += 1;
                }
                Shape::Path(p) => {
                    lines.push(format!(
                        "path points {} closed {} fill {} stroke {:.1} {:?}",
                        p.points.len(),
                        p.closed,
                        hex(p.fill),
                        p.stroke.width,
                        p.stroke.color
                    ));
                    i += 1;
                }
                other => {
                    lines.push(format!("{other:?}"));
                    i += 1;
                }
            }
        }
        lines
    }

    /// Runs one headless frame with the dark or light visuals and collects
    /// every shape that `paint` draws.
    fn shapes_of(dark: bool, mut paint: impl FnMut(&Painter, &egui::Ui)) -> Vec<Shape> {
        let ctx = egui::Context::default();
        ctx.set_visuals(if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        });
        let output = crate::layout_output(ctx.run_ui(RawInput::default(), |ui| {
            let painter = ui.painter().clone();
            paint(&painter, ui);
        }));
        output.shapes.into_iter().map(|c| c.shape).collect()
    }

    /// The text shape whose galley text starts with `prefix`.
    fn text_shape<'a>(shapes: &'a [Shape], prefix: &str) -> &'a egui::epaint::TextShape {
        let mut flat = Vec::new();
        flatten(shapes, &mut flat);
        flat.iter()
            .find_map(|s| match s {
                Shape::Text(t) if t.galley.text().starts_with(prefix) => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no text starting with {prefix:?}"))
    }

    /// Paints one row at the origin, optionally picked.
    fn paint_one(painter: &Painter, colors: &LinkColors, picked: bool, row: &LinkRow) {
        let m = Measures::default();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(260.0, m.row_height));
        paint_row(
            painter,
            &RowPaint {
                row,
                rect,
                node: None,
                picked,
                hovered: false,
            },
            colors,
            &m,
            FontId::proportional(13.0),
        );
    }

    #[test]
    fn each_row_look_has_its_own_frame_pattern_not_only_color() {
        assert_eq!(frame_pattern(RowLook::Confirmed), FramePattern::Solid);
        assert_eq!(frame_pattern(RowLook::Plain), FramePattern::Solid);
        assert_eq!(frame_pattern(RowLook::Proposed), FramePattern::Dashed);
        assert_eq!(frame_pattern(RowLook::Unlinked), FramePattern::Dotted);

        for (look, want_dashes, want_dots) in [
            (RowLook::Confirmed, false, false),
            (RowLook::Proposed, true, false),
            (RowLook::Unlinked, false, true),
            (RowLook::Plain, false, false),
        ] {
            let shapes = shapes_of(true, |painter, ui| {
                let colors = LinkColors::for_ui(ui);
                paint_one(painter, &colors, false, &LinkRow::new("Row").look(look));
            });
            let lines = describe(&shapes);
            let has_dashes = lines.iter().any(|l| l.starts_with("dashes"));
            let has_dots = lines.iter().any(|l| l.starts_with("dots"));
            assert_eq!(has_dashes, want_dashes, "{look:?} dashes in {lines:?}");
            assert_eq!(has_dots, want_dots, "{look:?} dots in {lines:?}");
        }
    }

    #[test]
    fn a_picked_row_keeps_its_pattern_and_takes_the_picked_color() {
        let mut picked_color = None;
        let shapes = shapes_of(true, |painter, ui| {
            let colors = LinkColors::for_ui(ui);
            picked_color = Some(colors.picked);
            paint_one(
                painter,
                &colors,
                true,
                &LinkRow::new("Row").look(RowLook::Proposed),
            );
        });
        let picked = picked_color.expect("colors were read");
        let lines = describe(&shapes);
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("dashes") && l.ends_with(&hex(picked))),
            "no picked dashes in {lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("dashes") && l.contains("width 2.0")),
            "the picked frame is not 2.0 wide: {lines:?}"
        );
    }

    #[test]
    fn a_dashed_frame_closes_on_a_whole_period() {
        let m = Measures::default();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(260.0, m.row_height));
        let row = LinkRow::new("Row").look(RowLook::Proposed);
        let shapes = shapes_of(true, |painter, ui| {
            let colors = LinkColors::for_ui(ui);
            paint_row(
                painter,
                &RowPaint {
                    row: &row,
                    rect,
                    node: None,
                    picked: false,
                    hovered: false,
                },
                &colors,
                &m,
                FontId::proportional(13.0),
            );
        });
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        // egui splits a dash that crosses a corner vertex into two pieces that
        // meet end to start, so a dash is a piece that does not continue the one
        // before it.
        let mut dashes = 0;
        let mut last_end = None;
        for s in &flat {
            if let Shape::LineSegment { points, .. } = s {
                if last_end != Some(points[0]) {
                    dashes += 1;
                }
                last_end = Some(points[1]);
            }
        }

        let len = outline_length(&rounded_outline(rect.shrink(0.5), m.corner));
        let period = m.dash + m.dash_gap;
        let n = (len / period).round().max(1.0) as usize;
        assert_eq!(dashes, n, "{dashes} dashes on an outline of {len} points");
    }

    #[test]
    fn a_picked_dashed_or_dotted_frame_stays_inside_its_row() {
        let m = Measures::default();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(260.0, m.row_height));
        for look in [RowLook::Proposed, RowLook::Unlinked] {
            let row = LinkRow::new("Row").look(look);
            let shapes = shapes_of(true, |painter, ui| {
                let colors = LinkColors::for_ui(ui);
                paint_row(
                    painter,
                    &RowPaint {
                        row: &row,
                        rect,
                        node: None,
                        picked: true,
                        hovered: false,
                    },
                    &colors,
                    &m,
                    FontId::proportional(13.0),
                );
            });
            let mut flat = Vec::new();
            flatten(&shapes, &mut flat);
            let mut checked = 0;
            for shape in &flat {
                match shape {
                    // A dash is centered on its endpoints: its half width must fit inside.
                    Shape::LineSegment { points, stroke } => {
                        let inner = rect.shrink(stroke.width / 2.0 - 0.01);
                        for p in points {
                            assert!(inner.contains(*p), "{look:?} dash point {p:?} leaves {rect:?}");
                        }
                        checked += 1;
                    }
                    // A dot is centered on the outline: its whole radius must fit inside.
                    Shape::Circle(dot) => {
                        let inner = rect.shrink(dot.radius - 0.01);
                        assert!(
                            inner.contains(dot.center),
                            "{look:?} dot at {:?} leaves {rect:?}",
                            dot.center
                        );
                        checked += 1;
                    }
                    _ => {}
                }
            }
            assert!(checked > 10, "{look:?} drew only {checked} dashes and dots");
        }
    }

    #[test]
    fn the_tag_sits_at_the_right_edge() {
        let m = Measures::default();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, m.row_height));
        let row = LinkRow::new(
            "A very long row text that cannot possibly fit inside this narrow row at all",
        )
        .tag("87%");
        let shapes = shapes_of(false, |painter, ui| {
            let colors = LinkColors::for_ui(ui);
            paint_row(
                painter,
                &RowPaint {
                    row: &row,
                    rect,
                    node: None,
                    picked: false,
                    hovered: false,
                },
                &colors,
                &m,
                FontId::proportional(13.0),
            );
        });
        let tag = text_shape(&shapes, "87%");
        let tag_right = tag.pos.x + tag.galley.size().x;
        assert!(
            (tag_right - (rect.right() - m.text_pad)).abs() <= 1.0,
            "tag right edge {tag_right} is not at {}",
            rect.right() - m.text_pad
        );

        let long = text_shape(&shapes, "A very long");
        let long_right = long.pos.x + long.galley.size().x;
        assert!(
            long_right < tag.pos.x,
            "row text runs into the tag: text ends {long_right}, tag starts {}",
            tag.pos.x
        );
        assert!(long.galley.elided, "long text was not cut with an ellipsis");
        assert_eq!(
            long.galley.rows.len(),
            1,
            "long text wrapped to a second line"
        );
    }

    #[test]
    fn a_proposed_line_is_dashed_and_a_confirmed_line_is_solid() {
        let m = Measures::default();
        let path = Path::Line(connector_points(pos2(0.0, 0.0), pos2(300.0, 40.0)));
        let shapes = shapes_of(false, |painter, ui| {
            let colors = LinkColors::for_ui(ui);
            paint_path(painter, &path, LinkLook::Confirmed, false, &colors, &m);
            paint_path(painter, &path, LinkLook::Proposed, false, &colors, &m);
            paint_path(painter, &path, LinkLook::Confirmed, true, &colors, &m);
        });
        let lines = describe(&shapes);
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("path") && l.contains("stroke 1.5")),
            "confirmed line is not solid at 1.5: {lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("dashes") && l.contains("width 1.5")),
            "proposed line is not dashed: {lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("path") && l.contains("stroke 2.5")),
            "picked line is not 2.5 wide: {lines:?}"
        );
    }

    #[test]
    fn paint_more_paints_nothing_for_zero_and_covers_the_anchor_otherwise() {
        let colors = LinkColors::from_visuals(&Visuals::light());
        let anchor = pos2(410.0, 190.0);
        let mut none = Rect::NOTHING;
        let shapes = shapes_of(false, |painter, _| {
            none = paint_more(
                painter,
                anchor,
                0,
                false,
                &colors,
                FontId::proportional(13.0),
            );
        });
        assert!(shapes.is_empty(), "zero count painted {shapes:?}");
        assert_eq!(none, Rect::NOTHING);

        let mut block = Rect::NOTHING;
        shapes_of(false, |painter, _| {
            block = paint_more(
                painter,
                anchor,
                10,
                false,
                &colors,
                FontId::proportional(13.0),
            );
        });
        assert!(block.is_positive(), "block {block:?} is empty");
        assert!(block.contains(anchor), "block {block:?} misses the anchor");
    }

    #[test]
    fn the_matching_parts_paint_their_recorded_shapes() {
        let got = paint_record();
        let want = include_str!("paint_record.txt");
        // Line endings: a CRLF checkout gives the record file CRLF; compare without them.
        if got.replace("\r\n", "\n") != want.replace("\r\n", "\n") {
            let path = std::env::temp_dir().join("link_lists_paint_record.got.txt");
            std::fs::write(&path, &got).ok();
            panic!(
                "the link lists paint differently; got written to {}",
                path.display()
            );
        }
    }

    /// Every shape the link lists paint: dark and light, every row look, a
    /// picked row, a node on each side, the lines, a stub, and the count.
    fn paint_record() -> String {
        let m = Measures::default();
        let font = FontId::proportional(13.0);
        let mut s = String::new();
        for dark in [true, false] {
            let shapes = shapes_of(dark, |painter, ui| {
                let colors = LinkColors::for_ui(ui);
                let row_at = |i: usize| {
                    Rect::from_min_size(pos2(0.0, i as f32 * 30.0), vec2(260.0, m.row_height))
                };
                let rows = [
                    (
                        LinkRow::new("Confirmed row")
                            .tag("Tag A")
                            .look(RowLook::Confirmed),
                        false,
                        Some((Side::Left, LinkLook::Confirmed)),
                        false,
                    ),
                    (
                        LinkRow::new("Proposed row")
                            .tag("87%")
                            .look(RowLook::Proposed),
                        true,
                        Some((Side::Left, LinkLook::Proposed)),
                        false,
                    ),
                    (
                        LinkRow::new("Unlinked row")
                            .tag("As-is")
                            .look(RowLook::Unlinked),
                        false,
                        None,
                        false,
                    ),
                    (LinkRow::new("Plain muted").muted(true), false, None, false),
                    (
                        LinkRow::new("Plain hovered"),
                        false,
                        Some((Side::Right, LinkLook::Confirmed)),
                        true,
                    ),
                ];
                for (i, (row, picked, node, hovered)) in rows.iter().enumerate() {
                    paint_row(
                        painter,
                        &RowPaint {
                            row,
                            rect: row_at(i),
                            node: *node,
                            picked: *picked,
                            hovered: *hovered,
                        },
                        &colors,
                        &m,
                        font.clone(),
                    );
                }
                paint_path(
                    painter,
                    &Path::Line(connector_points(pos2(260.0, 13.0), pos2(560.0, 43.0))),
                    LinkLook::Confirmed,
                    false,
                    &colors,
                    &m,
                );
                paint_path(
                    painter,
                    &Path::Line(connector_points(pos2(260.0, 43.0), pos2(560.0, 13.0))),
                    LinkLook::Proposed,
                    true,
                    &colors,
                    &m,
                );
                paint_path(
                    painter,
                    &Path::Stub {
                        from: Side::Left,
                        up: false,
                        points: stub_points(pos2(260.0, 73.0), pos2(300.0, 200.0)),
                    },
                    LinkLook::Confirmed,
                    false,
                    &colors,
                    &m,
                );
                paint_more(
                    painter,
                    pos2(410.0, 190.0),
                    10,
                    false,
                    &colors,
                    font.clone(),
                );
            });
            s += &format!("== dark {dark}\n{}\n", describe(&shapes).join("\n"));
        }
        s
    }

    #[test]
    fn light_colors_come_from_visuals_and_dark_from_interface() {
        let mut dark_colors = None;
        shapes_of(true, |_, ui| dark_colors = Some(LinkColors::for_ui(ui)));
        assert_eq!(
            dark_colors,
            Some(LinkColors::from_interface(&InterfaceColors::DARK))
        );

        let mut light_colors = None;
        shapes_of(false, |_, ui| light_colors = Some(LinkColors::for_ui(ui)));
        assert_eq!(
            light_colors,
            Some(LinkColors::from_visuals(&Visuals::light()))
        );
    }
}
