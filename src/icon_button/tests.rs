use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};

const HIGHLIGHT: Color32 = Color32::from_rgb(104, 222, 158);

fn rects(out: &egui::FullOutput) -> Vec<(Rect, Color32, f32, Color32)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(Rect, Color32, f32, Color32)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Rect(r) => out.push((r.rect, r.fill, r.stroke.width, r.stroke.color)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &out.shapes {
        walk(&c.shape, &mut v);
    }
    v
}

fn texts(out: &egui::FullOutput) -> Vec<(String, Color32)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(String, Color32)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.fallback_color)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &out.shapes {
        walk(&c.shape, &mut v);
    }
    v
}

/// Every line segment's two ends.
fn lines(out: &egui::FullOutput) -> Vec<[Pos2; 2]> {
    fn walk(s: &egui::Shape, out: &mut Vec<[Pos2; 2]>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::LineSegment { points, .. } => out.push(*points),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &out.shapes {
        walk(&c.shape, &mut v);
    }
    v
}

struct Fx {
    ctx: egui::Context,
    frame: u32,
}

impl Fx {
    fn new(dark: bool) -> Self {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.0);
        ctx.set_visuals(if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        });
        Self { ctx, frame: 0 }
    }
    fn run(&mut self, events: Vec<Event>, f: &mut dyn FnMut(&mut Ui)) -> egui::FullOutput {
        self.frame += 1;
        crate::layout_output(self.ctx.run_ui(
            RawInput {
                time: Some(self.frame as f64 / 60.0),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 200.0))),
                ..Default::default()
            },
            f,
        ))
    }
}

const AT: Rect = Rect {
    min: Pos2::new(20.0, 20.0),
    max: Pos2::new(50.0, 48.0),
};

fn letter(on: bool, enabled: bool, clicks: &mut u32) -> impl FnMut(&mut Ui) + '_ {
    move |ui: &mut Ui| {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(AT));
        let r = IconButton::letter(egui::RichText::new("B").strong(), AT.size(), HIGHLIGHT)
            .on(on)
            .enabled(enabled)
            .hint("Bold")
            .show(&mut child);
        if r.clicked() {
            *clicks += 1;
        }
    }
}

#[test]
fn at_rest_it_has_no_chrome_and_a_quiet_content_colour() {
    for dark in [true, false] {
        let mut fx = Fx::new(dark);
        let mut clicks = 0;
        let mut show = letter(false, true, &mut clicks);
        fx.run(Vec::new(), &mut show);
        let out = fx.run(Vec::new(), &mut show);
        assert!(rects(&out).is_empty(), "no chrome at rest");
        let v = fx.ctx.global_style().visuals.clone();
        let want = if dark {
            InterfaceColors::DARK.text_label
        } else {
            v.widgets.inactive.fg_stroke.color
        };
        assert_eq!(texts(&out), vec![("B".to_owned(), want)]);
    }
}

#[test]
fn on_it_draws_the_highlight_tint_and_a_one_point_frame() {
    let mut fx = Fx::new(true);
    let mut clicks = 0;
    let mut show = letter(true, true, &mut clicks);
    fx.run(Vec::new(), &mut show);
    let out = fx.run(Vec::new(), &mut show);
    let r = rects(&out);
    assert_eq!(
        r,
        vec![
            (
                AT,
                HIGHLIGHT.gamma_multiply(0.16),
                0.0,
                Color32::TRANSPARENT
            ),
            (AT, Color32::TRANSPARENT, 1.0, HIGHLIGHT.gamma_multiply(0.7)),
        ]
    );
    assert_eq!(texts(&out), vec![("B".to_owned(), HIGHLIGHT)]);
}

