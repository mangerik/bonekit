//! Runs the program itself on the smallest example and on broken copies of it.
#![allow(clippy::disallowed_types)]

#[path = "../../../tests/own.rs"]
mod own;

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::thread::spawn;
use std::time::Duration;

fn source(id: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../characters")
        .join(id)
}

/// An empty folder of its own for each test.
fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = own::remove(&folder);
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
    for id in ["oren", "kirana", "gupala", "raka", "jalak", "naga"] {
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

#[test]
fn a_new_character_builds_as_it_is_and_never_replaces_one() {
    let folder = scratch("new").join("characters/hero");
    let hero = folder.to_str().unwrap();
    let (ok, text) = bonekit(&["new", hero]);
    assert!(ok && text.contains("bonekit guide"), "{text}");
    let pointer = fs::read_to_string(folder.join("AGENTS.md")).unwrap();
    assert!(pointer.lines().count() == 4 && pointer.contains("`bonekit guide`"));
    let (ok, text) = bonekit(&["build", hero]);
    assert!(ok && folder.join("hero.bonekit").exists(), "{text}");
    fs::write(folder.join("drawing.svg"), "mine").unwrap();
    assert!(!bonekit(&["new", hero]).0);
    let kept = fs::read_to_string(folder.join("drawing.svg")).unwrap();
    assert_eq!(kept, "mine");
    assert!(!bonekit(&["new", "two words"]).0);
}

#[test]
fn a_new_mascot_stands_and_plays_clips() {
    let folder = scratch("mascot").join("pip");
    let pip = folder.to_str().unwrap();
    let (ok, text) = bonekit(&["new", pip, "--mascot"]);
    assert!(ok, "{text}");
    let pointer = fs::read_to_string(folder.join("AGENTS.md")).unwrap();
    assert!(pointer.contains("`bonekit guide`") && pointer.contains("`bonekit guide mascot`"));
    let (ok, text) = bonekit(&["build", pip]);
    assert!(ok, "{text}");
    let bytes = fs::read(folder.join("pip.bonekit")).unwrap();
    assert_eq!(bytes[8..12], 2u32.to_le_bytes());
    let end = 16 + u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let head: serde_json::Value = serde_json::from_slice(&bytes[16..end]).unwrap();
    assert_eq!(head["kind"], "mascot");
    for name in [
        "jump_speed",
        "gravity",
        "walk_speed",
        "run_speed",
        "gaits",
        "lower",
        "dust",
    ] {
        assert!(head.get(name).is_none(), "{name}");
    }
    let clips = head["clips"].as_array().unwrap().iter();
    let clips: Vec<&str> = clips.map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(clips, ["idle", "wave", "cheer", "nod", "talk"]);
    // The only hint is that it is still the template.
    let (_, text) = bonekit(&["check", pip]);
    assert_eq!(text.matches("hint: ").count(), 1, "{text}");
    assert!(text.contains("those of the template of bonekit new"));
    let (ok, text) = bonekit(&["look", pip, "--clip", "walk"]);
    assert!(
        !ok && text.contains("only idle, wave, cheer, nod, talk"),
        "{text}"
    );
}

/// A picture for tests: a red drop with a dark outline and a white eye, on light paper.
fn drop_picture(file: &Path) {
    let size = 200u32;
    let mut pixels = vec![];
    for y in 0..size {
        for x in 0..size {
            let from = |a: f64, b: f64| (f64::from(x) - a).hypot((f64::from(y) - b) * 0.8);
            pixels.extend(match () {
                () if from(80.0, 80.0) < 14.0 => [255u8, 255, 255],
                () if from(100.0, 100.0) < 60.0 => [214, 40, 50],
                () if from(100.0, 100.0) < 70.0 => [30, 16, 24],
                () => [230, 234, 240],
            });
        }
    }
    let mut encoder = png::Encoder::new(fs::File::create(file).unwrap(), size, size);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
}

#[test]
fn a_mascot_begins_as_a_picture() {
    let place = scratch("after-a-picture");
    let [file, folder, both] = ["drop.png", "pip", "both.png"].map(|n| place.join(n));
    drop_picture(&file);
    let [file, pip, both] = [&file, &folder, &both].map(|p| p.to_str().unwrap());
    let (ok, text) = bonekit(&["new", pip, "--mascot", "--picture", file]);
    assert!(ok && text.contains("bonekit guide picture"), "{text}");
    assert_eq!(
        fs::read(folder.join("picture.png")).unwrap(),
        fs::read(file).unwrap()
    );
    // No move is given to it that it may not be made for.
    let data = fs::read_to_string(folder.join("character.toml")).unwrap();
    assert!(data.contains("kind = \"mascot\"") && !data.contains("[clip"));
    let pointer = fs::read_to_string(folder.join("AGENTS.md")).unwrap();
    assert!(pointer.contains("`bonekit guide picture`"));

    let same = |text: &str| -> u32 {
        let (_, end) = text.split_once("look the same in ").expect(text);
        end.split(' ').next().unwrap().parse().unwrap()
    };
    let (ok, text) = bonekit(&["look", pip, "--picture", "-o", both]);
    assert!(
        ok && same(&text) > 95 && text.contains("no mistakes and no hints"),
        "{text}"
    );
    let picture = png::Decoder::new(BufReader::new(fs::File::open(both).unwrap()));
    let info = picture.read_info().unwrap();
    assert_eq!((info.info().width, info.info().height), (1600, 800));
    // It stands on the whole sheet too, and what is drawn otherwise is no longer the same.
    let drawing = folder.join("drawing.svg");
    let text = fs::read_to_string(&drawing).unwrap();
    let blue = text.replace("id=\"t2\" fill=\"#", "id=\"t2\" fill=\"#0000FF\" class=\"");
    assert_ne!(text, blue);
    fs::write(&drawing, blue).unwrap();
    let (ok, text) = bonekit(&["look", pip]);
    assert!(ok && same(&text) < 40, "{text}");

    // What cannot be done is said, and then nothing is made.
    let other = place.join("other");
    let other = other.to_str().unwrap();
    let toml = folder.join("character.toml");
    let (ok, text) = bonekit(&[
        "new",
        other,
        "--mascot",
        "--picture",
        toml.to_str().unwrap(),
    ]);
    assert!(!ok && text.contains("no PNG"), "{text}");
    assert!(!bonekit(&["new", other, "--picture", file]).0);
    assert!(!Path::new(other).exists());
    let (ok, text) = bonekit(&["new", pip, "--mascot", "--picture", file]);
    assert!(!ok && text.contains("cannot be made"), "{text}");
    fs::remove_file(folder.join("picture.png")).unwrap();
    let (ok, text) = bonekit(&["look", pip, "--picture"]);
    assert!(!ok && text.contains("there is no picture.png"), "{text}");
    let (ok, text) = bonekit(&["look", pip, "--picture", "--clip", "idle"]);
    assert!(!ok && text.contains("without --clip"), "{text}");
}

/// What has no meaning for a mascot is refused where it stands, and what is missing is not asked for.
#[test]
fn a_mascot_is_told_what_belongs_to_a_game() {
    let data = "character.toml";
    let mark = "shadow = [110, 13]";
    let in_head = |line: &str| format!("{mark}\n{line}");
    let heads = [
        (
            "collision = [9, 9]",
            "[character] collision: only a character for a game has it",
        ),
        (
            "jump_speed = 900",
            "[character] jump_speed: only a character for a game has it",
        ),
        (
            "gravity = 2",
            "[character] gravity: only a character for a game has it",
        ),
        (
            "dust = \"feet\"",
            "[character] dust: only a character for a game has it",
        ),
        (
            "body = \"two_legs\"",
            "bone \"hips\" is missing, every two_legs character needs it",
        ),
    ];
    let heads = heads.map(|(line, wanted)| (in_head(line), wanted));
    let mut cases: Vec<_> = heads
        .iter()
        .map(|(to, wanted)| (data, mark, &to[..], *wanted))
        .collect();
    cases.extend([
        (data, "\"mascot\"", "\"maskot\"", "there is no \"maskot\", expected one of \"game\", \"mascot\", \"ui\""),
        (data, "kind = \"mascot\"\n", "", "[character]: missing \"body\""),
        (data, "\n[idle]\n", "\n[walk]\nhead = 3\n[idle]\n", "[walk]: a mascot has [idle] and clips of its own"),
        (data, "\n[idle]\n", "\n[attack2]\nhead = 3\n[idle]\n", "[attack2]: a mascot has [idle] and clips of its own"),
        (data, "[clip.nod]", "[block]", "[block]: a mascot has [idle] and clips of its own"),
        (data, "[clip.nod]", "[clip.hurt]", "\"hurt\" cannot be the name of an own clip"),
        (
            data,
            "\n[idle]\n",
            "\n[effects]\nstar = { frames = [\"glint\"], clips = [\"hit\"], at = [0, 0] }\n[idle]\n",
            "[effects] star: this mascot has no [clip.hit]",
        ),
        (
            data,
            "[chains]",
            "[legs]\nn = { bones = [\"body\", \"arm_l1\", \"arm_l2\"], ball = [183, 628], phase = 0.5 }\n[chains]",
            "[legs] n: \"phase\" is for walking, leave it out of a mascot",
        ),
    ]);
    broken("_mascot", &cases);
}

/// The JSON at the beginning of a character file.
fn head_of(file: &Path) -> serde_json::Value {
    let bytes = fs::read(file).unwrap();
    let end = 16 + u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&bytes[16..end]).unwrap()
}

#[test]
fn a_switch_and_a_loader_begin_as_templates() {
    let place = scratch("drawn-things");
    let clips = [
        (
            "switch",
            &["idle", "click"][..],
            &["on", "hover", "press"][..],
        ),
        ("loader", &["idle", "done"][..], &[][..]),
    ];
    for (what, clips, states) in clips {
        let folder = place.join(what);
        let thing = folder.to_str().unwrap();
        let (ok, text) = bonekit(&["new", thing, &format!("--{what}")]);
        assert!(ok, "{text}");
        let pointer = fs::read_to_string(folder.join("AGENTS.md")).unwrap();
        assert!(pointer.contains("`bonekit guide ui`"), "{pointer}");
        let (ok, text) = bonekit(&["build", thing]);
        assert!(ok, "{text}");
        let head = head_of(&folder.join(format!("{what}.bonekit")));
        // The players know it as a mascot, with the box besides.
        assert_eq!(head["kind"], "mascot");
        assert_eq!(head["box"][2], 240.0);
        let has = head["clips"].as_array().unwrap().iter();
        let has: Vec<&str> = has.map(|c| c["name"].as_str().unwrap()).collect();
        assert_eq!(has, clips);
        // Only a file with states is closed to the readers of before, which would leave a switch off that is on.
        let bytes = fs::read(folder.join(format!("{what}.bonekit"))).unwrap();
        assert_eq!(bytes[8], if states.is_empty() { 2 } else { 3 });
        let has = head.get("states").map(|s| s.as_array().unwrap());
        assert_eq!(has.is_none(), states.is_empty());
        let has = has.into_iter().flatten();
        let has: Vec<&str> = has.map(|s| s["name"].as_str().unwrap()).collect();
        assert_eq!(has, states);
        let (_, text) = bonekit(&["check", thing]);
        assert_eq!(text.matches("hint: ").count(), 1, "{text}");
        assert!(text.contains("those of the template of bonekit new"));
    }
    let both = place.join("both");
    let both = both.to_str().unwrap();
    for more in [["--switch", "--loader"], ["--mascot", "--switch"]] {
        let (ok, _) = bonekit(&["new", both, more[0], more[1]]);
        assert!(!ok && !Path::new(both).exists(), "{more:?}");
    }
}

