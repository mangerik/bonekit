//! What one message of the agent has changed, as a person reads it: one line for each thing, with the value before and
//! the value after where there is one.

use std::collections::BTreeSet;

use crate::agent::Changes;
use crate::chat::asked::few;
use crate::joints;
use crate::look::figure;
use crate::motion;
use crate::text::{Entry, Outline};

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub before: Option<String>,
    pub after: String,
    /// The clip to go to.
    pub clip: Option<String>,
}

/// The title of the card, the clip that it is about if there is only one, and the lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub title: String,
    pub clip: Option<String>,
    pub rows: Vec<Row>,
}

/// What a clip says beside its movements.
const SETTINGS: [&str; 8] = [
    "length", "active", "combo", "hit", "cycle", "fade", "loop", "marks",
];
/// More lines than this would fill the chat.
const MOST: usize = 6;

/// The first move of its own that a thing has now and did not have before. One that did not move had none to add to.
pub fn new_move(old: &[String; 2], new: &[String; 2]) -> Option<String> {
    let clips = |text: &str| Some(Outline::read(text).ok()?.clips());
    let had = clips(&old[0]).filter(|_| !old[0].is_empty())?;
    let new = clips(&new[0])?.into_iter().find(|c| !had.contains(c))?;
    new.strip_prefix("clip.").map(String::from)
}

pub fn tell(old: &[String; 2], new: &[String; 2]) -> Told {
    let changes = Changes::between(
        old.each_ref().map(|t| &t[..]),
        new.each_ref().map(|t| &t[..]),
    );
    let mut rows = vec![];
    let mut clip = None;
    let title = match changes.clips.len() {
        0 if changes.is_empty() => "Changed by the agent".into(),
        0 if old[0] == new[0] => "Changed in the drawing".into(),
        0 => "Changed in character.toml".into(),
        1 => {
            let (name, channels) = changes.clips.first_key_value().expect("there is one");
            clip = playable(name);
            rows = in_clip(name, channels, &old[0], &new[0]);
            format!("Changed in {name}")
        }
        n => {
            let few = changes
                .clips
                .iter()
                .take(if n > MOST { MOST - 1 } else { MOST });
            rows.extend(few.map(|(name, channels)| Row {
                clip: playable(name),
                ..row(name, names(channels.iter(), "channel", "changed"))
            }));
            if n > MOST {
                rows.push(row("and", format!("{} more moves", n + 1 - MOST)));
            }
            format!("Changed in {n} moves")
        }
    };
    rows.extend(bones(&changes, &old[0], &new[0]));
    rows.extend(parts(&changes, &old[0], &new[0]));
    if changes.face {
        rows.push(row("face", "changed".into()));
    }
    // How a new part rests is said with that part.
    let before = known(&old[0]);
    let others = changes.others().iter().filter(|o| {
        let name = o.strip_prefix("[rest] ").map(first);
        name.is_none_or(|n| before.contains(&n))
    });
    let others: Vec<&String> = others.collect();
    if !others.is_empty() {
        rows.push(row("settings", names(others.into_iter(), "setting", "")));
    }
    if rows.is_empty() {
        let says = "Something in the files that does not show";
        rows.push(row("", says.into()));
    }
    Told { title, clip, rows }
}

/// A sentence of its own.
pub fn said(text: &str) -> Row {
    row("", text.into())
}

/// Clips that were not meant.
pub fn others(clips: &[String]) -> Row {
    Row {
        clip: clips.first().cloned(),
        ..row("Also changed", few(clips))
    }
}

