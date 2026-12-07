//! Renders the kit's real help bubble headlessly and dumps what egui paints
//! (triangles, texture atlas, clip rects) for `docs/design/2026-12-07_help-bubble-kit-render.py`
//! to rasterize into the design PNG. Run: `cargo run --example help_bubble_render -- <out-dir>`.
//! It draws a dark and a light window, each with rows behind the bubble, the
//! bubble below its row and beside it (four scenes).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;

use egui::epaint::{ImageData, Primitive, TextureId};
use egui::{Pos2, Rect, Vec2, Visuals};
use spatial_ui_kit::tooltips::{self, HelpInk};

const W: f32 = 560.0;
const H: f32 = 300.0;
const PPP: f32 = 2.0;

/// Where the bubble sits: below its row (the row spans the window, so no side
/// has room) or beside it (a label at the left, so the right side has room).
#[derive(Clone, Copy, Debug)]
enum Mode {
    Below,
    Beside,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Below => "below",
            Mode::Beside => "beside",
        }
    }
}

/// One window: rows, a switched-on toggle, and the bubble on its row.
fn window(ui: &mut egui::Ui, on: &mut bool, key: egui::Id, mode: Mode) {
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(W, H));
    ui.painter()
        .rect_filled(rect, 0.0, ui.visuals().window_fill);
    ui.add_space(14.0);
    let mut hints_row = Rect::NOTHING;
    let mut hints_label = Rect::NOTHING;
    for (label, control) in [
        ("Dimension style", 0),
        ("Hover hints", 1),
        ("Text size", 2),
        ("Units", 3),
    ] {
        let row = ui.horizontal(|ui| {
            ui.add_space(24.0);
            let text = ui.add_sized([150.0, 22.0], egui::Label::new(label));
            if control == 1 {
                hints_label = text.rect;
            }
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
    let anchor = match mode {
        Mode::Below => Rect::from_min_max(
            Pos2::new(16.0, hints_row.top()),
            Pos2::new(W - 16.0, hints_row.bottom()),
        ),
        Mode::Beside => hints_label,
    };
    tooltips::request_help_bubble(ui.ctx(), key, anchor);
    tooltips::show_help_bubble(
        ui.ctx(),
        key,
        "Shows a bubble with a picture after the pointer rests on a control.",
        Vec2::new(8.0, 3.6),
        |painter, rect, ink: &HelpInk| dimension(painter, rect, ink),
    );
}

/// A dimension that fills its box: extension lines at both ends, a base line
/// with ticks, one highlighted tick, and the value above the line.
fn dimension(painter: &egui::Painter, rect: Rect, ink: &HelpInk) {
    let (w, h) = (rect.width(), rect.height());
    let line_y = rect.top() + h * 0.64;
    let x0 = rect.left() + w * 0.08;
    let x1 = rect.right() - w * 0.08;
    let ext = egui::Stroke::new(1.0, ink.ink.gamma_multiply(0.7));
    let base = egui::Stroke::new(1.2, ink.ink);
    let tick = h * 0.16;
    // Extension lines, running a little past the base line.
    for x in [x0, x1] {
        painter.line_segment(
            [
                Pos2::new(x, rect.top() + h * 0.14),
                Pos2::new(x, line_y + h * 0.18),
            ],
            ext,
        );
    }
    // The base line.
    painter.line_segment([Pos2::new(x0, line_y), Pos2::new(x1, line_y)], base);
    // Ticks at each end; the left one highlighted.
    for (x, stroke) in [
        (x0, egui::Stroke::new(1.8, ink.highlight)),
        (x1, egui::Stroke::new(1.2, ink.ink)),
    ] {
        painter.line_segment(
            [
                Pos2::new(x - tick, line_y + tick),
                Pos2::new(x + tick, line_y - tick),
            ],
            stroke,
        );
    }
    painter.text(
        Pos2::new((x0 + x1) / 2.0, line_y - tick * 1.2),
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

fn render(ctx: &egui::Context, dark: bool, mode: Mode, out_dir: &std::path::Path) {
    let name = format!("{}_{}", if dark { "dark" } else { "light" }, mode.name());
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
        let mut out = ctx.run_ui(input, |ui| window(ui, &mut on, key, mode));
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
    for dark in [true, false] {
        for mode in [Mode::Below, Mode::Beside] {
            let ctx = egui::Context::default();
            render(&ctx, dark, mode, &out_dir);
        }
    }
    println!("wrote {}", out_dir.display());
}
