//! The pose of a character at one moment of a clip.

use std::sync::OnceLock;

use kurbo::{Affine, Vec2};
use libm::{acos, atan2, cos, fabs, floor, pow, sin};

use crate::calm::{calm_clips, calm_state};
use crate::clip::{Clip, Track, Two, lerp};
use crate::file::{ClipHead, File, Mesh, Pair, Step, Value};
use crate::gaze::Heed;
use crate::value::Dial;

pub const DEGREE: f64 = std::f64::consts::PI / 180.0;

/// A bone or a foot against what it hangs on.
#[derive(Clone, Copy, Debug)]
pub struct Local {
    pub angle: f64,
    pub at: Vec2,
    pub scale: Vec2,
}

impl Local {
    pub fn matrix(&self) -> Affine {
        let (s, c) = (sin(self.angle), cos(self.angle));
        let (x, y) = (self.scale.x, self.scale.y);
        Affine::new([c * x, s * x, -s * y, c * y, self.at.x, self.at.y])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Property {
    Angle,
    At,
    Scale,
}

/// What a channel moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    Bone(usize, Property),
    Foot(usize, Property),
    /// look, lid, lid_bend, brow, mouth, pupil
    Face(usize),
    Part(usize),
    /// How much is seen of a bone or a part and of everything that rides on it.
    Fade(usize),
}

pub struct Channel {
    pub name: String,
    pub slot: Slot,
    pub rest: Two,
    /// Whether its values are pairs.
    pub two: bool,
    /// Keeps following the steps while a one-shot plays on the move.
    pub lower: bool,
}

pub struct Leg {
    pub name: String,
    pub bones: [usize; 3],
    pub ball: Vec2,
    upper: Vec2,
    lower: Vec2,
    foot: Vec2,
    bend: f64,
    walk: Step,
    run: Step,
}

impl Leg {
    /// The numbers of its step on the way from a walk, 0, to a run, 1.
    pub(crate) fn between(&self, run: f64) -> Step {
        let mix = |of: fn(&Step) -> f64| lerp(of(&self.walk), of(&self.run), run);
        Step {
            phase: mix(|s| s.phase),
            lift: mix(|s| s.lift),
            roll: mix(|s| s.roll),
            toe: mix(|s| s.toe),
            heel: mix(|s| s.heel),
        }
    }
}

pub struct Skin {
    pub mesh: Mesh,
    /// Bone, first point, weights.
    pub weights: Vec<(usize, usize, Vec<f32>)>,
    /// The part that can be hidden, if this is one.
    pub switch: Option<usize>,
}

pub struct Chain {
    pub bones: Vec<usize>,
    /// From each bone to the next one, or to the tip.
    pub tips: Vec<Vec2>,
    pub stiffness: f64,
    pub damping: f64,
    pub drag: f64,
    pub limit: f64,
}

pub struct Character {
    pub file: File,
    pub parents: Vec<Option<usize>>,
    /// Places in the drawing, counted from the point under the character.
    pub joints: Vec<Vec2>,
    pub channels: Vec<Channel>,
    pub clips: Vec<Clip>,
    pub states: Vec<State>,
    /// The numbers that pick the moment in a clip.
    pub values: Vec<Dial>,
    /// The clips that answer each of `EVENTS`, in turn.
    pub(crate) on: [Vec<usize>; 4],
    /// How it follows a point. Without eyes and without `follow` in the file it cannot.
    pub heed: Option<Heed>,
    pub legs: Vec<Leg>,
    pub chains: Vec<Chain>,
    pub skins: Vec<Skin>,
    pub pictures: Vec<(String, Mesh)>,
    pub shadow: Mesh,
    /// RGBA of every colour, as wide and high as `file.head.atlas` says.
    pub colors: Vec<u8>,
    /// The corners of everything that follows bones, as it was drawn.
    pub bounds: [[f32; 2]; 2],
    /// Parts that can be shown and hidden.
    pub parts: Vec<String>,
    /// How many bones and parts can fade.
    pub(crate) fades: usize,
    /// Bones that exchange what they do while it faces left.
    pub(crate) pairs: Vec<[usize; 2]>,
    /// A part, and the one drawn in its place while it faces left.
    pub(crate) twins: Vec<(usize, Option<usize>)>,
    /// The clips of reduced motion, made when they are first needed.
    calm: OnceLock<Vec<Clip>>,
}

/// Something that holds for as long as it is on, such as a hover. It lies over `idle` and under every one-shot.
pub struct State {
    /// Its name, its tracks and how they repeat. It is never played as a clip.
    pub clip: Clip,
    /// Seconds until it is seen whole, and until it is gone.
    pub fade: f64,
    /// The same without movement, for reduced motion.
    pub(crate) calm: Clip,
}

#[derive(Clone)]
pub struct Pose {
    pub bones: Vec<Local>,
    pub feet: Vec<Local>,
    pub look: Vec2,
    /// lid, lid_bend, brow, mouth, pupil
    pub face: [f64; 5],
    pub shown: Vec<bool>,
    /// How much is seen of what each `Slot::Fade` stands for, from 0 to 1.
    pub seen: Vec<f64>,
}

impl Pose {
    /// Between two ticks, for screens that are faster and for slow motion.
    pub fn towards(&self, next: &Pose, t: f64) -> Pose {
        let turn = std::f64::consts::TAU;
        let local = |(a, b): (&Local, &Local)| {
            let by = b.angle - a.angle;
            Local {
                // The short way round: a solved leg may jump by a whole turn.
                angle: a.angle + (by - turn * libm::round(by / turn)) * t,
                at: a.at.lerp(b.at, t),
                scale: a.scale.lerp(b.scale, t),
            }
        };
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Pose {
            bones: self.bones.iter().zip(&next.bones).map(local).collect(),
            feet: self.feet.iter().zip(&next.feet).map(local).collect(),
            look: self.look.lerp(next.look, t),
            face: std::array::from_fn(|i| mix(self.face[i], next.face[i])),
            shown: self.shown.clone(),
            seen: self
                .seen
                .iter()
                .zip(&next.seen)
                .map(|(a, b)| mix(*a, *b))
                .collect(),
        }
    }
}

pub fn vec(p: Pair) -> Vec2 {
    Vec2::new(p[0], p[1])
}

/// What a file can answer by itself, see "Reactions" in docs/runtime-spec.md.
pub const EVENTS: [&str; 4] = ["click", "double_click", "hold", "seen"];
const FACE: [&str; 6] = ["look", "lid", "lid_bend", "brow", "mouth", "pupil"];

impl Character {
    /// Looks up every name once, so a file that reads can also be drawn.
    pub fn read(bytes: &[u8]) -> Result<Character, String> {
        let file = File::read(bytes)?;
        let head = &file.head;
        let missing = |kind: &str, name: &str| format!("is damaged: it has no {kind} \"{name}\"");
        let bone = |name: &str| {
            let found = head.bones.iter().position(|b| b.name == name);
            found.ok_or_else(|| missing("bone", name))
        };
        let (mut parents, mut joints) = (vec![], Vec::<Vec2>::new());
        for b in &head.bones {
            let parent = b.parent.as_deref().map(bone).transpose()?;
            let from = match parent {
                Some(p) => *joints.get(p).ok_or_else(|| missing("bone", &b.name))?,
                None => Vec2::ZERO,
            };
            joints.push(vec(b.position) + from);
            parents.push(parent);
        }
        let (mut parts, mut fades, mut channels) = (vec![], 0, vec![]);
        for c in &head.channels {
            let property = match &c.property[..] {
                "rotation" => Property::Angle,
                "position" => Property::At,
                _ => Property::Scale,
            };
            let place = |found: Option<usize>| found.ok_or_else(|| missing(&c.kind, &c.target));
            let slot = match &c.kind[..] {
                "bone" => Slot::Bone(bone(&c.target)?, property),
                "leg" => {
                    let leg = head.legs.iter().position(|l| l.name == c.target);
                    Slot::Foot(place(leg)?, property)
                }
                "face" => Slot::Face(place(FACE.iter().position(|f| *f == c.target))?),
                "fade" => {
                    fades += 1;
                    Slot::Fade(fades - 1)
                }
                _ => {
                    parts.push(c.target.clone());
                    Slot::Part(parts.len() - 1)
                }
            };
            let (rest, two) = match c.rest {
                Value::One(x) => ([x, 0.0], false),
                Value::Two(p) => (p, true),
            };
            channels.push(Channel {
                lower: head.lower.contains(&c.name),
                name: c.name.clone(),
                slot,
                rest,
                two,
            });
        }
        let read = |c: &ClipHead| -> Result<Clip, String> {
            let mut tracks = vec![];
            for t in &c.tracks {
                let channel = channels.iter().position(|x| x.name == t.channel);
                let channel = channel.ok_or_else(|| missing("channel", &t.channel))?;
                let long = |s| -> Result<Vec<f64>, String> {
                    Ok(file.floats(s)?.into_iter().map(f64::from).collect())
                };
                let easing = t.easing.map(long).transpose()?;
                let track = Track::new(channel, long(t.times)?, &long(t.values)?, easing);
                tracks.push(track.ok_or("is damaged")?);
            }
            Ok(Clip {
                name: c.name.clone(),
                length: c.length,
                looped: c.looped,
                action: c.action.clone(),
                tracks,
                marks: c.marks.clone(),
            })
        };
        let mut clips = vec![];
        for c in &head.clips {
            clips.push(read(c)?);
        }
        let mut states = vec![];
        for s in &head.states {
            let clip = read(s)?;
            states.push(State {
                calm: calm_state(&clip),
                clip,
                fade: s.fade,
            });
        }
        if !clips.iter().any(|c| c.name == "idle") {
            return Err(missing("clip", "idle"));
        }
        let mut on = <[Vec<usize>; 4]>::default();
        for [event, name] in &head.on {
            let event = EVENTS.iter().position(|e| e == event);
            let clip = clips.iter().position(|c| c.name == *name);
            let (event, clip) = event.zip(clip).ok_or_else(|| missing("clip", name))?;
            on[event].push(clip);
        }
        let mut values = vec![];
        for v in &head.values {
            let clip = clips.iter().position(|c| c.name == v.clip);
            values.push(Dial {
                name: v.name.clone(),
                clip: clip.ok_or_else(|| missing("clip", &v.clip))?,
                ease: v.ease,
                still: v.still,
            });
        }
        let heed = match &head.follow {
            Some(follow) => Some(Heed::read(follow, &channels)?),
            None => Heed::plain(head, &channels),
        };
        let mut legs = vec![];
        for l in &head.legs {
            let bones = [bone(&l.bones[0])?, bone(&l.bones[1])?, bone(&l.bones[2])?];
            let [a, b, c] = bones.map(|i| joints[i]);
            legs.push(Leg {
                name: l.name.clone(),
                bones,
                ball: vec(l.ball),
                upper: b - a,
                lower: c - b,
                foot: vec(l.ball) - c,
                bend: l.bend,
                walk: l.walk,
                run: l.run,
            });
        }
        let mut chains = vec![];
        for c in &head.chains {
            let bones: Vec<usize> = c.bones.iter().map(|b| bone(b)).collect::<Result<_, _>>()?;
            let next = bones[1..].iter().map(|b| joints[*b]).chain([vec(c.tip)]);
            chains.push(Chain {
                tips: next.zip(&bones).map(|(to, b)| to - joints[*b]).collect(),
                bones,
                stiffness: c.stiffness,
                damping: c.damping,
                drag: c.drag,
                limit: c.limit,
            });
        }
        let part = |name: &str| parts.iter().position(|p| p == name);
        let mut skins = vec![];
        for s in &head.skins {
            let mesh = file.mesh(&s.mesh)?;
            let mut weights = vec![];
            for w in &s.weights {
                let values = file.floats(w.values)?;
                if w.first + values.len() > mesh.points.len() {
                    return Err("is damaged".into());
                }
                weights.push((bone(&w.bone)?, w.first, values));
            }
            let switch = s.parts.first().and_then(|p| part(&p.name));
            skins.push(Skin {
                mesh,
                weights,
                switch,
            });
        }
        let mut pictures = vec![];
        for p in &head.pictures {
            pictures.push((p.name.clone(), file.mesh(&p.mesh)?));
        }
        let picture = |name: &String| match pictures.iter().any(|p| p.0 == *name) {
            true => Ok(()),
            false => Err(missing("picture", name)),
        };
        for name in head.effects.iter().flat_map(|e| &e.frames) {
            picture(name)?;
        }
        if let Some(face) = &head.face {
            bone(&face.bone)?;
            face.parts.iter().try_for_each(|p| picture(&p.name))?;
            for e in &face.eyes {
                let layers = [
                    &e.mask, &e.white, &e.iris, &e.pupil, &e.glint, &e.lid, &e.lid_low, &e.brow,
                ];
                layers.into_iter().try_for_each(picture)?;
            }
        }
        let (mut pairs, mut twins) = (vec![], vec![]);
        for [a, b] in &head.facing_left.bones {
            pairs.push([bone(a)?, bone(b)?]);
        }
        for (a, b) in &head.facing_left.parts {
            if let Some(a) = part(a) {
                twins.push((a, b.as_deref().and_then(part)));
            }
        }
        let face = head.face.as_ref();
        let face = face.map_or(0, |f| f.eyes.len() + f.parts.len());
        let rows = 1 + skins.len() + pictures.len() + face + fades;
        if fades > 0 && file.bytes(head.fades)?.len() != rows * (fades + 1) {
            return Err("is damaged".into());
        }
        let atlas = &head.atlas;
        let colors = file.bytes(atlas.pixels)?.to_vec();
        if colors.len() as u64 != 4 * u64::from(atlas.width) * u64::from(atlas.height) {
            return Err("is damaged".into());
        }
        Ok(Character {
            bounds: bounds(&skins),
            colors,
            shadow: file.mesh(&head.shadow.mesh)?,
            parents,
            joints,
            channels,
            clips,
            states,
            values,
            on,
            heed,
            legs,
            chains,
            skins,
            pictures,
            parts,
            fades,
            pairs,
            twins,
            calm: OnceLock::new(),
            file,
        })
    }

