use super::*;
use crate::folding_group::FoldingGroup;
use crate::value_field::NumberField;
use egui::{Event, Id, Modifiers, PointerButton, RawInput, Shape};

const LEFT: f32 = 20.0;
const TOP: f32 = 10.0;

fn ctx_at(percent: u16) -> egui::Context {
    let ctx = egui::Context::default();
    crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
    ctx
}

/// One frame of a settings side `width` wide, starting at (LEFT, TOP).
fn frame(
    ctx: &egui::Context,
    time: f64,
    width: f32,
    events: Vec<Event>,
    body: &mut dyn FnMut(&mut Ui),
) -> egui::FullOutput {
    crate::layout_output(ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 800.0))),
            time: Some(time),
            events,
            ..Default::default()
        },
        |ui| {
            ui.scope_builder(
                UiBuilder::new().max_rect(Rect::from_min_size(
                    Pos2::new(LEFT, TOP),
                    Vec2::new(width, 700.0),
                )),
                |ui| body(ui),
            );
        },
    ))
}

/// A time after the last frame's.
fn next(ctx: &egui::Context) -> f64 {
    ctx.input(|i| i.time) + 0.05
}

/// Several frames, so hints and the second frame's layout settle.
fn settle(
    ctx: &egui::Context,
    width: f32,
    pointer: Option<Pos2>,
    body: &mut dyn FnMut(&mut Ui),
) -> egui::FullOutput {
    // The pointer arrives once and then rests, so a hint's delay can pass.
    let start = ctx.input(|i| i.time);
    let mut out = frame(ctx, start + 0.1, width, Vec::new(), body);
    for n in 1..14 {
        let events = pointer
            .filter(|_| n == 1)
            .map(Event::PointerMoved)
            .into_iter()
            .collect();
        out = frame(ctx, start + 0.1 + f64::from(n) * 0.2, width, events, body);
    }
    out
}