/// Whoever wants a finished one gets it by its name, small enough, without a mistake or a hint, and as the page shows it.
#[test]
fn every_finished_component_can_be_taken() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let place = scratch("taken");
    for one in bonekit_core::FINISHED {
        let source = root.join("components").join(one.name);
        let folder = place.join(format!("my-{}", one.name));
        let thing = folder.to_str().unwrap();
        let (ok, said) = bonekit(&["new", thing, "--from", one.name]);
        assert!(ok, "{said}");
        let html = fs::read_to_string(folder.join("use.html")).unwrap();
        assert_eq!(html.lines().count(), 1, "{}", one.name);
        let own = format!("src=\"my-{}.bonekit\"", one.name);
        assert_eq!(html.matches(&own).count(), 1, "{html}");
        assert!(said.contains(html.trim_end()), "{said}");
        assert!(folder.join("drawn.css").exists());

        // The colours are where the guide says.
        let drawing = fs::read_to_string(folder.join("drawing.svg")).unwrap();
        let (styles, shapes) = drawing.split_once("</style>").unwrap();
        assert!(styles.contains('#'), "{}", one.name);
        for kind in ["fill=\"#", "stroke=\"#", "color=\"#"] {
            assert!(!shapes.contains(kind), "{}: {kind}", one.name);
        }

        let (ok, said) = bonekit(&["check", thing]);
        assert!(ok && !said.contains("hint: "), "{said}");
        let (ok, said) = bonekit(&[
            "build",
            source.to_str().unwrap(),
            "-o",
            place.to_str().unwrap(),
        ]);
        assert!(ok, "{said}");
        let file = format!("{}.bonekit", one.name);
        let built = fs::read(place.join(&file)).unwrap();
        assert!(built.len() <= 50_000, "{file} has {} bytes", built.len());
        if std::env::var_os("BONEKIT_WRITE").is_some() {
            fs::write(source.join(&file), &built).unwrap();
        }
        let kept = fs::read(source.join(&file)).unwrap_or_default();
        assert!(
            kept == built,
            "{file} is old: BONEKIT_WRITE=1 cargo test -p bonekit-cli"
        );
    }
    let folders = fs::read_dir(root.join("components")).unwrap();
    let folders = folders.filter(|f| f.as_ref().unwrap().path().is_dir());
    assert_eq!(folders.count(), bonekit_core::FINISHED.len());
    let (ok, said) = bonekit(&["new", place.join("no").to_str().unwrap(), "--from", "dog"]);
    assert!(!ok && said.contains("switch, night, checkbox"), "{said}");
    // The ones that left say in one line which one does the same job.
    for (old, now) in [("egg", "switch"), ("trash", "bin"), ("mole", "button")] {
        let folder = place.join("old");
        let (ok, said) = bonekit(&["new", folder.to_str().unwrap(), "--from", old]);
        assert!(!ok && !folder.exists() && said.trim_end().lines().count() == 1);
        let wanted = format!("\"{old}\" is gone. \"{now}\" does the same job");
        assert!(said.contains(&wanted), "{said}");
    }
}

/// Outlines, gradients and many colours are only pointed at, and only in what is drawn for a page.
#[test]
fn what_makes_a_drawn_thing_look_old_is_pointed_at() {
    let guide = fs::read_to_string(source("").join("../docs/guide.md")).unwrap();
    let knob = "<g id=\"knob\">";
    let many: String = (0..9)
        .map(|i| format!("<circle cx=\"64\" cy=\"64\" r=\"9\" fill=\"#{i}{i}4488\"/>"))
        .collect();
    let gradient = "<linearGradient id=\"g\"><stop stop-color=\"#112233\"/><stop offset=\"1\" stop-color=\"#445566\"/></linearGradient><g id=\"knob\"><circle cx=\"64\" cy=\"64\" r=\"9\" fill=\"url(#g)\"/>";
    let cases = [
        ("", knob.to_string()),
        (
            "outline",
            format!(
                "{knob}<circle cx=\"64\" cy=\"64\" r=\"9\" fill=\"#FFFFFF\" stroke=\"#17181B\" stroke-width=\"4\"/>"
            ),
        ),
        (
            "outline",
            "<g id=\"knob\" data-line=\"6\"><circle id=\"k_s\" cx=\"64\" cy=\"64\" r=\"46\"/>"
                .to_string(),
        ),
        ("gradient", gradient.to_string()),
        ("many-colours", format!("{knob}{many}")),
    ];
    let found = |folder: &Path| {
        let (code, report) = json(&["check", "--json", folder.to_str().unwrap()]);
        assert_eq!(code, Some(0), "{report}");
        let hints = report["hints"].as_array().unwrap().iter();
        let codes = hints.map(|h| h["code"].as_str().unwrap().to_string());
        codes.filter(|c| c != "copied-drawing").collect::<Vec<_>>()
    };
    for (i, (code, to)) in cases.iter().enumerate() {
        let folder = changed(
            &format!("old-look{i}"),
            "_switch",
            &[("drawing.svg", knob, to)],
        );
        let wanted: Vec<_> = Some(*code).filter(|c| !c.is_empty()).into_iter().collect();
        assert_eq!(found(&folder), wanted);
        assert!(guide.contains(&format!("| `{code}` |")) || code.is_empty());
    }
    // The mascot has all of that, and nobody minds.
    let codes = found(&source("_mascot"));
    assert!(codes.is_empty(), "{codes:?}");
}

/// Each part with a point of its own gets a bone, whatever the order of the file, and the others go along.
#[test]
fn a_part_that_turns_gets_its_bone() {
    let parts = "middle = { on = \"knob\" }\neyes = { on = \"middle\" }\n";
    let folder = changed(
        "pivots",
        "_switch",
        &[
            (
                "character.toml",
                "middle = { on = \"knob\" }\neyes = { on = \"knob\" }\n",
                "",
            ),
            (
                "character.toml",
                "track = {}\n",
                &format!("{parts}track = {{}}\n"),
            ),
        ],
    );
    let file = folder.join("built.bonekit");
    let (ok, text) = bonekit(&[
        "build",
        folder.to_str().unwrap(),
        "-o",
        file.to_str().unwrap(),
    ]);
    assert!(ok, "{text}");
    let head = head_of(&file);
    let bones = head["bones"].as_array().unwrap().iter();
    let bones: Vec<_> = bones
        .map(|b| (b["name"].as_str().unwrap(), b["parent"].as_str()))
        .collect();
    assert_eq!(
        bones,
        [
            ("root", None),
            ("lit", Some("root")),
            ("knob", Some("root")),
            ("petals", Some("knob"))
        ]
    );
    // `eyes` hang on `middle`, which hangs on the knob.
    let skins = head["skins"].as_array().unwrap();
    let of = |part: &str| {
        let named = |s: &&serde_json::Value| s["parts"][0]["name"] == part;
        let skin = skins.iter().find(named);
        skin.unwrap_or_else(|| panic!("{part}: {head}"))["weights"][0]["bone"].clone()
    };
    assert_eq!([of("middle"), of("eyes")], ["knob", "knob"]);
}

#[test]
fn a_drawn_thing_is_told_what_it_has_no_use_for() {
    let data = "character.toml";
    let mark = "kind = \"ui\" ";
    let line = "box = [0, 0, 240, 128]";
    let head = |more: &str| format!("{more}\n{mark}");
    let heads = [
        (
            "body = \"two_legs\"",
            "[character] body: a ui character does not stand anywhere",
        ),
        (
            "origin = [1, 2]",
            "[character] origin: a ui character does not stand anywhere",
        ),
        (
            "shadow = [9, 9]",
            "[character] shadow: a ui character does not stand anywhere",
        ),
        (
            "dust = \"knob\"",
            "[character] dust: nothing in a ui character raises dust",
        ),
    ];
    let heads = heads.map(|(line, wanted)| (head(line), wanted));
    let mut cases: Vec<_> = heads
        .iter()
        .map(|(to, wanted)| (data, mark, &to[..], *wanted))
        .collect();
    cases.extend([
        (data, line, "", "[character]: missing \"box\""),
        (
            data,
            line,
            "box = [0, 0, 240, 0]",
            "[character] box: its width and its height have to be above 0",
        ),
        (
            data,
            mark,
            "pixels = 9\nkind = \"ui\" ",
            "[character] pixels: has to be from 50 to 4000",
        ),
        (
            data,
            "[rest]",
            "[walk]\nknob = 3\n[rest]",
            "[walk]: a ui character has [idle] and clips of its own",
        ),
        (
            data,
            "[rest]",
            "[facing_left]\nbones = []\n[rest]",
            "[facing_left]: a ui character has no such section",
        ),
        (
            data,
            "petals = { at = [64, 64], on = \"knob\" }",
            "petals = { at = [64, 64], on = \"knop\" }",
            "\"petals\" hangs on \"knop\", which is no bone and no part in one piece",
        ),
        (
            data,
            "knob = { at = [64, 64] }",
            "knob = { at = [64, 64], on = \"petals\" }",
            "hang on each other in a circle",
        ),
        (
            data,
            "[rest]",
            "[bones]\nknob = [\"root\", [64, 64]]\n[rest]",
            "[parts] knob: a bone has the same name",
        ),
        (
            data,
            "track = {}",
            "track = { bone = \"root\", at = [1, 1] }",
            "[parts] track: it has a bone already",
        ),
        (
            data,
            "[clip.click]\n",
            "[clip.click]\ntrack = 3\n",
            "the part \"track\" cannot move yet",
        ),
    ]);
    broken("_switch", &cases);
    // The box and the pivots are for this kind alone.
    let cases = [
        (
            data,
            "shadow = [110, 13]",
            "shadow = [110, 13]\nbox = [0, 0, 9, 9]",
            "[character] box: only a character with kind = \"ui\" has it",
        ),
        (
            data,
            "[parts]\n",
            "[parts]\nhat = { bone = \"head\", at = [1, 1] }\n",
            "[parts] hat: at and on are only for a character with kind = \"ui\"",
        ),
    ];
    broken("_mascot", &cases);
}

