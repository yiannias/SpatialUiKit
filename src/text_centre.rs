//! One vertical centring rule for single lines of text (Chris, 2026-12-12:
//! "center by eye": the middle of the lowercase letters sits on the middle of
//! the field, not the middle of the line box). A line box holds ascenders and
//! descenders as well as the x-height, so centring the box puts lowercase text
//! high. The rule measures where the lowercase middle sits in a line, and a
//! caller places the line so that middle lands on its own centre.

use egui::{Color32, FontId, Ui};

/// Where the middle of the lowercase letters sits in one line of `font`:
/// points below the top of the line box (its galley row). Measured from the
/// ink of a lowercase `x`, the letter whose middle is the x-height's.
pub fn lowercase_middle(ui: &Ui, font: &FontId) -> f32 {
    let galley = ui
        .painter()
        .layout_no_wrap("x".to_owned(), font.clone(), Color32::WHITE);
    let glyph = galley
        .rows
        .first()
        .and_then(|row| row.glyphs.first())
        .expect("an x has a glyph");
    let uv = glyph.uv_rect;
    // The glyph's baseline is `pos.y` below the row's top; the ink runs from
    // `uv.offset.y` to the bottom of the glyph's own size, both measured
    // from that baseline. The lowercase middle is halfway up the ink.
    let ink_top = glyph.pos.y + uv.offset.y;
    ink_top + uv.size.y / 2.0
}

/// How far a centred line box (the way egui centres text) must move so its
/// lowercase middle, not its box middle, sits on the centre: points, positive
/// downward. Independent of the field's height, so a field can apply it as a
/// fixed margin.
pub fn lowercase_shift(ui: &Ui, font: &FontId) -> f32 {
    let row_height = ui
        .painter()
        .layout_no_wrap("x".to_owned(), font.clone(), Color32::WHITE)
        .size()
        .y;
    row_height / 2.0 - lowercase_middle(ui, font)
}

/// Where the middle of the digits sits in one line of `font`: points below the
/// top of the line box. Measured from the ink of a `0`, the digit whose middle
/// is the figures' middle (digits are taller than the lowercase letters, so
/// their middle sits higher than the lowercase middle).
pub fn digit_middle(ui: &Ui, font: &FontId) -> f32 {
    let galley =
        ui.painter()
            .layout_no_wrap("0".to_owned(), font.clone(), ui.visuals().text_color());
    let glyph = galley
        .rows
        .first()
        .and_then(|row| row.glyphs.first())
        .expect("a 0 has a glyph");
    let uv = glyph.uv_rect;
    glyph.pos.y + uv.offset.y + uv.size.y / 2.0
}

/// How far a centred line box must move so the middle of its digits, not its
/// box middle, sits on the centre: points, positive downward. A number field
/// applies it (fractionally) to its text.
pub fn digit_shift(ui: &Ui, font: &FontId) -> f32 {
    let row_height = ui
        .painter()
        .layout_no_wrap("x".to_owned(), font.clone(), ui.visuals().text_color())
        .size()
        .y;
    row_height / 2.0 - digit_middle(ui, font)
}

/// What a line of text is centred by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Middle {
    /// The text has a digit: the middle of the digits.
    Digits,
    /// No digit but a lowercase letter: the middle of the lowercase letters.
    Lowercase,
    /// Neither ("<>", "ABC", "-"): the middle of the text's own ink.
    Mark,
}

/// Which middle `text` is centred by: its digits when it has a number, else
/// its lowercase letters, else the mark itself.
pub fn middle_kind(text: &str) -> Middle {
    if text.chars().any(|c| c.is_ascii_digit()) {
        Middle::Digits
    } else if text.chars().any(char::is_lowercase) {
        Middle::Lowercase
    } else {
        Middle::Mark
    }
}

/// Where the middle of `text`'s own ink sits in one line of `font`: points
/// below the top of the line box. For text with no digit and no lowercase
/// letter, such as "<>".
pub fn mark_middle(ui: &Ui, font: &FontId, text: &str) -> f32 {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE);
    let mut top = f32::INFINITY;
    let mut bottom = f32::NEG_INFINITY;
    for row in &galley.rows {
        for glyph in &row.glyphs {
            let size = glyph.uv_rect.size;
            if size.y <= 0.0 {
                continue;
            }
            let t = row.pos.y + glyph.pos.y + glyph.uv_rect.offset.y;
            top = top.min(t);
            bottom = bottom.max(t + size.y);
        }
    }
    if top > bottom {
        return lowercase_middle(ui, font);
    }
    (top + bottom) / 2.0
}

