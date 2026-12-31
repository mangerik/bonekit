//! Compares the pictures of every clip with those that Godot paints. tests/pictures.sh makes these and starts this.

use std::path::{Path, PathBuf};

use bonekit_editor::paint::{self, Painter, View};
use bonekit_editor::quick::Quick;
use bonekit_play::{Character, Frame, Layer};
use eframe::{egui, egui_wgpu, wgpu};
use image::{Rgb, RgbImage};

/// As in tests/pictures.gd.
const CELL: [u32; 2] = [540, 460];
/// The rule and its limits are explained in tests/README.md.
const STRANGE: u8 = 48;
const CELL_SHARE: f64 = 0.001;
const SHEET_SHARE: f64 = 0.0002;

fn state() -> egui_wgpu::RenderState {
    let setup = egui_kittest::wgpu::default_wgpu_setup();
    let options = egui_wgpu::RendererOptions::PREDICTABLE;
    egui_kittest::wgpu::create_render_state(setup, options)
}

fn painter() -> Painter {
    Painter::new(&state())
}

/// Four moments of every clip, one row each. `change` may spoil the frames.
fn sheet(painter: &Painter, c: &Character, change: impl Fn(&mut Frame)) -> RgbImage {
    let atlas = painter.atlas(c);
    let [low, high] = c.bounds;
    let [low, high] = [low.map(|n| n.min(0.0)), high.map(|n| n.max(0.0))];
    let room = |i: usize| CELL[i] as f32 * 0.66 / (high[i] - low[i]);
    let scale = room(0).min(room(1));
    let middle = (low[0] + high[0]) / 2.0 * scale;
    let view = View {
        scale: [scale; 2],
        shift: [CELL[0] as f32 * 0.47 - middle, CELL[1] as f32 * 0.93],
    };
    let mut order: Vec<usize> = (0..c.clips.len()).collect();
    order.sort_by(|a, b| c.clips[*a].name.cmp(&c.clips[*b].name));
    let mut out = RgbImage::new(CELL[0] * 4, CELL[1] * order.len() as u32);
    let mut canvas = painter.canvas(CELL);
    let paper = [0xe9, 0xee, 0xf2].map(|n| f64::from(n) / 255.0);
    let paper = wgpu::Color {
        r: paper[0],
        g: paper[1],
        b: paper[2],
        a: 1.0,
    };
    for (row, clip) in order.into_iter().enumerate() {
        for column in 0..4 {
            let t = c.clips[clip].length * f64::from(column) / 3.0;
            let mut frame = c.frame(&c.pose(clip, t), None);
            change(&mut frame);
            painter.draw(&frame, &atlas, &mut canvas, view, Some(paper));
            let pixels = painter.read(&canvas);
            for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
                let x = i as u32 % CELL[0] + column * CELL[0];
                let y = i as u32 / CELL[0] + row as u32 * CELL[1];
                out.put_pixel(x, y, Rgb([p[0], p[1], p[2]]));
            }
        }
    }
    out
}

/// The share of strange pixels in the whole sheet, and in its worst picture.
fn difference(a: &RgbImage, b: &RgbImage) -> (f64, f64) {
    assert_eq!(a.dimensions(), b.dimensions());
    let (w, h) = a.dimensions();
    let near = |p: &Rgb<u8>, q: &Rgb<u8>| (0..3).all(|i| p[i].abs_diff(q[i]) <= STRANGE);
    // An edge right between two pixels may fall to either side, and that is no difference.
    let missing = |one: &RgbImage, other: &RgbImage, x: u32, y: u32| {
        let p = one.get_pixel(x, y);
        let around = (y - 1..=y + 1).flat_map(|v| (x - 1..=x + 1).map(move |u| (u, v)));
        !around
            .into_iter()
            .any(|(u, v)| near(p, other.get_pixel(u, v)))
    };
    let mut cells = vec![0u32; (4 * h / CELL[1]) as usize];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            if !near(a.get_pixel(x, y), b.get_pixel(x, y))
                && (missing(a, b, x, y) || missing(b, a, x, y))
            {
                cells[(y / CELL[1] * 4 + x / CELL[0]) as usize] += 1;
            }
        }
    }
    let share = |n: u32, of: u32| f64::from(n) / f64::from(of);
    let worst = cells.iter().copied().max().unwrap_or(0);
    let whole = cells.iter().sum();
    (share(whole, w * h), share(worst, CELL[0] * CELL[1]))
}

