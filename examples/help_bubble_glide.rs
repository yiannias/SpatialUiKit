//! Renders the help bubble's glide headlessly (SDB TASK-842): the pointer rests
//! on one row with help, then moves to another. The body stays where it is and
//! only the point stretches to the new row. Writes three PNGs per theme (at
//! rest, mid-stretch, arrived) at 100%: `cargo run --example help_bubble_glide
//! -- <out-dir>`. Like `motion_clips`, it never opens a window: egui is driven
//! with synthetic input and a small software rasterizer draws the triangles.

use std::collections::HashMap;

use egui::{
    Color32, Context, Event, Id, LayerId, Order, Pos2, RawInput, Rect, Stroke, TextureId, Vec2,
    Visuals,
};
use spatial_ui_kit::tooltips::{self, HelpInk, ResponseTooltipExt};

const W: usize = 440;
const H: usize = 230;

/// Rows with help: label, sentence, and the row's rectangle.
fn rows() -> Vec<(&'static str, &'static str, Rect)> {
    [
        ("Dimension style", "Sets how the dimensions look.", 44.0),
        ("Hover hints", "Shows a picture when you pause.", 72.0),
        ("Text size", "Scales the words in the window.", 100.0),
        ("Units", "Chooses how lengths are written.", 128.0),
    ]
    .into_iter()
    .map(|(label, text, y)| {
        (
            label,
            text,
            Rect::from_min_size(Pos2::new(24.0, y), Vec2::new(150.0, 24.0)),
        )
    })
    .collect()
}

