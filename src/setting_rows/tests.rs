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

fn key(key: egui::Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// The switch field method: a click on the switch reports the flipped value,
/// a click on the changed dot reports the reset, and the caller's own value
/// is touched by neither (the caller chooses what a reset means).
#[test]
fn switch_field_returns_the_flipped_value_and_the_reset_flag() {
    let ctx = ctx_at(100);
    let value = std::cell::Cell::new(false);
    let flipped = std::cell::Cell::new(None);
    let reset_seen = std::cell::Cell::new(false);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Printable")
            .mark(PropertyMark::Set {
                reset_to: Some("Off"),
            })
            .switch(ui, &cols, value.get());
        control_at.set(out.control);
        if out.inner.0.is_some() {
            flipped.set(out.inner.0);
        }
        reset_seen.set(reset_seen.get() | out.reset);
    };
    settle(&ctx, 400.0, None, &mut body);
    let control = control_at.get();
    assert!(control.is_finite() && control.width() > 0.0, "{control:?}");
    assert_eq!(flipped.get(), None, "resting reports no new value");

    // The switch sits at the control column's left edge.
    let at = Pos2::new(control.left() + 4.0, control.center().y);
    frame(
        &ctx,
        next(&ctx),
        400.0,
        vec![Event::PointerMoved(at)],
        &mut body,
    );
    frame(&ctx, next(&ctx), 400.0, vec![press(at, true)], &mut body);
    frame(&ctx, next(&ctx), 400.0, vec![press(at, false)], &mut body);
    assert_eq!(flipped.get(), Some(true), "the click flipped the switch");
    assert!(!reset_seen.get(), "the switch click is not a reset");

    let dot = Pos2::new(control.left() - 8.0, TOP + 15.0);
    frame(
        &ctx,
        next(&ctx),
        400.0,
        vec![Event::PointerMoved(dot)],
        &mut body,
    );
    frame(&ctx, next(&ctx), 400.0, vec![press(dot, true)], &mut body);
    frame(&ctx, next(&ctx), 400.0, vec![press(dot, false)], &mut body);
    assert!(reset_seen.get(), "the click on the mark reports a reset");
    assert_eq!(
        value.get(),
        false,
        "the kit neither mutates the caller's value nor resets it itself"
    );
}

/// The number field method: typing and Enter report the committed value once,
/// as the Text window's number row does, and the caller's value is untouched.
#[test]
fn number_field_commits_on_enter_and_leaves_the_caller_value_alone() {
    let ctx = ctx_at(100);
    let value = std::cell::Cell::new(1.0);
    let committed = std::cell::Cell::new(None);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Left size").number(
            ui,
            &cols,
            Id::unique("field_number_test"),
            value.get(),
            0.0..=10.0,
            1,
            true,
        );
        control_at.set(out.control);
        if out.inner.0.is_some() {
            committed.set(out.inner.0);
        }
    };
    settle(&ctx, 400.0, None, &mut body);
    let control = control_at.get();
    assert_eq!(committed.get(), None, "resting commits nothing");

    // Into the field (a click selects its whole value), then type over it.
    let at = Pos2::new(control.left() + 10.0, control.center().y);
    frame(
        &ctx,
        next(&ctx),
        400.0,
        vec![Event::PointerMoved(at)],
        &mut body,
    );
    frame(&ctx, next(&ctx), 400.0, vec![press(at, true)], &mut body);
    frame(&ctx, next(&ctx), 400.0, vec![press(at, false)], &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    for ch in "2.5".chars() {
        frame(
            &ctx,
            next(&ctx),
            400.0,
            vec![Event::Text(ch.to_string())],
            &mut body,
        );
        frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    }
    frame(
        &ctx,
        next(&ctx),
        400.0,
        vec![key(egui::Key::Enter, true)],
        &mut body,
    );
    frame(
        &ctx,
        next(&ctx),
        400.0,
        vec![key(egui::Key::Enter, false)],
        &mut body,
    );
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    assert_eq!(committed.get(), Some(2.5), "Enter commits the typed number");
    assert_eq!(value.get(), 1.0, "the caller's value was never written");
}