#[test]
fn hover_washes_and_brightens_and_a_click_reports() {
    let mut fx = Fx::new(true);
    let mut clicks = 0;
    {
        let mut show = letter(false, true, &mut clicks);
        fx.run(vec![Event::PointerMoved(AT.center())], &mut show);
        let out = fx.run(Vec::new(), &mut show);
        let v = fx.ctx.global_style().visuals.clone();
        assert_eq!(
            rects(&out),
            vec![(
                AT,
                v.widgets.hovered.weak_bg_fill,
                0.0,
                Color32::TRANSPARENT
            )]
        );
        assert_eq!(texts(&out)[0].1, v.strong_text_color());
        for pressed in [true, false] {
            fx.run(
                vec![Event::PointerButton {
                    pos: AT.center(),
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                &mut show,
            );
        }
    }
    assert_eq!(clicks, 1);
}

#[test]
fn disabled_it_fades_never_washes_and_never_clicks() {
    let mut fx = Fx::new(true);
    let mut clicks = 0;
    {
        let mut show = letter(false, false, &mut clicks);
        fx.run(vec![Event::PointerMoved(AT.center())], &mut show);
        let out = fx.run(Vec::new(), &mut show);
        assert!(rects(&out).is_empty());
        let v = fx.ctx.global_style().visuals.clone();
        assert_eq!(texts(&out)[0].1, v.weak_text_color().gamma_multiply(0.6));
        for pressed in [true, false] {
            fx.run(
                vec![Event::PointerButton {
                    pos: AT.center(),
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                &mut show,
            );
        }
    }
    assert_eq!(clicks, 0);
}

#[test]
fn a_glyph_button_paints_its_glyph_in_the_state_colour_inside_the_pad() {
    let mut fx = Fx::new(true);
    let seen = std::cell::RefCell::new(Vec::new());
    let paint = |_: &Painter, r: Rect, c: Color32| seen.borrow_mut().push((r, c));
    let mut show = |ui: &mut Ui| {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(AT));
        IconButton::glyph(&paint, AT.size(), HIGHLIGHT)
            .on(true)
            .hint("Left")
            .show(&mut child);
    };
    fx.run(Vec::new(), &mut show);
    fx.run(Vec::new(), &mut show);
    assert_eq!(seen.borrow().last(), Some(&(AT.shrink(6.0), HIGHLIGHT)));
}

#[test]
fn it_announces_its_name_and_on_state() {
    let mut fx = Fx::new(true);
    fx.ctx.enable_accesskit();
    let mut clicks = 0;
    let mut show = letter(true, true, &mut clicks);
    fx.run(Vec::new(), &mut show);
    let out = fx.run(Vec::new(), &mut show);
    let update = out
        .platform_output
        .accesskit_update
        .expect("accesskit is on");
    assert!(update.nodes.iter().any(|(_, n)| n.label() == Some("B")
        && n.role() == egui::accesskit::Role::Button
        && n.toggled() == Some(egui::accesskit::Toggled::True)));
}

#[test]
fn paint_state_returns_the_content_colour_for_every_state() {
    egui::__run_test_ui(|ui| {
        let v = ui.visuals().clone();
        let r = Rect::from_min_size(Pos2::ZERO, Vec2::splat(20.0));
        let s = |on, enabled, hovered| IconButtonState {
            on,
            enabled,
            hovered,
        };
        assert_eq!(
            paint_state(ui, r, HIGHLIGHT, s(true, true, false)),
            HIGHLIGHT
        );
        assert_eq!(
            paint_state(ui, r, HIGHLIGHT, s(true, true, true)),
            HIGHLIGHT
        );
        assert_eq!(
            paint_state(ui, r, HIGHLIGHT, s(false, true, true)),
            v.strong_text_color()
        );
        assert_eq!(
            paint_state(ui, r, HIGHLIGHT, s(false, true, false)),
            rest_color(&v)
        );
        assert_eq!(
            paint_state(ui, r, HIGHLIGHT, s(true, false, true)),
            v.weak_text_color().gamma_multiply(0.6)
        );
    });
}

fn group_of_three(ui: &mut Ui) -> (Vec<Rect>, Rect) {
    let paint = |_: &Painter, _: Rect, _: Color32| {};
    let mut buttons = Vec::new();
    let out = group(ui, |ui| {
        for on in [true, false, false] {
            buttons.push(
                IconButton::glyph(&paint, Vec2::new(30.0, 28.0), HIGHLIGHT)
                    .on(on)
                    .show(ui)
                    .rect,
            );
        }
    });
    (buttons, out.response.rect)
}

#[test]
fn a_group_outlines_its_buttons_with_nesting_corners_and_two_point_gaps() {
    for (dark, tokens) in [(true, false), (false, false), (true, true)] {
        let mut fx = Fx::new(dark);
        if tokens {
            let mut colors = InterfaceColors::DARK;
            colors.frame = Color32::from_rgb(1, 2, 3);
            crate::interface_tokens::set_interface_colors(&fx.ctx, Some(colors));
        }
        let mut got = (Vec::new(), Rect::NOTHING);
        let out = {
            let mut show = |ui: &mut Ui| {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(
                    Pos2::new(10.0, 10.0),
                    Vec2::new(280.0, 100.0),
                )));
                got = group_of_three(&mut child);
            };
            fx.run(Vec::new(), &mut show);
            fx.run(Vec::new(), &mut show)
        };
        let (buttons, outer) = got;
        // The buttons sit 2 apart, 2 (plus the 1 px line) inside the outline.
        assert_eq!(buttons[1].left() - buttons[0].right(), GROUP_GAP);
        assert_eq!(buttons[2].left() - buttons[1].right(), GROUP_GAP);
        assert_eq!(buttons[0].left() - outer.left(), GROUP_GAP + 1.0);
        assert_eq!(buttons[0].top() - outer.top(), GROUP_GAP + 1.0);
        assert_eq!(outer.right() - buttons[2].right(), GROUP_GAP + 1.0);
        assert_eq!(outer.bottom() - buttons[0].bottom(), GROUP_GAP + 1.0);
        // One outline: no fill, 1 px, the frame colour, radius 8.
        let want = if tokens {
            Color32::from_rgb(1, 2, 3)
        } else if dark {
            InterfaceColors::DARK.frame
        } else {
            fx.ctx
                .global_style()
                .visuals
                .widgets
                .noninteractive
                .bg_stroke
                .color
        };
        let frames: Vec<_> = rects(&out)
            .into_iter()
            .filter(|(r, ..)| *r == outer)
            .collect();
        assert_eq!(
            frames,
            vec![(outer, Color32::TRANSPARENT, 1.0, want)],
            "dark {dark} tokens {tokens}"
        );
        // The on button's own tint and frame still paint inside it.
        assert!(rects(&out)
            .iter()
            .any(|(r, f, ..)| *r == buttons[0] && *f == HIGHLIGHT.gamma_multiply(ON_TINT)));
    }
}

#[test]
fn a_group_passes_its_buttons_clicks_through() {
    let mut fx = Fx::new(true);
    let mut clicked = Vec::new();
    let paint = |_: &Painter, _: Rect, _: Color32| {};
    let rect = std::cell::Cell::new(Rect::NOTHING);
    let mut show = |ui: &mut Ui| {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(
            Pos2::new(10.0, 10.0),
            Vec2::new(280.0, 100.0),
        )));
        group(&mut child, |ui| {
            for i in 0..2 {
                let r = IconButton::glyph(&paint, Vec2::new(30.0, 28.0), HIGHLIGHT).show(ui);
                if i == 1 {
                    rect.set(r.rect);
                }
                if r.clicked() {
                    clicked.push(i);
                }
            }
        });
    };
    fx.run(Vec::new(), &mut show);
    let at = rect.get().center();
    fx.run(vec![Event::PointerMoved(at)], &mut show);
    for pressed in [true, false] {
        fx.run(
            vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
            &mut show,
        );
    }
    drop(show);
    assert_eq!(clicked, vec![1]);
}

