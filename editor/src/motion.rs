//! Changes how a clip moves one channel, in the text of character.toml. What is written depends on what is there: the
//! value of a key, a new key, one fixed number, or the base that a wave swings around.

use std::ops::Range;

use crate::text::{Entry, Outline, number};

/// Seconds in which a key counts as being at the same moment.
pub const SAME: f64 = 0.006;

/// A channel of a clip.
#[derive(Clone, Copy)]
pub struct Spot<'a> {
    /// The section: "attack", "clip.wave".
    pub clip: &'a str,
    /// As the file calls it: a bone, a chain, "hips.pos", a value of the face.
    pub channel: &'a str,
    /// The bone in the chain, or 0.
    pub part: usize,
    /// Digits after the point that its values need.
    pub digits: usize,
}

/// How a file writes a movement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// Not in the file: the body type moves it, or nothing does.
    Absent,
    Fixed,
    Keys,
    Waves,
}

/// One key as the file writes it.
pub struct Key<'o> {
    pub time: f64,
    whole: Entry<'o>,
    value: Entry<'o>,
}

/// A number or a list of numbers.
fn numbers(entry: Entry) -> Vec<Entry> {
    match entry.number() {
        Some(_) => vec![entry],
        None => entry.items(),
    }
}

/// `[first, more]` along a chain, or one number for all.
fn spread(entry: Entry, part: usize) -> Option<f64> {
    if let Some(x) = entry.number() {
        return Some(x);
    }
    match entry.items()[..] {
        [first, more] => Some(first.number()? + more.number()? * part as f64),
        _ => None,
    }
}

/// The list of keys, whether it stands alone or beside its blinks.
fn list(entry: Entry) -> Option<Entry> {
    let list = entry.get("keys").unwrap_or(entry);
    let first = list.items().first().copied()?;
    (!first.items().is_empty()).then_some(list)
}

pub fn keys<'o>(entry: Entry<'o>, part: usize) -> Vec<Key<'o>> {
    let items = list(entry).map(Entry::items).unwrap_or_default();
    let key = |whole: Entry<'o>| {
        let parts = whole.items();
        Some(Key {
            time: spread(*parts.first()?, part)?,
            value: *parts.get(1)?,
            whole,
        })
    };
    items.into_iter().filter_map(key).collect()
}

fn find<'o>(outline: &'o Outline, clip: &str, channel: &str) -> Option<Entry<'o>> {
    let mut entries = outline.clip(clip).into_iter();
    entries.find(|(name, _)| name == channel).map(|(_, e)| e)
}

pub fn form(text: &str, at: Spot) -> Form {
    let outline = Outline::read(text);
    let entry = outline
        .as_ref()
        .ok()
        .and_then(|o| find(o, at.clip, at.channel));
    match entry {
        None => Form::Absent,
        Some(e) if list(e).is_some() => Form::Keys,
        Some(e) if e.is_table() => Form::Waves,
        Some(_) => Form::Fixed,
    }
}

/// The second of the key at this moment, if there is one.
pub fn key_at(text: &str, at: Spot, second: f64) -> Option<f64> {
    let outline = Outline::read(text).ok()?;
    let entry = find(&outline, at.clip, at.channel)?;
    let times = keys(entry, at.part).into_iter().map(|k| k.time);
    times.into_iter().find(|t| (t - second).abs() < SAME)
}

/// Second and values of every key, as the text has them. The compiled character is always a little behind it.
pub fn written(text: &str, at: Spot) -> Vec<(f64, Vec<f64>)> {
    let Ok(outline) = Outline::read(text) else {
        return vec![];
    };
    let entry = find(&outline, at.clip, at.channel);
    entry.map(|e| values(e, at.part)).unwrap_or_default()
}

/// The same for the bone `part` of a channel.
pub fn values(entry: Entry, part: usize) -> Vec<(f64, Vec<f64>)> {
    let values = |k: &Key| numbers(k.value).iter().filter_map(|e| e.number()).collect();
    let keys = keys(entry, part);
    keys.iter().map(|k| (k.time, values(k))).collect()
}

