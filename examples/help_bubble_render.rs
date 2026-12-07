//! Renders the kit's real help bubble headlessly and dumps what egui paints
//! (triangles, texture atlas, clip rects) for `docs/design/2026-12-07_help-bubble-kit-render.py`
//! to rasterize into the design PNG. Run: `cargo run --example help_bubble_render -- <out-dir>`.
//! It draws a dark and a light window, each with rows behind the bubble.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;

use egui::epaint::{ImageData, Primitive, TextureId};
use egui::{Pos2, Rect, Vec2, Visuals};
use spatial_ui_kit::tooltips::{self, HelpInk};

const W: f32 = 520.0;
const H: f32 = 300.0;
const PPP: f32 = 2.0;

/// One theme's window: rows, a switched-on toggle, and the bubble.
fn window(ui: &mut egui::Ui, on: &mut bool, key: egui::Id) {
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(W, H));
    ui.painter()
        .rect_filled(rect, 0.0, ui.visuals().window_fill);
    ui.add_space(14.0);
    let mut hints_row = Rect::NOTHING;
    for (label, control) in [
        ("Dimension style", 0),
        ("Hover hints", 1),
        ("Text size", 2),
        ("Units", 3),
    ] {
        let row = ui.horizontal(|ui| {
            ui.add_space(24.0);
            ui.add_sized([150.0, 22.0], egui::Label::new(label));
            match control {
                0 => {
                    ui.add(egui::Button::new("Architectural"));
                }
                1 => {
                    spatial_ui_kit::off_on_switch::switch(ui, on, "Hover hints");
                }
                2 => {
                    ui.label("110%");
                }
                _ => {
                    ui.label("Millimetres");
                }
            }
        });
        if control == 1 {
            hints_row = row.response.rect;
        }
        ui.add_space(6.0);
    }
    // The bubble explains the "Hover hints" row, on the side with room.
    tooltips::request_help_bubble(ui.ctx(), key, hints_row);
    tooltips::show_help_bubble(
        ui.ctx(),
        key,
        "Shows a bubble with a picture after the pointer rests on a control.",
        Vec2::new(6.0, 3.2),
        |painter, rect, ink: &HelpInk| dimension(painter, rect, ink),
    );
}

/// A simple dimension: a line between two ticks with arrowheads, and "25".
fn dimension(painter: &egui::Painter, rect: Rect, ink: &HelpInk) {
    let y = rect.center().y + rect.height() * 0.12;
    let (x0, x1) = (
        rect.left() + rect.width() * 0.12,
        rect.right() - rect.width() * 0.12,
    );
    let line = egui::Stroke::new(1.2, ink.highlight);
    painter.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], line);
    for x in [x0, x1] {
        painter.line_segment(
            [Pos2::new(x, y - 5.0), Pos2::new(x, y + 5.0)],
            egui::Stroke::new(1.2, ink.ink),
        );
        let dir = if x == x0 { 1.0 } else { -1.0 };
        painter.line_segment([Pos2::new(x, y), Pos2::new(x + dir * 7.0, y - 3.0)], line);
        painter.line_segment([Pos2::new(x, y), Pos2::new(x + dir * 7.0, y + 3.0)], line);
    }
    painter.text(
        Pos2::new(rect.center().x, y - 6.0),
        egui::Align2::CENTER_BOTTOM,
        "25",
        egui::FontId::proportional(13.0),
        ink.text,
    );
}

struct Atlas {
    size: [usize; 2],
    rgba: Vec<u8>,
}

fn apply(
    atlases: &mut HashMap<TextureId, Atlas>,
    id: TextureId,
    image: ImageData,
    pos: Option<[usize; 2]>,
) {
    let (w, h) = (image.size()[0], image.size()[1]);
    let ImageData::Color(c) = &image;
    let pixels: Vec<u8> = c.pixels.iter().flat_map(|p| p.to_array()).collect();
    let entry = atlases.entry(id).or_insert_with(|| Atlas {
        size: [w, h],
        rgba: vec![0; w * h * 4],
    });
    match pos {
        None => {
            entry.size = [w, h];
            entry.rgba = pixels;
        }
        Some([px, py]) => {
            let aw = entry.size[0];
            for row in 0..h {
                let dst = ((py + row) * aw + px) * 4;
                let src = row * w * 4;
                entry.rgba[dst..dst + w * 4].copy_from_slice(&pixels[src..src + w * 4]);
            }
        }
    }
}

fn render(ctx: &egui::Context, dark: bool, out_dir: &std::path::Path, name: &str) {
    ctx.set_visuals(if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    });
    ctx.set_pixels_per_point(PPP);
    let key = egui::Id::unique("help_bubble_render_explain");
    let mut on = true;
    let mut atlases: HashMap<TextureId, Atlas> = HashMap::new();
    let mut last = None;
    // Two frames: the first lays out the fonts, the second is the picture.
    for frame in 0..2 {
        let input = egui::RawInput {
            time: Some(frame as f64),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(W, H))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| window(ui, &mut on, key));
        for (id, deltas) in out.textures_delta.set.drain() {
            for d in deltas {
                apply(&mut atlases, id, d.image, d.pos);
            }
        }
        last = Some(out);
    }
    let out = last.expect("two frames");
    let prims = ctx.tessellate(out.shapes, PPP);
    let mut text = String::new();
    writeln!(text, "SCREEN {} {}", W * PPP, H * PPP).unwrap();
    for p in &prims {
        let Primitive::Mesh(mesh) = &p.primitive else {
            continue;
        };
        let c = p.clip_rect;
        writeln!(
            text,
            "CLIP {} {} {} {}",
            c.left() * PPP,
            c.top() * PPP,
            c.right() * PPP,
            c.bottom() * PPP
        )
        .unwrap();
        writeln!(
            text,
            "TEX {}",
            match mesh.texture_id {
                TextureId::Managed(n) => n as i64,
                _ => -1,
            }
        )
        .unwrap();
        for v in &mesh.vertices {
            let [r, g, b, a] = v.color.to_array();
            writeln!(
                text,
                "V {} {} {} {} {} {} {} {}",
                v.pos.x * PPP,
                v.pos.y * PPP,
                v.uv.x,
                v.uv.y,
                r,
                g,
                b,
                a
            )
            .unwrap();
        }
        for t in mesh.indices.chunks(3) {
            writeln!(text, "I {} {} {}", t[0], t[1], t[2]).unwrap();
        }
    }
    std::fs::write(out_dir.join(format!("{name}.scene")), text).unwrap();
    for (id, atlas) in &atlases {
        let n = match id {
            TextureId::Managed(n) => *n,
            _ => continue,
        };
        let mut f = std::fs::File::create(out_dir.join(format!("{name}_tex{n}.bin"))).unwrap();
        f.write_all(&(atlas.size[0] as u32).to_le_bytes()).unwrap();
        f.write_all(&(atlas.size[1] as u32).to_le_bytes()).unwrap();
        f.write_all(&atlas.rgba).unwrap();
    }
}

fn main() {
    let out_dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out_dir).unwrap();
    let ctx = egui::Context::default();
    render(&ctx, true, &out_dir, "dark");
    let ctx = egui::Context::default();
    render(&ctx, false, &out_dir, "light");
    println!("wrote {}", out_dir.display());
}
