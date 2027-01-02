//! What an agent has changed in the clips that were meant, without what it has changed elsewhere.

use std::collections::BTreeSet;

use bonekit_core::{Scene, edit};
use toml::Value;

use super::watched::{append, block, said, with_entry};
use crate::text::{NAMED, Outline};

/// The name before the first dot: whose channel it is.
fn own(name: &str) -> &str {
    name.split('.').next().unwrap_or_default()
}

/// Whether one of these names stands in the value, such as in `after = "red_body"`.
fn speaks_of(value: &Value, names: &BTreeSet<String>) -> bool {
    match value {
        Value::String(text) => names.contains(text),
        Value::Array(all) => all.iter().any(|v| speaks_of(v, names)),
        Value::Table(all) => all.values().any(|v| speaks_of(v, names)),
        _ => false,
    }
}

/// The sections that a clip or a state with one of these names may have.
pub fn sections<'n>(names: &'n [String]) -> impl Iterator<Item = String> + 'n {
    let of = |n: &'n String| {
        let named = NAMED.iter().map(move |kind| format!("{kind}.{n}"));
        named.chain([n.clone()])
    };
    names.iter().flat_map(of)
}

/// `before` with everything of `after` that is in the clips `meant`, new clips, and the parts and shapes that were not
/// there. What only a picture tells is not looked at here: whether the clips look as they should then.
pub fn only(before: &[String; 2], after: &[String; 2], meant: &[String]) -> Option<[String; 2]> {
    let (was, is) = (said(&before[0])?, said(&after[0])?);
    let all = [&before[0], &after[0]].map(|t| Some(Outline::read(t).ok()?.clips()));
    let all: Option<Vec<_>> = all.into_iter().collect();
    let all: BTreeSet<String> = all?.into_iter().flatten().collect();
    let clips = |s: &str| all.contains(s);
    let meant: BTreeSet<String> = sections(meant).collect();
    let names = |all: &super::watched::Said| -> BTreeSet<String> {
        let own = ["parts", "face_parts", "eyes", "bones", "chains"]
            .iter()
            .filter_map(|s| all.get(*s));
        own.flat_map(|s| s.keys().cloned()).collect()
    };
    let fresh: BTreeSet<String> = names(&is).difference(&names(&was)).cloned().collect();

    let mut text = after[0].clone();
    for (section, old) in was.iter().filter(|(s, _)| !meant.contains(*s)) {
        let Some(new) = is.get(section) else {
            append(&mut text, block(&before[0], section)?.1);
            continue;
        };
        let all: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        // A second drawing of a part is there wherever the first one is, as `recolor` writes it.
        let goes_along = |name: &String| {
            let first = name.strip_suffix(".show").filter(|n| fresh.contains(*n));
            first.is_some_and(|second| {
                let firsts = second.match_indices('_').map(|(at, _)| &second[..at]);
                let mut shown = firsts.filter_map(|f| new.get(&format!("{f}.show")));
                shown.any(|v| Some(v) == new.get(name))
            })
        };
        for name in all {
            if goes_along(name) {
                continue;
            }
            let (old, new) = (old.get(name), new.get(name));
            let belongs = fresh.contains(own(name)) && !clips(section)
                || new.is_some_and(|v| !clips(section) && speaks_of(v, &fresh));
            if old == new || belongs {
                continue;
            }
            text = with_entry(&text, &before[0], section, name)?;
        }
    }
    // A section that was not there is about what is new, or it is not wanted.
    let more = is
        .iter()
        .filter(|(s, _)| !was.contains_key(*s) && !clips(s));
    for (section, all) in more.filter(|(s, _)| !s.is_empty()) {
        for name in all.keys().filter(|n| !fresh.contains(own(n))) {
            text = with_entry(&text, &before[0], section, name)?;
        }
    }
    // What comes and goes in the clip is seen nowhere else.
    let rest = is.get("rest");
    let fades = |name: &&String| {
        let entry = format!("{name}.opacity");
        let keyed = meant.iter().filter_map(|s| is.get(s));
        let rests = rest.is_some_and(|r| r.contains_key(&entry));
        !rests && keyed.into_iter().any(|s| s.contains_key(&entry))
    };
    let lines: Vec<String> = fresh
        .iter()
        .filter(fades)
        .map(|name| format!("\"{name}.opacity\" = 0"))
        .collect();
    if !lines.is_empty() {
        let lines = lines.join("\n");
        match block(&text, "rest").map(|(at, all)| at + all.len()) {
            Some(end) => text.insert_str(end, &format!("\n{lines}")),
            None => append(&mut text, &format!("[rest]\n{lines}")),
        }
    }

    let (old, new) = (
        Scene::read(&before[1], None).ok()?,
        Scene::read(&after[1], None).ok()?,
    );
    let ids: BTreeSet<&String> = old.elements.iter().filter_map(|e| e.id.as_ref()).collect();
    let is_new = |i: usize| {
        let id = new.elements[i].id.as_ref();
        id.is_some_and(|id| !ids.contains(id))
    };
    // What lies somewhere in a new one comes along with it.
    let inside = |i: usize| {
        let up = |i: &usize| Some(new.elements[*i].up).filter(|up| *up > 0);
        std::iter::successors(up(&i), up).any(is_new)
    };
    let shapes: Vec<usize> = (1..new.elements.len())
        .filter(|i| is_new(*i) && !inside(*i))
        .collect();
    let drawing = match shapes.is_empty() {
        true => before[1].clone(),
        false => {
            edit::paste(&before[1], 0, &edit::copy(&after[1], &shapes).ok()?)
                .ok()?
                .0
        }
    };
    Some([text, drawing])
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = "[character]\nkind = \"mascot\"\n\n[parts]\nbody = { bone = \"root\" }\n\n[face]\nafter = \"body\"\n\n[clip.angry]\nhead = 1\n\n[clip.nod]\nhead = 2\n";
    const DRAWING: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 9 9\">\n<g id=\"body\"><path id=\"b\" d=\"M1 1H5V5Z\" fill=\"#0000FF\"/></g>\n</svg>\n";

    #[test]
    fn keeps_what_was_meant_and_nothing_else() {
        let after = DATA
            .replace(
                "bone = \"root\" }",
                "bone = \"root\" }\nhot = { bone = \"root\", art = \"hot\" }",
            )
            .replace("after = \"body\"", "after = \"hot\"")
            .replace("head = 1", "head = 3\n\"hot.opacity\" = [[0, 0], [1, 1]]")
            .replace("head = 2", "head = 4");
        let red = DRAWING.replace("#0000FF", "#FF0000").replace(
            "</svg>",
            "<g id=\"hot\"><path id=\"h\" d=\"M1 1H5V5Z\" fill=\"#FF0000\"/></g>\n</svg>",
        );
        let before = [DATA.to_string(), DRAWING.to_string()];
        let [text, drawing] = only(&before, &[after.clone(), red], &["angry".into()]).unwrap();
        let want = after.replace("head = 4", "head = 2") + "\n[rest]\n\"hot.opacity\" = 0\n";
        assert_eq!(said(&text), said(&want), "{text}");
        assert!(
            drawing.contains("#0000FF") && drawing.contains("id=\"hot\""),
            "{drawing}"
        );
        assert_eq!(drawing.matches("#FF0000").count(), 1);
    }
}