#[test]
fn mistakes_in_lasting_states_are_explained() {
    let data = "character.toml";
    let mark = "[state.hover]\n";
    let cases = [
        (
            "length = 0",
            "[state.hover] length must be a number above 0",
        ),
        ("length = \"a\"", "[state.hover] length"),
        ("fade = \"slow\"", "[state.hover] fade"),
        ("loop = 1", "[state.hover] loop must be true or false"),
        ("hold = true", "[state.hover] hold: no such bone"),
        ("knop = 3", "[state.hover] knop: no such bone"),
        ("track = 3", "the part \"track\" cannot move yet"),
        (
            "[state.on2-3]\nknob = 3",
            "\"on2-3\" cannot be the name of a state",
        ),
    ];
    let cases: Vec<_> = cases
        .iter()
        .map(|(line, wanted)| (format!("{mark}{line}\n"), *wanted))
        .collect();
    let cases: Vec<_> = cases
        .iter()
        .map(|(to, wanted)| (data, mark, &to[..], *wanted))
        .collect();
    broken("_switch", &cases);
    broken(
        "_template",
        &[(
            data,
            "[parts]",
            "[state.hover]\nhead = 3\n[parts]",
            "[state.hover]: a character for a game has no states yet",
        )],
    );
}

#[test]
fn mistakes_in_reactions_and_marks_are_explained() {
    let mark = "[clip.click]\nlength = 0.7\n";
    let on = |line: &str| format!("[on]\n{line}\n{mark}");
    let marks = |line: &str| format!("{mark}marks = {line}\n");
    let cases = [
        (
            on("click = \"clik\""),
            "[on] click: there is no [clip.clik]; there is \"click\"",
        ),
        (
            on("click = [\"click\", \"idle\"]"),
            "[on] click: there is no [clip.idle]",
        ),
        (
            on("click = \"\""),
            "[on] click: it needs the name of a clip",
        ),
        (on("hold = []"), "[on] hold: it needs the name of a clip"),
        (on("hold = 3"), "[on] hold: it needs the name of a clip"),
        (
            on("seen = { again = true }"),
            "[on] seen: it needs the name of a clip",
        ),
        (
            on("seen = { clip = \"click\", again = 1 }"),
            "[on] seen: again must be true or false",
        ),
        (
            on("seen = { clip = \"click\", often = true }"),
            "[on] seen: unknown setting \"often\"",
        ),
        (
            on("dblclick = \"click\""),
            "[on] dblclick: there is no such event",
        ),
        (
            marks("[[0.8, \"pop\"]]"),
            "[clip.click] marks: \"pop\" at 0.8 s is outside the clip, which lasts 0.70 s",
        ),
        (marks("[[-0.1, \"pop\"]]"), "is outside the clip"),
        (
            marks("[[0.1, \"\"]]"),
            "[clip.click] marks must be a list of [second, \"name\"]",
        ),
        (
            marks("[0.1, \"pop\"]"),
            "[clip.click] marks must be a list of [second, \"name\"]",
        ),
        (
            format!("[state.x]\nmarks = [[0, \"a\"]]\n{mark}"),
            "[state.x] marks: only the clips",
        ),
    ];
    let data = "character.toml";
    let cases: Vec<_> = cases
        .iter()
        .map(|(to, wanted)| (data, mark, &to[..], *wanted))
        .collect();
    broken("_switch", &cases);
    broken(
        "_template",
        &[
            (
                data,
                "[parts]",
                "[on]\nclick = \"attack\"\n[parts]",
                "[on]: a character for a game has no reactions yet",
            ),
            (
                data,
                "[parts]",
                "[attack]\nmarks = [[0.1, \"swish\"]]\n[parts]",
                "[attack] marks: only the clips [clip.name] of kind = \"mascot\"",
            ),
        ],
    );
}

#[test]
fn mistakes_in_what_follows_the_pointer_are_explained() {
    let follow = |line: &str| format!("[follow]\n{line}\n[parts]");
    let check = |id: &str, cases: &[(&str, &str)]| {
        let cases: Vec<_> = cases.iter().map(|(l, m)| (follow(l), *m)).collect();
        let cases: Vec<_> = cases
            .iter()
            .map(|(to, wanted)| ("character.toml", "[parts]", &to[..], *wanted))
            .collect();
        broken(id, &cases);
    };
    check(
        "_switch",
        &[
            ("", "[follow]: nothing here follows. Name a part"),
            ("knob = 0", "[follow]: nothing here follows"),
            ("eyes = 1", "[follow] eyes: there are no [eyes]"),
            (
                "track = 5",
                "[follow] track: this part has no point of its own",
            ),
            ("knop = 5", "there is no such bone or part"),
            ("knop = 5", "\"knob\""),
            (
                "knob.pos = [6, 4]",
                "a name with a dot needs quotes: \"knob.pos\"",
            ),
            ("knob = 46", "[follow] knob: at most 45 degrees"),
            ("knob = [40, 40]", "[follow] knob: at most 45 degrees"),
            ("knob = \"far\"", "[follow] knob: it needs how far it goes"),
            ("knob = nan", "[follow] knob: it needs how far it goes"),
            (
                "knob = { delay = 0.2 }",
                "[follow] knob: it needs how far it goes",
            ),
            (
                "knob = { most = 5, delay = 4 }",
                "delay must be from 0 to 3 seconds",
            ),
            ("knob = { most = 5, slow = 1 }", "unknown setting \"slow\""),
            ("\"knob.pos\" = 60", "[follow] knob.pos: at most 32 units"),
            (
                "knob = 5\nreach = 0",
                "[follow] reach must be a number above 0",
            ),
            (
                "knob = 5\nforget = -1",
                "[follow] forget must be a number above 0",
            ),
        ],
    );
    check(
        "_mascot",
        &[
            ("eyes = 1.2", "[follow] eyes: from 0, not at all, to 1"),
            (
                "scarf = 4",
                "[follow] scarf: a part follows with its bone, write body",
            ),
            ("arm_left = 4", "write arm_l1 or arm_l2"),
            ("leaf_l1 = 45\nleaf_l2 = nan", "[follow] leaf_l2: it needs"),
        ],
    );
    check(
        "_template",
        &[(
            "head = 5",
            "a character for a game follows when the game says look_to(point)",
        )],
    );
    broken(
        "_mascot",
        &[
            (
                "character.toml",
                "damping = 8 }\n\n",
                "damping = 8, limit = 0.35 }\n\n[follow]\nleaf_r1 = 25\n\n",
                "[follow] leaf_r1: at most 20 degrees, which is the limit of its chain \"leaf_r\"",
            ),
            (
                "character.toml",
                "\n# What swings by itself.\n",
                "hand = [\"arm_l2\", [182, 628]]\n[legs]\nl = { bones = [\"arm_l1\", \"arm_l2\", \"hand\"], ball = [182, 640], bend = 1 }\n[follow]\narm_l1 = 5\n",
                "[follow] arm_l1: a leg follows its foot",
            ),
        ],
    );
    let still = [(
        "character.toml",
        "eye_travel = [9, 8]",
        "eye_travel = [0, 0]",
    )];
    let folder = changed("follow-still", "_mascot", &still);
    let file = folder.join("character.toml");
    // Neither the iris nor the whole eye goes anywhere.
    let text = fs::read_to_string(&file).unwrap();
    let text = text.replace("depth = [7, 5]", "depth = [0, 0]");
    fs::write(&file, format!("{text}\n[follow]\neyes = 1\n")).unwrap();
    let (ok, text) = bonekit(&["check", folder.to_str().unwrap()]);
    assert!(
        !ok && text.contains("[follow] eyes: these eyes cannot move"),
        "{text}"
    );
}

/// One line is enough for a mascot, and the words of look say what came of it.
#[test]
fn one_line_makes_a_mascot_follow() {
    let on = "\n[follow]\n[clip.nod]\n";
    let folder = changed(
        "follow",
        "_mascot",
        &[("character.toml", "\n[clip.nod]\n", on)],
    );
    let folder = folder.to_str().unwrap();
    let file = format!("{folder}/built.bonekit");
    let (ok, text) = bonekit(&["build", folder, "-o", &file]);
    assert!(ok, "{text}");
    assert_eq!(fs::read(&file).unwrap()[8], 5);
    let (ok, words) = bonekit(&["look", folder, "--clip", "follow"]);
    let wanted = "\nfollows the pointer: eyes 1, head 6 degrees after 0.3 s, head.pos 9 8 after 0.3 s, body 2.5 degrees after 0.55 s; it goes furthest from 756 units on, and looks ahead after 2.5 s without movement\n";
    assert!(ok && words.contains(wanted), "{words}");
    assert!(words.contains("follow up left"), "{words}");
    let (ok, text) = bonekit(&[
        "look",
        source("_mascot").to_str().unwrap(),
        "--clip",
        "follow",
    ]);
    assert!(!ok && text.contains("follow"), "{text}");
}

/// Only a file with something that an older reader would miss gets the version that it refuses.
#[test]
fn reactions_and_marks_have_a_version_of_their_own_and_look_names_them() {
    let build = |name: &str, id: &str, more: &str, mark: &str| {
        let to = format!("{mark}{more}");
        let folder = changed(name, id, &[("character.toml", mark, &to)]);
        let file = folder.join("built.bonekit");
        let (ok, text) = bonekit(&[
            "build",
            folder.to_str().unwrap(),
            "-o",
            file.to_str().unwrap(),
        ]);
        assert!(ok, "{text}");
        let (_, words) = bonekit(&["look", folder.to_str().unwrap()]);
        (fs::read(file).unwrap()[8], words)
    };
    let nod = "[clip.nod]\n";
    assert_eq!(build("on-none", "_mascot", "", nod).0, 2);
    assert_eq!(build("on-state", "_switch", "", "[clip.click]\n").0, 3);
    let (version, words) = build(
        "on-marks",
        "_mascot",
        "marks = [[0.7, \"b\"], [0.3, \"a\"]]\n",
        nod,
    );
    assert_eq!(version, 4);
    assert!(
        words.contains("\nmarks of nod: a 0.30, b 0.70\n") && !words.contains("reactions:"),
        "{words}"
    );
    let on = "[on]\nseen = \"wave\"\nclick = [\"nod\", \"cheer\"]\n";
    let to = format!("length = 1.0\n{on}[clip.other]\n");
    let (version, words) = build("on-on", "_mascot", &to, nod);
    assert_eq!(version, 4);
    assert!(
        words.contains("\nreactions: seen plays wave once; click plays nod, then cheer\n"),
        "{words}"
    );
    let to = to.replace("\"wave\"", "{ clip = \"wave\", again = true }");
    let (_, words) = build("on-again", "_mascot", &to, nod);
    assert!(words.contains("seen plays wave each time"), "{words}");
}

