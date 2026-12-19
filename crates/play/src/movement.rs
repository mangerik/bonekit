//! The basic movements: standing, walking and running, crouching, the air and the landing, and how one becomes the next.

use crate::clip::{Clip, Two};
use crate::pose::{Character, Pose, Slot};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Basic {
    Idle,
    /// Also runs and brakes.
    Walk,
    Crouch,
    Air,
    Land,
}

/// What decides about the next movement, as it is at the end of a tick.
pub(crate) struct Facts {
    pub moving: bool,
    pub jumping: bool,
    pub grounded: bool,
    pub settled: bool,
    pub airborne_for: f64,
}

/// What is blended inside walking and inside the air.
pub(crate) struct Mix {
    /// Steps taken, in cycles.
    pub phase: f64,
    pub run: f64,
    pub brake: f64,
    /// -1 rising, 1 falling.
    pub fall: f64,
}

/// Less than this counts as nothing, for weights and for seconds.
const NOTHING: f64 = 1e-5;

pub(crate) struct Movement {
    pub now: Basic,
    /// What fades out, the seconds since then, and how many it takes.
    from: Option<(Basic, f64, f64)>,
    /// Starts from its first moment in the next tick.
    fresh: bool,
    /// The second of every clip. Walk and run are placed by the steps instead.
    clocks: Vec<f64>,
    /// Clip, second and weight of everything that shows now.
    shows: Vec<(usize, f64, f64)>,
    sums: Vec<Two>,
}

impl Movement {
    pub fn new(c: &Character) -> Movement {
        Movement {
            now: Basic::Idle,
            from: None,
            fresh: true,
            clocks: vec![0.0; c.clips.len()],
            shows: vec![],
            sums: vec![],
        }
    }

    /// One tick further: the pose of now, and then the decision for the next tick.
    pub fn pose(
        &mut self,
        c: &Character,
        clips: &[Clip],
        mix: &Mix,
        facts: &Facts,
        dt: f64,
    ) -> Pose {
        self.shows.clear();
        let mut weight = 1.0;
        if let Some((_, since, fade)) = &mut self.from {
            *since += dt;
            weight = (*since / *fade).min(1.0);
        }
        let fresh = std::mem::take(&mut self.fresh);
        self.show(c, self.now, weight, fresh, mix, dt);
        if let Some((from, since, fade)) = self.from {
            self.show(c, from, 1.0 - weight, false, mix, dt);
            if since > fade - NOTHING {
                self.from = None;
            }
        }
        let next = self.next(c, facts).filter(|_| self.from.is_none());
        if let Some((next, fade)) = next {
            self.from = Some((self.now, 0.0, fade));
            self.now = next;
            self.fresh = true;
        }
        self.blend(c, clips)
    }

    /// The first that holds, with the seconds it takes. Looked for only when the last change is complete.
    fn next(&self, c: &Character, f: &Facts) -> Option<(Basic, f64)> {
        let falls = f.airborne_for > 0.08;
        Some(match self.now {
            Basic::Idle | Basic::Walk if falls => (Basic::Air, 0.12),
            Basic::Idle | Basic::Walk | Basic::Land if f.jumping => (Basic::Crouch, 0.07),
            Basic::Land if falls => (Basic::Air, 0.12),
            Basic::Idle if f.moving => (Basic::Walk, 0.2),
            Basic::Walk if !f.moving && f.grounded => (Basic::Idle, 0.25),
            Basic::Crouch if !f.grounded => (Basic::Air, 0.07),
            Basic::Crouch if f.moving => (Basic::Walk, 0.2),
            Basic::Crouch if !f.jumping => (Basic::Idle, 0.25),
            Basic::Air if f.grounded => (Basic::Land, 0.04),
            Basic::Land if f.moving && f.settled => (Basic::Walk, 0.2),
            Basic::Land if self.left(c, "land") <= 0.3 + NOTHING => (Basic::Idle, 0.3),
            _ => return None,
        })
    }

    /// Seconds until a clip ends.
    fn left(&self, c: &Character, clip: &str) -> f64 {
        c.clip(clip)
            .map_or(0.0, |i| c.clips[i].length - self.clocks[i])
    }

    fn show(&mut self, c: &Character, what: Basic, weight: f64, fresh: bool, mix: &Mix, dt: f64) {
        match what {
            Basic::Idle => self.run(c, "idle", weight, fresh, dt),
            Basic::Crouch => self.run(c, "crouch", weight, fresh, dt),
            Basic::Land => self.run(c, "land", weight, fresh, dt),
            Basic::Walk => {
                let gaits = &c.file.head.gaits;
                let going = weight * (1.0 - mix.brake);
                for (clip, gait, w) in [
                    ("walk", &gaits.walk, going * (1.0 - mix.run)),
                    ("run", &gaits.run, going * mix.run),
                ] {
                    // In step with the feet.
                    let at = mix.phase.rem_euclid(gait.loops) * gait.cycle;
                    self.shows.extend(c.clip(clip).map(|clip| (clip, at, w)));
                }
                let w = weight * mix.brake;
                // Its clock goes only while it shows.
                self.run(c, "brake", w, fresh, if w >= NOTHING { dt } else { 0.0 });
            }
            Basic::Air => {
                let (top, side) = match mix.fall < 0.0 {
                    true => (1.0 + mix.fall, ("rise", -mix.fall)),
                    false => (1.0 - mix.fall, ("fall", mix.fall)),
                };
                // Neither starts anew nor goes on while it does not show.
                for (clip, w) in [("top", top), side] {
                    if w >= NOTHING {
                        self.run(c, clip, w * weight, fresh, dt);
                    }
                }
            }
        }
    }

    fn run(&mut self, c: &Character, clip: &str, weight: f64, fresh: bool, dt: f64) {
        let Some(clip) = c.clip(clip) else {
            return;
        };
        let length = c.clips[clip].length;
        let time = if fresh { 0.0 } else { self.clocks[clip] + dt };
        let time = match c.clips[clip].looped {
            true => time.rem_euclid(length),
            false => time.min(length),
        };
        self.clocks[clip] = time;
        self.shows.push((clip, time, weight));
    }

    /// Adds up what shows. A channel that a clip does not move has its rest value there.
    fn blend(&mut self, c: &Character, clips: &[Clip]) -> Pose {
        self.sums.clear();
        self.sums.extend(c.channels.iter().map(|x| x.rest));
        for (clip, time, weight) in self.shows.iter().filter(|s| s.2 >= NOTHING) {
            let clip = &clips[*clip];
            for t in &clip.tracks {
                let rest = c.channels[t.channel].rest;
                let value = t.at(*time, clip.length, clip.looped);
                for i in 0..2 {
                    self.sums[t.channel][i] += (value[i] - rest[i]) * weight;
                }
            }
        }
        let mut pose = c.rest();
        for (channel, sum) in c.channels.iter().zip(&self.sums) {
            if !matches!(channel.slot, Slot::Part(_)) {
                c.set(&mut pose, channel.slot, *sum, 1.0);
            }
        }
        pose
    }
}