/// A new number: whole ones with a point where the file likes that, short ones without useless digits.
fn fresh(value: f64, digits: usize) -> String {
    let grain = 10f64.powi(digits as i32);
    let value = (value * grain).round() / grain;
    number(value, if digits == 0 { "0" } else { "0.0" })
}

/// Values as the file writes them: one number, or a list.
pub fn write_values(values: &[f64], digits: usize) -> String {
    let texts: Vec<String> = values.iter().map(|v| fresh(*v, digits)).collect();
    match &texts[..] {
        [one] => one.clone(),
        all => format!("[{}]", all.join(", ")),
    }
}

pub fn write_second(second: f64) -> String {
    fresh(second, 2)
}

/// What to start from when the file says nothing about a channel.
pub struct Start<'a> {
    /// How the body type moves it, as a file would write that.
    pub built_in: Option<&'a str>,
    /// All its values where nothing moves them.
    pub rest: &'a [f64],
    pub length: f64,
    pub looped: bool,
    /// The last pose of the clip stays.
    pub holds: bool,
}

impl Start<'_> {
    /// A pose at one second of a clip that did not move this channel so far.
    fn write(&self, second: f64, values: &[f64], digits: usize) -> String {
        if let Some(text) = self.built_in {
            return text.to_string();
        }
        let new = write_values(values, digits);
        if self.looped {
            return new;
        }
        // Comes from the pose below and goes back to it.
        let rest = write_values(self.rest, digits);
        let mut out = vec![];
        if second > SAME {
            out.push(format!("[0.0, {rest}]"));
            out.push(format!("[{}, {new}, -1.8]", write_second(second)));
        } else {
            out.push(format!("[0.0, {new}]"));
        }
        if !self.holds && second < self.length - SAME {
            out.push(format!("[{}, {rest}, -1.8]", write_second(self.length)));
        }
        format!("[{}]", out.join(", "))
    }
}

/// Gives the channel these values at this second. `before` is what it had there.
pub fn set(
    text: &str,
    at: Spot,
    second: f64,
    before: &[f64],
    values: &[f64],
    start: &Start,
) -> Option<String> {
    let outline = Outline::read(text).ok()?;
    let Some(entry) = find(&outline, at.clip, at.channel) else {
        let line = start.write(second, values, at.digits);
        let text = add_line(text, at.clip, at.channel, &line)?;
        // What was built in may need a change at this second, what is new has it already.
        return match start.built_in {
            Some(_) => set(&text, at, second, before, values, start),
            None => Some(text),
        };
    };
    if let Some(list) = list(entry) {
        let keys = keys(entry, at.part);
        if let Some(key) = keys.iter().find(|k| (k.time - second).abs() < SAME) {
            return Some(replace(text, key.value, values, at.digits));
        }
        let new = format!(
            "[{}, {}]",
            write_second(second),
            write_values(values, at.digits)
        );
        return Some(match keys.iter().find(|k| k.time > second) {
            Some(next) => insert(text, next.whole.span().start, &format!("{new}, ")),
            None => insert(text, list.items().last()?.span().end, &format!(", {new}")),
        });
    }
    if !entry.is_table() {
        return Some(replace(text, entry, values, at.digits));
    }
    // A wave goes on swinging, around another middle.
    let by = values.iter().zip(before).map(|(a, b)| a - b);
    let Some(base) = entry.get("base") else {
        let base: Vec<f64> = by.zip(start.rest).map(|(by, rest)| rest + by).collect();
        let place = entry.span().start + 1;
        let base = write_values(&base, at.digits);
        return Some(insert(text, place, &format!(" base = {base},")));
    };
    let old: Vec<f64> = numbers(base).iter().filter_map(|n| n.number()).collect();
    let one_for_all = old.len() == 1 && values.len() > 1;
    let old = if one_for_all {
        vec![old[0]; values.len()]
    } else {
        old
    };
    let new: Vec<f64> = old.iter().zip(by).map(|(a, b)| a + b).collect();
    Some(replace(text, base, &new, at.digits))
}

