//! Holds `Actor` against what the addon does in Godot, written into tests/runtime/ by tests/runtime.sh. The layout of
//! the files is described in docs/runtime-spec.md.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bonekit_play::{Actor, Character, Layer, Piece, Place, Shape, Signal, Slot, TICK};
use kurbo::{Affine, Vec2};

/// Degrees, units of the drawing and px. The same limit as in tests/godot.rs.
const ALLOWED: f64 = 0.02;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn numbers(words: &[&str]) -> Vec<f64> {
    words.iter().map(|w| w.parse().unwrap()).collect()
}

/// Godot keeps places and speeds in 32 bits. The last digit decides in which tick a run counts as a walk again.
fn single(v: Vec2) -> Vec2 {
    Vec2::new(f64::from(v.x as f32), f64::from(v.y as f32))
}

struct Game<'t> {
    c: Arc<Character>,
    actor: Actor,
    /// Names that the file gives to what is hit.
    targets: Vec<&'t str>,
    off: Vec<String>,
    worst: BTreeMap<String, (f64, String)>,
}

impl<'t> Game<'t> {
    fn name(&self, s: Signal) -> String {
        match s {
            Signal::AttackStarted => "attack_started".into(),
            Signal::HitStarted => "hit_started".into(),
            Signal::Hit(target) => format!("hit {}", self.targets[target as usize]),
            Signal::HitEnded => "hit_ended".into(),
            Signal::AttackFinished => "attack_finished".into(),
            Signal::HurtFinished => "hurt_finished".into(),
            Signal::Blocked => "blocked".into(),
            Signal::StunFinished => "stun_finished".into(),
            Signal::DefeatFinished => "defeat_finished".into(),
            Signal::Revived => "revived".into(),
            Signal::ClipMark(clip, mark) => {
                let clip = &self.c.clips[clip];
                format!("clip_mark {} {}", clip.marks[mark].1, clip.name)
            }
            Signal::ClipCompleted(clip) => format!("clip_completed {}", self.c.clips[clip].name),
            Signal::ClipCut(clip) => format!("clip_cut {}", self.c.clips[clip].name),
            Signal::ClipFinished(clip) => format!("clip_finished {}", self.c.clips[clip].name),
            Signal::Landed => "landed".into(),
            Signal::Footstep(leg) => format!("footstep {}", self.c.legs[leg].name),
        }
    }

    /// Gives an order such as "hurt -300 0 : yes" and looks at its answer.
    fn order(&mut self, at: &str, line: &'t str) {
        let (order, answer) = match line.split_once(" : ") {
            Some((order, answer)) => (order, Some(answer == "yes")),
            None => (line, None),
        };
        let words: Vec<&str> = order.split(' ').collect();
        let n = |i: usize| words[i].parse::<f64>().unwrap();
        let a = &mut self.actor;
        let mut given = None;
        match words[0] {
            "move" => a.go(n(1), words.len() > 2),
            "jump" => a.jump(),
            "attack" => given = Some(a.attack(words.len() > 1)),
            "block" => a.block(words.len() == 1),
            "stun" => a.stun(n(1)),
            "hurt" => given = Some(a.hurt(Vec2::new(n(1), n(2)))),
            "defeat" => a.defeat(),
            "revive" => a.revive(),
            "play" => given = Some(a.play(words[1])),
            "hit_stop" => a.hit_stop(n(1)),
            "face" => a.face_towards(n(1)),
            "react" => given = Some(a.react(words[1])),
            "set" => given = Some(a.set(words[1], n(2) == 1.0)),
            "value" => given = Some(a.set_value(words[1], n(2))),
            "look" if words[1] == "off" => _ = a.look_at(None),
            "look" => given = Some(a.look_at(Some(Vec2::new(n(1), n(2))))),
            "calm" => a.reduced_motion = n(1) == 1.0,
            "size" => a.size = n(1),
            "place" => a.put(Vec2::new(n(1), n(2))),
            "touch" => {
                let known = self.targets.iter().position(|t| *t == words[1]);
                let id = known.unwrap_or_else(|| {
                    self.targets.push(words[1]);
                    self.targets.len() - 1
                });
                a.touched(id as u32, n(2));
            }
            other => panic!("{at}: unknown order {other}"),
        }
        if given != answer {
            self.off.push(format!("{at} {line}: it answers {given:?}"));
        }
    }

    /// Fetches every signal there is. `then` holds what the file says and what a game answers in between.
    fn listen(&mut self, at: &str, then: &mut std::vec::IntoIter<&'t str>) {
        while let Some(signal) = self.actor.signal() {
            let here = self.name(signal);
            let there = then.next().unwrap_or("nothing");
            if there.strip_prefix("say ") != Some(&here) {
                self.off
                    .push(format!("{at}: it says {here}, Godot {there}"));
            }
            while let Some(answer) = then
                .as_slice()
                .first()
                .and_then(|l| l.strip_prefix("answer "))
            {
                then.next();
                self.order(at, answer);
            }
        }
    }

