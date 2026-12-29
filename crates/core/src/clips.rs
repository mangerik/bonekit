//! Turns the clip sections of a character into keyed tracks. Knows channels and curves, nothing about any one character.

use std::f64::consts::TAU;

use libm::{cos, exp, sin};

use serde::Deserialize;

use crate::data::{Entry, Section, read};
use crate::problem::{At, Log, nearest};
use crate::svg::Point;

/// Played by the state machine. The other clips are laid over these.
pub const LOCOMOTION: [&str; 9] = [
    "idle", "walk", "run", "brake", "crouch", "rise", "top", "fall", "land",
];
pub const ACTIONS: [&str; 6] = [
    "attack",
    "attack_run",
    "attack_air",
    "hurt",
    "defeated",
    "get_up",
];
/// Shown for as long as a game wants. An own clip of the same name takes their place, as it did before they existed.
pub const HELD: [&str; 2] = ["block", "stun"];
const LOOPED: [&str; 8] = [
    "idle", "walk", "run", "brake", "rise", "top", "fall", "stun",
];
pub const GAITS: [&str; 2] = ["walk", "run"];
const SETTINGS: [&str; 5] = ["length", "stride", "cycle", "duty", "loops"];
const ACTION_SETTINGS: [&str; 7] = [
    "length", "fade_in", "fade_out", "active", "hit", "fresh", "combo",
];
/// What a lasting state says about itself. The rest of its section is what it moves.
const STATE_SETTINGS: [&str; 3] = ["length", "fade", "loop"];
pub const FACE: [(&str, usize, Point); 6] = [
    ("look", 2, [0.0, 0.0]),
    ("lid", 1, [0.14, 0.0]),
    ("lid_bend", 1, [0.0, 0.0]),
    ("brow", 1, [0.0, 0.0]),
    ("mouth", 1, [0.0, 0.0]),
    ("pupil", 1, [1.0, 0.0]),
];

/// Seconds a clip takes when nothing says otherwise.
pub fn usual_length(clip: &str) -> f64 {
    match clip {
        "idle" => 5.0,
        "crouch" => 0.2,
        "land" => 0.75,
        "attack" | "attack_run" => 0.5,
        "attack_air" | "hurt" => 0.45,
        "get_up" => 0.8,
        "block" => 0.16,
        _ if strike_number(clip).is_some() => 0.5,
        _ => 1.0,
    }
}

/// 2 for attack2, 3 for attack3 and so on: the strikes that follow [attack].
pub fn strike_number(clip: &str) -> Option<u32> {
    let digits = clip.strip_prefix("attack")?;
    let number = digits.parse().ok().filter(|n| *n >= 2)?;
    (digits == u32::to_string(&number)).then_some(number)
}

/// One of the clips that are laid over the others and have a section of their own.
pub fn is_action(clip: &str) -> bool {
    ACTIONS.contains(&clip) || HELD.contains(&clip) || strike_number(clip).is_some()
}

/// Names that a clip of one's own cannot have, because a game or the program uses them.
pub fn is_reserved(name: &str) -> bool {
    LOCOMOTION.contains(&name) || ACTIONS.contains(&name) || ["air", "hit"].contains(&name)
}

/// Something a clip can move. Values are kept as two numbers; those with `size` 1 use only the first.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub name: String,
    /// What kind of thing `target` names.
    pub kind: Kind,
    pub target: String,
    pub property: &'static str,
    pub size: usize,
    pub rest: Point,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Bone,
    Leg,
    Face,
    Part,
    Fade,
}

/// What a clip does with a channel: as written in a file, or the sway every chain gets by itself.
#[derive(Clone)]
pub enum Motion<'a> {
    /// Distances from a body preset are resized by `scale`.
    Written {
        entry: Entry<'a>,
        scale: f64,
    },
    Sway {
        amount: Point,
        delay: f64,
    },
}

#[derive(Debug, PartialEq)]
pub struct Track {
    /// Index into the channels.
    pub channel: usize,
    /// Flows through its keys instead of easing from key to key.
    pub smooth: bool,
    pub keys: Vec<Key>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    pub time: f64,
    pub value: Point,
    /// Easing towards the next key.
    pub ease: f64,
}

pub struct Clip {
    pub name: String,
    pub length: f64,
    pub looped: bool,
    pub tracks: Vec<Track>,
    /// Seconds with a name, in their order.
    pub marks: Vec<(f64, String)>,
}

