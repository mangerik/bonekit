//! Whether what was joined still holds together. Each entry may be that of one side and the whole still be wrong: a clip
//! that the person has made shorter and the agent has given a key at its old end, or a joint that one side has taken out
//! and the other one moves.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use bonekit_core::Scene;

use super::watched::{Said, said, with_own};

/// character.toml and drawing.svg.
pub(super) type Files = [String; 2];

/// How long the window may look for what does not go together. What was not tried by then is in question too.
const LONGEST: Duration = Duration::from_secs(1);

/// One change, by where it is. A clip is one as a whole, because its keys and its length belong together.
#[derive(Clone)]
enum Change {
    Data(String, Option<String>),
    Drawing,
}

/// What is wrong with these files, without the lines, which move.
fn faults([data, drawing]: &Files) -> BTreeSet<String> {
    if data.is_empty() {
        let read = Scene::read(drawing, None);
        return read.err().map(|e| e.to_string()).into_iter().collect();
    }
    let built = bonekit_core::compile_text("joined", data, drawing);
    let all = built.err().into_iter().flatten();
    all.map(|p| format!("{}: {}", p.file, p.text)).collect()
}

/// Whether `joined` has no fault that is not in one of these already.
pub(super) fn holds(joined: &Files, sides: [&Files; 2]) -> bool {
    new_fault(&[joined], sides).is_none()
}

/// What is wrong with the sides, if something else is wrong with one of these.
fn new_fault(joined: &[&Files], sides: [&Files; 2]) -> Option<BTreeSet<String>> {
    let others = joined.iter().filter(|j| !sides.contains(j));
    let found: BTreeSet<String> = others.flat_map(|j| faults(j)).collect();
    if found.is_empty() {
        return None;
    }
    let known: BTreeSet<String> = sides.into_iter().flat_map(faults).collect();
    (!found.is_subset(&known)).then_some(known)
}

/// `joined` is what both sides become together: with that of the person where both have changed the same, and with that
/// of the other side there. If one of these has a fault that neither side has, this gives two versions without it. Each
/// has as much of the other side as goes with its own.
pub(super) fn apart(mine: &Files, theirs: &Files, joined: [&Files; 2]) -> Option<[Files; 2]> {
    let same = joined[0] == joined[1];
    let known = new_fault(&joined[usize::from(same)..], [mine, theirs])?;
    let until = Instant::now() + LONGEST;
    let grown = |from: &Files, to: &Files| {
        let mut files = from.clone();
        // What has something of each side is most often what does not hold, so the rest goes in without it.
        let mixed = |c: &Change| [mine, theirs].iter().all(|side| !c.is_same(side, to));
        let (mut left, alone): (Vec<_>, Vec<_>) = changes(from, to).into_iter().partition(mixed);
        left.extend(add(&mut files, to, alone, &known, until));
        // One may need another one that comes later, such as a joint that goes after the clip that moved it.
        loop {
            let count = left.len();
            left = add(&mut files, to, left, &known, until);
            if left.is_empty() || left.len() == count {
                return files;
            }
        }
    };
    Some([grown(mine, joined[0]), grown(theirs, joined[1])])
}

/// Puts as many of these changes into `files` as go together, and gives the others.
fn add(
    files: &mut Files,
    to: &Files,
    all: Vec<Change>,
    known: &BTreeSet<String>,
    until: Instant,
) -> Vec<Change> {
    if all.is_empty() || Instant::now() > until {
        return all;
    }
    let new = all
        .iter()
        .try_fold(files.clone(), |files, change| change.into(files, to));
    if let Some(new) = new.filter(|new| faults(new).is_subset(known)) {
        *files = new;
        return vec![];
    }
    if all.len() == 1 {
        return all;
    }
    let (one, other) = all.split_at(all.len() / 2);
    let mut left = add(files, to, one.to_vec(), known, until);
    left.extend(add(files, to, other.to_vec(), known, until));
    left
}

impl Change {
    /// Whether both say the same about this.
    fn is_same(&self, one: &Files, other: &Files) -> bool {
        let Change::Data(section, name) = self else {
            return one[1] == other[1];
        };
        let [a, b] = [one, other].map(|files| {
            let section = said(&files[0])?.remove(section)?;
            Some(match name {
                Some(name) => (section.get(name).cloned(), None),
                None => (None, Some(section)),
            })
        });
        // An entry that is not there, and one whose section is not there.
        a.unwrap_or_default() == b.unwrap_or_default()
    }

