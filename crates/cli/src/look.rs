//! `bonekit look`: poses and clips of a character on one sheet, and the same in words for who cannot see it. Films are in
//! film.rs.

use std::fmt::Write;
use std::path::Path;
use std::sync::Arc;

use bonekit_play::{
    Character, Frame, Layer, Picture, Piece, Pose, Shape, Slot, Track, in_the_air, run, run_follow,
    run_state, run_value,
};
use kurbo::{Affine, Vec2};

use crate::{beside, drawing, film, letters};
use bonekit_hints::paint::{Canvas, View};

pub const PAPER: [u8; 4] = [0xe9, 0xee, 0xf2, 255];
const GROUND: [u8; 4] = [0xb8, 0xc4, 0xcc, 255];
const RULER: [u8; 4] = [0xd8, 0xdf, 0xe5, 255];
/// Px of one moment, and of a whole sheet across.
const USUAL_SIZE: usize = 320;
const WIDEST: usize = 1600;
const MOST_MOMENTS: usize = 50;
/// On one sheet, each in a row of its own. A sheet that is larger than `WIDEST` is shrunk by most models, and what was
/// to be seen in it is gone.
const MOST_CLIPS: usize = 4;
/// What `--clip` calls the directions of [follow].
const FOLLOW: &str = "follow";
/// How much larger a face has to be for a row of its own. Otherwise it is seen well enough already.
const LARGER: f32 = 1.5;
/// What a part of the face is called, where the face is no `[face]`. Those of the recipe are among them.
const MOUTHS: [&str; 8] = [
    "mouth", "smile", "grin", "frown", "grit", "laugh", "mulut", "senyum",
];

pub const HELP: &str = "\
bonekit look <folder of a character> [-o <picture.png>] [options]

Paints the character as a game shows it, and says in words what the picture shows. Below the words stand the hints of
bonekit check, so there is no need to run that as well. Without -o only the words.

  bonekit look hero -o hero.png                             as drawn, and every clip once
  bonekit look hero --clip walk,run,attack -o clips.png     these clips, at most 4, each in a row from beginning to end
  bonekit look hero --clip attack --moments 12 -o hit.png   one clip, closer in time
  bonekit look hero --clip idle --moments 1 --size 900 -o face.png
                                                            one moment large, to judge the face
  bonekit look light --clip state.on -o on.png              a lasting state: how it comes, holds and goes again
  bonekit look bar --clip value.fill -o fill.png            a value: its clip at numbers from 0 to 1, side by side
  bonekit look pip --clip follow -o follow.png              what follows the pointer, in up to eight directions

  --clip <name>[,<name>...]   these clips and not the whole sheet, state.<name> for a lasting state,
                              value.<name> for a value, and follow
  --moments <number>          of each clip: 8 without it, at most 50; 1 shows the moment that tells most. Of several
                              clips 5 without it, and at most as many as fit into 1600 px
  --size <px>                 of each moment, 320 without it, from 100 to 1000
  --picture                   the picture that it is made after, picture.png in its folder, and the drawing beside it,
                              large, and in how many of 100 places they look the same
  --joints                    names every joint, and adds a ruler in the units of the drawing
  --left                      facing left

  --part <id>                 one part of drawing.svg large, as the file has it, and what lies around it

A folder with drawing.svg and no character.toml is just a drawing. It is painted whole, 800 px without --size, or one
part of it with --part.

bonekit look <film.mp4 or .mov> [-o <picture.png>] [--moments <number>] [--size <px>]

Paints moments of a film with their seconds, to imitate its movement.

  --from <second>  --to <second>   this part of the film, at most 10 s

bonekit look examples -o <picture.png>

Five finished characters and ten finished things for a page, to see the finish that is expected.";

/// What is asked for.
pub struct Order<'a> {
    /// Of a character, or the file of a film.
    pub folder: &'a Path,
    pub out: Option<&'a Path>,
    /// None for the whole sheet.
    clips: Vec<&'a str>,
    pub moments: usize,
    pub size: usize,
    /// Seconds of a film.
    pub from: Option<f64>,
    pub to: Option<f64>,
    joints: bool,
    left: bool,
    /// Only the picture that it is made after, and the drawing.
    picture: bool,
    /// Only this part of the drawing, by its id.
    pub part: Option<&'a str>,
}