    /// It stands where it is put and plays clips. It does not walk, jump or fight.
    pub fn is_mascot(&self) -> bool {
        self.file.head.kind == "mascot"
    }

    pub(crate) fn calm(&self) -> &[Clip] {
        self.calm.get_or_init(|| calm_clips(self))
    }

    pub fn clip(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }

    pub fn state(&self, name: &str) -> Option<usize> {
        self.states.iter().position(|s| s.clip.name == name)
    }

    pub fn dial(&self, name: &str) -> Option<usize> {
        self.values.iter().position(|v| v.name == name)
    }

    pub fn bone(&self, name: &str) -> Option<usize> {
        self.file.head.bones.iter().position(|b| b.name == name)
    }

    /// Everything as it is when no clip moves it.
    pub fn rest(&self) -> Pose {
        let local = |at| Local {
            angle: 0.0,
            at,
            scale: Vec2::new(1.0, 1.0),
        };
        let from = |p: &Option<usize>| p.map_or(Vec2::ZERO, |p| self.joints[p]);
        let hung = self.parents.iter().zip(&self.joints);
        let mut pose = Pose {
            bones: hung.map(|(p, at)| local(*at - from(p))).collect(),
            feet: self.legs.iter().map(|l| local(l.ball)).collect(),
            look: Vec2::ZERO,
            face: [0.0; 5],
            shown: vec![true; self.parts.len()],
            seen: vec![1.0; self.fades],
        };
        for c in &self.channels {
            self.set(&mut pose, c.slot, c.rest, 1.0);
        }
        pose
    }