/// The same for something that was just made. What it began with says nothing to whoever asked for it.
pub fn made(name: &str, new: &[String; 2], whole: bool) -> Told {
    let outline = Outline::read(&new[0]).ok();
    let of = |section| -> Vec<String> {
        let all = outline.as_ref().map(|o| o.section(section));
        all.into_iter().flatten().map(|(name, _)| name).collect()
    };
    let count = |n: usize, one: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {one}s"),
    };
    let mut says = vec![count(of("parts").len(), "part")];
    let clips = of("clip").len();
    if clips > 0 {
        says.push(count(clips, "move"));
    }
    let answers: Vec<_> = of("state").into_iter().chain(of("on")).collect();
    let answers = answers.join(", ").replace('_', " ");
    let answers = match answers.is_empty() {
        true => String::new(),
        false => format!(". It answers {answers}"),
    };
    let end = if whole { "is made" } else { "is begun" };
    Told {
        title: format!("{name} {end}"),
        clip: None,
        rows: vec![row("", says.join(", ") + &answers)],
    }
}

/// The clip to go to. A state is not on the stage as a clip.
fn playable(name: &str) -> Option<String> {
    (!name.starts_with("state.")).then(|| name.into())
}

/// Every bone, chain and part.
fn known(text: &str) -> BTreeSet<String> {
    let Ok(outline) = Outline::read(text) else {
        return BTreeSet::new();
    };
    let sections = ["bones", "chains", "parts"].iter();
    let all = sections.flat_map(|s| outline.section(s));
    all.map(|(name, _)| name).collect()
}

/// Whose channel it is.
fn first(name: &str) -> String {
    name.split('.').next().unwrap_or_default().into()
}

fn row(name: &str, after: String) -> Row {
    Row {
        name: name.into(),
        before: None,
        after,
        clip: None,
    }
}

/// Names while they are few, and how many when they are more.
fn names<'a>(all: impl ExactSizeIterator<Item = &'a String>, one: &str, none: &str) -> String {
    match all.len() {
        0 => none.into(),
        n @ 5.. => format!("{n} {one}s"),
        _ => all.cloned().collect::<Vec<_>>().join(", "),
    }
}

/// The channels and settings of the one clip that has changed.
fn in_clip(clip: &str, channels: &BTreeSet<String>, old: &str, new: &str) -> Vec<Row> {
    let (Ok(before), Ok(after)) = (Outline::read(old), Outline::read(new)) else {
        return vec![];
    };
    let section = |o: &Outline| {
        let own = format!("clip.{clip}");
        match o.clip_place(&own) {
            Some(_) => own,
            None => clip.to_string(),
        }
    };
    let [there, here] = [&before, &after].map(|o| o.clip(&section(o)));
    if there.is_empty() {
        let new = if clip.starts_with("state.") {
            "new state"
        } else {
            "new move"
        };
        return vec![row(new, names(channels.iter(), "channel", ""))];
    }
    let turns: BTreeSet<String> = ["bones", "chains"]
        .iter()
        .flat_map(|s| after.section(s))
        .map(|(name, _)| name)
        .collect();
    fn find<'o>(all: &[(String, Entry<'o>)], name: &str) -> Option<Entry<'o>> {
        all.iter().find(|e| e.0 == name).map(|e| e.1)
    }
    // What moves a new bone or shows a new part is said with that bone and that part.
    let fresh: BTreeSet<String> = known(new).difference(&known(old)).cloned().collect();
    // In the order of the file, with the settings after the movements, and what is gone last.
    let order = here.iter().chain(&there).map(|e| &e.0);
    let mut seen = BTreeSet::new();
    let mut order: Vec<&String> = order
        .filter(|n| channels.contains(*n) && !fresh.contains(&first(n)) && seen.insert(*n))
        .collect();
    order.sort_by_key(|n| SETTINGS.contains(&&n[..]));
    let mut out = vec![];
    let most = if order.len() > MOST { MOST - 1 } else { MOST };
    for name in order.iter().take(most) {
        let says = match *name {
            n if n == "active" => "hits",
            n if n == "hit" => "hit area",
            n => n,
        };
        let pair = match (find(&there, name), find(&here, name)) {
            (Some(a), Some(b)) => values(name, a, b, turns.contains(*name)),
            (None, _) => (None, "new".into()),
            (_, None) => (None, "gone".into()),
        };
        out.push(Row {
            before: pair.0,
            ..row(says, pair.1)
        });
    }
    if order.len() > most {
        out.push(row("and", format!("{} more", order.len() - most)));
    }
    out
}

