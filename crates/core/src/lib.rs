//! Compiles a character, drawn as SVG and described in TOML, into one character file.
//! The character file is described in docs/format.md.

mod clips;
mod data;
mod file;
pub mod gate;
mod hints;
mod mesh;
mod new;
mod problem;
mod recolor;
mod rig;
mod svg;
mod trace;

use std::path::Path;

use problem::{Log, Source};
use toml::de::DeTable;

pub use clips::is_reserved;
pub use mesh::Mesh;
pub use new::{
    Begin, DRAWN, FINISHED, Finished, LOADER, MASCOT, PICTURE, SWITCH, TEMPLATE, make_folder,
    make_from_picture, make_shared,
};
pub use problem::{About, Problem};
pub use recolor::{Recolor, Recolored, recolor};
pub use rig::{BY_ITSELF, PartOnBones};
pub use svg::around::around;
pub use svg::merge::{changes, join, merge};
pub use svg::scene::{Element, Ink, Lines, Scene};
pub use svg::{Count, Finish, edit, points};
pub use trace::{MOST_PIXELS, Pixels, figure, looks_alike, trace};

/// A finished character file and what went into it.
pub struct Character {
    pub bytes: Vec<u8>,
    pub bones: usize,
    pub meshes: usize,
    pub triangles: usize,
    /// The point of the drawing under the character, from which the file counts every place.
    pub origin: [f64; 2],
    /// What each clip does without character.toml saying so: clip, channel, and how the file would write it.
    pub built_in: Vec<[String; 3]>,
    /// What looks like an oversight in the drawing. It can be built all the same.
    pub hints: Vec<Problem>,
    /// What hangs on which bones.
    pub parts: Vec<PartOnBones>,
    /// The line of character.toml where each clip begins that stands in it. Own clips are called "clip.name".
    pub clip_lines: Vec<(String, usize)>,
}

/// Writes beside the target and swaps it in, so a failed write never leaves half a file.
pub fn replace_file(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // A link stays a link, and the file keeps who may read it.
    let target = &target.canonicalize().unwrap_or_else(|_| target.into());
    let mut draft = target.as_os_str().to_owned();
    draft.push(".draft");
    let rights = std::fs::metadata(target).map(|m| m.permissions());
    let result = std::fs::write(&draft, bytes)
        .and_then(|()| rights.map_or(Ok(()), |r| std::fs::set_permissions(&draft, r)))
        .and_then(|()| swap_in(draft.as_ref(), target));
    if result.is_err() {
        let _ = std::fs::remove_file(&draft);
    }
    result
}

/// Windows replaces no file that somebody else reads just now, such as a virus scanner, a program that copies files to
/// another computer, or an agent. They are done in a moment, so it is tried for half a second.
fn swap_in(draft: &Path, target: &Path) -> std::io::Result<()> {
    // ERROR_ACCESS_DENIED and ERROR_SHARING_VIOLATION
    let held = |e: &std::io::Error| cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32));
    for _ in 0..25 {
        match std::fs::rename(draft, target) {
            Err(e) if held(&e) => std::thread::sleep(std::time::Duration::from_millis(20)),
            done => return done,
        }
    }
    std::fs::rename(draft, target)
}

/// Compiles the folder of one character. The folder's name becomes the character's name.
pub fn compile_folder(folder: &Path) -> Result<Character, Vec<Problem>> {
    let missing = |path: &Path, text: String| Problem {
        file: path.display().to_string(),
        line: None,
        text,
        about: None,
    };
    let whole = folder
        .canonicalize()
        .map_err(|e| vec![missing(folder, e.to_string())])?;
    let name = whole.file_name().unwrap_or_default().to_string_lossy();
    let mut problems = vec![];
    let [data, drawing] = ["character.toml", "drawing.svg"].map(|file| {
        let path = folder.join(file);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            let alone = file == "character.toml"
                && e.kind() == std::io::ErrorKind::NotFound
                && folder.join("drawing.svg").is_file();
            problems.push(match alone {
                true => missing(folder, "this is just a drawing. There is nothing to build until a character.toml says what moves".into()),
                false => missing(&path, format!("cannot be read: {e}")),
            });
            String::new()
        });
        (path.display().to_string(), text)
    });
    if !problems.is_empty() {
        return Err(problems);
    }
    let source = |(name, text)| Source { name, text };
    compile(
        &name,
        source((&data.0, &data.1)),
        source((&drawing.0, &drawing.1)),
    )
}

/// The source of every group and shape in a drawing that can be a part, with everything it refers to, such as a gradient.
/// Two drawings can be compared by it. None if the text cannot be read.
pub fn drawings(drawing: &str) -> Option<std::collections::HashMap<String, String>> {
    svg::sources(drawing)
}