fn passes((sheet, cell): (f64, f64)) -> bool {
    sheet <= SHEET_SHARE && cell <= CELL_SHARE
}

/// Only what was measured to be slow is painted in another way: Windows with its processor.
#[test]
fn nothing_changes_with_a_graphics_card() {
    use wgpu::{AdapterInfo, Backend, DeviceType};
    for backend in Backend::ALL {
        for kind in [
            DeviceType::Cpu,
            DeviceType::DiscreteGpu,
            DeviceType::IntegratedGpu,
            DeviceType::VirtualGpu,
            DeviceType::Other,
        ] {
            let slow = backend == Backend::Dx12 && kind == DeviceType::Cpu;
            let card = AdapterInfo::new(kind, backend);
            let hand = ["AuthenticAMD", "GenuineIntel", ""].map(|m| paint::by_hand(&card, m));
            assert_eq!(paint::by_processor(&card), slow, "{backend:?}, {kind:?}");
            assert_eq!(hand, [slow, false, false], "{backend:?}, {kind:?}");
        }
    }
    // egui goes on painting the window.
    let state = state();
    let own = Painter::new(&state).quick.is_some();
    assert!(!own || paint::by_processor(&state.adapter.get_info()));
}

/// The window without a graphics card is the one that egui paints: letters, plain surfaces, a picture made larger, one
/// that begins again and again, and what is cut off.
#[test]
fn the_window_painted_without_the_sampler_is_the_same() {
    use egui::{Color32, ColorImage, Rect, TextureOptions, pos2, vec2};
    const SIZE: [u32; 2] = [600, 400];
    let setup = egui_kittest::wgpu::default_wgpu_setup();
    let state = egui_kittest::wgpu::create_render_state(setup, Default::default());
    let painted = |quick: Option<Quick>| {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(400.0, 800.0 / 3.0),
            )),
            ..Default::default()
        };
        ctx.set_pixels_per_point(1.5);
        let colours = (0..64).map(|i| Color32::from_rgb(i * 4, 255 - i * 3, i % 8 * 30));
        let colours = ColorImage::new([8, 8], colours.collect());
        let [large, again] = [TextureOptions::LINEAR, TextureOptions::NEAREST_REPEAT]
            .map(|how| ctx.load_texture("colours", colours.clone(), how));
        let mut output = egui::FullOutput::default();
        for _ in 0..2 {
            output.append(ctx.run_ui(input.clone(), |ui| {
                ui.painter()
                    .rect_filled(ui.max_rect(), 0.0, Color32::from_gray(40));
                ui.heading("Letters");
                let _ = ui.button("and a button");
                let p = ui.painter();
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                let r = Rect::from_min_size(pos2(150.3, 20.7), vec2(120.0, 90.0));
                p.image(large.id(), r, whole, Color32::WHITE);
                let r = Rect::from_min_size(pos2(20.0, 120.0), vec2(96.0, 64.0));
                let often = Rect::from_min_max(pos2(-1.0, -1.0), pos2(5.0, 3.0));
                p.image(again.id(), r, often, Color32::WHITE);
                let cut = Rect::from_min_size(pos2(200.0, 150.0), vec2(60.0, 40.0));
                let half = Color32::from_rgba_unmultiplied(250, 90, 20, 120);
                p.with_clip_rect(cut).circle_filled(cut.min, 50.0, half);
            }));
        }
        if let Some(quick) = quick {
            quick.take(&ctx, &mut output);
            assert_eq!(output.shapes.len(), 1);
        }
        let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
        let texture = state.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: SIZE[0],
                height: SIZE[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: state.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: SIZE,
            pixels_per_point: 1.5,
        };
        let mut encoder = state.device.create_command_encoder(&Default::default());
        let mut renderer = state.renderer.write();
        for (id, changes) in output.textures_delta.set.drain() {
            for change in changes {
                renderer.update_texture(&state.device, &state.queue, id, &change);
            }
        }
        renderer.update_buffers(&state.device, &state.queue, &mut encoder, &jobs, &screen);
        drop(renderer);
        let view = texture.create_view(&Default::default());
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: Default::default(),
            })],
            ..Default::default()
        });
        let renderer = state.renderer.read();
        renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
        drop(renderer);
        state.queue.submit([encoder.finish()]);
        let asked = paint::Asked::of(&state, &texture);
        let poll = state.device.poll(wgpu::PollType::wait_indefinitely());
        poll.unwrap();
        asked.answer().unwrap()
    };
    let one = painted(None);
    let other = painted(Some(Quick::new(&state)));
    let kinds: std::collections::BTreeSet<_> = one.as_chunks::<4>().0.iter().collect();
    assert!(kinds.len() > 500, "only {} colours", kinds.len());
    let most = one
        .iter()
        .zip(other.iter())
        .map(|(a, b)| a.abs_diff(*b))
        .max();
    assert!(most.unwrap() <= 4, "{most:?}");
}

