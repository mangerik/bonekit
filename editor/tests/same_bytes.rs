//! What the editor compiles has the same bytes as what `bonekit` builds, although another library in here switches kurbo
//! to the sine and cosine of the operating system. The editor may write character files only as long as this holds.

use std::path::Path;

#[test]
fn compiles_the_same_bytes_as_the_program() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut seen = 0;
    for file in std::fs::read_dir(root.join("godot/characters")).unwrap() {
        let file = file.unwrap().path();
        if file.extension().is_none_or(|e| e != "bonekit") {
            continue;
        }
        let id = file.file_stem().unwrap().to_string_lossy().to_string();
        let folder = root.join("characters").join(&id);
        let [data, drawing] = ["character.toml", "drawing.svg"]
            .map(|f| std::fs::read_to_string(folder.join(f)).unwrap());
        let Ok(built) = bonekit_core::compile_text(&id, &data, &drawing) else {
            panic!("{id} does not build");
        };
        let same = built.bytes == std::fs::read(&file).unwrap();
        assert!(
            same,
            "{id} has other bytes than godot/characters/{id}.bonekit"
        );
        seen += 1;
    }
    assert!(seen >= 6);
}