impl<'a> Order<'a> {
    pub fn read(words: &[&'a str]) -> Result<Order<'a>, String> {
        let (mut folder, mut out, mut clips) = (None, None, vec![]);
        let (mut moments, mut size) = (None, None);
        let (mut joints, mut left, mut picture) = (false, false, false);
        let (mut from, mut to, mut part) = (None, None, None);
        let mut words = words.iter().copied();
        while let Some(word) = words.next() {
            let mut value = || words.next().ok_or(format!("{word} needs a value after it"));
            let number = |text: &str, least: usize, most: usize| {
                let n = text.parse().ok().filter(|n| (least..=most).contains(n));
                n.ok_or(format!("{word} has to be a number from {least} to {most}"))
            };
            let second = |text: &str| {
                let n = text.parse().ok().filter(|n| (0.0..1e6).contains(n));
                n.ok_or(format!(
                    "{word} has to be a second of the film, such as 0.4"
                ))
            };
            match word {
                "-o" | "--output" => out = Some(Path::new(value()?)),
                "--clip" => {
                    for name in value()?.split(',').map(str::trim) {
                        if name.is_empty() {
                            return Err("--clip needs names, such as walk or walk,run".into());
                        }
                        if !clips.contains(&name) {
                            clips.push(name);
                        }
                    }
                }
                "--moments" => moments = Some(number(value()?, 1, MOST_MOMENTS)?),
                "--size" => size = Some(number(value()?, 100, 1000)?),
                "--from" => from = Some(second(value()?)?),
                "--to" => to = Some(second(value()?)?),
                "--joints" => joints = true,
                "--left" => left = true,
                "--picture" => picture = true,
                "--part" => part = Some(value()?),
                _ if word.starts_with('-') => return Err(format!("look does not know {word}")),
                _ if folder.is_some() => return Err("look takes one folder at a time".into()),
                _ => folder = Some(Path::new(word)),
            }
        }
        if out.is_some_and(|o| o.extension().is_none_or(|e| e != "png")) {
            return Err("the picture after -o has to end in .png".into());
        }
        let folder: &Path = folder.ok_or("look needs the folder of a character, or a film")?;
        // Two of them are as wide as a sheet may be.
        let is_film = film::is_film(folder);
        let alone = !is_film && drawing::is_alone(folder);
        let size = size.unwrap_or(if picture || alone || part.is_some() {
            WIDEST / 2
        } else {
            USUAL_SIZE
        });
        if picture && (left || !clips.is_empty()) {
            return Err("--picture shows the drawing as it is, without --clip and --left".into());
        }
        let others = joints || left || picture || !clips.is_empty() || moments.is_some();
        if part.is_some() && (is_film || others) {
            return Err("--part shows a part as it is drawn, so only --size goes with it".into());
        }
        if alone && others {
            return Err(format!(
                "this is {}. Only --part and --size go with it",
                drawing::ALONE
            ));
        }
        if is_film {
            let others = [
                ("--picture", picture),
                ("--clip", !clips.is_empty()),
                ("--joints", joints),
                ("--left", left),
            ];
            if let Some((word, _)) = others.iter().find(|o| o.1) {
                return Err(format!("{word} is for a character, and not for a film"));
            }
            if from.zip(to).is_some_and(|(from, to)| from >= to) {
                return Err("--from has to be less than --to".into());
            }
            room(moments.unwrap_or(8), size)?;
        } else if from.or(to).is_some() {
            return Err("--from and --to are for a film, and not for a character".into());
        } else if moments.is_some() && clips.is_empty() {
            return Err("--moments needs --clip, because without it every clip shows once".into());
        }
        // One row for each clip, and as wide and as high as a model sees without shrinking it.
        let fits = WIDEST / size;
        let several = clips.len() > 1;
        if clips.len() > MOST_CLIPS.min(fits) && several {
            return Err(format!(
                "{} clips are too many for one sheet at --size {size}, which has room for {}. Look at the others after it",
                clips.len(),
                MOST_CLIPS.min(fits)
            ));
        }
        if several && moments.is_some_and(|n| n > fits) {
            return Err(format!(
                "of several clips at --size {size} at most {fits} moments each fit on one sheet. For more, look at one clip"
            ));
        }
        let usual = if several { fits.min(5) } else { 8 };
        Ok(Order {
            folder,
            out,
            clips,
            moments: moments.unwrap_or(usual),
            size,
            from,
            to,
            joints,
            left,
            picture,
            part,
        })
    }
}

/// One moment of a clip, or the drawing as it is.
struct Shot {
    title: String,
    pose: Pose,
    frame: Frame,
    effects: Vec<Picture>,
    /// The game lifts it off the ground meanwhile.
    air: bool,
}

/// What the sheet says in words, and its PNG if one is asked for.
pub struct Seen {
    pub words: String,
    /// Questions about the picture. They come last, below the hints.
    pub asked: Option<String>,
    pub png: Option<Vec<u8>>,
}

/// `origin` is the point of the drawing under the character.
pub fn look(c: &Arc<Character>, origin: [f64; 2], order: &Order) -> Result<Seen, String> {
    let mut shots = vec![];
    for name in &order.clips {
        if let Some(state) = name.strip_prefix("state.").and_then(|s| c.state(s)) {
            hold(c, state, order.moments, order.left, &mut shots);
            continue;
        }
        if let Some(value) = name.strip_prefix("value.").and_then(|v| c.dial(v)) {
            dial(c, value, order.moments, order.left, &mut shots);
            continue;
        }
        if *name == FOLLOW && c.clip(name).is_none() && c.file.head.follow.is_some() {
            follow(c, order.moments, order.left, &mut shots);
            continue;
        }
        let clip = c.clip(name).ok_or_else(|| {
            let states = c.states.iter().map(|s| format!("state.{}", s.clip.name));
            let names: Vec<_> = c.clips.iter().map(|c| c.name.clone()).collect();
            let follow = c.file.head.follow.iter().map(|_| FOLLOW.to_string());
            let values = c.values.iter().map(|v| format!("value.{}", v.name));
            let names = names.into_iter().chain(states).chain(values);
            let names: Vec<_> = names.chain(follow).collect();
            format!("there is no clip \"{name}\", only {}", names.join(", "))
        })?;
        let (n, one) = (order.moments, &c.clips[clip]);
        let seconds: Vec<f64> = match n {
            1 => vec![telling(c, clip)],
            _ => {
                let parts = if one.looped { n } else { n - 1 };
                // One round of steps: over several rounds the same few moments would only come again.
                let length = c.gait(name).map_or(one.length, |(cycle, _)| cycle);
                let at = |i| length * i as f64 / parts as f64;
                (0..n).map(at).collect()
            }
        };
        play(c, clip, &seconds, order.left, &mut shots);
    }
    if order.clips.is_empty() {
        // The drawing itself always faces right.
        if !order.left {
            let mut pose = c.drawn();
            // Its face as it stands. What only a clip brings into view is not in the picture either.
            if order.picture {
                let idle = c.clip("idle").expect("looked up when the file was read");
                let standing = c.pose(idle, 0.0);
                (pose.shown, pose.face) = (standing.shown, standing.face);
                pose.seen = standing.seen;
            }
            shots.push(Shot {
                title: "as drawn".into(),
                frame: c.frame(&pose, None),
                pose,
                effects: vec![],
                air: false,
            });
        }
        for clip in (0..c.clips.len()).filter(|_| !order.picture) {
            play(c, clip, &[telling(c, clip)], order.left, &mut shots);
        }
        for state in (0..c.states.len()).filter(|_| !order.picture) {
            hold(c, state, 1, order.left, &mut shots);
        }
        if c.file.head.follow.is_some() && !order.picture {
            follow(c, 1, order.left, &mut shots);
        }
    }
    let figure = match order.clips.is_empty() && !order.left {
        true => beside::figure(order.folder).transpose(),
        false => Ok(None),
    };
    let figure = match figure {
        Ok(None) if order.picture => {
            return Err(format!(
                "there is no {} in the folder of the character",
                bonekit_core::PICTURE
            ));
        }
        Err(e) if order.picture => return Err(e),
        figure => figure.ok().flatten(),
    };
    room(shots.len() + usize::from(figure.is_some()), order.size)?;
    let mut words = words(c, origin, order, &shots);
    let faces = faces(c, order, &shots);
    if !faces.is_empty() && order.out.is_some() {
        words.push_str("The last row of the picture has the face, large.\n");
    }
    if let Some(figure) = &figure {
        let (frame, bounds) = alone(c, &shots[0]);
        let same = figure.likeness(c, &frame, bounds);
        let _ = writeln!(
            words,
            "{} and the drawing look the same in {same} of 100 places",
            bonekit_core::PICTURE
        );
    }
    let sheet = || encode(&sheet(c, origin, order, &shots, &faces, figure.as_ref()));
    Ok(Seen {
        words,
        asked: asked(c, order, &shots),
        png: order.out.map(|_| sheet()),
    })
}

/// What to ask of the picture, for whoever has changed a clip and looks at it: without that a model says that it is good.
/// It asks only for what is there. Otherwise a loader would get a mouth.
fn asked(c: &Character, order: &Order, shots: &[Shot]) -> Option<String> {
    if order.out.is_none() || order.clips.is_empty() {
        return None;
    }
    let face = c.file.head.face.as_ref();
    let mut parts = c.file.head.skins.iter().flat_map(|s| &s.parts);
    let mouth = face.is_some_and(|f| f.mouth_open.is_some() || f.mouth_closed.is_some())
        || parts.any(|part| is_mouth(&part.name));
    let seen = shots.iter().any(|s| face_at(c, &s.pose).is_some());
    let asked = [
        (
            true,
            "Does the strongest moment show what the clip is called, also to somebody who sees only the outline?",
        ),
        (
            mouth,
            if face.is_some_and(|f| !f.eyes.is_empty()) {
                "If that is a feeling, does the mouth show it too, and do the brows?"
            } else {
                "If that is a feeling, does the mouth show it too?"
            },
        ),
        (seen, "Is something over the face that should not be there?"),
        (
            c.file.head.fitted.is_none(),
            "Is a limb too long, or off the body?",
        ),
        (
            // One moment of a clip has no end to compare.
            shots.len() > order.clips.len(),
            "Does the end lead back to the beginning, if it should?",
        ),
    ];
    let asked = asked.iter().filter(|(fits, _)| *fits).map(|(_, one)| *one);
    Some(format!(
        "Before you go on, answer from the picture, in words: {} If something is wrong in what you changed, mend it and look again. Leave the rest.",
        asked.collect::<Vec<_>>().join(" ")
    ))
}

/// Some moments of a single clip with the view that shows the face large. Empty if there is no face, or if it is large.
fn faces<'s>(c: &Character, order: &Order, shots: &'s [Shot]) -> Vec<(&'s Shot, View)> {
    if order.clips.len() != 1 || shots.len() < 2 {
        return vec![];
    }
    let [columns, rows] = grid(shots.len(), order.size);
    // On a higher sheet everything would be seen smaller again.
    if (rows + 1) * order.size > WIDEST {
        return vec![];
    }
    let size = order.size as f32;
    let some = (0..columns).map(|i| &shots[(2 * i + 1) * shots.len() / (2 * columns)]);
    let some: Option<Vec<_>> = some.map(|s| Some((s, face_at(c, &s.pose)?))).collect();
    let some = some.unwrap_or_default();
    let wide = some
        .iter()
        .flat_map(|(_, [low, high])| [high[0] - low[0], high[1] - low[1]]);
    // The brows, the cheeks and the rim of the head belong to it.
    let scale = size / (wide.fold(1.0, f32::max) * 1.8);
    if scale < fit(c, shots, order.size, order.left).scale[1] * LARGER {
        return vec![];
    }
    let way = if order.left { -1.0 } else { 1.0 };
    let view = |[low, high]: [[f32; 2]; 2]| View {
        scale: [scale * way, scale],
        shift: [0, 1].map(|i| {
            let middle = (low[i] + high[i]) / 2.0;
            size / 2.0 - middle * scale * if i == 0 { way } else { 1.0 }
        }),
    };
    some.into_iter()
        .map(|(shot, at)| (shot, view(at)))
        .collect()
}

fn is_mouth(part: &str) -> bool {
    let part = part.to_lowercase();
    MOUTHS.iter().any(|mouth| part.contains(mouth))
}

/// The corners of the eyes and the mouth, which are `[face]` or parts with such a name.
fn face_at(c: &Character, pose: &Pose) -> Option<[[f32; 2]; 2]> {
    let pieces = c.pieces(pose, (Affine::IDENTITY, 1.0), &[]);
    let of_face = |p: &Piece| match p.shape {
        Shape::Picture(_) => !matches!(p.layer, Layer::Inside(_)),
        Shape::Skin(n) => c.file.head.skins[n]
            .parts
            .iter()
            .all(|part| is_mouth(&part.name) || part.name.to_lowercase().contains("eye")),
        Shape::Shadow => false,
    };
    let own: Vec<Piece> = pieces.into_iter().filter(of_face).collect();
    let mut bounds = [[f32::MAX; 2], [f32::MIN; 2]];
    for (_, at) in points(&c.draw(pose, &own)) {
        for (n, v) in at.into_iter().enumerate() {
            bounds[0][n] = bounds[0][n].min(v);
            bounds[1][n] = bounds[1][n].max(v);
        }
    }
    (bounds[0][0] < bounds[1][0]).then_some(bounds)
}

/// Whether so many moments fit on one sheet.
fn room(moments: usize, size: usize) -> Result<(), String> {
    let most = MOST_MOMENTS * USUAL_SIZE * USUAL_SIZE / (size * size);
    match size > USUAL_SIZE && moments > most {
        true => Err(format!(
            "{moments} moments are too many for --size {size}, which has room for {most}"
        )),
        false => Ok(()),
    }
}

/// A frame without the shadow, and the corners of what it shows.
fn alone(c: &Character, shot: &Shot) -> (Frame, [[f32; 2]; 2]) {
    let (mut frame, shadow) = (c.frame(&shot.pose, None), c.shadow.points.len() as u32);
    for i in frame.indices.iter_mut().filter(|i| **i < shadow) {
        *i = 0;
    }
    let mut bounds = [[f32::MAX; 2], [f32::MIN; 2]];
    for (_, at) in points(&frame).filter(|(i, _)| *i >= shadow as usize) {
        for (n, v) in at.into_iter().enumerate() {
            bounds[0][n] = bounds[0][n].min(v);
            bounds[1][n] = bounds[1][n].max(v);
        }
    }
    (frame, bounds)
}

/// The second that shows best what a clip is about: where a strike hits, where a fall ends.
fn telling(c: &Character, clip: usize) -> f64 {
    let one = &c.clips[clip];
    let action = one.action.as_ref();
    match action.and_then(|a| a.active) {
        Some([from, to]) => (from + to) / 2.0,
        None if action.is_some_and(|a| a.hold) => one.length,
        None => one.length * 0.4,
    }
}

fn play(c: &Character, clip: usize, seconds: &[f64], left: bool, shots: &mut Vec<Shot>) {
    let name = &c.clips[clip].name;
    let air = in_the_air(c, clip);
    run(c, clip, seconds, left, |second, pose, playing| {
        shots.push(Shot {
            title: format!("{name} {second:.2}"),
            frame: c.frame(pose, playing),
            pose: pose.clone(),
            effects: playing.map_or(vec![], |(clip, time)| c.effects(clip, time)),
            air,
        });
    });
}

/// A lasting state: how it comes over what stands there, holds, and goes again. A single moment shows it whole.
fn hold(c: &Arc<Character>, state: usize, moments: usize, left: bool, shots: &mut Vec<Shot>) {
    let one = &c.states[state];
    // One that only holds something has nothing more to show once it is there.
    let runs = match one.clip.tracks.iter().any(Track::moves) {
        true => one.clip.length,
        false => 0.0,
    };
    let (whole, off) = match one.clip.looped {
        true => (one.fade + 0.4 * runs, one.fade + runs),
        false => (one.fade.max(runs), one.fade.max(runs)),
    };
    let seconds: Vec<f64> = match moments {
        1 => vec![whole],
        n => (0..n)
            .map(|i| (off + one.fade) * i as f64 / (n - 1) as f64)
            .collect(),
    };
    run_state(c, state, &seconds, off, left, |second, pose| {
        shots.push(Shot {
            title: format!("state.{} {second:.2}", one.clip.name),
            frame: c.frame(pose, None),
            pose: pose.clone(),
            effects: vec![],
            air: false,
        });
    });
}

/// A value at so many numbers from 0 to 1. A single one is the middle.
fn dial(c: &Arc<Character>, value: usize, moments: usize, left: bool, shots: &mut Vec<Shot>) {
    for i in 0..moments {
        let number = match moments {
            1 => 0.5,
            n => i as f64 / (n - 1) as f64,
        };
        let pose = run_value(c, value, number, left);
        shots.push(Shot {
            title: format!("value.{} {number:.2}", c.values[value].name),
            frame: c.frame(&pose, None),
            pose,
            effects: vec![],
            air: false,
        });
    }
}

/// What each value moves through, and who gives its number.
fn valued(c: &Character) -> impl Iterator<Item = String> {
    c.values.iter().map(|v| {
        let who = match &v.name[..] {
            "scroll" => "the scrolling of the page gives its number".into(),
            name => {
                format!("a slider, a progress bar or setValue(\"{name}\", 0.5) gives its number")
            }
        };
        let still = v
            .still
            .map(|n| format!("; with reduced motion it stays at {n}"));
        format!(
            "value {} moves through the clip {}: {who}{}",
            v.name,
            c.clips[v.clip].name,
            still.unwrap_or_default()
        )
    })
}

/// What follows a point, once it has gone as far as it goes, in up to eight directions.
fn follow(c: &Arc<Character>, moments: usize, left: bool, shots: &mut Vec<Shot>) {
    let far = 1e6;
    let ways = [
        ("right", [far, 0.0]),
        ("left", [-far, 0.0]),
        ("up", [0.0, -far]),
        ("down", [0.0, far]),
        ("up right", [far, -far]),
        ("up left", [-far, -far]),
        ("down right", [far, far]),
        ("down left", [-far, far]),
    ];
    for (way, to) in ways.into_iter().take(moments) {
        let pose = run_follow(c, Vec2::new(to[0], to[1]), left);
        shots.push(Shot {
            title: format!("{FOLLOW} {way}"),
            frame: c.frame(&pose, None),
            pose,
            effects: vec![],
            air: false,
        });
    }
}

/// What follows a point, how far, and for how long.
fn following(c: &Character) -> Option<String> {
    let follow = c.file.head.follow.as_ref()?;
    let each = follow.moves.iter().map(|m| {
        let [a, b] = m.most;
        let far = match &m.channel[..] {
            "look" => return format!("eyes {a}"),
            name if name.ends_with(".pos") => format!("{name} {a:.0} {b:.0}"),
            name if b == 0.0 => format!("{name} {a} degrees"),
            name => format!("{name} {a} and {b} degrees"),
        };
        format!("{far} after {} s", m.delay)
    });
    let each: Vec<String> = each.collect();
    Some(format!(
        "follows the pointer: {}; it goes furthest from {:.0} units on, and looks ahead after {} s without movement",
        each.join(", "),
        follow.reach,
        follow.forget
    ))
}

/// Who switches the states of a file.
fn switched(c: &Character) -> Option<String> {
    let names = c.states.iter().map(|s| &s.clip.name[..]);
    let (own, set): (Vec<_>, Vec<_>) = names.partition(|n| bonekit_core::BY_ITSELF.contains(n));
    let own = (!own.is_empty()).then(|| format!("a button follows by itself: {}", own.join(" ")));
    let set = set.iter().map(|n| format!("set(\"{n}\", true)"));
    let set: Vec<String> = set.collect();
    let set = (!set.is_empty()).then(|| format!("the page or the game says: {}", set.join(" ")));
    let both: Vec<String> = own.into_iter().chain(set).collect();
    (!both.is_empty()).then(|| format!("states, {}", both.join("; ")))
}

/// What the file answers by itself, and the marks of its clips.
fn answered(c: &Character) -> Vec<String> {
    let head = &c.file.head;
    let mut events: Vec<(&str, Vec<&str>)> = vec![];
    for [event, clip] in &head.on {
        match events.iter_mut().find(|(e, _)| e == event) {
            Some((_, clips)) => clips.push(clip),
            None => events.push((event, vec![clip])),
        }
    }
    let each = |(event, clips): &(&str, Vec<&str>)| {
        let often = match *event == "seen" {
            true if head.seen_again => " each time",
            true => " once",
            false => "",
        };
        format!("{event} plays {}{often}", clips.join(", then "))
    };
    let each: Vec<String> = events.iter().map(each).collect();
    let mut out = vec![];
    if !each.is_empty() {
        out.push(format!("reactions: {}", each.join("; ")));
    }
    for clip in c.clips.iter().filter(|k| !k.marks.is_empty()) {
        let marks = clip
            .marks
            .iter()
            .map(|(at, name)| format!("{name} {at:.2}"));
        let marks: Vec<String> = marks.collect();
        out.push(format!("marks of {}: {}", clip.name, marks.join(", ")));
    }
    out
}

/// The points of a frame that can be seen: not the outer side of soft rims, and of an eye only its mask.
fn points(frame: &Frame) -> impl Iterator<Item = (usize, [f32; 2])> {
    let seen = frame
        .batches
        .iter()
        .filter(|b| !matches!(b.layer, Layer::Inside(_)));
    let corners = seen.flat_map(|b| &frame.indices[b.first as usize..(b.first + b.count) as usize]);
    let corners = corners.map(|i| (*i as usize, &frame.vertices[*i as usize]));
    corners
        .filter(|(_, v)| v.solid > 0.0)
        .map(|(i, v)| (i, v.at))
}

/// The lowest point of the character itself, without its shadow and effects. None if it shows nothing.
fn lowest(c: &Character, pose: &Pose) -> Option<i32> {
    let frame = c.frame(pose, None);
    let shadow = c.shadow.points.len();
    let body = points(&frame).filter(|(i, _)| *i >= shadow);
    let low = body.map(|(_, p)| p[1]).reduce(f32::max);
    low.map(|y| y.round() as i32)
}

/// Where the drawing reaches in a pose, from side to side and from top to bottom, in units of the drawing.
fn extent(c: &Character, origin: [f64; 2], shot: &Shot) -> String {
    let (_, [low, high]) = alone(c, shot);
    if low[0] > high[0] {
        return "nothing in view".into();
    }
    let [x, y] = [0, 1].map(|i| {
        let at = |n: f32| (f64::from(n) + origin[i]).round() as i32;
        format!("{} to {}", at(low[i]), at(high[i]))
    });
    format!("x from {x}, y from {y}")
}

/// How much is seen of what each channel lets fade.
fn faded(c: &Character, pose: &Pose) -> impl Iterator<Item = Option<f64>> {
    c.channels.iter().map(|x| match x.slot {
        Slot::Fade(i) => Some(pose.seen[i]),
        _ => None,
    })
}

fn words(c: &Character, origin: [f64; 2], order: &Order, shots: &[Shot]) -> String {
    let idle = c.clip("idle").expect("looked up when the file was read");
    let standing = lowest(c, &c.pose(idle, 0.0)).unwrap_or(0);
    let ui = c.file.head.fitted;
    let place = match ui {
        Some([x, y, w, h]) => {
            let [x, y] = [x + origin[0], y + origin[1]];
            format!("Its box is [{x}, {y}, {w}, {h}], and fills the element of a page.")
        }
        None => format!(
            "The ground is at y = {}, and standing it reaches down to y = {}.",
            origin[1],
            origin[1].round() as i32 + standing,
        ),
    };
    let mut out = format!(
        "{}{}. Numbers are units of drawing.svg. {place}\n",
        c.file.head.name,
        if order.left { ", facing left" } else { "" },
    );
    let hidden = |shot: &Shot, part: usize| !shot.pose.shown[part];
    let never: Vec<usize> = (0..c.parts.len())
        .filter(|p| shots.iter().all(|s| hidden(s, *p)))
        .collect();
    let names = |parts: &[usize]| {
        let names: Vec<_> = parts.iter().map(|p| &c.parts[*p][..]).collect();
        names.join(" ")
    };
    if !never.is_empty() {
        let _ = writeln!(out, "never in view: {}", names(&never));
    }
    if let Some(line) = switched(c) {
        let _ = writeln!(out, "{line}");
    }
    let more = valued(c).chain(answered(c)).chain(following(c));
    for line in more {
        let _ = writeln!(out, "{line}");
    }
    for shot in shots {
        let _ = write!(out, "{}: ", shot.title);
        let _ = match lowest(c, &shot.pose).map(|low| low - standing) {
            _ if ui.is_some() => write!(out, "{}", extent(c, origin, shot)),
            None => write!(out, "nothing in view"),
            _ if shot.air => write!(out, "in the air"),
            Some(low @ 3..) => write!(out, "reaches {low} lower than standing"),
            Some(-2..=2) => write!(out, "on the ground"),
            Some(low) => write!(out, "{} above the ground", -low),
        };
        let feet = c.legs.iter().zip(&shot.pose.feet);
        let lifted = feet.map(|(leg, foot)| (&leg.name, (leg.ball.y - foot.at.y).round()));
        for (name, by) in lifted.filter(|(_, by)| *by >= 5.0 && !shot.air) {
            let _ = write!(out, ", foot {name} {by} up");
        }
        let gone = |p: &usize| hidden(shot, *p) && !never.contains(p);
        let gone: Vec<usize> = (0..c.parts.len()).filter(gone).collect();
        if !gone.is_empty() {
            let _ = write!(out, ", hidden: {}", names(&gone));
        }
        for (channel, seen) in c.channels.iter().zip(faded(c, &shot.pose)) {
            if let Some(seen) = seen.filter(|s| *s < 0.995) {
                let _ = write!(out, ", {} {seen:.2}", channel.name);
            }
        }
        for e in &shot.effects {
            let _ = write!(out, ", effect {}", c.file.head.effects[e.effect].name);
        }
        out.push('\n');
        if order.joints {
            for (bone, at) in c.file.head.bones.iter().zip(joints(c, shot)) {
                let [x, y] = [at.x + origin[0], at.y + origin[1]].map(|n| n.round() as i32);
                let _ = write!(out, "  {} [{x}, {y}]", bone.name);
            }
            out.push('\n');
        }
    }
    out
}

/// Where each joint is, counted from the point under the character.
fn joints(c: &Character, shot: &Shot) -> Vec<Vec2> {
    let placed = c.placed(&shot.pose);
    placed.iter().map(|m| m.translation()).collect()
}

fn sheet(
    c: &Character,
    origin: [f64; 2],
    order: &Order,
    shots: &[Shot],
    faces: &[(&Shot, View)],
    figure: Option<&beside::Figure>,
) -> Canvas {
    let size = order.size;
    // The picture comes first.
    let more = usize::from(figure.is_some());
    // Of several clips each has its row, and is as large as it would be alone.
    let row = if order.clips.len() > 1 {
        order.moments
    } else {
        shots.len()
    };
    let [columns, rows] = match order.clips.len() {
        0 | 1 => grid(shots.len() + more, size),
        clips => [row, clips],
    };
    let more_rows = usize::from(!faces.is_empty());
    let mut out = Canvas::new([size * columns, size * (rows + more_rows)], PAPER);
    let views: Vec<View> = shots
        .chunks(row)
        .map(|shots| fit(c, shots, size, order.left))
        .collect();
    if let Some(figure) = figure {
        let (_, bounds) = alone(c, &shots[0]);
        let mut one = figure.beside(size, bounds, views[0]);
        letters::write(&mut one, [8, 8], "the picture", 2);
        out.put(&one, [0, 0]);
    }
    for (i, shot) in shots.iter().enumerate() {
        let view = views[i / row];
        let i = i + more;
        let mut one = Canvas::new([size; 2], PAPER);
        if order.joints {
            ruler(&mut one, origin, view);
        }
        match c.file.head.fitted {
            Some(fitted) => frame(&mut one, view, fitted),
            None => {
                let ground = view.shift[1] as i32;
                (0..size as i32).for_each(|x| one.set(x, ground, GROUND));
            }
        }
        one.draw(c, &shot.frame, view);
        if order.joints {
            pins(&mut one, c, shot, view);
        }
        letters::write(&mut one, [8, 8], &shot.title, 2);
        out.put(&one, [i % columns * size, i / columns * size]);
    }
    for (i, (shot, view)) in faces.iter().enumerate() {
        let mut one = Canvas::new([size; 2], PAPER);
        one.draw(c, &shot.frame, *view);
        letters::write(&mut one, [8, 8], &format!("{} face", shot.title), 2);
        out.put(&one, [i * size, rows * size]);
    }
    out
}

/// Columns and rows for so many moments of this width.
pub fn grid(moments: usize, wide: usize) -> [usize; 2] {
    // Full rows look better than an odd rest, but a sheet that is much higher than wide would be shrunk.
    let most = (WIDEST / wide).clamp(1, 5);
    let least = if moments < 10 { 3 } else { 4 };
    let full = (least..=most).rev().find(|n| moments.is_multiple_of(*n));
    let columns = full.unwrap_or(most).min(moments);
    [columns, moments.div_ceil(columns)]
}

/// The box of a drawn thing: what fills the element of a page.
pub fn frame(one: &mut Canvas, view: View, [x, y, w, h]: [f64; 4]) {
    let corner = |x: f64, y: f64| view.pixel([x as f32, y as f32]).map(|n| n as i32);
    let (a, b) = (corner(x, y), corner(x + w, y + h));
    for x in a[0].min(b[0])..=a[0].max(b[0]) {
        [a[1], b[1]].into_iter().for_each(|y| one.set(x, y, GROUND));
    }
    for y in a[1]..=b[1] {
        [a[0], b[0]].into_iter().for_each(|x| one.set(x, y, GROUND));
    }
}

/// One view for all moments, in which everything that any of them shows has room.
fn fit(c: &Character, shots: &[Shot], size: usize, left: bool) -> View {
    let way = if left { -1.0 } else { 1.0 };
    let [x, y, w, h] = c.file.head.fitted.unwrap_or_default().map(|n| n as f32);
    let (mut low, mut high) = ([x, y], [x + w, y + h]);
    for (_, [x, y]) in shots.iter().flat_map(|s| points(&s.frame)) {
        for (i, n) in [x * way, y].into_iter().enumerate() {
            low[i] = low[i].min(n);
            high[i] = high[i].max(n);
        }
    }
    let size = size as f32;
    // The title needs a line at the top.
    let (top, rim) = (26.0, size * 0.04);
    let across = (size - 2.0 * rim) / (high[0] - low[0]).max(1.0);
    let scale = across.min((size - top - rim) / (high[1] - low[1]).max(1.0));
    View {
        scale: [scale * way, scale],
        shift: [
            size / 2.0 - (low[0] + high[0]) / 2.0 * scale,
            size - rim - high[1] * scale,
        ],
    }
}

/// Lines at round numbers of the drawing, which are written at the left and at the lower edge.
fn ruler(one: &mut Canvas, origin: [f64; 2], view: View) {
    let (size, k) = (one.size[0] as i32, letter_size(one));
    let steps = [10, 20, 50, 100, 200, 500, 1000, 2000];
    let wide = steps
        .into_iter()
        .find(|s| *s as f32 * view.scale[1] >= 56.0);
    let step = wide.unwrap_or(5000);
    for axis in [0, 1] {
        let (scale, shift) = (view.scale[axis], view.shift[axis]);
        let drawing = |pixel: f32| f64::from((pixel - shift) / scale) + origin[axis];
        let ends = [drawing(0.0), drawing(size as f32)].map(|n| (n / f64::from(step)) as i32);
        for n in ends[0].min(ends[1])..=ends[0].max(ends[1]) {
            let value = n * step;
            let at = ((f64::from(value) - origin[axis]) as f32 * scale + shift) as i32;
            let place = |along| if axis == 0 { [at, along] } else { [along, at] };
            for [x, y] in (0..size).map(place) {
                one.set(x, y, RULER);
            }
            let text = value.to_string();
            match axis {
                0 => letters::write(one, [at + 2, size - 6 * k], &text, k),
                _ if at > 26 => letters::write(one, [2, at + 2], &text, k),
                _ => {}
            }
        }
    }
}

/// Every joint with its name, which moves down while it would cover another name or a pin.
fn pins(one: &mut Canvas, c: &Character, shot: &Shot, view: View) {
    let k = letter_size(one);
    let at = joints(c, shot).into_iter().map(|p| {
        let p = view.pixel([p.x as f32, p.y as f32]);
        p.map(|n| n as i32)
    });
    let at: Vec<[i32; 2]> = at.collect();
    let mut taken: Vec<_> = at.iter().map(|p| (p.map(|n| n - 4), [9, 9])).collect();
    for (bone, at) in c.file.head.bones.iter().zip(&at) {
        let room = letters::room(&bone.name, k);
        let mut to = [at[0] + 5 + 2 * k, at[1] - 2 * k];
        let meets = |to: [i32; 2], (other, size): &([i32; 2], [i32; 2])| {
            (0..2).all(|i| to[i] < other[i] + size[i] + 2 * k && other[i] < to[i] + room[i] + 2 * k)
        };
        while let Some((other, size)) = taken.iter().find(|t| meets(to, t)) {
            to[1] = other[1] + size[1] + 2 * k;
        }
        taken.push((to, room));
        letters::label(one, to, &bone.name, k);
    }
    at.into_iter().for_each(|at| letters::pin(one, at));
}

fn letter_size(one: &Canvas) -> i32 {
    if one.size[0] >= 600 { 2 } else { 1 }
}

pub fn encode(c: &Canvas) -> Vec<u8> {
    let mut out = vec![];
    let mut encoder = png::Encoder::new(&mut out, c.size[0] as u32, c.size[1] as u32);
    encoder.set_color(png::ColorType::Rgb);
    let pixels: Vec<u8> = c.pixels.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let written = encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(&pixels));
    written.expect("a picture in memory can always be written");
    out
}
