//! The blur behind a floating card: a GPU paint callback that copies the
//! blurred canvas into the card's rounded shape.
//!
//! This module needs the `blur` cargo feature, which pulls in `egui-wgpu` and
//! `wgpu`. The app hands over the canvas as a [`BackdropSource`] (a wgpu
//! texture view plus its format and sample count). Everything else here is
//! plain bookkeeping that the tests can check without a GPU.

use crate::floating_surface;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use wgpu::util::DeviceExt as _;

mod maker;
pub use maker::BlurMaker;

/// The canvas texture the blur samples, with the format and sample count of
/// the render target it will be drawn into.
#[derive(Clone)]
pub struct BackdropSource {
    /// The view of the blurred canvas texture.
    pub view: wgpu::TextureView,
    /// Format of the render target the blur is drawn into. Pipelines are
    /// cached per format and sample count.
    pub surface_format: wgpu::TextureFormat,
    /// Sample count of the render target (1 when it is not multisampled).
    pub sample_count: u32,
}

/// The per-frame registry of floating cards and their canvas sources. Reset it
/// at the start of each frame with [`reset_registry`].
#[derive(Default)]
pub struct BackdropRegistry {
    cards: Vec<egui::Rect>,
    prepared: HashMap<u64, (egui::Rect, BackdropSource)>,
}

impl BackdropRegistry {
    /// Forgets every card and source. Called at the start of each frame.
    pub fn reset(&mut self) {
        self.cards.clear();
        self.prepared.clear();
    }

    /// Records one card rect that needs a blur this frame.
    pub fn request_card(&mut self, rect: egui::Rect) {
        self.cards.push(rect);
    }

    /// Turns each requested card into a whole-pixel region of `viewport`, as
    /// `[x, y, width, height]`. A card is first cut to the viewport. The left
    /// and top edges round down and the right and bottom edges round up, so
    /// the region never falls short of the card. A card off the viewport gives
    /// no region.
    pub fn regions_for(&self, viewport: egui::Rect, pixels_per_point: f32) -> Vec<[u32; 4]> {
        self.cards
            .iter()
            .filter_map(|card| {
                let rect = card.intersect(viewport);
                if rect.width() <= 0.0 || rect.height() <= 0.0 {
                    return None;
                }
                let x = ((rect.left() - viewport.left()) * pixels_per_point)
                    .floor()
                    .max(0.0) as u32;
                let y = ((rect.top() - viewport.top()) * pixels_per_point)
                    .floor()
                    .max(0.0) as u32;
                let right = ((rect.right() - viewport.left()) * pixels_per_point)
                    .ceil()
                    .max(0.0) as u32;
                let bottom = ((rect.bottom() - viewport.top()) * pixels_per_point)
                    .ceil()
                    .max(0.0) as u32;
                Some([x, y, right.saturating_sub(x), bottom.saturating_sub(y)])
            })
            .collect()
    }

    /// Stores the canvas source for one card, keyed by the caller's id (the
    /// same key gives the same slot, so a later call replaces the earlier one).
    pub fn store(&mut self, key: u64, rect: egui::Rect, source: BackdropSource) {
        self.prepared.insert(key, (rect, source));
    }

    /// Every stored card rect with its source, for the paint callback.
    pub(crate) fn prepared_sources(&self) -> Vec<(egui::Rect, BackdropSource)> {
        self.prepared
            .values()
            .map(|(rect, source)| (*rect, source.clone()))
            .collect()
    }
}

/// The corner radius of the blur. It is the shared floating radius, so the
/// blur and the card's own fill round off by the same amount.
fn card_corner_radius() -> f32 {
    floating_surface::radius()
}

/// Cached pipelines, one per render target format and sample count.
#[derive(Default)]
struct CardBackdropPipelines(HashMap<(wgpu::TextureFormat, u32), CardBackdropPipeline>);

