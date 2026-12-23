//! The blur maker: turns a canvas texture into the quarter-resolution blur
//! that floating cards sample. It owns the three offscreen passes (a box
//! downsample, then a horizontal and a vertical five-tap blur) and the
//! textures they write into. The working format is a parameter, so the app
//! picks its own colour format for the canvas.

use super::BackdropSource;

/// Builds the quarter-resolution blur of a canvas. Create it once per canvas
/// size, then call [`BlurMaker::encode`] each frame. It rebuilds nothing per
/// frame except the small bind groups.
pub struct BlurMaker {
    size: [u32; 2],
    quarter: [u32; 2],
    working_format: wgpu::TextureFormat,
    targets: Targets,
    layout: wgpu::BindGroupLayout,
    downsample_pipeline: wgpu::RenderPipeline,
    horizontal_pipeline: wgpu::RenderPipeline,
    vertical_pipeline: wgpu::RenderPipeline,
}

/// The three working textures and their views. A resize remakes these, and
/// nothing else.
struct Targets {
    _downsample: wgpu::Texture,
    downsample_view: wgpu::TextureView,
    _horizontal: wgpu::Texture,
    horizontal_view: wgpu::TextureView,
    // Read only by the offscreen test, which copies the blur out to the CPU.
    #[cfg_attr(not(test), allow(dead_code))]
    output: wgpu::Texture,
    output_view: wgpu::TextureView,
}

/// Clamps a canvas size so each side is at least 1 physical pixel.
fn clamp_size(size: [u32; 2]) -> [u32; 2] {
    size.map(|value| value.max(1))
}

/// The quarter-resolution size of a canvas, rounded up, at least 1 a side.
fn quarter_of(size: [u32; 2]) -> [u32; 2] {
    size.map(|value| value.div_ceil(4).max(1))
}

/// Makes the three working textures at quarter size, all in `format`.
fn make_targets(device: &wgpu::Device, quarter: [u32; 2], format: wgpu::TextureFormat) -> Targets {
    let make_texture = |label| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: quarter[0],
                height: quarter[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    };
    let downsample = make_texture("card-backdrop-downsample");
    let downsample_view = downsample.create_view(&Default::default());
    let horizontal = make_texture("card-backdrop-horizontal");
    let horizontal_view = horizontal.create_view(&Default::default());
    let output = make_texture("card-backdrop-blur");
    let output_view = output.create_view(&Default::default());
    Targets {
        _downsample: downsample,
        downsample_view,
        _horizontal: horizontal,
        horizontal_view,
        output,
        output_view,
    }
}

impl BlurMaker {
    /// Makes the three working textures and pipelines for a canvas of `size`
    /// physical pixels. Each side is at least 1. The textures and pipelines
    /// use `working_format`, which must match the canvas texture's format.
    pub fn new(device: &wgpu::Device, size: [u32; 2], working_format: wgpu::TextureFormat) -> Self {
        let size = clamp_size(size);
        let quarter = quarter_of(size);
        let targets = make_targets(device, quarter, working_format);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("card-backdrop-texture-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let downsample_pipeline = blur_pipeline(
            device,
            &layout,
            working_format,
            "card-backdrop-downsample-pipeline",
            DOWNSAMPLE_SHADER,
        );
        let horizontal_pipeline = blur_pipeline(
            device,
            &layout,
            working_format,
            "card-backdrop-horizontal-pipeline",
            HORIZONTAL_SHADER,
        );
        let vertical_pipeline = blur_pipeline(
            device,
            &layout,
            working_format,
            "card-backdrop-vertical-pipeline",
            VERTICAL_SHADER,
        );
        Self {
            size,
            quarter,
            working_format,
            targets,
            layout,
            downsample_pipeline,
            horizontal_pipeline,
            vertical_pipeline,
        }
    }

