//! Plays a clip from its beginning, tick by tick, with everything that depends on the moments before: hair that swings,
//! feet that hold their place on the ground, and one-shots that fade in and out over standing or walking.

use std::f64::consts::PI;

use kurbo::Vec2;
use libm::{exp, fabs, sin};

use crate::clip::Clip;
use crate::pose::{Character, Local, Pose, between, smoothstep};

/// Seconds per tick, as in a game.
pub const TICK: f64 = 1.0 / 60.0;

/// What is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Take {
    /// A clip that loops.
    pub base: usize,
    /// A one-shot over it.
    pub once: Option<usize>,
    pub left: bool,
    /// Ticks after which the one-shot starts again, 0 for never.
    pub every: u32,
}

#[derive(Clone, Copy, Default)]
struct Foot {
    offset: f64,
    /// Where it stands, while it stands.
    lock: Option<f64>,
    /// How far it is in stepping back into place.
    step: Option<f64>,
    from: f64,
    x: f64,
}

pub struct Player {
    pub take: Take,
    pub ticks: u32,
    /// Place and speed of what each bone of a chain drags along.
    particles: Vec<Option<[Vec2; 2]>>,
    feet: Vec<Foot>,
    weight: f64,
    /// Summed up tick by tick as the game does, because the last digit may decide in which tick a one-shot fades out.
    elapsed: f64,
}

impl Player {
    pub fn new(c: &Character, take: Take) -> Player {
        let mut player = Player {
            take,
            ticks: 0,
            particles: vec![None; c.parents.len()],
            feet: vec![Foot::default(); c.legs.len()],
            weight: 0.0,
            elapsed: 0.0,
        };
        player.weight = player.first_weight(c);
        player
    }

    /// Getting up starts lying down, with nothing to fade in from.
    fn first_weight(&self, c: &Character) -> f64 {
        let up = self.take.once.is_some_and(|i| c.clips[i].name == "get_up");
        f64::from(u8::from(up))
    }

    /// Seconds since the one-shot started.
    pub fn elapsed(&self) -> f64 {
        self.elapsed
    }

    /// The one-shot and its second while it runs, for the pictures that belong to it.
    pub fn playing(&self, c: &Character) -> Option<(usize, f64)> {
        let clip = self.take.once?;
        let t = self.elapsed;
        (stays(&c.clips[clip]) || t < c.clips[clip].length).then_some((clip, t))
    }

    pub fn tick(&mut self, c: &Character) -> Pose {
        if self.take.every > 0 && self.ticks > 0 && self.ticks.is_multiple_of(self.take.every) {
            self.elapsed = 0.0;
            self.weight = self.first_weight(c);
        }
        self.ticks += 1;
        self.elapsed += TICK;
        let now = f64::from(self.ticks) * TICK;
        let base = &c.clips[self.take.base];
        let gait = c.gait(&base.name);
        let time = |t: f64, length: f64| t - libm::floor(t / length) * length;
        let mut pose = c.rest();
        c.lay(&mut pose, base, time(now, base.length), |_| 1.0);
        if let Some((cycle, _)) = gait {
            c.take_steps(&mut pose, now / cycle, base.name == "run");
        }
        let grounded = !["rise", "top", "fall"].contains(&&base.name[..]);
        if let Some(clip) = self.take.once.map(|i| &c.clips[i])
            && let Some(action) = &clip.action
        {
            let stays = stays(clip);
            let going = !stays && self.elapsed > clip.length - action.fade_out;
            let (to, fade) = match going {
                true => (0.0, action.fade_out),
                false => (1.0, action.fade_in),
            };
            self.weight = towards(self.weight, to, TICK / fade.max(0.001));
            let over = !stays && self.elapsed >= clip.length;
            if !over || self.weight > 0.0 {
                let free = match (action.air, grounded) {
                    (true, _) => f64::from(u8::from(!grounded)),
                    (false, true) => f64::from(u8::from(gait.is_none())),
                    (false, false) => 0.0,
                };
                let weight = smoothstep(0.0, 1.0, self.weight);
                let at = match clip.looped {
                    true => time(self.elapsed, clip.length),
                    false => self.elapsed.min(clip.length),
                };
                let shown = pose.shown.clone();
                c.lay(&mut pose, clip, at, |channel| {
                    weight * if channel.lower { free } else { 1.0 }
                });
                if over && self.weight <= 0.5 {
                    pose.shown = shown;
                }
            }
        }
        c.sides(&mut pose, self.take.left);
        if self.take.left {
            change_sides(c, &mut pose);
        }
        let moved = gait.map_or(0.0, |(_, speed)| speed * TICK);
        self.swing(c, &mut pose, moved);
        for i in 0..c.legs.len() {
            let foot = self.plant(c, &pose, i, moved, grounded);
            c.bend_leg(&mut pose, i, foot);
        }
        pose
    }

