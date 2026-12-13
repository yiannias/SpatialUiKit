//! The control's sample (a swatch or a line) and what it gives up when the
//! control is too narrow: the line goes first, the swatch shrinks from 24 to
//! 18, and only then is the name cut in the middle, its full text in the hint.

use super::*;
use egui::{RawInput, Shape};
use std::cell::RefCell;

fn ctx_at(percent: u16) -> egui::Context {
    let ctx = egui::Context::default();
    crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(percent));
    ctx
}

#[derive(Clone, Copy)]
enum Kind {
    Line,
    Swatch,
}

fn sample(kind: Kind) -> ControlSample<'static> {
    match kind {
        Kind::Line => ControlSample::line(1.5, Color32::PLACEHOLDER),
        Kind::Swatch => ControlSample::swatch(Color32::PLACEHOLDER),
    }
}

const LEFT: f32 = 10.0;
const TOP: f32 = 10.0;

/// One frame of a closed control `width` wide. Returns the sample widths it
/// was painted at, and every text painted.
fn frame(
    ctx: &egui::Context,
    time: f64,
    events: Vec<Event>,
    width: f32,
    kind: Kind,
    text: &str,
) -> (Vec<f32>, Vec<String>) {
    let painted = RefCell::new(Vec::new());
    let widths = RefCell::new(Vec::new());
    let out = crate::layout_output(ctx.run_ui(
        RawInput {
            time: Some(time),
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 300.0))),
            ..Default::default()
        },
        |ui| {
            let rect = Rect::from_min_size(
                Pos2::new(LEFT, TOP),
                Vec2::new(
                    width,
                    crate::spacing::row_control_height(ui, &FontId::proportional(12.0)),
                ),
            );
            let base = match kind {
                Kind::Line => ControlSample::line(1.5, Color32::PLACEHOLDER),
                Kind::Swatch => ControlSample::swatch(Color32::PLACEHOLDER),
            };
            let probe = ControlSample::new(base.width, base.height, |_, r| {
                widths.borrow_mut().push(r.width());
            });
            let probe = match base.shrunk {
                Some(w) => probe.shrinks_to(w),
                None => probe,
            };
            Dropdown::new(("sample", text))
                .selected_text(text)
                .control_sample(probe)
                .at_rect(rect)
                .show(ui);
        },
    ));
    fn walk(shape: &Shape, found: &mut Vec<String>) {
        match shape {
            Shape::Text(t) => found.push(t.galley.text().to_owned()),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, found)),
            _ => {}
        }
    }
    for s in &out.shapes {
        walk(&s.shape, &mut painted.borrow_mut());
    }
    let widths = widths.into_inner();
    (widths, painted.into_inner())
}

/// The control row's font width of `text` in this context.
fn text_width(ctx: &egui::Context, text: &str) -> f32 {
    let mut w = 0.0;
    ctx.run_ui(RawInput::default(), |ui| {
        let font = crate::spacing::row_text_font(ui);
        w = ui
            .painter()
            .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
            .size()
            .x;
    })
    .drop_without_applying_deltas();
    w
}

fn settled(percent: u16, width: f32, kind: Kind, text: &str) -> (Vec<f32>, Vec<String>) {
    let ctx = ctx_at(percent);
    frame(&ctx, 0.0, Vec::new(), width, kind, text);
    frame(&ctx, 0.1, Vec::new(), width, kind, text)
}

#[test]
fn the_fit_rule_drops_a_line_and_shrinks_a_swatch() {
    let line = sample(Kind::Line);
    let swatch = sample(Kind::Swatch);
    // Room 100, text 40, gap 6: 24 + 6 + 40 = 70 fits.
    assert_eq!(sample_fit(100.0, 40.0, 6.0, &line, 1.0), Some(24.0));
    assert_eq!(sample_fit(100.0, 40.0, 6.0, &swatch, 1.0), Some(24.0));
    // Room 60: the line goes, the swatch keeps 18.
    assert_eq!(sample_fit(60.0, 40.0, 6.0, &line, 1.0), None);
    assert_eq!(sample_fit(60.0, 40.0, 6.0, &swatch, 1.0), Some(18.0));
    // Room 30, text 40: the swatch stays at 18 and the name is cut.
    assert_eq!(sample_fit(30.0, 40.0, 6.0, &swatch, 1.0), Some(18.0));
    // No text: a swatch is whole whenever it fits.
    assert_eq!(sample_fit(60.0, 0.0, 6.0, &swatch, 1.0), Some(24.0));
    // At 150% text the sizes are 1.5 times.
    assert_eq!(sample_fit(300.0, 40.0, 9.0, &swatch, 1.5), Some(36.0));
    assert_eq!(sample_fit(90.0, 60.0, 9.0, &swatch, 1.5), Some(27.0));
}

