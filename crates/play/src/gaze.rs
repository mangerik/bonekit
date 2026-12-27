//! Eyes, head, body and parts that go after a point, see "Following a point" in docs/runtime-spec.md.

use kurbo::Vec2;
use libm::exp;

use crate::file::{Follow, Head, Pair};
use crate::pose::{Channel, Character, DEGREE, Pose, Property, Slot, vec};

/// The share of the next move that the eyes take back once it has come after them.
const LEAD: f64 = 0.2;

/// One thing that follows: how far it goes to the side and up or down, and how many seconds it is behind.
pub struct Move {
    pub(crate) slot: Slot,
    pub(crate) most: Pair,
    delay: f64,
}

/// How a character follows a point.
pub struct Heed {
    /// Where it looks from, counted from the point under it, and the distance at which it goes no further.
    pub from: Vec2,
    pub reach: f64,
    pub moves: Vec<Move>,
}

impl Heed {
    pub(crate) fn read(follow: &Follow, channels: &[Channel]) -> Result<Heed, String> {
        let mut moves = vec![];
        for m in &follow.moves {
            let channel = channels.iter().find(|c| c.name == m.channel);
            let channel = channel.ok_or("is damaged")?;
            moves.push(Move {
                slot: channel.slot,
                most: m.most,
                delay: m.delay,
            });
        }
        Ok(Heed {
            from: vec(follow.from),
            reach: follow.reach,
            moves,
        })
    }

    /// What every file with eyes can do without saying so, for a game that asks for it.
    pub(crate) fn plain(head: &Head, channels: &[Channel]) -> Option<Heed> {
        let face = head.face.as_ref().filter(|f| !f.eyes.is_empty())?;
        let sum = face.eyes.iter().map(|e| vec(e.at)).sum::<Vec2>();
        let from = sum / face.eyes.len() as f64;
        // Who stands sideways nods, and who looks out of the picture tilts the head.
        let most = match &head.kind[..] {
            "mascot" => [6.0, 0.0],
            _ => [0.0, 9.0],
        };
        let of = |name: &str, most, delay| {
            let channel = channels.iter().find(|c| c.name == name)?;
            let slot = channel.slot;
            Some(Move { slot, most, delay })
        };
        let moves = [of("look", [1.0; 2], 0.12), of(&face.bone, most, 0.3)];
        Some(Heed {
            from,
            reach: 2.0 * libm::fabs(from.y),
            moves: moves.into_iter().flatten().collect(),
        })
    }

    /// Which way a point lies, seen from the character, and how much it counts: never longer than 1.
    fn aim(&self, to: Vec2) -> Vec2 {
        let far = (to - self.from) / self.reach.max(1.0);
        let long = far.hypot();
        if long < 1.0 {
            far * (2.0 - long)
        } else {
            far / long
        }
    }

    /// Moves a pose as far as each of `at` says. `own` is how much of the look is left to a clip or a state.
    pub(crate) fn lay(&self, pose: &mut Pose, at: &[[f64; 3]], own: f64) {
        for (i, (m, [x, y, on])) in self.moves.iter().zip(at).enumerate() {
            let [a, b] = m.most;
            match m.slot {
                Slot::Face(0) => {
                    let mut look = Vec2::new(*x, *y);
                    if let Some([x, y, _]) = at.get(i + 1) {
                        look -= Vec2::new(*x, *y) * LEAD;
                    }
                    look /= look.hypot().max(1.0);
                    let free = 1.0 - own;
                    pose.look =
                        pose.look * (1.0 - on * free) + Vec2::new(a * look.x, b * look.y) * free;
                }
                Slot::Bone(bone, Property::Angle) => {
                    pose.bones[bone].angle += (a * x + b * y) * DEGREE
                }
                Slot::Bone(bone, Property::At) => pose.bones[bone].at += Vec2::new(a * x, b * y),
                _ => {}
            }
        }
    }
}

/// One tick of `at` towards `goal`. Starts softly, arrives softly and never goes past where it was told to go.
pub(crate) fn chase(at: &mut f64, speed: &mut f64, goal: f64, delay: f64, dt: f64) {
    let rate = 2.0 / delay.max(0.01);
    let left = exp(-rate * dt);
    let off = *at - goal;
    let push = *speed + rate * off;
    *at = goal + (off + push * dt) * left;
    *speed = (*speed - rate * push * dt) * left;
}

/// Where the followers of one character are.
pub(crate) struct Gaze {
    /// The point in the world, if there is one.
    pub to: Option<Vec2>,
    /// To the side, down, and how much it follows at all.
    pub at: Vec<[f64; 3]>,
    speed: Vec<[f64; 3]>,
    /// Everything has arrived.
    pub still: bool,
}

impl Gaze {
    pub fn new(c: &Character) -> Gaze {
        let moves = c.heed.as_ref().map_or(0, |h| h.moves.len());
        Gaze {
            to: None,
            at: vec![[0.0; 3]; moves],
            speed: vec![[0.0; 3]; moves],
            still: true,
        }
    }

    /// All of them look ahead at once.
    pub fn clear(&mut self) {
        self.at.fill([0.0; 3]);
        self.speed.fill([0.0; 3]);
        self.still = true;
    }

    /// One tick towards `to`, a point in the space of the drawing.
    pub fn tick(&mut self, heed: &Heed, to: Option<Vec2>, dt: f64) {
        let goal = to.map_or([0.0; 3], |to| {
            let aim = heed.aim(to);
            [aim.x, aim.y, 1.0]
        });
        self.still = true;
        for (m, (at, speed)) in heed
            .moves
            .iter()
            .zip(self.at.iter_mut().zip(&mut self.speed))
        {
            for i in 0..3 {
                chase(&mut at[i], &mut speed[i], goal[i], m.delay, dt);
            }
            let near = (0..3).all(|i| (at[i] - goal[i]).abs() < 0.0005 && speed[i].abs() < 0.005);
            if near {
                (*at, *speed) = (goal, [0.0; 3]);
            }
            self.still &= near;
        }
    }
}