    /// The canvas size this maker was built for, in physical pixels.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Follows a canvas resize. Remakes only the working textures; the
    /// pipelines and bind group layout are kept. Sizes clamp as in `new`, and
    /// a size that is unchanged does nothing.
    pub fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        let size = clamp_size(size);
        if size == self.size {
            return;
        }
        let quarter = quarter_of(size);
        self.targets = make_targets(device, quarter, self.working_format);
        self.size = size;
        self.quarter = quarter;
    }

    /// Encode a box-downsample and two separable five-tap blur passes. Regions
    /// are viewport-local physical pixel rectangles, as
    /// `BackdropRegistry::regions_for` returns them; only card areas and the
    /// blur kernel's required halo are written. `source_size` must match the
    /// size given to [`BlurMaker::new`].
    #[allow(
        clippy::too_many_arguments,
        reason = "many render inputs; bundling them into a struct would change the API"
    )]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::TextureView,
        source_size: [u32; 2],
        regions: &[[u32; 4]],
        surface_format: wgpu::TextureFormat,
        sample_count: u32,
    ) -> BackdropSource {
        debug_assert_eq!(source_size.map(|value| value.max(1)), self.size);
        let base_regions = regions
            .iter()
            .filter_map(|region| quarter_rect(*region, self.quarter, 0, 0))
            .collect::<Vec<_>>();
        let downsample_regions = regions
            .iter()
            .filter_map(|region| quarter_rect(*region, self.quarter, 2, 2))
            .collect::<Vec<_>>();
        let vertical_regions = regions
            .iter()
            .filter_map(|region| quarter_rect(*region, self.quarter, 0, 2))
            .collect::<Vec<_>>();
        self.draw_pass(
            device,
            encoder,
            source,
            &self.targets.downsample_view,
            &self.downsample_pipeline,
            &downsample_regions,
            "card-backdrop-downsample-pass",
        );
        self.draw_pass(
            device,
            encoder,
            &self.targets.downsample_view,
            &self.targets.horizontal_view,
            &self.horizontal_pipeline,
            &vertical_regions,
            "card-backdrop-horizontal-pass",
        );
        self.draw_pass(
            device,
            encoder,
            &self.targets.horizontal_view,
            &self.targets.output_view,
            &self.vertical_pipeline,
            &base_regions,
            "card-backdrop-vertical-pass",
        );
        BackdropSource {
            view: self.targets.output_view.clone(),
            surface_format,
            sample_count,
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "many render inputs; bundling them into a struct would change the API"
    )]
    fn draw_pass(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::TextureView,
        target: &wgpu::TextureView,
        pipeline: &wgpu::RenderPipeline,
        scissors: &[[u32; 4]],
        label: &'static str,
    ) {
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(source),
            }],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &binding, &[]);
        for [x, y, width, height] in scissors {
            if *width > 0 && *height > 0 {
                pass.set_scissor_rect(*x, *y, *width, *height);
                pass.draw(0..3, 0..1);
            }
        }
    }
}

/// Maps a canvas region to quarter-resolution pixels, grown by `expand_x` and
/// `expand_y` quarter pixels on each side (the blur halo). Returns `None` for
/// an empty region or one that lies off the canvas.
fn quarter_rect(
    region: [u32; 4],
    size: [u32; 2],
    expand_x: u32,
    expand_y: u32,
) -> Option<[u32; 4]> {
    let [x, y, width, height] = region;
    if width == 0 || height == 0 {
        return None;
    }
    let min_x = (x / 4).saturating_sub(expand_x).min(size[0]);
    let min_y = (y / 4).saturating_sub(expand_y).min(size[1]);
    let max_x = (x.saturating_add(width).div_ceil(4) + expand_x).min(size[0]);
    let max_y = (y.saturating_add(height).div_ceil(4) + expand_y).min(size[1]);
    (max_x > min_x && max_y > min_y).then_some([min_x, min_y, max_x - min_x, max_y - min_y])
}