/// Parts of a name after its dot. Without quotes TOML reads such a name as a table.
pub const AFTER_DOT: [&str; 6] = ["pos", "scale", "foot", "roll", "show", OPACITY];
/// How much of a part is seen, from 0 to 1, with everything that rides on it.
pub const OPACITY: &str = "opacity";
pub const NOT_SEEN_SO: &str = "opacity goes from 0, not seen, to 1, seen whole. Half of it is 0.5";

/// Whether a thing with this channel can also have one for how much of it is seen.
pub fn can_fade(channel: &Channel) -> bool {
    matches!(channel.kind, Kind::Bone | Kind::Part)
}

pub struct Rig<'r> {
    pub channels: &'r [Channel],
    /// Chain and its bones.
    pub chains: &'r [(String, Vec<String>)],
    /// Its parts get their bones from a point `at`.
    pub ui: bool,
}

pub struct Gait {
    pub stride: f64,
    pub cycle: f64,
    pub duty: f64,
    pub loops: f64,
}

/// The name of a lasting state, from that of its section.
pub fn state(section: &str) -> Option<&str> {
    section.strip_prefix("state.")
}

/// A state goes on for as long as it holds, unless it says `loop = false`.
fn repeats(motions: &Section<Motion>) -> bool {
    let said = motions.iter().find_map(|(name, motion)| match motion {
        Motion::Written { entry, .. } if name == "loop" => read::<bool>(entry),
        _ => None,
    });
    said.unwrap_or(true)
}

pub fn is_setting(clip: &str, name: &str) -> bool {
    if state(clip).is_some() {
        STATE_SETTINGS.contains(&name)
    } else if LOCOMOTION.contains(&clip) {
        SETTINGS.contains(&name)
    } else {
        ACTION_SETTINGS.contains(&name)
    }
}

/// `clip` is the name of its section, so an own clip starts with "clip.".
/// `gait` is given for walk and run, whose waves count per cycle of steps. `mine` is where the character itself says how
/// long this clip is, or else where it speaks of it at all. A lasting state is built as a clip, from "state.name".
pub fn build(
    clip: &str,
    length: f64,
    gait: Option<&Gait>,
    motions: &Section<Motion>,
    mine: At,
    rig: &Rig,
    log: &mut Log,
) -> Clip {
    let looped = match state(clip) {
        Some(_) => repeats(motions),
        None => LOOPED.contains(&clip),
    };
    let mut tracks: Vec<Track> = vec![];
    for (name, motion) in motions {
        if is_setting(clip, name) {
            continue;
        }
        let chain = rig.chains.iter().find(|c| c.0 == *name).map(|c| &c.1);
        let names = chain.map_or(std::slice::from_ref(name), |bones| &bones[..]);
        let mut reader = Reader {
            clip,
            name,
            length,
            mine,
            times: gait.map_or(1.0, |g| g.loops),
            looped,
            chain: chain.map(Vec::len),
            log,
        };
        for (i, id) in names.iter().enumerate() {
            let Some(channel) = rig.channels.iter().position(|c| c.name == *id) else {
                if let Motion::Written { entry, .. } = motion {
                    let chains = rig.chains.iter().map(|c| &c.0[..]);
                    let known = rig.channels.iter().map(|c| &c.name[..]).chain(chains);
                    let near = nearest(name, known);
                    let who = name.strip_suffix(".opacity");
                    let near = who.map_or(near, |who| {
                        let can = rig.channels.iter().filter(|c| can_fade(c));
                        nearest(who, can.map(|c| &c.target[..]))
                    });
                    let part = name.split('.').next().unwrap_or(name);
                    let shown = format!("{part}.show");
                    let still = rig.ui && rig.channels.iter().any(|c| c.name == shown);
                    let text = match still {
                        _ if who.is_some() => {
                            format!("no bone, part, face part or eye is called so{near}")
                        }
                        true => format!(
                            "the part \"{part}\" cannot move yet. Give it the point it turns and grows round: {part} = {{ at = [x, y] }} in [parts]"
                        ),
                        false => format!("no such bone, chain, leg, part or face value{near}"),
                    };
                    reader.error(entry.at, &text);
                }
                break;
            };
            let shown = rig.channels[channel].kind == Kind::Part;
            if let (Motion::Written { entry, .. }, true, true) =
                (motion, shown, LOCOMOTION.contains(&clip))
            {
                reader.error(
                    entry.at,
                    "parts can only be shown or hidden in one-shot clips",
                );
                break;
            }
            let Some((smooth, mut keys)) = reader.keys(motion, &rig.channels[channel], i) else {
                break;
            };
            if let (Kind::Fade, Motion::Written { entry, .. }) =
                (rig.channels[channel].kind, motion)
            {
                // A wave that reaches an end may be past it by its last digit.
                if keys
                    .iter()
                    .any(|k| !(-1e-6..=1.000001).contains(&k.value[0]))
                {
                    reader.error(entry.at, NOT_SEEN_SO);
                    break;
                }
                for key in &mut keys {
                    key.value[0] = key.value[0].clamp(0.0, 1.0);
                }
            }
            // A bone may be keyed by itself after its chain: the last one wins, in the first one's place.
            let track = Track {
                channel,
                smooth,
                keys,
            };
            match tracks.iter_mut().find(|t| t.channel == channel) {
                Some(old) => *old = track,
                None => tracks.push(track),
            }
        }
    }
    Clip {
        name: state(clip)
            .unwrap_or(clip.trim_start_matches("clip."))
            .to_string(),
        length,
        looped,
        tracks,
        marks: vec![],
    }
}