/// The value that has changed most, before and after.
fn values(name: &str, old: Entry, new: Entry, turns: bool) -> (Option<String>, String) {
    let changed = (None, "changed".to_string());
    let numbers = |e: Entry| -> Vec<f64> {
        match e.number() {
            Some(n) => vec![n],
            None => e.items().into_iter().filter_map(Entry::number).collect(),
        }
    };
    let shown = |v: &[f64]| write(name, v, turns);
    let differ = |a: &[f64], b: &[f64]| match (shown(a), shown(b)) {
        (Some(a), Some(b)) if a != b => Some((Some(a), b)),
        _ => None,
    };
    let (a, b) = (motion::values(old, 0), motion::values(new, 0));
    if a.is_empty() || b.is_empty() {
        // One number for all of the clip, a pair, or the base of a wave.
        let one = |e: Entry| numbers(e.get("base").unwrap_or(e));
        return differ(&one(old), &one(new)).unwrap_or(changed);
    }
    let far = |a: &[f64], b: &[f64]| {
        a.iter()
            .zip(b)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max)
    };
    if a.len() == b.len() {
        let pairs = a.iter().zip(&b);
        let most = pairs.max_by(|x, y| far(&x.0.1, &x.1.1).total_cmp(&far(&y.0.1, &y.1.1)));
        if let Some(found) = most.and_then(|(a, b)| differ(&a.1, &b.1)) {
            return found;
        }
        let later = a.iter().zip(&b);
        let later = later.max_by(|x, y| (x.0.0 - x.1.0).abs().total_cmp(&(y.0.0 - y.1.0).abs()));
        let at = later.map(|(a, b)| [a.0, b.0].map(|t| format!("{t:.2} s")));
        return match at {
            Some([a, b]) if a != b => (Some(format!("at {a}")), format!("at {b}")),
            _ => changed,
        };
    }
    // Where it goes furthest from where it begins.
    let peak = |all: &[(f64, Vec<f64>)]| {
        let one = all
            .iter()
            .max_by(|x, y| far(&x.1, &all[0].1).total_cmp(&far(&y.1, &all[0].1)));
        one.map(|k| k.1.clone()).unwrap_or_default()
    };
    let count = |n: usize| {
        if n == 1 {
            "1 key".into()
        } else {
            format!("{n} keys")
        }
    };
    differ(&peak(&a), &peak(&b)).unwrap_or((Some(count(a.len())), count(b.len())))
}

/// As a person writes it. None for what has too many numbers.
fn write(name: &str, v: &[f64], turns: bool) -> Option<String> {
    let layer = name.rsplit('.').next().unwrap_or_default();
    Some(match (name, v) {
        ("active" | "combo", [a, b]) => format!("{a:.2} to {b:.2} s"),
        ("hit", [x, y, wide, high]) => {
            let [x, y, wide, high] = [x, y, wide, high].map(|n| figure(*n, 0));
            format!("{x}, {y}, {wide} x {high}")
        }
        ("length" | "cycle", [n]) => format!("{n:.2} s"),
        (_, [n]) if layer == "show" => if *n > 0.5 { "shown" } else { "hidden" }.into(),
        (_, [n]) if turns => format!("{}°", figure(*n, 1)),
        (_, [n]) => figure(*n, 2),
        (_, [a, b]) if layer == "pos" || layer == "foot" => {
            format!("{}, {}", figure(*a, 0), figure(*b, 0))
        }
        (_, [a, b]) => format!("{}, {}", figure(*a, 2), figure(*b, 2)),
        _ => return None,
    })
}

