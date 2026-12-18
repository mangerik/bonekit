//! Runs the program itself on the smallest example and on broken copies of it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn source(id: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../characters")
        .join(id)
}

/// An empty folder of its own for each test.
fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// Whether it worked, and what it printed.
fn bonekit(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_bonekit"))
        .args(args)
        .output()
        .unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.success(), String::from_utf8(text).unwrap())
}

#[test]
fn builds_the_same_bytes_twice() {
    let folder = scratch("same");
    // Once to a file, once into a folder that does not exist yet.
    let a = folder.join("a.bonekit");
    let b = folder.join("new");
    for out in [&a, &b] {
        let (ok, text) = bonekit(&[
            "build",
            source("_template").to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ]);
        assert!(ok, "{text}");
    }
    let bytes = fs::read(&a).unwrap();
    assert_eq!(&bytes[..12], b"BONEKIT\0\x01\0\0\0");
    assert_eq!(bytes, fs::read(b.join("_template.bonekit")).unwrap());
}

/// CI runs this on macOS, Linux and Windows, against the one set of files in the repository.
#[test]
fn every_system_builds_the_characters_of_the_demo_to_the_same_bytes() {
    let out = scratch("demo");
    for id in ["oren", "kirana", "gupala", "raka"] {
        let (ok, text) = bonekit(&[
            "build",
            source(id).to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ]);
        assert!(ok, "{text}");
        let file = format!("{id}.bonekit");
        let kept = source("../godot/characters").join(&file);
        let same = fs::read(out.join(&file)).unwrap() == fs::read(kept).unwrap();
        assert!(
            same,
            "{file} in godot/characters is not what characters/{id} builds"
        );
    }
}

/// Builds copies of a character with one thing broken each. Every mistake must name the file and the line, and leave an
/// older result alone.
fn broken(id: &str, cases: &[(&str, &str, &str, &str)]) {
    for (i, (file, from, to, message)) in cases.iter().enumerate() {
        let folder = scratch(&format!("{id}{i}"));
        for name in ["character.toml", "drawing.svg"] {
            let mut text = fs::read_to_string(source(id).join(name)).unwrap();
            if name == *file {
                assert!(text.contains(from), "cannot break {from}");
                text = text.replacen(from, to, 1);
            }
            fs::write(folder.join(name), text).unwrap();
        }
        let old = folder.join(format!("{id}{i}.bonekit"));
        fs::write(&old, "old").unwrap();
        let (ok, text) = bonekit(&["build", folder.to_str().unwrap()]);
        assert!(!ok && text.contains(message), "{message}\n{text}");
        let line = text.lines().find(|l| l.contains(message)).unwrap();
        assert!(line.contains(".toml") || line.contains(".svg"), "{line}");
        assert_eq!(fs::read_to_string(&old).unwrap(), "old");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 3);
    }
}

#[test]
fn mistakes_are_explained_and_write_nothing() {
    let data = "character.toml";
    let drawing = "drawing.svg";
    let cases = [
        (
            drawing,
            "<g id=\"badan\"",
            "<g id=\"bodan\"",
            "[parts] badan: the drawing has no <g id=\"badan\">",
        ),
        (
            drawing,
            "url(#badan_g)",
            "url(#badan_h)",
            "part \"badan\": the gradient points at \"badan_h\"",
        ),
        (
            drawing,
            "</g>\n<g id=\"lengan\"",
            "\n<g id=\"lengan\"",
            "expected 'g' tag, not 'svg'",
        ),
        (
            drawing,
            "id=\"kepala_s\"",
            "id=\"kepala_x\"",
            "part \"kepala\": data-line needs exactly one path",
        ),
        (
            data,
            "an_l = [\"an_u\"",
            "an_x = [\"an_u\"",
            "bone \"an_l\" is missing",
        ),
        (
            data,
            "hips = [\"root\"",
            "hips = [\"rooot\"",
            "bone \"hips\": parent \"rooot\"",
        ),
        (
            data,
            "tip = [52, 268]",
            "tip = [52, 268], stifness = 3",
            "[chains] rambut: unknown setting \"stifness\"",
        ),
        (
            data,
            "blend = [16, 10]",
            "blend = [16]",
            "[parts] lengan_jauh: bends and blend need 2 numbers",
        ),
        (
            data,
            "shadow = [100, 13]",
            "shadow = [100]",
            "[character]: found a list of length 1",
        ),
        (
            data,
            "body = \"two_legs\"",
            "body = \"six_legs\"",
            "\"six_legs\" is not a body type",
        ),
        (data, "[parts]", "[prats]", "[prats] is not a known section"),
        (
            data,
            "[parts]",
            "[rise]\nrambut = [3]\n[parts]",
            "[rise] rambut: needs 2 numbers, one per bone",
        ),
        (
            data,
            "[parts]",
            "[attack]\nactive = [0.2, 9.0]\n[parts]",
            "[attack] active must be [start, end]",
        ),
        (
            data,
            "[parts]",
            "[hurt]\nhips = [[0.3, 1.0], [0.2, 2.0]]\n[parts]",
            "[hurt] hips: key time 0.2 is out of order",
        ),
        (
            data,
            "[parts]",
            "[clip.wave]\naf_z = 3.0\n[parts]",
            "[clip.wave] af_z: no such bone",
        ),
        (
            data,
            "[parts]",
            "[clip.hurt]\nhips = 3.0\n[parts]",
            "\"hurt\" cannot be the name of an own clip",
        ),
        (
            data,
            "[parts]",
            "[run]\nstride = 5.0\n[parts]",
            "[run] comes out slower than [walk]",
        ),
        (
            data,
            "[parts]",
            "[walk]\nhips = { sim = [[1, 2]] }\n[parts]",
            "[walk] hips: unknown wave setting \"sim\"",
        ),
        (data, "[parts]", "[parts", "expected"),
    ];
    broken("_template", &cases);
}