/// The choice field method: opening the dropdown and picking another item
/// reports it, as the Units window's choice row does.
#[test]
fn choice_field_returns_the_picked_item() {
    let ctx = ctx_at(100);
    let items: [&str; 3] = ["Alpha", "Beta", "Gamma"];
    let picked = std::cell::Cell::new(None);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Rounding").choice(
            ui,
            &cols,
            "field_choice_test",
            &"Alpha",
            &items,
            |s| (*s).to_owned(),
        );
        control_at.set(out.control);
        if out.inner.0.is_some() {
            picked.set(out.inner.0);
        }
    };
    settle(&ctx, 400.0, None, &mut body);
    let control = control_at.get();
    assert_eq!(picked.get(), None, "resting picks nothing");

    let face = Pos2::new(control.left() + 20.0, control.center().y);
    frame(
        &ctx,
        next(&ctx),
        400.0,
        vec![Event::PointerMoved(face)],
        &mut body,
    );
    frame(&ctx, next(&ctx), 400.0, vec![press(face, true)], &mut body);
    frame(&ctx, next(&ctx), 400.0, vec![press(face, false)], &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    let opened = frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    let beta = texts(&opened)
        .into_iter()
        .find(|(t, _)| t == "Beta")
        .map(|(_, p)| p)
        .expect("the open dropdown paints its options");
    frame(&ctx, next(&ctx), 400.0, vec![press(beta, true)], &mut body);
    frame(&ctx, next(&ctx), 400.0, vec![press(beta, false)], &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    assert_eq!(picked.get(), Some("Beta"), "the pick is reported");
}

/// The text field method: typing reports the field's text as it changes,
/// with no Enter and no click away, exactly as the Units window's inline
/// fields write their string live; the field takes the value by reference,
/// so only the caller writes it. A
/// click on the changed dot reports the reset.
#[test]
fn text_field_reports_typed_text_live_and_the_reset_flag() {
    let ctx = ctx_at(100);
    let value = std::cell::RefCell::new("ab".to_owned());
    let reported = std::cell::RefCell::new(None::<String>);
    let reset_seen = std::cell::Cell::new(false);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = {
            let current = value.borrow();
            SettingRow::new("Prefix")
                .mark(PropertyMark::Set {
                    reset_to: Some("Default style"),
                })
                .text(
                    ui,
                    &cols,
                    Id::unique(("units_manager", "length_prefix")),
                    &current,
                )
        };
        control_at.set(out.control);
        reset_seen.set(reset_seen.get() | out.reset);
        if let Some(text) = out.inner.0 {
            // The caller applying the report, as the Units window will.
            *value.borrow_mut() = text.clone();
            *reported.borrow_mut() = Some(text);
        }
    };
    settle(&ctx, 400.0, None, &mut body);
    let control = control_at.get();
    assert!(control.is_finite() && control.width() > 0.0, "{control:?}");
    assert_eq!(
        reported.borrow().as_deref(),
        None,
        "resting reports no text"
    );

    // Into the field (a click selects its whole value), then type over it.
    let at = Pos2::new(control.left() + 10.0, control.center().y);
    frame(
        &ctx,
        next(&ctx),
        400.0,
        vec![Event::PointerMoved(at)],
        &mut body,
    );
    frame(&ctx, next(&ctx), 400.0, vec![press(at, true)], &mut body);
    frame(&ctx, next(&ctx), 400.0, vec![press(at, false)], &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    for ch in "xy".chars() {
        frame(
            &ctx,
            next(&ctx),
            400.0,
            vec![Event::Text(ch.to_string())],
            &mut body,
        );
        frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    }
    // No Enter, no click away: the typed text has already been reported.
    assert_eq!(
        reported.borrow().as_deref(),
        Some("xy"),
        "typing reports the text live, as the inline field writes it"
    );
    assert_eq!(
        value.borrow().as_str(),
        "xy",
        "the caller wrote the reported text back, live"
    );
    assert!(!reset_seen.get(), "typing is not a reset");

    let dot = Pos2::new(control.left() - 8.0, TOP + 15.0);
    click_at(&ctx, dot, &mut body);
    assert!(reset_seen.get(), "the click on the mark reports a reset");
}

/// The text method returns the field's own response: it fills the control
/// column, and clicking its centre focuses the field.
#[test]
fn text_response_is_the_fields_own_response() {
    let ctx = ctx_at(100);
    let value = std::cell::RefCell::new("ab".to_owned());
    let reported = std::cell::RefCell::new(None::<String>);
    let response_rect = std::cell::Cell::new(Rect::NOTHING);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = {
            let current = value.borrow();
            SettingRow::new("Suffix").text(
                ui,
                &cols,
                Id::unique(("units_manager", "length_suffix")),
                &current,
            )
        };
        control_at.set(out.control);
        response_rect.set(out.inner.1.rect);
        if let Some(text) = out.inner.0 {
            *value.borrow_mut() = text.clone();
            *reported.borrow_mut() = Some(text);
        }
    };
    settle(&ctx, 400.0, None, &mut body);
    let (response, control) = (response_rect.get(), control_at.get());
    assert!(
        (response.left() - control.left()).abs() < 1.0
            && response.width() > control.width() - 20.0
            && response.width() <= control.width() + 0.01,
        "the response is the field filling the column: {response:?} in {control:?}"
    );
    click_at(&ctx, response.center(), &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    type_and_enter(&ctx, "zz", &mut body);
    assert_eq!(
        reported.borrow().as_deref(),
        Some("zz"),
        "its centre focuses the field"
    );
}

/// A press and release at `at`, in frames of their own.
fn click_at(ctx: &egui::Context, at: Pos2, body: &mut dyn FnMut(&mut Ui)) {
    frame(ctx, next(ctx), 400.0, vec![Event::PointerMoved(at)], body);
    frame(ctx, next(ctx), 400.0, vec![press(at, true)], body);
    frame(ctx, next(ctx), 400.0, vec![press(at, false)], body);
}

/// Typing `text` character by character, then Enter.
fn type_and_enter(ctx: &egui::Context, text: &str, body: &mut dyn FnMut(&mut Ui)) {
    for ch in text.chars() {
        frame(
            ctx,
            next(ctx),
            400.0,
            vec![Event::Text(ch.to_string())],
            body,
        );
        frame(ctx, next(ctx), 400.0, Vec::new(), body);
    }
    frame(
        ctx,
        next(ctx),
        400.0,
        vec![key(egui::Key::Enter, true)],
        body,
    );
    frame(
        ctx,
        next(ctx),
        400.0,
        vec![key(egui::Key::Enter, false)],
        body,
    );
    frame(ctx, next(ctx), 400.0, Vec::new(), body);
}

/// The switch method returns the switch's own response: its rect is the
/// switch's, and clicking its centre is clicking the switch.
#[test]
fn switch_response_is_the_switchs_own_response() {
    let ctx = ctx_at(100);
    let flipped = std::cell::Cell::new(None);
    let response_rect = std::cell::Cell::new(Rect::NOTHING);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Printable").switch(ui, &cols, false);
        control_at.set(out.control);
        response_rect.set(out.inner.1.rect);
        if out.inner.0.is_some() {
            flipped.set(out.inner.0);
        }
    };
    settle(&ctx, 400.0, None, &mut body);
    let (response, control) = (response_rect.get(), control_at.get());
    assert!(
        (response.left() - control.left()).abs() < 0.01 && response.width() > 0.0,
        "the response starts at the control column's edge: {response:?} in {control:?}"
    );
    assert!(
        control.contains_rect(response),
        "the response lies in the control column: {response:?} in {control:?}"
    );
    click_at(&ctx, response.center(), &mut body);
    assert_eq!(flipped.get(), Some(true), "its centre flips the switch");
}

