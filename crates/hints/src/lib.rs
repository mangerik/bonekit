//! What can be built and is still likely an oversight. The compiler finds those in the drawing; here are the ones that
//! show only when the character moves, and drawings that were taken from an example.

mod apart;
mod face;
mod others;
pub mod paint;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use bonekit_core::{About, Problem};
use bonekit_play::{Character, Pose, Shape, Skin, Slot, in_the_air, run};
use kurbo::Affine;

use apart::{Apart, Moved};
pub use others::{differs, others};

/// Checksums of the paths in the example characters, one line for each character: its name, then the sums. Written by the
/// test at the end of this file.
const EXAMPLES: &str = include_str!("examples.txt");
/// Shorter paths may be the same by chance.
const LONG_ENOUGH: usize = 40;
/// Seconds between two looks at a clip.
const STEP: f64 = 0.05;
/// How far something may sink below where it stands, as a part of the height of the character.
const SUNK: f32 = 0.16;
/// How far a drawn thing may reach past its box while nothing plays, as a part of the longer side.
const OVER: f32 = 0.03;
/// More colours than this make a small drawing restless.
const COLOURS: usize = 8;
/// A smile that is there for this much of a clip was forgotten. One that goes or comes in it tells a story.
const KEPT: f64 = 0.9;

/// Words of which only the attribute was changed, as an agent may do that does not know better.
pub fn undrawn(folder: &Path, drawing: &str) -> Vec<Problem> {
    let file = folder.join("drawing.svg").display().to_string();
    let one = |(line, id): (usize, String)| Problem {
        file: file.clone(),
        line: Some(line),
        text: format!(
            "the letters of the words \"{id}\" do not show what data-text says. Write them with bonekit text {} --id {id}",
            folder.display()
        ),
        about: Some(About {
            code: "words-undrawn",
            clip: None,
            part: vec![id],
        }),
    };
    let all = bonekit_core::edit::words::undrawn(drawing);
    all.into_iter().map(one).collect()
}