    /// As it was drawn: every bone straight and every part in view, but not what only shows facing left.
    pub fn drawn(&self) -> Pose {
        let mut pose = self.rest();
        for (i, (bone, at)) in pose.bones.iter_mut().zip(&self.joints).enumerate() {
            let from = self.parents[i].map_or(Vec2::ZERO, |p| self.joints[p]);
            *bone = Local {
                angle: 0.0,
                at: *at - from,
                scale: Vec2::new(1.0, 1.0),
            };
        }
        pose.seen.fill(1.0);
        for part in self.skins.iter().filter_map(|s| s.switch) {
            pose.shown[part] = !self.twins.iter().any(|t| t.1 == Some(part));
        }
        pose
    }

    /// Stands a foot on its ball, with the heel lifted by `angle`.
    pub fn lift_heel(&self, pose: &mut Pose, leg: usize, angle: f64) {
        pose.feet[leg].angle += angle;
        let foot = pose.feet[leg];
        self.bend_leg(pose, leg, foot);
    }

    /// The value of a channel in a clip by itself. One-shots lie over the first moment of idle.
    pub fn value(&self, clip: usize, channel: usize, time: f64) -> Two {
        let at = |clip: &Clip, time| {
            let track = clip.tracks.iter().find(|t| t.channel == channel);
            track.map(|t| t.at(time, clip.length, clip.looped))
        };
        let this = &self.clips[clip];
        let idle = || {
            let idle = self.clip("idle").filter(|_| this.action.is_some());
            idle.and_then(|i| at(&self.clips[i], 0.0))
        };
        let rest = self.channels[channel].rest;
        at(this, time).or_else(idle).unwrap_or(rest)
    }

