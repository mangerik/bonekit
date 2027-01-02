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
        // The egg itself smiles in its angry clip and has lids that are too short. Colours change neither.
        let own = |line: &&str| !line.contains("smiles in it") && !line.contains("with lid = 1");
        let hints: Vec<_> = said.lines().filter(own).collect();
        assert!(ok && !hints.concat().contains("hint"), "{said}");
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

/// What would come out in another colour than asked, or in another clip, is refused with the way out of it.
#[test]
fn what_would_come_out_wrong_is_refused() {
    let knob = "knob = { bone = \"head\" }\n";
    let circle = "<circle class=\"skin\" cx=\"420\" cy=\"180\" r=\"30\"/>";
    let same = format!("{knob}ball = {{ bone = \"head\", art = \"knob\" }}\n");
    let with_sides = |pair: &str| {
        let sides = format!("[facing_left]\n{pair}\n\n[face]");
        move |data: String| data.replace("[face]", &sides)
    };
    for (name, data, drawing, args, why) in [
        (
            "idle",
            DATA.to_string(),
            DRAWING.to_string(),
            &["red", "--clip", "idle", "--stay"][..],
            "every other clip begins with what idle shows",
        ),
        (
            "glass",
            DATA.to_string(),
            DRAWING.to_string(),
            &["transparent", "--clip", "angry"],
            "cannot be see-through",
        ),
        (
            "short",
            DATA.to_string(),
            DRAWING.to_string(),
            &["red", "--clip", "angry", "--from", "0.006", "--to", "0.009"],
            "at least 0.1 s",
        ),
        (
            "rule",
            DATA.to_string(),
            DRAWING
                .replace(".skin {", "#knob {")
                .replace("class=\"skin\" ", ""),
            &["red", "--clip", "angry", "--part", "knob"],
            "the colour of \"knob\" comes from another place",
        ),
        (
            "copy",
            DATA.to_string(),
            DRAWING.replace(circle, "<use href=\"#body_s\"/>"),
            &["red", "--clip", "angry"],
            "the colour of \"knob\" comes from another place",
        ),
        (
            "side",
            with_sides("cheek = \"knob\"")(DATA.to_string()),
            DRAWING.to_string(),
            &["red", "--clip", "angry"],
            "\"knob\" stands for \"cheek\" when it faces left",
        ),
    ] {
        let egg = Egg::new(&format!("recolor-refused-{name}"));
        fs::write(egg.0.join("character.toml"), &data).unwrap();
        fs::write(egg.0.join("drawing.svg"), &drawing).unwrap();
        let (ok, said) = egg.recolor(args);
        assert!(!ok && said.contains(why), "{name}: {said}");
        assert_eq!(egg.files(), [data, drawing], "{name}");
    }

    // Two that share one drawing are not changed through each other.
    let egg = Egg::new("recolor-shared");
    fs::write(egg.0.join("character.toml"), DATA.replace(knob, &same)).unwrap();
    let both = ["red", "--clip", "angry", "--part", "knob,ball"];
    let (ok, said) = egg.recolor(&both);
    assert!(ok, "{said}");
    let first = egg.files();
    let (ok, said) = egg.recolor(&["#00AA00", "--clip", "angry", "--part", "knob"]);
    assert!(
        !ok && said.contains("ball has the same drawing \"knob\""),
        "{said}"
    );
    assert!(egg.files() == first && egg.recolor(&both).0 && egg.files() == first);

    // The other one of a pair goes along, whichever is named.
    let egg = Egg::new("recolor-pair");
    let data = with_sides("knob = \"ball\"")(DATA.replace(knob, &same));
    fs::write(egg.0.join("character.toml"), data).unwrap();
    let (ok, said) = egg.recolor(&["red", "--clip", "angry", "--part", "ball"]);
    assert!(ok, "{said}");
    assert!(egg.files()[0].contains("knob_angry = \"ball_angry\""));
}