    fn near(&mut self, at: &str, what: &str, here: &[f64], there: &[f64]) {
        assert_eq!(here.len(), there.len(), "{at} {what}");
        for (i, (a, b)) in here.iter().zip(there).enumerate() {
            // A whole turn more or less is the same angle.
            let gap = match what.starts_with("bone") && i == 0 {
                true => ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs(),
                false => (a - b).abs(),
            };
            let kind = what.split(' ').next().unwrap().to_string();
            let entry = self.worst.entry(kind).or_default();
            if gap > entry.0 {
                *entry = (gap, format!("{at} {what}: {a:.3}, Godot {b:.3}"));
            }
            if gap > ALLOWED || gap.is_nan() {
                let line = format!("{at} {what}: {a:.3}, Godot {b:.3}");
                self.off.push(line);
            }
        }
    }

    /// Compares everything there is to see with one `see` of the file.
    fn see(&mut self, at: &str, lines: &[&str]) {
        let c = Arc::clone(&self.c);
        let pose = self.actor.pose().clone();
        let mut seen = vec!["trail", "hit", "hidden"];
        seen.retain(|w| !lines.iter().any(|l| l.split(' ').next() == Some(w)));
        let effects = lines.iter().filter(|l| l.starts_with("effect ")).count();
        if self.actor.effects().len() != effects {
            let shown = self.actor.effects().len();
            self.off
                .push(format!("{at}: {shown} effects, Godot {effects}"));
        }
        let (mut effect, mut fade) = (0, 0);
        for line in lines {
            let words: Vec<&str> = line.split(' ').collect();
            let n = |from: usize| numbers(&words[from..]);
            match words[0] {
                "place" => {
                    let Place { at: p, speed, .. } = self.actor.place();
                    self.near(at, "place", &[p.x, p.y, speed.x, speed.y], &n(1));
                }
                "rig" => {
                    let s = self.actor.stretch() / self.actor.size;
                    self.near(at, "rig", &[s.x, s.y], &n(1));
                }
                "shadow" => {
                    let shadow = self.actor.shadow();
                    self.near(at, "shadow", &shadow, &n(1));
                }
                "trail" if self.actor.trail() => {}
                "hit" if self.actor.hit_area().is_some() => {
                    let area = self.actor.hit_area().unwrap();
                    self.near(at, "hit", &area, &n(1));
                }
                "effect" => {
                    let Some(p) = self.actor.effects().get(effect).copied() else {
                        continue;
                    };
                    effect += 1;
                    let name = &c.file.head.effects[p.effect].name;
                    if *name != words[1] || p.frame.to_string() != words[2] {
                        self.off
                            .push(format!("{at}: {name} {}, Godot {line}", p.frame));
                    }
                    let here = [p.angle.to_degrees(), p.scale, p.at.x, p.at.y];
                    self.near(at, "effect", &here, &n(3));
                }
                "bone" => {
                    let i = c.bone(words[1]).unwrap();
                    let (b, home) = (pose.bones[i], c.rest().bones[i].at);
                    let mut there = n(2);
                    if there.len() == 1 {
                        there.extend([home.x, home.y]);
                    }
                    if there.len() == 3 {
                        there.extend([1.0, 1.0]);
                    }
                    let here = [b.angle.to_degrees(), b.at.x, b.at.y, b.scale.x, b.scale.y];
                    self.near(at, &format!("bone {}", words[1]), &here, &there);
                }
                "face" => {
                    let [a, b, d, e, f] = pose.face;
                    let here = [pose.look.x, pose.look.y, a, b, d, e, f];
                    self.near(at, "face", &here, &n(1));
                }
                "hidden" => {
                    let parts = c.parts.iter().zip(&pose.shown);
                    let mut here: Vec<&str> = parts.filter(|p| !p.1).map(|p| &p.0[..]).collect();
                    here.sort_unstable();
                    if here != words[1..] {
                        self.off.push(format!("{at}: hides {here:?}, Godot {line}"));
                    }
                }
                "fade" => {
                    self.near(at, line, &[pose.seen[fade]], &n(2));
                    fade += 1;
                }
                _ => self.off.push(format!("{at}: no {line}")),
            }
        }
        assert_eq!(fade, pose.seen.len(), "{at}");
        let shows = [
            ("trail", self.actor.trail()),
            ("hit", self.actor.hit_area().is_some()),
            ("hidden", pose.shown.contains(&false)),
        ];
        for (what, _) in shows
            .iter()
            .filter(|(what, here)| *here && seen.contains(what))
        {
            self.off
                .push(format!("{at}: {what}, which Godot does not show"));
        }
    }
}