/// Writes new numbers where old ones stand. A list that has another length is written anew.
fn replace(text: &str, entry: Entry, values: &[f64], digits: usize) -> String {
    let old = numbers(entry);
    let mut out = text.to_string();
    if old.len() != values.len() {
        out.replace_range(entry.span(), &write_values(values, digits));
        return out;
    }
    let grain = 10f64.powi(digits as i32);
    for (entry, value) in old.iter().zip(values).rev() {
        // A number that stays keeps its digits.
        if entry
            .number()
            .is_some_and(|n| (n - value).abs() * grain < 0.5)
        {
            continue;
        }
        let value = (value * grain).round() / grain;
        let place = entry.span();
        let new = number(value, &text[place.clone()]);
        out.replace_range(place, &new);
    }
    out
}

fn insert(text: &str, place: usize, new: &str) -> String {
    let mut out = text.to_string();
    out.insert_str(place, new);
    out
}

/// Makes a key at this second, with the values the channel has there.
pub fn add_key(text: &str, at: Spot, second: f64, values: &[f64], start: &Start) -> Option<String> {
    let outline = Outline::read(text).ok()?;
    match find(&outline, at.clip, at.channel) {
        Some(entry) if list(entry).is_none() && !entry.is_table() => {
            let old = &text[entry.span()];
            let new = write_values(values, at.digits);
            let second = write_second(second);
            let keys = match second == "0.0" {
                true => format!("[[0.0, {new}]]"),
                false => format!("[[0.0, {old}], [{second}, {new}]]"),
            };
            let mut out = text.to_string();
            out.replace_range(entry.span(), &keys);
            Some(out)
        }
        _ => set(text, at, second, values, values, start),
    }
}

/// Takes the key at this second away. With the last one goes the whole line, and the built-in movement is back.
pub fn remove_key(text: &str, at: Spot, second: f64) -> Option<String> {
    let outline = Outline::read(text).ok()?;
    let entry = find(&outline, at.clip, at.channel)?;
    let keys = keys(entry, at.part);
    let n = keys.iter().position(|k| (k.time - second).abs() < SAME)?;
    if keys.len() == 1 {
        return remove_line(text, at.clip, at.channel);
    }
    // With the comma that held it to its neighbour.
    let place = match keys.get(n + 1) {
        Some(next) => keys[n].whole.span().start..next.whole.span().start,
        None => keys[n - 1].whole.span().end..keys[n].whole.span().end,
    };
    let mut out = text.to_string();
    out.replace_range(place, "");
    Some(out)
}

/// The text with a line for this channel, if it is moved by what is built in so far.
pub fn own(text: &str, at: Spot, built_in: Option<&str>) -> Option<String> {
    match (form(text, at), built_in) {
        (Form::Absent, Some(line)) => add_line(text, at.clip, at.channel, line),
        (Form::Absent, None) => None,
        _ => Some(text.to_string()),
    }
}

/// Puts a key at another second, at most close to its neighbours. Gives the second it really got.
pub fn move_key(text: &str, at: Spot, from: f64, to: f64, length: f64) -> Option<(String, f64)> {
    let outline = Outline::read(text).ok()?;
    let keys = keys(find(&outline, at.clip, at.channel)?, at.part);
    let n = keys.iter().position(|k| (k.time - from).abs() < SAME)?;
    let low = if n == 0 { 0.0 } else { keys[n - 1].time + 0.01 };
    let high = keys.get(n + 1).map_or(length, |k| k.time - 0.01);
    let to = ((to * 100.0).round() / 100.0).min(high).max(low);
    let time = *keys[n].whole.items().first()?;
    // In a chain only the first bone has a number of its own, the others follow later by a fixed time.
    let first = *numbers(time).first()?;
    let new = write_second(first.number()? + to - keys[n].time);
    let mut out = text.to_string();
    out.replace_range(first.span(), &new);
    Some((out, to))
}