/// And a name of the page's own is no oversight.
#[test]
fn oversights_in_lasting_states_are_pointed_at() {
    let mark = "[state.hover]\n\"knob.scale\" = [1.09, 1.09]\n";
    let cases = [
        (
            "[state.empty]\n",
            Some(("empty-state", "[state.empty]: nothing is in it")),
        ),
        (
            "[state.hovered]\nknob = 9\n",
            Some(("unknown-state", "there is \"hover\"")),
        ),
        (
            "[state.checked]\nknob = 9\n",
            Some(("unknown-state", "there is \"on\"")),
        ),
        (
            "[state.bussy]\nknob = 9\n",
            Some(("unknown-state", "there is \"busy\"")),
        ),
        ("[state.listening]\nknob = 9\n", None),
    ];
    let guide = fs::read_to_string(source("").join("../docs/guide.md")).unwrap();
    let codes = |name: &str, to: &str| {
        let folder = changed(name, "_switch", &[("character.toml", mark, to)]);
        let (_, report) = json(&["check", "--json", folder.to_str().unwrap()]);
        let hints = report["hints"].as_array().unwrap().iter();
        let found: Vec<_> = hints
            .filter(|h| h["code"] != "copied-drawing")
            .map(|h| {
                (
                    h["code"].to_string(),
                    h["text"].to_string(),
                    h["line"].clone(),
                )
            })
            .collect();
        found
    };
    for (i, (more, wanted)) in cases.iter().enumerate() {
        let found = codes(&format!("state-hint{i}"), &format!("{mark}{more}"));
        let Some((code, text)) = wanted else {
            assert!(found.is_empty(), "{found:?}");
            continue;
        };
        let text = text.replace('"', "\\\"");
        assert!(found.len() == 1 && found[0].0.contains(code), "{found:?}");
        assert!(
            found[0].1.contains(&text) && found[0].2.is_u64(),
            "{found:?}"
        );
        assert!(guide.contains(&format!("| `{code}` |")), "{code}");
    }
    // The other way round press would lie under hover, which is there whenever a mouse presses.
    let press = "[state.press]\nfade = 0.08\n\"knob.scale\" = [1.13, 0.87]\n";
    let text = fs::read_to_string(source("_switch").join("character.toml")).unwrap();
    assert!(text.contains(&format!("{mark}\n{press}")));
    let folder = changed(
        "state-covered",
        "_switch",
        &[
            ("character.toml", press, ""),
            ("character.toml", mark, &format!("{press}\n{mark}")),
        ],
    );
    let (_, text) = bonekit(&["check", folder.to_str().unwrap()]);
    assert!(
        text.contains("[state.press]: with a mouse it is never seen"),
        "{text}"
    );
    assert!(guide.contains("| `covered-state` |"));
}

#[test]
fn mistakes_in_values_are_explained() {
    let mark = "[clip.click]\nlength = 0.7\n";
    let value = |lines: &str| format!("[value.far]\n{lines}\n{mark}");
    let cases = [
        (
            value("clip = \"clik\""),
            "[value.far] clip: there is no [clip.clik]; there is \"click\"",
        ),
        (
            value("clip = \"idle\""),
            "[value.far] clip: [idle] goes on by itself and has no way from 0 to 1",
        ),
        (
            value("clip = \"state.on\""),
            "[value.far] clip: [state.on] goes on by itself",
        ),
        (value("clip = 3"), "[value.far] clip must be the name"),
        (value(""), "[value.far]: it needs the clip"),
        (value("ease = 0.2"), "[value.far]: it needs the clip"),
        (
            value("clip = \"click\"\nease = 4"),
            "[value.far] ease must be from 0 to 3 seconds",
        ),
        (
            value("clip = \"click\"\nstill = 40"),
            "[value.far] still must be from 0 to 1",
        ),
        (
            value("clip = \"click\"\nmost = 1"),
            "[value.far]: unknown setting \"most\"",
        ),
        (
            format!("[value.a-b]\nclip = \"click\"\n{mark}"),
            "\"a-b\" cannot be the name of a value",
        ),
    ];
    let data = "character.toml";
    let cases: Vec<_> = cases
        .iter()
        .map(|(to, wanted)| (data, mark, &to[..], *wanted))
        .collect();
    broken("_switch", &cases);
    broken(
        "_template",
        &[(
            data,
            "[parts]",
            "[value.far]\nclip = \"wave\"\n[parts]",
            "[value.far]: a character for a game has no values yet",
        )],
    );
}

/// The version, what look says, and what check points at.
#[test]
fn values_have_a_version_of_their_own_and_oversights_in_them_are_pointed_at() {
    let mark = "[clip.click]\n";
    let slide = "[clip.slide]\nlength = 1\npetals = [[0, 0], [1, 9]]\n";
    let value = "[value.volume]\nclip = \"slide\"\n";
    let make = |name: &str, more: &str| {
        let to = format!("{more}{mark}");
        changed(name, "_switch", &[("character.toml", mark, &to)])
    };
    let folder = make("value-good", &format!("{slide}{value}"));
    let folder = folder.to_str().unwrap();
    let file = format!("{folder}/built.bonekit");
    let (ok, text) = bonekit(&["build", folder, "-o", &file]);
    assert!(ok, "{text}");
    assert_eq!(fs::read(&file).unwrap()[8], 6);
    let picture = format!("{folder}/five.png");
    let sheet = [
        "look",
        folder,
        "--clip",
        "value.volume",
        "--moments",
        "5",
        "-o",
        &picture,
    ];
    let (ok, words) = bonekit(&sheet);
    assert!(ok, "{words}");
    let png = fs::read(&picture).unwrap();
    let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    assert!(side(16) > 3 * side(20), "five side by side");
    assert!(
        words.contains("value volume moves through the clip slide: a slider, a progress bar or")
            && ["0.00:", "0.25:", "1.00:"]
                .iter()
                .all(|n| words.contains(&format!("\nvalue.volume {n}"))),
        "{words}"
    );
    let (ok, words) = bonekit(&["look", folder, "--clip", "value.volum"]);
    assert!(!ok && words.contains("value.volume"), "{words}");

    let state = "[state.busy]\npetals = 3\n";
    let back = "[clip.back]\nlength = 1\npetals = [[0, 0], [0.5, 9], [1, 0]]\n";
    let cases = [
        (format!("{slide}{value}"), None),
        (format!("{slide}[value.scroll]\nclip = \"slide\"\n"), None),
        (
            format!("{back}[value.volume]\nclip = \"back\"\n"),
            Some(("same-ends", "[clip.back] ends as it begins")),
        ),
        (
            format!("{slide}{value}{state}"),
            Some(("covered-value", "[value.volume] and [state.busy] both move")),
        ),
        (
            format!("{slide}{value}[value.late]\nclip = \"slide\"\n"),
            Some(("covered-value", "[value.volume] and [value.late] both move")),
        ),
        (
            format!("{slide}[value.scrol]\nclip = \"slide\"\n"),
            Some(("unknown-value", "only to [value.scroll]")),
        ),
    ];
    let guide = fs::read_to_string(source("").join("../docs/guide.md")).unwrap();
    for (i, (more, wanted)) in cases.iter().enumerate() {
        let folder = make(&format!("value-hint{i}"), more);
        let (_, report) = json(&["check", "--json", folder.to_str().unwrap()]);
        let hints = report["hints"].as_array().unwrap().iter();
        let found: Vec<_> = hints.filter(|h| h["code"] != "copied-drawing").collect();
        let Some((code, text)) = wanted else {
            assert!(found.is_empty(), "{found:?}");
            continue;
        };
        assert!(
            found.len() == 1
                && found[0]["code"] == *code
                && found[0]["text"].as_str().unwrap().contains(text)
                && found[0]["line"].is_u64(),
            "{found:?}"
        );
        assert!(guide.contains(&format!("| `{code}` |")), "{code}");
    }
}

#[test]
fn mistakes_in_opacity_are_explained() {
    let mark = "[clip.click]\nlength = 0.7\n";
    let range = "opacity goes from 0, not seen, to 1, seen whole. Half of it is 0.5";
    let cases = [
        ("\"knob.opacity\" = 50", range),
        ("\"knob.opacity\" = [[0, 1], [0.7, -0.2]]", range),
        ("\"knob.opacity\" = { base = 0.8, sin = [[0.4, 1]] }", range),
        ("\"knob.opacity\" = [0.5, 1]", "knob.opacity"),
        (
            "\"knop.opacity\" = 0",
            "no bone, part, face part or eye is called so; there is \"knob\"",
        ),
        ("knob.opacity = 0", "\"knob.opacity\""),
    ];
    let cases: Vec<_> = cases
        .iter()
        .map(|(line, wanted)| (format!("{mark}{line}\n"), *wanted))
        .collect();
    let data = "character.toml";
    let cases: Vec<_> = cases
        .iter()
        .map(|(to, wanted)| (data, mark, &to[..], *wanted))
        .collect();
    broken("_switch", &cases);
    broken(
        "_switch",
        &[(data, "[rest]\n", "[rest]\n\"knob.opacity\" = 2\n", range)],
    );
}

/// The version, which an older reader refuses, and what look says.
#[test]
fn what_fades_has_a_version_of_its_own_and_look_says_how_much_is_seen() {
    let cases = [
        ("_switch", "[clip.click]\n", "\"middle.opacity\""),
        ("_mascot", "[clip.nod]\n", "\"head.opacity\""),
        ("_mascot", "[clip.nod]\n", "\"left.opacity\""),
        ("_template", "[parts]\n", "\"arm_near.opacity\""),
    ];
    for (i, (id, mark, channel)) in cases.into_iter().enumerate() {
        let to = match id {
            "_template" => format!("[clip.gone]\nlength = 1\n{channel} = 0.25\n{mark}"),
            _ => format!("[clip.gone]\nlength = 1\n{channel} = 0.25\n\n{mark}"),
        };
        let folder = changed(&format!("fades{i}"), id, &[("character.toml", mark, &to)]);
        let folder = folder.to_str().unwrap();
        let file = format!("{folder}/built.bonekit");
        let (ok, text) = bonekit(&["build", folder, "-o", &file]);
        assert!(ok, "{text}");
        assert_eq!(fs::read(&file).unwrap()[8], 7);
        let (ok, words) = bonekit(&["look", folder, "--clip", "gone"]);
        let wanted = format!(", {} 0.25", channel.trim_matches('"'));
        assert!(ok && words.contains(&wanted), "{words}");
    }
}

