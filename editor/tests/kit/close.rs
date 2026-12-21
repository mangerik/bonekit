//! Paints only a part of the window, with more pixels for a point than one picture of the whole window could hold.
//!
//! The window is laid out with the high number of pixels as always. Its triangles are moved so that the part lies at the
//! corner, painted in tiles, and each tile is made smaller by the mean of the light in its pixels.

use eframe::egui::{Context, Pos2, Rect, Vec2, epaint::Primitive, vec2};
use eframe::{egui, egui_wgpu, wgpu};

/// The side of a tile in points. With 14 pixels for a point its pixels can be divided by 1.5, 2, 3 and 4.
const TILE: f32 = 540.0;

const SMALLER: &str = "
@group(0) @binding(0) var big: texture_2d<f32>;
struct Place { corner: vec2f, by: f32, none: f32 }
@group(0) @binding(1) var<uniform> place: Place;
@vertex fn whole(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}
fn light(c: vec3f) -> vec3f { return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045)); }
fn shown(c: vec3f) -> vec3f { return select(1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308)); }
@fragment fn mean(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let a = (floor(at.xy) - place.corner) * place.by; let b = a + place.by;
    var sum = vec3f(0.0); var all = 0.0;
    for (var y = floor(a.y); y < b.y; y += 1.0) { for (var x = floor(a.x); x < b.x; x += 1.0) {
        let m = (min(b.x, x + 1.0) - max(a.x, x)) * (min(b.y, y + 1.0) - max(a.y, y));
        sum += m * light(textureLoad(big, vec2i(vec2f(x, y)), 0).rgb); all += m;
    } }
    return vec4f(shown(sum / all), 1.0);
}";

pub struct Close {
    state: egui_wgpu::RenderState,
    size: [u32; 2],
    smaller: wgpu::RenderPipeline,
    tile: wgpu::TextureView,
    out: wgpu::Texture,
    buffer: wgpu::Buffer,
}

fn texture(
    d: &wgpu::Device,
    [width, height]: [u32; 2],
    more: wgpu::TextureUsages,
) -> wgpu::Texture {
    d.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | more,
        view_formats: &[],
    })
}

fn row(width: u32) -> u32 {
    (width * 4).next_multiple_of(256)
}

impl Close {
    /// `size` is that of every picture. What the part does not fill stays black.
    pub fn new(state: &egui_wgpu::RenderState, size: [u32; 2], zoom: f32) -> Close {
        assert_eq!(state.target_format, wgpu::TextureFormat::Rgba8Unorm);
        let d = &state.device;
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(SMALLER.into()),
        });
        let smaller = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("whole"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("mean"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let side = (TILE * zoom) as u32;
        let tile = texture(d, [side; 2], wgpu::TextureUsages::TEXTURE_BINDING);
        Close {
            smaller,
            tile: tile.create_view(&Default::default()),
            out: texture(d, size, wgpu::TextureUsages::COPY_SRC),
            buffer: d.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: u64::from(row(size[0])) * u64::from(size[1]),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            state: state.clone(),
            size,
        }
    }

    /// Hands over the rows of the picture: `part` of the window with its pixels divided by `by`.
    pub fn paint(
        &self,
        ctx: &Context,
        output: &egui::FullOutput,
        part: Rect,
        by: f32,
        mut give: impl FnMut(&[u8]),
    ) {
        let zoom = ctx.pixels_per_point();
        let (d, q) = (&self.state.device, &self.state.queue);
        let all = ctx.tessellate(output.shapes.clone(), zoom);
        let pass = |encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, load| {
            let attachment = wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            };
            let what = wgpu::RenderPassDescriptor {
                color_attachments: &[Some(attachment)],
                ..Default::default()
            };
            encoder.begin_render_pass(&what).forget_lifetime()
        };
        let black = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let onto = self.out.create_view(&Default::default());
        let mut encoder = d.create_command_encoder(&Default::default());
        drop(pass(&mut encoder, &onto, black));
        q.submit([encoder.finish()]);
        let count = (part.size() / TILE).ceil();
        for n in 0..(count.x * count.y) as usize {
            let step = vec2((n % count.x as usize) as f32, (n / count.x as usize) as f32) * TILE;
            let corner: Pos2 = part.min + step;
            let here = Rect::from_min_size(corner, Vec2::splat(TILE)).intersect(part);
            let mut own = all.clone();
            own.retain(|p| p.clip_rect.intersects(here));
            for p in &mut own {
                p.clip_rect = p.clip_rect.translate(-corner.to_vec2());
                match &mut p.primitive {
                    Primitive::Mesh(m) => m.translate(-corner.to_vec2()),
                    Primitive::Clear(r) => *r = r.translate(-corner.to_vec2()),
                    Primitive::Callback(_) => panic!("only triangles can be moved"),
                }
            }
            let screen = egui_wgpu::ScreenDescriptor {
                pixels_per_point: zoom,
                size_in_pixels: [(TILE * zoom) as u32; 2],
            };
            let mut encoder = d.create_command_encoder(&Default::default());
            let mut renderer = self.state.renderer.write();
            let more = renderer.update_buffers(d, q, &mut encoder, &own, &screen);
            renderer.render(&mut pass(&mut encoder, &self.tile, black), &own, &screen);
            drop(renderer);
            let [at, size] = [step, here.size()].map(|v| v * zoom / by);
            let numbers = [at.x, at.y, by, 0.0];
            let place = wgpu::util::DeviceExt::create_buffer_init(
                d,
                &wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents: bytemuck::cast_slice(&numbers),
                    usage: wgpu::BufferUsages::UNIFORM,
                },
            );
            let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.smaller.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&self.tile),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: place.as_entire_binding(),
                    },
                ],
            });
            let mut last = pass(&mut encoder, &onto, wgpu::LoadOp::Load);
            last.set_viewport(at.x, at.y, size.x, size.y, 0.0, 1.0);
            last.set_pipeline(&self.smaller);
            last.set_bind_group(0, &group, &[]);
            last.draw(0..3, 0..1);
            drop(last);
            q.submit(more.into_iter().chain([encoder.finish()]));
        }
        let mut encoder = d.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.out.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row(self.size[0])),
                    rows_per_image: None,
                },
            },
            self.out.size(),
        );
        q.submit([encoder.finish()]);
        let whole = self.buffer.slice(..);
        whole.map_async(wgpu::MapMode::Read, |done| done.expect("made for reading"));
        d.poll(wgpu::PollType::wait_indefinitely())
            .expect("the graphics card answers");
        let data = whole.get_mapped_range().expect("it is mapped now");
        for line in data.chunks(row(self.size[0]) as usize) {
            give(&line[..self.size[0] as usize * 4]);
        }
        drop(data);
        self.buffer.unmap();
    }
}
