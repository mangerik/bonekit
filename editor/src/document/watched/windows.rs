//! Several windows with the same character, each of an editor of its own, and an agent at work in one of them.

use std::collections::BTreeMap;
use std::path::PathBuf;

use eframe::egui::Context;

use super::Document;
use crate::document::{FILES, left_over};

const DATA: &str =
    "[bones]\narm = [\"body\", [1, 20]]\nhead = [\"body\", [10, 1]]\n\n[walk]\nlength = 1\n";
const DRAWING: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 90 90\"><path id=\"a\" d=\"M1 1h9v9z\"/><path id=\"b\" d=\"M1 2h9v9z\"/></svg>";
/// What can be changed: what stands before its value and after it, its file, and how a question calls it.
const PLACES: [(&str, &str, usize, &str); 6] = [
    ("arm = [\"body\", [", ",", 0, "the joint arm"),
    ("head = [\"body\", [10, ", "]", 0, "the joint head"),
    ("[walk]\nlength = ", "\n", 0, "[walk] length"),
    ("[1, ", "]", 0, "nod"),
    ("id=\"a\" d=\"M", " ", 1, "a"),
    ("id=\"b\" d=\"M", " ", 1, "b"),
];
const NOD: &str = "\n[clip.nod]\nlength = 1\nhead = [[0, 0], [1, 0]]\n";

fn set(files: &mut [String; 2], place: usize, value: usize) {
    let (from, to, i, _) = PLACES[place];
    let text = &mut files[i];
    if place == 3 && !text.contains(NOD.lines().nth(1).unwrap()) {
        *text += NOD;
    }
    let from = match place {
        3 => {
            text.find("[clip.nod]").unwrap()
                + text[text.find("[clip.nod]").unwrap()..].find(from).unwrap()
                + from.len()
        }
        _ => text.find(from).unwrap() + from.len(),
    };
    let to = from + text[from..].find(to).unwrap();
    text.replace_range(from..to, &value.to_string());
}

fn has(files: &[String; 2], place: usize, value: usize) -> bool {
    let (from, to, i, _) = PLACES[place];
    files[i].contains(&format!("{from}{value}{to}"))
}

/// Whether a question with this name is about it. A clip is named as a whole or by what has changed in it.
fn is_named(place: usize, name: &str) -> bool {
    name == PLACES[place].3 || place == 3 && name.starts_with("[nod]")
}

struct World {
    folder: PathBuf,
    ctx: Context,
    all: Vec<Document>,
}

impl World {
    fn open(name: &str, windows: usize) -> World {
        let name = format!("bonekit-windows-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = crate::own::remove(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        for (name, text) in FILES.iter().zip([DATA, DRAWING]) {
            std::fs::write(folder.join(name), text).unwrap();
        }
        let ctx = Context::default();
        let all = (0..windows).map(|_| Document::open(&folder, &ctx));
        World {
            all: all.collect(),
            folder,
            ctx,
        }
    }

    fn disk(&self) -> [String; 2] {
        FILES.map(|f| std::fs::read_to_string(self.folder.join(f)).unwrap_or_default())
    }

    fn shown(&self, at: usize) -> [String; 2] {
        [self.all[at].text.clone(), self.all[at].drawing.clone()]
    }

    /// The person changes this by hand.
    fn edits(&mut self, at: usize, place: usize, value: usize) {
        let mut files = self.shown(at);
        set(&mut files, place, value);
        let [text, drawing] = files;
        self.all[at].edit(text);
        self.all[at].end_gesture();
        self.all[at].draw(drawing);
        self.all[at].end_gesture();
    }

    fn writes(&self, files: &[String; 2]) {
        for (name, text) in FILES.iter().zip(files) {
            std::fs::write(self.folder.join(name), text).unwrap();
        }
    }

    /// Some time passes in every window.
    fn passes(&mut self) {
        for _ in 0..3 {
            for document in &mut self.all {
                document.look_now();
                document.refresh(&self.ctx);
            }
        }
    }

    fn gone(self) {
        drop(self.all);
        crate::own::remove(&self.folder).unwrap();
    }
}

fn start() -> [String; 2] {
    [DATA.into(), DRAWING.into()]
}

