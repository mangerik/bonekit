//! Puffs of dust. The only thing with chance in it, so a seed decides it.

use std::f64::consts::PI;

use kurbo::Vec2;
use libm::{cos, sin};

use crate::clip::lerp;
use crate::pose::{Character, smoothstep};

/// Mulberry32: small, and the same in every language that has whole numbers of 32 bits.
pub struct Chance(pub u32);

impl Chance {
    /// From 0 up to, but never, 1.
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(self.0 | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// One puff. Its picture is the drawing `dust` of the character file, with its middle at `at`.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    /// In the world.
    pub at: Vec2,
    /// Of the picture as it was drawn.
    pub scale: f64,
    speed: Vec2,
    grown: f64,
    age: f64,
    life: f64,
}

pub(crate) struct Dust {
    pub puffs: Vec<Puff>,
    chance: Chance,
    /// Puffs of a landing, 0 for a character without dust.
    amount: u32,
    /// Seconds until the next puff at running feet.
    wait: f64,
    half: f64,
    /// Speeds and puffs suit a character about 500 px tall; a much smaller one gets them in proportion.
    small: f64,
}

const FALL: f64 = 120.0;

impl Dust {
    pub fn new(c: &Character, seed: u32) -> Dust {
        let half = c.file.head.shadow.half[0];
        let amount = libm::round(half / 12.0).max(6.0) as u32;
        Dust {
            puffs: vec![],
            chance: Chance(seed),
            amount: c.file.head.dust.as_ref().map_or(0, |_| amount),
            wait: 0.0,
            half,
            small: (c.file.head.size / 0.8).min(1.0),
        }
    }

    /// `trail` while the feet raise dust, at `at` for a character `k` times as big as it was built.
    pub fn tick(&mut self, trail: bool, at: Vec2, k: f64, dt: f64) {
        for p in &mut self.puffs {
            p.age += dt;
            p.speed.y += FALL * self.small * dt;
            p.at += p.speed * dt;
            let t = p.age / p.life;
            p.scale = p.grown
                * match t < 0.25 {
                    true => lerp(0.4, 1.0, smoothstep(0.0, 0.25, t)),
                    false => 1.0 - smoothstep(0.25, 1.0, t),
                };
        }
        self.puffs.retain(|p| p.age < p.life);
        if !trail || self.amount == 0 {
            self.wait = 0.0;
            return;
        }
        self.wait -= dt;
        while self.wait <= 0.0 {
            self.wait += 0.35 / f64::from((self.amount / 2).max(4));
            self.puff(at, k, [0.5, 20.0, 69.7, 0.7, 0.35]);
        }
    }

    pub fn land(&mut self, at: Vec2, k: f64) {
        for _ in 0..self.amount {
            self.puff(at, k, [1.0, 60.0, 170.0, 1.0, 0.55]);
        }
    }

    fn puff(&mut self, at: Vec2, k: f64, [wide, slow, fast, big, life]: [f64; 5]) {
        let mut between = |a, b| lerp(a, b, self.chance.roll());
        let place = Vec2::new(
            between(-1.0, 1.0) * self.half * wide,
            between(-1.0, 1.0) * 2.0,
        );
        let angle = between(-80.0, 80.0) * PI / 180.0;
        let speed = between(slow, fast) * self.small * k;
        let grown = between(0.5, 1.1) * big * self.small * k;
        self.puffs.push(Puff {
            at: at + (place - Vec2::new(0.0, 4.0)) * k,
            scale: 0.4 * grown,
            speed: Vec2::new(sin(angle), -cos(angle)) * speed,
            grown,
            age: 0.0,
            life,
        });
    }
}