/// Whoever has no graphics card sees the same.
#[test]
fn colours_read_by_hand_are_the_same() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../godot/characters/kirana.bonekit");
    let c = Character::read(&std::fs::read(file).unwrap()).unwrap();
    let state = state();
    let [one, other] = [false, true].map(|hand| {
        let painter = Painter::reading(&state, hand);
        sheet(&painter, &c, |_| {})
    });
    let most = one.iter().zip(other.iter()).map(|(a, b)| a.abs_diff(*b));
    assert!(most.max().unwrap() <= 4);
}

#[test]
#[ignore = "needs the pictures that tests/pictures.sh lets Godot paint"]
fn paints_every_character_as_godot_does() {
    let folder = PathBuf::from(std::env::var("BONEKIT_PAINTED").expect("see tests/pictures.sh"));
    assert!(folder.as_os_str().is_empty(), "broken on purpose");
    let painter = painter();
    let mut failed = vec![];
    let mut seen = 0;
    for file in std::fs::read_dir(&folder).unwrap() {
        let file = file.unwrap().path();
        let name = file.file_stem().unwrap().to_string_lossy().to_string();
        let Some(id) = name.strip_suffix("-godot") else {
            continue;
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../godot/characters");
        let beside = folder.join(format!("{id}.bonekit"));
        let bytes =
            std::fs::read(beside).or_else(|_| std::fs::read(root.join(format!("{id}.bonekit"))));
        let c = Character::read(&bytes.unwrap()).unwrap();
        let godot = image::open(&file).unwrap().to_rgb8();
        let rust = sheet(&painter, &c, |_| {});
        rust.save(folder.join(format!("{id}-rust.png"))).unwrap();
        let found = difference(&godot, &rust);
        println!(
            "{id}: {} pictures, {:.4}% of all pixels differ ({:.2}% allowed), at most {:.3}% of one picture ({:.1}% allowed)",
            4 * c.clips.len(),
            found.0 * 100.0,
            SHEET_SHARE * 100.0,
            found.1 * 100.0,
            CELL_SHARE * 100.0
        );
        if !passes(found) {
            failed.push(id.to_string());
        }
        seen += 1;
        // The comparison has to notice what is wrong, or its limits mean nothing.
        if id == "kirana" {
            let blind = sheet(&painter, &c, |f| {
                f.batches.retain(|b| b.layer != Layer::Mask(0));
            });
            assert!(!passes(difference(&godot, &blind)), "an eye is gone");
            let low = sheet(&painter, &c, |f| {
                f.vertices.iter_mut().for_each(|v| v.at[1] += 6.0);
            });
            assert!(!passes(difference(&godot, &low)), "6 units too low");
        }
    }
    assert!(seen >= 6, "only {seen} characters in {}", folder.display());
    assert!(failed.is_empty(), "{failed:?} look different in Godot");
}
