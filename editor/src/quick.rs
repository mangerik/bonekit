//! Paints the window where Windows has no graphics card and does it with a processor by AMD. Two things are dear there and
//! nowhere else, and both have another way to the same picture:
//!
//! - A shader costs forty times as much as soon as the sampler stands in it, which reads the colours of a picture, even if
//!   it is never reached. The shader of egui has it for everything, plain surfaces too. Here is one without it.
//! - What is sent to the painter lies in memory from which each reading is slow, however much it reads. A buffer is read
//!   byte by byte, see [`send`].

use std::ops::Range;

use eframe::egui::epaint::{ClippedShape, Primitive, Vertex};
use eframe::egui::{Context, FullOutput, PaintCallbackInfo, Rect, Shape, TextureId};
use eframe::egui_wgpu::{
    Callback, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor,
};
use eframe::wgpu::{self, util::DeviceExt as _};

/// As egui.wgsl of egui-wgpu does it, with its soft noise against bands in slow changes of colour.
const SHADER: &str = "
struct Screen { size: vec2f }
@group(0) @binding(0) var<uniform> screen: Screen;
@group(1) @binding(0) var picture: texture_2d<f32>;
// Bit 0: the nearest pixel instead of a mix of four. Above it: 0 ends at the edge, 1 begins again there, 2 goes back.
@group(1) @binding(2) var<uniform> flags: vec4u;

// The letters. Plain surfaces take their colour from the first pixel there, which is white.
override letters: bool = false;

struct Point { @builtin(position) at: vec4f, @location(0) uv: vec2f, @location(1) colour: vec4f }

@vertex fn place(@location(0) at: vec2f, @location(1) uv: vec2f, @location(2) colour: vec4f) -> Point {
    let p = 2.0 * at / screen.size - 1.0;
    return Point(vec4f(p.x, -p.y, 0.0, 1.0), uv, colour);
}

fn within(at: vec2i, size: vec2i) -> vec2i {
    let wrap = flags.x >> 1u;
    if (wrap == 1u) { return ((at % size) + size) % size; }
    if (wrap == 2u) {
        let twice = ((at % (2 * size)) + 2 * size) % (2 * size);
        return min(twice, 2 * size - 1 - twice);
    }
    return clamp(at, vec2i(0), size - 1);
}

fn read(uv: vec2f) -> vec4f {
    let size = vec2i(textureDimensions(picture));
    if ((flags.x & 1u) != 0u) {
        return textureLoad(picture, within(vec2i(floor(uv * vec2f(size))), size), 0);
    }
    let at = uv * vec2f(size) - 0.5;
    let part = fract(at);
    let a = within(vec2i(floor(at)), size);
    let b = within(vec2i(floor(at)) + 1, size);
    let above = mix(textureLoad(picture, a, 0), textureLoad(picture, vec2i(b.x, a.y), 0), part.x);
    let below = mix(textureLoad(picture, vec2i(a.x, b.y), 0), textureLoad(picture, b, 0), part.x);
    return mix(above, below, part.y);
}

@fragment fn paint(p: Point) -> @location(0) vec4f {
    var c = p.colour;
    if (!letters || any(p.uv != vec2f(0.0))) { c *= read(p.uv); }
    let noise = fract(52.9829189 * fract(0.06711056 * p.at.x + 0.00583715 * p.at.y));
    return vec4f(c.rgb + (noise - 0.5) * 0.95 / 255.0, c.a);
}
";

/// A buffer with these bytes. They go through a picture, because that is read pixel by pixel, 16 bytes at once: a tenth of
/// a second becomes a hundredth. What is too large for a picture goes the plain way.
pub fn send(state: &RenderState, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    const PIXEL: usize = 16;
    const ROW: usize = 1024 * PIXEL;
    let device = &state.device;
    if bytes.len() > ROW * device.limits().max_texture_dimension_2d as usize {
        let contents = wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytes,
            usage,
        };
        return device.create_buffer_init(&contents);
    }
    let mut bytes = bytes.to_vec();
    bytes.resize(bytes.len().next_multiple_of(ROW), 0);
    let size = wgpu::Extent3d {
        width: (ROW / PIXEL) as u32,
        height: (bytes.len() / ROW) as u32,
        depth_or_array_layers: 1,
    };
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(ROW as u32),
        rows_per_image: None,
    };
    let picture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Uint,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: bytes.len() as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let from = picture.as_image_copy();
    state.queue.write_texture(from, &bytes, layout, size);
    let onto = wgpu::TexelCopyBufferInfo {
        buffer: &buffer,
        layout,
    };
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(from, onto, size);
    state.queue.submit([encoder.finish()]);
    buffer
}

#[derive(Clone)]
pub struct Quick {
    state: RenderState,
    letters: wgpu::RenderPipeline,
    pictures: wgpu::RenderPipeline,
    screen: wgpu::Buffer,
    place: wgpu::BindGroup,
}