    /// The tip of each bone is dragged by a damped particle, so bones lag, overshoot and settle.
    fn swing(&mut self, c: &Character, pose: &mut Pose, moved: f64) {
        for chain in &c.chains {
            for (bone, tip) in chain.bones.iter().zip(&chain.tips) {
                let place = c.place(pose, *bone);
                let want = (place * tip.to_point()).to_vec2();
                let [at, speed] = self.particles[*bone].get_or_insert([want, Vec2::ZERO]);
                at.x -= moved * chain.drag;
                *speed += (want - *at) * chain.stiffness * TICK;
                *speed *= exp(-chain.damping * TICK);
                *at += *speed * TICK;
                let bend = between(want - place.translation(), *at - place.translation());
                pose.bones[*bone].angle += bend.clamp(-chain.limit, chain.limit);
            }
        }
    }

    /// Keeps a foot on the ground at a fixed spot of the world, then steps it back into place.
    fn plant(&mut self, c: &Character, pose: &Pose, i: usize, moved: f64, grounded: bool) -> Local {
        let mut foot = pose.feet[i];
        let stepping = self.feet.iter().filter(|f| f.step.is_some()).count();
        let legs = self.feet.len();
        let f = &mut self.feet[i];
        let down = grounded && foot.at.y > c.legs[i].ball.y - 2.5;
        let mut lift = 0.0;
        if let Some(step) = f.step {
            let step = step + TICK / 0.17;
            f.step = (step < 1.0).then_some(step);
            f.offset = f.from * (1.0 - smoothstep(0.0, 1.0, step));
            lift = 20.0 * sin(PI * step.min(1.0));
            f.lock = None;
            if f.step.is_none() {
                lift = 0.0;
                // Sets down straight from where it hangs, even if its place has moved on meanwhile.
                let lock = f.x - moved;
                f.lock = Some(lock);
                f.offset = lock - foot.at.x;
            }
        } else if down {
            let lock = f.lock.map_or(foot.at.x + f.offset, |lock| lock - moved);
            f.lock = Some(lock);
            f.offset = lock - foot.at.x;
            let far = if moved > 0.0 { 40.0 } else { 7.0 };
            if fabs(f.offset) > far && stepping * 2 < legs {
                f.step = Some(0.0);
                f.from = f.offset;
            }
        } else {
            f.lock = None;
            f.offset *= exp(-16.0 * TICK);
        }
        foot.at += Vec2::new(f.offset, -lift);
        f.x = foot.at.x;
        foot
    }
}

/// Whether its last pose lasts, or the clip goes on, until something ends it. A game lets go of a block; here nobody does.
pub fn stays(clip: &Clip) -> bool {
    clip.looped || clip.name == "block" || clip.action.as_ref().is_some_and(|a| a.hold)
}

/// What one arm does the other one does now, so that each hand keeps what it holds.
fn change_sides(c: &Character, pose: &mut Pose) {
    let home = |i: usize| c.joints[i] - c.parents[i].map_or(Vec2::ZERO, |p| c.joints[p]);
    for [a, b] in &c.pairs {
        let (one, other) = (pose.bones[*a], pose.bones[*b]);
        let moved = |from: Local, i: usize, to: usize| Local {
            at: home(to) + from.at - home(i),
            ..from
        };
        pose.bones[*a] = moved(other, *b, *a);
        pose.bones[*b] = moved(one, *a, *b);
    }
}

fn towards(from: f64, to: f64, by: f64) -> f64 {
    if fabs(to - from) <= by {
        to
    } else {
        from + by * (to - from).signum()
    }
}
