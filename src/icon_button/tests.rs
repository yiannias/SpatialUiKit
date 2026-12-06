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