#[test]
fn a_save_in_another_window_waits_for_the_agent() {
    for lent in [false, true] {
        let mut world = World::open("waits", 2);
        match lent {
            true => world.all[0].lend(vec!["a".into()]),
            false => world.all[0].watch(),
        }
        world.edits(1, 1, 77);
        world.edits(1, 5, 78);
        world.all[1].save();
        world.passes();
        assert_eq!(world.disk(), start(), "the agent may have read it");
        assert!(world.all[1].why_it_waits().is_some());
        // An older copy with something else in it.
        let mut theirs = start();
        set(&mut theirs, 4, 99);
        world.writes(&theirs);
        world.passes();
        match lent {
            true => assert!(world.all[0].take_answer().unwrap().refused.is_none()),
            false => _ = world.all[0].watch_ends(),
        }
        world.passes();
        let disk = world.disk();
        assert!(has(&disk, 1, 77) && has(&disk, 5, 78) && has(&disk, 4, 99));
        for (at, document) in world.all.iter().enumerate() {
            assert!(!document.unsaved() && document.clash.is_none());
            assert!(document.why_it_waits().is_none());
            assert_eq!(world.shown(at), disk);
        }
        world.gone();
    }
}

/// The window with the agent is gone without a word.
#[test]
fn a_save_does_not_wait_for_a_window_that_has_crashed() {
    let mut world = World::open("crashed", 2);
    world.all[0].watch();
    world.edits(1, 1, 77);
    world.all[1].save();
    assert_eq!(world.disk(), start());
    drop(world.all.remove(0));
    world.passes();
    assert!(has(&world.disk(), 1, 77));
    world.gone();
}

/// Until the person has answered, a save would lie under the answer. A card that only stands there holds nobody.
#[test]
fn a_save_waits_for_the_answer_too() {
    let mut world = World::open("answer", 2);
    world.all[0].watch();
    world.edits(0, 2, 88);
    world.all[0].save();
    let mut theirs = start();
    set(&mut theirs, 2, 99);
    world.writes(&theirs);
    world.edits(1, 1, 77);
    world.all[1].save();
    world.all[0].watch_ends();
    world.passes();
    assert_eq!(
        world.all[0].clash.as_ref().unwrap().about(),
        "[walk] length"
    );
    assert!(world.all[1].why_it_waits().is_some());
    world.all[0].settle_clash(true);
    world.passes();
    let disk = world.disk();
    assert!(has(&disk, 1, 77) && has(&disk, 2, 88));
    assert_eq!(world.shown(0), disk);
    assert_eq!(world.shown(1), disk);
    // And from now on at once.
    world.edits(1, 1, 76);
    world.all[1].save();
    assert!(has(&world.disk(), 1, 76));
    world.gone();
}

/// The second window is closed while it waits, or its editor crashes, and the agent goes on.
#[test]
fn what_waits_is_there_at_the_next_start_with_the_work_of_the_agent() {
    for (crash, same) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut world = World::open("next-start", 2);
        world.all[0].watch();
        world.edits(1, 1, 77);
        world.edits(1, 5, 78);
        world.all[1].save();
        assert!(world.all[1].is_kept());
        let mut second = world.all.pop().unwrap();
        if !crash {
            second.keep_changes();
        }
        drop(second);
        let mut theirs = start();
        set(&mut theirs, 2, 99);
        set(&mut theirs, 4, 98);
        if same {
            set(&mut theirs, 1, 97);
        }
        world.writes(&theirs);
        world.all[0].watch_ends();
        world.passes();
        world.all.push(Document::open(&world.folder, &world.ctx));
        // The first window is still open, so this one is the second again.
        assert!(world.all[1].unsaved());
        let asks = world.all[1].clash.as_ref().map(|c| c.about());
        assert_eq!(asks, same.then(|| "the joint head".to_string()));
        world.all[1].settle_clash(true);
        world.all[1].save();
        world.passes();
        let disk = world.disk();
        for (place, value) in [(1, 77), (5, 78), (2, 99), (4, 98)] {
            assert!(has(&disk, place, value), "{place} {disk:?}");
        }
        drop(world.all.pop());
        let left = left_over(1).map(|name| world.folder.join(name).exists());
        assert_eq!(left, [false; 2]);
        world.gone();
    }
}

#[test]
fn nothing_is_taken_back_while_an_agent_works_elsewhere() {
    let mut world = World::open("back", 2);
    world.all[0].watch();
    let mut files = start();
    set(&mut files, 1, 77);
    assert!(world.all[1].restore(&files).is_err());
    assert_eq!(world.disk(), start());
    world.all[0].watch_ends();
    world.passes();
    world.all[1].restore(&files).unwrap();
    assert_eq!(world.disk(), files);
    world.gone();
}