fn texts(out: &egui::FullOutput) -> Vec<(String, Pos2)> {
    fn walk(shape: &Shape, found: &mut Vec<(String, Pos2)>) {
        match shape {
            Shape::Text(t) => found.push((t.galley.text().to_owned(), t.pos)),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    out.shapes.iter().for_each(|s| walk(&s.shape, &mut found));
    found
}

fn circles(out: &egui::FullOutput) -> Vec<Pos2> {
    fn walk(shape: &Shape, found: &mut Vec<Pos2>) {
        match shape {
            Shape::Circle(c) => found.push(c.center),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    out.shapes.iter().for_each(|s| walk(&s.shape, &mut found));
    found
}

fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Every control's left edge and every number field's width, by label.
#[derive(Default)]
struct Found {
    controls: Vec<(&'static str, Rect)>,
}

/// A settings side with rows outside any group, in a group, and in a group
/// inside a group.
fn side(ui: &mut Ui, found: &mut Found, values: &mut [f64; 4]) {
    let cols = SettingColumns::for_ui(ui);
    let [a, b, c, d] = values;
    let number = |ui: &mut Ui, label: &'static str, value: &mut f64, found: &mut Found| {
        let out = SettingRow::new(label)
            .suffix("x text")
            .show(ui, &cols, |ui| {
                NumberField::new(value, 0.0..=100.0)
                    .width(cols.number_width())
                    .id(Id::unique(("number", label)))
                    .show(ui)
            });
        found.controls.push((label, out.inner.rect));
    };
    number(ui, "Default line weight", a, found);
    FoldingGroup::new(Id::unique("one"), "Ticks and Arrows")
        .default_open(true)
        .show(ui, |rows, ui| {
            rows.row(ui, |ui| number(ui, "Left size", b, found));
            rows.row(ui, |ui| number(ui, "Radius arrow", c, found));
            rows.group_with(
                ui,
                FoldingGroup::new(Id::unique("two"), "More options (3)").default_open(true),
                |rows, ui| {
                    rows.row(ui, |ui| number(ui, "Center mark", d, found));
                },
            );
        });
}

#[test]
fn every_control_starts_at_one_x_at_any_depth_and_numbers_share_a_width() {
    for (percent, expected_width) in [(100, 90.0), (125, 112.5), (150, 135.0)] {
        let ctx = ctx_at(percent);
        let mut values = [1.0, 2.0, 3.0, 4.0];
        let mut found = Found::default();
        let mut body = |ui: &mut Ui| {
            found.controls.clear();
            side(ui, &mut found, &mut values)
        };
        settle(&ctx, 400.0 * f32::from(percent) / 100.0, None, &mut body);
        assert_eq!(found.controls.len(), 4, "{percent}%: {:?}", found.controls);
        let first = found.controls[0].1;
        for (label, rect) in &found.controls {
            assert!(
                (rect.left() - first.left()).abs() < 0.01,
                "{percent}%: {label} starts at {}, the first at {}",
                rect.left(),
                first.left()
            );
            assert!(
                (rect.width() - expected_width).abs() < 0.6,
                "{percent}%: {label} is {} wide, want {expected_width}",
                rect.width()
            );
        }
    }
}

#[test]
fn the_control_column_sits_130_points_in_and_keeps_100_in_a_narrow_side() {
    for (percent, width, expected) in [
        (100, 400.0, 130.0),
        (125, 400.0, 162.5),
        (100, 220.0, 120.0),
    ] {
        let ctx = ctx_at(percent);
        let mut cols = None;
        let mut body = |ui: &mut Ui| cols = Some(SettingColumns::for_ui(ui));
        settle(&ctx, width, None, &mut body);
        let cols = cols.expect("ran");
        assert!(
            (cols.control - cols.left - expected).abs() < 0.01,
            "{percent}% at {width}: {}",
            cols.control - cols.left
        );
        assert!((cols.right - cols.left - width).abs() < 0.01);
    }
}

#[test]
fn a_row_is_30_tall_and_45_with_a_note_and_its_control_22_centred() {
    let ctx = ctx_at(100);
    let mut rows = Vec::new();
    let mut body = |ui: &mut Ui| {
        rows.clear();
        let cols = SettingColumns::for_ui(ui);
        for note in [None, Some("Used by any part whose own weight is off.")] {
            let mut row = SettingRow::new("Weight");
            if let Some(note) = note {
                row = row.note(note);
            }
            let out = row.show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
            rows.push((out.row, out.control));
        }
    };
    settle(&ctx, 400.0, None, &mut body);
    assert!((rows[0].0.height() - 30.0).abs() < 0.01, "{:?}", rows[0]);
    assert!((rows[1].0.height() - 45.0).abs() < 0.01, "{:?}", rows[1]);
    assert!((rows[0].1.height() - 22.0).abs() < 0.01);
    assert!((rows[0].1.center().y - rows[0].0.center().y).abs() < 0.01);
    // The note sits under the row's 30, not in the control's line.
    assert!((rows[1].1.center().y - (rows[1].0.top() + 15.0)).abs() < 0.01);
}

#[test]
fn the_suffix_follows_the_field() {
    let ctx = ctx_at(100);
    let mut field = None;
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let mut v = 0.4;
        let out = SettingRow::new("Left size")
            .suffix("x text")
            .show(ui, &cols, |ui| {
                NumberField::new(&mut v, 0.0..=10.0)
                    .width(cols.number_width())
                    .show(ui)
            });
        field = Some(out.inner.rect);
    };
    let out = settle(&ctx, 400.0, None, &mut body);
    let field = field.expect("ran");
    let (_, at) = texts(&out)
        .into_iter()
        .find(|(t, _)| t == "x text")
        .expect("the suffix is painted");
    assert!(
        at.x > field.right(),
        "suffix at {} after {}",
        at.x,
        field.right()
    );
    assert!(at.x - field.right() < 16.0);
}

#[test]
fn a_set_value_shows_the_dot_in_the_gutter_and_the_row_shows_the_arrow_on_hover() {
    let ctx = ctx_at(100);
    let cols_at = std::cell::Cell::new(None);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        cols_at.set(Some(cols));
        SettingRow::new("Left size")
            .mark(PropertyMark::Set {
                reset_to: Some("0.4"),
            })
            .show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
        SettingRow::new("Right size").show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
    };
    let idle = settle(&ctx, 400.0, None, &mut body);
    let cols = cols_at.get().expect("ran");
    let dots = circles(&idle);
    assert_eq!(dots.len(), 1, "one dot, for the one set row: {dots:?}");
    assert!(
        dots[0].x < cols.control && dots[0].x > cols.control - 16.0,
        "the dot is in the gutter: {dots:?} control {}",
        cols.control
    );
    // The pointer on the row (on its label) turns the dot into the arrow.
    let on_row = Pos2::new(cols.left + 20.0, TOP + 15.0);
    let hovered = settle(&ctx, 400.0, Some(on_row), &mut body);
    assert!(circles(&hovered).is_empty(), "the dot became the arrow");
}

#[test]
fn clicking_the_mark_resets_and_the_hint_names_the_default() {
    let ctx = ctx_at(100);
    let reset = std::cell::Cell::new(false);
    let cols_at = std::cell::Cell::new(None);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        cols_at.set(Some(cols));
        let out = SettingRow::new("Left size")
            .mark(PropertyMark::Set {
                reset_to: Some("0.400"),
            })
            .show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
        reset.set(reset.get() | out.reset);
    };
    settle(&ctx, 400.0, None, &mut body);
    let cols = cols_at.get().expect("ran");
    let dot = Pos2::new(cols.control - 8.0, TOP + 15.0);
    let hinted = settle(&ctx, 400.0, Some(dot), &mut body);
    assert!(
        texts(&hinted)
            .iter()
            .any(|(t, _)| t.contains("Changed from default (0.400)")),
        "{:?}",
        texts(&hinted)
    );
    frame(
        &ctx,
        next(&ctx),
        400.0,
        vec![Event::PointerMoved(dot)],
        &mut body,
    );
    frame(&ctx, next(&ctx), 400.0, vec![press(dot, true)], &mut body);
    frame(&ctx, next(&ctx), 400.0, vec![press(dot, false)], &mut body);
    assert!(reset.get(), "the click on the mark reports a reset");
}

#[test]
fn a_locked_mark_is_a_still_dot_with_no_reset() {
    let ctx = ctx_at(100);
    let reset = std::cell::Cell::new(false);
    let cols_at = std::cell::Cell::new(None);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        cols_at.set(Some(cols));
        let out = SettingRow::new("Left size")
            .mark(PropertyMark::Locked)
            .show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
        reset.set(reset.get() | out.reset);
    };
    let idle = settle(&ctx, 400.0, None, &mut body);
    let cols = cols_at.get().expect("ran");
    assert_eq!(circles(&idle).len(), 1);
    let on_row = Pos2::new(cols.left + 20.0, TOP + 15.0);
    let hovered = settle(&ctx, 400.0, Some(on_row), &mut body);
    assert_eq!(circles(&hovered).len(), 1, "still a dot under the pointer");
    assert!(!reset.get());
}

