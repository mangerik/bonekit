//! Paints a character into a picture, with the soft edges of vector.gdshader and eye_mask.gdshader in the Godot addon.

use std::borrow::Cow;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use bonekit_play::{Batch, Character, Frame, Layer, Vertex};
use eframe::egui::TextureId;
use eframe::egui_wgpu::RenderState;
use eframe::wgpu::{self, util::DeviceExt};

use crate::quick::{self, Quick};

/// Colours are mixed as they are stored, as Godot does it in 2D.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

const SHADER: &str = "
struct View { scale: vec2f, shift: vec2f, wipe: vec4f, seen: vec4f }
@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var smoothly: sampler;

struct Point { @builtin(position) at: vec4f, @location(0) uv: vec2f, @location(1) solid: f32 }

@vertex fn place(@location(0) at: vec2f, @location(1) uv: vec2f, @location(2) solid: f32) -> Point {
    return Point(vec4f(at * view.scale + view.shift, 0.0, 1.0), uv, solid);
}

// `solid` falls from 1 to 0 over a wide rim. Only its first pixel on the screen is used, so edges are equally soft at
// every zoom.
fn edge(solid: f32) -> f32 {
    let per_pixel = max(length(vec2f(dpdx(solid), dpdy(solid))), 1e-6);
    return clamp(1.0 - (1.0 - solid) / per_pixel, 0.0, 1.0);
}

// As much as fades is seen, and inside or outside of a circle, while a part is drawn. Without a circle all of it.
fn wiped(at: vec2f) -> f32 {
    let w = view.wipe;
    if (w.w == 0.0) { return view.seen.x; }
    return clamp((w.z - length(at - w.xy)) / w.w + 0.5, 0.0, 1.0) * view.seen.x;
}

override by_hand: bool = false;

// The colour between the four nearest pixels of the picture. By hand it is the same, without the sampler.
fn colour(uv: vec2f) -> vec4f {
    if (!by_hand) { return textureSampleLevel(picture, smoothly, uv, 0.0); }
    let last = vec2i(textureDimensions(picture)) - 1;
    let at = uv * vec2f(last + 1) - 0.5;
    let a = clamp(vec2i(floor(at)), vec2i(0), last);
    let b = clamp(vec2i(floor(at)) + 1, vec2i(0), last);
    let part = fract(at);
    let above = mix(textureLoad(picture, a, 0), textureLoad(picture, vec2i(b.x, a.y), 0), part.x);
    let below = mix(textureLoad(picture, vec2i(a.x, b.y), 0), textureLoad(picture, b, 0), part.x);
    return mix(above, below, part.y);
}

@fragment fn fill(p: Point) -> @location(0) vec4f {
    let cover = edge(p.solid) * wiped(p.at.xy);
    let c = colour(p.uv);
    return vec4f(c.rgb, 1.0) * c.a * cover;
}

// An eye, or what fades as one picture, was painted by itself, at the same place of the screen.
@fragment fn mask(p: Point) -> @location(0) vec4f {
    return textureLoad(picture, vec2i(p.at.xy), 0) * edge(p.solid) * wiped(p.at.xy);
}
";

/// Whether Windows paints with the processor, because it has no graphics card or no driver for it.
pub fn by_processor(card: &wgpu::AdapterInfo) -> bool {
    card.backend == wgpu::Backend::Dx12 && card.device_type == wgpu::DeviceType::Cpu
}

/// Whether the colours of pictures are read by hand then, and not by the sampler. On a processor by AMD Windows needs less
/// than a tenth of the time that way, on one by Intel twice as long. It shows the same.
pub fn by_hand(card: &wgpu::AdapterInfo, maker: &str) -> bool {
    by_processor(card) && maker == "AuthenticAMD"
}

/// Who made the processor, as it says itself.
fn maker() -> String {
    #[cfg(target_arch = "x86_64")]
    {
        let said = std::arch::x86_64::__cpuid(0);
        let letters = [said.ebx, said.edx, said.ecx].map(u32::to_le_bytes);
        String::from_utf8_lossy(&letters.concat()).into_owned()
    }
    #[cfg(not(target_arch = "x86_64"))]
    String::new()
}

pub struct Painter {
    state: RenderState,
    /// Whether Windows paints with the processor.
    pub slow: bool,
    /// What paints the window itself where that is one by AMD.
    pub quick: Option<Quick>,
    fill: wgpu::RenderPipeline,
    mask: wgpu::RenderPipeline,
    view: wgpu::BindGroupLayout,
    picture: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

/// The colours of one character.
#[derive(Clone)]
pub struct Atlas(wgpu::BindGroup);

/// A picture to paint on, which the window can show.
pub struct Canvas {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    /// Eyes are painted here before they go through their mask.
    eyes: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    /// And here what fades as one picture. There is none before something does.
    whole: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    pub id: TextureId,
    state: RenderState,
}

impl Drop for Canvas {
    fn drop(&mut self) {
        self.state.renderer.write().free_texture(&self.id);
    }
}

impl Canvas {
    pub fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }
}

