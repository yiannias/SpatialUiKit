//! The panel's bottom line (Chris, 2026-12-12, "Command & Status", option A):
//! from the left the prompt, the live coordinates, the scale, and the fold
//! button. The scale and the fold are framed, because anything you can click
//! has a frame; all text is in the command typeface.
//!
//! The scale and fold sit at the right edge and never move: turning the
//! coordinates off (a User Setting) only gives their room to the prompt.

use egui::{Align, Color32, FontId, Layout, Rect, Response, Sense, Ui, UiBuilder, Vec2};

/// The framed scale control's width at 100% text, in points.
pub const SCALE_WIDTH: f32 = 58.0;
/// The framed fold button's width at 100% text, in points.
pub const FOLD_WIDTH: f32 = 21.0;
/// The gap between the line's parts, at 100% text.
pub const LINE_GAP: f32 = 8.0;
/// The least room the prompt keeps, at 100% text, in points.
pub const MIN_PROMPT: f32 = 120.0;
/// How far the readout may shrink to make room, as a fraction of its size.
const SHRINK_FLOOR: f32 = 0.8;

/// Where [`bottom_line`] put each part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BottomLineRects {
    pub prompt: Rect,
    /// `None` when the coordinates are off.
    pub coordinates: Option<Rect>,
    pub scale: Rect,
    pub fold: Rect,
}

/// How much bigger than at 100% text the line's controls are: the row control's
/// own growth (zoom, or large text), and never less than the Text Size.
fn growth(ui: &Ui, height: f32) -> f32 {
    (height / crate::spacing::ROW_CONTROL_HEIGHT).max(crate::theme::current_text_scale(ui))
}

/// Lays out the bottom line across `ui`'s width, one control row tall.
/// `coordinates` is the live readout (`None`: turned off), drawn in the command
/// typeface at `font_size`, shrunk a little if the prompt needs the room and
/// dropped when even that is not enough (see [`MIN_PROMPT`]). Each closure draws into a `Ui` sized to its
/// part: `prompt` gets the room left, `scale` gets [`SCALE_WIDTH`] and `fold`
/// [`FOLD_WIDTH`] (both grown with the text).
pub fn bottom_line(
    ui: &mut Ui,
    coordinates: Option<&str>,
    font_size: f32,
    prompt: impl FnOnce(&mut Ui),
    scale: impl FnOnce(&mut Ui),
    fold: impl FnOnce(&mut Ui),
) -> BottomLineRects {
    layout_bottom_line(
        ui,
        coordinates,
        font_size,
        MIN_PROMPT,
        true,
        prompt,
        scale,
        fold,
    )
}

/// [`bottom_line`] with no fold button: the scale ends at the line's
/// right edge, 29 points (the fold's width plus a gap, at 100% text)
/// further right than [`bottom_line`] puts it, and the prompt and the
/// readout share the room the fold had. `prompt_min` is the least room
/// the prompt keeps before the readout shrinks and drops (see
/// [`MIN_PROMPT`]): pass 0 when no prompt is drawn, as a folded panel
/// draws none, so the coordinates keep the whole shared room.
///
/// The returned [`BottomLineRects::fold`] is a zero-width rect at the
/// line's right edge.
pub fn bottom_line_without_fold(
    ui: &mut Ui,
    coordinates: Option<&str>,
    font_size: f32,
    prompt_min: f32,
    prompt: impl FnOnce(&mut Ui),
    scale: impl FnOnce(&mut Ui),
) -> BottomLineRects {
    layout_bottom_line(
        ui,
        coordinates,
        font_size,
        prompt_min,
        false,
        prompt,
        scale,
        |_| {},
    )
}