/// Several things are saved at once, and the agent changes one of them in its older copy. Whatever is answered, the
/// others stay.
#[test]
fn a_question_is_only_about_what_it_names() {
    for mine in [false, true] {
        for (named, other, more) in [(2, 1, 0), (4, 5, 4)] {
            let mut world = World::open("named", 1);
            world.all[0].watch();
            world.edits(0, named, 77);
            world.edits(0, other, 78);
            world.all[0].save();
            // Not saved yet when the question comes.
            world.edits(0, 3, 79);
            let mut theirs = start();
            set(&mut theirs, named, 99);
            set(&mut theirs, if more == named { 0 } else { more }, 98);
            world.writes(&theirs);
            world.passes();
            assert_eq!(
                world.all[0].clash.as_ref().unwrap().about(),
                PLACES[named].3
            );
            world.all[0].settle_clash(mine);
            world.all[0].watch_ends();
            world.all[0].save();
            let disk = world.disk();
            let kept = if mine { 77 } else { 99 };
            assert!(has(&disk, named, kept), "{disk:?}");
            assert!(
                has(&disk, other, 78) && has(&disk, 3, 79) && has(&disk, 0, 98),
                "{disk:?}"
            );
            assert_eq!(world.shown(0), disk);
            world.gone();
        }
    }
}

/// Changes that are not saved yet and a file that another program has written are joined in the same way.
#[test]
fn what_is_not_saved_is_joined_with_what_comes() {
    for answer in [None, Some(true), Some(false)] {
        let mut world = World::open("unsaved", 1);
        world.edits(0, 1, 77);
        world.edits(0, 2, 88);
        let mut theirs = start();
        set(&mut theirs, 0, 99);
        if answer.is_some() {
            set(&mut theirs, 2, 98);
        }
        world.writes(&theirs);
        world.passes();
        let asks = world.all[0].clash.as_ref().map(|c| c.about());
        assert_eq!(asks, answer.map(|_| "[walk] length".to_string()));
        world.all[0].settle_clash(answer.unwrap_or_default());
        assert_eq!(world.disk(), theirs, "nobody has saved yet");
        world.all[0].save();
        let disk = world.disk();
        let length = if answer == Some(false) { 98 } else { 88 };
        assert!(has(&disk, 0, 99) && has(&disk, 1, 77) && has(&disk, 2, length));
        world.gone();
    }
}

/// Whoever keeps theirs keeps the whole file, and not only what was changed in it.
#[test]
fn an_emptied_file_is_asked_about_as_a_whole() {
    let mut world = World::open("emptied", 1);
    world.edits(0, 1, 77);
    std::fs::write(world.folder.join(FILES[0]), "").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2100));
    world.passes();
    assert!(world.all[0].clash.is_some());
    world.all[0].settle_clash(true);
    world.all[0].save();
    let disk = world.disk();
    assert_eq!(disk[0], DATA.replace("[10, 1]", "[10, 77]"));
    world.gone();
}

/// The agent leaves a drawing that cannot be read for a moment. What it mends and adds then does not go under a save that
/// waited, or under a change that was not saved.
#[test]
fn a_drawing_that_was_broken_for_a_moment_is_joined() {
    for windows in [1, 2] {
        let mut world = World::open("broken", windows);
        let at = windows - 1;
        if windows == 2 {
            world.all[0].watch();
        }
        world.edits(at, 4, 77);
        if windows == 2 {
            world.all[at].save();
        }
        world.writes(&[DATA.into(), "<svg><g".into()]);
        world.passes();
        let mut theirs = start();
        set(&mut theirs, 5, 99);
        world.writes(&theirs);
        world.passes();
        if windows == 2 {
            world.all[0].watch_ends();
        } else {
            world.all[at].save();
        }
        world.passes();
        let disk = world.disk();
        assert!(has(&disk, 4, 77) && has(&disk, 5, 99), "{disk:?}");
        world.gone();
    }
}

/// The agent ends with such a drawing. Only the person writes over it.
#[test]
fn a_save_that_waited_does_not_go_over_a_broken_drawing() {
    let mut world = World::open("broken-end", 2);
    world.all[0].watch();
    world.edits(1, 4, 77);
    world.all[1].save();
    let broken = [DATA.to_string(), "<svg><g".into()];
    world.writes(&broken);
    world.passes();
    world.all[0].watch_ends();
    world.passes();
    assert_eq!(world.disk(), broken);
    let why = world.all[1].why_it_waits().unwrap();
    assert!(why.contains("cannot be read"), "{why}");
    world.all[1].save();
    assert!(has(&world.disk(), 4, 77) && !world.all[1].unsaved());
    world.gone();
}