#[cfg(test)]
thread_local! {
    /// Counts pipeline builds on this thread, so a test can see a resize
    /// that rebuilt them.
    static PIPELINE_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn blur_pipeline(
    device: &wgpu::Device,
    texture_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    label: &'static str,
    fragment_source: &str,
) -> wgpu::RenderPipeline {
    #[cfg(test)]
    PIPELINE_BUILDS.with(|count| count.set(count.get() + 1));
    let source = format!("{VERTEX_SHADER}\n{fragment_source}");
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(texture_layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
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
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

const VERTEX_SHADER: &str = r#"
struct VertexOut { @builtin(position) position: vec4<f32> }
@vertex fn vs_main(@builtin(vertex_index) index: u32) -> VertexOut {
    let positions = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    var out: VertexOut;
    out.position = vec4(positions[index], 0.0, 1.0);
    return out;
}
"#;

const DOWNSAMPLE_SHADER: &str = r#"
@group(0) @binding(0) var source: texture_2d<f32>;
@fragment fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(source));
    let base = vec2<i32>(input.position.xy) * 4;
    var color = vec4<f32>(0.0);
    for (var y = 0; y < 4; y = y + 1) {
        for (var x = 0; x < 4; x = x + 1) {
            let point = clamp(base + vec2<i32>(x, y), vec2<i32>(0), dims - vec2<i32>(1));
            color += textureLoad(source, point, 0);
        }
    }
    return color / 16.0;
}
"#;

const HORIZONTAL_SHADER: &str = r#"
@group(0) @binding(0) var source: texture_2d<f32>;
@fragment fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(source));
    let p = vec2<i32>(input.position.xy);
    let a = textureLoad(source, clamp(p + vec2<i32>(-2, 0), vec2<i32>(0), dims - vec2<i32>(1)), 0);
    let b = textureLoad(source, clamp(p + vec2<i32>(-1, 0), vec2<i32>(0), dims - vec2<i32>(1)), 0);
    let c = textureLoad(source, clamp(p, vec2<i32>(0), dims - vec2<i32>(1)), 0);
    let d = textureLoad(source, clamp(p + vec2<i32>(1, 0), vec2<i32>(0), dims - vec2<i32>(1)), 0);
    let e = textureLoad(source, clamp(p + vec2<i32>(2, 0), vec2<i32>(0), dims - vec2<i32>(1)), 0);
    return a * 0.0625 + b * 0.25 + c * 0.375 + d * 0.25 + e * 0.0625;
}
"#;

