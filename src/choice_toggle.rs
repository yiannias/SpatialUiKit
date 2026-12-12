//! A segmented "choice toggle": a small fixed set of mutually exclusive
//! options drawn as one recessed track with the chosen option raised as a chip.
//!
//! It replaces a row of radio buttons or selectable labels (Chris, 2026-11-09
//! panel-theming pass). The selected segment uses the shared accent token.

use egui::{
    Align2, Color32, CornerRadius, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo,
};

/// Padding between the track edge and the segments, in points.
const INNER_PAD: f32 = 2.0;
/// Horizontal text padding inside one segment, per side, in points at 100%
/// text. It scales with the text (see [`seg_pad`]).
const SEGMENT_PAD: f32 = 10.0;

/// The segment's text padding per side at `ui`'s text scale.
fn seg_pad(ui: &Ui) -> f32 {
    SEGMENT_PAD * crate::theme::current_text_scale(ui)
}

/// How `count` equal segments are split into rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowPlan {
    /// Segments per row (the last row may hold fewer).
    pub per_row: usize,
    /// Number of rows.
    pub rows: usize,
}

/// Plans the rows for `count` segments that each need `segment_w` points, in a
/// track `available` points wide (including its inner padding).
///
/// If everything fits on one row it is one row; otherwise the options wrap into
/// the fewest rows that fit, with the segments spread evenly so the rows are
/// as equal as possible. Always at least one segment per row, so a very narrow
/// panel degrades to a vertical stack rather than overflowing.
pub fn plan_rows(count: usize, segment_w: f32, available: f32) -> RowPlan {
    if count == 0 {
        return RowPlan {
            per_row: 1,
            rows: 0,
        };
    }
    let usable = (available - 2.0 * INNER_PAD).max(0.0);
    let fit = if segment_w <= 0.0 {
        count
    } else {
        ((usable / segment_w).floor() as usize).clamp(1, count)
    };
    let rows = count.div_ceil(fit);
    RowPlan {
        per_row: count.div_ceil(rows),
        rows,
    }
}

/// The colours every choice toggle paints with.
#[derive(Clone, Copy)]
struct ChoiceColors {
    track: Color32,
    chip: Color32,
    chip_stroke: Stroke,
    chosen_ink: Color32,
    idle_ink: Color32,
    hover_ink: Color32,
    ring: Color32,
}

/// Dark: the theme's interface tokens (SDB TASK-384). Light keeps the
/// platform look's own values (light has no interface tokens).
fn choice_colors(ui: &Ui) -> ChoiceColors {
    if let Some(c) = crate::interface_tokens::theme_colors(ui) {
        ChoiceColors {
            track: c.well,
            chip: c.pill_active,
            chip_stroke: Stroke::NONE,
            chosen_ink: c.text_strong,
            idle_ink: c.text_label,
            hover_ink: c.text_strong,
            ring: c.text_strong,
        }
    } else {
        ChoiceColors {
            track: Color32::from_rgb(0xE2, 0xE3, 0xE8),
            chip: Color32::WHITE,
            chip_stroke: Stroke::new(1.0, Color32::from_black_alpha(24)),
            chosen_ink: Color32::from_rgb(0x20, 0x20, 0x24),
            idle_ink: Color32::from_rgb(0x4A, 0x4C, 0x54),
            hover_ink: Color32::from_rgb(0x20, 0x20, 0x24),
            ring: Color32::from_rgb(0x20, 0x20, 0x24),
        }
    }
}

/// Draws a choice toggle and writes the chosen value to `current`.
///
/// `options` pairs each value with its label. The response is `changed()` on
/// the frame the value changed. Honours `ui.is_enabled()`. Each segment
/// reports itself to accessibility tools as a selectable radio button, takes
/// keyboard focus (a 1px ring) and is chosen with Space or Enter.
pub fn choice_toggle<T: PartialEq + Clone>(
    ui: &mut Ui,
    current: &mut T,
    options: &[(T, &str)],
) -> Response {
    show(ui, current, options, false, &[])
}