#[allow(clippy::too_many_arguments)]
fn layout_bottom_line(
    ui: &mut Ui,
    coordinates: Option<&str>,
    font_size: f32,
    prompt_min: f32,
    show_fold: bool,
    prompt: impl FnOnce(&mut Ui),
    scale: impl FnOnce(&mut Ui),
    fold: impl FnOnce(&mut Ui),
) -> BottomLineRects {
    let body = crate::spacing::row_text_font(ui);
    let height = crate::spacing::row_control_height(ui, &body);
    let grow = growth(ui, height);
    let gap = LINE_GAP * grow;
    let (line, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(0.0), height),
        Sense::hover(),
    );
    let fold_w = if show_fold { FOLD_WIDTH * grow } else { 0.0 };
    let fold_rect = Rect::from_min_size(
        egui::pos2(line.right() - fold_w, line.top()),
        Vec2::new(fold_w, height),
    );
    let scale_left = if show_fold {
        fold_rect.left() - gap - SCALE_WIDTH * grow
    } else {
        line.right() - SCALE_WIDTH * grow
    };
    let scale_rect = Rect::from_min_size(
        egui::pos2(scale_left, line.top()),
        Vec2::new(SCALE_WIDTH * grow, height),
    );
    // The prompt and the readout share what is left of the line. The prompt
    // keeps `prompt_min` at least: the readout shrinks (to `SHRINK_FLOOR` of
    // its size) to leave it, and when even that does not fit, it drops out
    // until the panel is wider, rather than becoming too small to read.
    let left_end = scale_rect.left() - 2.0 * gap;
    let shared = (left_end - line.left()).max(0.0);
    let mut coordinate_rect = None;
    let mut prompt_end = left_end;
    if let Some(text) = coordinates.filter(|t| !t.is_empty()) {
        let color = readout_ink(ui);
        let measure = |size: f32| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), FontId::monospace(size), color)
                .size()
                .x
        };
        let natural = measure(font_size);
        let room = shared - 2.0 * gap - prompt_min * grow;
        if natural > 0.0 && room >= natural * SHRINK_FLOOR {
            let size = if natural > room {
                font_size * room / natural
            } else {
                font_size
            };
            let width = measure(size).min(room);
            let rect = Rect::from_min_size(
                egui::pos2(left_end - width, line.top()),
                Vec2::new(width, height),
            );
            paint_coordinates(ui, rect, text, size, color);
            prompt_end = rect.left() - 2.0 * gap;
            coordinate_rect = Some(rect);
        }
    }
    let prompt_rect = Rect::from_min_max(
        line.min,
        egui::pos2(prompt_end.max(line.left()), line.bottom()),
    );
    let part = |ui: &mut Ui, name: &'static str, rect: Rect, run: Box<dyn FnOnce(&mut Ui) + '_>| {
        let mut child = ui.new_child(
            UiBuilder::new()
                .scope_id(ui.scope_id().with(("spatial_ui_kit::bottom_line", name)))
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.set_clip_rect(rect.expand(2.0).intersect(ui.clip_rect()));
        run(&mut child);
    };
    part(ui, "prompt", prompt_rect, Box::new(prompt));
    part(ui, "scale", scale_rect, Box::new(scale));
    part(ui, "fold", fold_rect, Box::new(fold));
    BottomLineRects {
        prompt: prompt_rect,
        coordinates: coordinate_rect,
        scale: scale_rect,
        fold: fold_rect,
    }
}

/// The scale control: a framed dropdown that fills the `Ui` [`bottom_line`]
/// gives it (58 wide), its text in the command typeface. Returns the index
/// chosen this frame. `selected` is the current scale's text; `font_size` is
/// the panel's text size, the one [`bottom_line`] gets.
pub fn scale_dropdown(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    selected: &str,
    options: &[&str],
    font_size: f32,
) -> Option<usize> {
    crate::dropdown::Dropdown::new(id_salt)
        .selected_text(selected)
        .options(options.iter().copied())
        .selected(options.iter().position(|o| *o == selected))
        .width(ui.max_rect().width())
        .font(FontId::monospace(font_size))
        .truncate()
        .show(ui)
        .chosen
}

