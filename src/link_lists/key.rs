//! The key toggle: a count with a small picture of its look. Clicking it shows
//! or hides one kind of row in the link lists.
//!
//! The picture is either a short line between two nodes (for the line looks)
//! or a small row frame in the row look's pattern. Each look keeps its own
//! pattern, so the key never relies on color alone. The toggle paints and takes
//! clicks; the host keeps the `shown` flag and filters its rows.

use egui::{
    pos2, vec2, Color32, FontId, Painter, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind,
    TextStyle, Ui, WidgetInfo,
};

use super::paint::{paint_row, LinkColors, RowPaint};
use super::{LinkLook, LinkRow, Measures, RowLook};

/// What the key's small picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySample {
    /// Two nodes joined by a line: solid for Confirmed, dashed for Proposed.
    Line(LinkLook),
    /// A small row frame in that look's pattern (dotted for Unlinked).
    Frame(RowLook),
}

/// The color a key's frame takes when it is shown: the sample's own color.
fn sample_color(sample: KeySample, colors: &LinkColors) -> Color32 {
    match sample {
        KeySample::Line(look) => colors.line(look),
        KeySample::Frame(RowLook::Confirmed) => colors.confirmed_line,
        KeySample::Frame(RowLook::Proposed) => colors.proposed_line,
        KeySample::Frame(RowLook::Unlinked) => colors.muted_text,
        KeySample::Frame(RowLook::Plain) => colors.frame,
    }
}

/// Every color scaled down, for a key that is hidden.
fn dimmed(c: &LinkColors) -> LinkColors {
    let k = |x: Color32| x.gamma_multiply(0.4);
    LinkColors {
        confirmed_line: k(c.confirmed_line),
        confirmed_fill: k(c.confirmed_fill),
        proposed_line: k(c.proposed_line),
        proposed_fill: k(c.proposed_fill),
        frame: k(c.frame),
        fill: k(c.fill),
        text: k(c.text),
        muted_text: k(c.muted_text),
        picked: k(c.picked),
        well: k(c.well),
    }
}

/// Paints the sample into `rect` with no interaction. When `on` is false the
/// sample is dimmed.
pub fn paint_sample(
    painter: &Painter,
    rect: Rect,
    sample: KeySample,
    on: bool,
    colors: &LinkColors,
    m: &Measures,
) {
    let colors = if on { *colors } else { dimmed(colors) };
    match sample {
        KeySample::Line(look) => {
            let y = rect.center().y;
            let left = pos2(rect.left() + m.node_radius, y);
            let right = pos2(rect.right() - m.node_radius, y);
            let color = colors.line(look);
            let stroke = Stroke::new(m.line_width, color);
            match look {
                LinkLook::Confirmed => {
                    painter.add(Shape::line_segment([left, right], stroke));
                }
                LinkLook::Proposed => {
                    painter.extend(Shape::dashed_line(
                        &[left, right],
                        stroke,
                        m.dash * 0.6,
                        m.dash_gap * 0.6,
                    ));
                }
            }
            for x_center in [left.x, right.x] {
                painter.circle(
                    pos2(x_center, y),
                    m.node_radius,
                    colors.well,
                    Stroke::new(1.0, color),
                );
            }
        }
        KeySample::Frame(look) => {
            let small =
                Rect::from_center_size(rect.center(), vec2(rect.width(), rect.height() * 0.6));
            let row = LinkRow::new("").look(look);
            paint_row(
                painter,
                &RowPaint {
                    row: &row,
                    rect: small,
                    node: None,
                    picked: false,
                    hovered: false,
                },
                &colors,
                m,
                FontId::proportional(m.row_height * 0.5),
            );
        }
    }
}

