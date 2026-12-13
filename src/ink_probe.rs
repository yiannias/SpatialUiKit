//! Test support: draws a scene to real pixels, so a test can look at where
//! the ink of a line of text really lands instead of trusting layout boxes.
//! The same job the picture scripts do (`docs/render`), done in Rust: every
//! triangle egui tessellates is filled pixel by pixel from the font atlas and
//! the vertex colors, over a background.

use egui::epaint::{ImageData, Primitive};
use egui::{Color32, ColorImage, Context, Pos2, RawInput, Rect, Ui, Vec2};

/// A drawn scene: RGB floats 0 to 1, row by row, with its scale.
pub struct Raster {
    pub width: usize,
    pub height: usize,
    pub ppp: f32,
    pub pixels: Vec<[f32; 3]>,
}

fn add_atlas(atlas: &mut Option<ColorImage>, delta: &egui::epaint::ImageDelta) {
    let ImageData::Color(image) = &delta.image;
    match (delta.pos, atlas.as_mut()) {
        (None, _) => *atlas = Some((**image).clone()),
        (Some([x, y]), Some(full)) => {
            for row in 0..image.size[1] {
                for col in 0..image.size[0] {
                    full.pixels[(y + row) * full.size[0] + x + col] =
                        image.pixels[row * image.size[0] + col];
                }
            }
        }
        (Some(_), None) => {}
    }
}

/// Runs `body` for four frames in `ctx` (the last is drawn) and rasterizes it
/// on `background`, `size` points big.
pub fn render(
    ctx: &Context,
    size: Vec2,
    background: Color32,
    mut body: impl FnMut(&mut Ui),
) -> Raster {
    let mut atlas: Option<ColorImage> = None;
    let mut last = Vec::new();
    for frame in 0..4 {
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(f64::from(frame) * 0.05),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| body(ui),
        );
        for (_, deltas) in &out.textures_delta.set {
            for delta in deltas {
                add_atlas(&mut atlas, delta);
            }
        }
        out.textures_delta.clear();
        last = out.shapes;
    }
    // Read after the frames: a scale set just before takes effect in the first.
    let ppp = ctx.pixels_per_point();
    let atlas = atlas.expect("the font atlas was uploaded");
    let width = (size.x * ppp).ceil() as usize;
    let height = (size.y * ppp).ceil() as usize;
    let bg = [
        f32::from(background.r()) / 255.0,
        f32::from(background.g()) / 255.0,
        f32::from(background.b()) / 255.0,
    ];
    let mut pixels = vec![bg; width * height];
    for clipped in ctx.tessellate(last, ppp) {
        let Primitive::Mesh(mesh) = clipped.primitive else {
            continue;
        };
        for tri in mesh.indices.chunks_exact(3) {
            let v: Vec<_> = tri.iter().map(|&i| mesh.vertices[i as usize]).collect();
            fill_triangle(&mut pixels, width, height, ppp, &atlas, &v);
        }
    }
    Raster {
        width,
        height,
        ppp,
        pixels,
    }
}