    /// Moves one thing towards a value as clips give it, all the way if `weight` is 1.
    pub fn set(&self, pose: &mut Pose, slot: Slot, v: Two, weight: f64) {
        let mix = |old: &mut f64, new: f64| *old += (new - *old) * weight;
        let local = |now: &mut Local, home: Vec2, property| match property {
            Property::Angle => mix(&mut now.angle, v[0] * DEGREE),
            Property::At => {
                mix(&mut now.at.x, home.x + v[0]);
                mix(&mut now.at.y, home.y + v[1]);
            }
            Property::Scale => {
                mix(&mut now.scale.x, v[0]);
                mix(&mut now.scale.y, v[1]);
            }
        };
        match slot {
            Slot::Bone(i, p) => {
                let from = self.parents[i].map_or(Vec2::ZERO, |p| self.joints[p]);
                local(&mut pose.bones[i], self.joints[i] - from, p);
            }
            Slot::Foot(i, p) => local(&mut pose.feet[i], self.legs[i].ball, p),
            Slot::Face(0) => {
                mix(&mut pose.look.x, v[0]);
                mix(&mut pose.look.y, v[1]);
            }
            Slot::Face(i) => mix(&mut pose.face[i - 1], v[0]),
            Slot::Part(i) => pose.shown[i] = v[0] > 0.5,
            Slot::Fade(i) => mix(&mut pose.seen[i], v[0]),
        }
    }