    /// `files` with this as `to` has it, or None if its lines do not become what they should.
    fn into(&self, mut files: Files, to: &Files) -> Option<Files> {
        match self {
            Change::Drawing => files[1].clone_from(&to[1]),
            Change::Data(section, name) => {
                files[0] = with_own(&files[0], &to[0], section, name.as_deref())?;
            }
        }
        self.is_same(&files, to).then_some(files)
    }
}

fn is_clip(section: &str, all: [&Said; 2]) -> bool {
    let has = |s: &Said| s.get(section).is_some_and(|s| s.contains_key("length"));
    section.starts_with("clip.") || all.into_iter().any(has)
}

fn changes(from: &Files, to: &Files) -> Vec<Change> {
    let [old, new] = [from, to].map(|f| said(&f[0]).unwrap_or_default());
    let mut out = vec![];
    for section in old.keys().chain(new.keys()).collect::<BTreeSet<_>>() {
        match (old.get(section), new.get(section)) {
            (a, b) if a == b => {}
            (Some(a), Some(b)) if !is_clip(section, [&old, &new]) => {
                let names: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
                let names = names.into_iter().filter(|n| a.get(*n) != b.get(*n));
                out.extend(names.map(|n| Change::Data(section.clone(), Some(n.clone()))));
            }
            _ => out.push(Change::Data(section.clone(), None)),
        }
    }
    if from[1] != to[1] {
        out.push(Change::Drawing);
    }
    out
}

/// How a person reads what differs between two versions of character.toml: a clip by its name alone.
pub(super) fn names(
    one: &str,
    other: &str,
    shown: impl Fn(&str, Option<&str>) -> String,
) -> Vec<String> {
    let all = changes(&[one.into(), String::new()], &[other.into(), String::new()]);
    let all = all.iter().filter_map(|c| match c {
        Change::Data(section, name) => Some(shown(section, name.as_deref())),
        Change::Drawing => None,
    });
    all.collect()
}

#[cfg(test)]
mod tests {
    use eframe::egui::Context;

    use super::*;
    use crate::document::{Document, FILES};

    const DATA: &str = r#"[character]
kind = "ui"
box = [0, 0, 90, 90]

[bones]
base = ["root", [45, 80]]
tip = ["base", [45, 20]]
spare = ["base", [60, 50]]

[parts]
a = { on = "base" }
b = { on = "tip" }

[clip.point]
length = 1.9
tip = [[0, 0], [0.95, 9], [1.9, 0]]

[clip.wave]
length = 1
base = [[0, 0], [0.5, 5], [1, 0]]
"#;
    const DRAWING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 90 90"><path id="a" d="M1 1h9v9z" fill="red"/><path id="b" d="M1 22h9v9z" fill="red"/><path id="c" d="M41 22h9v9z" fill="red"/></svg>"#;
    const QUICK: [(&str, &str); 2] = [
        ("length = 1.9", "length = 1.41"),
        ("[0.95, 9], [1.9, 0]", "[0.7, 9], [1.41, 0]"),
    ];
    const LAYER: (&str, &str) = (
        "length = 1.9\n",
        "length = 1.9\n\"base.scale\" = [[0, [1, 1]], [0.95, [1.1, 0.9]], [1.9, [1, 1]]]\n",
    );

    fn start() -> Files {
        [DATA.into(), DRAWING.into()]
    }

    /// These files with each of these words in place of others.
    fn but(files: &Files, all: &[(&str, &str)]) -> Files {
        let mut files = files.clone();
        for (from, to) in all {
            assert!(files.iter().any(|f| f.contains(from)), "{from}");
            files = files.map(|f| f.replacen(from, to, 1));
        }
        files
    }

