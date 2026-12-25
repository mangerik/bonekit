//! Compares the pictures of every clip with those that Godot paints. tests/pictures.sh makes these and starts this.

use std::path::{Path, PathBuf};

use bonekit_editor::paint::{Painter, View};
use bonekit_play::{Character, Frame, Layer};
use eframe::{egui_wgpu, wgpu};
use image::{Rgb, RgbImage};

/// As in tests/pictures.gd.
const CELL: [u32; 2] = [540, 460];
/// The rule and its limits are explained in tests/README.md.
const STRANGE: u8 = 48;
const CELL_SHARE: f64 = 0.001;
const SHEET_SHARE: f64 = 0.0002;

fn painter() -> Painter {
    let setup = egui_kittest::wgpu::default_wgpu_setup();
    let options = egui_wgpu::RendererOptions::PREDICTABLE;
    Painter::new(&egui_kittest::wgpu::create_render_state(setup, options))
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

#[test]
#[ignore = "needs the pictures that tests/pictures.sh lets Godot paint"]
fn paints_every_character_as_godot_does() {
    let folder = PathBuf::from(std::env::var("BONEKIT_PAINTED").expect("see tests/pictures.sh"));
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
        let bytes = std::fs::read(root.join(format!("{id}.bonekit"))).unwrap();
        let c = Character::read(&bytes).unwrap();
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