/// Bones that are new or gone, and points that lie somewhere else.
fn bones(changes: &Changes, old: &str, new: &str) -> Vec<Row> {
    let all = |text| joints::read(text);
    let (before, after) = (all(old), all(new));
    let has = |all: &[joints::Joint], name: &str| all.iter().any(|j| j.name == name);
    let (moved, fresh): (Vec<&String>, Vec<&String>) =
        changes.joints.iter().partition(|j| has(&before, j));
    let gone: Vec<&String> = before
        .iter()
        // A part that is gone is told as a part.
        .filter(|j| j.kind != joints::Kind::Part)
        .map(|j| &j.name)
        .filter(|n| !has(&after, n))
        .collect();
    let mut out = vec![];
    if moved.len() > 3 {
        out.push(row("joints", format!("{} points", moved.len())));
    } else {
        let at = |all: &[joints::Joint], name: &str| {
            let joint = all.iter().find(|j| j.name == name)?;
            Some(format!(
                "{}, {}",
                figure(joint.at[0], 0),
                figure(joint.at[1], 0)
            ))
        };
        out.extend(moved.into_iter().map(|name| Row {
            before: at(&before, name),
            ..row(name, at(&after, name).unwrap_or_default())
        }));
    }
    for (what, which) in [("new bones", fresh), ("bones gone", gone)] {
        if !which.is_empty() {
            out.push(row(what, names(which.into_iter(), "bone", "")));
        }
    }
    out
}