/// How a key is reached: its easing, or nothing for the first key and for what has none.
pub fn easing(text: &str, at: Spot, second: f64, usual: f64) -> Option<f64> {
    let outline = Outline::read(text).ok()?;
    let entry = find(&outline, at.clip, at.channel)?;
    let keys = keys(entry, at.part);
    let n = keys.iter().position(|k| (k.time - second).abs() < SAME)?;
    if n == 0 || entry.get("keys").is_some() {
        return None;
    }
    let written = keys[n].whole.items().get(2).and_then(|e| e.number());
    Some(written.unwrap_or(usual))
}

pub fn set_easing(text: &str, at: Spot, second: f64, easing: f64) -> Option<String> {
    let outline = Outline::read(text).ok()?;
    let keys = keys(find(&outline, at.clip, at.channel)?, at.part);
    let key = keys.iter().find(|k| (k.time - second).abs() < SAME)?;
    if let Some(old) = key.whole.items().get(2) {
        return Some(replace(text, *old, &[easing], 2));
    }
    let new = format!(", {}", fresh(easing, 2));
    Some(insert(text, key.value.span().end, &new))
}

/// A pair of seconds such as `active`, which may not be in the file yet.
pub fn span(text: &str, clip: &str, name: &str, value: [f64; 2]) -> Option<String> {
    let outline = Outline::read(text).ok()?;
    match find(&outline, clip, name) {
        Some(entry) => Some(replace(text, entry, &value, 2)),
        None => {
            let value = value.map(write_second);
            add_line(text, clip, name, &format!("[{}, {}]", value[0], value[1]))
        }
    }
}

/// The four numbers of `hit`, if the file writes them.
pub fn hit(text: &str, clip: &str) -> Option<[f64; 4]> {
    let outline = Outline::read(text).ok()?;
    let all = find(&outline, clip, "hit")?.items();
    let all: Vec<f64> = all.into_iter().filter_map(Entry::number).collect();
    all.try_into().ok()
}

pub fn set_hit(text: &str, clip: &str, value: [f64; 4]) -> Option<String> {
    let outline = Outline::read(text).ok()?;
    Some(replace(text, find(&outline, clip, "hit")?, &value, 1))
}

/// Makes a clip last longer or shorter with everything in it: keys, and the spans of an attack. `built_in` are the
/// channels and settings that the file does not have yet; they are written down, or they would not follow.
pub fn stretch(
    text: &str,
    clip: &str,
    from: f64,
    to: f64,
    built_in: &[(&str, &str)],
) -> Option<String> {
    let mut out = text.to_string();
    for (name, line) in built_in.iter().filter(|(n, _)| *n != "length") {
        out = add_line(&out, clip, name, line)?;
    }
    let outline = Outline::read(&out).ok()?;
    let mut places = vec![];
    for (name, entry) in outline.clip(clip) {
        match &name[..] {
            "active" | "combo" => places.extend(entry.items()),
            _ => {
                let firsts = keys(entry, 0).into_iter();
                let firsts = firsts.filter_map(|k| k.whole.items().first().copied());
                places.extend(firsts.flat_map(numbers));
                // Blinks are seconds too.
                places.extend(entry.get("blink").map(Entry::items).unwrap_or_default());
            }
        }
    }
    let mut changes: Vec<(Range<usize>, f64)> = places
        .into_iter()
        .filter_map(|e| Some((e.span(), e.number()? * to / from)))
        .collect();
    changes.sort_by_key(|c| std::cmp::Reverse(c.0.start));
    let mut new = out.clone();
    for (place, value) in changes {
        let digits = (value * 1000.0).round() / 1000.0;
        new.replace_range(place.clone(), &number(digits, &out[place]));
    }
    setting(&new, clip, "length", to, None)
}