/// How much is drawn in the whole drawing, and in each of these groups. None if the text cannot be read.
pub fn count(drawing: &str, groups: &[&str]) -> Option<(Count, Vec<Count>)> {
    svg::count(drawing, groups)
}

/// Whether a drawing has gradients, or outlines of its own beside those of `data-line`. None if the text cannot be read.
pub fn finish(drawing: &str) -> Option<Finish> {
    svg::finish(drawing)
}

/// Compiles a character from the text of its two files, which need not be saved yet.
pub fn compile_text(name: &str, data: &str, drawing: &str) -> Result<Character, Vec<Problem>> {
    let source = |name, text| Source { name, text };
    compile(
        name,
        source("character.toml", data),
        source("drawing.svg", drawing),
    )
}

fn compile(name: &str, data: Source, drawing: Source) -> Result<Character, Vec<Problem>> {
    let mut log = Log::default();
    let table = DeTable::parse(data.text).map_err(|e| {
        let at = data.at(e.span().map_or(0, |s| s.start));
        log.add(at, format!("{}{}", e.message(), unquoted(at)));
    });
    let doc = svg::parse(drawing.text).map_err(|e| {
        log.push(Problem {
            file: drawing.name.into(),
            line: Some(e.line),
            text: e.to_string(),
            about: None,
        });
    });
    let (Ok(table), Ok(doc)) = (table, doc) else {
        return Err(log.0);
    };
    let built = rig::build(table.get_ref(), data, &doc, drawing, &mut log);
    match built {
        Some(built) if log.0.is_empty() => Ok(Character {
            bytes: file::write(name, &built),
            bones: built.bones.len(),
            meshes: built.skins.len(),
            triangles: built.skins.iter().map(|s| s.mesh.triangles.len()).sum(),
            origin: built.character.origin,
            built_in: built.built_in,
            hints: built.hints,
            parts: built.parts,
            clip_lines: built.clip_lines,
        }),
        _ => Err(log.0),
    }
}

