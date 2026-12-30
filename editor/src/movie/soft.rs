//! How a film begins and ends: the figure comes out of the ground and goes back into it, and may be out of focus on the
//! way. The whole picture of the film is softened, with its shadow and its button. Its ground is one flat colour, so that
//! this shows the same as softening what stands on it, without a rim and without transparent parts.

use bonekit_play::smoothstep;
use eframe::egui::Color32;
use eframe::egui_wgpu::RenderState;
use eframe::wgpu::{self, util::DeviceExt};

use crate::paint::Canvas;

/// How the figure comes in, and how it leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Comes {
    /// It is there from the first picture to the last one.
    Cut,
    Fade,
    /// It fades too.
    Focus,
}

/// How many seconds it takes, each time.
pub const WAY: f64 = 0.5;
/// How far it is out of focus when nothing of it is seen yet, as a part of the shorter side. As soon as something is seen,
/// three times that is less than what is free around a figure, so nothing of it is cut off.
const FAR: f64 = 0.055;

impl Comes {
    /// The pictures of the way in, and as many of the way out.
    pub fn pictures(self, rate: u32) -> usize {
        match self {
            Comes::Cut => 0,
            _ => (WAY * f64::from(rate)).round() as usize,
        }
    }

    /// How much longer the film is.
    pub fn seconds(self) -> f64 {
        match self {
            Comes::Cut => 0.0,
            _ => 2.0 * WAY,
        }
    }

    /// How soft it is, as a part of the shorter side, and how much of it is seen. `there` goes from 0 to 1.
    pub fn at(self, there: f64) -> [f64; 2] {
        let far = match self {
            Comes::Focus => FAR * (1.0 - there).powf(1.5),
            _ => 0.0,
        };
        [far, smoothstep(0.0, 1.0, there)]
    }
}

/// Colours are read point by point and never by a sampler, which is slow where Windows paints with the processor.
const SHADER: &str = "
struct How { ground: vec4f, along: vec2i, smaller: i32, soft: f32, seen: f32 }
@group(0) @binding(0) var<uniform> how: How;
@group(0) @binding(1) var picture: texture_2d<f32>;

@vertex fn all(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1) * 4.0 - 1.0, f32(i >> 1) * 4.0 - 1.0, 0.0, 1.0);
}

fn one(at: vec2i) -> vec3f {
    return textureLoad(picture, clamp(at, vec2i(0), vec2i(textureDimensions(picture)) - 1), 0).rgb;
}

// The mean of all points that become one.
@fragment fn shrink(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let k = how.smaller;
    var sum = vec3f(0.0);
    for (var i = 0; i < k * k; i++) {
        sum += one(vec2i(p.xy) * k + vec2i(i % k, i / k));
    }
    return vec4f(sum / f32(k * k), 1.0);
}

@fragment fn soften(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let at = vec2i(p.xy);
    var sum = one(at);
    var all = 1.0;
    for (var i = 1; i <= i32(ceil(3.0 * how.soft)); i++) {
        let much = exp(-0.5 * f32(i * i) / (how.soft * how.soft));
        sum += (one(at + i * how.along) + one(at - i * how.along)) * much;
        all += 2.0 * much;
    }
    return vec4f(sum / all, 1.0);
}

// As large as before, and as much of it as is seen.
@fragment fn lay(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let at = p.xy / f32(how.smaller) - 0.5;
    let a = vec2i(floor(at));
    let part = fract(at);
    let above = mix(one(a), one(a + vec2i(1, 0)), part.x);
    let below = mix(one(a + vec2i(0, 1)), one(a + vec2i(1, 1)), part.x);
    return vec4f(mix(how.ground.rgb, mix(above, below, part.y), how.seen), 1.0);
}
";

/// Finer than what is seen, or a wide soft edge would have steps.
const FINE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// What is softer than so many points is softened on a smaller picture, where it costs less and looks the same.
const MOST: f64 = 6.0;

pub struct Soft {
    state: RenderState,
    layout: wgpu::BindGroupLayout,
    shrink: wgpu::RenderPipeline,
    soften: wgpu::RenderPipeline,
    lay: wgpu::RenderPipeline,
    /// Two to paint on for each size: 1, 2, 4 times smaller.
    beside: Vec<[wgpu::TextureView; 2]>,
}

impl Soft {
    pub fn new(state: &RenderState) -> Soft {
        let device = &state.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("soft"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let whole = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |paint, format: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(paint),
                layout: Some(&whole),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("all"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(paint),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Soft {
            shrink: pipeline("shrink", FINE),
            soften: pipeline("soften", FINE),
            lay: pipeline("lay", wgpu::TextureFormat::Rgba8Unorm),
            layout,
            state: state.clone(),
            beside: vec![],
        }
    }

    /// Paints the picture again as it is when `there` of the way is done.
    pub fn paint(&mut self, onto: &Canvas, ground: Color32, comes: Comes, there: f64) {
        let device = &self.state.device;
        let [w, h] = onto.size();
        let [far, seen] = comes.at(there);
        let far = far * f64::from(w.min(h));
        let mut level = 0;
        while far / f64::from(1 << level) >= MOST {
            level += 1;
        }
        while self.beside.len() <= level {
            let smaller = 1 << self.beside.len();
            self.beside.push(std::array::from_fn(|_| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d {
                        width: w.div_ceil(smaller),
                        height: h.div_ceil(smaller),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FINE,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                texture.create_view(&Default::default())
            }));
        }
        let smaller = f64::from(1 << level);
        // Making it smaller and larger again softens it already.
        let done = match level {
            0 => 0.0,
            _ => smaller * smaller / 4.0,
        };
        let soft = (far * far - done).sqrt() / smaller;
        let ground = ground.to_normalized_gamma_f32();
        let how = |along: [i32; 2]| {
            let whole = [along[0], along[1], 1 << level];
            let numbers = [soft as f32, seen as f32, 0.0, 0.0, 0.0];
            let bytes = [
                bytemuck::cast_slice::<f32, u8>(&ground),
                bytemuck::cast_slice(&whole),
                bytemuck::cast_slice(&numbers),
            ];
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: &bytes.concat(),
                usage: wgpu::BufferUsages::UNIFORM,
            })
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut pass = |what, along, from: &wgpu::TextureView, to: &wgpu::TextureView| {
            let how = how(along);
            let bound = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: how.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(from),
                    },
                ],
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: to,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(what);
            pass.set_bind_group(0, &bound, &[]);
            pass.draw(0..3, 0..1);
        };
        let [one, two] = &self.beside[level];
        let mut from = &onto.view;
        if level > 0 {
            pass(&self.shrink, [0, 0], from, two);
            from = two;
        }
        pass(&self.soften, [1, 0], from, one);
        pass(&self.soften, [0, 1], one, two);
        pass(&self.lay, [0, 0], two, &onto.view);
        self.state.queue.submit([encoder.finish()]);
    }
}
