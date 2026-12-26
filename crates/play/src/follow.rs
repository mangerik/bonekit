//! What depends on the moments before: hair that swings and feet that hold their place on the ground.

use std::f64::consts::PI;

use kurbo::Vec2;
use libm::{exp, fabs, sin};

use crate::pose::{Character, Local, Pose, between, smoothstep};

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

/// What the body did in this tick.
#[derive(Clone, Copy)]
pub(crate) struct Moved {
    /// In units of the drawing, forward is positive.
    pub by: Vec2,
    pub dt: f64,
    pub grounded: bool,
    /// Faces fully to one side, so feet can stand still.
    pub turned: bool,
    /// On its way somewhere, so a foot may stay behind further before it steps after.
    pub going: bool,
}

pub(crate) struct Follow {
    /// Place and speed of what each bone of a chain drags along.
    particles: Vec<Option<[Vec2; 2]>>,
    feet: Vec<Foot>,
    /// Nothing swings any more that could be seen.
    calmed: bool,
}

impl Follow {
    pub fn new(c: &Character) -> Follow {
        Follow {
            particles: vec![None; c.parents.len()],
            feet: vec![Foot::default(); c.legs.len()],
            calmed: true,
        }
    }

    /// Nothing swings on from here.
    pub fn still(&mut self) {
        self.particles.fill(None);
        self.calmed = true;
    }

    /// Whether the next tick would look the same as this one, as long as the clip does.
    pub fn rests(&self) -> bool {
        let stands = |f: &Foot| f.step.is_none() && (f.lock.is_some() || fabs(f.offset) < 0.01);
        self.calmed && self.feet.iter().all(stands)
    }

    /// The character was put somewhere else: the feet stand under it at once.
    pub fn placed(&mut self) {
        for f in &mut self.feet {
            (f.offset, f.lock, f.step) = (0.0, None, None);
        }
    }

    /// The tip of each bone is dragged by a damped particle, so bones lag, overshoot and settle.
    pub fn swing(&mut self, c: &Character, pose: &mut Pose, by: Vec2, dt: f64) {
        self.calmed = true;
        for chain in &c.chains {
            for (bone, tip) in chain.bones.iter().zip(&chain.tips) {
                let place = c.place(pose, *bone);
                let want = (place * tip.to_point()).to_vec2();
                let [at, speed] = self.particles[*bone].get_or_insert([want, Vec2::ZERO]);
                *at -= by * chain.drag;
                *speed += (want - *at) * chain.stiffness * dt;
                *speed *= exp(-chain.damping * dt);
                *at += *speed * dt;
                self.calmed &= (want - *at).hypot() < 0.01 && speed.hypot() < 0.1;
                let bend = between(want - place.translation(), *at - place.translation());
                pose.bones[*bone].angle += bend.clamp(-chain.limit, chain.limit);
            }
        }
    }

    /// Stands every foot where it belongs and bends its leg.
    pub fn stand(&mut self, c: &Character, pose: &mut Pose, moved: Moved) {
        for i in 0..self.feet.len() {
            let foot = self.plant(c, pose, i, moved);
            c.bend_leg(pose, i, foot);
        }
    }

    /// Keeps a foot on the ground at a fixed spot of the world, then steps it back into place.
    fn plant(&mut self, c: &Character, pose: &Pose, i: usize, moved: Moved) -> Local {
        let Moved { dt, grounded, .. } = moved;
        let by = moved.by.x;
        let mut foot = pose.feet[i];
        let stepping = self.feet.iter().filter(|f| f.step.is_some()).count();
        let legs = self.feet.len();
        let f = &mut self.feet[i];
        let down = grounded && foot.at.y > c.legs[i].ball.y - 2.5 && moved.turned;
        let mut lift = 0.0;
        if let Some(step) = f.step {
            let step = step + dt / 0.17;
            f.offset = f.from * (1.0 - smoothstep(0.0, 1.0, step));
            lift = 20.0 * sin(PI * step.min(1.0));
            f.lock = None;
            f.step = (step < 1.0 && grounded).then_some(step);
            if f.step.is_none() {
                lift = 0.0;
                if grounded {
                    // Sets down straight from where it hangs, even if its place has moved on meanwhile.
                    let lock = f.x - by;
                    f.lock = Some(lock);
                    f.offset = lock - foot.at.x;
                }
            }
        } else if down {
            let lock = f.lock.map_or(foot.at.x + f.offset, |lock| lock - by);
            f.lock = Some(lock);
            f.offset = lock - foot.at.x;
            let far = if moved.going { 40.0 } else { 7.0 };
            if fabs(f.offset) > far && stepping * 2 < legs {
                f.step = Some(0.0);
                f.from = f.offset;
            }
        } else {
            f.lock = None;
            f.offset *= exp(-16.0 * dt);
        }
        foot.at += Vec2::new(f.offset, -lift);
        f.x = foot.at.x;
        foot
    }
}
