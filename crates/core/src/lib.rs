//! Compiles a character, drawn as SVG and described in TOML, into one character file.
//! The character file is described in docs/format.md.

mod clips;
mod data;
mod file;
mod mesh;
mod problem;
mod rig;
mod svg;

use std::path::Path;

use problem::{Log, Source};
use toml::de::DeTable;

pub use problem::Problem;

/// A finished character file and what went into it.
pub struct Character {
    pub bytes: Vec<u8>,
    pub bones: usize,
    pub meshes: usize,
    pub triangles: usize,
}

/// Compiles the folder of one character. The folder's name becomes the character's name.
pub fn compile_folder(folder: &Path) -> Result<Character, Vec<Problem>> {
    let missing = |path: &Path, text: String| Problem {
        file: path.display().to_string(),
        line: None,
        text,
    };
    let whole = folder
        .canonicalize()
        .map_err(|e| vec![missing(folder, e.to_string())])?;
    let name = whole.file_name().unwrap_or_default().to_string_lossy();
    let mut problems = vec![];
    let [data, drawing] = ["character.toml", "drawing.svg"].map(|file| {
        let path = folder.join(file);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            problems.push(missing(&path, format!("cannot be read: {e}")));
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

fn compile(name: &str, data: Source, drawing: Source) -> Result<Character, Vec<Problem>> {
    let mut log = Log::default();
    let table = DeTable::parse(data.text)
        .map_err(|e| log.add(data.at(e.span().map_or(0, |s| s.start)), e.message()));
    let doc = roxmltree::Document::parse(drawing.text).map_err(|e| {
        log.0.push(Problem {
            file: drawing.name.into(),
            line: Some(e.pos().row as usize),
            text: e.to_string(),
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
        }),
        _ => Err(log.0),
    }
}