/// Where the middle `text` is centred by (see [`middle_kind`]) sits in one
/// line of `font`: points below the top of the line box.
pub fn middle_of(ui: &Ui, font: &FontId, text: &str) -> f32 {
    match middle_kind(text) {
        Middle::Digits => digit_middle(ui, font),
        Middle::Lowercase => lowercase_middle(ui, font),
        Middle::Mark => mark_middle(ui, font, text),
    }
}

/// How far a centred line box must move so the middle of `text` (see
/// [`middle_kind`]) sits on the centre: points, positive downward.
pub fn shift_for(ui: &Ui, font: &FontId, text: &str) -> f32 {
    let row_height = ui
        .painter()
        .layout_no_wrap("x".to_owned(), font.clone(), Color32::WHITE)
        .size()
        .y;
    row_height / 2.0 - middle_of(ui, font, text)
}

/// The top of a line box, in points, whose middle for `text` lands on `centre_y`.
pub fn line_top_for_text(ui: &Ui, font: &FontId, text: &str, centre_y: f32) -> f32 {
    centre_y - middle_of(ui, font, text)
}

/// The top of a line box, in points, whose lowercase middle lands on `centre_y`.
pub fn line_top_for_lowercase_middle(ui: &Ui, font: &FontId, centre_y: f32) -> f32 {
    centre_y - lowercase_middle(ui, font)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure(ppp: f32, font: FontId) -> (f32, f32, f32) {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(ppp);
        let mut out = (0.0, 0.0, 0.0);
        let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.painter();
            let row = |s: &str| {
                let g = painter.layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE);
                let glyph = &g.rows[0].glyphs[0];
                (glyph.pos.y, glyph.uv_rect.offset.y, glyph.uv_rect.size.y)
            };
            let (base, off, size) = row("x");
            let (_, hoff, hsize) = row("H");
            out = (
                lowercase_middle(ui, &font),
                // The capital's ink top must sit higher than the x's.
                (base + off) - (base + hoff),
                size - hsize,
            );
        });
        frame.textures_delta.clear();
        out
    }

    #[test]
    fn the_lowercase_middle_sits_between_the_baseline_and_the_x_height() {
        for ppp in [1.0, 1.25, 1.5] {
            let (middle, capital_gap, _) = measure(ppp, FontId::proportional(14.0));
            let line = 14.0 * 1.2;
            assert!(middle > 0.0 && middle < line, "at {ppp}x: {middle}");
            // A capital's ink rises above an x's, so the x's top is lower.
            assert!(
                capital_gap > 0.0,
                "at {ppp}x: a capital is taller, gap {capital_gap}"
            );
        }
    }

    /// The lowercase middle of text painted at `centre_y` lands on `centre_y`,
    /// at 100%, 125% and 150%, for a line the dropdown paints. Red until the
    /// dropdown centres its text by this rule.
    #[test]
    fn dropdown_text_is_centred_by_its_lowercase_middle_at_every_scale() {
        for ppp in [1.0, 1.25, 1.5] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let font = FontId::proportional(14.0);
            let centre = 28.0;
            let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
                crate::dropdown::paint_text(
                    ui,
                    egui::pos2(10.0, centre),
                    200.0,
                    "Continuous",
                    false,
                    &font,
                    Color32::WHITE,
                );
            });
            frame.textures_delta.clear();
            let text = frame
                .shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::epaint::Shape::Text(t) => Some(t.pos.y),
                    _ => None,
                })
                .expect("the dropdown paints its text");
            let ctx2 = egui::Context::default();
            ctx2.set_pixels_per_point(ppp);
            let mut middle = 0.0;
            let mut out = ctx2.run_ui(egui::RawInput::default(), |ui| {
                middle = lowercase_middle(ui, &font);
            });
            out.textures_delta.clear();
            let lowercase_centre = text + middle;
            assert!(
                (lowercase_centre - centre).abs() <= 0.25,
                "at {ppp}x the lowercase middle is at {lowercase_centre}, the field's centre is {centre}"
            );
        }
    }
}

#[cfg(test)]
mod render_dump {
    //! Dumps the triangles and the font atlas for the centring render
    //! (`docs/render/2026-12-12_text-centring-render.py`). Run:
    //! `TEXT_CENTRE_DUMP_DIR=<dir> cargo test --lib dump_text_centring -- --ignored`.
    use super::*;
    use egui::epaint::Primitive;
    use egui::{Pos2, Rect, Vec2};
    use std::fmt::Write as _;
    use std::io::Write as _;

