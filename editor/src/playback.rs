//! Which clip plays, and where in it the character is.

use bonekit_play::{Character, Player, Pose, TICK, Take, stays};

/// How long a one-shot rests before it comes again.
const PAUSE: f64 = 0.45;

pub struct Playback {
    pub clip: usize,
    pub playing: bool,
    /// 1 is the speed of the game.
    pub speed: f64,
    pub left: bool,
    /// One-shots are laid over walking.
    pub moving: bool,
    /// Since the clip was chosen or the time was set by hand.
    seconds: f64,
    player: Option<Player>,
    /// The pose of the player's tick, and the one after it.
    poses: Option<[Pose; 2]>,
}

/// Everything there is to draw.
pub struct Now {
    pub pose: Pose,
    pub playing: Option<(usize, f64)>,
    /// Another pose behind it, shown faintly.
    pub shadow: Option<Pose>,
}

impl Default for Playback {
    fn default() -> Self {
        Playback {
            clip: 0,
            playing: true,
            speed: 1.0,
            left: false,
            moving: false,
            seconds: 0.0,
            player: None,
            poses: None,
        }
    }
}

impl Playback {
    pub fn choose(&mut self, clip: usize) {
        self.clip = clip;
        self.seconds = 0.0;
        self.player = None;
    }

    /// After the character has changed.
    pub fn forget(&mut self) {
        self.player = None;
    }

    pub fn length(&self, c: &Character) -> f64 {
        c.clips[self.clip].length
    }

    /// Seconds from one start of the clip to the next.
    fn round(&self, c: &Character) -> f64 {
        let clip = &c.clips[self.clip];
        match clip.action {
            None => clip.length,
            Some(_) if clip.looped => 2.0 * clip.length,
            Some(_) if stays(clip) => clip.length + 2.0 * PAUSE,
            Some(_) => clip.length + PAUSE,
        }
    }

    /// The second in the clip, for the timeline.
    pub fn at(&self, c: &Character) -> f64 {
        let t = self.seconds % self.round(c);
        match c.clips[self.clip].looped {
            true => t % self.length(c),
            false => t.min(self.length(c)),
        }
    }

    pub fn seek(&mut self, c: &Character, second: f64) {
        self.seconds = second.clamp(0.0, self.length(c));
        self.playing = false;
    }

    /// Where a key can be: whole hundredths, as the file writes seconds.
    pub fn second(&self, c: &Character) -> f64 {
        (self.at(c) * 100.0).round() / 100.0
    }

    /// One tick on or back.
    pub fn nudge(&mut self, c: &Character, ticks: f64) {
        let tick = (self.at(c) / TICK).round() + ticks;
        self.seek(c, tick * TICK);
    }

    /// Full, half, quarter and full again.
    pub fn slower(&mut self) {
        self.speed = match self.speed {
            s if s > 0.9 => 0.5,
            s if s > 0.4 => 0.25,
            _ => 1.0,
        };
    }

    pub fn pass(&mut self, dt: f64) {
        if self.playing {
            self.seconds += dt * self.speed;
        }
    }

    fn take(&self, c: &Character) -> Take {
        let find = |name| c.clip(name).unwrap_or(0);
        let clip = &c.clips[self.clip];
        let (base, once) = match &clip.action {
            None => (self.clip, None),
            Some(a) if a.air => (find("top"), Some(self.clip)),
            Some(_) if self.moving && !c.is_mascot() => (find("walk"), Some(self.clip)),
            Some(_) => (find("idle"), Some(self.clip)),
        };
        Take {
            base,
            once,
            left: self.left,
            every: once.map_or(0, |_| (self.round(c) / TICK).round() as u32),
        }
    }

    /// Distance covered on the ground so far, in units of the drawing.
    pub fn way(&self, c: &Character) -> f64 {
        let gait = c.gait(&c.clips[self.take(c).base].name);
        gait.map_or(0.0, |(_, speed)| speed * self.seconds)
    }

    pub fn now(&mut self, c: &Character) -> Now {
        let take = self.take(c);
        let ticks = self.seconds / TICK;
        let tick = ticks.floor() as u32;
        // The player only goes forward, so going back starts from the beginning.
        let ahead = |p: &Player| p.take == take && p.ticks <= tick + 1;
        if !self.player.as_ref().is_some_and(ahead) {
            self.player = None;
            self.poses = None;
        }
        let player = self.player.get_or_insert_with(|| Player::new(c, take));
        let mut poses = self.poses.take().unwrap_or_else(|| {
            let first = player.tick(c);
            [first.clone(), first]
        });
        while player.ticks < tick + 1 {
            let next = player.tick(c);
            poses = [poses[1].clone(), next];
        }
        let pose = poses[0].towards(&poses[1], ticks.fract());
        let now = Now {
            pose,
            playing: player.playing(c),
            shadow: None,
        };
        self.poses = Some(poses);
        now
    }
}
