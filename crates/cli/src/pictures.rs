//! Compares what `bonekit look` paints with what Godot paints: every clip of every character at four moments.
//! tests/pictures.sh lets Godot paint and starts this. The rule and its limits are explained in tests/README.md.

use std::path::{Path, PathBuf};

use bonekit_play::{Character, Frame, Layer};

use crate::look::{PAPER, encode};
use bonekit_hints::paint::{Canvas, View};

/// As in tests/pictures.gd.
const CELL: [usize; 2] = [540, 460];
const STRANGE: u8 = 48;
const CELL_SHARE: f64 = 0.001;
const SHEET_SHARE: f64 = 0.0002;
/// Faint seams are not strange enough for the rule, but they lower this.
const LEAST_DECIBELS: f64 = 45.0;

/// Four moments of every clip, one row each. `change` may spoil the frames.
fn sheet(c: &Character, change: impl Fn(&mut Frame)) -> Canvas {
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
    let mut out = Canvas::new([CELL[0] * 4, CELL[1] * order.len()], PAPER);
    for (row, clip) in order.into_iter().enumerate() {
        for column in 0..4 {
            let t = c.clips[clip].length * column as f64 / 3.0;
            let mut frame = c.frame(&c.pose(clip, t), None);
            change(&mut frame);
            let mut one = Canvas::new(CELL, PAPER);
            one.draw(c, &frame, view);
            out.put(&one, [column * CELL[0], row * CELL[1]]);
        }
    }
    out
}

struct Difference {
    /// The share of strange pixels in the whole sheet, and in its worst picture.
    sheet: f64,
    cell: f64,
    /// How close all pixels are on average (PSNR).
    decibels: f64,
}

impl Difference {
    fn passes(&self) -> bool {
        self.sheet <= SHEET_SHARE && self.cell <= CELL_SHARE && self.decibels >= LEAST_DECIBELS
    }
}

fn difference(a: &Canvas, b: &Canvas) -> Difference {
    assert_eq!(a.size, b.size);
    let [w, h] = a.size;
    let near = |p: &[u8; 4], q: &[u8; 4]| (0..3).all(|i| p[i].abs_diff(q[i]) <= STRANGE);
    // An edge right between two pixels may fall to either side, and that is no difference.
    let missing = |one: &Canvas, other: &Canvas, x: usize, y: usize| {
        let p = &one.pixels[y * w + x];
        !(y - 1..=y + 1).any(|v| (x - 1..=x + 1).any(|u| near(p, &other.pixels[v * w + u])))
    };
    let mut cells = vec![0u32; 4 * h / CELL[1]];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            if !near(&a.pixels[y * w + x], &b.pixels[y * w + x])
                && (missing(a, b, x, y) || missing(b, a, x, y))
            {
                cells[y / CELL[1] * 4 + x / CELL[0]] += 1;
            }
        }
    }
    let pairs = a.pixels.iter().zip(&b.pixels);
    let off = pairs.flat_map(|(p, q)| [0, 1, 2].map(|i| u64::from(p[i].abs_diff(q[i])).pow(2)));
    let average = off.sum::<u64>() as f64 / (3 * w * h) as f64;
    let share = |n: u32, of: usize| f64::from(n) / of as f64;
    Difference {
        sheet: share(cells.iter().sum(), w * h),
        cell: share(cells.iter().copied().max().unwrap(), CELL[0] * CELL[1]),
        decibels: 10.0 * libm::log10(255.0 * 255.0 / average),
    }
}

fn read(path: &Path) -> Canvas {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    Canvas {
        size: [info.width as usize, info.height as usize],
        pixels: bytes.as_chunks::<4>().0.to_vec(),
    }
}

#[test]
#[ignore = "needs the pictures that tests/pictures.sh lets Godot paint"]
fn paints_every_character_as_godot_does() {
    let folder = PathBuf::from(std::env::var("BONEKIT_PAINTED").expect("see tests/pictures.sh"));
    let mut failed = vec![];
    let mut seen = 0;
    for file in std::fs::read_dir(&folder).unwrap() {
        let file = file.unwrap().path();
        let name = file.file_stem().unwrap().to_string_lossy().to_string();
        let Some(id) = name.strip_suffix("-godot") else {
            continue;
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/characters");
        let beside = folder.join(format!("{id}.bonekit"));
        let bytes =
            std::fs::read(beside).or_else(|_| std::fs::read(root.join(format!("{id}.bonekit"))));
        let c = Character::read(&bytes.unwrap()).unwrap();
        let godot = read(&file);
        let ours = sheet(&c, |_| {});
        std::fs::write(folder.join(format!("{id}-look.png")), encode(&ours)).unwrap();
        let found = difference(&godot, &ours);
        println!(
            "{id}: {} pictures, {:.4}% of all pixels differ ({:.2}% allowed), at most {:.3}% of one picture ({:.1}% allowed), {:.1} dB ({LEAST_DECIBELS} at least)",
            4 * c.clips.len(),
            found.sheet * 100.0,
            SHEET_SHARE * 100.0,
            found.cell * 100.0,
            CELL_SHARE * 100.0,
            found.decibels
        );
        if !found.passes() {
            failed.push(id.to_string());
        }
        seen += 1;
        // The comparison has to notice what is wrong, or its limits mean nothing.
        if id == "kirana" {
            let blind = sheet(&c, |f| f.batches.retain(|b| b.layer != Layer::Mask(0)));
            assert!(!difference(&godot, &blind).passes(), "an eye is gone");
            let low = sheet(&c, |f| f.vertices.iter_mut().for_each(|v| v.at[1] += 6.0));
            assert!(!difference(&godot, &low).passes(), "6 units too low");
        }
    }
    assert!(seen >= 6, "only {seen} characters in {}", folder.display());
    assert!(failed.is_empty(), "{failed:?} look different in Godot");
}