struct Reader<'r> {
    clip: &'r str,
    name: &'r str,
    length: f64,
    mine: At<'r>,
    times: f64,
    looped: bool,
    /// Bones in the chain, if it is one.
    chain: Option<usize>,
    log: &'r mut Log,
}

struct Wave {
    amount: Point,
    shape: Shape,
}

enum Shape {
    Sin { times: f64, delay: f64 },
    Cos { times: f64, delay: f64 },
    Breath { delay: f64 },
    Bump { at: f64, width: f64 },
}

impl Wave {
    /// At `t`, from 0 to 1 over the clip or over one cycle of steps.
    fn at(&self, t: f64) -> f64 {
        match self.shape {
            Shape::Sin { times, delay } => sin(TAU * (times * t - delay)),
            Shape::Cos { times, delay } => cos(TAU * (times * t - delay)),
            Shape::Breath { delay } => {
                let b = t - delay;
                0.5 - 0.5 * cos(TAU * (2.0 * b - 0.08 * sin(TAU * 2.0 * b)))
            }
            Shape::Bump { at, width } => {
                let x = (t - at) / width;
                exp(-2.0 * x * x)
            }
        }
    }
}

type Keys = (bool, Vec<Key>);

impl Reader<'_> {
    /// Nobody can correct a file that is built in, so a mistake there is shown where the character can.
    fn error(&mut self, at: At, text: &str) {
        let (at, whose) = match at.source.is_built_in() {
            true => (self.mine, " (built in)"),
            false => (at, ""),
        };
        let text = format!("[{}] {}{whose}: {text}", self.clip, self.name);
        self.log.add(at, text);
    }

    /// The clip was made shorter than what is built in for it. Says so, and gives the line that fits.
    fn too_short(&mut self, entry: &Entry, scale: f64, last: f64) {
        let (clip, name, length) = (self.clip, self.name, self.length);
        let line = entry.written_within(scale, last, length);
        let dotted = name.contains('.');
        let name = if dotted {
            format!("\"{name}\"")
        } else {
            name.into()
        };
        let text = format!(
            "[{clip}] lasts {length:.2} s here, and the built-in {name} goes on until {last} s. Write it in [{clip}] to fit, for example: {name} = {line}"
        );
        self.log.add(self.mine, text);
    }

    /// Keys for one channel; `i` is its place in the chain.
    fn keys(&mut self, motion: &Motion, channel: &Channel, i: usize) -> Option<Keys> {
        match motion {
            Motion::Sway { amount, delay } => {
                let wave = Wave {
                    amount: [amount[0] + amount[1] * i as f64, 0.0],
                    shape: Shape::Sin {
                        times: 2.0,
                        delay: delay * i as f64,
                    },
                };
                Some(self.sample(channel.rest, &[wave]))
            }
            Motion::Written { entry, scale } => {
                let (smooth, mut keys) = self.written(entry, *scale, channel, i)?;
                for key in &mut keys {
                    key.value = key.value.map(|x| x * scale);
                }
                Some((smooth, keys))
            }
        }
    }

    fn written(&mut self, entry: &Entry, scale: f64, channel: &Channel, i: usize) -> Option<Keys> {
        if let Some(table) = entry.table() {
            return if table.iter().any(|(k, _)| k == "keys") {
                self.blinks(entry, &table, channel)
            } else {
                self.waves(entry, &table, channel, i)
            };
        }
        let Some(list) = entry.list().filter(|l| l[0].list().is_some()) else {
            let value = self.value(entry, channel, i, "")?;
            return Some((
                false,
                vec![Key {
                    time: 0.0,
                    value,
                    ease: self.usual_ease(),
                }],
            ));
        };
        let mut keys: Vec<Key> = vec![];
        for (n, item) in list.iter().enumerate() {
            let parts = item.list().unwrap_or_default();
            let time = parts.first().and_then(|t| spread(t, i));
            let (Some(time), 2..=3) = (time, parts.len()) else {
                self.error(
                    item.at,
                    &format!(
                        "key {} must be [second, value] or [second, value, easing]",
                        n + 1
                    ),
                );
                return None;
            };
            let value = self.value(&parts[1], channel, i, &format!("the key at {time} "))?;
            if time > self.length + 0.001 && entry.at.source.is_built_in() {
                let seconds = list.iter().filter_map(|k| spread(&k.list()?[0], i));
                self.too_short(entry, scale, seconds.fold(0.0, f64::max));
                return None;
            }
            if time > self.length + 0.001 || keys.last().is_some_and(|k| time < k.time) {
                let text = format!(
                    "key time {time} is out of order or past the clip's {:.2} s",
                    self.length
                );
                self.error(item.at, &text);
                return None;
            }
            if let Some(easing) = parts.get(2) {
                let Some(ease) = read::<f64>(easing) else {
                    self.error(item.at, "easing must be a number");
                    return None;
                };
                // The data gives the easing on the key it arrives at, a track on the key it starts from.
                if let Some(before) = keys.last_mut() {
                    before.ease = ease;
                }
            }
            keys.push(Key {
                time,
                value,
                ease: self.usual_ease(),
            });
        }
        Some((false, keys))
    }

    fn usual_ease(&self) -> f64 {
        if self.looped { -1.8 } else { 1.0 }
    }

    /// One value for the channel. For a chain the file holds one number per bone.
    fn value(&mut self, entry: &Entry, channel: &Channel, i: usize, what: &str) -> Option<Point> {
        let Some(count) = self.chain else {
            let found = plain(entry, channel.size);
            if found.is_none() {
                let kind = match read::<f64>(entry).filter(|_| channel.property == "scale") {
                    _ if channel.size == 1 => "a number".to_string(),
                    Some(n) => {
                        format!("two numbers, [x, y]. [{n}, {n}] is the same size both ways")
                    }
                    None => "two numbers, [x, y]".to_string(),
                };
                self.error(entry.at, &format!("{what}needs {kind}"));
            }
            return found;
        };
        let found = read::<Vec<f64>>(entry).filter(|l| l.len() == count);
        if found.is_none() {
            let text = format!("{what}needs {count} numbers, one per bone");
            self.error(entry.at, &text);
        }
        found.map(|l| [l[i], 0.0])
    }

    fn waves(
        &mut self,
        entry: &Entry,
        table: &Section<Entry>,
        channel: &Channel,
        i: usize,
    ) -> Option<Keys> {
        let mut base = channel.rest;
        let mut waves = vec![];
        for (kind, value) in table {
            let counts = match &kind[..] {
                "base" => {
                    // A chain may also give one number for all its bones.
                    base = match read::<f64>(value) {
                        Some(x) if self.chain.is_some() => [x, 0.0],
                        _ => self.value(value, channel, i, "base ")?,
                    };
                    continue;
                }
                "sin" | "cos" => 2..=3,
                "breath" => 1..=2,
                "bump" => 3..=3,
                _ if AFTER_DOT.contains(&&kind[..]) => {
                    let name = self.name;
                    let text = format!("a name with a dot needs quotes: \"{name}.{kind}\" = ...");
                    self.error(value.at, &text);
                    return None;
                }
                _ => {
                    self.error(value.at, &format!("unknown wave setting \"{kind}\""));
                    return None;
                }
            };
            for item in value.list().unwrap_or_default() {
                let parts = item.list().unwrap_or_default();
                let amount = parts.first().and_then(|a| match channel.size {
                    1 => Some([spread(a, i)?, 0.0]),
                    _ => plain(a, 2),
                });
                let rest: Option<Vec<f64>> = parts.iter().skip(1).map(|p| spread(p, i)).collect();
                let (Some(amount), Some(rest), true) =
                    (amount, rest, counts.contains(&parts.len()))
                else {
                    let form = match &kind[..] {
                        "breath" => "[amount, delay]",
                        "bump" => "[amount, at, width]",
                        _ => "[amount, times per clip, delay]",
                    };
                    self.error(value.at, &format!("{kind} needs a list of {form}"));
                    return None;
                };
                let delay = |n: usize| rest.get(n).copied().unwrap_or(0.0);
                let shape = match &kind[..] {
                    "sin" => Shape::Sin {
                        times: rest[0],
                        delay: delay(1),
                    },
                    "cos" => Shape::Cos {
                        times: rest[0],
                        delay: delay(1),
                    },
                    "breath" => Shape::Breath { delay: delay(0) },
                    _ => Shape::Bump {
                        at: rest[0],
                        width: rest[1],
                    },
                };
                waves.push(Wave { amount, shape });
            }
        }
        if waves.is_empty() && !table.iter().any(|(k, _)| k == "base") {
            self.error(entry.at, "needs a value, a list of keys, or waves");
            return None;
        }
        Some(self.sample(base, &waves))
    }

    /// Evenly spaced keys, close enough together that the track can flow through them.
    fn sample(&self, base: Point, waves: &[Wave]) -> Keys {
        let per_cycle = if self.chain.is_some() || self.clip == "idle" {
            24
        } else {
            12
        };
        let count = per_cycle * self.times.max(1.0) as usize;
        let keys = (0..=count)
            .map(|n| {
                let t = n as f64 / count as f64;
                let mut value = base;
                for wave in waves {
                    let x = wave.at(t * self.times);
                    value[0] += wave.amount[0] * x;
                    value[1] += wave.amount[1] * x;
                }
                Key {
                    time: self.length * t,
                    value,
                    ease: 1.0,
                }
            })
            .collect();
        (true, keys)
    }

    /// Keys of an eyelid with blinks set into them.
    fn blinks(&mut self, entry: &Entry, table: &Section<Entry>, channel: &Channel) -> Option<Keys> {
        let get = |name: &str| table.iter().find(|(k, _)| k == name).map(|(_, v)| v);
        let keys = get("keys").and_then(read::<Vec<[f64; 2]>>);
        let at = get("blink").map_or(Some(vec![]), read::<Vec<f64>>);
        let (Some(keys), Some(at), 1, None) = (keys, at, channel.size, self.chain) else {
            self.error(
                entry.at,
                "blinks are written { keys = [[second, value], ...], blink = [second, ...] }",
            );
            return None;
        };
        let value = |t: f64| match keys.iter().position(|k| t <= k[0]) {
            Some(0) => keys[0][1],
            Some(i) => {
                let (a, b) = (keys[i - 1], keys[i]);
                a[1] + (t - a[0]) / (b[0] - a[0]) * (b[1] - a[1])
            }
            None => keys.last().map_or(channel.rest[0], |k| k[1]),
        };
        let mut out: Vec<[f64; 2]> = keys
            .iter()
            .copied()
            .filter(|k| !at.iter().any(|b| k[0] >= *b && k[0] <= b + 0.22))
            .collect();
        for b in &at {
            out.extend([
                [*b, value(*b)],
                [b + 0.07, 1.0],
                [b + 0.11, 1.0],
                [b + 0.22, value(b + 0.22)],
            ]);
        }
        out.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let ease = self.usual_ease();
        let keys = out
            .iter()
            .map(|k| Key {
                time: k[0],
                value: [k[1], 0.0],
                ease,
            })
            .collect();
        Some((false, keys))
    }
}