/// Writes a wave as keys: at its turning points, between which the usual easing of a loop swings softly.
pub fn wave_to_keys(text: &str, at: Spot, samples: &[(f64, Vec<f64>)]) -> Option<String> {
    let outline = Outline::read(text).ok()?;
    let entry = find(&outline, at.clip, at.channel).filter(|e| e.is_table())?;
    // Of a pair the number that moves more decides, and of a chain the first bone.
    let spread = |i: usize| {
        let all = samples.iter().map(|s| s.1[i]);
        let (low, high) = all.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        high - low
    };
    let count = samples.first()?.1.len();
    let main = (0..count).max_by(|a, b| spread(*a).total_cmp(&spread(*b)))?;
    let turns = |n: usize| {
        let [a, b, c] = [n - 1, n, n + 1].map(|n| samples[n].1[main]);
        (b - a) * (c - b) < 0.0 || (b == a) != (c == b)
    };
    let last = samples.len() - 1;
    let kept = (0..=last).filter(|n| *n == 0 || *n == last || turns(*n));
    let key = |n: usize| {
        let (second, values) = &samples[n];
        let values = write_values(values, at.digits);
        format!("[{}, {values}, -1.8]", write_second(*second))
    };
    let keys: Vec<String> = kept.map(key).collect();
    let mut out = text.to_string();
    out.replace_range(entry.span(), &format!("[{}]", keys.join(", ")));
    Some(out)
}

/// A new clip of the character's own, with nothing in it yet.
pub fn new_clip(text: &str, name: &str) -> Option<String> {
    add_line(text, &format!("clip.{name}"), "length", "1.0")
}

/// A number of the clip itself, such as its stride or its length.
pub fn setting(
    text: &str,
    clip: &str,
    name: &str,
    value: f64,
    built_in: Option<&str>,
) -> Option<String> {
    let outline = Outline::read(text).ok()?;
    match find(&outline, clip, name) {
        Some(entry) => Some(replace(text, entry, &[value], 3)),
        None => add_line(text, clip, name, &number(value, built_in.unwrap_or("1.0"))),
    }
}

pub fn remove_line(text: &str, clip: &str, channel: &str) -> Option<String> {
    let outline = Outline::read(text).ok()?;
    let mut entries = outline.clip_with_names(clip).into_iter();
    let (name, entry) = entries.find(|(n, _, _)| n == channel).map(|e| (e.1, e.2))?;
    let start = text[..name.start].rfind('\n').map_or(0, |i| i + 1);
    let end = end_of_line(text, entry.span().end);
    let mut out = text.to_string();
    out.replace_range(start..end, "");
    Some(out)
}

/// After the line break that follows `from`.
fn end_of_line(text: &str, from: usize) -> usize {
    text[from..].find('\n').map_or(text.len(), |i| from + i + 1)
}