/// Neutral White as SDB builds it: white surfaces, `#0F1013` strong text.
fn neutral_white() -> egui::Visuals {
    let mut v = egui::Visuals::light();
    v.panel_fill = Color32::WHITE;
    v.window_fill = Color32::WHITE;
    v.widgets.active.fg_stroke.color = Color32::from_rgb(0x0F, 0x10, 0x13);
    v
}

const MINT: Color32 = Color32::from_rgb(104, 222, 158);
const ORANGE: Color32 = Color32::from_rgb(255, 178, 82);
const YELLOW: Color32 = Color32::from_rgb(250, 214, 64);
const THEME_GREEN: Color32 = Color32::from_rgb(0x1E, 0x8F, 0x5A);

fn tint_over(ground: Color32, highlight: Color32) -> Color32 {
    let ch = |g: u8, h: u8| (g as f32 * (1.0 - ON_TINT) + h as f32 * ON_TINT).round() as u8;
    Color32::from_rgb(
        ch(ground.r(), highlight.r()),
        ch(ground.g(), highlight.g()),
        ch(ground.b(), highlight.b()),
    )
}

fn on() -> IconButtonState {
    IconButtonState {
        on: true,
        enabled: true,
        hovered: false,
    }
}

#[test]
fn on_in_neutral_white_mint_and_yellow_reach_text_contrast_on_their_tint() {
    let v = neutral_white();
    for hi in [MINT, YELLOW, THEME_GREEN] {
        let ground = tint_over(Color32::WHITE, hi);
        assert!(
            crate::os_style::contrast_ratio(hi, ground) < 4.5,
            "{hi:?} fails as is"
        );
        let fg = content_color(&v, hi, on());
        let ratio = crate::os_style::contrast_ratio(fg, ground);
        assert!(ratio >= 4.5, "{hi:?} -> {fg:?} only {ratio:.2}:1");
        // Only as far as needed: one step less of the strong text is short.
        let t = readable_mix(&v, hi);
        assert!(t > 0.0);
        let less = mix(hi, v.strong_text_color(), t - 1.0 / 255.0);
        assert!(
            crate::os_style::contrast_ratio(less, ground) < 4.5,
            "{hi:?} mixed further than needed"
        );
    }
}