/// A number, or `[first bone, extra per bone]` along a chain.
fn spread(entry: &Entry, i: usize) -> Option<f64> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Spread {
        One(f64),
        Along([f64; 2]),
    }
    Some(match read(entry)? {
        Spread::One(x) => x,
        Spread::Along([first, extra]) => first + extra * i as f64,
    })
}

fn plain(entry: &Entry, size: usize) -> Option<Point> {
    match size {
        1 => Some([read(entry)?, 0.0]),
        _ => read(entry),
    }
}

#[cfg(test)]
mod tests {
    use toml::de::DeTable;

    use super::*;
    use crate::data;
    use crate::problem::Source;

    /// The tracks a clip gets from `text`, on a rig with one bone and a chain of two, and the first problem found.
    fn made(clip: &str, length: f64, text: &str) -> (Vec<Track>, Option<String>) {
        let channel = |name: &str, kind| Channel {
            name: name.into(),
            kind,
            target: name.into(),
            property: "rotation",
            size: 1,
            rest: [0.0; 2],
        };
        let rig = Rig {
            channels: &[
                channel("head", Kind::Bone),
                channel("tail1", Kind::Bone),
                channel("tail2", Kind::Bone),
                channel("lid", Kind::Face),
            ],
            chains: &[("tail".into(), vec!["tail1".into(), "tail2".into()])],
            ui: false,
        };
        let table = DeTable::parse(text).unwrap();
        let source = Source {
            name: "a.toml",
            text,
        };
        let motions = data::section(table.get_ref(), source)
            .into_iter()
            .map(|(name, entry)| (name, Motion::Written { entry, scale: 1.0 }))
            .collect();
        let mut log = Log::default();
        let clip = build(clip, length, None, &motions, source.whole(), &rig, &mut log);
        (clip.tracks, log.0.first().map(ToString::to_string))
    }