/// The prompt: a `»` mark, then a text field with no box around it, in the
/// command typeface. Fills the `Ui` it is given. Returns the field's response,
/// for the host's own key handling (Enter runs, Up recalls, and so on).
/// `font_size` is the panel's text size, the one [`bottom_line`] gets.
pub fn command_prompt(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    text: &mut String,
    hint: &str,
    font_size: f32,
) -> Response {
    let font = FontId::monospace(font_size);
    let ink = ui.visuals().text_color();
    let mark = ui.label(
        egui::RichText::new("\u{bb}")
            .font(font.clone())
            .color(crate::manager_window::muted_ink(ui)),
    );
    let width = (ui.max_rect().right() - mark.rect.right() - ui.spacing().item_spacing.x).max(0.0);
    let hint = egui::RichText::new(hint)
        .font(font.clone())
        .color(crate::manager_window::muted_ink(ui));
    let height = ui.max_rect().height();
    crate::value_field::ValueField::singleline(text)
        .bare()
        .with(|edit| {
            edit.id_salt(id_salt)
                .frame(egui::Frame::NONE)
                .font(font)
                .text_color(ink)
                .hint_text(hint)
                .min_size(Vec2::new(width, height))
                .desired_width(width)
        })
        .show(ui)
        .response
        .response
}

/// The ink of the readout: the theme's label text, or the platform's text
/// where the theme publishes none (the built-in Light).
fn readout_ink(ui: &Ui) -> Color32 {
    crate::interface_tokens::theme_colors(ui)
        .map_or_else(|| ui.visuals().text_color(), |c| c.text_label)
}

/// The readout, right-aligned in `rect` and centred by its digits.
fn paint_coordinates(ui: &Ui, rect: Rect, text: &str, size: f32, color: Color32) {
    let font = FontId::monospace(size);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), color);
    let top = crate::text_centre::line_top_for_text(ui, &font, text, rect.center().y);
    let left = rect.right() - galley.size().x;
    ui.painter().galley(egui::pos2(left, top), galley, color);
}

