//! Text centring in every field and dropdown, measured from real pixels
//! (Properties study: "equal space above and below what you see, within 1
//! pixel"): the ink of the text is found in a drawn picture of the control and
//! its middle is compared with the box's. Letters are judged by their lowercase
//! middle (a word of x-height letters), digits by the digits, and a mark such
//! as "<>" by the mark itself.

use crate::dropdown::Dropdown;
use crate::ink_probe::render;
use crate::value_field::{NumberField, ValueField};
use egui::{Color32, Context, Rect, Ui, UiBuilder, Vec2};

/// What the scene draws, by row.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Number,
    Text,
    Menu,
}

/// (kind, text) rows. "common" has only x-height letters, so its ink is the
/// lowercase band; "2050" is all digits; "<>" is a mark.
const ROWS: [(Kind, &str); 7] = [
    (Kind::Number, "2050"),
    (Kind::Text, "common"),
    (Kind::Text, "2050"),
    (Kind::Text, "<>"),
    (Kind::Menu, "common"),
    (Kind::Menu, "2050"),
    (Kind::Menu, "<>"),
];

const ROW_PITCH: f32 = 44.0;
const WIDTH: f32 = 170.0;

/// The measured scales: (pixels per point, Text Size percent, panel zoom).
const SCALES: [(f32, u16, f32); 7] = [
    (1.0, 100, 1.0),
    (1.25, 100, 1.0),
    (1.0, 100, 1.25),
    (1.25, 100, 1.25),
    (1.0, 125, 1.0),
    (1.0, 150, 1.0),
    (1.25, 150, 1.0),
];

fn context(ppp: f32, text: u16) -> Context {
    let ctx = Context::default();
    ctx.set_visuals(egui::Visuals::dark());
    crate::theme::apply_text_scale(&ctx, crate::theme::TextScale::new(text));
    ctx.set_pixels_per_point(ppp);
    ctx
}

/// How far each row's ink middle is from its box's middle, in physical pixels.
fn offsets(ppp: f32, text: u16, zoom: f32) -> Vec<(Kind, &'static str, f32)> {
    let ctx = context(ppp, text);
    let mut boxes: Vec<Rect> = Vec::new();
    let mut fills: Vec<Color32> = Vec::new();
    let mut ink = Color32::WHITE;
    let mut s = 1.0;
    let raster = render(
        &ctx,
        Vec2::new(WIDTH + 20.0, ROW_PITCH * ROWS.len() as f32 + 10.0),
        Color32::from_gray(40),
        |ui: &mut Ui| {
            boxes.clear();
            fills.clear();
            crate::window_zoom::apply(ui, zoom);
            s = crate::theme::current_text_scale(ui);
            ink = ui.visuals().text_color();
            for (i, (kind, text)) in ROWS.iter().enumerate() {
                let origin = egui::pos2(10.0, 8.0 + i as f32 * ROW_PITCH);
                let area = Rect::from_min_size(origin, Vec2::new(WIDTH, 30.0 * s));
                let mut rect = Rect::NOTHING;
                let mut fill = crate::sketch::field_fill(ui);
                ui.scope_builder(UiBuilder::new().max_rect(area), |ui| match kind {
                    Kind::Number => {
                        let mut v: f64 = text.parse().unwrap();
                        rect = NumberField::new(&mut v, 0.0..=9999.0)
                            .decimals(0)
                            .width(WIDTH)
                            .show(ui)
                            .rect;
                    }
                    Kind::Text => {
                        let mut t = (*text).to_owned();
                        rect = ValueField::singleline(&mut t)
                            .with(|e| e.desired_width(WIDTH))
                            .show(ui)
                            .response
                            .response
                            .rect;
                    }
                    Kind::Menu => {
                        fill = crate::dropdown::DropdownStyle::for_ui(ui).control_fill;
                        rect = Dropdown::new(("centre", i))
                            .selected_text(*text)
                            .options([*text])
                            .width(WIDTH)
                            .show(ui)
                            .response
                            .rect;
                    }
                });
                boxes.push(rect);
                fills.push(fill);
            }
        },
    );
    boxes
        .iter()
        .zip(&fills)
        .zip(ROWS)
        .map(|((rect, fill), (kind, text))| {
            // Inside the outline, clear of the arrow at the right of a menu.
            let right = match kind {
                Kind::Menu => rect.right() - 26.0 * s,
                _ => rect.right() - 3.0 * s,
            };
            let area = Rect::from_min_max(
                egui::pos2(rect.left() + 3.0 * s, rect.top() + 2.0),
                egui::pos2(right, rect.bottom() - 2.0),
            );
            let (top, bottom) = raster
                .ink_rows(area, *fill, ink, 0.45)
                .unwrap_or_else(|| panic!("{kind:?} {text}: no ink in {area:?}"));
            let middle = (top + bottom) / 2.0;
            (kind, text, middle - rect.center().y * ppp)
        })
        .collect()
}

#[test]
fn text_is_within_1_pixel_of_the_middle_in_every_field_and_dropdown() {
    let mut bad = Vec::new();
    for (ppp, text, zoom) in SCALES {
        for (kind, word, off) in offsets(ppp, text, zoom) {
            println!("{ppp}x text {text}% zoom {zoom}: {kind:?} {word:?} {off:+.2}");
            if off.abs() > 1.0 {
                bad.push(format!(
                    "{ppp}x text {text}% zoom {zoom}: {kind:?} {word:?} is {off:+.2} px off"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