#[test]
fn a_line_sample_shows_when_it_fits_and_goes_before_the_text_is_cut() {
    let tw = text_width(&ctx_at(100), "0.50 mm");
    // The inset is 8, the sample 24 and 6 after it, the arrow's room 22.
    let with_line = 8.0 + 24.0 + 6.0 + tw + 22.0;
    let (wide, texts) = settled(100, with_line + 1.0, Kind::Line, "0.50 mm");
    assert_eq!(wide, vec![24.0]);
    assert!(texts.contains(&"0.50 mm".to_owned()), "{texts:?}");

    let (narrow, texts) = settled(100, with_line - 2.0, Kind::Line, "0.50 mm");
    assert!(narrow.is_empty(), "the line went first: {narrow:?}");
    assert!(
        texts.contains(&"0.50 mm".to_owned()),
        "the value is whole: {texts:?}"
    );
}

#[test]
fn a_swatch_shrinks_to_18_and_then_the_name_is_cut_in_the_middle() {
    let tw = text_width(&ctx_at(100), "Continuous");
    let big = 8.0 + 24.0 + 6.0 + tw + 22.0;
    let small = 8.0 + 18.0 + 6.0 + tw + 22.0;
    let (wide, texts) = settled(100, big + 1.0, Kind::Swatch, "Continuous");
    assert_eq!(wide, vec![24.0]);
    assert!(texts.contains(&"Continuous".to_owned()));

    let (mid, texts) = settled(100, small + 1.0, Kind::Swatch, "Continuous");
    assert_eq!(mid, vec![18.0], "the swatch shrank");
    assert!(texts.contains(&"Continuous".to_owned()), "{texts:?}");

    let (narrow, texts) = settled(100, small - 14.0, Kind::Swatch, "Continuous");
    assert_eq!(narrow, vec![18.0], "the swatch stays at 18");
    let cut = texts
        .iter()
        .find(|t| t.contains('…'))
        .unwrap_or_else(|| panic!("the name is cut: {texts:?}"));
    assert!(
        !cut.starts_with('…') && !cut.ends_with('…'),
        "cut in the middle: {cut}"
    );
    assert!(cut.starts_with('C') && cut.ends_with('s'), "{cut}");
}

#[test]
fn the_sample_scales_with_the_text() {
    let (wide, _) = settled(150, 260.0, Kind::Swatch, "Red");
    assert_eq!(wide, vec![36.0]);
}

/// Real pointer events: a name that was cut shows in full in the hint, and a
/// whole name shows no second copy.
#[test]
fn a_cut_name_shows_in_full_in_the_hint() {
    let at = Pos2::new(LEFT + 40.0, TOP + 11.0);
    for (width, copies) in [(90.0, 1), (200.0, 1)] {
        let ctx = ctx_at(100);
        let delay = f64::from(ctx.global_style().interaction.tooltip_delay);
        let mut all = Vec::new();
        for i in 0..4 {
            let events = if i == 0 {
                vec![Event::PointerMoved(at)]
            } else {
                Vec::new()
            };
            let time = if i == 0 {
                0.0
            } else {
                delay + 0.2 * f64::from(i)
            };
            let (_, texts) = frame(&ctx, time, events, width, Kind::Swatch, "Continuous");
            all = texts;
        }
        // At 90 the control shows a cut name, so the one whole copy is the
        // hint; at 200 the one whole copy is the control, and no hint adds a second.
        let whole = all.iter().filter(|t| *t == "Continuous").count();
        assert_eq!(whole, copies, "{width} wide: {all:?}");
        let cut = all.iter().any(|t| t.contains('…'));
        assert_eq!(cut, width < 100.0, "{width} wide: {all:?}");
    }
}
