//! What lies over the drawing in a film and is no part of it: the button of the page with its words, and the pointer. The
//! library of the window paints them, straight onto the picture of the film.

use eframe::egui::{
    Context, MissingGlyphPolicy, Painter, RawInput, Rect, Vec2, ViewportId, ViewportInfo,
};
use eframe::egui_wgpu::{RenderState, Renderer, RendererOptions, ScreenDescriptor};
use eframe::wgpu;

use crate::look;
use crate::paint::Canvas;

pub struct Over {
    state: RenderState,
    ctx: Context,
    renderer: Renderer,
}

impl Over {
    pub fn new(state: &RenderState) -> Over {
        let ctx = Context::default();
        look::set_style(&ctx);
        // Letters that ours do not have come from the system, as in the window.
        let fonts = egui_system_font_provider::SystemFontProvider::new();
        ctx.add_font_provider(std::sync::Arc::new(fonts));
        ctx.set_missing_glyph_policy(MissingGlyphPolicy::Tofu);
        let options = RendererOptions {
            // A flat colour stays the one that was chosen.
            dithering: false,
            ..Default::default()
        };
        Over {
            renderer: Renderer::new(&state.device, wgpu::TextureFormat::Rgba8Unorm, options),
            state: state.clone(),
            ctx,
        }
    }

    /// One px of the canvas is one point.
    pub fn paint(&mut self, onto: &Canvas, mut what: impl FnMut(&Painter)) {
        let size = onto.size();
        let all = Rect::from_min_size(Default::default(), Vec2::from(size.map(|n| n as f32)));
        let info = ViewportInfo {
            native_pixels_per_point: Some(1.0),
            ..Default::default()
        };
        let input = RawInput {
            screen_rect: Some(all),
            viewports: [(ViewportId::ROOT, info)].into_iter().collect(),
            ..Default::default()
        };
        let mut out = self.ctx.run_ui(input, |ui| {
            what(&ui.ctx().layer_painter(ui.layer_id()));
        });
        let shapes = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        let (device, queue) = (&self.state.device, &self.state.queue);
        let deltas = &out.textures_delta.set;
        for (id, delta) in deltas
            .iter()
            .flat_map(|(id, all)| all.iter().map(move |d| (id, d)))
        {
            self.renderer.update_texture(device, queue, *id, delta);
        }
        let screen = ScreenDescriptor {
            size_in_pixels: size,
            pixels_per_point: 1.0,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        self.renderer
            .update_buffers(device, queue, &mut encoder, &shapes, &screen);
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &onto.view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        self.renderer
            .render(&mut pass.forget_lifetime(), &shapes, &screen);
        queue.submit([encoder.finish()]);
        for id in &out.textures_delta.free {
            self.renderer.free_texture(id);
        }
        // All of it was handled.
        out.textures_delta.clear();
    }
}
