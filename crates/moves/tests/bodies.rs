//! Every ready movement on every kind of body: our examples, and the smallest mascot with other arms than it is drawn with.

use std::fs;
use std::path::{Path, PathBuf};

use bonekit_moves::{Body, Choice, Side, Size, Speed, add, again, all, chosen, named};
use bonekit_play::Character;
use kurbo::Point;

const EXAMPLES: [&str; 9] = [
    "characters/_mascot",
    "characters/_template",
    "characters/kirana",
    "characters/gupala",
    "characters/oren",
    "characters/jalak",
    "characters/naga",
    "components/bell",
    "components/switch",
];

struct Subject {
    name: String,
    folder: PathBuf,
    data: String,
    drawing: String,
}

impl Subject {
    fn of(place: &str) -> Subject {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(place);
        let read = |file| fs::read_to_string(folder.join(file)).unwrap();
        Subject {
            name: place.rsplit('/').next().unwrap().into(),
            data: read("character.toml"),
            drawing: read("drawing.svg"),
            folder,
        }
    }

    /// The mascot after a change of its data.
    fn mascot(name: &str, change: impl Fn(&str) -> String) -> Subject {
        let mut out = Subject::of("characters/_mascot");
        let new = change(&out.data);
        assert_ne!(new, out.data, "{name}");
        (out.name, out.data) = (name.into(), new);
        out
    }

    fn compiled(&self, data: &str) -> (bonekit_core::Character, Character) {
        let built = bonekit_core::compile_text(&self.name, data, &self.drawing);
        let built = built.unwrap_or_else(|e| panic!("{}: {}", self.name, e[0]));
        let c = Character::read(&built.bytes).unwrap();
        (built, c)
    }

    fn hints(&self, data: &str) -> Vec<String> {
        let (built, c) = self.compiled(data);
        let all = bonekit_hints::find(&self.folder, &self.drawing, &built, &c);
        all.into_iter().map(|h| h.text).collect()
    }
}

fn without(data: &str, words: &[&str]) -> String {
    let stays = |line: &&str| !words.iter().any(|w| line.contains(w));
    data.lines()
        .filter(stays)
        .map(|l| format!("{l}\n"))
        .collect()
}

fn subjects() -> Vec<Subject> {
    let mut out: Vec<Subject> = EXAMPLES.map(Subject::of).into();
    // Its clips move the arms too.
    let still = |data: &str| data[..data.find("\n[clip.").unwrap()].to_string();
    out.push(Subject::mascot("one arm", |d| {
        without(&still(d), &["arm_l", "arm_left"])
    }));
    out.push(Subject::mascot("no arms", |d| {
        without(&still(d), &["arm_"])
    }));
    out.push(Subject::mascot("other names", |d| {
        still(d)
            .replace("arm_l", "piece_a")
            .replace("arm_r", "piece_b")
            .replace("piece_aeft", "arm_left")
            .replace("piece_bight", "arm_right")
    }));
    out
}

fn ids(body: &Body) -> Vec<&'static str> {
    let fit = all().iter().filter(|m| body.fits(m).is_ok());
    fit.map(|m| &m.id[..]).collect()
}

/// How far inside of the face, or of the head where the arm lies behind it, some point of a hand is.
fn hidden(body: &Body, c: &Character, clip: &str, second: f64) -> f64 {
    let clip = c.clip(clip).unwrap();
    let pose = c.pose(clip, second);
    let (placed, moves) = (c.placed(&pose), c.moves(&pose));
    // The head moves too: back to where it is while it stands.
    let idle = c.pose(c.clip("idle").unwrap(), 0.0);
    let back = body.head.map(|h| c.moves(&idle)[h] * moves[h].inverse());
    let mut worst = f64::MIN;
    for arm in &body.arms {
        let last = *arm.bones.last().unwrap();
        let edge = if arm.behind { &body.edge } else { &body.face };
        let (Some(edge), Some(back)) = (edge, back) else {
            continue;
        };
        let turn = moves[last] * c.moves(&idle)[last].inverse();
        let was = c.placed(&idle)[last] * Point::ZERO;
        assert!((turn * was - placed[last] * Point::ZERO).hypot() < 1.0);
        for p in &arm.hand {
            worst = worst.max(edge.depth(back * (turn * (was + *p))));
        }
    }
    worst
}