/// The lines of one tick without their number, and what there is to see at its end.
type Tick<'t> = (Vec<&'t str>, Option<Vec<&'t str>>);

fn ticks(scene: &str) -> Vec<Tick<'_>> {
    let mut out: Vec<Tick> = vec![];
    for line in scene.lines() {
        let Some((number, rest)) = line.split_once(' ') else {
            out.last_mut().unwrap().1.as_mut().unwrap().push(line);
            continue;
        };
        let Ok(number) = number.parse::<usize>() else {
            out.last_mut().unwrap().1.as_mut().unwrap().push(line);
            continue;
        };
        out.resize_with(number.max(out.len()), Default::default);
        match rest {
            "see" => out[number - 1].1 = Some(vec![]),
            _ => out[number - 1].0.push(rest),
        }
    }
    out
}

fn play<'t>(game: &mut Game<'t>, name: &str, scene: &'t str) {
    let mut state = "";
    for (i, (lines, see)) in ticks(scene).into_iter().enumerate() {
        let at = format!("[{name}] {}", i + 1);
        let heard: Vec<&str> = lines
            .iter()
            .copied()
            .filter(|l| l.starts_with("say ") || l.starts_with("answer "))
            .collect();
        let mut heard = heard.into_iter();
        for order in lines.iter().filter_map(|l| l.strip_prefix("do ")) {
            game.order(&at, order);
            game.listen(&at, &mut heard);
        }
        let before = game.actor.place();
        if let Some(speed) = game.actor.tick(TICK) {
            // What stands on the floor stays at its height and loses its fall, everything else moves freely.
            let floor = before.floor && speed.y >= 0.0;
            let speed = single(Vec2::new(speed.x, if floor { 0.0 } else { speed.y }));
            let free = Place {
                at: single(before.at + speed * TICK),
                speed,
                floor,
            };
            let world = lines.iter().find_map(|l| l.strip_prefix("world "));
            let place = world.map_or(free, |w| {
                let n = numbers(&w.split(' ').collect::<Vec<_>>());
                Place {
                    at: Vec2::new(n[0], n[1]),
                    speed: Vec2::new(n[2], n[3]),
                    floor: n[4] == 1.0,
                }
            });
            game.actor.arrive(place);
        }
        game.listen(&at, &mut heard);
        for missing in heard {
            game.off.push(format!("{at}: Godot {missing}"));
        }
        game.actor.pose();
        state = lines
            .iter()
            .find_map(|l| l.strip_prefix("is "))
            .unwrap_or(state);
        let a = &game.actor;
        let here = format!(
            "{} {} {} {}",
            a.state(),
            a.facing(),
            u8::from(a.can_act()),
            a.strike()
        );
        if here != state {
            game.off.push(format!("{at}: it is {here}, Godot {state}"));
        }
        if let Some(lines) = see {
            game.see(&at, &lines);
        }
    }
}

#[test]
fn does_in_a_game_what_the_addon_does_in_godot() {
    let mut off = vec![];
    for id in [
        "_fades", "_ghost", "_loader", "_mascot", "_states", "_switch", "_values", "gupala",
        "jalak", "kirana", "naga", "oren", "raka",
    ] {
        let c = if id == "_states" {
            states("")
        } else if id == "_values" {
            states("tests/values.toml")
        } else if ["_fades", "_ghost"].contains(&id) {
            fades(id)
        } else if id.starts_with('_') {
            template(id)
        } else {
            example(id)
        };
        let file = root().join(format!("tests/runtime/{id}.txt"));
        let text = std::fs::read_to_string(file).unwrap();
        let mut worst: BTreeMap<String, (f64, String)> = BTreeMap::new();
        let mut scenes = 0;
        for part in text.split("\n[scene ").skip(1) {
            scenes += 1;
            let (name, scene) = part.split_once("]\n").unwrap();
            let mut game = Game {
                actor: Actor::new(&c, Vec2::ZERO, 1),
                c: Arc::clone(&c),
                targets: vec![],
                off: vec![],
                worst: BTreeMap::new(),
            };
            play(&mut game, name, scene);
            off.extend(game.off.iter().take(3).map(|l| format!("{id} {l}")));
            for (kind, entry) in game.worst {
                let w = worst.entry(kind).or_default();
                if entry.0 > w.0 {
                    *w = entry;
                }
            }
        }

        let least = if c.is_mascot() { 8 } else { 20 };
        let least = if id == "_ghost" { 6 } else { least };
        assert!(scenes > least, "{id}: run tests/runtime.sh --write");
        for (kind, (gap, what)) in worst {
            println!("{id}: {kind} at most {gap:.4}, {what}");
        }
    }
    assert!(
        off.is_empty(),
        "{} off, such as\n{}",
        off.len(),
        off[..off.len().min(60)].join("\n")
    );
}