    /// What the person has done, what the agent writes, and what the question names.
    fn cases() -> Vec<(Files, Files, &'static str)> {
        let spare = "spare = [\"base\", [60, 50]]\n";
        let uses = (
            "[clip.wave]\n",
            "[clip.nod]\nlength = 1\nspare = [[0, 0], [0.5, 5], [1, 0]]\n\n[clip.wave]\n",
        );
        let shape = "<path id=\"c\" d=\"M41 22h9v9z\" fill=\"red\"/>";
        let part = (
            "b = { on = \"tip\" }\n",
            "b = { on = \"tip\" }\nc = { on = \"tip\" }\n",
        );
        // Each changes something more, which stays whatever the answer is.
        let more = ("[0.5, 5], [1, 0]", "[0.5, 7], [1, 0]");
        let other = ("M1 1h9", "M3 1h9");
        vec![
            (
                but(&start(), &[QUICK[0], QUICK[1], more]),
                but(&start(), &[LAYER, other]),
                "point",
            ),
            (
                but(&start(), &[LAYER, other]),
                but(&start(), &[QUICK[0], QUICK[1], more]),
                "point",
            ),
            (
                but(&start(), &[(spare, ""), other]),
                but(&start(), &[uses, ("[45, 20]", "[45, 25]")]),
                "the joint spare and nod",
            ),
            (
                but(&start(), &[uses, other]),
                but(&start(), &[(spare, ""), ("[45, 20]", "[45, 25]")]),
                "the joint spare and nod",
            ),
            (
                but(&start(), &[(shape, ""), more]),
                but(&start(), &[part, other]),
                "[parts] c, c",
            ),
            // The person has changed nothing in the drawing, and counts on it.
            (
                but(&start(), &[part, more]),
                but(&start(), &[(shape, ""), ("[45, 20]", "[45, 25]")]),
                "[parts] c, c",
            ),
        ]
    }

    struct Place(std::path::PathBuf);

    impl Place {
        fn new(name: &str) -> Place {
            let name = format!("bonekit-fits-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = crate::own::remove(&folder);
            std::fs::create_dir_all(&folder).unwrap();
            let place = Place(folder);
            place.write(&start());
            place
        }

        fn open(&self) -> Document {
            Document::open(&self.0, &Context::default())
        }

        fn write(&self, files: &Files) {
            for (name, text) in FILES.iter().zip(files) {
                std::fs::write(self.0.join(name), text).unwrap();
            }
        }

        fn disk(&self) -> Files {
            FILES.map(|f| std::fs::read_to_string(self.0.join(f)).unwrap())
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = crate::own::remove(&self.0);
        }
    }