/// `hips.pos = [0, 4]` without quotes opens a table, which TOML then finds twice or in the way of `hips`.
fn unquoted(at: problem::At) -> String {
    let line = at.line().and_then(|n| at.source.text.lines().nth(n - 1));
    let name = line
        .and_then(|l| l.split_once('='))
        .map(|(name, _)| name.trim());
    let dotted = name.filter(|name| {
        let end = name.rsplit_once('.').map(|(_, end)| end);
        !name.contains('"') && end.is_some_and(|end| clips::AFTER_DOT.contains(&end))
    });
    dotted.map_or(String::new(), |name| {
        format!(". A name with a dot needs quotes: \"{name}\" = ...")
    })
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    /// What every reader of the format relies on, checked without Godot. See docs/format.md.
    #[test]
    fn a_finished_file_keeps_the_rules_of_its_format() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../characters/_template");
        let bytes = compile_folder(&folder).map_err(|p| p[0].to_string());
        let bytes = bytes.unwrap_or_else(|p| panic!("{p}")).bytes;
        let number = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert_eq!((&bytes[..8], number(8)), (&b"BONEKIT\0"[..], 1));
        let length = number(12) as usize;
        assert_eq!(length % 4, 0);
        let head: Value = serde_json::from_slice(&bytes[16..16 + length]).unwrap();
        let start = 16 + length;
        let slice = |v: &Value, size: usize| -> Vec<[u8; 4]> {
            let [first, count] = [0, 1].map(|i| v[i].as_u64().unwrap() as usize);
            assert_eq!(first % 4, 0);
            let part = &bytes[start + first..start + first + count * size];
            let word = |c: &[u8]| std::array::from_fn(|i| c.get(i).copied().unwrap_or(0));
            part.chunks(size).map(word).collect()
        };
        let floats = |v: &Value| -> Vec<f32> {
            let words = slice(v, 4);
            words.into_iter().map(f32::from_le_bytes).collect()
        };
        for skin in head["skins"].as_array().unwrap() {
            let points = floats(&skin["positions"]).len() / 2;
            assert_eq!(floats(&skin["uvs"]).len(), 2 * points);
            assert_eq!(slice(&skin["solid"], 1).len(), points);
            let corners = slice(&skin["triangles"], 4);
            let inside = |c: &[u8; 4]| (u32::from_le_bytes(*c) as usize) < points;
            assert!(corners.len().is_multiple_of(3) && corners.iter().all(inside));
            let mut sums = vec![0.0; points];
            for w in skin["weights"].as_array().unwrap() {
                let first = w["first"].as_u64().unwrap() as usize;
                for (i, x) in floats(&w["values"]).iter().enumerate() {
                    sums[first + i] += x;
                }
            }
            assert!(sums.iter().all(|s| (s - 1.0).abs() < 1e-5));
        }
        let mut known = vec![];
        for bone in head["bones"].as_array().unwrap() {
            assert!(bone["parent"].is_null() || known.contains(&&bone["parent"]));
            known.push(&bone["name"]);
        }
        for track in head["clips"][0]["tracks"].as_array().unwrap() {
            let times = floats(&track["times"]);
            assert!(times.is_sorted());
            assert_eq!(floats(&track["values"]).len() % times.len(), 0);
        }
    }

    /// Writing down what is built in must change nothing, or an editor could not start from it.
    #[test]
    fn built_in_movements_can_be_written_into_the_file() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../characters");
        for id in ["_template", "oren", "jalak"] {
            let read = |file| std::fs::read_to_string(root.join(id).join(file)).unwrap();
            let (data, drawing) = (read("character.toml"), read("drawing.svg"));
            let first = compile_text(id, &data, &drawing).ok().unwrap();
            let clips = ["idle", "walk", "run", "rise", "land", "attack", "defeated"];
            let mut text = data.clone();
            for clip in clips {
                let lines = first.built_in.iter().filter(|b| b[0] == clip);
                let lines: String = lines
                    .map(|[_, channel, value]| format!("\"{channel}\" = {value}\n"))
                    .collect();
                let head = format!("\n[{clip}]\n");
                match text.contains(&head) {
                    true => text = text.replace(&head, &format!("{head}{lines}")),
                    false => text += &format!("{head}{lines}"),
                }
            }
            let again = compile_text(id, &text, &drawing).map_err(|p| p[0].to_string());
            let again = again.unwrap_or_else(|p| panic!("{id}: {p}"));
            assert!(again.built_in.len() < first.built_in.len());
            let numbers = |c: &Character| tracks(&c.bytes);
            let (a, b) = (numbers(&first), numbers(&again));
            assert_eq!(a.len(), b.len());
            for ((name, old), (_, new)) in a.iter().zip(&b) {
                let off = old.iter().zip(new).map(|(x, y)| (x - y).abs());
                // Distances are written with one digit, and a wave adds up several.
                assert!(
                    old.len() == new.len() && off.fold(0.0, f32::max) < 0.16,
                    "{id} {name}"
                );
            }
        }
    }

    /// Clip and channel of every track, sorted, with its values.
    fn tracks(bytes: &[u8]) -> Vec<(String, Vec<f32>)> {
        let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let head: Value = serde_json::from_slice(&bytes[16..16 + length]).unwrap();
        let mut out = vec![];
        for clip in head["clips"].as_array().unwrap() {
            for track in clip["tracks"].as_array().unwrap() {
                let [first, count] = [0, 1].map(|i| track["values"][i].as_u64().unwrap() as usize);
                let part = &bytes[16 + length + first..][..4 * count];
                let words = part
                    .chunks(4)
                    .map(|w| f32::from_le_bytes(w.try_into().unwrap()));
                let name = format!("{} {}", clip["name"], track["channel"]);
                out.push((name, words.collect()));
            }
        }
        out.sort_by(|a: &(String, _), b| a.0.cmp(&b.0));
        out
    }

    #[test]
    fn mistakes_in_both_files_are_reported_together() {
        let name = |name, text| Source { name, text };
        let found = compile(
            "x",
            name("a.toml", "a = [\n1,,"),
            name("a.svg", "<svg>\n<g></svg>"),
        );
        let found = found.err().unwrap();
        let places: Vec<_> = found.iter().map(|p| (&p.file[..], p.line)).collect();
        assert_eq!(places, [("a.toml", Some(2)), ("a.svg", Some(2))]);
    }

    /// Reads as most programs on Windows do: nobody can replace the file meanwhile.
    fn read_alone(file: &Path) -> std::fs::File {
        let mut open = std::fs::OpenOptions::new();
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut open, 1 | 2);
        open.read(true).open(file).unwrap()
    }

    #[test]
    fn a_file_that_is_read_just_now_is_replaced_all_the_same() {
        let folder = std::env::temp_dir().join(format!("bonekit-replace-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("drawing.svg");
        replace_file(&file, b"before").unwrap();
        let reader = read_alone(&file);
        let reads = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(120));
            drop(reader);
        });
        replace_file(&file, b"after").unwrap();
        reads.join().unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"after");
        // Who never lets go of it is no reason to wait forever, and the file stays whole.
        let reader = read_alone(&file);
        let done = replace_file(&file, b"later");
        assert_eq!(done.is_err(), cfg!(windows));
        drop(reader);
        let left = if cfg!(windows) { "after" } else { "later" };
        assert_eq!(std::fs::read(&file).unwrap(), left.as_bytes());
        // Nothing lies beside it.
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir(&folder).unwrap();
    }
}
