//! `bonekit move`: ready-made movements in a folder.
#![allow(clippy::disallowed_types)]

#[path = "../../../tests/own.rs"]
mod own;

use std::fs;
use std::path::Path;
use std::process::Command;

fn run(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_bonekit"))
        .args(args)
        .output()
        .unwrap();
    let said = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
    (out.status.success(), said)
}

#[test]
fn a_movement_is_listed_written_and_never_over_another() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("move-pip");
    let _ = own::remove(&folder);
    let pip = folder.to_str().unwrap();
    assert!(run(&["new", pip, "--mascot"]).0);
    let file = folder.join("character.toml");
    let before = fs::read_to_string(&file).unwrap();

    let (ok, said) = run(&["move", pip]);
    assert!(ok && said.contains("  sad "), "{said}");
    assert!(
        said.contains("with either arm") && said.contains("already: idle"),
        "{said}"
    );
    for (args, why) in [
        (&["hop"][..], "there is no movement \"hop\""),
        (
            &["wave", "--size", "huge"],
            "size is small or normal or big, not \"huge\"",
        ),
        (&["nod", "--arm", "left"], "nod has no left and right"),
        (&["wave", "--arm"], "--arm needs a value"),
        (&["wave", "nod"], "move does not know \"nod\""),
    ] {
        let (ok, said) = run(&[&["move", pip], args].concat());
        assert!(!ok && said.contains(why), "{said}");
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), before);

    // It has a wave of its own.
    let (ok, said) = run(&["move", pip, "wave", "--arm", "left", "--speed", "calm"]);
    assert!(ok && said.contains("wrote [clip.wave_2]"), "{said}");
    let (ok, said) = run(&["move", pip, "sad"]);
    assert!(ok && said.contains("--clip sad"), "{said}");
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .starts_with(before.trim_end())
    );
    let (ok, said) = run(&["check", pip]);
    assert!(ok, "{said}");
    let _ = own::remove(&folder);
}

#[test]
fn a_component_hears_what_is_not_for_it() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("move-bell");
    let _ = own::remove(&folder);
    let bell = folder.to_str().unwrap();
    assert!(run(&["new", bell, "--from", "bell"]).0);
    let (ok, said) = run(&["move", bell, "sad"]);
    assert!(
        !ok && said.contains("is for somebody, not for a component"),
        "{said}"
    );
    assert!(run(&["move", bell, "wobble"]).0);
    let _ = own::remove(&folder);
}

#[test]
fn a_laugh_is_drawn_once_and_said_so() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("move-laugh");
    let _ = own::remove(&folder);
    let pip = folder.to_str().unwrap();
    assert!(run(&["new", pip, "--mascot"]).0);
    let drawing = || fs::read_to_string(folder.join("drawing.svg")).unwrap();
    let before = drawing();
    let (ok, said) = run(&["move", pip, "laugh"]);
    assert!(ok && said.contains("drawn into drawing.svg"), "{said}");
    let once = drawing();
    assert!(once.contains("id=\"mouth_laugh\"") && once.len() > before.len());
    let (ok, said) = run(&["move", pip, "laugh", "--speed", "quick"]);
    assert!(ok && said.contains("wrote [clip.laugh_2]"), "{said}");
    assert!(!said.contains("drawn into drawing.svg"), "{said}");
    assert_eq!(drawing(), once);
    let (ok, said) = run(&["check", pip]);
    assert!(ok, "{said}");
    let _ = own::remove(&folder);
}