/// The pixels of a picture, as soon as the graphics card has them. No window may wait for them: where there is no such
/// card that takes seconds, and Windows throws away what the hand does over a window that is silent for so long.
pub struct Asked {
    pixels: Receiver<Vec<u8>>,
    state: RenderState,
}

impl Asked {
    /// Asks for the picture as RGBA, colours multiplied by alpha.
    pub fn of(state: &RenderState, texture: &wgpu::Texture) -> Asked {
        let size = texture.size();
        let row = (size.width * 4).next_multiple_of(256);
        let device = &state.device;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            size,
        );
        state.queue.submit([encoder.finish()]);
        let (sender, pixels) = channel();
        let here = buffer.clone();
        buffer.map_async(wgpu::MapMode::Read, .., move |done| {
            if done.is_ok()
                && let Ok(data) = here.slice(..).get_mapped_range()
            {
                let rows = data.chunks(row as usize);
                let rows: Vec<&[u8]> = rows.map(|r| &r[..size.width as usize * 4]).collect();
                // Nobody may want it any more.
                let _ = sender.send(rows.concat());
            }
        });
        Asked {
            pixels,
            state: state.clone(),
        }
    }

    /// None as long as it takes. Nothing at all if the card has failed.
    pub fn answer(&self) -> Option<Vec<u8>> {
        let _ = self.state.device.poll(wgpu::PollType::Poll);
        match self.pixels.try_recv() {
            Ok(pixels) => Some(pixels),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(vec![]),
        }
    }
}

/// Where a point of the drawing lands: pixel = point x scale + shift.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub scale: [f32; 2],
    pub shift: [f32; 2],
}

/// A circle with a soft edge in which something is seen, or outside of which it still is.
#[derive(Clone, Copy, Debug)]
pub struct Wipe {
    pub middle: eframe::egui::Pos2,
    pub radius: f32,
    /// Negative for what lies outside.
    pub soft: f32,
}

impl Wipe {
    pub fn inside(middle: eframe::egui::Pos2, radius: f32, soft: f32) -> Wipe {
        Wipe {
            middle,
            radius: radius - soft / 2.0,
            soft,
        }
    }

    pub fn outside(middle: eframe::egui::Pos2, radius: f32, soft: f32) -> Wipe {
        Wipe {
            middle,
            radius: radius - soft / 2.0,
            soft: -soft,
        }
    }
}

impl Painter {
    pub fn new(state: &RenderState) -> Painter {
        Painter::reading(state, by_hand(&state.adapter.get_info(), &maker()))
    }

