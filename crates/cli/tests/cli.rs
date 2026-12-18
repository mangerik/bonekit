//! Runs the program itself on the smallest example and on broken copies of it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn source(id: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../sumber")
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
    let [a, b] = ["a", "b"].map(|n| folder.join(n));
    for out in [&a, &b] {
        let (ok, text) = bonekit(&[
            "build",
            source("_contoh").to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ]);
        assert!(ok, "{text}");
    }
    let bytes = fs::read(&a).unwrap();
    assert_eq!(&bytes[..12], b"BONEKIT\0\x01\0\0\0");
    assert_eq!(bytes, fs::read(&b).unwrap());
}

/// Every mistake names the file and the line, and leaves an older result alone.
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
    for (i, (file, from, to, message)) in cases.into_iter().enumerate() {
        let folder = scratch(&format!("broken{i}"));
        for name in [data, drawing] {
            let text = fs::read_to_string(source("_contoh").join(name)).unwrap();
            assert!(name != file || text.contains(from), "cannot break {from}");
            let text = if name == file {
                text.replacen(from, to, 1)
            } else {
                text
            };
            fs::write(folder.join(name), text).unwrap();
        }
        let old = folder.join(format!("broken{i}.bonekit"));
        fs::write(&old, "old").unwrap();
        let (ok, text) = bonekit(&["build", folder.to_str().unwrap()]);
        assert!(!ok && text.contains(message), "{message}\n{text}");
        let line = text.lines().find(|l| l.contains(message)).unwrap();
        assert!(line.contains(file) || line.contains(data), "{line}");
        assert_eq!(fs::read_to_string(&old).unwrap(), "old");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 3);
    }
}

#[test]
fn check_writes_nothing() {
    let (ok, text) = bonekit(&["check", source("_contoh").to_str().unwrap()]);
    assert!(ok, "{text}");
    assert!(!source("_contoh").join("_contoh.bonekit").exists());
    assert!(!bonekit(&["check", "no/such/folder"]).0);
    assert!(!bonekit(&["biuld"]).0);
}