fn example(id: &str) -> Arc<Character> {
    let file = root().join(format!("godot/characters/{id}.bonekit"));
    Arc::new(Character::read(&std::fs::read(file).unwrap()).unwrap())
}

fn kirana() -> Arc<Character> {
    example("kirana")
}

/// A template, which is built nowhere else.
fn template(id: &str) -> Arc<Character> {
    built(&format!("characters/{id}"))
}

fn built(folder: &str) -> Arc<Character> {
    let built = bonekit_core::compile_folder(&root().join(folder));
    Arc::new(Character::read(&built.ok().unwrap().bytes).unwrap())
}

/// The mascot of the template with the lasting states of tests/states.toml and what stands in one more file, as
/// tests/states.sh puts them together.
fn states(more: &str) -> Arc<Character> {
    let text = |file| std::fs::read_to_string(root().join(file)).unwrap();
    let mut data = text("characters/_mascot/character.toml") + &text("tests/states.toml");
    if !more.is_empty() {
        data += &text(more);
    }
    let drawing = text("characters/_mascot/drawing.svg");
    let built = bonekit_core::compile_text("_states", &data, &drawing);
    Arc::new(Character::read(&built.ok().unwrap().bytes).unwrap())
}

/// What tests/fades.sh puts together, `_fades` or `_ghost`.
fn fades(id: &str) -> Arc<Character> {
    let text = |file| std::fs::read_to_string(root().join(file)).unwrap();
    let (from, data) = match id {
        "_fades" => (
            "_mascot",
            (text("characters/_mascot/character.toml")
                + &text("tests/states.toml")
                + &text("tests/fades.toml"))
                .replace(
                    "\n[idle]\n",
                    "\n[idle]\n\"scarf.opacity\" = { base = 0.8, breath = [[0.2, 0]] }\n",
                )
                .replace("\n[rest]\n", "\n[rest]\n\"leaf_right.opacity\" = 0.6\n"),
        ),
        _ => (
            "kirana",
            text("characters/kirana/character.toml") + &text("tests/fades-game.toml"),
        ),
    };
    let drawing = text(&format!("characters/{from}/drawing.svg"));
    let built = bonekit_core::compile_text(id, &data, &drawing);
    Arc::new(Character::read(&built.ok().unwrap().bytes).unwrap())
}

/// The switch of the template with a value that moves its knob.
fn bar() -> Arc<Character> {
    let text =
        |file| std::fs::read_to_string(root().join("characters/_switch").join(file)).unwrap();
    let more = "\n[clip.fill]\nlength = 1\n\"knob.pos\" = [[0, [0, 0]], [1, [100, 0]]]\n[value.fill]\nclip = \"fill\"\n";
    let built =
        bonekit_core::compile_text("b", &(text("character.toml") + more), &text("drawing.svg"));
    Arc::new(Character::read(&built.ok().unwrap().bytes).unwrap())
}

/// The switch of the template with a state that goes on, one that runs once, and a knob that follows a point.
fn still_states() -> Arc<Character> {
    let text =
        |file| std::fs::read_to_string(root().join("characters/_switch").join(file)).unwrap();
    let more = "\n[state.turning]\nknob = { sin = [[20, 1]] }\n[state.once]\nlength = 0.5\nloop = false\nknob = [[0.0, 0], [0.5, 90]]\n[follow]\nknob = 12\n";
    let built =
        bonekit_core::compile_text("s", &(text("character.toml") + more), &text("drawing.svg"));
    Arc::new(Character::read(&built.ok().unwrap().bytes).unwrap())
}

/// A switch that is on when a page opens is on in the first picture, and does not roll there. A hit stop only puts that off.
#[test]
fn a_state_of_the_first_tick_is_there_at_once() {
    let c = template("_switch");
    let knob = c.bone("knob").unwrap();
    let at = |a: &mut Actor| a.pose().bones[knob].at.x - c.rest().bones[knob].at.x;
    for held in [false, true] {
        let mut a = Actor::new(&c, Vec2::ZERO, 1);
        a.set("on", true);
        if held {
            a.hit_stop(0.1);
            for _ in 0..7 {
                a.tick(TICK);
            }
        }
        a.tick(TICK);
        assert!((at(&mut a) - 112.0).abs() < 1e-4, "{held} {}", at(&mut a));
        a.set("on", false);
        a.tick(TICK);
        assert!(at(&mut a) > 100.0, "off it goes its way");
    }
}