#[test]
fn on_in_neutral_white_the_frame_takes_the_adjusted_colour_and_the_tint_the_highlight() {
    let mut fx = Fx::new(false);
    fx.ctx.set_visuals(neutral_white());
    for hi in [MINT, YELLOW] {
        let mut show = |ui: &mut Ui| {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(AT));
            IconButton::letter("B", AT.size(), hi)
                .on(true)
                .show(&mut child);
        };
        fx.run(Vec::new(), &mut show);
        let out = fx.run(Vec::new(), &mut show);
        let fg = content_color(&neutral_white(), hi, on());
        assert_ne!(fg, hi);
        assert_eq!(
            rects(&out),
            vec![
                (AT, hi.gamma_multiply(ON_TINT), 0.0, Color32::TRANSPARENT),
                (AT, Color32::TRANSPARENT, 1.0, fg.gamma_multiply(ON_FRAME)),
            ]
        );
        assert_eq!(texts(&out), vec![("B".to_owned(), fg)]);
    }
}

#[test]
fn on_in_dark_mint_orange_and_yellow_paint_exactly_as_before() {
    let mut fx = Fx::new(true);
    for hi in [MINT, ORANGE, YELLOW] {
        let mut show = |ui: &mut Ui| {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(AT));
            IconButton::letter("B", AT.size(), hi)
                .on(true)
                .show(&mut child);
        };
        fx.run(Vec::new(), &mut show);
        let out = fx.run(Vec::new(), &mut show);
        // The record from before the readability rule.
        assert_eq!(
            rects(&out),
            vec![
                (AT, hi.gamma_multiply(0.16), 0.0, Color32::TRANSPARENT),
                (AT, Color32::TRANSPARENT, 1.0, hi.gamma_multiply(0.7)),
            ]
        );
        assert_eq!(texts(&out), vec![("B".to_owned(), hi)]);
    }
}

/// The small plus: a 16 x 16 box, 1 line, radius 4, the + 8 across, inside a
/// 22 x 22 click area, at 100% and 150% text.
#[test]
fn the_small_plus_is_a_16_box_with_an_8_plus_in_a_22_click_area() {
    for percent in [100_u16, 150] {
        let s = f32::from(percent) / 100.0;
        let mut fx = Fx::new(true);
        crate::theme::apply_text_scale(&fx.ctx, crate::theme::TextScale::new(percent));
        let mut click_area = Rect::NOTHING;
        let mut show = |ui: &mut Ui| {
            click_area = plus_button(ui, "Add a command").rect;
        };
        fx.run(Vec::new(), &mut show);
        let out = fx.run(Vec::new(), &mut show);
        assert!(
            (click_area.width() - PLUS_CLICK * s).abs() < 0.01
                && (click_area.height() - PLUS_CLICK * s).abs() < 0.01,
            "{percent}%: {click_area:?}"
        );
        let boxes: Vec<Rect> = rects(&out)
            .into_iter()
            .filter(|(r, _, w, _)| *w == 1.0 && (r.width() - PLUS_BOX * s).abs() < 0.01)
            .map(|(r, ..)| r)
            .collect();
        assert_eq!(boxes.len(), 1, "{percent}%: {boxes:?}");
        assert!(
            (boxes[0].center() - click_area.center()).length() < 0.01,
            "{percent}%: {:?} in {:?}",
            boxes[0],
            click_area
        );
        let arms = lines(&out);
        assert_eq!(arms.len(), 2, "{percent}%: {arms:?}");
        for [a, b] in arms {
            assert!(
                ((b - a).length() - PLUS_ARM * s).abs() < 0.01,
                "{percent}%: {a:?} to {b:?}"
            );
            assert!(
                (a.x - b.x).abs() < 0.01 || (a.y - b.y).abs() < 0.01,
                "{percent}%: a straight + arm"
            );
        }
    }
}