struct CardBackdropPipeline {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

impl CardBackdropPipeline {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("floating-card-backdrop-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("floating-card-backdrop-shader"),
            source: wgpu::ShaderSource::Wgsl(CARD_BACKDROP_SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("floating-card-backdrop-pipeline-layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("floating-card-backdrop-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        Self { layout, pipeline }
    }
}

/// The three vec4 values the shader reads, in order.
#[derive(Clone, Copy)]
struct CardBackdropUniform {
    /// Where the card's visible part sits in the canvas texture (UV space).
    uv_rect: [f32; 4],
    /// Where the visible part sits inside the card (points).
    draw_in_card: [f32; 4],
    /// The card's width, height, corner radius and one unused slot.
    card_shape: [f32; 4],
}

impl CardBackdropUniform {
    /// The 48 bytes the uniform buffer holds: 12 floats, native endian, in
    /// field order.
    fn to_bytes(self) -> [u8; 48] {
        let values = [self.uv_rect, self.draw_in_card, self.card_shape].concat();
        let mut bytes = [0; 48];
        for (index, value) in values.into_iter().enumerate() {
            bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_ne_bytes());
        }
        bytes
    }
}

/// Whole-pixel `(x, y, width, height)` of `rect` on the screen, rounded to the
/// nearest pixel and clamped to the screen's size.
fn backdrop_pixels(
    rect: &egui::Rect,
    pixels_per_point: f32,
    screen_size_px: [u32; 2],
) -> (u32, u32, u32, u32) {
    let screen_width = screen_size_px[0];
    let screen_height = screen_size_px[1];
    let left = (pixels_per_point * rect.min.x).round().max(0.0) as u32;
    let top = (pixels_per_point * rect.min.y).round().max(0.0) as u32;
    let right = (pixels_per_point * rect.max.x).round().max(0.0) as u32;
    let bottom = (pixels_per_point * rect.max.y).round().max(0.0) as u32;
    let left = left.min(screen_width);
    let top = top.min(screen_height);
    let right = right.clamp(left, screen_width);
    let bottom = bottom.clamp(top, screen_height);
    (left, top, right - left, bottom - top)
}

/// One visible part of a card, ready to draw in `paint`.
struct PreparedCardBackdropDraw {
    rect: egui::Rect,
    format: wgpu::TextureFormat,
    samples: u32,
    binding: wgpu::BindGroup,
}

/// The paint callback for one card. `prepare` builds the bind groups on the
/// GPU, and `paint` draws them.
struct CardBackdropCb {
    registry: Arc<Mutex<BackdropRegistry>>,
    card_rect: egui::Rect,
    prepared: Mutex<Vec<PreparedCardBackdropDraw>>,
}

impl egui_wgpu::CallbackTrait for CardBackdropCb {
    fn prepare(
        &self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if !callback_resources.contains::<CardBackdropPipelines>() {
            callback_resources.insert(CardBackdropPipelines::default());
        }
        let sources = self.registry.lock().unwrap().prepared_sources();
        let mut draws = Vec::new();
        for (source_rect, source) in sources {
            let draw_rect = source_rect.intersect(self.card_rect);
            if draw_rect.width() <= 0.0 || draw_rect.height() <= 0.0 {
                continue;
            }
            let key = (source.surface_format, source.sample_count);
            let pipelines = callback_resources
                .get_mut::<CardBackdropPipelines>()
                .expect("card backdrop pipeline cache was inserted");
            let pipeline = pipelines.0.entry(key).or_insert_with(|| {
                CardBackdropPipeline::new(device, source.surface_format, source.sample_count)
            });
            let uv_rect = [
                (draw_rect.left() - source_rect.left()) / source_rect.width(),
                (draw_rect.top() - source_rect.top()) / source_rect.height(),
                draw_rect.width() / source_rect.width(),
                draw_rect.height() / source_rect.height(),
            ];
            let uniform = CardBackdropUniform {
                uv_rect,
                draw_in_card: [
                    draw_rect.left() - self.card_rect.left(),
                    draw_rect.top() - self.card_rect.top(),
                    draw_rect.width(),
                    draw_rect.height(),
                ],
                card_shape: [
                    self.card_rect.width(),
                    self.card_rect.height(),
                    card_corner_radius(),
                    0.0,
                ],
            };
            let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("floating-card-backdrop-uniform"),
                contents: &uniform.to_bytes(),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("floating-card-backdrop-binding"),
                layout: &pipeline.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&source.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: uniform_buffer.as_entire_binding(),
                    },
                ],
            });
            draws.push(PreparedCardBackdropDraw {
                rect: draw_rect,
                format: source.surface_format,
                samples: source.sample_count,
                binding,
            });
        }
        *self.prepared.lock().unwrap() = draws;
        Vec::new()
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(pipelines) = callback_resources.get::<CardBackdropPipelines>() else {
            return;
        };
        for draw in self.prepared.lock().unwrap().iter() {
            let clip = draw.rect.intersect(info.clip_rect);
            if clip.width() <= 0.0 || clip.height() <= 0.0 {
                continue;
            }
            let viewport = backdrop_pixels(&draw.rect, info.pixels_per_point, info.screen_size_px);
            let scissor = backdrop_pixels(&clip, info.pixels_per_point, info.screen_size_px);
            let Some(pipeline) = pipelines.0.get(&(draw.format, draw.samples)) else {
                continue;
            };
            render_pass.set_viewport(
                viewport.0 as f32,
                viewport.1 as f32,
                viewport.2 as f32,
                viewport.3 as f32,
                0.0,
                1.0,
            );
            render_pass.set_scissor_rect(scissor.0, scissor.1, scissor.2, scissor.3);
            render_pass.set_pipeline(&pipeline.pipeline);
            render_pass.set_bind_group(0, &draw.binding, &[]);
            render_pass.draw(0..3, 0..1);
        }
    }
}