    /// Lays a clip over a pose. `weight` tells how strongly each channel follows.
    pub(crate) fn lay(
        &self,
        pose: &mut Pose,
        clip: &Clip,
        time: f64,
        weight: impl Fn(&Channel) -> f64,
    ) {
        for t in &clip.tracks {
            let channel = &self.channels[t.channel];
            let value = t.at(time, clip.length, clip.looped);
            self.set(pose, channel.slot, value, weight(channel));
        }
    }

    /// A clip by itself: looping clips alone, one-shots at full strength over the first moment of idle.
    /// Without what depends on the moments before: chains that swing and feet that hold their place.
    pub fn pose(&self, clip: usize, time: f64) -> Pose {
        self.pose_with(clip, time, &[])
    }

    /// The same with some channels held at a value, as while a hand moves them.
    pub fn pose_with(&self, clip: usize, time: f64, held: &[(usize, Two)]) -> Pose {
        let clip = &self.clips[clip];
        let mut pose = self.rest();
        if clip.action.is_some() {
            let idle = &self.clips[self.clip("idle").expect("looked up when the file was read")];
            self.lay(&mut pose, idle, 0.0, |_| 1.0);
        }
        self.finish(pose, clip, time, held)
    }

    /// A lasting state by itself, seen whole, over the first moment of idle.
    pub fn state_pose(&self, state: usize, time: f64) -> Pose {
        let mut pose = self.rest();
        let idle = &self.clips[self.clip("idle").expect("looked up when the file was read")];
        self.lay(&mut pose, idle, 0.0, |_| 1.0);
        self.finish(pose, &self.states[state].clip, time, &[])
    }

    /// As it stands once everything that follows has gone as far as it goes, in one direction. Its length is at most 1.
    pub fn follow_pose(&self, aim: Vec2) -> Pose {
        let idle = self.clip("idle").expect("looked up when the file was read");
        let mut pose = self.pose(idle, 0.0);
        if let Some(heed) = &self.heed {
            heed.lay(&mut pose, &vec![[aim.x, aim.y, 1.0]; heed.moves.len()], 0.0);
        }
        for i in 0..self.legs.len() {
            let foot = pose.feet[i];
            self.bend_leg(&mut pose, i, foot);
        }
        pose
    }

