//! Every ready movement on every kind of body: our examples, and the smallest mascot with other arms than it is drawn with.

use std::fs;
use std::path::{Path, PathBuf};

use bonekit_moves::{Body, Choice, Side, Size, Speed, add, again, all, chosen, named};
use bonekit_play::Character;
use kurbo::Point;

const EXAMPLES: [&str; 15] = [
    "characters/_mascot",
    "characters/_template",
    "characters/kirana",
    "characters/gupala",
    "characters/oren",
    "characters/jalak",
    "characters/naga",
    "components/bell",
    "components/switch",
    // An egg with lids that are too short, one whose face is only drawn, a moustache with little room below it, a face
    // from the side, a small one that is turned, and somebody without any.
    "crates/moves/tests/faces/egg",
    "crates/moves/tests/faces/nubi",
    "crates/moves/tests/faces/toadstool",
    "crates/moves/tests/faces/side",
    "crates/moves/tests/faces/turned",
    "crates/moves/tests/faces/no_face",
];
/// Those that draw something.
const FACES: [&str; 4] = ["angry", "laugh", "sneeze", "dizzy"];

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

    fn texts(&self) -> [&str; 2] {
        [&self.data, &self.drawing]
    }

    fn body<'c>(&self, c: &'c Character) -> Body<'c> {
        Body::of(c, self.texts())
    }

    fn compiled(&self, data: &str) -> (bonekit_core::Character, Character) {
        self.compiled_with(data, &self.drawing)
    }

    fn compiled_with(&self, data: &str, drawing: &str) -> (bonekit_core::Character, Character) {
        let built = bonekit_core::compile_text(&self.name, data, drawing);
        let built = built.unwrap_or_else(|e| panic!("{}: {}", self.name, e[0]));
        let c = Character::read(&built.bytes).unwrap();
        (built, c)
    }

    fn hints(&self, [data, drawing]: [&str; 2]) -> Vec<String> {
        let (built, c) = self.compiled_with(data, drawing);
        let all = bonekit_hints::find(&self.folder, drawing, &built, &c);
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
        let before = subject.hints(subject.texts());
        let (_, c) = subject.compiled(&subject.data);
        let body = subject.body(&c);
        let mut texts = subject.texts().map(String::from);
        let mut made = vec![];
        for id in ids(&body) {
            let [data, drawing] = &texts;
            let movement = named(id).unwrap();
            let (new, name) = add([data, drawing], &body, movement, Choice::default()).unwrap();
            if !FACES.contains(&id) {
                assert!(
                    new[0].starts_with(data.trim_end()),
                    "{}: {id}",
                    subject.name
                );
                assert_eq!(new[1], *drawing);
            }
            texts = new;
            made.push((id, name));
        }
        let mut after = subject.hints(texts.each_ref().map(|t| &t[..]));
        after.retain(|h| !before.contains(h));
        assert!(after.is_empty(), "{}: {after:#?}", subject.name);

        let (_, c) = subject.compiled_with(&texts[0], &texts[1]);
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
        let body = subject.body(&c);
        (
            ids(&body),
            body.fits(named("point").unwrap()).err(),
            body.fits(named("think").unwrap()).err(),
        )
    };
    for subject in subjects() {
        let (ids, point, think) = fit(&subject);
        let arms = [
            "_mascot",
            "_template",
            "kirana",
            "gupala",
            "one arm",
            "toadstool",
        ];
        assert_eq!(
            ids.contains(&"point"),
            arms.contains(&&subject.name[..]),
            "{}",
            subject.name
        );
        let is_ui = ["bell", "switch"].contains(&&subject.name[..]);
        let in_one_piece = ["nubi", "turned", "no_face"].contains(&&subject.name[..]);
        let nods = !is_ui && !in_one_piece;
        assert_eq!(ids.contains(&"nod"), nods, "{}", subject.name);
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
        for id in FACES {
            // The stars say it without one.
            let faceless = ["no_face", "_template"].contains(&&subject.name[..]);
            let fits = !is_ui && (!faceless || id == "dizzy");
            assert_eq!(ids.contains(&id), fits, "{} {id}", subject.name);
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
    let body = subject.body(&c);
    let ([data, _], name) = add(
        subject.texts(),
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
    let body = subject.body(&c);
    let wave = named("wave").unwrap();
    for arm in [Side::Left, Side::Right] {
        for (size, speed) in [(Size::Small, Speed::Quick), (Size::Big, Speed::Calm)] {
            let choice = Choice { arm, size, speed };
            let ([data, _], name) = add(subject.texts(), &body, wave, choice).unwrap();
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
    let body = subject.body(&c);
    let wave = named("wave").unwrap();
    let big = Choice {
        size: Size::Big,
        ..Choice::default()
    };
    let ([data, _], _) = add(subject.texts(), &body, wave, Choice::default()).unwrap();
    let head = "[clip.wave_2]\n";
    let after = "\n# Only at night.\n[clip.dream]\nlength = 1\nbody = [[0, 0], [0.5, 4], [1, 0]]\n";
    let noted = data.replace(head, &format!("{head}# for the shop\n")) + after;
    let new = again(&noted, &body, wave, "wave_2", big).unwrap();
    let ([plain, _], _) = add(subject.texts(), &body, wave, big).unwrap();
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
        let texts = [&data[..], &subject.drawing];
        let ([new, _], name) = add(texts, &subject.body(&c), wave, Choice::default()).unwrap();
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
    let ([new, _], _) = add(
        [&data, &subject.drawing],
        &subject.body(&c),
        named("nod").unwrap(),
        Choice::default(),
    )
    .unwrap();
    assert_eq!(new.matches('\n').count(), new.matches("\r\n").count());
}

/// Every other clip, and the character at rest, look as they did before, to the pixel.
#[test]
fn what_is_drawn_for_a_movement_is_seen_in_it_and_nowhere_else() {
    for subject in subjects() {
        let (_, was) = subject.compiled(&subject.data);
        let body = subject.body(&was);
        if body.fits(named("angry").unwrap()).is_err() {
            continue;
        }
        let mut texts = subject.texts().map(String::from);
        for id in FACES {
            let now = texts.each_ref().map(|t| &t[..]);
            texts = add(now, &body, named(id).unwrap(), Choice::default())
                .unwrap()
                .0;
        }
        let (_, c) = subject.compiled_with(&texts[0], &texts[1]);
        for (n, clip) in was.clips.iter().enumerate() {
            let same = c.clip(&clip.name).unwrap();
            for part in [0.0, 0.3, 0.7] {
                let second = clip.length * part;
                let corners = |c: &Character, clip| {
                    let frame = c.frame(&c.pose(clip, second), None);
                    let all = frame.indices.iter().map(|i| frame.vertices[*i as usize].at);
                    all.collect::<Vec<_>>()
                };
                let (a, b) = (corners(&was, n), corners(&c, same));
                assert_eq!(a.len(), b.len(), "{} {}", subject.name, clip.name);
                let near = |(a, b): (&[f32; 2], &[f32; 2])| {
                    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 0.01
                };
                assert!(a.iter().zip(&b).all(near), "{} {}", subject.name, clip.name);
            }
        }
        // It is not larger, or it would be smaller in a page.
        assert_eq!(was.bounds, c.bounds, "{}", subject.name);
    }
}

/// A second press, or another movement, draws nothing twice, and finds its own numbers again.
#[test]
fn what_is_drawn_already_is_used_again() {
    for name in ["_mascot", "kirana", "jalak"] {
        let mut subject = Subject::of(&format!("characters/{name}"));
        let mut drawings = vec![];
        for id in ["angry", "angry", "sneeze", "laugh", "dizzy", "dizzy"] {
            let (_, c) = subject.compiled(&subject.data);
            let (texts, clip) = add(
                subject.texts(),
                &subject.body(&c),
                named(id).unwrap(),
                Choice::default(),
            )
            .unwrap();
            [subject.data, subject.drawing] = texts;
            drawings.push(subject.drawing.clone());
            let (_, c) = subject.compiled(&subject.data);
            let (is, choice) = chosen(&subject.data, &subject.body(&c), &clip).unwrap();
            assert_eq!((&is.id[..], choice), (id, Choice::default()), "{name}");
        }
        assert_eq!(drawings[0], drawings[1]);
        assert_eq!(drawings[4], drawings[5]);
        for art in ["mouth_frown", "mouth_laugh", "dizzy_star_a", "sneeze_spray"] {
            let count = subject.drawing.matches(&format!("id=\"{art}\"")).count();
            assert!(count <= 1, "{name}: {art} {count}");
        }
    }
}

/// A smile does not stay under another mouth, nor an old eye under a shut one.
#[test]
fn one_mouth_is_seen_at_a_time() {
    for (place, mouths, eyes) in [
        ("characters/_mascot", vec!["smile"], vec!["left", "right"]),
        ("characters/gupala", vec!["mulut"], vec![]),
        ("characters/oren", vec!["mouth"], vec![]),
        (
            "crates/moves/tests/faces/nubi",
            vec![],
            vec!["eyes", "pupils"],
        ),
        ("crates/moves/tests/faces/side", vec!["mouth"], vec!["eye"]),
    ] {
        let subject = Subject::of(place);
        let (_, c) = subject.compiled(&subject.data);
        let laugh = named("laugh").unwrap();
        let (texts, clip) =
            add(subject.texts(), &subject.body(&c), laugh, Choice::default()).unwrap();
        let (_, c) = subject.compiled_with(&texts[0], &texts[1]);
        let pose = c.pose(c.clip(&clip).unwrap(), 1.0);
        let shown = |name: &str| pose.shown[c.parts.iter().position(|p| p == name).unwrap()];
        assert!(shown("mouth_laugh"), "{place}");
        for old in mouths.iter().chain(&eyes) {
            assert!(!shown(old), "{place}: {old}");
        }
    }
}

/// Somebody has called something else so.
#[test]
fn a_name_that_is_taken_stays_with_its_owner() {
    let mut subject = Subject::of("characters/_mascot");
    let other = "<g id=\"mouth_frown\"><path d=\"M0 0H9V9Z\" fill=\"#123456\"/></g></svg>";
    subject.drawing = subject.drawing.replace("</svg>", other);
    let (_, c) = subject.compiled(&subject.data);
    let angry = named("angry").unwrap();
    let (texts, _) = add(subject.texts(), &subject.body(&c), angry, Choice::default()).unwrap();
    assert!(
        texts[1].contains(other.trim_end_matches("</svg>"))
            && texts[1].contains("\"mouth_frown_2\"")
    );
    subject.compiled_with(&texts[0], &texts[1]);
}

/// Written in another way, a new line would belong to something else, so nothing is written.
#[test]
fn sections_that_cannot_be_written_into_are_named() {
    let subject = Subject::of("crates/moves/tests/faces/side");
    let data = subject.data.replace("mouth = { bone = \"head\" }\n", "");
    let data = data + "\n[parts.mouth]\nbone = \"head\"\n";
    let (_, c) = subject.compiled(&data);
    let texts = [&data[..], &subject.drawing];
    let why = add(
        texts,
        &Body::of(&c, texts),
        named("laugh").unwrap(),
        Choice::default(),
    );
    assert_eq!(
        why.err().unwrap(),
        "needs [parts] as one section, a line for each name"
    );
}

/// Both files of a movement that is given to the face from the side, after these changes of its data and its drawing.
fn on_side(id: &str, data: &[[&str; 2]], drawing: &[[&str; 2]]) -> [String; 2] {
    on("crates/moves/tests/faces/side", id, data, drawing)
}

fn on(face: &str, id: &str, data: &[[&str; 2]], drawing: &[[&str; 2]]) -> [String; 2] {
    let mut subject = Subject::of(face);
    for [was, is] in data {
        assert!(subject.data.contains(was));
        subject.data = subject.data.replace(was, is);
    }
    for [was, is] in drawing {
        assert!(subject.drawing.contains(was));
        subject.drawing = subject.drawing.replace(was, is);
    }
    let (_, c) = subject.compiled(&subject.data);
    let way = named(id).unwrap();
    let (texts, _) = add(subject.texts(), &subject.body(&c), way, Choice::default()).unwrap();
    subject.compiled_with(&texts[0], &texts[1]);
    texts
}

/// A garden hose, and a gradient with the name of a mouth.
#[test]
fn what_belongs_to_somebody_else_is_not_used() {
    let data = [[
        "[parts]\n",
        "hose = [\"body\", [40, 460]]\nspray = [\"hose\", [40, 460]]\n\n[parts]\nspray = { bone = \"spray\" }\n",
    ]];
    let drawing = [[
        "</svg>",
        "<path id=\"spray\" d=\"M0 400H40V420H0Z\" fill=\"#00F\"/>\n<defs><linearGradient id=\"mouth_laugh\"><stop offset=\"0\" stop-color=\"#F00\"/></linearGradient></defs></svg>",
    ]];
    let mut all = data.to_vec();
    let rest = "mouth = { bone = \"head\" }\n\n[rest]\n\"spray.show\" = 0\n";
    all.push(["mouth = { bone = \"head\" }\n", rest]);
    let [data, drawing] = on_side("sneeze", &all, &drawing);
    assert!(data.contains("\"sneeze_spray.show\" = [["), "{data}");
    assert!(!data.contains("\"spray.show\" = [["), "{data}");
    assert!(drawing.contains("id=\"mouth_laugh_2\""), "{drawing}");
}

/// The colours fade out over the same width at the edge of every shape, which is much for a drawing of an icon.
#[test]
fn a_small_drawing_gets_a_small_mouth() {
    let wide = |drawing: &str| {
        let scene = bonekit_core::Scene::read(drawing, None).unwrap();
        let of = |id: &str| {
            let one = scene
                .elements
                .iter()
                .position(|e| e.id.as_deref() == Some(id));
            let all = scene.whole(one.unwrap());
            let all = all
                .flat_map(|i| &scene.elements[i].mesh.anchors)
                .map(|p| p[0]);
            let (a, b) = all.fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
            b - a
        };
        of("mouth_laugh") / of("head")
    };
    let large = wide(&on_side("laugh", &[], &[])[1]);
    let data = [
        ["190, 470", "9.5, 23.5"],
        ["190, 460", "9.5, 23"],
        ["195, 325", "9.75, 16.25"],
        ["shadow = [90, 10]", "shadow = [4.5, 0.5]"],
    ];
    let drawing = [
        [
            "viewBox=\"0 0 400 500\">",
            "viewBox=\"0 0 20 25\"><g transform=\"scale(0.05)\">",
        ],
        ["</svg>", "</g></svg>"],
    ];
    let small = wide(&on_side("laugh", &data, &drawing)[1]);
    assert!((small / large - 1.0).abs() < 0.1, "{small} {large}");
}

/// [face] has the mouth, and the eyes are a part like any other.
#[test]
fn a_face_without_eyes_of_its_own_has_those_that_are_drawn() {
    let mouth = "mouth = { bone = \"head\" }\n";
    let face = "\n[face]\nbone = \"head\"\nafter = \"eye\"\nmouth_closed = \"mouth\"\n\n[face_parts]\nmouth = { at = [281, 284] }\n";
    for id in FACES {
        let [data, _] = on_side(id, &[[mouth, face]], &[]);
        assert!(!data.contains("nan") && !data.contains("inf"), "{data}");
        assert_eq!(
            data.contains("\"eye.show\" = [["),
            id != "angry",
            "{id}: {data}"
        );
    }
}

/// It opens and closes. Without it the nose would hang in the air.
#[test]
fn a_muzzle_with_its_mouth_on_it_stays() {
    let line = "<path id=\"mouth\" d=\"M262 282Q280 292 300 276\" fill=\"none\"";
    let muzzle = "<path id=\"mouth\" d=\"M200 270L320 260L310 300L210 300Z\" fill=\"#FFFFFF\"";
    let [data, _] = on_side("angry", &[], &[[line, muzzle]]);
    assert!(
        !data.contains("mouth_frown") && !data.contains("\"mouth.show\""),
        "{data}"
    );
}

/// The snout of a pig is its nose, and it has a mouth besides.
#[test]
fn a_snout_is_no_beak_where_a_mouth_is() {
    let mut subject = Subject::of("characters/_mascot");
    let was = "\n[face_parts]\n";
    assert!(subject.data.contains(was));
    subject.data = subject
        .data
        .replace(was, &format!("{was}snout = {{ at = [0, 0] }}\n"));
    let snout = "<path id=\"snout\" d=\"M0 0H9V9Z\" fill=\"#F7A\"/></svg>";
    subject.drawing = subject.drawing.replace("</svg>", snout);
    let (_, c) = subject.compiled(&subject.data);
    let angry = named("angry").unwrap();
    let (texts, _) = add(subject.texts(), &subject.body(&c), angry, Choice::default()).unwrap();
    assert!(texts[1].contains("id=\"mouth_frown\""));
}

/// Narrow eyes look stern wherever they look, so they turn round as the others do, and the line around them goes.
#[test]
fn narrow_eyes_are_dizzy_too() {
    let dizzy = |high: u32| {
        let eye = |id: &str, x: u32| {
            let was =
                format!("<circle id=\"{id}\" cx=\"{x}\" cy=\"440\" r=\"44\" fill=\"#0E1730\"/>");
            let is = format!(
                "<ellipse id=\"{id}\" cx=\"{x}\" cy=\"440\" rx=\"44\" ry=\"{high}\" fill=\"#FFF\"/>"
            );
            [was, is]
        };
        let eyes = [eye("eye", 290), eye("eye_r", 410)];
        let liner = "<path id=\"liner\" d=\"M244 430Q290 400 336 430\" fill=\"none\" stroke=\"#222\" stroke-width=\"5\"/>\n</svg>";
        on(
            "crates/moves/tests/faces/egg",
            "dizzy",
            &[[
                "[face_parts]\n",
                "[face_parts]\nliner = { at = [290, 440] }\n",
            ]],
            &[
                [&eyes[0][0], &eyes[0][1]],
                [&eyes[1][0], &eyes[1][1]],
                ["</svg>", liner],
            ],
        )
    };
    let [data, drawing] = dizzy(30);
    assert!(drawing.contains("eyes_spiral") && data.contains("liner.show"));
    assert!(!dizzy(44)[1].contains("eyes_spiral"));
}
