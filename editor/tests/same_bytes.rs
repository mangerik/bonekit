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

/// The sums are written by `the_templates_keep_their_bytes` in crates/cli/tests/cli.rs.
#[test]
fn compiles_the_same_templates_as_the_program() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let kept = std::fs::read_to_string(root.join("tests/bytes.txt")).unwrap();
    assert_eq!(kept.lines().count(), 3);
    for line in kept.lines() {
        let (name, sum) = line.rsplit_once(' ').unwrap();
        let id = name.split(' ').next().unwrap();
        let [data, mut drawing] = ["character.toml", "drawing.svg"].map(|f| {
            let text = std::fs::read_to_string(root.join("characters").join(id).join(f));
            text.unwrap().replace("\r\n", "\n")
        });
        if name.ends_with(" turned") {
            drawing = drawing.replace("<path ", "<path transform=\"rotate(120 300 400)\" ");
        }
        let built = bonekit_core::compile_text(id, &data, &drawing);
        let step = |sum: u64, byte: &u8| (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        let bytes = built.ok().unwrap().bytes;
        let own = bytes.iter().fold(0xcbf2_9ce4_8422_2325, step);
        assert_eq!(format!("{own:016x}"), sum, "{name}");
    }
}