/// A [`choice_toggle`] with options. Build, configure, [`Self::show`].
///
/// ```ignore
/// ChoiceToggle::new(&mut style, &[(Normal, "Normal"), (Calligraphy, "Calligraphy")])
///     .fit_labels()
///     .show(ui);
/// ```
pub struct ChoiceToggle<'a, 'o, T> {
    current: &'a mut T,
    options: &'a [(T, &'o str)],
    fit_labels: bool,
    hints: &'a [&'o str],
}

impl<'a, 'o, T: PartialEq + Clone> ChoiceToggle<'a, 'o, T> {
    /// The same toggle [`choice_toggle`] draws.
    pub fn new(current: &'a mut T, options: &'a [(T, &'o str)]) -> Self {
        Self {
            current,
            options,
            fit_labels: false,
            hints: &[],
        }
    }

    /// A hover hint per option, in the options' order, shown through the
    /// app-wide tooltip switch as [`icon_choice_toggle`]'s are. An option with
    /// no entry (the list is shorter) or an empty one gets no hint. The
    /// segment still names itself by its label to accessibility tools.
    pub fn hints(mut self, hints: &'a [&'o str]) -> Self {
        self.hints = hints;
        self
    }

    /// Sizes each segment to its own label plus padding, instead of every
    /// segment to the widest label, so options of different lengths share a
    /// row in a narrow column (a docked Properties tab). Wraps, in order, only
    /// when even the fitted segments don't fit. Off by default.
    pub fn fit_labels(mut self) -> Self {
        self.fit_labels = true;
        self
    }

    /// The track's width with every option on one row, honoring
    /// [`Self::fit_labels`], at `ui`'s current style and zoom: what
    /// [`Self::show`] paints when the column is at least this wide. For a host
    /// deciding whether the toggle fits beside its label or goes under it.
    pub fn one_row_width(&self, ui: &Ui) -> f32 {
        let label_ws = label_widths(ui, self.options);
        if self.fit_labels {
            label_ws
                .iter()
                .map(|w| w + 2.0 * seg_pad(ui))
                .fold(0.0_f32, |x, w| x + w)
                + 2.0 * INNER_PAD
        } else {
            let widest = label_ws.iter().copied().fold(0.0_f32, f32::max);
            (widest + 2.0 * seg_pad(ui)) * self.options.len() as f32 + 2.0 * INNER_PAD
        }
    }

    /// Draws the toggle and writes the chosen value; see [`choice_toggle`].
    pub fn show(self, ui: &mut Ui) -> Response {
        show(ui, self.current, self.options, self.fit_labels, self.hints)
    }
}

/// Each option's label width in the toggle's font.
fn label_widths<T>(ui: &Ui, options: &[(T, &str)]) -> Vec<f32> {
    let font = egui::TextStyle::Button.resolve(ui.style());
    options
        .iter()
        .map(|(_, label)| {
            ui.painter()
                .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
        .collect()
}

/// Places `widths` (each a segment's own width) left to right in rows no wider
/// than `usable`, in order, starting a new row when the next one doesn't fit.
/// A segment wider than `usable` gets a row of its own, narrowed to `usable`.
/// Returns each segment's (row, x offset, width) and the widest row's width.
fn pack_rows(widths: &[f32], usable: f32) -> (Vec<(usize, f32, f32)>, f32) {
    let mut placed = Vec::with_capacity(widths.len());
    let (mut row, mut x, mut widest) = (0usize, 0.0_f32, 0.0_f32);
    for &w in widths {
        if x > 0.0 && x + w > usable + 0.01 {
            row += 1;
            x = 0.0;
        }
        let w = w.min(usable.max(0.0));
        placed.push((row, x, w));
        x += w;
        widest = widest.max(x);
    }
    (placed, widest)
}

fn show<T: PartialEq + Clone>(
    ui: &mut Ui,
    current: &mut T,
    options: &[(T, &str)],
    fit_labels: bool,
    hints: &[&str],
) -> Response {
    let enabled = ui.is_enabled();
    // One row is the shared row-control height, inner padding included (Chris,
    // 2026-12-12): the segments are that less the padding on each side.
    let font = crate::spacing::row_text_font(ui);
    let height = crate::spacing::row_control_height(ui, &font) - 2.0 * INNER_PAD;

    let ChoiceColors {
        track: track_fill,
        chip: chip_fill,
        chip_stroke,
        chosen_ink,
        idle_ink,
        hover_ink,
        ring,
    } = choice_colors(ui);

    let label_ws = label_widths(ui, options);
    let available = ui.available_width();

    // Each segment's rect, relative to the track's inner top-left corner.
    let (track_w, track_h, local): (f32, f32, Vec<Rect>) = if fit_labels {
        let widths: Vec<f32> = label_ws.iter().map(|w| w + 2.0 * seg_pad(ui)).collect();
        let usable = if available.is_finite() {
            (available - 2.0 * INNER_PAD).max(0.0)
        } else {
            f32::INFINITY
        };
        let (placed, widest_row) = pack_rows(&widths, usable);
        let rows = placed.last().map_or(1, |p| p.0 + 1);
        let local = placed
            .iter()
            .map(|&(row, x, w)| {
                Rect::from_min_size(Pos2::new(x, height * row as f32), Vec2::new(w, height))
            })
            .collect();
        (
            widest_row + 2.0 * INNER_PAD,
            height * rows as f32 + 2.0 * INNER_PAD,
            local,
        )
    } else {
        let widest = label_ws.iter().copied().fold(0.0_f32, f32::max);
        let segment_w = widest + 2.0 * seg_pad(ui);
        let natural = segment_w * options.len() as f32 + 2.0 * INNER_PAD;
        let track_w = if available.is_finite() {
            natural.min(available)
        } else {
            natural
        };
        let plan = plan_rows(options.len(), segment_w, track_w);
        let rows = plan.rows.max(1);
        let seg_w = (track_w - 2.0 * INNER_PAD) / plan.per_row as f32;
        let local = (0..options.len())
            .map(|index| {
                let (row, col) = (index / plan.per_row, index % plan.per_row);
                Rect::from_min_size(
                    Pos2::new(seg_w * col as f32, height * row as f32),
                    Vec2::new(seg_w, height),
                )
            })
            .collect();
        (track_w, height * rows as f32 + 2.0 * INNER_PAD, local)
    };

    let (track, mut response) = ui.allocate_exact_size(Vec2::new(track_w, track_h), Sense::hover());
    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };

    ui.painter()
        .rect_filled(track, CornerRadius::same(5), fade(track_fill));

    let mut chosen = None;
    for (index, (value, label)) in options.iter().enumerate() {
        let rect =
            local[index].translate(Vec2::new(track.left() + INNER_PAD, track.top() + INNER_PAD));
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let seg = ui.interact(rect, response.id.with(("choice_segment", index)), sense);
        let selected = value == current;
        seg.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, selected, *label));
        let seg = match hints.get(index) {
            Some(hint) if !hint.is_empty() => {
                use crate::tooltips::ResponseTooltipExt as _;
                seg.hover_hint(*hint)
            }
            _ => seg,
        };
        if enabled && seg.clicked() {
            chosen = Some(value.clone());
        }
        if selected {
            // The picked part sits 1 point inside the frame (the segments are
            // INNER_PAD, 2, in), so it grows out by 1 on every side.
            let chip = rect.expand(1.0);
            ui.painter()
                .rect_filled(chip, CornerRadius::same(4), fade(chip_fill));
            if chip_stroke.width > 0.0 {
                ui.painter().rect_stroke(
                    chip,
                    CornerRadius::same(4),
                    chip_stroke,
                    StrokeKind::Inside,
                );
            }
        }
        let ink = if selected {
            chosen_ink
        } else if enabled && seg.hovered() {
            hover_ink
        } else {
            idle_ink
        };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            font.clone(),
            fade(ink),
        );
        if enabled && seg.has_focus() {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0, ring),
                StrokeKind::Inside,
            );
        }
    }
    // One frame around the whole control, the number field's 1 point line,
    // drawn last (Chris, 2026-12-12).
    ui.painter().rect_stroke(
        track,
        CornerRadius::same(5),
        Stroke::new(1.0, crate::sketch::control_line(ui)),
        StrokeKind::Inside,
    );
    if let Some(value) = chosen {
        if *current != value {
            *current = value;
            response.mark_changed();
        }
    }
    response
}