    fn keys(track: &Track) -> Vec<[f64; 3]> {
        track
            .keys
            .iter()
            .map(|k| [k.time, k.value[0], k.ease])
            .collect()
    }

    #[test]
    fn easing_moves_from_the_key_it_leads_to_onto_the_key_before() {
        let (tracks, problem) = made("hurt", 0.4, "head = [[0, 0], [0.1, -9, 0.5], [0.4, 3]]");
        assert_eq!(problem, None);
        assert_eq!(
            keys(&tracks[0]),
            [[0.0, 0.0, 0.5], [0.1, -9.0, 1.0], [0.4, 3.0, 1.0]]
        );
    }

    #[test]
    fn a_chain_gives_every_bone_its_own_keys() {
        let (tracks, problem) = made("hurt", 0.4, "tail = [[0, [0, 0]], [[0.1, 0.05], [5, 7]]]");
        assert_eq!(problem, None);
        assert_eq!(keys(&tracks[0])[1], [0.1, 5.0, 1.0]);
        assert_eq!(keys(&tracks[1])[1][1], 7.0);
        assert!((tracks[1].keys[1].time - 0.15).abs() < 1e-9);
    }

    #[test]
    fn waves_close_without_a_jump() {
        let (tracks, problem) = made("idle", 5.0, "head = { base = 3, sin = [[4, 2, 0.1]] }");
        assert_eq!(problem, None);
        let keys = &tracks[0].keys;
        assert!(tracks[0].smooth);
        assert_eq!((keys[0].time, keys[keys.len() - 1].time), (0.0, 5.0));
        assert!((keys[0].value[0] - keys[keys.len() - 1].value[0]).abs() < 1e-9);
        let most = keys.iter().map(|k| k.value[0]).fold(f64::MIN, f64::max);
        assert!((6.9..=7.0).contains(&most), "{most}");
    }

