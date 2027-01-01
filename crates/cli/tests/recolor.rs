//! `bonekit recolor`: another colour in one clip, and in no other.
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

/// An egg that is blue, with a dark eye, a yellow cheek, lids, and two clips.
const DATA: &str = r##"[character]
kind = "mascot"
origin = [350, 700]
shadow = [120, 12]
ink = "#0E1730"

[bones]
root = ["", [350, 700]]
head = ["root", [350, 470]]

[parts]
# the knob on top
knob = { bone = "head" }
body = { bones = ["root", "head"], tip = [350, 180], blend = 120 } # bends
cheek = { bone = "head" }

[face]
bone = "head"
after = "body"

[eyes]
one = { eye = "eye", at = [290, 440], iris = "iris", iris_at = [290, 440], iris_pivot = [290, 440], pupil = "pupil", glint = "glint", lid = "lid", lid_low = "lid_low", lid_at = [290, 396], brow = "brow", brow_at = [290, 379] }

[clip.angry]
length = 2.0
head = [[0.0, 0], [0.4, -12],
  [2.0, 0]]
# The last words about it.

[clip.nod]
length = 1.0
head = [[0.0, 0], [0.3, 14], [1.0, 0]]
"##;
const DRAWING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 700 800">
<style>.skin { fill: #2A56FF; }</style>
<linearGradient id="coat" x2="0" y2="1"><stop offset="0" stop-color="#5578FF"/><stop offset="1" stop-color="#2040C0"/></linearGradient>
<g id="body" data-line="8"><path id="body_s" d="M350 180C480 180 540 330 540 470C540 620 460 700 350 700C240 700 160 620 160 470C160 330 220 180 350 180Z" fill="url(#coat)"/><path d="M200 600H500" stroke="#0E1730" stroke-width="5"/></g>
<g id="knob"><circle class="skin" cx="420" cy="180" r="30"/></g>
<g id="cheek"><circle cx="235" cy="500" r="20" fill="#FFD04D"/></g>
<circle id="eye" cx="290" cy="440" r="44" fill="#0E1730"/>
<circle id="iris" cx="290" cy="440" r="40" fill="#0E1730"/>
<circle id="pupil" cx="290" cy="440" r="8" fill="#0E1730"/>
<circle id="glint" cx="302" cy="424" r="11" fill="#FFFFFF"/>
<path id="lid" d="M235 340H345V396H235Z" fill="#2A56FF"/>
<path id="lid_low" d="M235 484H345V540H235Z" fill="#2A56FF"/>
<path id="brow" d="M250 372L330 386" fill="none" stroke="#0E1730" stroke-width="14"/>
</svg>
"##;

struct Egg(std::path::PathBuf);

impl Egg {
    fn new(name: &str) -> Egg {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = own::remove(&folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("character.toml"), DATA).unwrap();
        fs::write(folder.join("drawing.svg"), DRAWING).unwrap();
        Egg(folder)
    }

    fn files(&self) -> [String; 2] {
        ["character.toml", "drawing.svg"].map(|f| fs::read_to_string(self.0.join(f)).unwrap())
    }

    fn picture(&self, clip: &str) -> Vec<u8> {
        let out = self.0.with_extension(format!("{clip}.png"));
        let [folder, to] = [&self.0, &out].map(|p| p.to_str().unwrap());
        let (ok, said) = run(&["look", folder, "--clip", clip, "--size", "200", "-o", to]);
        assert!(ok, "{said}");
        let bytes = fs::read(&out).unwrap();
        fs::remove_file(out).unwrap();
        bytes
    }

    fn recolor(&self, args: &[&str]) -> (bool, String) {
        run(&[&["recolor", self.0.to_str().unwrap()], args].concat())
    }

    fn is_fine(&self) {
        let (ok, said) = run(&["check", self.0.to_str().unwrap()]);
        assert!(ok && !said.contains("hint"), "{said}");
    }
}

impl Drop for Egg {
    fn drop(&mut self) {
        let _ = own::remove(&self.0);
    }
}

#[test]
fn it_passes_over_in_one_clip_and_every_other_looks_as_before() {
    let egg = Egg::new("recolor-egg");
    egg.is_fine();
    let clips = ["angry", "nod", "idle"];
    let before = clips.map(|c| egg.picture(c));
    let (ok, said) = egg.recolor(&["#E8303A", "--clip", "angry"]);
    assert!(ok && said.contains("knob, body, one."), "{said}");
    egg.is_fine();
    let after = clips.map(|c| egg.picture(c));
    assert!(before[0] != after[0], "nothing passes over");
    assert!(before[1] == after[1], "nod looks different");
    assert!(before[2] == after[2], "it looks different at rest");

    let [data, drawing] = egg.files();
    // Every line that was there is there still, but for what lies below the face.
    let kept = |new: &str, old: &str| {
        let mut new = new.lines();
        let mut old = old.lines().filter(|l| *l != "after = \"body\"");
        old.all(|line| new.any(|l| l == line))
    };
    assert!(
        kept(&data, DATA) && kept(&drawing, DRAWING),
        "{data}{drawing}"
    );
    for part in [
        "knob = { bone = \"head\" }\nknob_angry = { bone = \"head\" }\n",
        "after = \"body_angry\"",
        "lid = \"lid_angry\", lid_low = \"lid_low_angry\"",
        "[rest]\n\"knob_angry.opacity\" = 0\n\"body_angry.opacity\" = 0\n\"one_angry.opacity\" = 0\n",
        "  [2.0, 0]]\n\"knob_angry.opacity\" = [[0.0, 0], [0.5, 1, -1.8], [1.5, 1], [2, 0, -1.8]]\n",
    ] {
        assert!(data.contains(part), "{part} is not in {data}");
    }
    // The outline and what has another colour stay, and the class is not changed for everybody.
    assert!(!data.contains("cheek_angry") && drawing.contains(".skin { fill: #2A56FF; }"));

    // Another red for the same clip, and then the same once more.
    let (ok, said) = egg.recolor(&["#C01818", "--clip", "angry"]);
    assert!(ok && said.contains("to #C01818"), "{said}");
    egg.is_fine();
    let again = egg.files();
    assert_eq!(again[0], data);
    assert_eq!(
        again[1].matches("<linearGradient").count(),
        2,
        "{}",
        again[1]
    );
    assert!(egg.recolor(&["#C01818", "--clip", "angry"]).0);
    assert_eq!(egg.files(), again);

    // The lids go with what the eye lies on.
    let (ok, said) = egg.recolor(&["#30A060", "--clip", "nod", "--part", "body"]);
    assert!(ok && said.contains("and back: body, one."), "{said}");
    egg.is_fine();

    // A second clip has drawings of its own.
    let (ok, said) = egg.recolor(&["#30A060", "--clip", "nod", "--part", "knob", "--stay"]);
    assert!(ok && said.contains("and stays: knob."), "{said}");
    let [data, _] = egg.files();
    assert!(
        data.contains("\"knob_nod.opacity\" = [[0.0, 0], [0.3, 1, -1.8]]"),
        "{data}"
    );
    assert!(!data.contains("knob_angry_nod"), "{data}");
    assert!(before[2] == egg.picture("idle"));
}

#[test]
fn what_cannot_be_done_is_said_and_changes_nothing() {
    let egg = Egg::new("recolor-wrong");
    for (args, why) in [
        (
            &["#E8303A", "--clip", "cross"][..],
            "there is no clip \"cross\". There are idle, angry, nod",
        ),
        (&["#E8303A"], "--clip <name>"),
        (
            &["reddish", "--clip", "angry"],
            "colour \"reddish\" is not understood",
        ),
        (
            &["red", "--clip", "angry", "--part", "hat"],
            "there is no part \"hat\". There are knob, body, cheek",
        ),
        (
            &["red", "--clip", "angry", "--to", "9"],
            "angry is 2 s long",
        ),
        (
            &["red", "--clip", "angry", "--from", "soon"],
            "--from needs a second",
        ),
        (
            &["red", "--clip", "angry", "--fast"],
            "recolor does not know \"--fast\"",
        ),
    ] {
        let (ok, said) = egg.recolor(args);
        assert!(!ok && said.contains(why), "{said}");
    }
    assert_eq!(egg.files(), [DATA, DRAWING]);
}

/// The way of an agent that does it by hand and forgets to hide the second drawing: every clip becomes red.
#[test]
fn a_second_drawing_that_nothing_hides_is_named() {
    let egg = Egg::new("recolor-forgotten");
    assert!(egg.recolor(&["red", "--clip", "angry", "--part", "knob"]).0);
    egg.is_fine();
    let [data, _] = egg.files();
    let file = egg.0.join("character.toml");
    fs::write(
        file,
        data.replace("[rest]\n\"knob_angry.opacity\" = 0\n", ""),
    )
    .unwrap();
    let (ok, said) = run(&["check", egg.0.to_str().unwrap()]);
    let wanted = "[clip.angry]: knob_angry comes and goes in it, but nothing hides it anywhere else, so it is seen at rest and in every other clip. Write into [rest]: \"knob_angry.opacity\" = 0";
    assert!(ok && said.contains(wanted), "{said}");
}

/// Every example passes over in a clip of a game, with bodies, gradients, outlines and parts that others made.
#[test]
fn the_examples_pass_over_and_still_build() {
    for id in ["oren", "jalak", "naga", "_template"] {
        let egg = Egg::new(&format!("recolor-{id}"));
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../characters")
            .join(id);
        for file in ["character.toml", "drawing.svg"] {
            fs::copy(from.join(file), egg.0.join(file)).unwrap();
        }
        let (ok, said) = egg.recolor(&["#3A78E8", "--clip", "hurt"]);
        assert!(ok, "{id}: {said}");
        let first = egg.files();
        assert!(egg.recolor(&["#3A78E8", "--clip", "hurt"]).0);
        assert!(egg.files() == first, "{id} is another one the second time");
    }
}
