//! The shared row button (Chris, 2026-12-12, item 18): a push button that sits
//! in a row beside fields and dropdowns. It is `ROW_CONTROL_HEIGHT` tall, sets
//! its label in the shared row text size, centres the label by its lowercase
//! middle (see `text_centre`), and keeps real padding at each side. Footer
//! buttons are a separate, taller control.

use egui::{Color32, Response, Sense, Ui, Vec2};

/// Padding between the button's edge and its label, per side, in points at
/// 100% text. It scales with the text (see [`side_pad`]).
pub const ROW_BUTTON_SIDE_PAD: f32 = 12.0;

/// The corner radius of a row button at 100% text, in points.
pub const ROW_BUTTON_RADIUS: f32 = 5.0;

/// The side padding at `ui`'s text scale.
fn side_pad(ui: &Ui) -> f32 {
    ROW_BUTTON_SIDE_PAD * crate::theme::current_text_scale(ui)
}

/// The button's size for `label`: the shared row height, and the label's width
/// plus the padding on both sides (never narrower than that).
pub fn row_button_size(ui: &Ui, label: &str) -> Vec2 {
    let font = crate::spacing::row_text_font(ui);
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    Vec2::new(
        text_w + 2.0 * side_pad(ui),
        crate::spacing::row_control_height(ui, &font),
    )
}

/// A row button labelled `label`. Its response is `clicked()` on a click, and
/// it takes no clicks while disabled.
pub fn row_button(ui: &mut Ui, label: &str) -> Response {
    let width = row_button_size(ui, label).x;
    paint(ui, label, width, ui.is_enabled(), None)
}

/// A row button labelled `label`, `width` points wide (never narrower than
/// [`row_button_size`]). The label stays centred. Same look and clicks as
/// [`row_button`].
pub fn row_button_wide(ui: &mut Ui, label: &str, width: f32) -> Response {
    let natural = row_button_size(ui, label).x;
    paint(ui, label, width.max(natural), ui.is_enabled(), None)
}

/// How a leading icon is drawn: into the rect it is given, in the colour of
/// the button's text.
pub type IconPaint<'a> = &'a dyn Fn(&egui::Painter, egui::Rect, Color32);

/// The gap between a leading icon and the label, at the current text scale.
fn icon_gap(ui: &Ui) -> f32 {
    4.0 * crate::theme::current_text_scale(ui)
}

/// The size of a row button with a leading icon `icon_side` points square.
pub fn row_button_icon_size(ui: &Ui, label: &str, icon_side: f32) -> Vec2 {
    let base = row_button_size(ui, label);
    Vec2::new(base.x + icon_side + icon_gap(ui), base.y)
}

/// A row button with `icon` (a square `icon_side` points wide) left of its
/// label: the same height, padding, corner, and states as [`row_button`], the
/// icon and the label centred together. Meant for the Add buttons.
pub fn row_button_with_icon(
    ui: &mut Ui,
    label: &str,
    icon_side: f32,
    icon: IconPaint<'_>,
) -> Response {
    let width = row_button_icon_size(ui, label, icon_side).x;
    paint(ui, label, width, ui.is_enabled(), Some((icon_side, icon)))
}