// ---------------------------------------------------------------------------
// Icon segments (SDB TASK-488 step 6)
// ---------------------------------------------------------------------------

/// Width of one icon segment at scale 1, in points.
const ICON_SEGMENT_W: f32 = 26.0;
/// Height of one icon segment at scale 1, in points.
const ICON_SEGMENT_H: f32 = 20.0;
/// Side of the icon inside a segment at scale 1, in points.
const ICON_SIDE: f32 = 16.0;

/// One icon segment: its value, the hover hint that names it (also its
/// accessibility label), and how to paint its icon in a square in a colour.
pub struct IconChoice<'a, T> {
    pub value: T,
    pub hint: &'a str,
    pub icon: &'a dyn Fn(&egui::Painter, Rect, Color32),
}

/// The size of an icon choice toggle with `count` segments at `scale`
/// (1.0 = points): 26 x 20 per segment plus the 2 pt inner pad, so two
/// segments are 56 x 24.
pub fn icon_choice_toggle_size(count: usize, scale: f32) -> Vec2 {
    Vec2::new(
        ICON_SEGMENT_W * count as f32 + 2.0 * INNER_PAD,
        ICON_SEGMENT_H + 2.0 * INNER_PAD,
    ) * scale
}

/// The scale of an icon choice toggle drawn in `rect` with `count` segments:
/// its width over the natural width (26 per segment plus the pad). A rect
/// taller than the natural 24 (the Library Manager's 28, to line up with the
/// buttons beside it) keeps the scale and gives the segments the extra height.
fn icon_choice_scale(rect: Rect, count: usize) -> f32 {
    rect.width() / icon_choice_toggle_size(count.max(1), 1.0).x
}