/// The number method returns the field's own response: its rect spans the
/// shared number width, and clicking its centre focuses the field.
#[test]
fn number_response_is_the_fields_own_response() {
    let ctx = ctx_at(100);
    let committed = std::cell::Cell::new(None);
    let response_rect = std::cell::Cell::new(Rect::NOTHING);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Left size").number(
            ui,
            &cols,
            Id::unique("response_number_test"),
            1.0,
            0.0..=10.0,
            1,
            false,
        );
        control_at.set(out.control);
        response_rect.set(out.inner.1.rect);
        if out.inner.0.is_some() {
            committed.set(out.inner.0);
        }
    };
    settle(&ctx, 400.0, None, &mut body);
    let (response, control) = (response_rect.get(), control_at.get());
    assert!(
        (response.left() - control.left()).abs() < 0.01,
        "the field starts at the control column's edge: {response:?} in {control:?}"
    );
    assert!(
        (response.width() - 90.0).abs() < 0.6,
        "the field is the shared 90 wide: {response:?}"
    );
    click_at(&ctx, response.center(), &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    type_and_enter(&ctx, "2.5", &mut body);
    assert_eq!(committed.get(), Some(2.5), "its centre focuses the field");
}

/// The choice method returns the dropdown's own response, so a caller can
/// hang a hover hint on the closed control (the Units window's tips), and
/// clicking its centre opens the dropdown.
#[test]
fn choice_response_is_the_dropdowns_own_response() {
    let ctx = ctx_at(100);
    let items: [&str; 3] = ["Alpha", "Beta", "Gamma"];
    let picked = std::cell::Cell::new(None);
    let response_rect = std::cell::Cell::new(Rect::NOTHING);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Rounding").choice(
            ui,
            &cols,
            "response_choice_test",
            &"Alpha",
            &items,
            |s| (*s).to_owned(),
        );
        control_at.set(out.control);
        response_rect.set(out.inner.1.rect);
        if out.inner.0.is_some() {
            picked.set(out.inner.0);
        }
    };
    settle(&ctx, 400.0, None, &mut body);
    let (response, control) = (response_rect.get(), control_at.get());
    assert!(
        (response.left() - control.left()).abs() < 0.01
            && response.width() > control.width() - 20.0
            && response.width() <= control.width() + 0.01,
        "the response is the face filling the column: {response:?} in {control:?}"
    );
    click_at(&ctx, response.center(), &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    let opened = frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    let beta = texts(&opened)
        .into_iter()
        .find(|(t, _)| t == "Beta")
        .map(|(_, p)| p)
        .expect("the open dropdown paints its options");
    click_at(&ctx, beta, &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    assert_eq!(picked.get(), Some("Beta"), "its centre opened the dropdown");
}

/// A disabled row's field method still returns the control's response, and
/// the disabled control commits nothing.
#[test]
fn a_disabled_number_row_commits_nothing_but_returns_its_response() {
    let ctx = ctx_at(100);
    let committed = std::cell::Cell::new(None);
    let reset_seen = std::cell::Cell::new(false);
    let response_rect = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Left size")
            .disabled("Turn on the tick line first.")
            .number(
                ui,
                &cols,
                Id::unique("disabled_number_test"),
                1.0,
                0.0..=10.0,
                1,
                false,
            );
        response_rect.set(out.inner.1.rect);
        if out.inner.0.is_some() {
            committed.set(out.inner.0);
        }
        reset_seen.set(reset_seen.get() | out.reset);
    };
    settle(&ctx, 400.0, None, &mut body);
    let response = response_rect.get();
    assert!(
        response.width() > 0.0 && response.is_finite(),
        "the disabled field still has its rect: {response:?}"
    );
    click_at(&ctx, response.center(), &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    type_and_enter(&ctx, "2.5", &mut body);
    assert_eq!(committed.get(), None, "a disabled field commits nothing");
    assert!(!reset_seen.get(), "a disabled row does not reset");
}

/// A row with a hint shows it over the label, and still returns the control's
/// own response beside it.
#[test]
fn a_hinted_switch_row_shows_its_hint_and_returns_its_response() {
    let ctx = ctx_at(100);
    let response_rect = std::cell::Cell::new(Rect::NOTHING);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Printable")
            .hint("Turns ticks on or off.")
            .switch(ui, &cols, false);
        control_at.set(out.control);
        response_rect.set(out.inner.1.rect);
    };
    let on_label = Pos2::new(LEFT + 10.0, TOP + 15.0);
    let hovered = settle(&ctx, 400.0, Some(on_label), &mut body);
    assert!(
        texts(&hovered)
            .iter()
            .any(|(t, _)| t == "Turns ticks on or off."),
        "the hint is shown over the label: {:?}",
        texts(&hovered)
    );
    let (response, control) = (response_rect.get(), control_at.get());
    assert!(
        control.contains_rect(response) && response.width() > 0.0,
        "the switch's response came back beside the hint: {response:?} in {control:?}"
    );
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

/// K8: a growing row takes the height of its wrapped control (the Mouse
/// window's trigger lists wrap), so the next row starts below the control
/// instead of under it, and the reported control rect spans the grown line.
#[test]
fn a_growing_row_grows_to_its_wrapped_control_and_clears_the_next_row() {
    let ctx = ctx_at(100);
    let first = std::cell::Cell::new(Rect::NOTHING);
    let first_control = std::cell::Cell::new(Rect::NOTHING);
    let second_top = std::cell::Cell::new(0.0f32);
    let chips = std::cell::RefCell::new(Vec::<Rect>::new());
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Pan").grow().show(ui, &cols, |ui| {
            let mut rects = Vec::new();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                for label in [
                    "Left hold and drag",
                    "Left click-move-click",
                    "Middle button",
                    "Right button",
                ] {
                    rects.push(ui.add(egui::Button::new(label)).rect);
                }
            });
            rects
        });
        first.set(out.row);
        first_control.set(out.control);
        *chips.borrow_mut() = out.inner.clone();
        let out = SettingRow::new("Next").show(ui, &cols, |ui| ui.add(egui::Button::new("x")));
        second_top.set(out.row.top());
    };
    settle(&ctx, 400.0, None, &mut body);
    let (row, control) = (first.get(), first_control.get());
    let chips = chips.borrow();
    assert!(row.height() > 30.0, "the row grew past one line: {row:?}");
    assert!(
        (second_top.get() - row.bottom()).abs() < 0.01,
        "the next row starts at the grown row's bottom: top {} bottom {}",
        second_top.get(),
        row.bottom()
    );
    let last = chips.last().expect("chips drawn");
    assert!(
        last.bottom() <= row.bottom() + 0.01,
        "the wrapped control fits inside the row: {last:?} in {row:?}"
    );
    assert!(
        last.top() > chips[0].top(),
        "the control really wrapped past one line: {last:?} in {row:?}"
    );
    assert!(
        (control.height() - row.height()).abs() < 0.01 && control.left() == chips[0].left(),
        "the reported control spans the grown line at the column: {control:?} in {row:?}"
    );
}