/// The row button at `width`, drawn enabled or not, with `icon` if given.
fn paint(
    ui: &mut Ui,
    label: &str,
    width: f32,
    enabled: bool,
    icon: Option<(f32, IconPaint<'_>)>,
) -> Response {
    let height = row_button_size(ui, label).y;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let state = if !enabled {
            &visuals.widgets.noninteractive
        } else if response.is_pointer_button_down_on() {
            &visuals.widgets.active
        } else if response.hovered() {
            &visuals.widgets.hovered
        } else {
            &visuals.widgets.inactive
        };
        let radius = egui::CornerRadius::same(
            (ROW_BUTTON_RADIUS * crate::theme::current_text_scale(ui)).round() as u8,
        );
        ui.painter().rect_filled(rect, radius, state.weak_bg_fill);
        let ink = if enabled {
            state.fg_stroke.color
        } else {
            visuals.weak_text_color()
        };
        let font = crate::spacing::row_text_font(ui);
        let galley = ui
            .painter()
            .layout_no_wrap(label.to_owned(), font.clone(), ink);
        // The lowercase middle, not the line box, sits on the button's middle.
        let top = crate::text_centre::line_top_for_lowercase_middle(ui, &font, rect.center().y);
        let lead = icon.map_or(0.0, |(side, _)| side + icon_gap(ui));
        let left = rect.center().x - (galley.size().x + lead) / 2.0 + lead;
        ui.painter().galley(egui::pos2(left, top), galley, ink);
        if let Some((side, paint_icon)) = icon {
            let at = egui::pos2(left - lead, rect.center().y - side / 2.0);
            paint_icon(
                ui.painter(),
                egui::Rect::from_min_size(at, Vec2::splat(side)),
                ink,
            );
        }
        // The 1 point outline is painted last, so the label never covers it.
        ui.painter().rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, crate::sketch::control_line(ui)),
            egui::StrokeKind::Inside,
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, RawInput, Rect};

    /// One settled frame of a row button at `ppp`, returning the button's rect
    /// and the text's top and the frame's shapes.
    fn frame(ppp: f32, label: &str, enabled: bool) -> (Rect, Vec<egui::epaint::ClippedShape>) {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(ppp);
        let mut rect = Rect::NOTHING;
        let mut shapes = Vec::new();
        for frame in 0..3 {
            let mut out = ctx.run_ui(
                RawInput {
                    time: Some(frame as f64 * 0.05),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        rect = row_button(ui, label).rect;
                    });
                },
            );
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        (rect, shapes)
    }

    #[test]
    fn a_row_button_is_the_shared_row_height_with_padding_each_side() {
        let (rect, _) = frame(1.0, "Apply", true);
        assert_eq!(rect.height(), crate::spacing::ROW_CONTROL_HEIGHT);
        let text_w = {
            let ctx = egui::Context::default();
            let mut w = 0.0;
            let mut out = ctx.run_ui(RawInput::default(), |ui| {
                w = ui
                    .painter()
                    .layout_no_wrap(
                        "Apply".to_owned(),
                        crate::spacing::row_text_font(ui),
                        Color32::WHITE,
                    )
                    .size()
                    .x;
            });
            out.textures_delta.clear();
            w
        };
        assert!(
            rect.width() >= text_w + 2.0 * ROW_BUTTON_SIDE_PAD - 0.01,
            "the label keeps its padding each side"
        );
        assert!(ROW_BUTTON_SIDE_PAD >= 10.0);
        assert_eq!(ROW_BUTTON_SIDE_PAD, 12.0);
    }

    #[test]
    fn a_row_button_centres_its_lowercase_middle_at_every_scale() {
        for ppp in [1.0, 1.25, 1.5] {
            let (rect, shapes) = frame(ppp, "continuous", true);
            let text = shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::epaint::Shape::Text(t) => Some(t.pos.y),
                    _ => None,
                })
                .expect("the label is painted");
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut middle = 0.0;
            let mut out = ctx.run_ui(RawInput::default(), |ui| {
                middle =
                    crate::text_centre::lowercase_middle(ui, &crate::spacing::row_text_font(ui));
            });
            out.textures_delta.clear();
            assert!(
                (text + middle - rect.center().y).abs() <= 0.75,
                "at {ppp}x the lowercase middle is off the centre"
            );
        }
    }

    #[test]
    fn a_row_button_with_an_icon_keeps_the_height_and_puts_the_icon_left_of_the_label() {
        for ppp in [1.0_f32, 1.5] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let drawn = std::cell::Cell::new(None);
            let mut rect = Rect::NOTHING;
            let mut plain = Rect::NOTHING;
            let mut size = Vec2::ZERO;
            let mut shapes = Vec::new();
            for frame in 0..3 {
                let mut out = ctx.run_ui(
                    RawInput {
                        time: Some(f64::from(frame) * 0.05),
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                        ..Default::default()
                    },
                    |ui| {
                        plain = row_button(ui, "Add").rect;
                        size = row_button_icon_size(ui, "Add", 16.0);
                        let paint = |_: &egui::Painter, r: Rect, _: Color32| drawn.set(Some(r));
                        rect = row_button_with_icon(ui, "Add", 16.0, &paint).rect;
                    },
                );
                out.textures_delta.clear();
                shapes = out.shapes;
            }
            assert_eq!(rect.height(), plain.height(), "{ppp}: same height");
            assert!(
                (rect.size() - size).length() < 0.05,
                "{ppp}: the size the part reports"
            );
            assert!(
                rect.width() > plain.width() + 16.0,
                "{ppp}: room for the icon"
            );
            let icon = drawn.get().expect("the icon is drawn");
            assert_eq!(icon.size(), Vec2::splat(16.0));
            assert!((icon.center().y - rect.center().y).abs() < 0.01);
            let label = shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::epaint::Shape::Text(t) if t.galley.text() == "Add" => Some(t.pos.x),
                    _ => None,
                })
                .last()
                .expect("the label is painted");
            assert!(icon.right() < label, "{ppp}: the icon is left of the label");
            assert!(
                icon.left() >= rect.left() + 8.0,
                "{ppp}: and inside the padding"
            );
        }
    }

    #[test]
    fn a_disabled_row_button_takes_no_clicks() {
        let ctx = egui::Context::default();
        let mut sensed = true;
        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            ui.add_enabled_ui(false, |ui| {
                sensed = row_button(ui, "Apply").clicked();
            });
        });
        out.textures_delta.clear();
        assert!(!sensed);
    }
}

#[cfg(test)]
mod text_scale_tests {
    //! At 150% text, a field, a dropdown, a row button and a choice switch grow
    //! together, stay the same height, and clip none of their text (Chris,
    //! 2026-12-12: the row controls share one height and one text style).
    use super::*;
    use egui::{Pos2, RawInput, Rect};