#[test]
fn a_long_label_is_cut_before_the_dot_and_the_hint_has_it_whole() {
    let long = "Distance from the dimension line to the extension line origin";
    let ctx = ctx_at(100);
    let cols_at = std::cell::Cell::new(None);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        cols_at.set(Some(cols));
        SettingRow::new(long)
            .mark(PropertyMark::Locked)
            .show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
    };
    let idle = settle(&ctx, 400.0, None, &mut body);
    let cols = cols_at.get().expect("ran");
    let (cut, _) = texts(&idle)
        .into_iter()
        .find(|(t, _)| t.ends_with('\u{2026}'))
        .expect("the label is cut with an ellipsis");
    assert_ne!(cut, long);
    let hovered = settle(
        &ctx,
        400.0,
        Some(Pos2::new(cols.left + 20.0, TOP + 15.0)),
        &mut body,
    );
    assert!(
        texts(&hovered).iter().any(|(t, _)| t == long),
        "the hint holds the whole label"
    );
}

#[test]
fn a_short_label_is_not_cut_and_has_no_hint_unless_given() {
    let ctx = ctx_at(100);
    let cols_at = std::cell::Cell::new(None);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        cols_at.set(Some(cols));
        SettingRow::new("Left size").show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
    };
    let idle = settle(&ctx, 400.0, None, &mut body);
    assert!(texts(&idle).iter().any(|(t, _)| t == "Left size"));
    let cols = cols_at.get().expect("ran");
    let hovered = settle(
        &ctx,
        400.0,
        Some(Pos2::new(cols.left + 10.0, TOP + 15.0)),
        &mut body,
    );
    let count = texts(&hovered)
        .iter()
        .filter(|(t, _)| t == "Left size")
        .count();
    assert_eq!(count, 1, "the label alone, no hint copy");
}

