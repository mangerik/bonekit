//! `bonekit text`: words in a drawing that can be written again.
#![allow(clippy::disallowed_types)]

#[path = "../../../tests/own.rs"]
mod own;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const START: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 240 96\">
  <!-- mine -->
  <rect id=\"face\" x=\"20\" y=\"20\" width=\"200\" height=\"56\" rx=\"14\" fill=\"#635BFF\" data-x='kept'/>
  <g id=\"front\" transform=\"translate(20 0) scale(2)\"/>
</svg>
";

/// A folder of its own with this drawing.
fn folder(name: &str, drawing: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("text-{name}"));
    let _ = own::remove(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("drawing.svg"), drawing).unwrap();
    folder
}

fn text(folder: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_bonekit"))
        .arg("text")
        .arg(folder)
        .args(args)
        .output()
        .unwrap();
    let said = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
    (out.status.success(), said)
}

fn drawing(folder: &Path) -> String {
    fs::read_to_string(folder.join("drawing.svg")).unwrap()
}

#[test]
fn words_are_written_and_changed() {
    let one = folder("change", START);
    let new = [
        "Buy now", "--id", "label", "--at", "120,56", "--align", "center", "--size", "24",
        "--font", "fredoka", "--weight", "600", "--fill", "#fff",
    ];
    let (ok, said) = text(&one, &new);
    assert!(ok, "{said}");
    assert!(
        said.contains("id label: x ") && said.contains("Fredoka 600, size 24, center"),
        "{said}"
    );
    let first = drawing(&one);
    assert!(
        first.starts_with(START.trim_end_matches("\n</svg>\n")),
        "{first}"
    );
    assert_eq!(first.matches("<path").count(), 6);
    // Other words, which begin with a dash and have two lines.
    let (ok, said) = text(&one, &["-50 %\\nnow", "--id", "label"]);
    assert!(ok && said.contains("\"-50 %\\nnow\""), "{said}");
    assert!(drawing(&one).contains("data-text=\"-50 %&#10;now\""));
    // The look alone.
    let (ok, said) = text(&one, &["--id", "label", "--size", "20", "--weight", "9000"]);
    assert!(
        ok && said.contains("-50 %") && said.contains("Fredoka 700, size 20"),
        "{said}"
    );
    let (ok, said) = text(&one, &["--id", "label", "--weight", "NaN"]);
    assert!(!ok && said.contains("a weight has to be"), "{said}");
    let (ok, _) = text(&one, &new);
    assert!(ok);
    assert_eq!(drawing(&one), first);
}

#[test]
fn a_place_counts_in_the_drawing_also_inside_a_group() {
    let one = folder("into", START);
    let (ok, said) = text(
        &one,
        &["H", "--at", "100,60", "--size", "10", "--into", "front"],
    );
    assert!(ok, "{said}");
    let x: f64 = said
        .split("x ")
        .nth(1)
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!((100.0..104.0).contains(&x), "{said}");
    assert!(
        said.contains(" to 60. Inter 400") && drawing(&one).contains("translate(40 30)"),
        "{said}"
    );
    let (ok, said) = text(&one, &["--id", "words", "--at", "110,70"]);
    assert!(
        ok && said.contains(" to 70. ") && drawing(&one).contains("translate(45 35)"),
        "{said}"
    );
}