    /// Body and Button text at `scale`, as the Text Size setting applies it.
    fn scale_text(ctx: &egui::Context, scale: f32) {
        ctx.all_styles_mut(|style| {
            for text_style in [egui::TextStyle::Body, egui::TextStyle::Button] {
                if let Some(font) = style.text_styles.get_mut(&text_style) {
                    font.size *= scale;
                }
            }
        });
    }

    /// Lays out the four controls in one row, each in its own scope so its rect
    /// is its own, and returns the four rects in order: field, text field,
    /// dropdown, row button, choice switch.
    fn row(scale: f32) -> Vec<Rect> {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        scale_text(&ctx, scale);
        let mut found = Vec::new();
        for frame in 0..3 {
            found.clear();
            let mut out = ctx.run_ui(
                RawInput {
                    time: Some(frame as f64 * 0.05),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    ui.horizontal(|ui| {
                        let mut number = 0.4;
                        let mut text = "continuous".to_owned();
                        let mut choice = 0usize;
                        let number_rect =
                            crate::value_field::NumberField::new(&mut number, 0.0..=1.0)
                                .id(egui::Id::unique("scale_number"))
                                .width(80.0)
                                .show_edit(ui)
                                .response
                                .rect;
                        let text_rect = crate::value_field::ValueField::singleline(&mut text)
                            .with(|e| e.id(egui::Id::unique("scale_text")).desired_width(80.0))
                            .show(ui)
                            .response
                            .response
                            .rect;
                        let dropdown_rect =
                            crate::dropdown::Dropdown::new(egui::Id::unique("scale_dropdown"))
                                .option("Grey")
                                .option("Near-black")
                                .selected(Some(0))
                                .show(ui)
                                .response
                                .rect;
                        let button_rect = row_button(ui, "Apply").rect;
                        let options = [(0usize, "Grey"), (1usize, "Near-black")];
                        let choice_rect = ui
                            .scope(|ui| {
                                crate::choice_toggle::choice_toggle(ui, &mut choice, &options).rect
                            })
                            .response
                            .rect;
                        found.extend([
                            number_rect,
                            text_rect,
                            dropdown_rect,
                            button_rect,
                            choice_rect,
                        ]);
                    });
                },
            );
            out.textures_delta.clear();
        }
        found
    }

    #[test]
    fn the_row_controls_grow_together_at_150_percent_and_stay_equal() {
        let base = row(1.0);
        let big = row(1.5);
        let base_h = base[0].height();
        let big_h = big[0].height();
        assert!(
            big_h > base_h,
            "the row grows with the text: {base_h} to {big_h}"
        );
        for (name, rect) in ["field", "text field", "dropdown", "row button", "choice"]
            .iter()
            .zip(&big)
        {
            assert_eq!(rect.height(), big_h, "{name} matches the field at 150%");
        }
    }

    #[test]
    fn the_row_controls_clip_nothing_at_150_percent() {
        for rect in row(1.5) {
            assert!(rect.width() > 0.0 && rect.height() > 0.0, "{rect:?}");
        }
    }
}

#[cfg(test)]
mod scale_tests {
    //! The painted row button at 100% and 150% text: the label keeps 12 and 18
    //! points of padding each side, the corner scales (5 at 100%), and the
    //! outline is the last shape painted.
    use super::*;
    use egui::epaint::{RectShape, Shape};
    use egui::{Pos2, RawInput, Rect};

    fn painted(pct: u16) -> (Rect, Vec<egui::epaint::ClippedShape>) {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(pct));
        let mut rect = Rect::NOTHING;
        let mut shapes = Vec::new();
        for frame in 0..3 {
            let mut out = ctx.run_ui(
                RawInput {
                    time: Some(frame as f64 * 0.05),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    rect = row_button(ui, "Apply").rect;
                },
            );
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        (rect, shapes)
    }

    #[test]
    fn the_row_button_pads_and_rounds_with_the_text_scale() {
        for (pct, pad, radius) in [(100_u16, 12.0_f32, 5_u8), (150, 18.0, 8)] {
            let (rect, shapes) = painted(pct);
            let label_left = shapes
                .iter()
                .find_map(|c| match &c.shape {
                    Shape::Text(t) => Some(t.pos.x),
                    _ => None,
                })
                .expect("the label is painted");
            assert!(
                (label_left - rect.left() - pad).abs() < 0.01,
                "at {pct}%: the label starts {} in, expected {pad}",
                label_left - rect.left()
            );
            let last = match shapes.last().map(|c| &c.shape) {
                Some(Shape::Rect(r)) => r.clone(),
                _ => panic!("at {pct}%: the outline is not the last shape"),
            };
            let RectShape {
                stroke,
                corner_radius,
                ..
            } = last;
            assert_eq!(stroke.width, 1.0, "at {pct}%: the outline is 1 point");
            assert_eq!(corner_radius.nw, radius, "at {pct}%: the corner radius");
        }
    }
}