#[test]
fn a_disabled_row_is_gray_cannot_be_pressed_and_says_why() {
    let ctx = ctx_at(100);
    let clicked = std::cell::Cell::new(false);
    let cols_at = std::cell::Cell::new(None);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        cols_at.set(Some(cols));
        let out = SettingRow::new("Tick line weight")
            .disabled("Turn on the tick line first.")
            .show(ui, &cols, |ui| ui.add(egui::Button::new("Change")));
        clicked.set(clicked.get() | out.inner.clicked());
    };
    settle(&ctx, 400.0, None, &mut body);
    let cols = cols_at.get().expect("ran");
    let on_control = Pos2::new(cols.control + 20.0, TOP + 15.0);
    let hinted = settle(&ctx, 400.0, Some(on_control), &mut body);
    assert!(
        texts(&hinted)
            .iter()
            .any(|(t, _)| t == "Turn on the tick line first."),
        "{:?}",
        texts(&hinted)
    );
    frame(
        &ctx,
        next(&ctx),
        400.0,
        vec![press(on_control, true)],
        &mut body,
    );
    frame(
        &ctx,
        next(&ctx),
        400.0,
        vec![press(on_control, false)],
        &mut body,
    );
    assert!(!clicked.get(), "a disabled control takes no press");
    // The hint is there over the label too.
    let on_label = Pos2::new(cols.left + 10.0, TOP + 15.0);
    let hinted = settle(&ctx, 400.0, Some(on_label), &mut body);
    assert!(texts(&hinted)
        .iter()
        .any(|(t, _)| t == "Turn on the tick line first."));
}

#[test]
fn a_disabled_labels_gray_differs_from_an_enabled_one() {
    let ctx = ctx_at(100);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        SettingRow::new("Live").show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
        SettingRow::new("Dead")
            .disabled("No.")
            .show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
    };
    let out = settle(&ctx, 400.0, None, &mut body);
    let colour = |label: &str| {
        fn walk(shape: &Shape, label: &str) -> Option<egui::Color32> {
            match shape {
                Shape::Text(t) if t.galley.text() == label => {
                    Some(t.galley.job.sections[0].format.color)
                }
                Shape::Vec(v) => v.iter().find_map(|s| walk(s, label)),
                _ => None,
            }
        }
        out.shapes
            .iter()
            .find_map(|s| walk(&s.shape, label))
            .expect("the label")
    };
    let (live, dead) = (colour("Live"), colour("Dead"));
    // The painter's galleys are laid out with the colour at the layout step.
    assert_ne!(live, dead);
    assert!(
        dead.a() < live.a(),
        "faded toward the surface, not toward white"
    );
}