/// What somebody has drawn by hand for a clip is never taken out, and neither is one in a colour of its own.
#[test]
fn what_is_there_already_is_not_lost() {
    let egg = Egg::new("recolor-by-hand");
    let data = DATA
        .replace(
            "cheek = { bone = \"head\" }\n",
            "cheek = { bone = \"head\" }\ncheek_angry = { bone = \"head\" }\n",
        )
        .replace("[clip.angry]", "[rest]\n\"cheek_angry.opacity\" = 0\n\n[clip.angry]\n\"cheek_angry.opacity\" = [[0.0, 0], [1.0, 1], [2.0, 0]]");
    let steam =
        "<g id=\"cheek_angry\"><circle cx=\"500\" cy=\"200\" r=\"40\" fill=\"#EEEEEE\"/></g>\n";
    let drawing = DRAWING.replace("<circle id=\"eye\"", &format!("{steam}<circle id=\"eye\""));
    fs::write(egg.0.join("character.toml"), data).unwrap();
    fs::write(egg.0.join("drawing.svg"), drawing).unwrap();
    for _ in 0..2 {
        let (ok, said) = egg.recolor(&["red", "--clip", "angry"]);
        assert!(ok, "{said}");
        let [data, drawing] = egg.files();
        assert!(data.contains("\"cheek_angry.opacity\" = [[0.0, 0], [1.0, 1], [2.0, 0]]"));
        assert!(data.contains("\ncheek_angry = ") && drawing.contains(steam.trim()));
    }
    let before = egg.files();
    let (ok, said) = egg.recolor(&["red", "--clip", "angry", "--part", "cheek"]);
    assert!(!ok && said.contains("\"cheek_angry\" already"), "{said}");
    assert!(egg.files() == before);

    // Its own earlier work, which somebody shows in another clip as well.
    let egg = Egg::new("recolor-seen-elsewhere");
    assert!(egg.recolor(&["red", "--clip", "angry"]).0);
    let nod = "[clip.nod]\nlength = 1.0\n";
    let key = "\"knob_angry.opacity\" = [[0.0, 0], [0.5, 1], [1.0, 0]]\n";
    let data = egg.files()[0].replace(nod, &format!("{nod}{key}"));
    assert!(data.contains(key));
    fs::write(egg.0.join("character.toml"), data).unwrap();
    let before = egg.files();
    let (ok, said) = egg.recolor(&["green", "--clip", "angry"]);
    assert!(
        !ok && said.contains("[clip.nod] has keys for \"knob_angry\""),
        "{said}"
    );
    assert!(egg.files() == before);

    let egg = Egg::new("recolor-two-colours");
    let green = ["#00AA00", "--clip", "angry", "--part", "cheek"];
    assert!(egg.recolor(&green).0 && egg.recolor(&["red", "--clip", "angry"]).0);
    let [data, _] = egg.files();
    assert!(data.contains("\ncheek_angry = ") && data.contains("\nknob_angry = "));
    egg.is_fine();
}

/// What shines through goes on to do so, and a colour far from its own shades is found too.
#[test]
fn what_is_unusual_about_the_colours_stays() {
    let egg = Egg::new("recolor-glass");
    let glass = DRAWING.replace("class=\"skin\" cx=\"420\"", "fill=\"#2A56FF80\" cx=\"420\"");
    fs::write(egg.0.join("drawing.svg"), glass).unwrap();
    let (ok, said) = egg.recolor(&["red", "--clip", "angry", "--part", "knob"]);
    assert!(ok, "{said}");
    let drawing = &egg.files()[1];
    let knob = drawing.split("id=\"knob_angry\"").nth(1).unwrap();
    let fill = knob.split("fill=\"").nth(1).unwrap();
    assert!(fill.split('"').next().unwrap().ends_with("80"), "{fill}");

    let egg = Egg::new("recolor-far");
    let shapes = "<rect x=\"400\" y=\"150\" width=\"10\" height=\"1\" fill=\"#27354E\"/><rect x=\"400\" y=\"160\" width=\"50\" height=\"10\" fill=\"#03007F\"/><rect x=\"400\" y=\"170\" width=\"50\" height=\"10\" fill=\"#DBE6F8\"/>";
    let circle = "<circle class=\"skin\" cx=\"420\" cy=\"180\" r=\"30\"/>";
    fs::write(egg.0.join("drawing.svg"), DRAWING.replace(circle, shapes)).unwrap();
    let (ok, said) = egg.recolor(&["red", "--clip", "angry", "--part", "knob"]);
    assert!(ok, "{said}");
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
    let wanted = "[clip.angry]: knob_angry comes and goes in it, but nothing hides it anywhere else, so it is seen at rest and in every other clip that does not hide it. Write into [rest]: \"knob_angry.opacity\" = 0";
    assert!(ok && said.contains(wanted), "{said}");
}

/// Every example passes over in a clip of a game, with bodies, gradients, outlines and parts that others made.
#[test]
fn the_examples_pass_over_and_still_build() {
    for id in ["oren", "jalak", "naga", "kirana", "_template"] {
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