#[test]
fn says_what_it_does_not_write() {
    let one = folder("not", START);
    let place = ["--at", "10,10", "--size", "20"];
    for (args, why) in [
        (&["Hi"][..], "new words need a size"),
        (&["Hi", "--size", "20"], "new words need a place"),
        (&["Hi", "--at", "10"], "two numbers"),
        (&["Hi", "--size", "big"], "needs a number, not \"big\""),
        (&["Hi", "--colour", "red"], "does not know \"--colour\""),
        (
            &[" ", place[0], place[1], place[2], place[3]],
            "no words to write",
        ),
        (
            &["\u{4f60}", place[0], place[1], place[2], place[3]],
            "Inter has no \"\u{4f60}\"",
        ),
        (
            &[
                "Hi", place[0], place[1], place[2], place[3], "--font", "Baloo",
            ],
            "Choose one of Inter, Fredoka",
        ),
        (
            &[
                "Hi", place[0], place[1], place[2], place[3], "--fill", "reddish",
            ],
            "\"reddish\"",
        ),
        (
            &[
                "Hi", place[0], place[1], place[2], place[3], "--into", "face",
            ],
            "no group",
        ),
        (
            &["Hi", "--id", "face"],
            "no words that can be written again",
        ),
        (&["--id", "gone"], "there is no id \"gone\""),
        (&["Hi", place[0], place[1], "--size", "0"], "a size of 0"),
        (
            &["Hi", "--at", "1e300,10", "--size", "20"],
            "nothing can be written at 1000000",
        ),
    ] {
        let (ok, said) = text(&one, args);
        assert!(!ok && said.contains(why), "{args:?}: {said}");
    }
    assert_eq!(drawing(&one), START);
}

/// It would hide the words, or say anything else that a style can say.
#[test]
fn a_colour_says_nothing_else_in_a_style() {
    let words =
        "<g id=\"a\" style=\"fill:red\" data-text=\"Buy\" data-font=\"Inter\" data-size=\"20\"/>";
    let start = START.replace("</svg>", &format!("{words}\n</svg>"));
    let one = folder("style", &start);
    let (ok, said) = text(&one, &["Sell", "--id", "a", "--fill", "red;display:none"]);
    assert!(!ok && said.contains("is not understood"), "{said}");
    assert_eq!(drawing(&one), start);
    let (ok, said) = text(&one, &["Sell", "--id", "a", "--fill", "#00FF00"]);
    assert!(
        ok && drawing(&one).contains("style=\"fill:#00FF00\""),
        "{said}"
    );
}

#[test]
fn asks_before_something_by_hand_is_lost() {
    let one = folder("hand", START);
    let (ok, _) = text(&one, &["Buy", "--id", "a", "--at", "10,60", "--size", "40"]);
    assert!(ok);
    let first = drawing(&one);
    let red = first.replacen("<path ", "<path fill=\"red\" ", 1);
    fs::write(one.join("drawing.svg"), &red).unwrap();
    // The B is still there, and then it is not.
    let (ok, said) = text(&one, &["A Bee", "--id", "a"]);
    assert!(ok && drawing(&one).contains("fill=\"red\""), "{said}");
    let (ok, said) = text(&one, &["Sell", "--id", "a"]);
    assert!(
        !ok && said.contains("the letters B have a colour"),
        "{said}"
    );
    assert!(drawing(&one).contains("data-text=\"A Bee\""));
    assert!(text(&one, &["Sell", "--id", "a", "--anew"]).0);
    assert!(!drawing(&one).contains("fill=\"red\""));
    // A point of a letter.
    fs::write(
        one.join("drawing.svg"),
        first.replacen("d=\"M", "d=\"M1", 1),
    )
    .unwrap();
    let (ok, said) = text(&one, &["Sell", "--id", "a"]);
    assert!(!ok && said.contains("changed by hand"), "{said}");
    // Only the attribute was changed: check says so, and the words are written without more ado.
    fs::write(
        one.join("drawing.svg"),
        first.replace("\"Buy\"", "\"Sell\""),
    )
    .unwrap();
    let check = || {
        let out = Command::new(env!("CARGO_BIN_EXE_bonekit"))
            .arg("check")
            .arg(&one)
            .output();
        String::from_utf8(out.unwrap().stdout).unwrap()
    };
    assert!(
        check().contains("the words \"a\" do not show"),
        "{}",
        check()
    );
    let (ok, said) = text(&one, &["--id", "a"]);
    assert!(ok && said.contains("\"Sell\""), "{said}");
    assert!(!check().contains("hint"), "{}", check());
}