/// What tests/states.toml cannot hold beside its own `seen`.
#[test]
fn coming_into_view_is_answered_each_time_if_the_file_says_so() {
    let text =
        |file| std::fs::read_to_string(root().join("characters/_mascot").join(file)).unwrap();
    let more = "\n[on]\nseen = { clip = [\"wave\", \"nod\"], again = true }\n";
    let nod = "[clip.nod]\n";
    let marks = format!("{nod}marks = [[0.5, \"low\"]]\n");
    let data = text("character.toml").replacen(nod, &marks, 1) + more;
    let built = bonekit_core::compile_text("m", &data, &text("drawing.svg"));
    let c = Arc::new(Character::read(&built.ok().unwrap().bytes).unwrap());
    let mut a = Actor::new(&c, Vec2::ZERO, 1);
    for clip in ["wave", "nod", "wave"] {
        assert!(a.react("seen") && !a.react("click"));
        a.tick(TICK);
        assert_eq!(a.state(), clip);
    }
    // And a mark is passed in the very tick whose time it has.
    let mut a = Actor::new(&c, Vec2::ZERO, 1);
    assert!(a.play("nod"));
    let nod = c.clip("nod").unwrap();
    for wanted in [None, Some(Signal::ClipMark(nod, 0)), None] {
        a.tick(0.25);
        assert_eq!(a.signal(), wanted);
    }
}

/// Who does not know what a newer file has must not play it wrongly.
#[test]
fn a_newer_file_is_refused_in_plain_words() {
    let built = bonekit_core::compile_folder(&root().join("characters/_switch"));
    let mut bytes = built.ok().unwrap().bytes;
    assert_eq!(bytes[8], 3);
    bytes[8] = 8;
    let why = Character::read(&bytes).err().unwrap();
    assert!(
        why.contains("format version 8") && why.contains("versions 1 to 7"),
        "{why}"
    );
}

/// The same number ends in the very same pose from below, from above and from the first tick on. On the way a jump is
/// eased, and what keeps coming, as under a finger, is there in every tick.
#[test]
fn a_value_ends_where_its_number_says() {
    let c = states("tests/values.toml");
    let after = |numbers: &[f64]| {
        let mut a = Actor::new(&c, Vec2::ZERO, 1);
        for n in numbers {
            assert!(a.set_value("tide", *n));
            for _ in 0..600 {
                a.tick(TICK);
            }
        }
        assert_eq!(a.value(0), 0.6);
        format!("{:?}", a.pose().face)
    };
    let there = after(&[0.6]);
    for way in [
        &[0.0, 0.6][..],
        &[1.0, 0.6],
        &[0.2, 0.9, 0.6],
        &[0.6, f64::NAN],
    ] {
        assert_eq!(after(way), there, "{way:?}");
    }

    // The mouth opens with the number, from 0 to 1.
    let mouth = |a: &mut Actor| a.pose().face[3];
    let mut a = Actor::new(&c, Vec2::ZERO, 1);
    a.tick(TICK);
    a.set_value("tide", 0.8);
    a.tick(TICK);
    assert!(mouth(&mut a) < 0.05, "a jump does not jump the picture");
    let mut ticks = 1;
    while mouth(&mut a) <= 0.79 {
        a.tick(TICK);
        ticks += 1;
    }
    assert!((20..35).contains(&ticks), "{ticks}");
    let mut a = Actor::new(&c, Vec2::ZERO, 1);
    a.tick(TICK);
    for i in 1..=60 {
        a.set_value("tide", f64::from(i) / 60.0);
        a.tick(TICK);
        let behind = f64::from(i) / 60.0 - mouth(&mut a);
        assert!(i < 6 || behind.abs() < 1e-9, "{i}: {behind}");
    }
    // After a rest the next jump is eased again.
    for _ in 0..10 {
        a.tick(TICK);
    }
    a.set_value("tide", 0.0);
    a.tick(TICK);
    assert!(mouth(&mut a) > 0.95);
}

fn mascot() -> Arc<Character> {
    template("_mascot")
}