/// A thing that is shown large says so, and gets smoother curves for it.
#[test]
fn a_drawn_thing_is_as_smooth_as_its_size_needs() {
    let size = |name: &str, more: &str| {
        let kind = format!("kind = \"ui\"\n{more}");
        let folder = changed(
            name,
            "_switch",
            &[("character.toml", "kind = \"ui\"", &kind)],
        );
        let file = folder.join("built.bonekit");
        let out = file.to_str().unwrap();
        let (ok, text) = bonekit(&["build", folder.to_str().unwrap(), "-o", out]);
        assert!(ok, "{text}");
        fs::metadata(file).unwrap().len()
    };
    let usual = size("smooth-none", "");
    assert_eq!(usual, size("smooth-0400", "pixels = 400 #"));
    let large = size("smooth-1600", "pixels = 1600 #");
    assert!(usual <= 50_000 && large > usual * 5 / 4, "{usual} {large}");
}

#[test]
fn a_box_that_leaves_a_part_of_the_drawing_out_is_a_hint() {
    let folder = changed(
        "past-box",
        "_switch",
        &[(
            "character.toml",
            "box = [0, 0, 240, 128]",
            "box = [40, 0, 200, 128]",
        )],
    );
    let (_, report) = json(&["check", "--json", folder.to_str().unwrap()]);
    let hints = report["hints"].as_array().unwrap();
    let hint = hints.iter().find(|h| h["code"] == "past-box");
    let hint = hint.unwrap_or_else(|| panic!("{report}"));
    assert!(
        hint["text"]
            .as_str()
            .unwrap()
            .contains("past its left edge"),
        "{hint}"
    );
    let guide = fs::read_to_string(source("").join("../docs/guide.md")).unwrap();
    assert!(guide.contains("| `past-box` |"));
    // What is not there yet may wait anywhere.
    for (i, (away, wanted)) in [("[0, 0]", false), ("[1, 1]", true)]
        .into_iter()
        .enumerate()
    {
        let waits = format!("[idle]\n\"knob.pos\" = [0, 300]\n\"knob.scale\" = {away}\n");
        let changes = [("character.toml", "[idle]\n", &waits[..])];
        let folder = changed(&format!("past-box{i}"), "_switch", &changes);
        let (_, report) = json(&["check", "--json", folder.to_str().unwrap()]);
        let hints = report["hints"].as_array().unwrap();
        assert_eq!(hints.iter().any(|h| h["code"] == "past-box"), wanted);
    }
}

#[test]
fn watch_builds_again_after_a_change_and_outlives_a_mistake() {
    let folder = scratch("watch").join("hero");
    assert!(bonekit(&["new", folder.to_str().unwrap()]).0);
    let mut program = Command::new(env!("CARGO_BIN_EXE_bonekit"))
        .args(["watch", folder.to_str().unwrap()])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Both kinds of output, line by line as they come.
    let (send, lines) = channel();
    let pipes: [Box<dyn Read + Send>; 2] = [
        Box::new(program.stdout.take().unwrap()),
        Box::new(program.stderr.take().unwrap()),
    ];
    for pipe in pipes {
        let send = send.clone();
        spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                let _ = send.send(line);
            }
        });
    }
    let says = |wanted: &str| {
        while let Ok(line) = lines.recv_timeout(Duration::from_secs(20)) {
            if line.contains(wanted) {
                return true;
            }
        }
        false
    };
    let file = folder.join("character.toml");
    let good = fs::read_to_string(&file).unwrap();
    let mut passed = says("built ");
    let first = fs::read(folder.join("hero.bonekit")).unwrap();
    fs::write(&file, good.replace("parts", "prats")).unwrap();
    passed &= says("[prats] is not a known section");
    passed &= fs::read(folder.join("hero.bonekit")).unwrap() == first;
    fs::write(&file, good.replace("[130, 520]", "[131, 520]")).unwrap();
    passed &= says("built ");
    passed &= fs::read(folder.join("hero.bonekit")).unwrap() != first;
    program.kill().unwrap();
    program.wait().unwrap();
    assert!(passed);
}

/// Builds copies of a character with one thing broken each. Every mistake must name the file and the line, and leave an
/// older result alone.
fn broken(id: &str, cases: &[(&str, &str, &str, &str)]) {
    for (i, (file, from, to, message)) in cases.iter().enumerate() {
        // Tests that break the same character run at once.
        let test = std::thread::current().name().unwrap_or("").to_string();
        let folder = scratch(&format!("{id}{i}-{test}"));
        for name in ["character.toml", "drawing.svg"] {
            let mut text = fs::read_to_string(source(id).join(name)).unwrap();
            if name == *file {
                assert!(text.contains(from), "cannot break {from}");
                text = text.replacen(from, to, 1);
            }
            fs::write(folder.join(name), text).unwrap();
        }
        let old = folder.join(format!("{id}{i}-{test}.bonekit"));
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
            "<g id=\"body\"",
            "<g id=\"bodan\"",
            "[parts] body: the drawing has no <g id=\"body\">",
        ),
        (
            drawing,
            "url(#body_g)",
            "url(#body_h)",
            "part \"body\": the gradient points at \"body_h\"",
        ),
        (
            drawing,
            "</g>\n<g id=\"arm\"",
            "\n<g id=\"arm\"",
            "expected 'g' tag, not 'svg'",
        ),
        (
            drawing,
            "id=\"head_s\"",
            "id=\"head_x\"",
            "part \"head\": an outline needs exactly one path",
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
            "[chains] hair: unknown setting \"stifness\"",
        ),
        (
            data,
            "blend = [16, 10]",
            "blend = [16]",
            "[parts] arm_far: bends and blend need 2 numbers",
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
            "[rise]\nhair = [3]\n[parts]",
            "[rise] hair: needs 2 numbers, one per bone",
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
            "[attack2]\nhips = 3.0\n[parts]",
            "[attack2] active must be [start, end]",
        ),
        (
            data,
            "[parts]",
            "[attack3]\nactive = [0.1, 0.2]\n[parts]",
            "[attack3] needs [attack2] before it",
        ),
        (
            data,
            "[parts]",
            "[attack]\ncombo = [0.3, 0.2]\n[parts]",
            "[attack] combo must be [start, end] in seconds, within its 0.50 s",
        ),
        (
            data,
            "[parts]",
            "[attack_air]\ncombo = [0.1, 0.2]\n[parts]",
            "[attack_air] combo: no strike follows one in the air",
        ),
        (
            data,
            "[parts]",
            "[block]\nhips = 3.0\n[clip.block]\nhips = 3.0\n[parts]",
            "[clip.block] and [block] are the same clip",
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
        // The clip was made shorter than what is built in for it. The mistake stands where the character can mend it.
        (
            data,
            "[parts]",
            "[walk]\ncycle = 0.46\n[parts]",
            "character.toml:43: [walk] lasts 1.84 s here, and the built-in look goes on until 2.64 s",
        ),
        (
            data,
            "[parts]",
            "[attack]\n\"root.scale\" = [[0, 1.3]]\n[parts]",
            "root.scale: the key at 0 needs two numbers, [x, y]. [1.3, 1.3] is the same size both ways",
        ),
        (
            data,
            "[parts]",
            "[attack]\nlength = 0.25\n[parts]",
            "character.toml:43: [attack] active must be [start, end] in seconds, within its 0.25 s",
        ),
        (
            data,
            "[parts]",
            "[walk]\nhips.pos = [0, 4]\n[parts]",
            "[walk] hips: a name with a dot needs quotes: \"hips.pos\" = ...",
        ),
        (
            data,
            "[parts]",
            "[walk]\nhips = 3.0\nhips.pos = [0, 4]\n[parts]",
            "A name with a dot needs quotes: \"hips.pos\" = ...",
        ),
        (
            data,
            "[parts]",
            "[rest]\narm_near.show = 0\n[parts]",
            "[rest] arm_near: a name with a dot needs quotes: \"arm_near.show\" = ...",
        ),
        (
            data,
            "[parts]",
            "[walk]\nhesd = 4.0\n[parts]",
            "[walk] hesd: no such bone, chain, leg, part or face value; there is \"head\"",
        ),
        (data, "[parts]", "[prats]", "there is \"parts\""),
        (
            drawing,
            "<g id=\"body\"",
            "<g id=\"bodi\"",
            "no <g id=\"body\">; there is \"bodi\"",
        ),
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
            "data-box=\"0 60 64 64\"",
            "data-box=\"0 60 64\"",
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
        (
            data,
            "an_l = \"af_l\"",
            "an_l = \"af_z\"",
            "[facing_left] an_l: \"af_z\" is no bone, part, face part or eye",
        ),
        (
            data,
            "an_l = \"af_l\"",
            "an_l = \"plaster\"",
            "[facing_left] an_l: \"an_l\" and \"plaster\" have to be two bones or two parts",
        ),
        (
            data,
            "an_l = \"af_l\"",
            "an_l = \"\"",
            "[facing_left] an_l: only a part can be left out",
        ),
        (
            data,
            "an_l = \"af_l\"",
            "an_l = \"af_u\"",
            "[facing_left] an_l: \"af_u\" is already part of another pair",
        ),
        (
            data,
            "an_l = \"af_l\"",
            "ln_l = \"lf_l\"",
            "[facing_left] ln_l: \"ln_l\" belongs to a leg",
        ),
        (
            data,
            "\"mouth_ouch.show\" = 0",
            "\"mouth_ouch.show\" = 0\n\"staff_far.show\" = 0",
            "[rest] staff_far.show: it follows \"staff.show\", see [facing_left]",
        ),
    ];
    broken("kirana", &cases);
}