/// The segment rects of an icon choice toggle drawn in `rect` with `count`
/// segments, left to right.
pub fn icon_choice_segments(rect: Rect, count: usize) -> Vec<Rect> {
    let scale = icon_choice_scale(rect, count);
    let pad = INNER_PAD * scale;
    let seg_w = (rect.width() - 2.0 * pad) / count.max(1) as f32;
    (0..count)
        .map(|index| {
            Rect::from_min_size(
                Pos2::new(rect.left() + pad + seg_w * index as f32, rect.top() + pad),
                Vec2::new(seg_w, rect.height() - 2.0 * pad),
            )
        })
        .collect()
}

/// [`choice_toggle`] with icons in place of words, drawn in `rect` (size it
/// with [`icon_choice_toggle_size`]; the scale is `rect`'s width over the
/// natural width, and a taller rect grows the icons by half the extra).
/// Same track, chip, inks, focus ring and keys as the word form; each
/// segment names itself with its hover hint, which goes through the app-wide
/// tooltip switch. The response is `changed()` on the frame the value changed.
pub fn icon_choice_toggle<T: PartialEq + Clone>(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    current: &mut T,
    options: &[IconChoice<'_, T>],
) -> Response {
    use crate::tooltips::ResponseTooltipExt as _;
    let enabled = ui.is_enabled();
    let colors = choice_colors(ui);
    let scale = icon_choice_scale(rect, options.len());
    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
    let mut response = ui.interact(rect, id, Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(
        rect,
        CornerRadius::same((5.0 * scale).round() as u8),
        fade(colors.track),
    );
    let chip_radius = CornerRadius::same((4.0 * scale).round() as u8);
    let mut chosen = None;
    for (index, (seg_rect, option)) in icon_choice_segments(rect, options.len())
        .into_iter()
        .zip(options)
        .enumerate()
    {
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let seg = ui.interact(seg_rect, id.with(("choice_segment", index)), sense);
        let selected = option.value == *current;
        seg.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, selected, option.hint));
        let seg = seg.hover_hint(option.hint);
        if enabled && seg.clicked() {
            chosen = Some(option.value.clone());
        }
        if selected {
            // One point inside the frame, as in the word form.
            let chip = seg_rect.expand(1.0);
            painter.rect_filled(chip, chip_radius, fade(colors.chip));
            if colors.chip_stroke.width > 0.0 {
                painter.rect_stroke(chip, chip_radius, colors.chip_stroke, StrokeKind::Inside);
            }
        }
        let ink = if selected {
            colors.chosen_ink
        } else if enabled && seg.hovered() {
            colors.hover_ink
        } else {
            colors.idle_ink
        };
        let extra = (seg_rect.height() - ICON_SEGMENT_H * scale).max(0.0);
        let icon = Rect::from_center_size(
            seg_rect.center(),
            Vec2::splat(ICON_SIDE * scale + extra / 2.0),
        );
        (option.icon)(&painter, icon, fade(ink));
        if enabled && seg.has_focus() {
            painter.rect_stroke(
                seg_rect,
                chip_radius,
                Stroke::new(1.0, colors.ring),
                StrokeKind::Inside,
            );
        }
    }
    // The same frame as the word form, drawn last.
    painter.rect_stroke(
        rect,
        CornerRadius::same((5.0 * scale).round() as u8),
        Stroke::new(1.0, crate::sketch::control_line(ui)),
        StrokeKind::Inside,
    );
    if let Some(value) = chosen {
        if *current != value {
            *current = value;
            response.mark_changed();
        }
    }
    response
}