    #[test]
    fn a_blink_replaces_the_keys_it_covers() {
        let text = "lid = { keys = [[0, 0.1], [1.1, 0.5], [5, 0.1]], blink = [1] }";
        let (tracks, problem) = made("idle", 5.0, text);
        assert_eq!(problem, None);
        let times: Vec<f64> = tracks[0].keys.iter().map(|k| k.time).collect();
        assert_eq!(times, [0.0, 1.0, 1.07, 1.11, 1.22, 5.0]);
        assert_eq!(tracks[0].keys[2].value[0], 1.0);
    }

    #[test]
    fn mistakes_name_the_clip_and_the_channel() {
        let cases = [
            (
                "head = [[0, 0],\n[9, 1]]",
                "a.toml:2: [hurt] head: key time 9 is out of order or past the clip's 0.40 s",
            ),
            (
                "head = [[0, 0],\n[0.1]]",
                "a.toml:2: [hurt] head: key 2 must be [second, value] or [second, value, easing]",
            ),
            (
                "head = 1\ntail = 3",
                "a.toml:2: [hurt] tail: needs 2 numbers, one per bone",
            ),
            (
                "hed = 1",
                "a.toml:1: [hurt] hed: no such bone, chain, leg, part or face value; there is \"head\"",
            ),
        ];
        for (text, wanted) in cases {
            assert_eq!(made("hurt", 0.4, text).1.as_deref(), Some(wanted));
        }
    }
}