/// Parts that are new or gone, and those that are drawn or held in another way.
fn parts(changes: &Changes, old: &str, new: &str) -> Vec<Row> {
    let all = |text| -> BTreeSet<String> {
        let outline = Outline::read(text).ok();
        let parts = outline.map(|o| o.section("parts").into_iter().map(|p| p.0).collect());
        parts.unwrap_or_default()
    };
    let (before, after) = (all(old), all(new));
    let of = |wanted: &dyn Fn(&String) -> bool| -> Vec<&String> {
        changes.parts.keys().filter(|p| wanted(p)).collect()
    };
    let rows = [
        ("new parts", of(&|p| !before.contains(p))),
        ("parts gone", of(&|p| !after.contains(p))),
        ("parts", of(&|p| before.contains(p) && after.contains(p))),
    ];
    let rows = rows.into_iter().filter(|r| !r.1.is_empty());
    rows.map(|(what, which)| row(what, names(which.into_iter(), "part", "")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "[bones]\nroot = [\"\", [0, 0]]\nhead = [\"root\", [10, 20]]\n\n[parts]\nhead = { bone = \"head\" }\n\n[attack]\nlength = 0.6\nactive = [0.2, 0.33]\nhead = [[0.0, -12.0], [0.2, -38.0], [0.6, -12.0]]\n\"root.pos\" = [[0.0, [0, 0]], [0.6, [4, 0]]]\n";

    fn told(changes: &[(&str, &str)]) -> Told {
        let mut new = OLD.to_string();
        for (from, to) in changes {
            assert!(new.contains(from), "no {from}");
            new = new.replacen(from, to, 1);
        }
        tell(&[OLD.into(), "<svg/>".into()], &[new, "<svg/>".into()])
    }

    #[test]
    fn says_of_a_new_one_only_what_it_is() {
        let new = "[parts]\nhead = {}\ncoin = {}\n\n[on]\nclick = \"grab\"\n\n[state.hover]\nhead = 2\n\n[state.press]\nhead = 1\n\n[clip.grab]\nhead = 3\n";
        let new = [new.into(), "<svg/>".into()];
        let told = made("buy-now", &new, true);
        assert_eq!(told.title, "buy-now is made");
        let wanted = ": 2 parts, 1 move. It answers hover, press, click";
        assert_eq!(lines(&told), [wanted]);
        assert_eq!(made("buy-now", &new, false).title, "buy-now is begun");
    }

    fn lines(told: &Told) -> Vec<String> {
        let line = |r: &Row| match &r.before {
            Some(before) => format!("{}: {before} > {}", r.name, r.after),
            None => format!("{}: {}", r.name, r.after),
        };
        told.rows.iter().map(line).collect()
    }

    #[test]
    fn a_state_is_told_like_a_clip_and_is_no_clip_to_go_to() {
        let state = "[state.on]\nfade = 0.2\nhead = 9\n\n[attack]";
        let new = told(&[("[attack]", state)]);
        assert_eq!((&new.title[..], &new.clip), ("Changed in state.on", &None));
        assert_eq!(lines(&new), ["new state: fade, head"]);
        let texts = |head: &str| {
            let text = OLD.replace("[attack]", &state.replace("= 9", head));
            [text, "<svg/>".to_string()]
        };
        let turned = tell(&texts("= 9"), &texts("= 12"));
        assert_eq!(turned.clip, None);
        assert_eq!(lines(&turned), ["head: 9° > 12°"]);
    }

    #[test]
    fn says_the_value_before_and_after() {
        let one = told(&[
            ("[0.2, 0.33]", "[0.23, 0.41]"),
            ("[0.2, -38.0]", "[0.23, -51.0]"),
            (
                "[parts]",
                "jet = [\"head\", [30, 20]]\n\n[parts]\nflame = { bone = \"jet\" }",
            ),
        ]);
        assert_eq!(
            (&one.title[..], one.clip.as_deref()),
            ("Changed in attack", Some("attack"))
        );
        let wanted = [
            "head: −38° > −51°",
            "hits: 0.20 to 0.33 s > 0.23 to 0.41 s",
            "new bones: jet",
            "new parts: flame",
        ];
        assert_eq!(lines(&one), wanted);
        // One key more, only another second, a pair, and what is new or gone.
        let cases = [
            (
                "[0.2, -38.0]",
                "[0.2, -38.0], [0.3, -44.5]",
                "head: −38° > −44.5°",
            ),
            (
                "[0.2, -38.0]",
                "[0.2, -38.0], [0.3, -30]",
                "head: 3 keys > 4 keys",
            ),
            (
                "[0.2, -38.0]",
                "[0.25, -38.0]",
                "head: at 0.20 s > at 0.25 s",
            ),
            ("[0.2, -38.0]", "[0.2, -38.0, 0.5]", "head: changed"),
            ("[4, 0]", "[9, 0]", "root.pos: 4, 0 > 9, 0"),
            ("length = 0.6", "length = 0.6\nneck = 3", "neck: new"),
            ("length = 0.6\n", "", "length: gone"),
        ];
        for (from, to, wanted) in cases {
            assert_eq!(lines(&told(&[(from, to)])), [wanted]);
        }
    }

    #[test]
    fn names_the_moves_when_there_are_more() {
        let many = |n: usize| {
            (0..n)
                .map(|i| format!("[clip.c{i}]\nhead = 1\n"))
                .collect::<String>()
        };
        let two = told(&[("[attack]", &format!("{}[attack]", many(2)))]);
        assert_eq!(
            (&two.title[..], lines(&two)),
            (
                "Changed in 2 moves",
                vec!["c0: head".into(), "c1: head".into()]
            )
        );
        assert_eq!(two.rows[0].clip.as_deref(), Some("c0"));
        let nine = told(&[("[attack]", &format!("{}[attack]", many(9)))]);
        assert_eq!(lines(&nine).last().unwrap(), "and: 4 more moves");
        let new = told(&[("[attack]", &format!("{}[attack]", many(1)))]);
        assert_eq!(
            (&new.title[..], lines(&new)),
            ("Changed in c0", vec!["new move: head".to_string()])
        );
        let joint = told(&[("[10, 20]", "[12, 20]")]);
        assert_eq!(
            (&joint.title[..], lines(&joint)),
            (
                "Changed in character.toml",
                vec!["head: 10, 20 > 12, 20".to_string()]
            )
        );
    }
}