#[test]
fn a_flat_row_and_a_row_in_a_group_keep_the_same_control_x_when_the_side_is_moved_by_zoom() {
    // The same side drawn through a window zoom keeps the columns lined up.
    let ctx = ctx_at(100);
    let mut found = Found::default();
    let mut values = [0.0; 4];
    let mut body = |ui: &mut Ui| {
        found.controls.clear();
        crate::window_zoom::apply(ui, 1.25);
        side(ui, &mut found, &mut values)
    };
    settle(&ctx, 500.0, None, &mut body);
    let first = found.controls[0].1;
    assert_eq!(found.controls.len(), 4);
    for (label, rect) in &found.controls {
        assert!(
            (rect.left() - first.left()).abs() < 0.01 && (rect.width() - 112.5).abs() < 0.6,
            "{label}: {rect:?}"
        );
    }
}

#[test]
fn a_group_inside_a_group_takes_a_trailing_count_and_hangs_from_its_parent() {
    let ctx = ctx_at(100);
    let mut body = |ui: &mut Ui| {
        FoldingGroup::new(Id::unique("outer"), "Text")
            .default_open(true)
            .show(ui, |rows, ui| {
                rows.row(ui, |ui| {
                    ui.label("Direction");
                });
                rows.group_with(
                    ui,
                    FoldingGroup::new(Id::unique("inner"), "More options").trailing("3"),
                    |_, _| {},
                );
            });
    };
    let out = settle(&ctx, 400.0, None, &mut body);
    let all = texts(&out);
    let at = |t: &str| all.iter().find(|(x, _)| x == t).map(|(_, p)| *p);
    let (direction, inner, count) = (
        at("Direction").expect("row"),
        at("More options").expect("nested title"),
        at("3").expect("the count"),
    );
    assert!(inner.y > direction.y, "the group is under the row");
    assert!(count.x > inner.x, "the count is after the title");
}

/// Every point of every path or line the frame painted between `x0` and `x1`
/// across, and `y0` and `y1` down.
fn points_in(out: &egui::FullOutput, x0: f32, x1: f32, y0: f32, y1: f32) -> Vec<Pos2> {
    fn walk(shape: &Shape, found: &mut Vec<Pos2>) {
        match shape {
            Shape::Path(p) => found.extend(p.points.iter().copied()),
            Shape::LineSegment { points, .. } => found.extend(points.iter().copied()),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, found)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    out.shapes.iter().for_each(|s| walk(&s.shape, &mut all));
    all.retain(|p| p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1);
    all
}

#[test]
fn the_reset_arrow_keeps_3_points_clear_of_the_control_and_the_dot_stays() {
    for percent in [100, 125, 150] {
        let s = f32::from(percent) / 100.0;
        let ctx = ctx_at(percent);
        let cols_at = std::cell::Cell::new(None);
        let mut body = |ui: &mut Ui| {
            let cols = SettingColumns::for_ui(ui);
            cols_at.set(Some(cols));
            SettingRow::new("Left size")
                .mark(PropertyMark::Set {
                    reset_to: Some("0.4"),
                })
                .show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
        };
        let idle = settle(&ctx, 400.0 * s, None, &mut body);
        let cols = cols_at.get().expect("ran");
        let dot = circles(&idle)[0];
        let on_row = Pos2::new(cols.left + 10.0, TOP + 15.0 * s);
        let hovered = settle(&ctx, 400.0 * s, Some(on_row), &mut body);
        let arrow = points_in(
            &hovered,
            cols.control - 40.0 * s,
            cols.control + 40.0 * s,
            TOP,
            TOP + 30.0 * s,
        );
        // The arrow's points that lie before the control's left edge region.
        let right = arrow
            .iter()
            .map(|p| p.x)
            .filter(|x| *x < cols.control + 1.0)
            .fold(f32::MIN, f32::max);
        assert!(!arrow.is_empty(), "{percent}%: the arrow was painted");
        assert!(
            right <= cols.control - 3.0 + 0.01,
            "{percent}%: the arrow ends at {right}, control at {}",
            cols.control
        );
        // The dot did not move.
        assert!((dot.x - (cols.control - 8.0 * s)).abs() < 0.01, "{dot:?}");
    }
}

/// Source over an opaque destination, as the sweeps in the apps compute it.
pub(crate) fn over(src: egui::Color32, dst: egui::Color32) -> egui::Color32 {
    let a = u16::from(src.a());
    let mix = |s: u8, d: u8| (u16::from(s) + (u16::from(d) * (255 - a) + 127) / 255).min(255) as u8;
    egui::Color32::from_rgb(
        mix(src.r(), dst.r()),
        mix(src.g(), dst.g()),
        mix(src.b(), dst.b()),
    )
}

/// A context in the look of `palette`, as the apps set it up: the window is
/// filled with the theme's popup colour.
pub(crate) fn themed(palette: &crate::theme::ThemePalette) -> egui::Context {
    let ctx = egui::Context::default();
    let colors = palette.interface_colors();
    let accent = egui::Color32::from_rgb(0, 120, 215);
    let mut visuals = crate::os_style::platform_visuals_with(palette.base, accent, colors.as_ref());
    if let Some(c) = colors {
        visuals.panel_fill = c.popup_background;
    }
    ctx.set_visuals(visuals);
    crate::interface_tokens::set_interface_colors(&ctx, colors);
    ctx
}

/// Dark, Light, and every theme file beside the app's docs (Graphite and the
/// other built-in themes) when the app checkout is next to the kit.
pub(crate) fn every_theme() -> Vec<(String, crate::theme::ThemePalette)> {
    let mut all = vec![
        ("Dark".to_owned(), crate::theme::ThemePalette::dark()),
        ("Light".to_owned(), crate::theme::ThemePalette::light()),
    ];
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut folders = vec![here.join("../SpatialDrawingBoard/docs/design/themes")];
    if let Some(dir) = std::env::var_os("KIT_THEME_DIR") {
        folders.push(dir.into());
    }
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "json") {
                if let Some(palette) = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|t| serde_json::from_str::<crate::theme::ThemePalette>(&t).ok())
                {
                    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                    all.push((name, palette));
                }
            }
        }
    }
    all
}

