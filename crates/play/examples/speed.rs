//! Times what characters cost the processor per tick. The same orders as tests/measure-motion.gd, which times the addon.
//!   cargo run --release -p bonekit-play --example speed -- godot/characters/*.bonekit

use std::sync::Arc;
use std::time::Instant;

use bonekit_play::{Actor, Character, Place, TICK};
use kurbo::Vec2;

const COPIES: usize = 10;
const ROUNDS: usize = 5;

fn step(actor: &mut Actor) {
    let before = actor.place();
    if let Some(speed) = actor.tick(TICK) {
        let at = before.at + speed * TICK;
        let floor = at.y >= 0.0;
        actor.arrive(Place {
            at: Vec2::new(at.x, at.y.min(0.0)),
            speed: Vec2::new(speed.x, if floor { 0.0 } else { speed.y }),
            floor,
        });
    }
    while actor.signal().is_some() {}
    actor.pose();
}

/// Milliseconds per character and tick: for the pose alone, and with every point and triangle of the picture.
fn round(c: &Arc<Character>, calm: bool, draw: bool) -> f64 {
    let mut cast: Vec<Actor> = (0..COPIES)
        .map(|i| Actor::new(c, Vec2::ZERO, i as u32))
        .collect();
    for actor in &mut cast {
        actor.reduced_motion = calm;
        for _ in 0..60 {
            step(actor);
        }
    }
    let start = Instant::now();
    for tick in 0..600 {
        for actor in &mut cast {
            match tick {
                150 => actor.go(1.0, false),
                300 | 450 => _ = actor.attack(false),
                400 => actor.go(1.0, true),
                _ => {}
            }
            step(actor);
            if draw {
                std::hint::black_box(actor.frame());
            }
        }
    }
    start.elapsed().as_secs_f64() * 1000.0 / 600.0 / COPIES as f64
}

fn main() {
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).expect("the file can be read");
        let c = Arc::new(Character::read(&bytes).unwrap_or_else(|e| panic!("{path} {e}")));
        let middle = |calm, draw| {
            let mut times: Vec<f64> = (0..ROUNDS).map(|_| round(&c, calm, draw)).collect();
            times.sort_by(f64::total_cmp);
            times[ROUNDS / 2]
        };
        println!(
            "{:8} {:.4} ms per tick, with reduced motion {:.4} ms, with everything to draw {:.4} ms",
            c.file.head.name,
            middle(false, false),
            middle(true, false),
            middle(false, true),
        );
    }
}