    fn becomes(document: &mut Document, files: &Files) {
        document.edit(files[0].clone());
        document.draw(files[1].clone());
        document.end_gesture();
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Way {
        NotSaved,
        Saved,
        /// The agent writes character.toml first and the drawing a moment later.
        InTwoSteps,
        InAnotherWindow,
        AtTheNextStart,
    }

    const WAYS: [Way; 5] = [
        Way::NotSaved,
        Way::Saved,
        Way::InTwoSteps,
        Way::InAnotherWindow,
        Way::AtTheNextStart,
    ];

    /// Both have changed the files. Gives the window of the person, after all has come together as far as it can.
    fn meet(place: &Place, way: Way, mine: &Files, theirs: &Files) -> Document {
        let mut document = place.open();
        match way {
            Way::NotSaved => {
                becomes(&mut document, mine);
                place.write(theirs);
            }
            Way::Saved | Way::InTwoSteps => {
                document.watch();
                becomes(&mut document, mine);
                document.save();
                assert_eq!(place.disk(), *mine);
                std::fs::write(place.0.join(FILES[0]), &theirs[0]).unwrap();
                if way == Way::InTwoSteps {
                    document.look_now();
                }
                if theirs[1] != DRAWING {
                    std::fs::write(place.0.join(FILES[1]), &theirs[1]).unwrap();
                }
            }
            Way::InAnotherWindow => {
                let mut first = place.open();
                first.watch();
                becomes(&mut document, mine);
                document.save();
                place.write(theirs);
                first.look_now();
                first.watch_ends();
                first.refresh(&Context::default());
                assert_eq!(place.disk(), *theirs);
                document.refresh(&Context::default());
            }
            Way::AtTheNextStart => {
                becomes(&mut document, mine);
                document.keep_changes();
                drop(document);
                place.write(theirs);
                return place.open();
            }
        }
        document.look_now();
        document
    }

    #[test]
    fn what_does_not_go_together_is_asked_about_and_both_answers_build() {
        for (mine, theirs, about) in cases() {
            assert!(faults(&mine).is_empty(), "{:?}", faults(&mine));
            assert!(faults(&theirs).is_empty(), "{:?}", faults(&theirs));
            for way in WAYS {
                for answer in [true, false] {
                    let place = Place::new("asks");
                    let mut document = meet(&place, way, &mine, &theirs);
                    let says = format!("{about}, {way:?}, mine {answer}");
                    let clash = document.clash.as_ref().expect(&says);
                    assert_eq!(clash.about(), about, "{says}");
                    assert!(clash.is_unfit(), "{says}");
                    document.settle_clash(answer);
                    document.save();
                    let now = place.disk();
                    assert!(faults(&now).is_empty(), "{says}: {:?}", faults(&now));
                    assert_eq!(now, [document.text.clone(), document.drawing.clone()]);
                    assert!(!document.unsaved() && document.clash.is_none(), "{says}");
                    // What is not in question is there from both.
                    for more in ["M3 1h9", "[0.5, 7]", "[45, 25]"] {
                        let changed = [&mine, &theirs].iter().any(|f| f.concat().contains(more));
                        assert!(!changed || now.concat().contains(more), "{says}: {more}");
                    }
                    let own = if answer { &mine } else { &theirs };
                    for name in about.replace(" and ", ", ").split(", ") {
                        assert_eq!(has(&now, name), has(own, name), "{says}: {name}");
                    }
                }
            }
        }
    }

    /// What files say about one thing that a question names.
    fn has(files: &Files, name: &str) -> Option<String> {
        let data = said(&files[0]).unwrap();
        match name {
            "the joint spare" => data["bones"].get("spare").map(|v| format!("{v:?}")),
            "[parts] c" => data["parts"].get("c").map(|v| format!("{v:?}")),
            "c" => files[1].contains("id=\"c\"").then(String::new),
            clip => data.get(&format!("clip.{clip}")).map(|v| format!("{v:?}")),
        }
    }

    /// A file that was wrong already is joined as before, and nobody is asked because of it.
    #[test]
    fn a_fault_of_one_side_alone_is_no_question() {
        let wrong = but(&start(), &[("length = 1\n", "length = 0.5\n")]);
        assert!(!faults(&wrong).is_empty());
        let other = but(&start(), &[("[45, 20]", "[45, 25]")]);
        for way in WAYS {
            for (mine, theirs) in [(&wrong, &other), (&other, &wrong)] {
                let place = Place::new("wrong");
                let document = meet(&place, way, mine, theirs);
                assert!(document.clash.is_none(), "{way:?}");
                let both = but(&wrong, &[("[45, 20]", "[45, 25]")]);
                assert_eq!(said(&document.text), said(&both[0]), "{way:?}");
            }
        }
    }

    /// Any few changes on each side: what comes of two files that build does too, or a question stands there whose
    /// answers both do and that names all in which they differ.
    #[test]
    fn two_that_build_never_become_one_that_does_not() {
        let spare = "spare = [\"base\", [60, 50]]\n";
        let all: Vec<Vec<(&str, &str)>> = vec![
            QUICK.to_vec(),
            vec![LAYER],
            vec![(spare, "")],
            vec![(
                "[clip.wave]\n",
                "[clip.nod]\nlength = 1\nspare = [[0, 0], [1, 5]]\n\n[clip.wave]\n",
            )],
            vec![(
                "[clip.wave]\n",
                "[clip.nod]\nlength = 2\ntip = [[0, 0], [2, 5]]\n\n[clip.wave]\n",
            )],
            vec![("<path id=\"c\" d=\"M41 22h9v9z\" fill=\"red\"/>", "")],
            vec![(
                "b = { on = \"tip\" }\n",
                "b = { on = \"tip\" }\nc = { on = \"spare\" }\n",
            )],
            vec![("b = { on = \"tip\" }", "b = { on = \"spare\" }")],
            vec![("b = { on = \"tip\" }", "c = { on = \"tip\" }")],
            vec![("<path id=\"b\" d=\"M1 22h9v9z\" fill=\"red\"/>", "")],
            vec![("[45, 20]", "[45, 25]")],
            vec![("[0.5, 5]", "[0.5, 8]")],
            vec![("M1 1h9", "M4 1h9")],
            vec![(
                "length = 1\nbase = [[0, 0], [0.5, 5], [1, 0]]",
                "length = 0.5\nbase = [[0, 0], [0.5, 5]]",
            )],
        ];
        let mut state = 7u64;
        let mut next = |n: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as usize % n
        };
        let seconds: Option<u64> = std::env::var("BONEKIT_TRIES")
            .ok()
            .and_then(|s| s.parse().ok());
        let begun = Instant::now();
        let (mut tries, mut asked) = (0, 0);
        while seconds.map_or(tries < 150, |s| begun.elapsed().as_secs() < s) {
            let mut side = || {
                let mut files = start();
                for _ in 0..1 + next(3) {
                    let one = &all[next(all.len())];
                    if one
                        .iter()
                        .all(|(from, _)| files.iter().any(|f| f.contains(from)))
                    {
                        files = but(&files, one);
                    }
                }
                files
            };
            let (mine, theirs, third) = (side(), side(), side());
            if !faults(&mine).is_empty() || !faults(&theirs).is_empty() {
                continue;
            }
            tries += 1;
            let (way, answer) = (WAYS[next(WAYS.len())], next(2) == 0);
            let place = Place::new("random");
            let mut document = meet(&place, way, &mine, &theirs);
            // The person goes on without saving, and one or both files come once more before there is an answer.
            let here = [document.text.clone(), document.drawing.clone()];
            let more = all[next(all.len())].as_slice();
            let fits = |(from, _): &(&str, &str)| here.iter().any(|f| f.contains(from));
            if document.clash.is_none() && next(3) == 0 && more.iter().all(fits) {
                let more = but(&here, more);
                if faults(&more).is_empty() {
                    becomes(&mut document, &more);
                }
            }
            if next(4) == 0 {
                document.watch_ends();
            }
            let mut again = place.disk();
            let which = next(4);
            for i in (0..2).filter(|i| which & (1 << i) != 0) {
                again[i].clone_from(&third[i]);
            }
            if which != 0 && faults(&again).is_empty() {
                place.write(&again);
                document.look_now();
            }
            let says = || {
                format!(
                    "{way:?}, mine {answer}\n{}\n{}\nthen {which}\n{}",
                    mine.concat(),
                    theirs.concat(),
                    again.concat()
                )
            };
            if document.clash.is_some() {
                asked += 1;
                document.settle_clash(answer);
            }
            document.save();
            let now = place.disk();
            assert!(
                !document.unsaved() && document.clash.is_none(),
                "{}",
                says()
            );
            assert!(
                faults(&now).is_empty(),
                "{:?}\n{}\nbecame\n{}",
                faults(&now),
                says(),
                now.concat()
            );
        }
        assert!(asked > tries / 20, "{asked} of {tries}");
    }