const CARD_BACKDROP_SHADER: &str = r#"
struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}
struct Params {
    uv_rect: vec4<f32>,
    draw_in_card: vec4<f32>,
    card_shape: vec4<f32>,
}
@group(0) @binding(0) var backdrop: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: Params;
@vertex fn vs_main(@builtin(vertex_index) index: u32) -> VertexOut {
    let positions = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    var out: VertexOut;
    let p = positions[index];
    out.position = vec4(p, 0.0, 1.0);
    out.uv = vec2(p.x + 1.0, 1.0 - p.y) * 0.5;
    return out;
}
@fragment fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(backdrop));
    let uv = params.uv_rect.xy + input.uv * params.uv_rect.zw;
    let point = clamp(vec2<i32>(uv * vec2<f32>(dims)), vec2<i32>(0), dims - vec2<i32>(1));
    let color = textureLoad(backdrop, point, 0).rgb;
    let local = params.draw_in_card.xy + input.uv * params.draw_in_card.zw;
    let half_size = params.card_shape.xy * 0.5;
    let radius = params.card_shape.z;
    let q = abs(local - half_size) - (half_size - vec2<f32>(radius));
    let distance = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    let edge = max(fwidth(distance), 0.5);
    let alpha = 1.0 - smoothstep(-edge, edge, distance);
    return vec4(color, alpha);
}
"#;

/// The registry for this context's current frame, created on first use.
pub fn registry(ctx: &egui::Context) -> Arc<Mutex<BackdropRegistry>> {
    let id = egui::Id::unique("spatial_ui_kit.card_blur.registry");
    ctx.data_mut(|data| {
        if let Some(registry) = data.get_temp::<Arc<Mutex<BackdropRegistry>>>(id) {
            registry
        } else {
            let registry = Arc::new(Mutex::new(BackdropRegistry::default()));
            data.insert_temp(id, registry.clone());
            registry
        }
    })
}

/// Clears the registry at the start of a frame.
pub fn reset_registry(ctx: &egui::Context) {
    registry(ctx).lock().unwrap().reset();
}