/// A framed toggle: the sample, then the label, e.g. "82 Confirmed". A click
/// flips `shown`. A shown key takes its sample's color and the text color;
/// a hidden key takes the frame color and the muted text color.
pub fn key_toggle(ui: &mut Ui, sample: KeySample, label: &str, shown: &mut bool) -> Response {
    let scale = crate::theme::current_text_scale(ui);
    let m = Measures::default().scaled(scale);
    let font = TextStyle::Body.resolve(ui.style());
    let height = crate::spacing::ROW_CONTROL_HEIGHT * scale;
    let sample_w = 28.0 * scale;
    let pad = 10.0 * scale;
    let gap = 8.0 * scale;

    let colors = LinkColors::for_ui(ui);
    let label_w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), colors.text)
        .size()
        .x;
    let width = pad + sample_w + gap + label_w + pad;
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    if response.clicked() {
        *shown = !*shown;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *shown, label));

    let painter = ui.painter_at(rect);
    if response.hovered() {
        painter.rect_filled(rect, m.corner, colors.text.gamma_multiply(0.06));
    }
    let frame_color = if *shown {
        sample_color(sample, &colors)
    } else {
        colors.frame
    };
    painter.rect_stroke(
        rect,
        m.corner,
        Stroke::new(1.0, frame_color),
        StrokeKind::Inside,
    );

    let sample_rect = Rect::from_min_size(
        pos2(rect.left() + pad, rect.top() + 4.0 * scale),
        vec2(sample_w, height - 8.0 * scale),
    );
    paint_sample(&painter, sample_rect, sample, *shown, &colors, &m);

    let text_color = if *shown {
        colors.text
    } else {
        colors.muted_text
    };
    let galley = painter.layout_no_wrap(label.to_owned(), font, text_color);
    let pos = pos2(
        rect.left() + pad + sample_w + gap,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(pos, galley, text_color);

    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interface_tokens::InterfaceColors;
    use egui::epaint::TextShape;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Visuals};

    const LABEL: &str = "82 Confirmed";

    /// Flattens nested `Shape::Vec` groups into one list.
    fn flatten<'a>(shapes: &'a [Shape], out: &mut Vec<&'a Shape>) {
        for shape in shapes {
            match shape {
                Shape::Vec(v) => flatten(v, out),
                Shape::Noop => {}
                other => out.push(other),
            }
        }
    }

    /// Runs one headless frame with `events` and `body`, and returns its shapes.
    fn frame(ctx: &egui::Context, events: Vec<Event>, mut body: impl FnMut(&mut Ui)) -> Vec<Shape> {
        let output = crate::layout_output(ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 100.0))),
                events,
                ..Default::default()
            },
            |ui| body(ui),
        ));
        output.shapes.into_iter().map(|c| c.shape).collect()
    }

    /// One frame with the key toggle. Returns its rect and the shapes drawn.
    fn toggle_frame(
        ctx: &egui::Context,
        events: Vec<Event>,
        shown: &mut bool,
        sample: KeySample,
    ) -> (Rect, Vec<Shape>) {
        let mut at = Rect::NOTHING;
        let shapes = frame(ctx, events, |ui| {
            at = key_toggle(ui, sample, LABEL, shown).rect;
        });
        (at, shapes)
    }

    /// A click at `p`: move, press, then release.
    fn click(ctx: &egui::Context, p: Pos2, shown: &mut bool, sample: KeySample) {
        toggle_frame(ctx, vec![Event::PointerMoved(p)], shown, sample);
        let press = |pressed| Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        toggle_frame(ctx, vec![press(true)], shown, sample);
        toggle_frame(ctx, vec![press(false)], shown, sample);
    }

    fn dark_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        ctx.set_visuals(Visuals::dark());
        ctx
    }

    #[test]
    fn a_click_flips_shown_both_ways() {
        let ctx = dark_ctx();
        let sample = KeySample::Line(LinkLook::Confirmed);
        let mut shown = true;
        let (rect, _) = toggle_frame(&ctx, vec![], &mut shown, sample);
        assert!(rect.is_positive());

        click(&ctx, rect.center(), &mut shown, sample);
        assert!(!shown, "the first click should hide the key");

        click(&ctx, rect.center(), &mut shown, sample);
        assert!(shown, "the second click should show the key again");
    }

    #[test]
    fn proposed_line_is_dashes_and_confirmed_line_is_one_segment() {
        let ctx = dark_ctx();
        let segments = |sample: KeySample| {
            let mut shown = true;
            let (_, shapes) = toggle_frame(&ctx, vec![], &mut shown, sample);
            let mut flat = Vec::new();
            flatten(&shapes, &mut flat);
            flat.iter()
                .filter(|s| matches!(s, Shape::LineSegment { .. }))
                .count()
        };
        assert_eq!(segments(KeySample::Line(LinkLook::Confirmed)), 1);
        assert!(segments(KeySample::Line(LinkLook::Proposed)) > 2);
    }

    #[test]
    fn unlinked_frame_is_dots() {
        let ctx = dark_ctx();
        let mut shown = true;
        let (_, shapes) = toggle_frame(
            &ctx,
            vec![],
            &mut shown,
            KeySample::Frame(RowLook::Unlinked),
        );
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        let dots = flat
            .iter()
            .filter(|s| matches!(s, Shape::Circle(c) if c.stroke.width == 0.0))
            .count();
        assert!(dots > 2, "expected dots, found {dots} dotless circles");
    }

    #[test]
    fn label_color_follows_shown_state() {
        let ctx = dark_ctx();
        let colors = LinkColors::from_interface(&InterfaceColors::DARK);
        let sample = KeySample::Line(LinkLook::Confirmed);
        let label_color = |shapes: &[Shape]| -> Color32 {
            let mut flat = Vec::new();
            flatten(shapes, &mut flat);
            flat.iter()
                .find_map(|s| match s {
                    Shape::Text(TextShape {
                        galley,
                        fallback_color,
                        ..
                    }) if galley.text() == LABEL => Some(*fallback_color),
                    _ => None,
                })
                .expect("the label is painted")
        };

        let mut shown = true;
        let (_, shapes) = toggle_frame(&ctx, vec![], &mut shown, sample);
        assert_eq!(label_color(&shapes), colors.text);

        let mut shown = false;
        let (_, shapes) = toggle_frame(&ctx, vec![], &mut shown, sample);
        assert_eq!(label_color(&shapes), colors.muted_text);
    }
}
