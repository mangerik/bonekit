//! `bonekit gate`, as a server calls it.
#![allow(clippy::disallowed_types)]

#[path = "../../../tests/own.rs"]
mod own;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

const CIRCLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><!-- a note --><circle cx="50" cy="50" r="40" fill="COLOR"/></svg>"##;

fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("gate")
        .join(name);
    let _ = own::remove(&folder);
    fs::create_dir_all(folder.join("in")).unwrap();
    folder
}

/// How it ended, and its answer.
fn gate(folder: &Path, more: &[&str]) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_bonekit"))
        .args(["gate", "in", "out", "--json"])
        .args(more)
        .current_dir(folder)
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let said = serde_json::from_str(&text).unwrap_or(Value::Null);
    (out.status.code().unwrap(), said)
}

fn ours(folder: &Path, id: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(id);
    for file in ["drawing.svg", "character.toml"] {
        fs::copy(root.join(file), folder.join("in").join(file)).unwrap();
    }
}

fn names(folder: &Path) -> Vec<String> {
    let all = fs::read_dir(folder).unwrap();
    let all = all.map(|f| f.unwrap().file_name().into_string().unwrap());
    let mut all: Vec<_> = all.collect();
    all.sort();
    all
}

fn png(file: &Path) -> (u32, u32, Vec<u8>) {
    let file = std::io::BufReader::new(fs::File::open(file).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    (info.width, info.height, pixels)
}

#[test]
fn a_piece_that_passes_comes_out_whole() {
    let folder = scratch("passes");
    ours(&folder, "components/heart");
    let credit = json!({"name": "My Heart!", "by": "Ann <b>", "link": null, "licence": "CC-BY-4.0", "id": "k3m9q2x7ab", "made_from": null});
    fs::write(folder.join("credit.json"), credit.to_string()).unwrap();
    let (code, said) = gate(&folder, &["--credit", "credit.json"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(said["ok"], true);
    assert_eq!(said["kind"], "ui");
    assert_eq!(said["slug"], "my-heart");
    assert_eq!(said["frame"], json!([104.0, 104.0]));
    assert_eq!(
        said["moves"],
        json!([{"do": "state", "name": "on", "seconds": 1.1}])
    );
    let out = folder.join("out");
    assert_eq!(
        names(&out),
        [
            "character.toml",
            "drawing.svg",
            "piece.bonekit",
            "still.png"
        ]
    );
    let drawing = fs::read_to_string(out.join("drawing.svg")).unwrap();
    assert!(drawing.contains("<cc:attributionName>Ann &lt;b&gt;</cc:attributionName>"));
    let bytes = fs::metadata(out.join("piece.bonekit")).unwrap().len();
    assert_eq!(said["bytes"], bytes);
    let (w, h, pixels) = png(&out.join("still.png"));
    assert_eq!((w, h), (640, 640));
    // Clear beside the heart, and its own pure colour on it.
    assert_eq!(pixels[..4], [0; 4]);
    assert!(pixels.as_chunks::<4>().0.contains(&[0xe8, 0x35, 0x6d, 255]));
}

#[test]
fn a_character_of_a_game_can_strike_and_jump() {
    let folder = scratch("game");
    ours(&folder, "characters/_template");
    let (code, said) = gate(&folder, &[]);
    assert_eq!((code, &said["kind"]), (0, &json!("game")));
    assert_eq!(said["moves"], json!([{"do": "attack"}, {"do": "jump"}]));
    let built = fs::read(folder.join("out/piece.bonekit")).unwrap();
    let c = bonekit_play::Character::read(&built).unwrap();
    let rest = named(&said["unlisted"]);
    let clips: Vec<_> = c.clips.iter().filter(|c| c.name != "idle").collect();
    assert!(clips.len() > 10 && rest.len() == clips.len());
    for clip in clips {
        assert!(rest.iter().any(|(_, name)| *name == clip.name), "{rest:?}");
    }
    assert!(rest.contains(&("loop".into(), "walk".into())));
}

fn named(moves: &Value) -> Vec<(String, String)> {
    let word = |m: &Value, w: &str| m[w].as_str().unwrap_or_default().to_string();
    let all = moves.as_array().unwrap().iter();
    all.map(|m| (word(m, "do"), word(m, "name"))).collect()
}

/// A picture could hide in a movement that nobody is shown before the yes.
#[test]
fn every_movement_is_named() {
    let folder = scratch("every");
    ours(&folder, "characters/_switch");
    let file = folder.join("in/character.toml");
    let mut data = fs::read_to_string(&file).unwrap();
    for state in ["hover", "focus", "press"] {
        if !data.contains(&format!("[state.{state}]")) {
            data += &format!("\n[state.{state}]\nlength = 0.25\n");
        }
    }
    for i in 1..=14 {
        data += &format!("\n[clip.more{i}]\nlength = 0.5\n");
    }
    fs::write(&file, &data).unwrap();
    let (code, said) = gate(&folder, &[]);
    assert_eq!(code, 0, "{said}");
    let (moves, rest) = (named(&said["moves"]), named(&said["unlisted"]));
    assert_eq!(moves.len(), 12);
    for state in ["hover", "focus", "press", "on"] {
        assert!(rest.contains(&("state".into(), state.into())), "{rest:?}");
    }
    let all: Vec<_> = moves.iter().chain(&rest).collect();
    for i in 1..=14 {
        let is = |m: &&&(String, String)| m.1 == format!("more{i}");
        assert_eq!(all.iter().filter(is).count(), 1, "more{i}: {all:?}");
    }
    assert!(said["idle"].as_f64().unwrap() > 0.0);
    let seconds = said["unlisted"].as_array().unwrap().iter();
    assert!(
        seconds
            .filter(|m| m["do"] != "value")
            .all(|m| m["seconds"].is_f64())
    );
}

#[test]
fn just_a_drawing_stands_on_a_ground_on_which_it_is_seen() {
    for (color, light) in [("#ffd34d", false), ("#101010", true), ("#7a1020", true)] {
        let folder = scratch(&format!("drawing{}", &color[1..]));
        let drawing = CIRCLE.replace("COLOR", color);
        fs::write(folder.join("in/drawing.svg"), drawing).unwrap();
        let (code, said) = gate(&folder, &[]);
        assert_eq!((code, &said["kind"]), (0, &json!("drawing")), "{said}");
        assert_eq!(said["frame"], json!([200.0, 100.0]));
        assert_eq!(
            (&said["moves"], &said["unlisted"]),
            (&json!([]), &json!([]))
        );
        assert_eq!(
            names(&folder.join("out")),
            ["drawing.svg", "piece.bonekit", "still.png"]
        );
        let kept = fs::read_to_string(folder.join("out/drawing.svg")).unwrap();
        assert!(!kept.contains("a note"));
        let ground = said["ground"].as_str().unwrap();
        assert_eq!(ground.len(), 7);
        let red = u8::from_str_radix(&ground[1..3], 16).unwrap();
        assert_eq!(red > 128, light, "{color} on {ground}");
    }
}

#[test]
fn what_is_refused_leaves_nothing_behind() {
    let folder = scratch("refused");
    ours(&folder, "characters/_switch");
    let file = folder.join("in/drawing.svg");
    let drawing = fs::read_to_string(&file).unwrap();
    let bad = drawing.replace("</svg>", "\n<script>alert(1)</script></svg>");
    let line = bad[..bad.find("<script>").unwrap()].lines().count() + 1;
    fs::write(&file, &bad).unwrap();
    let (code, said) = gate(&folder, &[]);
    let why = "<script> has no place in a drawing";
    let no = json!({"ok": false, "why": why, "file": "drawing.svg", "line": line});
    assert_eq!((code, said), (1, no));
    assert_eq!(names(&folder), ["in"]);
    // Neither a text of another kind, nor one that is cut in the middle of a letter because it is too large.
    fs::write(&file, b"<svg>\xff\xfe</svg>").unwrap();
    let (code, said) = gate(&folder, &[]);
    assert_eq!(
        (code, &said["why"]),
        (1, &json!("it is not a text in UTF-8"))
    );
    fs::write(&file, "é".repeat(600_000)).unwrap();
    let (code, said) = gate(&folder, &[]);
    let large = json!("the drawing is larger than 1 MB");
    assert_eq!((code, &said["why"]), (1, &large));
    assert_eq!(names(&folder), ["in"]);
}

#[test]
fn it_answers_nothing_when_it_was_called_wrongly() {
    let folder = scratch("wrong");
    // Nothing in it.
    assert_eq!(gate(&folder, &[]), (2, Value::Null));
    ours(&folder, "characters/_switch");
    assert_eq!(gate(&folder, &["--more"]), (2, Value::Null));
    // A credit that cannot stand so.
    let credit = json!({"name": "x\ny", "by": "Ann", "licence": "CC-BY-4.0"});
    fs::write(folder.join("credit.json"), credit.to_string()).unwrap();
    let with = gate(&folder, &["--credit", "credit.json"]);
    assert_eq!(with, (2, Value::Null));
    assert!(!folder.join("out").exists());
    // Something is there already, and it stays as it is.
    fs::create_dir(folder.join("out")).unwrap();
    fs::write(folder.join("out/drawing.svg"), "mine").unwrap();
    assert_eq!(gate(&folder, &[]), (2, Value::Null));
    assert_eq!(names(&folder.join("out")), ["drawing.svg"]);
    assert_eq!(fs::read(folder.join("out/drawing.svg")).unwrap(), b"mine");
}

#[cfg(unix)]
#[test]
fn it_follows_no_link() {
    use std::os::unix::fs::symlink;
    let folder = scratch("links");
    ours(&folder, "characters/_switch");
    fs::rename(folder.join("in/drawing.svg"), folder.join("elsewhere.svg")).unwrap();
    symlink(folder.join("elsewhere.svg"), folder.join("in/drawing.svg")).unwrap();
    assert_eq!(gate(&folder, &[]), (2, Value::Null));
    fs::remove_file(folder.join("in/drawing.svg")).unwrap();
    fs::rename(folder.join("elsewhere.svg"), folder.join("in/drawing.svg")).unwrap();
    fs::create_dir(folder.join("other")).unwrap();
    symlink(folder.join("other"), folder.join("out")).unwrap();
    assert_eq!(gate(&folder, &[]), (2, Value::Null));
    assert!(names(&folder.join("other")).is_empty());
}