/// A skeleton of one's own has no list of bones to be held against, so its build is checked instead.
#[test]
fn mistakes_in_a_skeleton_of_ones_own_are_explained() {
    let data = "character.toml";
    let cases = [
        (
            data,
            "f_l = [\"f_u\"",
            "f_l = [\"body\"",
            "[legs] far: bone \"f_l\" has to hang on \"f_u\"",
        ),
        (
            data,
            "n_l = [\"n_u\", [274, 634]]",
            "n_l = [\"n_u\", [282, 596]]",
            "[legs] near: the joints of \"n_u\" and \"n_l\" lie on the same point",
        ),
        (
            data,
            "tail2 = [\"tail1\"",
            "tail2 = [\"body\"",
            "[chains] tail: bone \"tail2\" has to hang on \"tail1\"",
        ),
        (
            data,
            "body = [\"root\"",
            "body = [\"\"",
            "bone \"body\" hangs on nothing, only root does",
        ),
        (
            data,
            "near = { bones",
            "head = { bones",
            "[legs] head has the same name as a bone",
        ),
        (
            data,
            "body = \"own\"",
            "body = \"bird\"",
            "\"bird\" is not a body type, use two_legs, four_legs or own",
        ),
        (
            data,
            "wing_n2 = -20.0",
            "wing_n3 = -20.0",
            "[brake] wing_n3: no such bone",
        ),
    ];
    broken("jalak", &cases);

    let folder = scratch("bare");
    let start =
        "[character]\nbody = \"own\"\norigin = [0, 0]\ncollision = [9, 9]\nshadow = [9, 1]\n";
    let text = format!("{start}[bones]\nroot = [\"\", [0, 0]]\n[parts]\n");
    fs::write(folder.join("character.toml"), text).unwrap();
    fs::copy(
        source("naga").join("drawing.svg"),
        folder.join("drawing.svg"),
    )
    .unwrap();
    let (ok, text) = bonekit(&["check", folder.to_str().unwrap()]);
    let wanted = "character.toml:7: an own body needs a trunk: a bone with the parent \"root\"";
    assert!(!ok && text.contains(wanted), "{text}");
}

/// The names of clips that came later may be taken in files that are older. There they stay what they were.
#[test]
fn own_clips_with_the_names_of_later_ones_still_build() {
    let folder = scratch("older");
    for name in ["character.toml", "drawing.svg"] {
        fs::copy(source("_template").join(name), folder.join(name)).unwrap();
    }
    let build = |added: &str| {
        let file = folder.join("character.toml");
        let text = fs::read_to_string(source("_template").join("character.toml")).unwrap();
        fs::write(file, text + added).unwrap();
        let (ok, text) = bonekit(&["build", folder.to_str().unwrap()]);
        assert!(ok, "{text}");
        let bytes = fs::read(folder.join("older.bonekit")).unwrap();
        let size = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        String::from_utf8(bytes[16..16 + size].to_vec()).unwrap()
    };
    let wave = build("\n[clip.wave]\nhead = [[0.0, 0.0], [0.9, 5.0]]\n");
    let clip = wave.split("{\"name\":\"wave\"").nth(1).unwrap();
    let clip = clip.split("\"tracks\"").next().unwrap();
    for name in ["block", "stun", "attack2"] {
        let head = build(&format!(
            "\n[clip.{name}]\nhead = [[0.0, 0.0], [0.9, 5.0]]\n"
        ));
        let same = format!("{{\"name\":\"{name}\"{clip}");
        assert!(
            head.contains(&same),
            "{name} differs from any other own clip"
        );
        assert_eq!(head.matches(&format!("\"name\":\"{name}\"")).count(), 1);
    }
}

/// See tests/drawings/README.md.
#[test]
fn drawings_from_other_programs_build_as_they_are() {
    let drawings = source("../tests/drawings");
    for program in ["original", "inkscape", "figma", "affinity"] {
        let folder = scratch(program);
        fs::copy(
            drawings.join("character.toml"),
            folder.join("character.toml"),
        )
        .unwrap();
        fs::copy(
            drawings.join(format!("{program}.svg")),
            folder.join("drawing.svg"),
        )
        .unwrap();
        let (ok, text) = bonekit(&["build", folder.to_str().unwrap()]);
        assert!(ok, "{program}: {text}");
    }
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

#[test]
fn the_guide_comes_out_of_the_program() {
    let (ok, way) = bonekit(&["guide"]);
    assert!(ok && way.starts_with("# Make a character"), "{way}");
    let (ok, drawing) = bonekit(&["guide", "drawing"]);
    assert!(ok && drawing.starts_with("## Rules for drawing.svg"));
    let (ok, text) = bonekit(&["guide", "drawings"]);
    assert!(
        !ok && text.contains("guide knows the topics drawing, data,"),
        "{text}"
    );
    let out = scratch("guide").join("examples.png");
    let (ok, text) = bonekit(&["look", "examples", "-o", out.to_str().unwrap()]);
    assert!(ok && text.contains("CC BY 4.0"), "{text}");
    assert_eq!(&fs::read(out).unwrap()[..8], b"\x89PNG\r\n\x1a\n");
}

/// What a wrong build suggests has to build.
#[test]
fn the_lines_that_a_mistake_suggests_can_be_used() {
    let folder = scratch("suggested");
    for name in ["character.toml", "drawing.svg"] {
        fs::copy(source("_template").join(name), folder.join(name)).unwrap();
    }
    let file = folder.join("character.toml");
    let start = fs::read_to_string(&file).unwrap();
    for clip in [
        "[walk]\ncycle = 0.31",
        "[idle]\nlength = 1.7",
        "[attack]\nlength = 0.2",
    ] {
        let head = format!("{start}\n{clip}\n");
        fs::write(&file, &head).unwrap();
        let (ok, text) = bonekit(&["check", folder.to_str().unwrap()]);
        let lines: Vec<&str> = text
            .lines()
            .filter_map(|l| l.split("for example: ").nth(1))
            .collect();
        assert!(
            !ok && !lines.is_empty() && !text.contains("built in)"),
            "{text}"
        );
        fs::write(&file, head + &lines.join("\n")).unwrap();
        let (ok, text) = bonekit(&["check", folder.to_str().unwrap()]);
        assert!(ok, "{clip}: {text}");
    }
}

/// The text of `--json`, read by somebody else's eyes.
fn json(args: &[&str]) -> (Option<i32>, serde_json::Value) {
    let program = Command::new(env!("CARGO_BIN_EXE_bonekit"))
        .args(args)
        .output()
        .unwrap();
    let text = String::from_utf8(program.stdout).unwrap();
    let value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    (program.status.code(), value)
}

#[test]
fn programs_get_one_object_with_everything_in_it() {
    let out = scratch("json");
    let template = source("_template").display().to_string();
    let (code, report) = json(&["build", &template, "--json", "-o", out.to_str().unwrap()]);
    assert_eq!((code, &report["ok"]), (Some(0), &true.into()));
    let file = out.join("_template.bonekit");
    assert!(file.exists() && report["built"][0] == file.display().to_string());
    assert!(report["problems"].as_array().unwrap().is_empty());
    let hint = &report["hints"][0];
    assert!(hint["file"].as_str().unwrap().ends_with("character.toml"));
    assert!(hint["line"].as_u64().unwrap() > 1 && hint["text"].is_string());
    assert_eq!(hint["code"], "flat");
    assert!(hint["clip"].is_null());
    assert_eq!(hint["part"], serde_json::json!(["leg_near", "head"]));
    // The six shapes of the template, each in one colour.
    let drawn = &report["drawn"][0];
    assert_eq!(drawn["folder"], template);
    assert_eq!(
        (&drawn["shapes"], &drawn["colours"]),
        (&6.into(), &6.into())
    );
    let head = serde_json::json!({ "name": "head", "shapes": 1, "colours": 1 });
    assert!(
        drawn["parts"].as_array().unwrap().contains(&head),
        "{drawn}"
    );

    let (code, report) = json(&["check", "--json", "no/such", &template]);
    assert_eq!((code, &report["ok"]), (Some(1), &false.into()));
    assert_eq!(report["problems"][0]["file"], "no/such");
    assert!(report["problems"][0]["line"].is_null() && report.get("built").is_none());
    // A code is a promise, so mistakes have none yet.
    assert!(report["problems"][0].get("code").is_none());
    assert_eq!(report["drawn"].as_array().unwrap().len(), 1);
    assert_eq!(report["hints"].as_array().unwrap().len(), 1);
}

/// Copies a character and changes it.
fn changed(name: &str, id: &str, changes: &[(&str, &str, &str)]) -> PathBuf {
    let folder = scratch(name);
    for file in ["character.toml", "drawing.svg"] {
        let mut text = fs::read_to_string(source(id).join(file)).unwrap();
        for (_, from, to) in changes.iter().filter(|c| c.0 == file) {
            assert!(text.contains(from), "cannot change {from}");
            text = text.replacen(from, to, 1);
        }
        fs::write(folder.join(file), text).unwrap();
    }
    folder
}

/// Copies a character, changes it, and gives the hints about it.
fn hints(name: &str, id: &str, changes: &[(&str, &str, &str)]) -> Vec<String> {
    let folder = changed(name, id, changes);
    let (ok, text) = bonekit(&["check", folder.to_str().unwrap()]);
    assert!(ok, "{text}");
    let hints = text.lines().filter_map(|l| l.strip_prefix("hint: "));
    hints.map(String::from).collect()
}

#[test]
fn oversights_are_pointed_at_and_stop_nothing() {
    let data = "character.toml";
    let cases = [
        (
            "sinks",
            (data, "[parts]", "[hurt]\n\"hips.pos\" = [0, 260]\n[parts]"),
            "character.toml:43: [hurt]: what hangs on",
        ),
        (
            "still",
            (data, "[parts]", "[clip.nod]\nhead = 0.0\n[parts]"),
            "character.toml:43: [clip.nod]: nothing moves in it",
        ),
        (
            "across",
            (
                data,
                "hair1 = [\"head\", [132, 200]]\nhair2 = [\"hair1\", [90, 226]]",
                "hair1 = [\"head\", [60, 190]]\nhair2 = [\"hair1\", [90, 226]]",
            ),
            "[parts] hair: it is drawn across its bones",
        ),
        (
            "outside",
            (
                data,
                "hair1 = [\"head\", [132, 200]]",
                "hair1 = [\"head\", [380, 60]]",
            ),
            "[bones] hair1: the joint lies",
        ),
        (
            "flat",
            (data, "[parts]", "[parts]"),
            "character.toml:43: [parts] leg_near, head: one flat shape each",
        ),
        (
            "taken",
            (data, "[parts]", "[parts]"),
            "drawing.svg:6: 5 of its paths are those of the template of bonekit new",
        ),
    ];
    for (name, change, wanted) in cases {
        // The tip that goes with the turned joints of "across".
        let tip = (data, "tip = [50, 270], blend", "tip = [125, 262], blend");
        let changes = if name == "across" {
            vec![change, tip]
        } else {
            vec![change]
        };
        let found = hints(name, "_template", &changes);
        assert!(
            found.iter().any(|h| h.contains(wanted)),
            "{wanted}\n{found:#?}"
        );
    }
}

/// Once this was taken without a word, and the clip never hit.
#[test]
fn a_clip_that_says_when_it_hits_and_is_no_attack_is_pointed_at() {
    let head = "head = [[0.0, 0.0], [0.1, 20.0], [0.2, 0.0]]";
    let cases = [
        ("own", "_template", "[clip.slash]", true),
        ("like-an-attack", "_template", "[clip.attack_big]", true),
        ("own-second", "_template", "[clip.attack2]", true),
        ("other", "_template", "[hurt]", true),
        ("of-a-mascot", "_mascot", "[clip.slash]", true),
        ("second", "_template", "[attack2]", false),
    ];
    for (name, id, clip, wanted) in cases {
        let added = format!("{clip}\n{head}\nactive = [0.1, 0.2]\nhit = [0, 0, 9, 9]\n\n[parts]");
        let found = hints(name, id, &[("character.toml", "[parts]", &added)]);
        let says = format!("{clip} active, hit: ");
        let found: Vec<&String> = found.iter().filter(|h| h.contains(&says)).collect();
        assert_eq!(found.len(), usize::from(wanted), "{clip}: {found:#?}");
        let instead = |h: &&String| h.contains("[attack2]") != (id == "_mascot");
        assert!(found.iter().all(instead), "{found:#?}");
        // Of all hints this one is said by a build too, because the file lacks what was written.
        let folder = changed(name, id, &[("character.toml", "[parts]", &added)]);
        let (ok, text) = bonekit(&["build", folder.to_str().unwrap()]);
        assert!(ok && text.contains("built "), "{text}");
        let said = text.lines().filter(|l| l.starts_with("hint: "));
        assert_eq!(said.count(), usize::from(wanted), "{text}");
        assert_eq!(text.contains(&says), wanted, "{text}");
    }
}

/// The template with a clip that lifts its head by this much, and what is said about parts that come off.
fn lifted(name: &str, clips: &str, part: &str) -> Vec<String> {
    let data = "character.toml";
    let clips = format!("{clips}\n[parts]");
    let head = "head = { bone = \"head\" }";
    let changes = [(data, "[parts]", &clips[..]), (data, head, part)];
    let mut found = hints(name, "_template", &changes);
    found.retain(|h| h.contains("comes off"));
    found
}

#[test]
fn a_part_that_comes_off_in_a_clip_is_pointed_at_once() {
    let clip = |name: &str, by: i32, more: &str| {
        format!(
            "[clip.{name}]\nlength = 1.0\n\"head.pos\" = [[0.0, [0, 0]], [0.5, [0, {by}]], [1.0, [0, 0]]]\n{more}"
        )
    };
    let head = "head = { bone = \"head\" }";
    // Two clips lift it, and only the one that lifts it farther is named.
    let both = clip("hop", -70, "") + &clip("lift", -90, "") + &clip("again", -80, "");
    let found = lifted("lifted", &both, head);
    assert_eq!(found.len(), 1, "{found:#?}");
    for wanted in [
        "[clip.lift]: what hangs on head (head) comes off what hangs on chest",
        "apart at 0.50 s",
        "bonekit look --clip lift.",
        "loose = true",
    ] {
        assert!(found[0].contains(wanted), "{wanted}\n{found:#?}");
    }
    // Little enough that it still touches, out of sight, or meant.
    let lift = clip("lift", -90, "");
    let none = [
        ("nods", clip("lift", -10, ""), head),
        ("unseen", clip("lift", -90, "\"head.show\" = 0\n"), head),
        ("loose", lift, "head = { bone = \"head\", loose = true }"),
    ];
    for (name, clip, part) in none {
        let found = lifted(name, &clip, part);
        assert!(found.is_empty(), "{name}: {found:#?}");
    }
}

/// A joint in the wrong place tears its part off too. One hint names the cause, and that is enough.
#[test]
fn a_misplaced_joint_is_reported_once() {
    let joint = "\nan_u = [\"chest\", ";
    let data = fs::read_to_string(source("_template").join("character.toml")).unwrap();
    let line = data.split(joint).nth(1).unwrap().lines().next().unwrap();
    let old = format!("{joint}{line}");
    let new = format!("{joint}[96, 350]]");
    let found = hints("shoulder", "_template", &[("character.toml", &old, &new)]);
    let about = found.iter().filter(|h| h.contains("an_u"));
    assert_eq!(about.count(), 1, "{found:#?}");
    assert!(
        found
            .iter()
            .any(|h| h.contains("[bones] an_u: the joint lies"))
    );
}

#[test]
fn a_drawing_that_is_an_example_is_recognised() {
    // Written anew by a drawing program, with other colours.
    let change = ("drawing.svg", "d=\"M", "d=\" M");
    let found = hints("recoloured", "naga", &[change]);
    assert!(
        found
            .iter()
            .any(|h| h.contains("those of the example naga, by mangerik, CC BY 4.0"))
    );
    // The dust that all examples share is named after the one that `bonekit guide example` shows. Here it stands more
    // often than the template has paths.
    let dust = "<!-- d=\"M8 96 C18 104 40 104 58 92 C58 100 54 105 48 106 C40 116 24 114 20 106 C14 108 8 104 8 96Z\" -->";
    let dusty = dust.repeat(6) + "</svg>";
    let found = hints("dusty", "_template", &[("drawing.svg", "</svg>", &dusty)]);
    assert!(
        found
            .iter()
            .any(|h| h.contains("6 of its paths are those of the example jalak")),
        "{found:#?}"
    );
    let found = hints("raka2", "raka", &[]);
    assert!(
        found
            .iter()
            .any(|h| h.contains("All rights in him are reserved"))
    );
}

/// One change of the template for every kind of hint, with the code of the hint.
const OVERSIGHTS: [(&str, &str, &str); 10] = [
    (
        "sinks-into-ground",
        "[parts]",
        "[hurt]\n\"hips.pos\" = [0, 260]\n[parts]",
    ),
    (
        "nothing-moves",
        "[parts]",
        "[clip.nod]\nhead = 0.0\n[parts]",
    ),
    (
        "comes-off",
        "[parts]",
        "[clip.lift]\nlength = 1.0\n\"head.pos\" = [[0.0, [0, 0]], [0.5, [0, -90]], [1.0, [0, 0]]]\n[parts]",
    ),
    (
        "across-bones",
        "tip = [50, 270], blend",
        "tip = [300, 600], blend",
    ),
    (
        "beside-bones",
        "tip = [50, 270], blend",
        "tip = [214, 130], blend",
    ),
    (
        "joint-outside",
        "hair1 = [\"head\", [132, 200]]",
        "hair1 = [\"head\", [380, 60]]",
    ),
    (
        "never-hits",
        "[parts]",
        "[clip.slash]\nlength = 0.5\nactive = [0.1, 0.22]\nhit = [300, 100, 200, 300]\nchest = [[0.0, 0.0], [0.1, 20.0], [0.5, 0.0]]\n[parts]",
    ),
    ("flat", "[parts]", "[parts]"),
    (
        "still-smiles",
        "[parts]",
        "[clip.angry]\nlength = 1.0\nhead = [[0.0, 0], [0.5, 9], [1.0, 0]]\n[parts]",
    ),
    (
        "lid-too-short",
        "lid_low = \"lid_low\"",
        "lid_low = \"lid\"",
    ),
];

/// The template has no face, so a hint about one is tried on the mascot.
fn with_face(code: &str) -> &'static str {
    match code {
        "still-smiles" | "lid-too-short" => "_mascot",
        _ => "_template",
    }
}