    /// The agent writes once more before there is an answer, and what it has now goes with what the person has saved.
    #[test]
    fn a_question_about_both_files_goes_as_a_whole() {
        let [b, c] = [
            "<path id=\"b\" d=\"M1 22h9v9z\" fill=\"red\"/>",
            "<path id=\"c\" d=\"M41 22h9v9z\" fill=\"red\"/>",
        ];
        let mine = but(&start(), &[("b = { on", "c = { on")]);
        for text_too in [false, true] {
            for answer in [None, Some(true), Some(false)] {
                let place = Place::new("whole");
                let mut document = place.open();
                document.watch();
                becomes(&mut document, &mine);
                document.save();
                let write = |i: usize, files: Files| {
                    std::fs::write(place.0.join(FILES[i]), &files[i]).unwrap();
                };
                if text_too {
                    write(0, start());
                }
                write(1, but(&start(), &[(c, "")]));
                document.look_now();
                assert!(document.clash.as_ref().is_some_and(|c| c.is_unfit()));
                write(1, but(&start(), &[(b, "")]));
                document.look_now();
                if let Some(answer) = answer {
                    document.settle_clash(answer);
                }
                document.save();
                assert!(document.clash.is_none(), "{text_too}");
                let now = place.disk();
                assert!(faults(&now).is_empty(), "{text_too} {answer:?}");
                assert_eq!(said(&now[0]), said(&mine[0]), "{text_too} {answer:?}");
            }
        }
    }