    fn finish(&self, mut pose: Pose, clip: &Clip, time: f64, held: &[(usize, Two)]) -> Pose {
        self.lay(&mut pose, clip, time, |_| 1.0);
        for (channel, value) in held {
            self.set(&mut pose, self.channels[*channel].slot, *value, 1.0);
        }
        if let Some((cycle, _)) = self.gait(&clip.name) {
            let run = f64::from(u8::from(clip.name == "run"));
            self.take_steps(&mut pose, time / cycle, run, 1.0);
        }
        for i in 0..self.legs.len() {
            let foot = pose.feet[i];
            self.bend_leg(&mut pose, i, foot);
        }
        self.sides(&mut pose, false);
        pose
    }

    /// Seconds per cycle of steps and units per second, for the clips that walk.
    pub fn gait(&self, clip: &str) -> Option<(f64, f64)> {
        let g = match clip {
            "walk" => &self.file.head.gaits.walk,
            "run" => &self.file.head.gaits.run,
            _ => return None,
        };
        Some((g.cycle, g.stride / (g.duty * g.cycle)))
    }

    /// `run` goes from 0 for a walk to 1 for a run, `amount` from 0 for standing to 1.
    pub(crate) fn take_steps(&self, pose: &mut Pose, phase: f64, run: f64, amount: f64) {
        for (leg, foot) in self.legs.iter().zip(&mut pose.feet) {
            let (at, turn) = self.step(leg, phase, run);
            foot.at += at * amount;
            foot.angle += turn * amount;
        }
    }

    /// The units of the drawing that a whole cycle of steps covers.
    pub(crate) fn cycle_length(&self, run: f64) -> f64 {
        let gaits = &self.file.head.gaits;
        let whole = |g: &crate::file::Gait| g.stride / g.duty;
        lerp(whole(&gaits.walk), whole(&gaits.run), run)
    }

    /// Where the steps put a foot, as an offset from standing, and how far it is rolled.
    fn step(&self, leg: &Leg, phase: f64, run: f64) -> (Vec2, f64) {
        let gaits = &self.file.head.gaits;
        let g = leg.between(run);
        let duty = lerp(gaits.walk.duty, gaits.run.duty, run);
        let stride = self.cycle_length(run) * duty;
        let p = phase - g.phase;
        let p = p - floor(p);
        let q = (p - duty) / (1.0 - duty);
        let pi = std::f64::consts::PI;
        let roll = if p < duty {
            g.roll * smoothstep(0.62, 1.0, p / duty)
                - g.toe * (1.0 - smoothstep(0.0, 0.14, p / duty))
        } else {
            let from = g.roll + 18.0 * sin(pi * (q * 2.0).min(1.0));
            from + (-g.toe - from) * smoothstep(0.15, 1.0, q)
        };
        // While the toes are up the foot turns on its heel, so the ball rides higher.
        let heel = g.heel * sin(DEGREE * (-roll).max(0.0));
        if p < duty {
            let at = Vec2::new(stride * (0.5 - p / duty), -heel);
            return (at, roll * DEGREE);
        }
        // The swing starts and ends at ground speed, so there is no slide and no pop at contact.
        let slope = -stride * (1.0 - duty) / duty;
        let (q2, q3) = (q * q, q * q * q);
        let x = (2.0 * q3 - 3.0 * q2 + 1.0) * -stride / 2.0
            + (q3 - 2.0 * q2 + q) * slope
            + (3.0 * q2 - 2.0 * q3) * stride / 2.0
            + (q3 - q2) * slope;
        let y = -g.lift * sin(pi * pow(q, 0.85)) - heel;
        (Vec2::new(x, y), roll * DEGREE)
    }

    /// Every bone in the space of the drawing, from the point under the character.
    pub fn placed(&self, pose: &Pose) -> Vec<Affine> {
        let mut out: Vec<Affine> = Vec::with_capacity(pose.bones.len());
        for (b, parent) in pose.bones.iter().zip(&self.parents) {
            let own = b.matrix();
            out.push(parent.map_or(own, |p| out[p] * own));
        }
        out
    }

    /// One bone in that space.
    pub fn place(&self, pose: &Pose, bone: usize) -> Affine {
        let own = pose.bones[bone].matrix();
        self.parents[bone].map_or(own, |p| self.place(pose, p) * own)
    }