#[test]
fn programs_get_the_code_the_clip_and_the_parts_of_a_hint() {
    let guide = fs::read_to_string(source("").join("../docs/guide.md")).unwrap();
    let mut codes = vec![];
    for (code, from, to) in OVERSIGHTS {
        let name = format!("code-{code}");
        let folder = changed(&name, with_face(code), &[("character.toml", from, to)]);
        let (_, report) = json(&["check", "--json", folder.to_str().unwrap()]);
        let hints = report["hints"].as_array().unwrap();
        codes.extend(
            hints
                .iter()
                .map(|h| h["code"].as_str().unwrap().to_string()),
        );
        let hint = hints.iter().find(|h| h["code"] == code);
        let hint = hint.unwrap_or_else(|| panic!("no {code}: {report}"));
        let (clip, part) = match code {
            "sinks-into-ground" => (Some("hurt"), &["body"][..]),
            "nothing-moves" => (Some("nod"), &[][..]),
            "comes-off" => (Some("lift"), &["head"][..]),
            "never-hits" => (Some("slash"), &[][..]),
            "flat" => (None, &["leg_near", "head"][..]),
            "still-smiles" => (Some("angry"), &["smile"][..]),
            "lid-too-short" => (None, &["left"][..]),
            _ => (None, &["hair"][..]),
        };
        assert_eq!(hint["clip"].as_str(), clip, "{hint}");
        assert_eq!(hint["part"], serde_json::json!(part), "{hint}");
    }
    codes.sort_unstable();
    codes.dedup();
    assert!(codes.contains(&"copied-drawing".to_string()) && codes.len() == 11);
    for code in codes {
        assert!(
            guide.contains(&format!("| `{code}` |")),
            "{code} is not in the guide"
        );
    }
}

/// What people read is held in tests/check.txt, byte for byte. Written anew with BONEKIT_WRITE=1.
#[test]
fn what_check_says_to_people_stays_the_same() {
    let mut now = String::new();
    let mut add = |folder: &Path, name: &str| {
        let (_, text) = bonekit(&["check", folder.to_str().unwrap()]);
        now += &text
            .replace('\\', "/")
            .replace(&folder.display().to_string().replace('\\', "/"), name);
    };
    for id in [
        "_loader",
        "_mascot",
        "_switch",
        "_template",
        "gupala",
        "jalak",
        "kirana",
        "naga",
        "oren",
        "raka",
    ] {
        add(&source(id), id);
    }
    // Under another name it is a copy of an example.
    for id in ["jalak", "raka"] {
        let folder = changed(&format!("said-{id}"), id, &[]);
        add(&folder, &format!("a copy of {id}"));
    }
    for (code, from, to) in OVERSIGHTS {
        let name = format!("said-{code}");
        let folder = changed(&name, with_face(code), &[("character.toml", from, to)]);
        add(&folder, code);
    }
    let wrong = ("character.toml", "[parts]", "[walk]\nhesd = 1\n[parts]");
    add(&changed("said-wrong", "_template", &[wrong]), "a mistake");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/check.txt");
    if std::env::var_os("BONEKIT_WRITE").is_some() {
        return fs::write(file, now).unwrap();
    }
    let held = fs::read_to_string(file).unwrap().replace("\r\n", "\n");
    assert!(now == held, "bonekit check speaks in another way:\n{now}");
}