/// K8: the post-show hook runs once with the finished output: the reset flag
/// and the inner responses (the Dimension row's reset side effect and help).
#[test]
fn the_after_hook_sees_the_reset_and_the_inner_response() {
    let ctx = ctx_at(100);
    let hook_reset = std::cell::Cell::new(false);
    let hook_inner = std::cell::Cell::new(Rect::NOTHING);
    let hook_row = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Printable")
            .mark(PropertyMark::Set {
                reset_to: Some("Off"),
            })
            .switch(ui, &cols, false)
            .after(ui, |_ui, out| {
                hook_reset.set(hook_reset.get() | out.reset);
                hook_inner.set(out.inner.1.rect);
                hook_row.set(out.row);
            });
        let _ = out;
    };
    settle(&ctx, 400.0, None, &mut body);
    let dot = Pos2::new(hook_inner.get().left() - 8.0, TOP + 15.0);
    click_at(&ctx, dot, &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    assert!(hook_reset.get(), "the hook saw the mark's reset click");
    assert!(
        hook_inner.get().is_finite() && hook_inner.get().width() > 0.0,
        "the hook saw the switch's own response: {:?}",
        hook_inner.get()
    );
    assert!(
        hook_row.get().contains_rect(hook_inner.get()),
        "the hook saw the row around the control: {:?} in {:?}",
        hook_inner.get(),
        hook_row.get()
    );
}