/// Both windows have changed the same shape, and the second one says that its own stayed, whatever else has come.
#[test]
fn whose_shape_stayed_is_said() {
    for both in [false, true] {
        let mut world = World::open("said", 2);
        world.all[0].watch();
        world.edits(1, 4, 77);
        world.all[1].save();
        world.edits(0, 4, 66);
        if both {
            world.edits(0, 2, 88);
        }
        world.all[0].save();
        world.all[0].watch_ends();
        world.passes();
        let says = world.all[1].notice.clone().unwrap_or_default();
        assert!(says.contains("yours stayed"), "{both}: {says}");
        assert!(has(&world.disk(), 4, 77) && has(&world.disk(), 2, if both { 88 } else { 1 }));
        world.gone();
    }
}

/// A file was emptied just now, and its new text has not come. Until then the other one may be an older copy here.
#[test]
fn a_save_that_waited_waits_for_a_file_that_is_being_filled() {
    let mut world = World::open("filled", 2);
    world.all[0].watch();
    world.edits(1, 1, 77);
    world.all[1].save();
    let mut theirs = start();
    set(&mut theirs, 2, 99);
    world.writes(&[theirs[0].clone(), String::new()]);
    world.all[0].at_work = None;
    world.all[1].refresh(&world.ctx);
    assert_eq!(world.disk(), [theirs[0].clone(), String::new()]);
    world.writes(&theirs);
    world.all[1].look_now();
    world.all[1].refresh(&world.ctx);
    let disk = world.disk();
    assert!(has(&disk, 1, 77) && has(&disk, 2, 99), "{disk:?}");
    assert_eq!(disk[1], DRAWING);
    world.gone();
}

/// The work of the agent is taken back while the second window asks about it.
#[test]
fn a_question_goes_when_the_file_is_as_before() {
    let mut world = World::open("as-before", 2);
    world.all[0].watch();
    world.edits(1, 2, 77);
    let mut theirs = start();
    set(&mut theirs, 2, 99);
    world.writes(&theirs);
    world.passes();
    let before = world.all[0].watch_ends().before.unwrap();
    world.passes();
    assert!(world.all[1].clash.is_some());
    world.all[0].restore(&before).unwrap();
    world.passes();
    assert!(world.all[1].clash.is_none() && world.all[1].unsaved());
    assert!(has(&world.shown(1), 2, 77));
    world.gone();
}

/// Random steps of a person with three windows and of an agent that often writes an older copy. What was changed is in the
/// window, what was saved is on the disk, and what the agent has made is there too, or a question names it.
#[test]
fn nothing_goes_without_a_word() {
    let seconds = std::env::var("BONEKIT_TRIES")
        .ok()
        .and_then(|s| s.parse().ok());
    // The last file of an agent is seen only when it has ended, while a question stands.
    for seed in [3646, 6441, 8317, 9055] {
        play(seed);
    }
    let begun = std::time::Instant::now();
    let mut seed = 0;
    while match seconds {
        Some(s) => begun.elapsed().as_secs() < s,
        None => seed < 60,
    } {
        seed += 1;
        play(seed);
    }
}