/// The colour a label was painted in (opacity applied), by its text.
fn label_ink(out: &egui::FullOutput, text: &str) -> egui::Color32 {
    fn walk(shape: &Shape, text: &str, found: &mut Option<egui::Color32>) {
        match shape {
            Shape::Text(t) if t.galley.text() == text => {
                let section = t.galley.job.sections.first();
                let mut color = section.map_or(t.fallback_color, |s| s.format.color);
                if color == egui::Color32::PLACEHOLDER {
                    color = t.fallback_color;
                }
                if let Some(c) = t.override_text_color {
                    color = c;
                }
                *found = Some(color.gamma_multiply(t.opacity_factor));
            }
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, text, found)),
            _ => {}
        }
    }
    let mut found = None;
    out.shapes
        .iter()
        .for_each(|s| walk(&s.shape, text, &mut found));
    found.unwrap_or_else(|| panic!("no text {text:?}"))
}

#[test]
fn setting_labels_read_in_every_theme_enabled_and_disabled() {
    let mut failures = Vec::new();
    for (name, palette) in every_theme() {
        let ctx = themed(&palette);
        let surface = ctx.global_style().visuals.panel_fill;
        let mut out = None;
        for n in 0..3 {
            out = Some(frame(
                &ctx,
                f64::from(n) * 0.1,
                400.0,
                Vec::new(),
                &mut |ui| {
                    let cols = SettingColumns::for_ui(ui);
                    SettingRow::new("Plain label").show(ui, &cols, |ui| ui.label("x"));
                    SettingRow::new("Off label")
                        .disabled("No.")
                        .show(ui, &cols, |ui| ui.label("x"));
                },
            ));
        }
        let out = out.unwrap();
        for (text, floor) in [("Plain label", 4.5_f32), ("Off label", 3.0)] {
            let shown = over(label_ink(&out, text), surface);
            let ratio = crate::os_style::contrast_ratio(shown, surface);
            if ratio < floor {
                failures.push(format!("{name}: {text} is {ratio:.2}:1, needs {floor}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