#[test]
fn every_movement_that_fits_is_taken_without_a_new_hint_and_gives_everything_back() {
    let one = |subject: Subject| {
        let before = subject.hints(&subject.data);
        let (_, c) = subject.compiled(&subject.data);
        let body = Body::of(&c);
        let mut data = subject.data.clone();
        let mut made = vec![];
        for id in ids(&body) {
            let (new, name) = add(&data, &body, named(id).unwrap(), Choice::default()).unwrap();
            assert!(new.starts_with(data.trim_end()), "{}: {id}", subject.name);
            data = new;
            made.push((id, name));
        }
        let mut after = subject.hints(&data);
        after.retain(|h| !before.contains(h));
        assert!(after.is_empty(), "{}: {after:#?}", subject.name);

        let (_, c) = subject.compiled(&data);
        let idle = c.clip("idle").unwrap();
        for (id, name) in &made {
            let clip = c.clip(name).unwrap();
            let length = c.clips[clip].length;
            for track in &c.clips[clip].tracks {
                let of = |clip, t| c.value(clip, track.channel, t);
                for t in [0.0, length] {
                    let gone =
                        (id, t) == (&"pop_in", 0.0) || c.channels[track.channel].name == "lid_bend";
                    let (is, was) = (of(clip, t), of(idle, 0.0));
                    let off = (is[0] - was[0]).abs().max((is[1] - was[1]).abs());
                    assert!(
                        gone || off < 0.06,
                        "{} {name} {} at {t}: {is:?} {was:?}",
                        subject.name,
                        c.channels[track.channel].name
                    );
                }
            }
            if ["wave", "cheer", "point"].contains(id) {
                for i in 0..=40 {
                    let deep = hidden(&body, &c, name, length * f64::from(i) / 40.0);
                    // On its way back a club may pass the very edge of it.
                    let most = 0.025 * body.tall;
                    assert!(
                        deep < most,
                        "{} {name}: a hand is {deep:.0} deep in the face at {i}/40",
                        subject.name
                    );
                }
            }
        }
    };
    std::thread::scope(|s| {
        for subject in subjects() {
            s.spawn(|| one(subject));
        }
    });
}

#[test]
fn a_movement_is_only_offered_to_a_body_that_can_make_it() {
    let fit = |subject: &Subject| {
        let (_, c) = subject.compiled(&subject.data);
        let body = Body::of(&c);
        (
            ids(&body),
            body.fits(named("point").unwrap()).err(),
            body.fits(named("think").unwrap()).err(),
        )
    };
    for subject in subjects() {
        let (ids, point, think) = fit(&subject);
        let arms = ["_mascot", "_template", "kirana", "gupala", "one arm"];
        assert_eq!(
            ids.contains(&"point"),
            arms.contains(&&subject.name[..]),
            "{}",
            subject.name
        );
        let is_ui = ["bell", "switch"].contains(&&subject.name[..]);
        assert_eq!(ids.contains(&"nod"), !is_ui, "{}", subject.name);
        assert!(
            ids.contains(&"wave") && ids.contains(&"wobble"),
            "{}",
            subject.name
        );
        if is_ui {
            assert_eq!(point.unwrap(), "is for somebody, not for a component");
            assert_eq!(ids, ["wave", "pop_in", "wobble", "wrong"]);
        } else if point.is_some() {
            assert_eq!(point.unwrap(), "needs an arm");
        }
        // His club would hide his eyes.
        if subject.name == "gupala" {
            assert_eq!(think.unwrap(), "needs an empty hand that comes to the chin");
        }
    }
}

#[test]
fn a_thinking_hand_comes_to_the_chin() {
    let subject = Subject::of("characters/_mascot");
    let (_, c) = subject.compiled(&subject.data);
    let body = Body::of(&c);
    let (data, name) = add(
        &subject.data,
        &body,
        named("think").unwrap(),
        Choice::default(),
    )
    .unwrap();
    let (_, new) = subject.compiled(&data);
    let pose = new.pose(new.clip(&name).unwrap(), 1.4);
    let (idle, moves) = (
        c.moves(&c.pose(c.clip("idle").unwrap(), 0.0)),
        new.moves(&pose),
    );
    let head = body.head.unwrap();
    let chin = moves[head] * idle[head].inverse() * body.chin.unwrap();
    let near = body.arms.iter().flat_map(|arm| {
        let last = *arm.bones.last().unwrap();
        let from = arm.joints[arm.bones.len() - 1];
        let turn = moves[last] * idle[last].inverse();
        arm.hand
            .iter()
            .map(move |p| (turn * (from + *p) - chin).hypot())
    });
    let near = near.fold(f64::MAX, f64::min);
    assert!(near < 0.04 * body.tall, "{near}");
}