/// K8: a formatted number field writes and reads through the caller's format
/// and parser (the Dimension line-weight field: "0.25 mm"), commits on Enter,
/// and leaves the caller's value alone.
#[test]
fn formatted_number_commits_through_the_callers_format_and_parser() {
    let ctx = ctx_at(100);
    let committed = std::cell::Cell::new(None);
    let response_rect = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Tick line weight").formatted_number(
            ui,
            &cols,
            Id::unique("formatted_weight_test"),
            1.0,
            0.0..=100.0,
            false,
            |v| format!("{v} mm"),
            |text| {
                let text = text.trim().strip_suffix("mm").unwrap_or(text.trim());
                text.trim().parse::<f64>().ok().filter(|v| *v >= 0.0)
            },
        );
        response_rect.set(out.inner.1.rect);
        if out.inner.0.is_some() {
            committed.set(out.inner.0);
        }
    };
    let resting = settle(&ctx, 400.0, None, &mut body);
    assert!(
        texts(&resting).iter().any(|(t, _)| t == "1 mm"),
        "resting shows the formatted value: {:?}",
        texts(&resting)
    );
    assert_eq!(committed.get(), None, "resting commits nothing");
    click_at(&ctx, response_rect.get().center(), &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    type_and_enter(&ctx, "2.5 mm", &mut body);
    assert_eq!(
        committed.get(),
        Some(2.5),
        "Enter commits the parsed, formatted number"
    );
}

