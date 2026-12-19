//! `bonekit look` has to paint and to say the same on every system. tests/look.txt holds what it says and a checksum of
//! every picture. That the pictures are right is for tests/pictures.sh, which holds them against Godot.
//!
//! After a change that is meant, also of an example character: BONEKIT_WRITE=1 cargo test -p bonekit-cli --test look
#![allow(clippy::disallowed_types)]

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What is asked for, after `bonekit look characters/`.
const LOOKS: [&str; 10] = [
    "_template",
    "oren",
    "kirana",
    "gupala",
    "raka",
    "jalak",
    "naga",
    "kirana --clip attack --moments 12",
    "kirana --clip walk --moments 1 --size 900 --joints",
    "jalak --clip attack_air --moments 4 --left --joints",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Exit code, output and errors. Runs in the top folder of the repository.
fn look(words: &[&str]) -> (Option<i32>, String, String) {
    let program = Command::new(env!("CARGO_BIN_EXE_bonekit"))
        .current_dir(root())
        .arg("look")
        .args(words)
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        program.status.code(),
        text(program.stdout),
        text(program.stderr),
    )
}

/// FNV-1a, 64 bits.
fn checksum(bytes: &[u8]) -> u64 {
    let step = |sum: u64, byte: &u8| (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, step)
}

#[test]
fn every_system_sees_the_same() {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("look.png");
    let mut seen = String::new();
    for ask in LOOKS {
        let folder = format!("characters/{ask}");
        let mut words: Vec<&str> = folder.split(' ').collect();
        words.extend(["-o", out.to_str().unwrap()]);
        let (code, text, errors) = look(&words);
        assert_eq!(code, Some(0), "{ask}: {errors}");
        // The last line names the place, which is another one everywhere.
        let (text, last) = text.trim_end().rsplit_once('\n').unwrap();
        assert!(last.starts_with("painted "), "{last}");
        let picture = std::fs::read(&out).unwrap();
        std::fs::remove_file(&out).unwrap();
        let _ = writeln!(seen, "[{ask}] {:016x}\n{text}\n", checksum(&picture));
    }
    let file = root().join("tests/look.txt");
    if std::env::var_os("BONEKIT_WRITE").is_some() {
        std::fs::write(&file, &seen).unwrap();
    }
    let kept = std::fs::read_to_string(&file).unwrap();
    for (new, old) in seen.lines().zip(kept.lines()) {
        assert_eq!(new, old, "see the top of crates/cli/tests/look.rs");
    }
    assert_eq!(seen.len(), kept.len());
}

#[test]
fn without_a_picture_it_says_the_same_and_writes_nothing() {
    let ask = ["characters/_template", "--clip", "walk", "--joints"];
    let (code, text, _) = look(&ask);
    assert_eq!(code, Some(0));
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("new/walk.png");
    let (_, both, _) = look(&[&ask[..], &["-o", out.to_str().unwrap()]].concat());
    assert!(out.exists() && both.starts_with(&text) && !text.contains("painted"));
}

#[test]
fn wrong_use_is_explained() {
    let cases: [(&[&str], &str); 10] = [
        (&[], "look needs the folder of a character"),
        (
            &["characters/oren", "characters/naga"],
            "look takes one folder at a time",
        ),
        (
            &["characters/oren", "--clips"],
            "look does not know --clips",
        ),
        (
            &["characters/oren", "--clip"],
            "--clip needs a value after it",
        ),
        (
            &["characters/oren", "--clip", "jog"],
            "there is no clip \"jog\", only idle, walk,",
        ),
        (
            &["characters/oren", "--moments", "4"],
            "--moments needs --clip",
        ),
        (
            &["characters/oren", "--clip", "run", "--moments", "0"],
            "--moments has to be a number from 1 to 50",
        ),
        (
            &["characters/oren", "--size", "9000"],
            "--size has to be a number from 100 to 1000",
        ),
        (
            &["characters/oren", "--size", "1000"],
            "17 moments are too many for --size 1000",
        ),
        (&["characters/oren", "-o", "oren.jpg"], "has to end in .png"),
    ];
    for (words, message) in cases {
        let (code, text, errors) = look(words);
        assert_eq!((code, &text[..]), (Some(2), ""), "{words:?}");
        assert!(errors.contains(message), "{message}\n{errors}");
    }
    // A mistake in the character is not wrong use.
    assert_eq!(look(&["no/such/folder"]).0, Some(1));
}