#[cfg(test)]
mod tests {
    /// A context at the app's Body size (100% text), not egui's own default.
    fn test_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        ctx
    }

    use super::*;

    /// Words or icons, the control wears the number field's 1 point line, and
    /// nothing is painted over it (Chris, 2026-12-12).
    #[test]
    fn both_forms_paint_one_frame_around_the_whole_control_last() {
        let ctx = test_ctx();
        let blank = |_: &egui::Painter, _: Rect, _: Color32| {};
        for icons in [false, true] {
            let mut rect = Rect::NOTHING;
            let mut line = Color32::TRANSPARENT;
            let mut draw = |ui: &mut Ui| {
                line = crate::sketch::control_line(ui);
                let mut current = 1;
                rect = if icons {
                    let at = Rect::from_min_size(Pos2::ZERO, icon_choice_toggle_size(2, 1.0));
                    let option = |value| IconChoice {
                        value,
                        hint: "View",
                        icon: &blank,
                    };
                    let id = egui::Id::unique("icons");
                    icon_choice_toggle(ui, at, id, &mut current, &[option(0), option(1)]).rect
                } else {
                    show(ui, &mut current, &[(0, "Off"), (1, "On")], false, &[]).rect
                };
            };
            ctx.run_ui(Default::default(), |ui| draw(ui))
                .drop_without_applying_deltas();
            let out = crate::layout_output(ctx.run_ui(Default::default(), |ui| draw(ui)));
            let Some(egui::Shape::Rect(last)) = out.shapes.last().map(|s| &s.shape) else {
                panic!("icons {icons}: the last shape is not a rectangle");
            };
            assert_eq!(last.rect, rect, "icons {icons}");
            assert_eq!(last.stroke, Stroke::new(1.0, line), "icons {icons}");
        }
    }

    #[test]
    fn selected_segment_uses_the_theme_accent_fill() {
        let ctx = test_ctx();
        ctx.set_visuals(egui::Visuals::dark());
        let expected = crate::interface_tokens::InterfaceColors::DARK.pill_active;
        let mut value = 1u8;
        let output = crate::layout_output(ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 100.0))),
                ..Default::default()
            },
            |ui| {
                let _ = choice_toggle(ui, &mut value, &[(0u8, "One"), (1u8, "Two")]);
            },
        ));
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape,
            egui::Shape::Rect(rect) if rect.fill == expected
        )));
    }

    #[test]
    fn everything_fits_on_one_row_when_there_is_room() {
        assert_eq!(
            plan_rows(3, 60.0, 300.0),
            RowPlan {
                per_row: 3,
                rows: 1
            }
        );
    }

    #[test]
    fn too_wide_options_wrap_into_equal_rows() {
        // Four 60pt segments in 130pt: two fit a row, so two rows of two.
        assert_eq!(
            plan_rows(4, 60.0, 130.0),
            RowPlan {
                per_row: 2,
                rows: 2
            }
        );
        // Five in 130pt: two fit, so three rows, spread as evenly as possible.
        let p = plan_rows(5, 60.0, 130.0);
        assert_eq!(p.rows, 3);
        assert_eq!(p.per_row, 2);
    }

    #[test]
    fn a_hopelessly_narrow_track_stacks_one_per_row() {
        assert_eq!(
            plan_rows(3, 100.0, 20.0),
            RowPlan {
                per_row: 1,
                rows: 3
            }
        );
    }

    /// Every shape a choice toggle paints, as text, in a column `width` wide.
    fn record_at(width: f32, labels: &[&str], fit: bool, dark: bool) -> (Vec<String>, Rect) {
        let ctx = test_ctx();
        ctx.set_visuals(if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        });
        let options: Vec<(usize, &str)> = labels.iter().copied().enumerate().collect();
        let mut value = 1usize;
        let mut rect = Rect::NOTHING;
        let output = crate::layout_output(ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                ..Default::default()
            },
            |ui| {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(
                    Pos2::new(10.0, 10.0),
                    Vec2::new(width, 150.0),
                )));
                rect = if fit {
                    ChoiceToggle::new(&mut value, &options)
                        .fit_labels()
                        .show(&mut child)
                        .rect
                } else {
                    // Existing callers' path, unchanged.
                    choice_toggle(&mut child, &mut value, &options).rect
                };
            },
        ));
        let mut lines = Vec::new();
        for clipped in &output.shapes {
            match &clipped.shape {
                egui::Shape::Rect(r) => lines.push(format!(
                    "rect {:?} r{} fill {:?} stroke {} {:?}",
                    r.rect, r.corner_radius.nw, r.fill, r.stroke.width, r.stroke.color
                )),
                egui::Shape::Text(t) => lines.push(format!(
                    "text {:?} at {:?} {:?}",
                    t.galley.text(),
                    t.pos,
                    t.fallback_color
                )),
                other => lines.push(format!("{other:?}")),
            }
        }
        (lines, rect)
    }

    fn label_rows(lines: &[String]) -> Vec<String> {
        lines
            .iter()
            .filter(|l| l.starts_with("text"))
            .cloned()
            .collect()
    }

    /// The default look, recorded before `fit_labels` existed: equal-width
    /// segments, in a wide column and wrapped in a narrow one, dark and light.
    #[test]
    fn the_default_toggle_paints_its_recorded_shapes() {
        let mut got = String::new();
        for dark in [true, false] {
            for width in [300.0, 120.0] {
                let (lines, rect) =
                    record_at(width, &["Normal", "Calligraphy", "On paper"], false, dark);
                got += &format!(
                    "== dark {dark} width {width} -> {rect:?}\n{}\n",
                    lines.join("\n")
                );
            }
        }
        let want = include_str!("choice_toggle_paint_record.txt");
        if got.replace("\r\n", "\n") != want.replace("\r\n", "\n") {
            let path = std::env::temp_dir().join("choice_toggle_paint_record.got.txt");
            std::fs::write(&path, &got).ok();
            panic!(
                "the choice toggle paints differently; got written to {}",
                path.display()
            );
        }
    }

    #[test]
    fn fit_labels_puts_two_labels_of_different_lengths_on_one_row_where_equal_widths_wrap() {
        let labels = ["Normal", "Calligraphy"];
        // The width the two fitted segments need, side by side.
        let (_, fitted) = record_at(400.0, &labels, true, true);
        let width = fitted.width();
        let (_, equal) = record_at(width, &labels, false, true);
        let (lines, fit) = record_at(width, &labels, true, true);
        assert_eq!(fit.height(), fitted.height(), "one row: {fit:?}");
        assert!(
            equal.height() > fit.height() + 10.0,
            "equal widths wrap: {equal:?}"
        );
        assert!(fit.width() <= width + 0.01, "{fit:?} in {width}");
        assert_eq!(label_rows(&lines).len(), 2);
        // A 230 px column holds them on one row as well.
        let (_, column) = record_at(230.0, &labels, true, true);
        assert_eq!(column.height(), fitted.height(), "one row at 230 px");
    }

    #[test]
    fn one_row_width_is_the_painted_one_row_width_with_fit_labels_on_and_off() {
        let options = [(0u8, "On paper"), (1u8, "Real size"), (2u8, "Calligraphy")];
        for zoom in [1.0, 1.25] {
            for fit in [false, true] {
                let ctx = test_ctx();
                ctx.set_zoom_factor(zoom);
                let mut value = 0u8;
                let (mut predicted, mut painted, mut row_h) = (0.0, Rect::NOTHING, 0.0);
                let _ = crate::layout_output(ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 200.0))),
                        ..Default::default()
                    },
                    |ui| {
                        let toggle = ChoiceToggle::new(&mut value, &options);
                        let toggle = if fit { toggle.fit_labels() } else { toggle };
                        predicted = toggle.one_row_width(ui);
                        row_h = crate::spacing::ROW_CONTROL_HEIGHT;
                        painted = toggle.show(ui).rect;
                    },
                ));
                assert_eq!(painted.width(), predicted, "zoom {zoom} fit {fit}");
                assert_eq!(painted.height(), row_h, "one row at zoom {zoom} fit {fit}");
            }
        }
    }

    /// Hovers segment `hover` (of three, the third without a hint) for a
    /// second and returns every text painted in the tooltip layer.
    fn tooltip_texts(hints: &[&str], hover: usize) -> Vec<String> {
        let ctx = test_ctx();
        ctx.set_visuals(egui::Visuals::dark());
        let options = [(0u8, "Ortho"), (1u8, "Polar"), (2u8, "Free")];
        let mut value = 0u8;
        let mut rect = Rect::NOTHING;
        let mut tips = Vec::new();
        for frame in 0..30 {
            let events = if frame == 1 {
                let seg_w = (rect.width() - 2.0 * INNER_PAD) / 3.0;
                let x = rect.left() + INNER_PAD + seg_w * (hover as f32 + 0.5);
                vec![egui::Event::PointerMoved(Pos2::new(x, rect.center().y))]
            } else {
                Vec::new()
            };
            let out = ctx.run_ui(
                egui::RawInput {
                    time: Some(frame as f64 * 0.1),
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    rect = ChoiceToggle::new(&mut value, &options)
                        .hints(hints)
                        .show(ui)
                        .rect;
                },
            );
            // The visible tooltip areas this frame, by their rects.
            let tooltip_rects: Vec<Rect> = ctx.memory(|m| {
                m.areas()
                    .visible_layer_ids()
                    .into_iter()
                    .filter(|l| l.order == egui::Order::Tooltip)
                    .filter_map(|l| m.area_rect(l.id))
                    .collect()
            });
            tips = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => {
                        let at = t.visual_bounding_rect();
                        tooltip_rects
                            .iter()
                            .any(|r| r.contains_rect(at))
                            .then(|| t.galley.text().to_owned())
                    }
                    _ => None,
                })
                .collect();
            out.drop_without_applying_deltas();
        }
        tips
    }

    #[test]
    fn hovering_a_segment_shows_its_own_hint_in_the_tooltip_layer() {
        let hints = ["Ortho (F8)", "Polar (F10)"];
        assert_eq!(tooltip_texts(&hints, 0), vec!["Ortho (F8)".to_owned()]);
        assert_eq!(tooltip_texts(&hints, 1), vec!["Polar (F10)".to_owned()]);
        // The third option has no entry: no hint.
        assert!(tooltip_texts(&hints, 2).is_empty());
        // No hints at all: nothing in the tooltip layer.
        assert!(tooltip_texts(&[], 1).is_empty());
    }

    #[test]
    fn fit_labels_sizes_each_segment_to_its_own_label() {
        let (lines, rect) = record_at(400.0, &["Normal", "Calligraphy"], true, true);
        // The chosen segment (index 1, the longer label) is the only chip.
        let chip = lines
            .iter()
            .find(|l| l.starts_with("rect") && l.contains(" r4 "))
            .expect("a chip");
        let short_w = rect.width() - 2.0 * INNER_PAD - chip_width(chip);
        assert!(chip_width(chip) > short_w + 20.0, "{chip} in {rect:?}");
    }

    fn chip_width(line: &str) -> f32 {
        // "rect [[x0 y0] - [x1 y1]] ..."
        let nums: Vec<f32> = line
            .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .filter_map(|s| s.parse().ok())
            .collect();
        nums[2] - nums[0]
    }

    #[test]
    fn fit_labels_still_wraps_when_even_fitted_segments_do_not_fit() {
        let (_, one) = record_at(400.0, &["Normal", "Calligraphy"], true, true);
        let (lines, narrow) = record_at(one.width() - 10.0, &["Normal", "Calligraphy"], true, true);
        assert!(
            narrow.height() > one.height() + 10.0,
            "two rows: {narrow:?}"
        );
        assert!(narrow.width() <= one.width() - 10.0 + 0.01);
        assert_eq!(label_rows(&lines).len(), 2);
    }

    #[test]
    fn no_options_means_no_rows() {
        assert_eq!(plan_rows(0, 50.0, 200.0).rows, 0);
    }

    fn frame(ctx: &egui::Context, value: &mut u8, events: Vec<egui::Event>) -> Response {
        let mut out = None;
        ctx.run_ui(
            egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 100.0))),
                ..Default::default()
            },
            |ui| {
                out = Some(choice_toggle(
                    ui,
                    value,
                    &[(0u8, "One"), (1u8, "Two"), (2u8, "Three")],
                ));
            },
        )
        .drop_without_applying_deltas();
        out.expect("ran")
    }

    #[test]
    fn a_click_on_another_segment_changes_the_value() {
        let ctx = test_ctx();
        let mut value = 0u8;
        // Learn the layout, then click the middle of the track: the second segment.
        let probe = frame(&ctx, &mut value, vec![]);
        let at = probe.rect.center();
        frame(&ctx, &mut value, vec![egui::Event::PointerMoved(at)]);
        let mut changed = false;
        for pressed in [true, false] {
            let r = frame(
                &ctx,
                &mut value,
                vec![egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            changed |= r.changed();
        }
        assert_eq!(value, 1);
        assert!(changed);
    }

    /// SDB TASK-488 step 6: two icon segments are 56 x 24, the chosen one on
    /// the theme's blue chip, and a click on the other picks it.
    #[test]
    fn icon_segments_are_56_wide_and_a_click_picks_one() {
        assert_eq!(icon_choice_toggle_size(2, 1.0), Vec2::new(56.0, 24.0));
        let rect = Rect::from_min_size(Pos2::new(20.0, 10.0), icon_choice_toggle_size(2, 1.25));
        let segments = icon_choice_segments(rect, 2);
        assert!((segments[0].width() - 32.5).abs() < 1e-3);
        assert!((segments[1].right() - (rect.right() - 2.5)).abs() < 1e-3);

        let ctx = test_ctx();
        ctx.set_visuals(egui::Visuals::dark());
        let mut value = 0u8;
        let run = |value: &mut u8, events: Vec<egui::Event>| {
            let mut changed = false;
            let out = ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 100.0))),
                    ..Default::default()
                },
                |ui| {
                    let paint = |p: &egui::Painter, r: Rect, c: Color32| {
                        p.rect_filled(r, 0.0, c);
                    };
                    changed = icon_choice_toggle(
                        ui,
                        rect,
                        egui::Id::unique("icon_toggle_test"),
                        value,
                        &[
                            IconChoice {
                                value: 0u8,
                                hint: "A",
                                icon: &paint,
                            },
                            IconChoice {
                                value: 1u8,
                                hint: "B",
                                icon: &paint,
                            },
                        ],
                    )
                    .changed();
                },
            );
            let blue = crate::interface_tokens::InterfaceColors::DARK.pill_active;
            let chip = out.shapes.iter().find_map(|c| match &c.shape {
                egui::Shape::Rect(r) if r.fill == blue => Some(r.rect),
                _ => None,
            });
            out.drop_without_applying_deltas();
            (changed, chip)
        };
        let (_, chip) = run(&mut value, vec![]);
        assert_eq!(
            chip,
            Some(segments[0].expand(1.0)),
            "the picked part sits 1 point inside the frame"
        );
        let at = segments[1].center();
        run(&mut value, vec![egui::Event::PointerMoved(at)]);
        let mut changed = false;
        for pressed in [true, false] {
            changed |= run(
                &mut value,
                vec![egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            )
            .0;
        }
        assert!(changed && value == 1);
        assert_eq!(run(&mut value, vec![]).1, Some(segments[1].expand(1.0)));
    }
}
