//! Numbers from 0 to 1 that pick the moment in a clip, see "Values" in docs/runtime-spec.md.

use crate::gaze::chase;

/// Seconds without another number after which it no longer keeps coming, and of numbers that keep coming until nothing is
/// eased any more.
const QUIET: f64 = 0.06;

/// A value as the file has it.
pub struct Dial {
    pub name: String,
    /// The clip that it moves through, by its place in `Character::clips`.
    pub clip: usize,
    /// Seconds that a number which jumps is behind. 0 follows at once.
    pub ease: f64,
    /// Where it stays with reduced motion. None goes on showing the number.
    pub still: Option<f64>,
}

/// Where the value of one character is.
#[derive(Clone, Copy)]
pub(crate) struct Needle {
    /// As it was given last, from 0 to 1, and as it was in the tick before.
    pub number: f64,
    last: f64,
    /// What is shown.
    pub at: f64,
    speed: f64,
    quiet: f64,
    flow: f64,
}

impl Needle {
    pub const NEW: Needle = Needle {
        number: 0.0,
        last: 0.0,
        at: 0.0,
        speed: 0.0,
        quiet: 1.0,
        flow: 0.0,
    };

    /// One tick towards the number. Gives where it was before, unless it was set there without a way.
    pub fn tick(&mut self, dial: &Dial, dt: f64, first: bool, calm: bool) -> Option<f64> {
        let before = self.at;
        if first {
            (self.at, self.last) = (self.number, self.number);
        } else {
            self.quiet += dt;
            if self.number != self.last {
                if self.quiet <= QUIET {
                    self.flow = (self.flow + self.quiet / QUIET).min(1.0);
                }
                (self.last, self.quiet) = (self.number, 0.0);
            }
            if self.quiet > QUIET {
                self.flow = 0.0;
            }
        }
        if let (true, Some(still)) = (calm, dial.still) {
            (self.at, self.speed) = (still, 0.0);
            return None;
        }
        let delay = dial.ease * (1.0 - self.flow);
        if delay >= 0.01 {
            chase(&mut self.at, &mut self.speed, self.number, delay, dt);
        }
        let near = (self.at - self.number).abs() < 0.0005 && self.speed.abs() < 0.005;
        if calm || delay < 0.01 || near {
            (self.at, self.speed) = (self.number, 0.0);
        }
        (!first).then_some(before)
    }

    /// Nothing changes any more until another number comes.
    pub fn rests(&self, dial: &Dial, calm: bool) -> bool {
        let goal = dial.still.filter(|_| calm).unwrap_or(self.number);
        self.at == goal && self.speed == 0.0 && self.last == self.number && self.quiet > QUIET
    }
}