/// `drawing` is the text of drawing.svg. `c` is what the player reads of `built`.
pub fn find(
    folder: &Path,
    drawing: &str,
    built: &bonekit_core::Character,
    c: &Character,
) -> Vec<Problem> {
    let mut out = built.hints.clone();
    out.extend(undrawn(folder, drawing));
    let data = folder.join("character.toml").display().to_string();
    let line = |clip: &str| {
        let own = format!("clip.{clip}");
        let found = built
            .clip_lines
            .iter()
            .find(|(n, _)| *n == clip || *n == own);
        found.map(|(_, line)| *line)
    };
    let mut add = |clip: &str, code, part: Vec<String>, text: String| {
        out.push(Problem {
            file: data.clone(),
            line: line(clip),
            text,
            about: Some(About {
                code,
                clip: Some(clip.to_string()),
                part,
            }),
        });
    };
    let idle = c.clip("idle").expect("looked up when the file was read");
    let standing = c.pose(idle, 0.0);
    let ground = lowest(c, &moved(c, &standing)).map_or(0.0, |l| l.0);
    let height = c.bounds[1][1] - c.bounds[0][1];
    let is_own = |name: &str| {
        let mut lines = built.clip_lines.iter();
        lines.any(|(n, _)| n.strip_prefix("clip.") == Some(name))
    };
    let section = |name: &str| match is_own(name) {
        true => format!("clip.{name}"),
        false => name.to_string(),
    };
    // What is drawn for a page has no ground, and its parts fly about as they like.
    let ui = c.file.head.fitted;
    let mut apart = ui.is_none().then(|| Apart::new(built, c));
    for (i, clip) in c.clips.iter().enumerate() {
        let name = &clip.name;
        let own = is_own(name);
        if own && is_still(c, i, &standing) {
            let text = format!("[clip.{name}]: nothing moves in it");
            add(name, "nothing-moves", vec![], text);
            continue;
        }
        let open = never_hidden(c, i);
        if !open.is_empty() {
            let lines: Vec<String> = open
                .iter()
                .map(|n| format!("\"{n}.opacity\" = 0"))
                .collect();
            let text = format!(
                "[{}]: {} comes and goes in it, but nothing hides it anywhere else, so it is seen at rest and in every other clip that does not hide it. Write into [rest]: {}",
                section(name),
                open.join(", "),
                lines.join(" and ")
            );
            add(name, "seen-everywhere", open, text);
        }
        let looks = (clip.length / STEP) as usize;
        let seconds: Vec<f64> = (0..=looks).map(|n| n as f64 * STEP).collect();
        if face::is_grim(name) {
            let (mut smiled, mut mouths) = (0, vec![]);
            run(c, i, &seconds, false, |_, pose, _| {
                let seen = face::smiles(c, pose);
                if !seen.is_empty() {
                    (smiled, mouths) = (smiled + 1, seen);
                }
            });
            if f64::from(smiled) >= seconds.len() as f64 * KEPT {
                let text = format!(
                    "[{}]: the mouth ({}) smiles in it from beginning to end. Draw another mouth beside it, hide that one in [rest], and change the two in this clip with .show. See it with bonekit look --clip {name}",
                    section(name),
                    mouths.join(", ")
                );
                add(name, "still-smiles", mouths, text);
            }
        }
        let Some(apart) = &mut apart else {
            continue;
        };
        let air = in_the_air(c, i);
        let mut worst = (ground + height * SUNK, None);
        run(c, i, &seconds, false, |t, pose, _| {
            let moved = moved(c, pose);
            apart.look(i, t, &moved);
            if !air
                && let Some((y, bone)) = lowest(c, &moved)
                && y > worst.0
            {
                worst = (y, Some((bone, t)));
            }
        });
        if let (y, Some((bone, t))) = worst {
            let section = section(name);
            let bone = &c.file.head.bones[bone].name;
            let deep = (y - ground).round();
            add(
                name,
                "sinks-into-ground",
                hung(built, bone),
                format!(
                    "[{section}]: what hangs on {bone} sinks {deep} into the ground at {t:.2} s. See it with bonekit look --clip {name}"
                ),
            );
        }
    }
    for (clip, parts, text) in apart.iter().flat_map(Apart::found) {
        let text = format!("[{}]: {text}", section(clip));
        add(clip, "comes-off", parts, text);
    }
    if let Some((eyes, open)) = face::open_when_shut(c, &standing) {
        out.push(Problem {
            file: data.clone(),
            line: None,
            text: format!(
                "[eyes] {}: shut, with lid = 1, {:.0} of 100 parts of the eye still show. In the drawing lid ends at lid_at and lid_low begins there, each as high and as wide as the eye",
                eyes.join(", "),
                open * 100.0
            ),
            about: Some(About {
                code: "lid-too-short",
                clip: None,
                part: eyes,
            }),
        });
    }
    if let Some(text) = ui.and_then(|b| past_box(c, &moved(c, &standing), b)) {
        out.push(Problem {
            file: data.clone(),
            line: None,
            text,
            about: Some(About {
                code: "past-box",
                clip: None,
                part: vec![],
            }),
        });
    }
    let file = folder.join("drawing.svg");
    if ui.is_some() {
        let lined = out
            .iter()
            .any(|p| p.about.as_ref().is_some_and(|a| a.code == "outline"));
        out.extend(looks_old(drawing, lined).map(|(code, text)| Problem {
            file: file.display().to_string(),
            line: None,
            text,
            about: Some(About {
                code,
                clip: None,
                part: vec![],
            }),
        }));
    }
    out.extend(
        taken(drawing, &c.file.head.name).map(|(line, text)| Problem {
            file: file.display().to_string(),
            line: Some(line),
            text,
            about: Some(About {
                code: "copied-drawing",
                clip: None,
                part: vec![],
            }),
        }),
    );
    out
}

/// What makes a thing for a page look old. `lined` says that its outlines were named already.
fn looks_old(drawing: &str, lined: bool) -> impl Iterator<Item = (&'static str, String)> {
    const FLAT: &str = "In a page a drawn thing looks modern as a few flat shapes";
    let finish = bonekit_core::finish(drawing);
    let colours = bonekit_core::count(drawing, &[]).map_or(0, |c| c.0.colours);
    let of = |is: fn(&bonekit_core::Finish) -> bool| finish.as_ref().is_some_and(is);
    let found = [
        (of(|f| f.outline) && !lined).then(|| {
            ("outline", format!("shapes with a line of another colour round them. {FLAT} without one: bonekit guide ui. If the outline is wanted, leave it"))
        }),
        of(|f| f.gradient).then(|| {
            ("gradient", format!("it has gradients. {FLAT}, each in one colour: bonekit guide ui. If they are wanted, leave them"))
        }),
        (colours > COLOURS).then(|| {
            ("many-colours", format!("{colours} colours. {FLAT} in two to five colours: bonekit guide ui. If they are wanted, leave them"))
        }),
    ];
    found.into_iter().flatten()
}

/// The parts that hang on a bone, from back to front.
fn hung(built: &bonekit_core::Character, bone: &String) -> Vec<String> {
    let own = built.parts.iter().filter(|p| p.bones.contains(bone));
    own.map(|p| p.name.clone()).collect()
}