    /// The same, with the colours read by hand or not.
    pub fn reading(state: &RenderState, by_hand: bool) -> Painter {
        let device = &state.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("character"),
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
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let texture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let filtering = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let view = group(&[entry(0, both, uniform)]);
        let picture = group(&[
            entry(0, wgpu::ShaderStages::FRAGMENT, texture),
            entry(1, wgpu::ShaderStages::FRAGMENT, filtering),
        ]);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&view), Some(&picture)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32];
        let pipeline = |paint| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(paint),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("place"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<[f32; 5]>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &attributes,
                    })],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(paint),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &[("by_hand", f64::from(by_hand))],
                        ..Default::default()
                    },
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Painter {
            fill: pipeline("fill"),
            mask: pipeline("mask"),
            view,
            picture,
            sampler,
            state: state.clone(),
            quick: (by_hand && !state.target_format.is_srgb()).then(|| Quick::new(state)),
            slow: by_processor(&state.adapter.get_info()),
        }
    }

    /// Where the processor paints, pictures would stand in a row to be painted, and the window would show what the hand did
    /// seconds ago. So the next one begins when this one is done.
    pub fn catch_up(&self) {
        if self.slow {
            let _ = self.state.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(5)),
            });
        }
    }

    fn bind(&self, view: &wgpu::TextureView) -> wgpu::BindGroup {
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let entries = [
            entry(0, wgpu::BindingResource::TextureView(view)),
            entry(1, wgpu::BindingResource::Sampler(&self.sampler)),
        ];
        self.state
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.picture,
                entries: &entries,
            })
    }

    fn texture(&self, [width, height]: [u32; 2], usage: wgpu::TextureUsages) -> wgpu::Texture {
        self.state.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }

    pub fn atlas(&self, c: &Character) -> Atlas {
        let a = &c.file.head.atlas;
        self.colours([a.width, a.height], &c.colors)
    }

    /// The same for a drawing: RGBA bytes, row by row.
    pub fn colours(&self, size: [u32; 2], rgba: &[u8]) -> Atlas {
        let texture = self.texture(size, wgpu::TextureUsages::COPY_DST);
        self.state.queue.write_texture(
            texture.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 4),
                rows_per_image: None,
            },
            texture.size(),
        );
        Atlas(self.bind(&texture.create_view(&Default::default())))
    }

    pub fn canvas(&self, size: [u32; 2]) -> Canvas {
        let most = self.state.device.limits().max_texture_dimension_2d;
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let texture = self.texture(size.map(|n| n.clamp(1, most)), usage);
        let view = texture.create_view(&Default::default());
        let mut renderer = self.state.renderer.write();
        let filter = wgpu::FilterMode::Linear;
        Canvas {
            id: renderer.register_native_texture(&self.state.device, &view, filter),
            texture,
            view,
            eyes: vec![],
            whole: None,
            state: self.state.clone(),
        }
    }

    /// Paints over what is there, or on `clear`.
    pub fn draw(
        &self,
        frame: &Frame,
        atlas: &Atlas,
        onto: &mut Canvas,
        view: View,
        clear: Option<wgpu::Color>,
    ) {
        self.draw_within(frame, atlas, onto, view, clear, None);
    }

    /// The same, with a circle in pixels of the canvas.
    pub fn draw_within(
        &self,
        frame: &Frame,
        atlas: &Atlas,
        onto: &mut Canvas,
        view: View,
        clear: Option<wgpu::Color>,
        wipe: Option<Wipe>,
    ) {
        let [w, h] = onto.size().map(|n| n as f32);
        let eyes = frame.batches.iter().filter_map(|b| match b.layer {
            Layer::Mask(n) => Some(n + 1),
            _ => None,
        });
        let beside = |size| {
            let one = self.texture(size, wgpu::TextureUsages::RENDER_ATTACHMENT);
            let one = one.create_view(&Default::default());
            (one.clone(), self.bind(&one))
        };
        while onto.eyes.len() < eyes.clone().max().unwrap_or(0) {
            onto.eyes.push(beside(onto.size()));
        }
        // What has the same group is painted in one go.
        let runs: Vec<&[Batch]> = frame.batches.chunk_by(|a, b| a.group == b.group).collect();
        if onto.whole.is_none() && runs.iter().any(|r| r[0].group.is_some()) {
            onto.whole = Some(beside(onto.size()));
        }
        let device = &self.state.device;
        let buffer = |contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents,
                usage,
            })
        };
        let ([sx, sy], [x, y]) = (view.scale, view.shift);
        let numbers = |wipe: Option<Wipe>, seen: f32| {
            let numbers = [
                sx * 2.0 / w,
                -sy * 2.0 / h,
                x * 2.0 / w - 1.0,
                1.0 - y * 2.0 / h,
                wipe.map_or(0.0, |w| w.middle.x),
                wipe.map_or(0.0, |w| w.middle.y),
                wipe.map_or(0.0, |w| w.radius),
                wipe.map_or(0.0, |w| w.soft),
                seen,
                0.0,
                0.0,
                0.0,
            ];
            let numbers = buffer(bytemuck::cast_slice(&numbers), wgpu::BufferUsages::UNIFORM);
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.view,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: numbers.as_entire_binding(),
                }],
            })
        };
        let place = numbers(wipe, 1.0);
        // The shadow of a character that fades, and shapes that do it alone, each with a number of its own.
        let faint = |b: &Batch| (b.alpha < 1.0).then(|| numbers(wipe, b.alpha));
        let faint: Vec<_> = frame.batches.iter().map(faint).collect();
        let flat = |v: &Vertex| [v.at[0], v.at[1], v.uv[0], v.uv[1], v.solid];
        let mut points: Vec<[f32; 5]> = frame.vertices.iter().map(flat).collect();
        let mut corners = Cow::Borrowed(&frame.indices);
        // A picture that is laid down as a whole needs a box, the one around its points.
        let mut lay = |run: &&[Batch]| {
            let group = run[0].group?;
            let first = run[0].first as usize;
            let count: u32 = run.iter().map(|b| b.count).sum();
            let own = &frame.indices[first..first + count as usize];
            let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
            for i in own {
                let at = frame.vertices[*i as usize].at;
                low = [0, 1].map(|n| at[n].min(low[n]));
                high = [0, 1].map(|n| at[n].max(high[n]));
            }
            let base = points.len() as u32;
            let square = [low, [high[0], low[1]], [low[0], high[1]], high];
            points.extend(square.map(|[x, y]| [x, y, 0.0, 0.0, 1.0]));
            let corners = corners.to_mut();
            corners.extend([0, 1, 2, 2, 1, 3].map(|n| base + n));
            let last = corners.len() as u32;
            Some((last - 6..last, numbers(None, group.alpha)))
        };
        let laid: Vec<_> = runs.iter().map(&mut lay).collect();
        // On an empty canvas there are none, and a buffer cannot be empty.
        let points: &[[f32; 5]] = if points.is_empty() {
            &[[0.0; 5]]
        } else {
            &points
        };
        let corners: &[u32] = if corners.is_empty() { &[0] } else { &corners };
        let large = |bytes: &[u8], usage| match &self.quick {
            Some(_) => quick::send(&self.state, bytes, usage),
            None => buffer(bytes, usage),
        };
        let points = large(bytemuck::cast_slice(points), wgpu::BufferUsages::VERTEX);
        let corners = large(bytemuck::cast_slice(corners), wgpu::BufferUsages::INDEX);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut pass = |target: &wgpu::TextureView, load, paint: &dyn Fn(&mut wgpu::RenderPass)| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_bind_group(0, &place, &[]);
            pass.set_vertex_buffer(0, points.slice(..));
            pass.set_index_buffer(corners.slice(..), wgpu::IndexFormat::Uint32);
            paint(&mut pass);
        };
        let draw = |pass: &mut wgpu::RenderPass, b: &Batch, faint: &Option<wgpu::BindGroup>| {
            if let Some(faint) = faint {
                pass.set_bind_group(0, faint, &[]);
            }
            pass.draw_indexed(b.first..b.first + b.count, 0, 0..1);
            if faint.is_some() {
                pass.set_bind_group(0, &place, &[]);
            }
        };
        let empty = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        for (n, (eye, _)) in onto.eyes.iter().enumerate() {
            pass(eye, empty, &|pass| {
                pass.set_pipeline(&self.fill);
                pass.set_bind_group(1, &atlas.0, &[]);
                for (b, faint) in frame.batches.iter().zip(&faint) {
                    if b.layer == Layer::Inside(n) {
                        draw(pass, b, faint);
                    }
                }
            });
        }
        let paint = |pass: &mut wgpu::RenderPass, run: &[Batch], faint: &[Option<_>]| {
            for (b, faint) in run.iter().zip(faint) {
                match b.layer {
                    Layer::Inside(_) => continue,
                    Layer::Body => {
                        pass.set_pipeline(&self.fill);
                        pass.set_bind_group(1, &atlas.0, &[]);
                    }
                    Layer::Mask(n) => {
                        pass.set_pipeline(&self.mask);
                        pass.set_bind_group(1, &onto.eyes[n].1, &[]);
                    }
                }
                draw(pass, b, faint);
            }
        };
        let mut load = clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear);
        if runs.is_empty() {
            pass(&onto.view, load, &|_| ());
        }
        let mut first = 0;
        for (run, laid) in runs.iter().zip(&laid) {
            let faint = &faint[first..first + run.len()];
            first += run.len();
            match (laid, &onto.whole) {
                (Some((square, seen)), Some((whole, picture))) => {
                    pass(whole, empty, &|pass| paint(pass, run, faint));
                    pass(&onto.view, load, &|pass| {
                        pass.set_pipeline(&self.mask);
                        pass.set_bind_group(0, seen, &[]);
                        pass.set_bind_group(1, picture, &[]);
                        pass.draw_indexed(square.clone(), 0, 0..1);
                    });
                }
                _ => pass(&onto.view, load, &|pass| paint(pass, run, faint)),
            }
            load = wgpu::LoadOp::Load;
        }
        self.state.queue.submit([encoder.finish()]);
    }

    /// Asks for the picture as RGBA, colours multiplied by alpha.
    pub fn ask(&self, from: &Canvas) -> Asked {
        Asked::of(&self.state, &from.texture)
    }

    /// The same for a film, which is made beside the window and may wait. Nothing at all if the card has failed.
    pub fn wait_for(&self, from: &Canvas) -> Vec<u8> {
        let asked = self.ask(from);
        loop {
            let poll = self.state.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(30)),
            });
            if let Some(pixels) = asked.answer() {
                return pixels;
            }
            if poll.is_err() {
                return vec![];
            }
        }
    }

    /// The same at once. Only for tests, because it waits.
    pub fn read(&self, from: &Canvas) -> Vec<u8> {
        let asked = self.ask(from);
        let poll = self.state.device.poll(wgpu::PollType::wait_indefinitely());
        poll.expect("the graphics card answers");
        asked.answer().expect("it has been waited for")
    }
}