/// Whether it rests is what the player for a page goes by when it stops painting, so while it does nothing may change.
#[test]
fn a_drawn_thing_rests_until_it_is_touched() {
    // How many ticks it takes to rest, and that it then looks the same for a second.
    let settles = |actor: &mut Actor| {
        let mut looks = vec![];
        for tick in 0..600 {
            actor.tick(TICK);
            while actor.signal().is_some() {}
            let look = actor.look();
            looks.push((
                actor.rests(),
                format!("{:?} {:?}", look.pose.bones, look.stretch),
            ));
            if let [.., (true, was), (true, now)] = &looks[..] {
                assert_eq!(was, now, "{tick}");
            }
        }
        looks.iter().rposition(|l| !l.0).map_or(0, |last| last + 1)
    };
    let bar = bar();
    let mut value = Actor::new(&bar, Vec2::ZERO, 1);
    assert!(settles(&mut value) <= 1);
    for (number, wait) in [(0.7, 40..48), (0.7, 0..1), (0.7001, 3..6), (0.0, 40..48)] {
        assert!(value.set_value("fill", number));
        let taken = settles(&mut value);
        assert!(wait.contains(&taken), "{number} {taken}");
    }
    let mut switch = Actor::new(&template("_switch"), Vec2::ZERO, 1);
    assert!(settles(&mut switch) <= 1);
    assert!(switch.play("click") && !switch.rests());
    let taken = settles(&mut switch);
    assert!((40..50).contains(&taken), "{taken}");
    // A state is on its way for as long as its fade, and then only holds, also twice.
    for on in [true, false] {
        for wait in [24..30, 0..2] {
            assert!(switch.set("on", on));
            let taken = settles(&mut switch);
            assert!(wait.contains(&taken), "{on} {taken}");
        }
    }
    assert!(!switch.set("listening", true) && switch.rests());
    let orders: [fn(&mut Actor); 3] = [
        |a| a.hit_stop(0.2),
        |a| a.face_towards(-1.0),
        |a| a.reduced_motion = true,
    ];
    for order in orders {
        order(&mut switch);
        assert!(!switch.rests());
        assert!(settles(&mut switch) < 30);
    }

    // One that goes on never rests while it is on, and one that runs once does at its end.
    let one = |name: &str, calm: bool| {
        let mut thing = Actor::new(&still_states(), Vec2::ZERO, 1);
        thing.reduced_motion = calm;
        thing.tick(TICK);
        assert!(thing.set(name, true));
        settles(&mut thing)
    };
    assert_eq!(
        (one("turning", false), one("once", false) < 60),
        (600, true)
    );
    assert!(one("turning", true) < 5);

    // What moves by itself never rests, unless less motion is asked for. And no character of a game does.
    let mut loader = Actor::new(&template("_loader"), Vec2::ZERO, 1);
    assert_eq!(settles(&mut loader), 600);
    loader.reduced_motion = true;
    assert!(settles(&mut loader) < 5);
    assert_eq!(settles(&mut Actor::new(&kirana(), Vec2::ZERO, 1)), 600);
}

/// The pointer goes everywhere, at once and slowly. No joint is ever turned further than its file says, none stands still
/// in the middle or shakes, and afterwards everything is as it was.
#[test]
fn what_follows_keeps_its_limits_and_comes_to_rest() {
    let c = still_states();
    let knob = c.bone("knob").unwrap();
    let most = 12f64.to_radians();
    let mut thing = Actor::new(&c, Vec2::ZERO, 1);
    let angle = |thing: &mut Actor, to: Option<Vec2>, ticks: usize| {
        assert!(thing.look_at(to));
        let mut angles = vec![];
        for _ in 0..ticks {
            thing.tick(TICK);
            angles.push(thing.pose().bones[knob].angle);
        }
        angles
    };
    let ahead = angle(&mut thing, None, 3)[2];
    assert!(thing.rests());
    let mut chance = 7u32;
    for i in 0..400 {
        chance = chance.wrapping_mul(48_271) % 0x7fff_ffff;
        let to = Vec2::from_angle(f64::from(chance)) * f64::from(chance % 3000);
        let all = angle(&mut thing, Some(to), 1 + i % 40);
        assert!(all.iter().all(|a| a.abs() <= most + 1e-9), "{to:?} {all:?}");
    }
    // On its way it does not rest, or a page would stop painting it there.
    angle(&mut thing, None, 200);
    angle(&mut thing, Some(Vec2::new(5000.0, -20.0)), 5);
    assert!(!thing.rests());
    // Far to the right it arrives, without going past, and rests there.
    let all = angle(&mut thing, Some(Vec2::new(5000.0, -20.0)), 200);
    assert!((all[199] - most).abs() < 0.001 && thing.rests(), "{all:?}");
    // A hand that shakes around the very place it looks from moves nothing that could be seen.
    let from = c.heed.as_ref().unwrap().from;
    angle(&mut thing, Some(from), 200);
    for i in 0..60 {
        let to = from + Vec2::from_angle(f64::from(i) * 2.4) * 0.5;
        let now = angle(&mut thing, Some(to), 1)[0];
        assert!((now - ahead).abs() < 0.002, "{now}");
    }
    let back = angle(&mut thing, None, 200);
    assert_eq!(back[199], ahead);
    assert!(thing.rests());
    // What is no point is none, and does no harm.
    let nowhere = angle(&mut thing, Some(Vec2::new(f64::NAN, 0.0)), 3);
    assert_eq!(nowhere, [ahead; 3]);
}