/// Adds the blur for one card. Call it before the card's translucent fill, so
/// the blur sits underneath. The canvas texture is published during callback
/// preparation, not here.
pub fn add_card_backdrop(ctx: &egui::Context, painter: &egui::Painter, rect: egui::Rect) {
    let registry = registry(ctx);
    registry.lock().unwrap().request_card(rect);
    let callback = CardBackdropCb {
        registry,
        card_rect: rect,
        prepared: Mutex::new(Vec::new()),
    };
    painter.add(egui_wgpu::Callback::new_paint_callback(rect, callback));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewport() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 100.0))
    }

    /// Card rects map to whole pixels inside the viewport: floor at the top
    /// left, ceil at the bottom right.
    #[test]
    fn regions_round_outward_to_whole_pixels() {
        let mut registry = BackdropRegistry::default();
        registry.request_card(egui::Rect::from_min_max(
            egui::pos2(10.5, 20.2),
            egui::pos2(50.1, 60.9),
        ));
        assert_eq!(registry.regions_for(viewport(), 2.0), vec![[21, 40, 80, 82]]);
    }

    /// A card that lies off the viewport has no region at all.
    #[test]
    fn a_card_off_the_viewport_has_no_region() {
        let mut registry = BackdropRegistry::default();
        registry.request_card(egui::Rect::from_min_max(
            egui::pos2(200.0, 200.0),
            egui::pos2(300.0, 300.0),
        ));
        assert!(registry.regions_for(viewport(), 1.0).is_empty());
    }

    /// The region is measured from the viewport's own corner, not the screen's.
    #[test]
    fn regions_are_relative_to_the_viewport() {
        let mut registry = BackdropRegistry::default();
        registry.request_card(egui::Rect::from_min_max(
            egui::pos2(110.0, 30.0),
            egui::pos2(130.0, 50.0),
        ));
        let shifted = egui::Rect::from_min_size(egui::pos2(100.0, 20.0), egui::vec2(100.0, 100.0));
        assert_eq!(registry.regions_for(shifted, 1.0), vec![[10, 10, 20, 20]]);
    }

    /// Pixel rects round to the nearest pixel and are clamped to the screen.
    #[test]
    fn pixel_rects_round_and_clamp_to_the_screen() {
        let rect = egui::Rect::from_min_max(egui::pos2(10.2, 5.0), egui::pos2(30.7, 25.4));
        assert_eq!(backdrop_pixels(&rect, 1.0, [100, 100]), (10, 5, 21, 20));
        let past_edge =
            egui::Rect::from_min_max(egui::pos2(90.0, 90.0), egui::pos2(150.0, 150.0));
        assert_eq!(backdrop_pixels(&past_edge, 1.0, [100, 100]), (90, 90, 10, 10));
    }

    /// The uniform is 48 bytes: three vec4 fields, each 4 native-endian floats
    /// in the order the shader reads them.
    #[test]
    fn the_uniform_is_three_vec4s_in_order() {
        let uniform = CardBackdropUniform {
            uv_rect: [0.25, 0.5, 0.75, 1.0],
            draw_in_card: [1.0, 2.0, 3.0, 4.0],
            card_shape: [5.0, 6.0, 8.0, 0.0],
        };
        let bytes = uniform.to_bytes();
        assert_eq!(bytes.len(), 48);
        assert_eq!(&bytes[0..4], &0.25f32.to_ne_bytes());
        assert_eq!(&bytes[12..16], &1.0f32.to_ne_bytes()[..]);
        assert_eq!(&bytes[16..20], &1.0f32.to_ne_bytes());
        assert_eq!(&bytes[28..32], &4.0f32.to_ne_bytes());
        assert_eq!(&bytes[32..36], &5.0f32.to_ne_bytes());
        assert_eq!(&bytes[40..44], &8.0f32.to_ne_bytes());
        assert_eq!(&bytes[44..48], &0.0f32.to_ne_bytes());
    }

    /// The blur's corner is the shared floating radius, not its own number.
    #[test]
    fn the_blur_corner_is_the_shared_radius() {
        assert_eq!(card_corner_radius(), 8.0);
        assert_eq!(card_corner_radius(), crate::floating_surface::radius());
    }

    /// Reset forgets every card requested this frame.
    #[test]
    fn reset_forgets_the_requested_cards() {
        let mut registry = BackdropRegistry::default();
        registry.request_card(viewport());
        registry.reset();
        assert!(registry.regions_for(viewport(), 1.0).is_empty());
    }
}
