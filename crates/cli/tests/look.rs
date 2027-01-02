//! `bonekit look` has to paint and to say the same on every system. tests/look.txt holds what it says and a checksum of
//! every picture. That the pictures are right is for tests/pictures.sh, which holds them against Godot.
//!
//! After a change that is meant, also of an example character: BONEKIT_WRITE=1 cargo test -p bonekit-cli --test look
#![allow(clippy::disallowed_types)]

use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What is asked for, after `bonekit look characters/`, or after `bonekit look ` for a film.
const LOOKS: [&str; 21] = [
    "_template",
    "_mascot",
    "_mascot --clip cheer --moments 6 --joints",
    "_switch --clip click --moments 6 --joints",
    "_switch",
    "_switch --clip state.on --moments 6",
    "_switch --clip state.hover,state.press,click --moments 4",
    "_loader",
    "_loader --clip done --moments 4",
    "oren",
    "kirana",
    "gupala",
    "raka",
    "jalak",
    "naga",
    "kirana --clip attack --moments 12",
    "kirana --clip walk,run,attack,defeated",
    "kirana --clip walk --moments 1 --size 900 --joints",
    "jalak --clip attack_air --moments 4 --left --joints",
    "tests/films/square-h264.mp4 --moments 12",
    "tests/films/square-h265.mov --from 0.3 --to 0.7 --moments 6 --size 200",
];

const FILM: &str = "tests/films/square-h264.mp4";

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
        let folder = match ask.starts_with("tests/") {
            true => ask.to_string(),
            false => format!("characters/{ask}"),
        };
        let mut words: Vec<&str> = folder.split(' ').collect();
        words.extend(["-o", out.to_str().unwrap()]);
        let (code, text, errors) = look(&words);
        assert_eq!(code, Some(0), "{ask}: {errors}");
        // The last line names the place, which is another one everywhere.
        let (text, last) = text.trim_end().rsplit_once('\n').unwrap();
        assert!(last.starts_with("painted "), "{last}");
        // Windows parts the names of folders in its own way.
        let text = text.replace('\\', "/");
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

/// Width and height, as the first lines of a PNG say them.
fn size(png: &Path) -> [u32; 2] {
    let bytes = std::fs::read(png).unwrap();
    [16, 20].map(|at| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()))
}

#[test]
fn several_clips_stand_on_one_sheet_that_is_not_shrunk() {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("clips.png");
    let place = out.to_str().unwrap();
    for (options, wanted) in [
        ("--clip walk,run,attack,defeated", [1600, 1280]),
        ("--clip walk --clip run --moments 3", [960, 640]),
        ("--clip walk,run --size 800", [1600, 1600]),
        // The same clip twice is one clip, which has its eight moments.
        ("--clip walk,walk", [1280, 640]),
    ] {
        let words = ["characters/_template"].into_iter();
        let words: Vec<&str> = words
            .chain(options.split(' '))
            .chain(["-o", place])
            .collect();
        let (code, _, errors) = look(&words);
        assert_eq!(code, Some(0), "{options}: {errors}");
        assert_eq!(size(&out), wanted, "{options}");
    }
}

#[test]
fn a_clip_has_its_face_large_and_questions_beside_the_picture() {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("face.png");
    let place = out.to_str().unwrap();
    for (options, wanted, face) in [
        ("_mascot --clip cheer", [1280, 960], true),
        ("_mascot --clip cheer --moments 1", [320, 320], false),
        // A thing without a face.
        ("_loader --clip done --moments 4", [1280, 320], false),
    ] {
        let folder = format!("characters/{options}");
        let words: Vec<&str> = folder.split(' ').chain(["-o", place]).collect();
        let (code, text, errors) = look(&words);
        assert_eq!(code, Some(0), "{options}: {errors}");
        assert_eq!(size(&out), wanted, "{options}");
        assert_eq!(text.contains("has the face, large"), face, "{options}");
        assert!(text.contains("answer from the picture"), "{text}");
        // One moment does not show the end, and whoever is asked for it looks once more for nothing.
        let one = options.ends_with("--moments 1");
        assert_eq!(text.contains("Does the end"), !one, "{options}");
    }
    // Nothing to answer where nothing was painted, or where no clip was asked for.
    let (_, text, _) = look(&["characters/_mascot", "--clip", "cheer"]);
    assert!(!text.contains("the picture"), "{text}");
    let (_, text, _) = look(&["characters/_mascot", "-o", place]);
    assert!(!text.contains("answer from"), "{text}");
}

/// Whoever is asked for the mouth of a loader draws one, and nobody wanted it.
#[test]
fn only_what_a_character_has_is_asked_for() {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("asked.png");
    let all = ["the mouth", "the brows", "over the face", "a limb"];
    for (name, clip, wanted) in [
        ("_mascot", "cheer", [true; 4]),
        ("_template", "walk", [false, false, false, true]),
        ("_switch", "click", [false, false, true, false]),
        ("_loader", "done", [false; 4]),
    ] {
        let folder = format!("characters/{name}");
        let (_, text, _) = look(&[&folder, "--clip", clip, "-o", out.to_str().unwrap()]);
        let (_, asked) = text.split_once("answer from the picture").unwrap();
        assert_eq!(
            all.map(|one| asked.contains(one)),
            wanted,
            "{name}: {asked}"
        );
    }
}