/// The eyes are there first, then the head, and the body last.
#[test]
fn eyes_go_before_the_head_and_the_head_before_the_body() {
    let c = states("");
    let mut pip = Actor::new(&c, Vec2::ZERO, 1);
    let [head, body] = ["head", "body"].map(|b| c.bone(b).unwrap());
    let still = |pip: &mut Actor| {
        pip.tick(TICK);
        let pose = pip.pose();
        [pose.look.x, pose.bones[head].angle, pose.bones[body].angle]
    };
    let mut other = Actor::new(&c, Vec2::ZERO, 1);
    pip.look_at(Some(Vec2::new(4000.0, 0.0)));
    let most = [1.0, 7f64.to_radians(), 3f64.to_radians()];
    let mut half = [0; 3];
    for tick in 1..200 {
        let (now, without) = (still(&mut pip), still(&mut other));
        for i in 0..3 {
            if half[i] == 0 && now[i] - without[i] > most[i] / 2.0 {
                half[i] = tick;
            }
        }
    }
    assert!(
        0 < half[0] && half[0] + 3 < half[1] && half[1] + 2 < half[2],
        "{half:?}"
    );
}

/// It asks nothing of the world, so a game that moves everybody by what they ask leaves it where it is.
#[test]
fn a_mascot_stands_where_it_is_put() {
    let mut actor = Actor::new(&mascot(), Vec2::new(5.0, -80.0), 1);
    actor.go(1.0, true);
    actor.jump();
    for tick in 0..300 {
        if tick == 30 {
            assert!(actor.play("wave") && !actor.attack(false) && !actor.hurt(Vec2::ZERO));
            actor.defeat();
        }
        assert!(actor.tick(TICK).is_none());
        let pose = actor.pose();
        assert!(
            pose.bones
                .iter()
                .all(|b| b.angle.is_finite() && b.at.is_finite())
        );
        let state = if (30..138).contains(&tick) {
            "wave"
        } else {
            "idle"
        };
        assert_eq!(actor.state(), state, "{tick}");
    }
    assert_eq!(actor.place().at, Vec2::new(5.0, -80.0));
    let heard: Vec<Signal> = std::iter::from_fn(|| actor.signal()).collect();
    assert_eq!(heard, [Signal::ClipCompleted(1), Signal::ClipFinished(1)]);
    assert!(actor.can_act() && !actor.is_down() && actor.puffs().is_empty());
}

/// A tick on a floor at height 0.
fn on_floor(actor: &mut Actor) {
    let before = actor.place();
    let Some(speed) = actor.tick(TICK) else {
        return;
    };
    let at = before.at + speed * TICK;
    let floor = at.y >= 0.0;
    actor.arrive(Place {
        at: Vec2::new(at.x, at.y.min(0.0)),
        speed: Vec2::new(speed.x, if floor { 0.0 } else { speed.y }),
        floor,
    });
}

/// Where every puff is after a jump and a run, and how many there were at most.
fn puffs(seed: u32, calm: bool) -> (Vec<String>, usize) {
    let mut actor = Actor::new(&kirana(), Vec2::ZERO, seed);
    actor.reduced_motion = calm;
    let (mut all, mut most) = (vec![], 0);
    for tick in 0..150 {
        match tick {
            10 => actor.jump(),
            90 => actor.go(1.0, true),
            _ => {}
        }
        on_floor(&mut actor);
        most = most.max(actor.puffs().len());
        all.extend(
            actor
                .puffs()
                .iter()
                .map(|p| format!("{:?} {}", p.at, p.scale)),
        );
    }
    (all, most)
}

#[test]
fn a_seed_decides_where_dust_flies() {
    let mut chance = bonekit_play::Chance(1);
    let first = [chance.roll(), chance.roll(), chance.roll()];
    assert_eq!(
        first,
        [0.6270739405881613, 0.002735721180215478, 0.5274470399599522]
    );
    let (dust, most) = puffs(7, false);
    assert!(most >= 6);
    assert!(dust == puffs(7, false).0);
    assert!(dust != puffs(8, false).0);
    assert_eq!(puffs(7, true).1, 0);
}

#[test]
fn signals_wait_until_a_game_asks() {
    let mut actor = Actor::new(&kirana(), Vec2::ZERO, 1);
    on_floor(&mut actor);
    on_floor(&mut actor);
    assert!(actor.attack(false));
    for _ in 0..60 {
        on_floor(&mut actor);
        actor.pose();
    }
    let heard: Vec<Signal> = std::iter::from_fn(|| actor.signal()).collect();
    let all = [
        Signal::AttackStarted,
        Signal::HitStarted,
        Signal::HitEnded,
        Signal::AttackFinished,
    ];
    assert_eq!(heard, all);
    assert_eq!(actor.state(), "idle");
}