fn play(seed: u64) {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut next = |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % n
    };
    let mut world = World::open("random", 3);
    // What is in a window and not saved, what was saved, and what the agent has made.
    let mut held = vec![BTreeMap::<usize, usize>::new(); 3];
    let mut saved = BTreeMap::<usize, usize>::new();
    let mut made = BTreeMap::<usize, usize>::new();
    let (mut agent, mut works, mut lent) = (start(), None::<usize>, false);
    let mut steps = vec![];
    let length = 12 + next(25);
    for n in 0..length + 12 {
        let (at, place, value, mine) = (next(3), next(6), 100 + n, next(2) == 0);
        // In the end the agent is done and everything is answered.
        let what = if n < length { next(24) } else { 20 + n % 3 };
        let asked = world.all[at].clash.is_some();
        steps.push((what, at, place, mine));
        match what {
            0..6 if !asked && !(lent && works == Some(at) && place == 4) => {
                world.edits(at, place, value);
                held[at].insert(place, value);
            }
            6..10 => world.all[at].save(),
            10 | 11 => agent = world.disk(),
            12..16 if works.is_some() && (!lent || place == 4) => {
                set(&mut agent, place, value);
                let i = PLACES[place].2;
                std::fs::write(world.folder.join(FILES[i]), &agent[i]).unwrap();
                made.insert(place, value);
            }
            16..20 if works.is_none() && !asked => {
                world.all[at].save();
                if !world.all[at].unsaved() && world.all[at].clash.is_none() {
                    held[at].clear();
                    // The agent may change all that is there.
                    (saved, made) = Default::default();
                    lent = what == 18;
                    match lent {
                        true => world.all[at].lend(vec!["a".into()]),
                        false => world.all[at].watch(),
                    }
                    (works, agent) = (Some(at), world.disk());
                }
            }
            20 if n >= length || mine => {
                let Some(at) = works.take() else { continue };
                if lent {
                    let answer = world.all[at].take_answer().unwrap();
                    if answer.refused.is_some() || !answer.kept.is_empty() {
                        made.clear();
                    }
                } else {
                    world.all[at].watch_ends();
                }
                lent = false;
            }
            21 | 22 => {
                for at in 0..3 {
                    let Some(clash) = &world.all[at].clash else {
                        continue;
                    };
                    let names = clash.files.iter().flatten().flat_map(|s| &s.names);
                    let names: Vec<String> = names.cloned().collect();
                    for i in 0..PLACES.len() {
                        if names.iter().any(|n| is_named(i, n)) {
                            if mine {
                                made.remove(&i);
                            } else {
                                held[at].remove(&i);
                            }
                            saved.remove(&i);
                        }
                    }
                    world.all[at].settle_clash(mine);
                }
            }
            _ => {}
        }
        if what % 3 == 0 || n >= length {
            world.passes();
        }
        for at in 0..3 {
            let shown = world.shown(at);
            let clash = world.all[at].clash.as_ref();
            let asks = |place: usize| {
                let all = clash.iter().flat_map(|c| c.files.iter().flatten());
                all.flat_map(|s| &s.names).any(|n| is_named(place, n))
            };
            for (place, value) in &held[at] {
                // The same shape in two windows: that of the later save stays, and its window says so.
                let later = |h: &BTreeMap<usize, usize>| {
                    h.get(place)
                        .is_some_and(|v| v != value && has(&shown, *place, *v))
                };
                let over = *place > 3 && held.iter().chain([&saved]).any(later);
                let there = has(&shown, *place, *value) || asks(*place) || over;
                assert!(
                    there,
                    "seed {seed}: {value} went from window {at}, {steps:?}\n{shown:?}\n{:?}",
                    world.disk()
                );
            }
            if !world.all[at].unsaved() && clash.is_none() && (!lent || works != Some(at)) {
                for (place, value) in std::mem::take(&mut held[at]) {
                    if has(&shown, place, value) {
                        made.remove(&place);
                        saved.insert(place, value);
                    }
                }
            }
        }
        if what % 3 != 0 && n < length || lent {
            continue;
        }
        let disk = world.disk();
        for (place, value) in saved.iter().chain(&made) {
            let clashes = world.all.iter().filter_map(|d| d.clash.as_ref());
            // Or what the person has made of it since.
            let newer = held.iter().filter_map(|h| h.get(place));
            let own: Vec<usize> = newer.chain([value]).copied().collect();
            // Until it is answered the disk may not have it, but both versions do.
            let asked = clashes.flat_map(|c| c.files.iter().flatten()).any(|sides| {
                let both = [&sides.mine, &sides.theirs].map(|t| [t.clone(), t.clone()]);
                sides.names.iter().any(|n| is_named(*place, n))
                    || both
                        .iter()
                        .all(|files| own.iter().any(|v| has(files, *place, *v)))
            });
            let over = saved.get(place).is_some_and(|v| v != value);
            assert!(
                has(&disk, *place, *value) || asked || over,
                "seed {seed}: {value} went from the disk, {steps:?}\n{disk:?}"
            );
        }
    }
    world.passes();
    let disk = world.disk();
    for at in 0..3 {
        let document = &world.all[at];
        assert!(
            document.why_it_waits().is_none() && document.clash.is_none(),
            "seed {seed}"
        );
        assert!(document.unsaved() || world.shown(at) == disk, "seed {seed}");
    }
    world.gone();
}