/// K8: the styled choice carries followed and truncated text fills the
/// column, paints each option's thumbnail in the open dropdown, and reports
/// the pick (the Dimension choices and end-mark dropdown).
#[test]
fn styled_choice_paints_thumbs_truncates_and_reports_the_pick() {
    let ctx = ctx_at(100);
    let items: [&str; 3] = ["A very long alpha name that will not fit", "Beta", "Gamma"];
    let picked = std::cell::Cell::new(None);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let response_rect = std::cell::Cell::new(Rect::NOTHING);
    let thumbs = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Rect>::new()));
    let thumbs_seen = thumbs.clone();
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let seen = thumbs_seen.clone();
        let out = SettingRow::new("Left end").choice_with(
            ui,
            &cols,
            "styled_choice_test",
            &items[0],
            &items,
            |s| (*s).to_owned(),
            true,
            true,
            move |_item| {
                let seen = seen.clone();
                Some(Box::new(move |ui: &Ui, r: Rect| {
                    seen.borrow_mut().push(r);
                    ui.painter().rect_filled(r, 0.0, egui::Color32::RED);
                }))
            },
            |dropdown, _ui| dropdown,
        );
        control_at.set(out.control);
        response_rect.set(out.inner.1.rect);
        if out.inner.0.is_some() {
            picked.set(out.inner.0);
        }
    };
    settle(&ctx, 400.0, None, &mut body);
    let (response, control) = (response_rect.get(), control_at.get());
    assert!(
        (response.left() - control.left()).abs() < 1.0
            && response.width() > control.width() - 20.0
            && response.width() <= control.width() + 0.01,
        "the truncated face fills the column: {response:?} in {control:?}"
    );
    click_at(&ctx, response.center(), &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    let opened = frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    assert!(
        !thumbs.borrow().is_empty(),
        "the open dropdown painted the option thumbnails"
    );
    let beta = texts(&opened)
        .into_iter()
        .find(|(t, _)| t == "Beta")
        .map(|(_, p)| p)
        .expect("the open dropdown paints its options");
    click_at(&ctx, beta, &mut body);
    frame(&ctx, next(&ctx), 400.0, Vec::new(), &mut body);
    assert_eq!(picked.get(), Some("Beta"), "the pick is reported");
}