/// Where the points of every skin are in a pose, or None for one that is hidden or has faded away.
fn moved(c: &Character, pose: &Pose) -> Moved {
    let moves = c.moves(pose);
    let pieces = c.pieces(pose, (Affine::IDENTITY, 1.0), &[]);
    let shown = |n| pieces.iter().any(|p| p.shape == Shape::Skin(n));
    let skins = c.skins.iter().enumerate();
    skins
        .map(|(n, s)| shown(n).then(|| s.moved(&moves)))
        .collect()
}

/// Whether what is drawn while nothing plays lies outside the box, which then fits the wrong thing to an element.
fn past_box(c: &Character, moved: &Moved, fitted: [f64; 4]) -> Option<String> {
    let [x, y, w, h] = fitted.map(|n| n as f32);
    let sides = [
        ("left", x, true, 0),
        ("top", y, true, 1),
        ("right", x + w, false, 0),
        ("bottom", y + h, false, 1),
    ];
    let over = sides.map(|(side, edge, low, axis)| {
        let points = c.skins.iter().zip(moved).flat_map(|(skin, points)| {
            let mesh = &skin.mesh;
            let drawn = mesh.triangles.as_chunks::<3>().0.iter();
            let drawn = points.iter().flat_map(move |points| {
                let drawn = drawn
                    .clone()
                    .filter(|t| has_area(t.map(|i| points[i as usize])));
                let solid = drawn.flatten().filter(|i| mesh.solid[**i as usize] > 0);
                solid.map(|i| points[*i as usize])
            });
            drawn.map(|p| p[axis])
        });
        let off = points.map(|p| if low { edge - p } else { p - edge });
        (side, off.fold(0.0, f32::max))
    });
    let over = over.iter().filter(|(_, by)| *by > w.max(h) * OVER);
    let over: Vec<String> = over
        .map(|(side, by)| format!("{} past its {side} edge", by.round()))
        .collect();
    (!over.is_empty()).then(|| {
        format!(
            "[character] box: while nothing plays the drawing reaches {}. The box is what fills the element of the page, so let it hold all of that",
            over.join(" and ")
        )
    })
}

/// What is not there yet has the scale 0, wherever that lies.
fn has_area([a, b, c]: [[f32; 2]; 3]) -> bool {
    let twice = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    twice.abs() > 1e-3
}

/// The lowest solid point of the body and the bone that carries it.
fn lowest(c: &Character, moved: &Moved) -> Option<(f32, usize)> {
    let mut low: Option<(f32, &Skin, usize)> = None;
    for (skin, points) in c.skins.iter().zip(moved) {
        for (i, p) in points.iter().flatten().enumerate() {
            if skin.mesh.solid[i] > 0 && low.is_none_or(|(y, ..)| p[1] > y) {
                low = Some((p[1], skin, i));
            }
        }
    }
    let (y, skin, i) = low?;
    carrier(skin, i).map(|bone| (y, bone))
}

/// The bone that pulls most at a point.
fn carrier(skin: &Skin, point: usize) -> Option<usize> {
    let share = |(_, first, values): &(usize, usize, Vec<f32>)| {
        point
            .checked_sub(*first)
            .and_then(|i| values.get(i))
            .copied()
            .unwrap_or(0.0)
    };
    let most = skin
        .weights
        .iter()
        .max_by(|a, b| share(a).total_cmp(&share(b)));
    most.map(|(bone, ..)| *bone)
}

/// What a clip lets come and go again, and what is seen all the time as soon as the clip is over: the second drawing of a
/// part in another colour, for which nobody has said that it is hidden at rest.
fn never_hidden(c: &Character, clip: usize) -> Vec<String> {
    let idle = c.clip("idle").expect("looked up when the file was read");
    // What idle itself shows, [rest] does not hide.
    let by_idle = |channel| c.clips[idle].tracks.iter().any(|t| t.channel == channel);
    let tracks = c.clips[clip].tracks.iter();
    let tracks = tracks.filter(|t| clip != idle && !by_idle(t.channel));
    let open = tracks.filter_map(|track| {
        let channel = &c.channels[track.channel];
        let name = channel.name.strip_suffix(".opacity")?;
        let (first, last) = (track.values.first()?[0], track.values.last()?[0]);
        let most = track.values.iter().map(|v| v[0]).fold(0.0, f64::max);
        let comes_and_goes = first < 0.05 && last < 0.05 && most > 0.5;
        let usual = c.value(idle, track.channel, 0.0)[0];
        (comes_and_goes && usual > 0.5).then(|| name.to_string())
    });
    open.collect()
}