    /// The agent writes the drawing, the person takes it, and character.toml comes only then, without what was saved.
    #[test]
    fn what_was_saved_and_in_no_question_stays_when_the_other_file_comes() {
        let shape = "<path id=\"c\" d=\"M41 22h9v9z\" fill=\"red\"/>";
        let part = (
            "b = { on = \"tip\" }\n",
            "b = { on = \"tip\" }\nc = { on = \"tip\" }\n",
        );
        let mine = but(&start(), &[QUICK[0], QUICK[1], part]);
        for answer in [true, false] {
            let place = Place::new("later");
            let mut document = place.open();
            document.watch();
            becomes(&mut document, &mine);
            document.save();
            let drawing = but(&start(), &[(shape, "")]);
            std::fs::write(place.0.join(FILES[1]), &drawing[1]).unwrap();
            document.look_now();
            document.settle_clash(answer);
            let text = but(&start(), &[("[45, 20]", "[45, 25]")]);
            std::fs::write(place.0.join(FILES[0]), &text[0]).unwrap();
            document.look_now();
            let now = place.disk();
            assert!(faults(&now).is_empty() && document.clash.is_none());
            assert!(now[0].contains("length = 1.41") && now[0].contains("[45, 25]"));
            assert_eq!(now[0].contains("c = {"), answer);
        }
    }

    /// Both have moved one shape, and something else does not go together. The question names the shape, and each answer
    /// has its own.
    #[test]
    fn a_shape_of_both_is_in_the_question_too() {
        let mine = but(&start(), &[QUICK[0], QUICK[1], ("M1 1h9", "M5 1h9")]);
        let theirs = but(&start(), &[LAYER, ("M1 1h9", "M7 1h9")]);
        for way in WAYS {
            for answer in [true, false] {
                let place = Place::new("shape");
                let mut document = meet(&place, way, &mine, &theirs);
                let about = document.clash.as_ref().map(|c| c.about());
                assert_eq!(about.as_deref(), Some("point, a"), "{way:?}");
                document.settle_clash(answer);
                document.save();
                assert_eq!(place.disk()[1].contains("M5 1h9"), answer, "{way:?}");
                assert_eq!(place.disk()[1].contains("M7 1h9"), !answer, "{way:?}");
            }
        }
    }

    /// What was not saved in one file comes back beside another one that somebody has changed since, and both are shown.
    #[test]
    fn the_next_start_shows_what_has_come_since() {
        let moved = but(&start(), &[("[45, 20]", "[45, 25]")]);
        let drawn = but(&start(), &[("M1 1h9", "M4 1h9")]);
        let both = but(&moved, &[("M1 1h9", "M4 1h9")]);
        for (mine, theirs) in [(&drawn, &moved), (&moved, &drawn)] {
            let place = Place::new("start");
            let mut document = meet(&place, Way::AtTheNextStart, mine, theirs);
            assert_eq!([&document.text, &document.drawing], both.each_ref());
            let end = Instant::now() + Duration::from_secs(10);
            while document.busy() && Instant::now() < end {
                document.refresh(&Context::default());
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(document.character.as_ref().unwrap().texts, both);
        }
    }

    /// In the largest character that is here, with much else changed on both sides. Nobody waits long for the question, and
    /// it is only about the one clip.
    #[test]
    fn a_large_character_does_not_make_the_window_wait() {
        let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters/gupala");
        let files = FILES.map(|f| std::fs::read_to_string(from.join(f)).unwrap());
        let more = |names: &[&str], own: &str| {
            let clip =
                |n: &&str| format!("\n[clip.{n}]\nlength = 1\nhead = [[0, 0], [0.5, 4], [1, 0]]\n");
            let clips: String = names.iter().map(clip).collect();
            [format!("{}\n{own}{clips}", files[0]), files[1].clone()]
        };
        let point = "\n[clip.point]\nlength = 2.9\nhead = [[0, 0], [0.95, 9], [2.9, 0]]\n";
        let start = more(&[], point);
        let mine = but(
            &more(&["a", "b", "c", "d", "e"], point),
            &[("length = 2.9", "length = 1.41"), ("[2.9, 0]", "[1.41, 0]")],
        );
        let theirs = but(
            &more(&["f", "g", "h", "i", "j"], point),
            &[(
                "length = 2.9\n",
                "length = 2.9\nchest = [[0, 0], [2.9, 4]]\n",
            )],
        );
        let place = Place::new("large");
        place.write(&start);
        let mut document = place.open();
        becomes(&mut document, &mine);
        place.write(&theirs);
        let begun = Instant::now();
        document.look_now();
        let took = begun.elapsed();
        println!("the question came after {took:?}");
        let about = document.clash.as_ref().unwrap().about();
        // What was not tried in time is in question too.
        assert!(
            about == "point" || took > LONGEST && about.contains("point"),
            "{about}"
        );
        // Far more than it takes, for a computer that does much else.
        assert!(took < Duration::from_secs(10), "{took:?}");
    }
}