/// The colour method: the shared swatch is painted in the control column, in
/// its colour, and its click is reported as the inner response.
#[test]
fn color_field_paints_the_shared_swatch_and_reports_its_click() {
    let ctx = ctx_at(100);
    let colour = egui::Color32::from_rgb(0xC2, 0x6B, 0x3F);
    let clicked = std::cell::Cell::new(false);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let swatch_at = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Accent").color(ui, &cols, colour);
        control_at.set(out.control);
        swatch_at.set(out.inner.rect);
        clicked.set(clicked.get() | out.inner.clicked());
    };
    let out = settle(&ctx, 400.0, None, &mut body);
    let (control, swatch) = (control_at.get(), swatch_at.get());
    assert!(
        (swatch.left() - control.left()).abs() < 0.01,
        "the swatch starts at the control column: {swatch:?} in {control:?}"
    );
    assert_eq!(swatch.size(), crate::swatch::SWATCH_SIZE);
    fn fills(shape: &Shape, found: &mut Vec<Rect>) {
        match shape {
            Shape::Rect(rect) if rect.fill != egui::Color32::TRANSPARENT => found.push(rect.rect),
            Shape::Vec(v) => v.iter().for_each(|s| fills(s, found)),
            _ => {}
        }
    }
    let mut painted = Vec::new();
    out.shapes
        .iter()
        .for_each(|s| fills(&s.shape, &mut painted));
    assert!(
        painted.contains(&swatch),
        "the swatch is painted in the control column: {painted:?}"
    );
    click_at(&ctx, swatch.center(), &mut body);
    assert!(clicked.get(), "the swatch's click is reported");
}

/// The colour method's mark and hint: a click on the changed dot reports the
/// reset, and the row's hint shows over both the label and the swatch.
#[test]
fn color_field_reports_the_reset_and_shows_its_hint_on_label_and_swatch() {
    let ctx = ctx_at(100);
    let reset_seen = std::cell::Cell::new(false);
    let control_at = std::cell::Cell::new(Rect::NOTHING);
    let mut body = |ui: &mut Ui| {
        let cols = SettingColumns::for_ui(ui);
        let out = SettingRow::new("Accent")
            .mark(PropertyMark::Set {
                reset_to: Some("the theme's accent"),
            })
            .hint("Opens the Color Picker.")
            .color(ui, &cols, egui::Color32::WHITE);
        control_at.set(out.control);
        reset_seen.set(reset_seen.get() | out.reset);
    };
    settle(&ctx, 400.0, None, &mut body);
    let control = control_at.get();
    let dot = Pos2::new(control.left() - 8.0, TOP + 15.0);
    click_at(&ctx, dot, &mut body);
    assert!(reset_seen.get(), "the click on the mark reports a reset");
    for at in [
        Pos2::new(LEFT + 10.0, TOP + 15.0),
        Pos2::new(control.left() + 10.0, TOP + 15.0),
    ] {
        let hinted = settle(&ctx, 400.0, Some(at), &mut body);
        assert!(
            texts(&hinted)
                .iter()
                .any(|(t, _)| t == "Opens the Color Picker."),
            "the hint at {at:?} is shown: {:?}",
            texts(&hinted)
        );
    }
}

/// Two rows with one label are told apart by a count over that label only,
/// and the count restarts every frame: a row above with another label never
/// moves the first one's id.
#[test]
fn the_same_label_count_counts_only_that_label_and_restarts_each_frame() {
    let ctx = ctx_at(100);
    let seen = std::cell::RefCell::new(Vec::new());
    let mut body = |ui: &mut Ui| {
        let mut seen = seen.borrow_mut();
        seen.clear();
        seen.push(same_label_index(ui, "Width"));
        seen.push(same_label_index(ui, "Gap"));
        seen.push(same_label_index(ui, "Width"));
    };
    frame(&ctx, 0.1, 300.0, Vec::new(), &mut body);
    assert_eq!(*seen.borrow(), vec![0, 0, 1]);
    frame(&ctx, 0.2, 300.0, Vec::new(), &mut body);
    assert_eq!(*seen.borrow(), vec![0, 0, 1], "restarts every frame");
}
