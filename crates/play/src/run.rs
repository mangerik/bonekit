//! A clip from beginning to end as a game shows it, for whoever wants to see all of it and not to play.

use std::sync::Arc;

use kurbo::Vec2;

use crate::{Actor, Character, Player, Pose, TICK, Take};

/// Whether a game shows this clip only off the ground.
pub fn in_the_air(c: &Character, clip: usize) -> bool {
    let one = &c.clips[clip];
    one.action.as_ref().is_some_and(|a| a.air) || ["rise", "top", "fall"].contains(&&one.name[..])
}

/// Runs a clip as a game does, so that hair swings, feet stand and one-shots lie over standing or falling. `show` gets
/// each of the seconds, the pose, and the one-shot with its second while it runs.
pub fn run(
    c: &Character,
    clip: usize,
    seconds: &[f64],
    left: bool,
    mut show: impl FnMut(f64, &Pose, Option<(usize, f64)>),
) {
    let one = &c.clips[clip];
    let below = c.clip(if in_the_air(c, clip) { "top" } else { "idle" });
    let once = one.action.is_some().then_some(clip);
    let mut player = Player::new(
        c,
        Take {
            base: once.and(below).unwrap_or(clip),
            once,
            left,
            every: 0,
        },
    );
    // What repeats is shown after it has run in, for a second at least.
    let lead = match one.looped {
        true => one.length * (1.0 / one.length).ceil(),
        false => 0.0,
    };
    let mut pose = player.tick(c);
    let mut ticks = 1.0;
    for second in seconds {
        while (ticks + 0.5) * TICK < lead + second {
            pose = player.tick(c);
            ticks += 1.0;
        }
        show(*second, &pose, player.playing(c));
    }
}

/// As it stands once everything that follows has arrived at a point of the world.
pub fn run_follow(c: &Arc<Character>, to: Vec2, left: bool) -> Pose {
    let mut actor = Actor::new(c, Vec2::ZERO, 0);
    actor.face_towards(if left { -1.0 } else { 1.0 });
    actor.look_at(Some(to));
    // Whole rounds of what repeats, so that all directions show the same moment of it.
    let idle = c.clip("idle").map_or(1.0, |i| c.clips[i].length);
    let ticks = idle * (4.0 / idle).ceil() / TICK;
    for _ in 0..ticks.round() as usize {
        actor.tick(TICK);
        actor.pose();
    }
    actor.pose().clone()
}

/// With a value of the file at a number. The others stay at 0.
pub fn run_value(c: &Arc<Character>, value: usize, number: f64, left: bool) -> Pose {
    let mut actor = Actor::new(c, Vec2::ZERO, 0);
    actor.face_towards(if left { -1.0 } else { 1.0 });
    actor.set_value(&c.values[value].name, number);
    // Long enough to turn round and to let hair come to rest.
    let idle = c.clip("idle").map_or(1.0, |i| c.clips[i].length);
    let ticks = idle * (2.0 / idle).ceil() / TICK;
    for _ in 0..ticks.round() as usize {
        actor.tick(TICK);
        actor.pose();
    }
    actor.pose().clone()
}

/// The same for a lasting state: it is switched on after a tick without it, and off after `off` seconds.
pub fn run_state(
    c: &Arc<Character>,
    state: usize,
    seconds: &[f64],
    off: f64,
    left: bool,
    mut show: impl FnMut(f64, &Pose),
) {
    let mut actor = Actor::new(c, Vec2::ZERO, 0);
    let name = &c.states[state].clip.name;
    if left {
        // Turned round before it begins.
        actor.face_towards(-1.0);
        actor.reduced_motion = true;
        actor.tick(TICK);
        actor.pose();
        actor.reduced_motion = false;
    }
    actor.tick(TICK);
    let mut pose = actor.pose().clone();
    let mut ticks = 0.0;
    actor.set(name, true);
    for second in seconds {
        while (ticks + 0.5) * TICK < *second {
            if (ticks + 0.5) * TICK >= off {
                actor.set(name, false);
            }
            actor.tick(TICK);
            pose = actor.pose().clone();
            ticks += 1.0;
        }
        show(*second, &pose);
    }
}