/// A dimension that fills its box: extension lines at both ends, a base line
/// with ticks, one highlighted tick, and the value above the line.
fn dimension(painter: &egui::Painter, rect: Rect, ink: &HelpInk) {
    let (w, h) = (rect.width(), rect.height());
    let line_y = rect.top() + h * 0.64;
    let x0 = rect.left() + w * 0.08;
    let x1 = rect.right() - w * 0.08;
    let ext = Stroke::new(1.0, ink.ink.gamma_multiply(0.7));
    let base = Stroke::new(1.2, ink.ink);
    let tick = h * 0.16;
    for x in [x0, x1] {
        painter.line_segment(
            [
                Pos2::new(x, rect.top() + h * 0.14),
                Pos2::new(x, line_y + h * 0.18),
            ],
            ext,
        );
    }
    painter.line_segment([Pos2::new(x0, line_y), Pos2::new(x1, line_y)], base);
    for (x, stroke) in [
        (x0, Stroke::new(1.8, ink.highlight)),
        (x1, Stroke::new(1.2, ink.ink)),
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

/// One window: rows with help, and the pointer drawn where it is.
fn window(ui: &mut egui::Ui, pointer: Pos2) {
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(W as f32, H as f32));
    ui.painter()
        .rect_filled(screen, 0.0, ui.visuals().window_fill);
    for (label, text, rect) in rows() {
        ui.put(rect, egui::Button::new(label))
            .hover_hint_with_diagram(text, Vec2::new(8.0, 3.6), dimension);
    }
    let cursor = ui
        .ctx()
        .layer_painter(LayerId::new(Order::Debug, Id::unique("glide_pointer")));
    cursor.add(egui::epaint::PathShape::convex_polygon(
        vec![
            pointer,
            pointer + Vec2::new(0.0, 16.0),
            pointer + Vec2::new(4.5, 12.0),
            pointer + Vec2::new(10.0, 12.0),
        ],
        Color32::WHITE,
        Stroke::new(1.0, Color32::BLACK),
    ));
}

struct Canvas {
    pixels: Vec<[u8; 4]>,
}

impl Canvas {
    fn new(bg: Color32) -> Self {
        Self {
            pixels: vec![[bg.r(), bg.g(), bg.b(), 255]; W * H],
        }
    }

    fn blend(&mut self, x: usize, y: usize, color: Color32) {
        if x >= W || y >= H {
            return;
        }
        let a = color.a() as f32 / 255.0;
        let dst = &mut self.pixels[y * W + x];
        for (c, s) in [color.r(), color.g(), color.b()].into_iter().enumerate() {
            dst[c] = (s as f32 * a + dst[c] as f32 * (1.0 - a))
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }

    fn rgba(&self) -> Vec<u8> {
        self.pixels.iter().flatten().copied().collect()
    }
}

fn edge(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn rasterize(
    canvas: &mut Canvas,
    primitives: &[egui::ClippedPrimitive],
    textures: &HashMap<TextureId, egui::ColorImage>,
) {
    for cp in primitives {
        let egui::epaint::Primitive::Mesh(mesh) = &cp.primitive else {
            continue;
        };
        let Some(tex) = textures.get(&mesh.texture_id) else {
            continue;
        };
        let clip = cp.clip_rect;
        for tri in mesh.indices.chunks_exact(3) {
            let v = [tri[0], tri[1], tri[2]].map(|i| mesh.vertices[i as usize]);
            let p = v.map(|v| v.pos.to_vec2());
            let area = edge(p[0], p[1], p[2]);
            if area.abs() < 1e-6 {
                continue;
            }
            let min_x = p.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
            let max_x = p.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
            let min_y = p.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
            let max_y = p.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
            let (x0, x1) = (
                min_x.floor().max(clip.left()).max(0.0) as usize,
                max_x.ceil().min(clip.right()).min(W as f32) as usize,
            );
            let (y0, y1) = (
                min_y.floor().max(clip.top()).max(0.0) as usize,
                max_y.ceil().min(clip.bottom()).min(H as f32) as usize,
            );
            for y in y0..y1 {
                for x in x0..x1 {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = edge(p[1], p[2], q) / area;
                    let w1 = edge(p[2], p[0], q) / area;
                    let w2 = edge(p[0], p[1], q) / area;
                    // Pixels exactly on a shared edge belong to one side only.
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 || (w0 == 0.0 && w1 == 0.0) {
                        continue;
                    }
                    let u = w0 * v[0].uv.x + w1 * v[1].uv.x + w2 * v[2].uv.x;
                    let vv = w0 * v[0].uv.y + w1 * v[1].uv.y + w2 * v[2].uv.y;
                    let [tw, th] = tex.size;
                    let tx = ((u * tw as f32) as i64).clamp(0, tw as i64 - 1) as usize;
                    let ty = ((vv * th as f32) as i64).clamp(0, th as i64 - 1) as usize;
                    let t = tex.pixels[ty * tw + tx];
                    let mix = |f: fn(&Color32) -> u8| {
                        (f(&v[0].color) as f32 * w0
                            + f(&v[1].color) as f32 * w1
                            + f(&v[2].color) as f32 * w2)
                            .round()
                            .clamp(0.0, 255.0) as u32
                    };
                    let m = |a: u8, b: u32| ((a as u32 * b) / 255) as u8;
                    let c = Color32::from_rgba_premultiplied(
                        m(t.r(), mix(Color32::r)),
                        m(t.g(), mix(Color32::g)),
                        m(t.b(), mix(Color32::b)),
                        m(t.a(), mix(Color32::a)),
                    );
                    canvas.blend(x, y, c);
                }
            }
        }
    }
}

fn apply_textures(textures: &mut HashMap<TextureId, egui::ColorImage>, d: &egui::TexturesDelta) {
    for (id, deltas) in &d.set {
        for delta in deltas {
            let egui::ImageData::Color(new) = &delta.image;
            match (delta.pos, textures.get_mut(id)) {
                (Some([px, py]), Some(existing)) => {
                    let [ew, _] = existing.size;
                    let [nw, nh] = new.size;
                    for row in 0..nh {
                        for col in 0..nw {
                            let i = (py + row) * ew + px + col;
                            if let Some(dst) = existing.pixels.get_mut(i) {
                                *dst = new.pixels[row * nw + col];
                            }
                        }
                    }
                }
                _ => {
                    textures.insert(*id, (**new).clone());
                }
            }
        }
    }
}

struct Recorder {
    ctx: Context,
    textures: HashMap<TextureId, egui::ColorImage>,
    pointer: Pos2,
}

impl Recorder {
    fn new(visuals: Visuals) -> Self {
        let ctx = Context::default();
        ctx.set_pixels_per_point(1.0);
        ctx.set_visuals(visuals);
        tooltips::set_help_bubbles(&ctx, true);
        Self {
            ctx,
            textures: HashMap::new(),
            pointer: Pos2::new(-50.0, -50.0),
        }
    }

    /// One frame at `time` with `events`; returns the picture.
    fn frame(&mut self, time: f64, events: Vec<Event>) -> Vec<u8> {
        for e in &events {
            if let Event::PointerMoved(p) = e {
                self.pointer = *p;
            }
        }
        let pointer = self.pointer;
        let input = RawInput {
            time: Some(time),
            events,
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(W as f32, H as f32),
            )),
            ..Default::default()
        };
        let mut out = self.ctx.run_ui(input, |ui| window(ui, pointer));
        apply_textures(&mut self.textures, &out.textures_delta);
        out.textures_delta.clear();
        let prims = self.ctx.tessellate(out.shapes, 1.0);
        let mut canvas = Canvas::new(self.ctx.global_style().visuals.window_fill);
        rasterize(&mut canvas, &prims, &self.textures);
        canvas.rgba()
    }
}

fn neutral_white() -> Visuals {
    let mut v = Visuals::light();
    v.panel_fill = Color32::WHITE;
    v.window_fill = Color32::WHITE;
    v.widgets.active.fg_stroke.color = Color32::from_rgb(0x0F, 0x10, 0x13);
    v
}

fn save(path: &std::path::Path, rgba: &[u8]) {
    image::save_buffer(path, rgba, W as u32, H as u32, image::ColorType::Rgba8).unwrap();
}

fn main() {
    let out_dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out_dir).unwrap();
    let rows = rows();
    let (from, to) = (rows[0].2.center(), rows[2].2.center());
    for (name, visuals) in [
        ("dark", Visuals::dark()),
        ("neutral-white", neutral_white()),
    ] {
        let mut rec = Recorder::new(visuals);
        rec.frame(0.0, Vec::new());
        rec.frame(0.05, Vec::new());
        rec.frame(1.0, vec![Event::PointerMoved(from)]);
        // Shown after the plain hints' delay, then at rest.
        rec.frame(1.7, Vec::new());
        let rest = rec.frame(1.8, Vec::new());
        save(&out_dir.join(format!("{name}-1-at-rest.png")), &rest);
        // The pointer moves to the third row: the point begins to stretch.
        rec.frame(2.0, vec![Event::PointerMoved(to)]);
        let mid = rec.frame(2.0 + tooltips::GLIDE_SECONDS * 0.2, Vec::new());
        save(&out_dir.join(format!("{name}-2-mid-stretch.png")), &mid);
        let arrived = rec.frame(2.0 + tooltips::GLIDE_SECONDS + 0.1, Vec::new());
        save(&out_dir.join(format!("{name}-3-arrived.png")), &arrived);
    }
    println!("wrote {}", out_dir.display());
}