/// A flat mascot has no `[face]`, and in the strongest moment only the mouth of the recipe.
#[test]
fn a_mouth_of_the_recipe_is_a_face_too() {
    let temp = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let (folder, out) = (temp.join("laughs"), temp.join("laughs.png"));
    fs::create_dir_all(&folder).unwrap();
    for file in ["drawing.svg", "character.toml"] {
        let template = root().join("characters/_template").join(file);
        fs::write(folder.join(file), fs::read(template).unwrap()).unwrap();
    }
    for (file, from, to) in [
        (
            "drawing.svg",
            "</svg>",
            r##"<path id="eyes" d="M180 196h10v16h-10ZM220 196h10v16h-10Z" fill="#3A1B2E"/><path id="laugh" d="M180 230Q205 240 230 230Q228 262 205 262Q182 262 180 230Z" fill="#3A1B2E"/></svg>"##,
        ),
        (
            "character.toml",
            "arm_near = {",
            "eyes = { bone = \"head\" }\nlaugh = { bone = \"head\" }\narm_near = {",
        ),
        (
            "character.toml",
            "[parts]",
            "[rest]\n\"laugh.show\" = 0\n[clip.glad]\nlength = 1.0\n\"eyes.show\" = 0\n\"laugh.show\" = 1\n[parts]",
        ),
    ] {
        let text = fs::read_to_string(folder.join(file)).unwrap();
        fs::write(folder.join(file), text.replacen(from, to, 1)).unwrap();
    }
    let place = [
        folder.to_str().unwrap(),
        "--clip",
        "glad",
        "-o",
        out.to_str().unwrap(),
    ];
    for (moments, wanted) in [
        ("8", [1280, 960]),
        ("20", [1600, 1280 + 320]),
        ("25", [1600, 1600]),
    ] {
        let (code, _, errors) = look(&[&place[..], &["--moments", moments]].concat());
        assert_eq!(code, Some(0), "{errors}");
        // A sheet that is as high as most models see has no room for one more row.
        assert_eq!(size(&out), wanted, "{moments}");
    }
}

#[test]
fn the_words_end_with_what_check_says() {
    let (_, text, _) = look(&["characters/_template", "--clip", "idle"]);
    let check = Command::new(env!("CARGO_BIN_EXE_bonekit"))
        .current_dir(root())
        .args(["check", "characters/_template"])
        .output()
        .unwrap();
    let check = String::from_utf8(check.stdout).unwrap();
    let hints = |text: &str| -> Vec<String> {
        let hints = text.lines().filter(|l| l.starts_with("hint: "));
        hints.map(String::from).collect()
    };
    assert_eq!(hints(&text), hints(&check));
    assert!(!hints(&text).is_empty() || text.ends_with("no mistakes and no hints\n"));
    let (_, text, _) = look(&["characters/oren", "--clip", "idle"]);
    assert!(text.ends_with("check finds no mistakes and no hints\n"));
}

#[test]
fn help_names_every_option() {
    for ask in [&["--help"][..], &["-h"], &["characters/oren", "--help"]] {
        let (code, text, _) = look(ask);
        assert_eq!(code, Some(0));
        for option in "-o --clip --moments --size --joints --left --from --to".split(' ') {
            assert!(text.contains(&format!("{option} ")), "{option}");
        }
    }
}

#[test]
fn wrong_use_is_explained() {
    let cases: [(&[&str], &str); 20] = [
        (&[], "look needs the folder of a character, or a film"),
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
            &["characters/oren", "--clip", "walk,jog"],
            "there is no clip \"jog\"",
        ),
        (
            &["characters/oren", "--clip", "walk,,run"],
            "--clip needs names, such as walk or walk,run",
        ),
        (
            &["characters/oren", "--clip", "idle,walk,run,rise,fall"],
            "5 clips are too many for one sheet at --size 320, which has room for 4",
        ),
        (
            &[
                "characters/oren",
                "--clip",
                "walk,run,rise",
                "--size",
                "600",
            ],
            "3 clips are too many for one sheet at --size 600, which has room for 2",
        ),
        (
            &["characters/oren", "--clip", "walk,run", "--moments", "6"],
            "at most 5 moments each",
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
        (
            &["characters/oren", "--from", "0.2"],
            "--from and --to are for a film",
        ),
        (&[FILM, "--joints"], "--joints is for a character"),
        (
            &[FILM, "--from", "half"],
            "--from has to be a second of the film",
        ),
        (
            &[FILM, "--from", "0.8", "--to", "0.2"],
            "--from has to be less than --to",
        ),
        (
            &[FILM, "--size", "1000", "--moments", "20"],
            "20 moments are too many for --size 1000",
        ),
    ];
    for (words, message) in cases {
        let (code, text, errors) = look(words);
        assert_eq!((code, &text[..]), (Some(2), ""), "{words:?}");
        assert!(errors.contains(message), "{message}\n{errors}");
    }
    // A mistake in the character or in the film is not wrong use.
    for (words, message) in [
        ("no/such/folder", "1 problem(s)"),
        ("no/such/film.MP4", "film.MP4: cannot be read"),
        ("README.md", "README.md: this is no film that bonekit knows"),
    ] {
        let (code, _, errors) = look(&[words]);
        assert!(code == Some(1) && errors.contains(message), "{errors}");
    }
}