/// The framed fold button, 21 wide and a row control tall: a chevron that
/// points right while the panel is open (it folds the text away to the right)
/// and left while folded. Fills the `Ui` it is given.
pub fn fold_button(ui: &mut Ui, folded: bool) -> Response {
    let rect = ui.max_rect();
    let response = ui.allocate_rect(rect, Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let state = if response.is_pointer_button_down_on() {
            &visuals.widgets.active
        } else if response.hovered() {
            &visuals.widgets.hovered
        } else {
            &visuals.widgets.inactive
        };
        let grow = growth(ui, rect.height());
        let radius =
            egui::CornerRadius::same((crate::row_button::ROW_BUTTON_RADIUS * grow).round() as u8);
        ui.painter().rect_filled(rect, radius, state.weak_bg_fill);
        crate::glyphs::chevron(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(12.0 * grow)),
            if folded {
                crate::glyphs::Dir::Left
            } else {
                crate::glyphs::Dir::Right
            },
            visuals.strong_text_color(),
        );
        // Painted last, so nothing covers the frame.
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
    use egui::{Event, PointerButton, Pos2};

    struct Frame {
        rects: BottomLineRects,
        clicked_fold: bool,
        shapes: Vec<egui::epaint::ClippedShape>,
    }

    fn run(
        ctx: &egui::Context,
        width: f32,
        coordinates: Option<&str>,
        events: Vec<Event>,
        time: f64,
    ) -> Frame {
        let mut rects = None;
        let mut clicked_fold = false;
        let mut out = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 200.0))),
                events,
                ..Default::default()
            },
            |ui| {
                let room = Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(width, 100.0));
                let mut child = ui.new_child(UiBuilder::new().max_rect(room));
                rects = Some(bottom_line(
                    &mut child,
                    coordinates,
                    10.0,
                    |ui| {
                        ui.label("prompt");
                    },
                    |ui| {
                        ui.allocate_exact_size(ui.available_size(), Sense::hover());
                    },
                    |ui| {
                        clicked_fold |= fold_button(ui, false).clicked();
                    },
                ));
            },
        );
        out.textures_delta.clear();
        Frame {
            rects: rects.expect("drawn"),
            clicked_fold,
            shapes: out.shapes,
        }
    }

    fn settled(
        scale_pct: u16,
        width: f32,
        coords: Option<&str>,
    ) -> (egui::Context, BottomLineRects) {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(scale_pct));
        let mut rects = None;
        for i in 0..3 {
            rects = Some(run(&ctx, width, coords, Vec::new(), f64::from(i) * 0.05).rects);
        }
        (ctx, rects.expect("rects"))
    }

    #[test]
    fn the_parts_run_prompt_coordinates_scale_fold_with_the_framed_sizes() {
        let (_, r) = settled(100, 700.0, Some("1500.000, 1000.000 mm"));
        let c = r.coordinates.expect("coordinates are on");
        assert!(r.prompt.right() <= c.left(), "{r:?}");
        assert!(c.right() <= r.scale.left(), "{r:?}");
        assert!(r.scale.right() <= r.fold.left(), "{r:?}");
        assert_eq!(r.scale.size(), egui::vec2(58.0, 22.0));
        assert_eq!(r.fold.size(), egui::vec2(21.0, 22.0));
        assert_eq!(
            r.fold.right(),
            20.0 + 700.0,
            "the fold ends at the line's edge"
        );
        assert_eq!(r.prompt.left(), 20.0);
    }

    #[test]
    fn the_sizes_grow_with_the_text() {
        let (_, r) = settled(150, 900.0, None);
        assert!(r.scale.width() >= 58.0 * 1.5 - 0.5, "{r:?}");
        assert!(r.scale.height() > 22.0);
        assert_eq!(r.scale.height(), r.fold.height());
    }

    #[test]
    fn turning_the_coordinates_off_moves_nothing_but_the_prompts_room() {
        let (_, on) = settled(100, 700.0, Some("1500.000, 1000.000 mm"));
        let (_, off) = settled(100, 700.0, None);
        assert_eq!(off.coordinates, None);
        assert_eq!(on.scale, off.scale);
        assert_eq!(on.fold, off.fold);
        assert_eq!(on.prompt.left(), off.prompt.left());
        assert_eq!(on.prompt.min.y, off.prompt.min.y);
        assert!(off.prompt.right() > on.prompt.right());
    }

    #[test]
    fn the_readout_shrinks_a_little_for_the_prompt_and_drops_when_there_is_no_room() {
        let text = "1500.000, 1000.000 mm";
        let (_, wide) = settled(100, 700.0, Some(text));
        let natural = wide.coordinates.expect("room at 700").width();
        // Room for the prompt's least and a shrunken readout.
        let (_, squeezed) = settled(100, 350.0, Some(text));
        let c = squeezed.coordinates.expect("shrunk, still shown");
        assert!(
            c.width() < natural && c.width() >= natural * 0.8 - 1.0,
            "{c:?}"
        );
        assert!(squeezed.prompt.width() >= MIN_PROMPT - 0.5, "{squeezed:?}");
        // The narrowest panel (340 wide, 30 of it margins): no room, no readout.
        let (_, narrow) = settled(100, 310.0, Some(text));
        assert_eq!(narrow.coordinates, None);
        assert!(narrow.prompt.width() >= MIN_PROMPT - 0.5, "{narrow:?}");
        // Whatever it does, nothing else moves.
        let (_, off) = settled(100, 310.0, None);
        assert_eq!((narrow.scale, narrow.fold), (off.scale, off.fold));
    }

    #[test]
    fn a_press_and_release_on_the_fold_button_clicks_it() {
        let (ctx, r) = settled(100, 700.0, Some("1.0, 2.0 mm"));
        let at = r.fold.center();
        let ev = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        run(
            &ctx,
            700.0,
            Some("1.0, 2.0 mm"),
            vec![Event::PointerMoved(at)],
            1.0,
        );
        run(&ctx, 700.0, Some("1.0, 2.0 mm"), vec![ev(true)], 1.1);
        let f = run(&ctx, 700.0, Some("1.0, 2.0 mm"), vec![ev(false)], 1.2);
        assert!(f.clicked_fold);
    }

    fn run_without_fold(
        ctx: &egui::Context,
        width: f32,
        coordinates: Option<&str>,
        prompt_min: f32,
        time: f64,
    ) -> BottomLineRects {
        let mut rects = None;
        let mut out = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 200.0))),
                ..Default::default()
            },
            |ui| {
                let room = Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(width, 100.0));
                let mut child = ui.new_child(UiBuilder::new().max_rect(room));
                rects = Some(bottom_line_without_fold(
                    &mut child,
                    coordinates,
                    10.0,
                    prompt_min,
                    |ui| {
                        ui.label("prompt");
                    },
                    |ui| {
                        ui.allocate_exact_size(ui.available_size(), Sense::hover());
                    },
                ));
            },
        );
        out.textures_delta.clear();
        rects.expect("drawn")
    }

    fn settled_without_fold(width: f32, coords: Option<&str>, prompt_min: f32) -> BottomLineRects {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let mut rects = None;
        for i in 0..3 {
            rects = Some(run_without_fold(
                &ctx,
                width,
                coords,
                prompt_min,
                f64::from(i) * 0.05,
            ));
        }
        rects.expect("rects")
    }

    #[test]
    fn without_a_fold_the_scale_ends_at_the_lines_right_edge_29_further_right() {
        let (_, with) = settled(100, 700.0, Some("1500.000, 1000.000 mm"));
        let without = settled_without_fold(700.0, Some("1500.000, 1000.000 mm"), MIN_PROMPT);
        // FOLD_WIDTH plus one gap between the scale and the fold.
        assert_eq!(
            without.scale.left() - with.scale.left(),
            FOLD_WIDTH + LINE_GAP
        );
        assert_eq!(without.scale.right(), 20.0 + 700.0);
        assert_eq!(without.fold.width(), 0.0);
        assert_eq!(without.scale.size(), egui::vec2(58.0, 22.0));
    }

    #[test]
    fn with_no_prompt_room_reserved_the_coordinates_survive_a_folded_width() {
        let text = "512.500, 286.250 mm";
        // At this width the prompt's own minimum squeezes the readout
        // out entirely...
        let reserved = settled_without_fold(220.0, Some(text), MIN_PROMPT);
        assert_eq!(reserved.coordinates, None, "{reserved:?}");
        // ...and with no prompt drawn (a folded panel) it stays.
        let folded = settled_without_fold(220.0, Some(text), 0.0);
        let c = folded.coordinates.expect("coordinates survive folding");
        assert!(c.right() <= folded.scale.left(), "{folded:?}");
        assert!(folded.prompt.right() <= c.left(), "{folded:?}");
    }

    #[test]
    fn the_fold_button_has_a_frame() {
        let (ctx, r) = settled(100, 700.0, None);
        let f = run(&ctx, 700.0, None, Vec::new(), 2.0);
        let framed = f.shapes.iter().any(|c| match &c.shape {
            egui::Shape::Rect(s) => s.rect == r.fold && s.stroke.width >= 1.0,
            _ => false,
        });
        assert!(framed, "a clickable thing is framed");
    }
}