/// The same mistakes the old builder was tried on, and some in what only a full character has.
#[test]
fn mistakes_in_faces_and_effects_are_explained() {
    let data = "character.toml";
    let drawing = "drawing.svg";
    let cases = [
        (
            drawing,
            "<g id=\"sash\"",
            "<g id=\"sesh\"",
            "no <g id=\"sash\">",
        ),
        (
            drawing,
            "</clipPath>\n<path id=\"hk_s\"",
            "\n<path id=\"hk_s\"",
            "expected 'clipPath' tag",
        ),
        (
            drawing,
            "fill=\"url(#tenun)\"",
            "fill=\"url(#tenum)\"",
            "part \"sash\"",
        ),
        (
            drawing,
            "data-box=",
            "data-bix=",
            "part \"puff\": needs data-box",
        ),
        (data, "tuft = [-18, -14]", "tuft = [-18]", "[rise] tuft"),
        (
            data,
            "stiffness = 320.0",
            "stifness = 320.0",
            "\"stifness\"",
        ),
        (data, "\"slash2\"", "\"slash9\"", "\"slash9\""),
        (
            data,
            "active = [0.2, 0.32]",
            "active = [0.2, 9.0]",
            "[attack] active",
        ),
        (
            data,
            "af_h = [[0.0, 0.0], [0.34",
            "af_z = [[0.0, 0.0], [0.34",
            "[clip.wave] af_z",
        ),
        (data, "[clip.wave]", "[wave]", "[wave]"),
        (
            data,
            "after = \"head\"",
            "after = \"hed\"",
            "[face] after: \"hed\" is not in [parts]",
        ),
        (
            data,
            "mouth_closed = \"mouth\"",
            "mouth_closed = \"muth\"",
            "[face] mouth_closed: \"muth\"",
        ),
        (
            data,
            "lid = \"lid\"",
            "lid = \"led\"",
            "[eyes] near: the drawing has no <g id=\"led\">",
        ),
        (
            data,
            "clips = [\"hit\"]",
            "clips = [\"idle\"]",
            "\"idle\" is not a one-shot clip",
        ),
        (
            data,
            "[idle]",
            "[idle]\n\"staff.show\" = 1",
            "only be shown or hidden in one-shot clips",
        ),
    ];
    broken("kirana", &cases);
}

#[test]
fn check_writes_nothing() {
    let (ok, text) = bonekit(&["check", source("_template").to_str().unwrap()]);
    assert!(ok, "{text}");
    assert!(!source("_template").join("_template.bonekit").exists());
    assert!(!bonekit(&["check", "no/such/folder"]).0);
    assert!(!bonekit(&["biuld"]).0);
}

#[test]
fn builds_several_folders_in_one_run() {
    let out = scratch("several");
    let out = out.to_str().unwrap();
    let [template, oren] = ["_template", "oren"].map(|id| source(id).display().to_string());
    // A wrong folder fails the run but not the folders after it.
    let (ok, text) = bonekit(&["build", &template, "no/such", &oren, "-o", out]);
    assert!(!ok && text.contains("no/such"), "{text}");
    assert_eq!(fs::read_dir(out).unwrap().count(), 2);
    let (ok, _) = bonekit(&["build", &template, &oren, "-o", "one.bonekit"]);
    assert!(!ok);
}