    /// Two-bone IK up to the ankle, then the foot bone points at the ball of the foot.
    /// Solved in the space of the parent bone, so squash and stretch above it just works.
    pub(crate) fn bend_leg(&self, pose: &mut Pose, i: usize, foot: Local) {
        let leg = &self.legs[i];
        let [u, l, f] = leg.bones;
        let above = self.parents[u].map_or(Affine::IDENTITY, |p| self.place(pose, p));
        let to_parent = above.inverse();
        let inside = |p: Vec2| (to_parent * p.to_point()).to_vec2();
        let ball = inside(foot.at);
        // Its scale from 1 to -1 turns foot and knee from pointing forward to pointing back, never seen edge on.
        let way = if pose.feet[i].scale.x >= 0.0 {
            1.0
        } else {
            -1.0
        };
        let yaw = way * fabs(pose.feet[i].scale.x).max(0.6);
        let foot_vec = Vec2::new(leg.foot.x * yaw, leg.foot.y);
        let ankle = inside(foot.at - turned(foot_vec, foot.angle));
        let (a, b) = (leg.upper, leg.lower);
        let reach = ankle - pose.bones[u].at;
        let longest = (a.hypot() + b.hypot()) * 0.985;
        let stretch = (reach.hypot() / longest).clamp(1.0, 1.35);
        let (la, lb) = (a.hypot() * stretch, b.hypot() * stretch);
        let d = reach.hypot().max(fabs(la - lb) + 8.0).min(la + lb - 0.01);
        let corner = ((la * la + d * d - lb * lb) / (2.0 * la * d)).clamp(-1.0, 1.0);
        let bend = atan2(reach.y, reach.x) + leg.bend * yaw * acos(corner);
        let knee = turned(Vec2::new(la, 0.0), bend);
        let thigh = between(a, knee);
        pose.bones[u].angle = thigh;
        pose.bones[l].at = a * stretch;
        let shin = between(b, reach - knee) - thigh;
        pose.bones[l].angle = shin;
        pose.bones[f].at = b * ((reach - knee).hypot() / b.hypot());
        pose.bones[f].angle = between(foot_vec, ball - ankle) - shin - thigh;
        // Squash changes its length.
        let long = (ball - ankle).hypot() / foot_vec.hypot();
        pose.bones[f].scale = Vec2::new(yaw, 1.0) * long;
    }

    /// Shows of each pair of parts the one for the way it faces.
    pub(crate) fn sides(&self, pose: &mut Pose, left: bool) {
        for (part, twin) in &self.twins {
            let shown = pose.shown[*part];
            pose.shown[*part] = shown && !left;
            if let Some(twin) = twin {
                pose.shown[*twin] = shown && left;
            }
        }
    }

    /// What one arm does the other one does now, so that each hand keeps what it holds.
    pub(crate) fn change_sides(&self, pose: &mut Pose) {
        let home =
            |i: usize| self.joints[i] - self.parents[i].map_or(Vec2::ZERO, |p| self.joints[p]);
        for [a, b] in &self.pairs {
            let (one, other) = (pose.bones[*a], pose.bones[*b]);
            let moved = |from: Local, i: usize, to: usize| Local {
                at: home(to) + from.at - home(i),
                ..from
            };
            pose.bones[*a] = moved(other, *b, *a);
            pose.bones[*b] = moved(one, *a, *b);
        }
        // The last rows of the table say who exchanges with whom.
        let wide = self.fades + 1;
        let table = self.file.bytes(self.file.head.fades).unwrap_or(&[]);
        let rows = &table[table.len() - self.fades * wide..];
        for a in 0..self.fades {
            if let Some(b) = (a..self.fades).find(|b| rows[a * wide + b] > 0) {
                pose.seen.swap(a, b);
            }
        }
    }
}

fn bounds(skins: &[Skin]) -> [[f32; 2]; 2] {
    let points = skins.iter().flat_map(|s| &s.mesh.points);
    let wider = |[a, b]: [[f32; 2]; 2], p: &[f32; 2]| {
        let low = std::array::from_fn(|i| a[i].min(p[i]));
        [low, std::array::from_fn(|i| b[i].max(p[i]))]
    };
    points.fold([[f32::INFINITY; 2], [f32::NEG_INFINITY; 2]], wider)
}

pub fn turned(v: Vec2, angle: f64) -> Vec2 {
    let (s, c) = (sin(angle), cos(angle));
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

pub fn between(a: Vec2, b: Vec2) -> f64 {
    atan2(a.cross(b), a.dot(b))
}

pub fn smoothstep(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