/// Whether a clip never leaves the pose in which the character stands.
fn is_still(c: &Character, clip: usize, standing: &Pose) -> bool {
    let first = |slot: Slot| c.channels.iter().position(|x| x.slot == slot);
    let idle = c.clip("idle").expect("looked up when the file was read");
    c.clips[clip].tracks.iter().all(|track| {
        let channel = &c.channels[track.channel];
        let usual = match channel.slot {
            Slot::Part(p) => [f64::from(u8::from(standing.shown[p])), 0.0],
            slot => c.value(idle, first(slot).unwrap_or(track.channel), 0.0),
        };
        let near = |v: &[f64; 2]| (0..2).all(|i| (v[i] - usual[i]).abs() < 0.05);
        track.values.iter().all(near)
    })
}

/// Paths that stand in an example character too, with the line of the first one.
fn taken(drawing: &str, name: &str) -> Option<(usize, String)> {
    let known: Vec<(&str, HashMap<u64, ()>)> = EXAMPLES
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            let sums = words.next().map(|id| (id, words))?;
            let read = |sum| Some((u64::from_str_radix(sum, 16).ok()?, ()));
            Some((sums.0, sums.1.filter_map(read).collect()))
        })
        .collect();
    // The examples themselves, and who begins from one under its own name on purpose.
    if known.iter().any(|(id, _)| *id == name) {
        return None;
    }
    let mut found: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (line, sum) in paths(drawing) {
        for (i, _) in known
            .iter()
            .enumerate()
            .filter(|(_, k)| k.1.contains_key(&sum))
        {
            found.entry(i).or_default().push(line);
        }
    }
    // The examples share their dust. Who has it, has it from Jalak, whose drawing `bonekit guide example` shows.
    let (i, lines) = found
        .into_iter()
        .max_by_key(|(i, lines)| (lines.len(), known[*i].0 == "jalak", usize::MAX - i))?;
    let (id, n) = (known[i].0, lines.len());
    let rights = match id {
        "_template" | "_mascot" | "_switch" | "_loader" => {
            "the template of bonekit new. Draw your own"
        }
        "raka" => {
            "raka, an example. All rights in him are reserved, so you may not use it. Draw your own"
        }
        _ => {
            let text = format!(
                "{n} of its paths are those of the example {id}, by mangerik, CC BY 4.0. Draw your own, or name where it comes from"
            );
            return Some((lines[0], text));
        }
    };
    Some((lines[0], format!("{n} of its paths are those of {rights}")))
}

/// Line and checksum of every long path. Spaces and commas do not count, because programs write them in their own way.
fn paths(drawing: &str) -> impl Iterator<Item = (usize, u64)> {
    let starts = drawing.match_indices("d=\"").filter(|(at, _)| {
        let before = drawing[..*at].chars().next_back();
        before.is_some_and(char::is_whitespace)
    });
    starts.filter_map(|(at, _)| {
        let text = drawing[at + 3..].split('"').next()?;
        let plain = text
            .bytes()
            .filter(|b| !b.is_ascii_whitespace() && *b != b',');
        // FNV-1a, 64 bits.
        let step = |sum: u64, b| (sum ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        let sum = plain.fold(0xcbf2_9ce4_8422_2325, step);
        let line = drawing[..at].matches('\n').count() + 1;
        (text.len() >= LONG_ENOUGH).then_some((line, sum))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAST: [&str; 10] = [
        "_template",
        "_mascot",
        "_switch",
        "_loader",
        "oren",
        "kirana",
        "gupala",
        "raka",
        "jalak",
        "naga",
    ];

    fn characters() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../characters")
    }

    /// Writes them anew with BONEKIT_WRITE=1, as tests/look.rs does.
    #[test]
    fn the_sums_are_those_of_the_examples() {
        let line = |id: &str| {
            let drawing = std::fs::read_to_string(characters().join(id).join("drawing.svg"));
            let mut sums: Vec<u64> = paths(&drawing.unwrap()).map(|p| p.1).collect();
            sums.sort_unstable();
            sums.dedup();
            let sums = sums.iter().map(|s| format!(" {s:016x}"));
            format!("{id}{}\n", sums.collect::<String>())
        };
        let now: String = CAST.into_iter().map(line).collect();
        if std::env::var_os("BONEKIT_WRITE").is_some() {
            let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/examples.txt");
            return std::fs::write(file, now).unwrap();
        }
        assert!(
            now == EXAMPLES,
            "run BONEKIT_WRITE=1 cargo test -p bonekit-hints"
        );
    }
}