#[cfg(test)]
mod part_tests {
    use super::*;

    #[test]
    fn the_scale_dropdown_is_framed_at_the_lines_width_and_the_prompt_has_no_box() {
        let ctx = egui::Context::default();
        crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(100));
        let mut text = String::new();
        let mut shapes = Vec::new();
        let mut scale_rect = Rect::NOTHING;
        let mut prompt_rect = Rect::NOTHING;
        for frame in 0..3 {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    time: Some(f64::from(frame) * 0.05),
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(700.0, 200.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let r = bottom_line(
                        ui,
                        None,
                        10.0,
                        |ui| {
                            command_prompt(ui, "prompt", &mut text, "Type a command...", 10.0);
                        },
                        |ui| {
                            scale_dropdown(ui, "scale", "1:1", &["1:1", "1:2", "1:100"], 10.0);
                        },
                        |ui| {
                            fold_button(ui, false);
                        },
                    );
                    scale_rect = r.scale;
                    prompt_rect = r.prompt;
                },
            );
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let strokes = |rect: Rect| {
            shapes
                .iter()
                .filter(|c| matches!(&c.shape, egui::Shape::Rect(s) if s.stroke.width >= 1.0 && rect.contains_rect(s.rect.shrink(0.5))))
                .count()
        };
        assert_eq!(scale_rect.size(), egui::vec2(58.0, 22.0));
        assert!(strokes(scale_rect) >= 1, "the scale is framed");
        assert_eq!(strokes(prompt_rect), 0, "no box around the prompt");
    }
}