fn line_break(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// Adds `name = value` at the end of the section of a clip, and the section itself if it is missing.
pub fn add_line(text: &str, clip: &str, name: &str, value: &str) -> Option<String> {
    let outline = Outline::read(text).ok()?;
    let nl = line_break(text);
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let line = match name.chars().all(plain) {
        true => format!("{name} = {value}"),
        false => format!("\"{name}\" = {value}"),
    };
    let last = outline.clip(clip).last().map(|(_, e)| e.span().end);
    let (place, new) =
        match last.or_else(|| outline.clip_place(clip).map(|r: Range<usize>| r.start)) {
            Some(inside) => (end_of_line(text, inside), format!("{line}{nl}")),
            None => {
                let place = end_of_line(text, outline.end_of_clips(text.trim_end().len()));
                (place, format!("{nl}[{clip}]{nl}{line}{nl}"))
            }
        };
    // The file may end without a line break.
    let gap = if text[..place].ends_with('\n') {
        ""
    } else {
        nl
    };
    Some(insert(text, place, &format!("{gap}{new}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# A file\n[idle]\nhead = { sin = [[2.0, 1]] } # nods\n\n[attack]\nlength = 0.6\nchest = [[0.0, 5.0], [0.2, -20.0, 0.35], [0.6, 5.0, -1.8]]   # the strike\nstaff = 20\ntail = [[0, [1, 2]], [[0.1, 0.05], [3, 4]]]\n\n# Waves.\n[clip.wave]\nlength = 1.0\n";
    #[test]
    fn keys_move_in_time_but_not_past_each_other() {
        let chest = at("attack", "chest");
        let (new, to) = move_key(FILE, chest, 0.2, 0.333, 0.6).unwrap();
        assert_eq!(to, 0.33);
        assert!(line(&new).contains("[0.33, -20.0, 0.35]"));
        assert_eq!(move_key(FILE, chest, 0.2, 0.9, 0.6).unwrap().1, 0.59);
        assert_eq!(move_key(FILE, chest, 0.6, 2.0, 0.6).unwrap().1, 0.6);
        // The second bone of a chain takes the first one along.
        let tail = Spot {
            part: 1,
            ..at("attack", "tail")
        };
        let (new, _) = move_key(FILE, tail, 0.15, 0.25, 0.6).unwrap();
        assert!(line(&new).ends_with("[[0.2, 0.05], [3, 4]]]"), "{new}");
    }

    #[test]
    fn easing_is_changed_or_added() {
        let chest = at("attack", "chest");
        assert_eq!(easing(FILE, chest, 0.0, 1.0), None);
        assert_eq!(easing(FILE, chest, 0.2, 1.0), Some(0.35));
        let new = set_easing(FILE, chest, 0.2, 2.4).unwrap();
        assert!(line(&new).contains("[0.2, -20.0, 2.4]"));
        let tail = at("attack", "tail");
        assert_eq!(easing(FILE, tail, 0.1, 1.0), Some(1.0));
        let new = set_easing(FILE, tail, 0.1, -1.8).unwrap();
        assert!(line(&new).ends_with("[[0.1, 0.05], [3, 4], -1.8]]"));
    }

    #[test]
    fn a_clip_stretches_with_all_its_keys() {
        let new = stretch(FILE, "attack", 0.6, 1.2, &[("hips", "[[0.3, 1.0]]")]).unwrap();
        for wanted in [
            "length = 1.2\n",
            "chest = [[0.0, 5.0], [0.4, -20.0, 0.35], [1.2, 5.0, -1.8]]   # the strike\n",
            "tail = [[0, [1, 2]], [[0.2, 0.1], [3, 4]]]\n",
            "hips = [[0.6, 1.0]]\n",
        ] {
            assert!(new.contains(wanted), "{wanted}{new}");
        }
    }

    #[test]
    fn a_wave_becomes_keys_at_its_turning_points() {
        let wave = |n: i32| {
            (
                f64::from(n) / 40.0,
                vec![8.0 * (f64::from(n) / 40.0 * std::f64::consts::TAU).sin()],
            )
        };
        let samples: Vec<_> = (0..=40).map(wave).collect();
        let new = wave_to_keys(FILE, at("idle", "head"), &samples).unwrap();
        assert_eq!(
            line(&new),
            "head = [[0.0, 0.0, -1.8], [0.25, 8.0, -1.8], [0.75, -8.0, -1.8], [1.0, 0.0, -1.8]] # nods"
        );
    }

    #[test]
    fn a_new_clip_stands_behind_the_others() {
        let new = new_clip(FILE, "nod").unwrap();
        assert!(new.ends_with("length = 1.0\n\n[clip.nod]\nlength = 1.0\n"));
        // Behind all of a state too, not between its name and its lines.
        let state = format!("{FILE}\n[state.on]\nfade = 0.4\nhead = 9\n");
        let new = new_clip(&state, "nod").unwrap();
        assert_eq!(new, format!("{state}\n[clip.nod]\nlength = 1.0\n"));
    }

    const START: Start = Start {
        built_in: None,
        rest: &[0.0],
        length: 0.6,
        looped: false,
        holds: false,
    };

    fn at<'a>(clip: &'a str, channel: &'a str) -> Spot<'a> {
        Spot {
            clip,
            channel,
            part: 0,
            digits: 1,
        }
    }

    /// The only line that differs, or the only new one.
    fn line(new: &str) -> String {
        let old: Vec<&str> = FILE.lines().collect();
        let lines: Vec<&str> = new.lines().filter(|l| !old.contains(l)).collect();
        assert_eq!(lines.len(), 1, "{new}");
        lines[0].to_string()
    }

    #[test]
    fn a_key_gets_a_new_value_and_keeps_its_easing() {
        let new = set(FILE, at("attack", "chest"), 0.2, &[-20.0], &[-31.0], &START).unwrap();
        assert_eq!(
            line(&new),
            "chest = [[0.0, 5.0], [0.2, -31.0, 0.35], [0.6, 5.0, -1.8]]   # the strike"
        );
    }

    #[test]
    fn a_new_key_goes_between_its_neighbours() {
        let new = set(FILE, at("attack", "chest"), 0.4, &[0.0], &[7.5], &START).unwrap();
        assert!(line(&new).contains("[0.2, -20.0, 0.35], [0.4, 7.5], [0.6, 5.0, -1.8]]"));
        let spot = Spot {
            part: 1,
            digits: 0,
            ..at("attack", "tail")
        };
        let new = set(FILE, spot, 0.4, &[3.0, 4.0], &[3.0, 9.0], &START).unwrap();
        assert!(line(&new).ends_with("[[0.1, 0.05], [3, 4]], [0.4, [3, 9]]]"));
        let gone = remove_key(&new, spot, 0.4).unwrap();
        assert_eq!(gone, FILE);
    }

    #[test]
    fn a_fixed_number_stays_one_until_a_key_is_asked_for() {
        let staff = at("attack", "staff");
        let new = set(FILE, staff, 0.3, &[20.0], &[25.0], &START).unwrap();
        assert_eq!(line(&new), "staff = 25");
        let new = add_key(FILE, staff, 0.3, &[20.0], &START).unwrap();
        assert_eq!(line(&new), "staff = [[0.0, 20], [0.3, 20.0]]");
        let new = remove_key(&remove_key(&new, staff, 0.3).unwrap(), staff, 0.0).unwrap();
        assert_eq!(new, FILE.replace("staff = 20\n", ""));
    }

    #[test]
    fn a_wave_moves_its_middle() {
        let head = at("idle", "head");
        let new = set(FILE, head, 1.3, &[1.5], &[-3.5], &START).unwrap();
        assert_eq!(
            line(&new),
            "head = { base = -5.0, sin = [[2.0, 1]] } # nods"
        );
        let new = set(&new, head, 4.0, &[0.0], &[1.0], &START).unwrap();
        assert_eq!(
            line(&new),
            "head = { base = -4.0, sin = [[2.0, 1]] } # nods"
        );
    }

    #[test]
    fn what_is_not_in_the_file_is_added_at_the_end_of_its_section() {
        let built_in = Start {
            built_in: Some("[[0.0, 1.0], [0.3, 2.0, 0.5]]"),
            ..START
        };
        let new = set(
            FILE,
            at("attack", "hips.pos"),
            0.3,
            &[2.0],
            &[4.0],
            &built_in,
        )
        .unwrap();
        assert_eq!(line(&new), "\"hips.pos\" = [[0.0, 1.0], [0.3, 4.0, 0.5]]");
        assert!(new.contains("[3, 4]]]\n\"hips.pos\""));
        // A pose of one's own comes from the pose below and goes back to it.
        let new = set(
            FILE,
            at("clip.wave", "an_u"),
            0.25,
            &[0.0],
            &[-90.0],
            &START,
        )
        .unwrap();
        assert!(new.ends_with(
            "[clip.wave]\nlength = 1.0\nan_u = [[0.0, 0.0], [0.25, -90.0, -1.8], [0.6, 0.0, -1.8]]\n"
        ));
    }

    #[test]
    fn a_missing_section_comes_after_the_last_clip() {
        let still = Start {
            looped: true,
            ..START
        };
        for text in [FILE.to_string(), FILE.replace('\n', "\r\n")] {
            let new = set(&text, at("walk", "head"), 0.0, &[0.0], &[4.0], &still).unwrap();
            let new = new.replace("\r\n", "\n");
            assert!(
                new.ends_with("length = 1.0\n\n[walk]\nhead = 4.0\n"),
                "{new}"
            );
        }
        let short = "[character]\nbody = 'own'";
        let new = set(short, at("walk", "head"), 0.0, &[0.0], &[4.0], &still).unwrap();
        assert_eq!(new, "[character]\nbody = 'own'\n\n[walk]\nhead = 4.0\n");
    }
}