/// The templates have no place in godot/characters/. The editor is held against these sums, see
/// editor/tests/same_bytes.rs. Written anew with BONEKIT_WRITE=1.
#[test]
fn the_templates_keep_their_bytes() {
    let mut now = String::new();
    for (id, turned) in [
        ("_template", false),
        ("_mascot", false),
        ("_mascot", true),
        ("_switch", false),
        ("_loader", false),
    ] {
        let text = |file| {
            fs::read_to_string(source(id).join(file))
                .unwrap()
                .replace("\r\n", "\n")
        };
        let mut drawing = text("drawing.svg");
        // Turned like this it once had other bytes in the editor.
        if turned {
            drawing = drawing.replace("<path ", "<path transform=\"rotate(120 300 400)\" ");
        }
        let built = bonekit_core::compile_text(id, &text("character.toml"), &drawing);
        // FNV-1a, 64 bits.
        let step = |sum: u64, byte: &u8| (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        let sum = built
            .ok()
            .unwrap()
            .bytes
            .iter()
            .fold(0xcbf2_9ce4_8422_2325, step);
        now += &format!("{id}{} {sum:016x}\n", if turned { " turned" } else { "" });
    }
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/bytes.txt");
    if std::env::var_os("BONEKIT_WRITE").is_some() {
        return fs::write(file, now).unwrap();
    }
    assert_eq!(now, fs::read_to_string(file).unwrap().replace("\r\n", "\n"));
}

/// They are the standard. A hint about one of them would be a false alarm.
#[test]
fn the_examples_get_no_hints() {
    for id in ["oren", "kirana", "gupala", "raka", "jalak", "naga"] {
        let (ok, text) = bonekit(&["check", source(id).to_str().unwrap()]);
        assert!(ok && !text.contains("hint"), "{text}");
    }
    // The templates are there to be drawn over, and flat, but nothing comes off them either.
    for id in ["_template", "_mascot", "_switch", "_loader"] {
        let (ok, text) = bonekit(&["check", source(id).to_str().unwrap()]);
        assert!(ok && !text.contains("comes off"), "{text}");
    }
}

#[test]
fn a_drawing_alone_is_looked_at_and_checked_and_not_built() {
    let folder = scratch("alone").join("cat");
    fs::create_dir_all(&folder).unwrap();
    let place = folder.to_str().unwrap();
    let draw = |inside: &str| {
        let text = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 80\">\n{inside}\n</svg>\n"
        );
        fs::write(folder.join("drawing.svg"), text).unwrap();
    };
    draw("");
    let (ok, said) = bonekit(&["look", place]);
    assert!(ok && said.contains("an empty canvas"), "{said}");
    draw(
        "<g id=\"tail\"><path id=\"tip\" d=\"M10 10h20v20h-20z\" fill=\"#d98a45\"/></g>\n<text>Hello</text>\n<circle cx=\"70\" cy=\"40\" r=\"10\"/>",
    );
    let (ok, said) = bonekit(&["check", place]);
    assert!(ok && said.contains("just a drawing"), "{said}");
    // What cannot be shown is named with its line, and the rest is painted.
    assert!(said.contains("drawing.svg:3: not shown"), "{said}");
    let picture = folder.join("seen.png");
    let out = picture.to_str().unwrap();
    let (ok, said) = bonekit(&["look", place, "-o", out]);
    assert!(ok && said.contains("covers x 10 to 80"), "{said}");
    let (ok, said) = bonekit(&["look", place, "--part", "tail", "--size", "200", "-o", out]);
    assert!(
        ok && said.contains("\"tail\", seen from x 6 to 34"),
        "{said}"
    );
    let (ok, said) = bonekit(&["look", place, "--part", "ear"]);
    assert!(!ok && said.contains("no id \"ear\""), "{said}");
    let (ok, said) = bonekit(&["look", place, "--clip", "walk"]);
    assert!(!ok && said.contains("just a drawing"), "{said}");
    let (ok, said) = bonekit(&["build", place]);
    assert!(!ok && said.contains("just a drawing"), "{said}");
    let (code, report) = json(&["check", place, "--json"]);
    assert_eq!((code, &report["ok"]), (Some(0), &true.into()));
    assert_eq!(report["drawn"][0]["shapes"], 2);
    // A part of a character can be seen as it is drawn too.
    let (ok, said) = bonekit(&[
        "look",
        source("_template").to_str().unwrap(),
        "--part",
        "head",
    ]);
    assert!(ok && said.contains("\"head\""), "{said}");
}

/// Every command that the skill and its recipes show between backticks, one after the other, as an agent would copy it.
#[test]
fn the_commands_of_the_skill_do_what_they_say() {
    let skill = source("").join("../skills/bonekit");
    let recipes = fs::read_dir(skill.join("recipes")).unwrap();
    let mut files: Vec<PathBuf> = recipes.map(|f| f.unwrap().path()).collect();
    files.push(skill.join("SKILL.md"));
    let place = scratch("commands-of-the-skill");
    let run = |words: &[&str]| {
        let done = Command::new(env!("CARGO_BIN_EXE_bonekit"))
            .current_dir(&place)
            .args(words)
            .output()
            .unwrap();
        let said = [done.stdout, done.stderr].concat();
        (done.status.success(), String::from_utf8(said).unwrap())
    };
    let flat = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 700"><g id="queen"><circle cx="300" cy="200" r="150" fill="#E8833A"/><path d="M150 340H450V700H150Z" fill="#3F6FB5"/></g></svg>"##;
    let mut tried = 0;
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        let commands = text.split('`').filter_map(|c| c.strip_prefix("bonekit "));
        // A name alone, such as `bonekit look`, only speaks of the command.
        for command in commands.filter(|c| c.contains(' ') && *c != "new --from") {
            let _ = own::remove(&place);
            fs::create_dir_all(&place).unwrap();
            // What the command works on is there already, but for what it makes itself.
            let is_new = command.starts_with("new ");
            // A hero has no wave until `move` writes one.
            let made: [(&str, &[&str], &[&str]); 2] = [
                ("hero", &[], &["sad", "wave"]),
                ("pip", &["--mascot"], &["sad"]),
            ];
            for (name, kind, clips) in made.iter().filter(|_| !is_new) {
                assert!(run(&[&["new", name], *kind].concat()).0);
                let data = place.join(name).join("character.toml");
                let mut toml = fs::read_to_string(&data).unwrap();
                for clip in *clips {
                    toml += &format!(
                        "\n[clip.{clip}]\nlength = 1.0\nhead = [[0.0, 0], [0.5, 9], [1.0, 0]]\n"
                    );
                }
                fs::write(&data, toml).unwrap();
            }
            fs::create_dir(place.join("flat")).unwrap();
            fs::write(place.join("flat/drawing.svg"), flat).unwrap();
            assert!(run(&["look", "flat", "-o", "queen.png"]).0);
            let quoted = command.split('"').enumerate();
            let words: Vec<&str> = quoted
                .flat_map(|(i, part)| match i % 2 {
                    0 => part.split_whitespace().collect(),
                    _ => vec![part],
                })
                .collect();
            let (ok, said) = run(&words);
            assert!(ok, "{}: bonekit {command}: {said}", file.display());
            tried += 1;
        }
    }
    assert!(tried > 30, "{tried}");
}

/// The examples of the recipes stand in the files that the recipes say, and nothing is wrong or strange with them.
#[test]
fn the_examples_of_the_recipes_fit_what_they_begin_with() {
    let recipe = |name: &str| {
        let place = source("").join("../skills/bonekit/recipes").join(name);
        fs::read_to_string(place).unwrap()
    };
    let blocks = |text: &str, kind: &str| -> Vec<String> {
        let begins = format!("```{kind}\n");
        let all = text.split(&begins).skip(1);
        all.map(|b| b.split("```").next().unwrap().into()).collect()
    };
    let place = scratch("examples-of-the-recipes");
    fs::create_dir_all(&place).unwrap();
    let run = |words: &[&str]| {
        let mut program = Command::new(env!("CARGO_BIN_EXE_bonekit"));
        let done = program.current_dir(&place).args(words).output().unwrap();
        let said = [done.stdout, done.stderr].concat();
        (done.status.success(), String::from_utf8(said).unwrap())
    };
    let change = |file: &str, with: &dyn Fn(String) -> String| {
        let file = place.join(file);
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, with(text)).unwrap();
    };

    let small = recipe("character-small.md");
    let (toml, svg) = (blocks(&small, "toml"), blocks(&small, "svg"));
    assert!(run(&["new", "hero"]).0);
    change("hero/character.toml", &|t| {
        format!("{t}\n{}\n{}", toml[0], toml[1])
    });
    change("hero/drawing.svg", &|d| {
        d.replace("</svg>", &format!("{}</svg>", svg[1]))
    });
    let (ok, said) = run(&["check", "hero"]);
    assert!(ok, "{said}");

    // The mouths stand where the template has its smile.
    let face = recipe("face.md");
    assert!(run(&["new", "pip", "--mascot"]).0);
    change("pip/character.toml", &|t| {
        let line = face.split("`frown = ").nth(1).unwrap();
        let line = format!("frown = {}", line.split('`').next().unwrap());
        let t = t.replace(
            "[face_parts]\n",
            &format!("[face_parts]\n{line}\n{}\n", line.replace("frown", "laugh")),
        );
        let hidden = "\n[rest]\n\"frown.show\" = 0\n\"laugh.show\" = 0\n";
        let t = t.replace("\n[rest]\n", hidden);
        format!(
            "{t}\n[clip.sad]\nlength = 2.0\nhead = [[0.0, 0], [1.0, 9], [2.0, 0]]\n{}",
            blocks(&face, "toml")[0]
        )
    });
    change("pip/drawing.svg", &|d| {
        d.replace("</svg>", &format!("{}</svg>", blocks(&face, "svg")[0]))
    });
    let (ok, said) = run(&["check", "pip"]);
    assert!(ok, "{said}");
    let smile = "M214 384 C226 400 254 400 266 384";
    let drawing = fs::read_to_string(place.join("pip/drawing.svg")).unwrap();
    assert!(drawing.contains(smile) && face.contains("x 214 to 266 at y = 384"));

    let peek = recipe("peek.md");
    assert!(run(&["new", "kirim", "--from", "button"]).0);
    change("kirim/character.toml", &|t| {
        let head = t.split("[parts]").next().unwrap();
        format!("{head}{}", blocks(&peek, "toml")[0])
    });
    change("kirim/drawing.svg", &|d| {
        let kept = d
            .lines()
            .filter(|l| !l.contains("id=\"body\"") && !l.contains("id=\"arm\""));
        let kept: Vec<&str> = kept.collect();
        kept.join("\n").replace(
            "<g id=\"eyes\"",
            &format!("{}<g id=\"eyes\"", blocks(&peek, "svg")[0]),
        )
    });
    let (ok, said) = run(&["check", "kirim"]);
    assert!(ok && !said.contains("hint"), "{said}");
}