#[test]
fn what_was_chosen_is_known_until_a_key_is_changed() {
    let subject = Subject::of("characters/_mascot");
    let (_, c) = subject.compiled(&subject.data);
    let body = Body::of(&c);
    let wave = named("wave").unwrap();
    for arm in [Side::Left, Side::Right] {
        for (size, speed) in [(Size::Small, Speed::Quick), (Size::Big, Speed::Calm)] {
            let choice = Choice { arm, size, speed };
            let (data, name) = add(&subject.data, &body, wave, choice).unwrap();
            // It waves already, and keeps that.
            assert_eq!(name, "wave_2");
            subject.compiled(&data);
            let (is, found) = chosen(&data, &body, &name).unwrap();
            assert_eq!(is.id, "wave");
            assert_eq!((found.size, found.speed), (size, speed));
            // The usual arm is one of the two.
            assert!(found.arm == arm || found.arm == Side::Usual);
            let noted = data.replace("[clip.wave_2]\n", "[clip.wave_2]\n# mine\n");
            assert!(chosen(&noted, &body, &name).is_some());
            let at = data.find("[clip.wave_2]").unwrap();
            let changed = format!("{}{}", &data[..at], data[at..].replacen("0.4", "0.41", 1));
            assert_ne!(changed, data);
            assert!(chosen(&changed, &body, &name).is_none());
        }
    }
    assert!(chosen(&subject.data, &body, "wave").is_none());
}

/// Somebody has written beside it, and goes on below it.
#[test]
fn another_choice_leaves_all_that_is_not_its_own() {
    let subject = Subject::of("characters/_mascot");
    let (_, c) = subject.compiled(&subject.data);
    let body = Body::of(&c);
    let wave = named("wave").unwrap();
    let big = Choice {
        size: Size::Big,
        ..Choice::default()
    };
    let (data, _) = add(&subject.data, &body, wave, Choice::default()).unwrap();
    let head = "[clip.wave_2]\n";
    let after = "\n# Only at night.\n[clip.dream]\nlength = 1\nbody = [[0, 0], [0.5, 4], [1, 0]]\n";
    let noted = data.replace(head, &format!("{head}# for the shop\n")) + after;
    let new = again(&noted, &body, wave, "wave_2", big).unwrap();
    let (plain, _) = add(&subject.data, &body, wave, big).unwrap();
    assert_eq!(
        new,
        plain.replace(head, &format!("{head}# for the shop\n")) + after
    );
    subject.compiled(&new);
    // And back again to the byte.
    let back = again(&new, &body, wave, "wave_2", Choice::default()).unwrap();
    assert_eq!(back, noted);
}

/// TOML has more than one way to write a heading.
#[test]
fn a_clip_is_never_written_over_however_its_heading_looks() {
    let subject = Subject::of("characters/_mascot");
    for heading in ["[clip.\"wave\"]", "  [clip.wave]", "[clip . wave]"] {
        let data = subject.data.replace("[clip.wave]", heading);
        assert_ne!(data, subject.data);
        let (_, c) = subject.compiled(&data);
        let wave = named("wave").unwrap();
        let (new, name) = add(&data, &Body::of(&c), wave, Choice::default()).unwrap();
        assert_eq!(name, "wave_2");
        assert!(new.starts_with(data.trim_end()));
        subject.compiled(&new);
    }
}

#[test]
fn lines_of_windows_stay() {
    let subject = Subject::of("characters/_mascot");
    let (_, c) = subject.compiled(&subject.data);
    let data = subject.data.replace("\r\n", "\n").replace('\n', "\r\n");
    let (new, _) = add(
        &data,
        &Body::of(&c),
        named("nod").unwrap(),
        Choice::default(),
    )
    .unwrap();
    assert_eq!(new.matches('\n').count(), new.matches("\r\n").count());
}