/// What the world draws of a character in the air: its shadow stays below, smaller and fainter.
#[test]
fn the_shadow_stays_on_the_ground() {
    let mut actor = Actor::new(&kirana(), Vec2::ZERO, 1);
    for tick in 0..40 {
        if tick == 5 {
            actor.jump();
        }
        on_floor(&mut actor);
    }
    let height = -actor.place().at.y;
    assert!(height > 100.0);
    let frame = actor.frame();
    let (shadow, rest) = frame.batches.split_first().unwrap();
    assert!(shadow.alpha < 0.8 && rest.iter().all(|b| b.alpha == 1.0));
    let points = &frame.vertices[frame.indices[0] as usize];
    let below = f64::from(points.at[1]) * actor.stretch().y;
    assert!((below - height).abs() < 20.0, "{below} {height}");
}

/// It once counted as an attack by its name alone, which `play` and `attack` then refused to cut.
#[test]
fn an_own_clip_that_is_called_like_an_attack_is_none() {
    let text =
        |file| std::fs::read_to_string(root().join("characters/_template").join(file)).unwrap();
    let data = text("character.toml") + "\n[clip.attack_big]\nhead = [[0.0, 0.0], [1.0, 9.0]]\n";
    let built = bonekit_core::compile_text("big", &data, &text("drawing.svg"));
    let c = Arc::new(Character::read(&built.ok().unwrap().bytes).unwrap());
    let mut a = Actor::new(&c, Vec2::ZERO, 1);
    on_floor(&mut a);
    assert!(a.play("attack_big"));
    on_floor(&mut a);
    assert_eq!((a.state(), a.strike()), ("attack_big", 0));
    assert!(
        a.play("attack_big"),
        "a clip of its own gives way to the next"
    );
    assert!(a.attack(false), "and to an attack");
    on_floor(&mut a);
    assert_eq!((a.state(), a.strike()), ("attack", 1));
}

/// What fades with others is one picture, and what fades inside that one does it shape by shape. The shadow lies under
/// all of it by itself, and a part of one shape needs no picture.
#[test]
fn the_outermost_that_fades_is_painted_as_one_picture() {
    let c = fades("_fades");
    let slot = |name: &str| {
        let mut fades = c
            .channels
            .iter()
            .filter(|x| matches!(x.slot, Slot::Fade(_)));
        fades
            .position(|x| x.name == format!("{name}.opacity"))
            .unwrap()
    };
    let pieces = |seen: &[(&str, f64)]| {
        let mut pose = c.drawn();
        for (name, much) in seen {
            pose.seen[slot(name)] = *much;
        }
        c.pieces(&pose, (Affine::IDENTITY, 0.8), &[])
    };
    let whole = pieces(&[]);
    assert!(
        whole
            .iter()
            .skip(1)
            .all(|p| p.group.is_none() && p.alpha == 1.0)
    );

    let half = pieces(&[("root", 0.5)]);
    assert_eq!(half.len(), whole.len());
    assert_eq!(
        (half[0].shape, half[0].alpha, half[0].group),
        (Shape::Shadow, 0.4, None)
    );
    let one = half[1].group;
    assert!(one.is_some_and(|g| g.alpha == 0.5));
    assert!(half[1..].iter().all(|p| p.group == one && p.alpha == 1.0));

    let nested = pieces(&[("root", 0.5), ("left", 0.25)]);
    let eye = |p: &&Piece| p.alpha == 0.25 && matches!(p.layer, Layer::Inside(0));
    assert_eq!(nested.iter().filter(eye).count(), 6);
    assert!(nested[1..].iter().all(|p| p.group == one));

    // Alone it is an eye as one picture, and the rest stands as it is.
    let eye = pieces(&[("left", 0.25)]);
    let (inside, rest): (Vec<&Piece>, Vec<&Piece>) = eye.iter().partition(|p| p.group.is_some());
    assert!(inside.len() == 8 && rest.iter().skip(1).all(|p| p.alpha == 1.0));

    let nose = pieces(&[("smile", 0.25)]);
    assert!(nose.iter().all(|p| p.group.is_none()));
    assert_eq!(nose.iter().filter(|p| p.alpha == 0.25).count(), 1);

    assert_eq!(pieces(&[("root", 0.0)]).len(), 0);
    assert_eq!(pieces(&[("root", 0.999)]).len(), whole.len());
    assert!(pieces(&[("head", 0.0)]).len() < whole.len() - 10);
}
