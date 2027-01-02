//! `bonekit look` and `bonekit check` for a drawing on its own: a folder with drawing.svg and no character.toml. It is
//! read as the editor reads it, so what cannot be shown is left out and named, and the rest is painted all the same.

use std::fmt::Write;
use std::path::Path;

use bonekit_core::{About, Problem, Scene};
use kurbo::Rect;

use crate::look::{Order, PAPER, Seen, encode, frame};
use bonekit_hints::paint::{Canvas, View};

/// Says at every place what such a folder is.
pub const ALONE: &str = "just a drawing: nothing moves yet, because there is no character.toml";

pub fn is_alone(folder: &Path) -> bool {
    folder.join("drawing.svg").is_file() && !folder.join("character.toml").exists()
}

pub struct Read {
    scene: Scene,
    /// What cannot be shown, each with its line.
    pub hints: Vec<Problem>,
}

/// The shapes of the drawing in this folder, whatever else lies there.
pub fn read(folder: &Path) -> Result<Read, Box<Problem>> {
    let file = folder.join("drawing.svg").display().to_string();
    let problem = |line, text, about| Problem {
        file: file.clone(),
        line,
        text,
        about,
    };
    let text = std::fs::read_to_string(&file)
        .map_err(|e| Box::new(problem(None, format!("cannot be read: {e}"), None)))?;
    let scene = Scene::read(&text, None).map_err(|why| Box::new(problem(None, why, None)))?;
    let odd = scene.elements.iter().filter_map(|e| {
        let line = text[..e.range.start].matches('\n').count() + 1;
        let about = About {
            code: "not-shown",
            clip: None,
            part: e.id.iter().cloned().collect(),
        };
        let why = format!("not shown as it is written: {}", e.why.as_ref()?);
        Some(problem(Some(line), why, Some(about)))
    });
    let hints = odd.chain(bonekit_hints::undrawn(folder, &text)).collect();
    Ok(Read { scene, hints })
}

/// What a person sees of it.
fn seen(scene: &Scene) -> impl Iterator<Item = usize> {
    (0..scene.elements.len()).filter(|i| !scene.is(*i, |e| e.hidden))
}

fn around(scene: &Scene, which: impl Iterator<Item = usize>) -> Option<Rect> {
    // Without the rim, on which the colour fades out.
    let points = which.flat_map(|i| {
        let mesh = &scene.elements[i].mesh;
        let all = mesh.points.iter().zip(&mesh.solid);
        all.filter(|p| *p.1).map(|p| p.0)
    });
    let boxes = points.map(|p| Rect::new(p[0], p[1], p[0], p[1]));
    boxes.reduce(|a, b| a.union(b))
}

fn numbers(r: Rect) -> String {
    let [x0, x1, y0, y1] = [r.x0, r.x1, r.y0, r.y1].map(f64::round);
    format!("x {x0} to {x1}, y {y0} to {y1}")
}

/// The whole drawing, or one part of it large, also of a character, whose parts then lie as the file has them.
pub fn look(order: &Order, read: &Read) -> Result<Seen, String> {
    let scene = &read.scene;
    let whole = around(scene, seen(scene));
    let (title, view) = match order.part {
        None => ("the drawing".into(), scene.frame.or(whole)),
        Some(name) => {
            let mut all = scene.elements.iter().skip(1);
            let one = all.position(|e| e.id.as_deref() == Some(name) || e.name == name);
            let one = one.ok_or_else(|| format!("there is no id \"{name}\" in drawing.svg"))? + 1;
            let covers = around(
                scene,
                scene.whole(one).filter(|i| !scene.is(*i, |e| e.hidden)),
            );
            let covers = covers.ok_or_else(|| format!("nothing can be seen of \"{name}\""))?;
            // Enough around it to see how it sits.
            let more = 0.2 * covers.width().max(covers.height());
            (format!("\"{name}\""), Some(covers.inflate(more, more)))
        }
    };
    let mut words = String::new();
    if order.part.is_none() {
        let _ = writeln!(words, "{ALONE}");
    }
    let _ = match (view, whole) {
        (Some(view), Some(whole)) => writeln!(
            words,
            "{title}, seen from {}. All that is drawn covers {}",
            numbers(view),
            numbers(whole)
        ),
        _ => writeln!(words, "an empty canvas: nothing is drawn on it yet"),
    };
    let view = view.filter(|v| v.width() > 0.0 && v.height() > 0.0);
    let view = view.unwrap_or(Rect::new(0.0, 0.0, 100.0, 100.0));
    let png = order.out.map(|_| encode(&painted(scene, view, order.size)));
    for hint in &read.hints {
        let _ = writeln!(words, "hint: {hint}");
    }
    Ok(Seen {
        words,
        asked: None,
        png,
    })
}

fn painted(scene: &Scene, seen_from: Rect, size: usize) -> Canvas {
    const EDGE: f64 = 0.02;
    let scale = size as f64 * (1.0 - 2.0 * EDGE) / seen_from.width().max(seen_from.height());
    let middle = seen_from.center().to_vec2() * scale;
    let half = size as f64 / 2.0;
    let view = View {
        scale: [scale as f32; 2],
        shift: [(half - middle.x) as f32, (half - middle.y) as f32],
    };
    let mut out = Canvas::new([size; 2], PAPER);
    if let Some(f) = scene.frame {
        frame(&mut out, view, [f.x0, f.y0, f.width(), f.height()]);
    }
    for i in seen(scene) {
        out.mesh(&scene.elements[i].mesh, &scene.atlas, view);
    }
    out
}