impl Quick {
    pub fn new(state: &RenderState) -> Quick {
        let device = &state.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("window"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let group = |entries: &[_]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries,
            })
        };
        let uniform = |bytes| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(bytes),
        };
        let texture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let filtering = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let seen = wgpu::ShaderStages::FRAGMENT;
        let screen = group(&[entry(0, wgpu::ShaderStages::VERTEX, uniform(8))]);
        // The same as in egui, so that its pictures fit.
        let picture = group(&[
            entry(0, seen, texture),
            entry(1, seen, filtering),
            entry(2, seen, uniform(16)),
        ]);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&screen), Some(&picture)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4];
        let over = |src_factor, dst_factor| wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation: wgpu::BlendOperation::Add,
        };
        let one = wgpu::BlendFactor::One;
        let pipeline = |letters: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("window"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("place"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &attributes,
                    })],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("paint"),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &[("letters", f64::from(letters))],
                        ..Default::default()
                    },
                    targets: &[Some(wgpu::ColorTargetState {
                        format: state.target_format,
                        blend: Some(wgpu::BlendState {
                            color: over(one, wgpu::BlendFactor::OneMinusSrcAlpha),
                            alpha: over(wgpu::BlendFactor::OneMinusDstAlpha, one),
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let size = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 8,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Quick {
            place: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &screen,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: size.as_entire_binding(),
                }],
            }),
            screen: size,
            letters: pipeline(true),
            pictures: pipeline(false),
            state: state.clone(),
        }
    }

    /// Takes over all that egui was about to paint.
    pub fn take(&self, ctx: &Context, output: &mut FullOutput) {
        let shapes = std::mem::take(&mut output.shapes);
        let (mut points, mut corners) = (vec![], vec![]);
        let mut parts = vec![];
        for part in ctx.tessellate(shapes, output.pixels_per_point) {
            // The editor has no other kind.
            let Primitive::Mesh(mesh) = part.primitive else {
                continue;
            };
            let first = corners.len() as u32;
            let base = points.len() as i32;
            corners.extend(mesh.indices);
            points.extend(mesh.vertices);
            parts.push(Part {
                clip: part.clip_rect,
                picture: mesh.texture_id,
                corners: first..corners.len() as u32,
                base,
            });
        }
        if parts.is_empty() {
            return;
        }
        let buffer = |bytes: &[u8], usage| send(&self.state, bytes, usage);
        let whole = ctx.viewport_rect();
        let window = Window {
            points: buffer(bytemuck::cast_slice(&points), wgpu::BufferUsages::VERTEX),
            corners: buffer(bytemuck::cast_slice(&corners), wgpu::BufferUsages::INDEX),
            parts,
            by: self.clone(),
        };
        let all = Shape::Callback(Callback::new_paint_callback(whole, window));
        output.shapes.push(ClippedShape::new(whole, all));
    }
}

/// The triangles of one picture and of one part of the window.
struct Part {
    clip: Rect,
    picture: TextureId,
    corners: Range<u32>,
    base: i32,
}

struct Window {
    points: wgpu::Buffer,
    corners: wgpu::Buffer,
    parts: Vec<Part>,
    by: Quick,
}

impl CallbackTrait for Window {
    fn prepare(
        &self,
        _: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        _: &mut wgpu::CommandEncoder,
        _: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let size = screen.size_in_pixels;
        let size = size.map(|n| n as f32 / screen.pixels_per_point);
        queue.write_buffer(&self.by.screen, 0, bytemuck::cast_slice(&size));
        vec![]
    }

    fn paint(
        &self,
        info: PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        _: &CallbackResources,
    ) {
        let [wide, high] = info.screen_size_px;
        pass.set_viewport(0.0, 0.0, wide as f32, high as f32, 0.0, 1.0);
        pass.set_bind_group(0, &self.by.place, &[]);
        pass.set_vertex_buffer(0, self.points.slice(..));
        pass.set_index_buffer(self.corners.slice(..), wgpu::IndexFormat::Uint32);
        // egui reads it as well while it paints. That goes well only because no other thread ever writes there: one that
        // waits to do so would stop this second reading for good.
        let renderer = self.by.state.renderer.read();
        for part in &self.parts {
            let pixel = |n: f32, most: u32| ((n * info.pixels_per_point).round() as u32).min(most);
            let (x, y) = (pixel(part.clip.left(), wide), pixel(part.clip.top(), high));
            let (right, bottom) = (
                pixel(part.clip.right(), wide),
                pixel(part.clip.bottom(), high),
            );
            let Some(picture) = renderer.texture(&part.picture) else {
                continue;
            };
            if right <= x || bottom <= y {
                continue;
            }
            pass.set_pipeline(if part.picture == TextureId::default() {
                &self.by.letters
            } else {
                &self.by.pictures
            });
            pass.set_scissor_rect(x, y, right - x, bottom - y);
            pass.set_bind_group(1, &picture.bind_group, &[]);
            pass.draw_indexed(part.corners.clone(), part.base, 0..1);
        }
    }
}