fn fill_triangle(
    pixels: &mut [[f32; 3]],
    width: usize,
    height: usize,
    ppp: f32,
    atlas: &ColorImage,
    v: &[egui::epaint::Vertex],
) {
    let p: Vec<Pos2> = v.iter().map(|v| v.pos * ppp).collect();
    let (min_x, max_x) = (
        p.iter().map(|p| p.x).fold(f32::INFINITY, f32::min),
        p.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max),
    );
    let (min_y, max_y) = (
        p.iter().map(|p| p.y).fold(f32::INFINITY, f32::min),
        p.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max),
    );
    let den = (p[1].y - p[2].y) * (p[0].x - p[2].x) + (p[2].x - p[1].x) * (p[0].y - p[2].y);
    if den.abs() < 1e-9 {
        return;
    }
    let x0 = min_x.floor().max(0.0) as usize;
    let x1 = (max_x.ceil().max(0.0) as usize).min(width);
    let y0 = min_y.floor().max(0.0) as usize;
    let y1 = (max_y.ceil().max(0.0) as usize).min(height);
    for y in y0..y1 {
        for x in x0..x1 {
            let (gx, gy) = (x as f32 + 0.5, y as f32 + 0.5);
            let wa = ((p[1].y - p[2].y) * (gx - p[2].x) + (p[2].x - p[1].x) * (gy - p[2].y)) / den;
            let wb = ((p[2].y - p[0].y) * (gx - p[2].x) + (p[0].x - p[2].x) * (gy - p[2].y)) / den;
            let wc = 1.0 - wa - wb;
            if wa < -1e-4 || wb < -1e-4 || wc < -1e-4 {
                continue;
            }
            let u = wa * v[0].uv.x + wb * v[1].uv.x + wc * v[2].uv.x;
            let w = wa * v[0].uv.y + wb * v[1].uv.y + wc * v[2].uv.y;
            let tx = ((u * atlas.size[0] as f32) as usize).min(atlas.size[0] - 1);
            let ty = ((w * atlas.size[1] as f32) as usize).min(atlas.size[1] - 1);
            let tex = atlas.pixels[ty * atlas.size[0] + tx];
            let color = |f: &dyn Fn(Color32) -> u8| {
                (wa * f32::from(f(v[0].color))
                    + wb * f32::from(f(v[1].color))
                    + wc * f32::from(f(v[2].color)))
                    / 255.0
            };
            let (vr, vg, vb, va) = (
                color(&|c| c.r()),
                color(&|c| c.g()),
                color(&|c| c.b()),
                color(&|c| c.a()),
            );
            // Premultiplied: the texel times the vertex color, over what is there.
            let t = |c: u8| f32::from(c) / 255.0;
            let src = [t(tex.r()) * vr, t(tex.g()) * vg, t(tex.b()) * vb];
            let alpha = t(tex.a()) * va;
            let dst = &mut pixels[y * width + x];
            for k in 0..3 {
                dst[k] = src[k] + dst[k] * (1.0 - alpha);
            }
        }
    }
}

/// How far a pixel is from `from`, summed over its channels: 0 to 3.
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
}

impl Raster {
    pub fn at(&self, x: usize, y: usize) -> [f32; 3] {
        self.pixels[y * self.width + x]
    }

    /// The rows (top, bottom as the pixel edge below the last) the ink of text
    /// covers inside `area` (points), where ink is any pixel at least `share`
    /// of the way from `fill` to `ink`. `None` when there is none.
    pub fn ink_rows(
        &self,
        area: Rect,
        fill: Color32,
        ink: Color32,
        share: f32,
    ) -> Option<(f32, f32)> {
        let f = [
            f32::from(fill.r()) / 255.0,
            f32::from(fill.g()) / 255.0,
            f32::from(fill.b()) / 255.0,
        ];
        let i = [
            f32::from(ink.r()) / 255.0,
            f32::from(ink.g()) / 255.0,
            f32::from(ink.b()) / 255.0,
        ];
        let full = distance(f, i);
        let (x0, x1) = (
            (area.left() * self.ppp).ceil() as usize,
            ((area.right() * self.ppp).floor() as usize).min(self.width),
        );
        let (y0, y1) = (
            (area.top() * self.ppp).ceil() as usize,
            ((area.bottom() * self.ppp).floor() as usize).min(self.height),
        );
        let mut rows: Option<(usize, usize)> = None;
        for y in y0..y1 {
            for x in x0..x1 {
                if distance(self.at(x, y), f) >= share * full {
                    rows = Some(rows.map_or((y, y + 1), |(t, b)| (t.min(y), b.max(y + 1))));
                }
            }
        }
        rows.map(|(t, b)| (t as f32, b as f32))
    }
}