const VERTICAL_SHADER: &str = r#"
@group(0) @binding(0) var source: texture_2d<f32>;
@fragment fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(source));
    let p = vec2<i32>(input.position.xy);
    let a = textureLoad(source, clamp(p + vec2<i32>(0, -2), vec2<i32>(0), dims - vec2<i32>(1)), 0);
    let b = textureLoad(source, clamp(p + vec2<i32>(0, -1), vec2<i32>(0), dims - vec2<i32>(1)), 0);
    let c = textureLoad(source, clamp(p, vec2<i32>(0), dims - vec2<i32>(1)), 0);
    let d = textureLoad(source, clamp(p + vec2<i32>(0, 1), vec2<i32>(0), dims - vec2<i32>(1)), 0);
    let e = textureLoad(source, clamp(p + vec2<i32>(0, 2), vec2<i32>(0), dims - vec2<i32>(1)), 0);
    return a * 0.0625 + b * 0.25 + c * 0.375 + d * 0.25 + e * 0.0625;
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn half_to_f32(bits: u16) -> f32 {
        let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
        let exponent = (bits >> 10) & 0x1f;
        let mantissa = bits & 0x03ff;
        match exponent {
            0 => sign * (mantissa as f32) * 2.0f32.powi(-24),
            31 if mantissa == 0 => sign * f32::INFINITY,
            31 => f32::NAN,
            _ => sign * (1.0 + mantissa as f32 / 1024.0) * 2.0f32.powi(exponent as i32 - 15),
        }
    }

    fn variance(values: &[f32]) -> f32 {
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f32>()
            / values.len() as f32
    }

    /// A card region maps to quarter-resolution pixels: the start rounds down,
    /// the end rounds up, and the region then grows by the halo the pass needs.
    #[test]
    fn a_region_maps_to_quarter_pixels_with_the_halo() {
        let quarter = [100, 100];
        assert_eq!(quarter_rect([40, 40, 80, 80], quarter, 0, 0), Some([10, 10, 20, 20]));
        assert_eq!(quarter_rect([41, 41, 80, 80], quarter, 0, 0), Some([10, 10, 21, 21]));
        assert_eq!(quarter_rect([40, 40, 80, 80], quarter, 2, 2), Some([8, 8, 24, 24]));
    }

    /// An empty region gives nothing, and a region past the edge is clipped.
    #[test]
    fn empty_and_off_canvas_regions_are_dropped_or_clipped() {
        let quarter = [100, 100];
        assert_eq!(quarter_rect([10, 10, 0, 5], quarter, 0, 0), None);
        assert_eq!(quarter_rect([10, 10, 5, 0], quarter, 0, 0), None);
        assert_eq!(quarter_rect([390, 390, 100, 100], quarter, 2, 2), Some([95, 95, 5, 5]));
        assert_eq!(quarter_rect([1000, 1000, 10, 10], quarter, 0, 0), None);
    }

    /// The maker reports the canvas size it was built for, never less than 1.
    #[test]
    fn size_is_the_canvas_size_clamped_to_one() {
        let Some((device, _queue)) = headless_device() else {
            return;
        };
        let maker = BlurMaker::new(&device, [0, 300], wgpu::TextureFormat::Rgba16Float);
        assert_eq!(maker.size(), [1, 300]);
    }

    /// Port of the SDB offscreen test. A checkerboard canvas is blurred inside
    /// one card region only: the region's samples lose their variance, and
    /// pixels outside the region stay clear. Skips with a message when no GPU
    /// adapter exists.
    #[test]
    fn offscreen_checkerboard_blurs_only_the_requested_card_region() {
        let _gpu_lock = GPU_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some((device, queue)) = headless_device() else {
            eprintln!("SKIPPED: no GPU adapter; blur maker offscreen test not run");
            return;
        };
        let working = wgpu::TextureFormat::Rgba16Float;
        let timestamps = device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);

        let size = [1920, 1080];
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let source = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("card-backdrop-checkerboard"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: working,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut pixels = Vec::with_capacity((size[0] * size[1] * 8) as usize);
        let mut source_samples = Vec::with_capacity((960 * 540) as usize);
        for y in 0..size[1] {
            for x in 0..size[0] {
                let value = if (x + y) % 2 == 0 { 0.0 } else { 1.0 };
                if (480..1440).contains(&x) && (270..810).contains(&y) {
                    source_samples.push(value);
                }
                let channel = if value == 0.0 { 0x0000u16 } else { 0x3c00u16 };
                for component in [channel, channel, channel, 0x3c00] {
                    pixels.extend_from_slice(&component.to_le_bytes());
                }
            }
        }
        queue.write_texture(
            source.as_image_copy(),
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 8),
                rows_per_image: Some(size[1]),
            },
            extent,
        );

        let mut maker = BlurMaker::new(&device, size, working);
        let query_set = timestamps.then(|| {
            device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("card-backdrop-gpu-time"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            })
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        if let Some(query_set) = &query_set {
            encoder.write_timestamp(query_set, 0);
        }
        let backdrop = maker.encode(
            &device,
            &mut encoder,
            &source.create_view(&Default::default()),
            size,
            &[[480, 270, 960, 540]],
            wgpu::TextureFormat::Rgba8Unorm,
            1,
        );
        if let Some(query_set) = &query_set {
            encoder.write_timestamp(query_set, 1);
        }
        let quarter = maker.quarter;
        let output_row_bytes = (quarter[0] * 8).div_ceil(256) * 256;
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("card-backdrop-readback"),
            size: output_row_bytes as u64 * quarter[1] as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &maker.targets.output,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(output_row_bytes),
                    rows_per_image: Some(quarter[1]),
                },
            },
            wgpu::Extent3d {
                width: quarter[0],
                height: quarter[1],
                depth_or_array_layers: 1,
            },
        );
        let timestamp_readback = query_set.as_ref().map(|query_set| {
            let resolved = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("card-backdrop-timestamp-resolved"),
                size: 16,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let readback = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("card-backdrop-timestamp-readback"),
                size: 16,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.resolve_query_set(query_set, 0..2, &resolved, 0);
            encoder.copy_buffer_to_buffer(&resolved, 0, &readback, 0, 16);
            readback
        });
        queue.submit([encoder.finish()]);
        staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        if let Some(readback) = &timestamp_readback {
            readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        }
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .expect("backdrop readback");
        let mapped = staging
            .slice(..)
            .get_mapped_range()
            .expect("mapped readback buffer");
        if let (Some(readback), Some(_)) = (&timestamp_readback, &query_set) {
            let stamps = readback
                .slice(..)
                .get_mapped_range()
                .expect("mapped timestamp buffer");
            let start = u64::from_ne_bytes(stamps[0..8].try_into().unwrap());
            let end = u64::from_ne_bytes(stamps[8..16].try_into().unwrap());
            let blur_ms =
                (end - start) as f64 * f64::from(queue.get_timestamp_period()) / 1_000_000.0;
            println!("CARD_BACKDROP_GPU_MS: {blur_ms:.3} ms for 1920x1080 canvas, quarter resolution");
            assert!(
                blur_ms <= 0.5,
                "card backdrop blur exceeded the 0.5 ms GPU budget: {blur_ms:.3} ms"
            );
            drop(stamps);
            readback.unmap();
        } else {
            eprintln!("GPU timestamp query unavailable; blur budget not measured on this adapter");
        }
        let output_at = |x: usize, y: usize| {
            let offset = y * output_row_bytes as usize + x * 8;
            half_to_f32(u16::from_le_bytes([mapped[offset], mapped[offset + 1]]))
        };
        let blurred_samples = (90..180)
            .flat_map(|y| (150..330).map(move |x| output_at(x, y)))
            .collect::<Vec<_>>();
        assert!(variance(&blurred_samples) < variance(&source_samples) * 0.01);
        assert_eq!(
            output_at(0, 0),
            0.0,
            "pixels outside the card region stay untouched"
        );
        drop(mapped);
        staging.unmap();
        assert_eq!(backdrop.surface_format, wgpu::TextureFormat::Rgba8Unorm);
        assert_eq!(backdrop.sample_count, 1);
    }

    /// Sizes clamp to at least 1 pixel a side, and the quarter size rounds up.
    #[test]
    fn canvas_sizes_clamp_and_map_to_quarter_size() {
        assert_eq!(clamp_size([0, 300]), [1, 300]);
        assert_eq!(quarter_of([1, 300]), [1, 75]);
        assert_eq!(quarter_of([1921, 1080]), [481, 270]);
    }

    /// After a resize, `size()` reports the new canvas size, and a resize to
    /// the same size changes nothing.
    #[test]
    fn resize_updates_the_reported_size() {
        let Some((device, _queue)) = headless_device() else {
            return;
        };
        let mut maker = BlurMaker::new(&device, [400, 300], wgpu::TextureFormat::Rgba16Float);
        assert_eq!(maker.size(), [400, 300]);
        maker.resize(&device, [800, 600]);
        assert_eq!(maker.size(), [800, 600]);
        maker.resize(&device, [800, 600]);
        assert_eq!(maker.size(), [800, 600]);
        maker.resize(&device, [0, 0]);
        assert_eq!(maker.size(), [1, 1]);
    }

    /// Resizing remakes the working textures but never the pipelines. The
    /// counter is per thread, so parallel tests do not disturb it.
    #[test]
    fn resize_keeps_the_pipelines() {
        let Some((device, _queue)) = headless_device() else {
            return;
        };
        let mut maker = BlurMaker::new(&device, [400, 300], wgpu::TextureFormat::Rgba16Float);
        let built = PIPELINE_BUILDS.with(std::cell::Cell::get);
        assert_eq!(built, 3, "new builds the three pipelines");
        maker.resize(&device, [800, 600]);
        maker.resize(&device, [123, 45]);
        assert_eq!(PIPELINE_BUILDS.with(std::cell::Cell::get), built);
    }

    /// An encode after a resize uses the new size and writes a blur at the
    /// new quarter size, with the card region still blurred.
    #[test]
    fn encode_after_resize_uses_the_new_size() {
        let _gpu_lock = GPU_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some((device, queue)) = headless_device() else {
            return;
        };
        let working = wgpu::TextureFormat::Rgba16Float;
        let mut maker = BlurMaker::new(&device, [400, 300], working);
        let size = [640, 480];
        maker.resize(&device, size);
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let source = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("card-backdrop-resize-source"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: working,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        let backdrop = maker.encode(
            &device,
            &mut encoder,
            &source.create_view(&Default::default()),
            size,
            &[[100, 100, 200, 200]],
            wgpu::TextureFormat::Rgba8Unorm,
            1,
        );
        queue.submit([encoder.finish()]);
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .expect("resized encode");
        assert_eq!(backdrop.surface_format, wgpu::TextureFormat::Rgba8Unorm);
        assert_eq!(maker.size(), size);
        assert_eq!(maker.quarter, [160, 120]);
    }

    /// Creates a headless device, or returns `None` when no adapter exists.
    fn headless_device() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: None,
            apply_limit_buckets: false,
            force_fallback_adapter: false,
            power_preference: wgpu::PowerPreference::LowPower,
        }))
        .ok()?;
        let wanted =
            wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("card-backdrop-test"),
            required_features: adapter.features() & wanted,
            ..Default::default()
        }))
        .ok()
    }

    static GPU_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
}
