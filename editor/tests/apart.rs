//! A stranger's piece is built by a second process of the editor. This runs on every system, without a window.

use std::path::Path;

use bonekit_core::gate;
use bonekit_editor::apart::{self, No};

#[test]
fn a_piece_comes_back_as_the_gate_lets_it_through() {
    let editor = Path::new(env!("CARGO_BIN_EXE_bonekit-editor"));
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters/_switch");
    let read = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap();
    let (drawing, data) = (read("drawing.svg"), read("character.toml"));
    let Ok((piece, bytes)) = apart::build(editor, &drawing, Some(&data), || true) else {
        panic!("it was not built");
    };
    assert_eq!(piece, gate::clean(&drawing, Some(&data)).unwrap());
    assert_eq!(bytes, piece.build("piece").unwrap().bytes);
    let bad = "<svg xmlns='http://www.w3.org/2000/svg'><script>1</script></svg>";
    assert!(matches!(
        apart::build(editor, bad, None, || true),
        Err(No::NotTaken)
    ));
    let nobody = folder.join("no-such-program");
    assert!(matches!(
        apart::build(&nobody, &drawing, None, || true),
        Err(No::NotTaken)
    ));
    // Somebody has gone on to other pieces while this one stood in the queue.
    assert!(apart::build(editor, &drawing, Some(&data), || false).is_err());
}