    /// The dropdown's closed field and a value field, each 28 points tall,
    /// with a guide at each field's centre so the centring shows.
    fn scene(ui: &mut Ui, font: &FontId, value: &mut String) {
        let dropdown = Rect::from_min_size(Pos2::new(10.0, 14.0), Vec2::new(160.0, 28.0));
        ui.painter().rect_stroke(
            dropdown,
            0.0,
            egui::Stroke::new(1.0, Color32::from_rgb(90, 90, 96)),
            egui::StrokeKind::Inside,
        );
        crate::dropdown::paint_text(
            ui,
            Pos2::new(dropdown.left() + 8.0, dropdown.center().y),
            140.0,
            "Continuous",
            false,
            font,
            Color32::from_rgb(220, 220, 224),
        );
        ui.painter().line_segment(
            [
                Pos2::new(dropdown.left() - 4.0, dropdown.center().y),
                Pos2::new(dropdown.right() + 4.0, dropdown.center().y),
            ],
            egui::Stroke::new(0.5, Color32::RED),
        );
        let field = Rect::from_min_size(Pos2::new(10.0, 60.0), Vec2::new(160.0, 28.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
            let _ = crate::value_field::ValueField::singleline(value)
                .with(|e| {
                    e.id(egui::Id::unique("centre_field"))
                        .desired_width(160.0)
                        .min_size(Vec2::new(0.0, 28.0))
                })
                .show(ui);
        });
        ui.painter().line_segment(
            [
                Pos2::new(field.left() - 4.0, field.center().y),
                Pos2::new(field.right() + 4.0, field.center().y),
            ],
            egui::Stroke::new(0.5, Color32::RED),
        );
    }

    #[test]
    #[ignore = "writes the centring render dumps; set TEXT_CENTRE_DUMP_DIR and run with --ignored"]
    fn dump_text_centring() {
        let Some(dir) = std::env::var_os("TEXT_CENTRE_DUMP_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("out dir");
        let font = FontId::proportional(14.0);
        for ppp in [1.0f32, 1.25, 1.5] {
            let percent = (ppp * 100.0) as u32;
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut atlas: Option<egui::ColorImage> = None;
            let mut value = "continuous".to_owned();
            let mut last_shapes = Vec::new();
            for frame in 0..4 {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        time: Some(frame as f64 * 0.05),
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 100.0))),
                        ..Default::default()
                    },
                    |ui| scene(ui, &font, &mut value),
                );
                for delta in out
                    .textures_delta
                    .set
                    .iter()
                    .flat_map(|(_, deltas)| deltas.iter())
                {
                    let egui::epaint::ImageData::Color(image) = &delta.image;
                    match (delta.pos, atlas.as_mut()) {
                        (None, _) => atlas = Some((**image).clone()),
                        (Some([x, y]), Some(full)) => {
                            for row in 0..image.size[1] {
                                for col in 0..image.size[0] {
                                    let src = image.pixels[row * image.size[0] + col];
                                    let dst = (y + row) * full.size[0] + (x + col);
                                    full.pixels[dst] = src;
                                }
                            }
                        }
                        (Some(_), None) => {}
                    }
                }
                out.textures_delta.clear();
                last_shapes = out.shapes;
            }
            let atlas = atlas.expect("the font atlas was uploaded");
            let mut bytes = Vec::new();
            for px in &atlas.pixels {
                bytes.extend_from_slice(&[px.r(), px.g(), px.b(), px.a()]);
            }
            let mut atlas_file = std::fs::File::create(dir.join(format!("atlas-{percent}.bin")))
                .expect("atlas file");
            atlas_file
                .write_all(format!("{} {}\n", atlas.size[0], atlas.size[1]).as_bytes())
                .and_then(|_| atlas_file.write_all(&bytes))
                .expect("write atlas");
            let primitives = ctx.tessellate(last_shapes, ppp);
            let mut text = String::new();
            for clipped in &primitives {
                let Primitive::Mesh(mesh) = &clipped.primitive else {
                    continue;
                };
                for tri in mesh.indices.chunks_exact(3) {
                    let _ = write!(text, "T");
                    for &i in tri {
                        let v = mesh.vertices[i as usize];
                        let c = v.color;
                        let _ = write!(
                            text,
                            " {} {} {} {} {} {} {} {}",
                            v.pos.x,
                            v.pos.y,
                            v.uv.x,
                            v.uv.y,
                            c.r(),
                            c.g(),
                            c.b(),
                            c.a()
                        );
                    }
                    text.push('\n');
                }
            }
            std::fs::write(dir.join(format!("centre-{percent}.tri")), text).expect("triangles");
        }
    }
}

#[cfg(test)]
mod kind_tests {
    use super::*;

    #[test]
    fn text_is_centred_by_its_digits_then_its_lowercase_letters_then_its_mark() {
        assert_eq!(middle_kind("0.25 mm"), Middle::Digits);
        assert_eq!(middle_kind("Layer 2"), Middle::Digits);
        assert_eq!(middle_kind("Continuous"), Middle::Lowercase);
        assert_eq!(middle_kind("<>"), Middle::Mark);
        assert_eq!(middle_kind("ABC"), Middle::Mark);
        assert_eq!(middle_kind(""), Middle::Mark);
    }
}
