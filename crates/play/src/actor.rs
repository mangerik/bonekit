//! A character in a game: orders and the answers of the world go in, its pose, pictures and signals come out.
//! docs/runtime-spec.md describes what it does, and tests/runtime/ holds it to what the Godot addon does.
//!
//! One tick, in this order:
//!
//! 1. Orders such as [`Actor::jump`], at any time between two ticks.
//! 2. [`Actor::tick`] says how fast the character wants to move. `None` while a hit stop holds it.
//! 3. The game moves it through its world and tells what came of it with [`Actor::arrive`].
//! 4. [`Actor::signal`] tells what happened since it was last asked, one thing at a time. Any order may be given in
//!    between.
//! 5. [`Actor::pose`] gives the pose of this tick.
//!
//! A mascot stands where it is put: its [`Actor::tick`] asks nothing of the world, and the orders of a game do nothing.

use std::collections::VecDeque;
use std::sync::Arc;

use kurbo::{Affine, Vec2};
use libm::{fabs, pow, sqrt};

use crate::clip::{Clip, Track, lerp};
use crate::dust::{Dust, Puff};
use crate::file::Action;
use crate::follow::{Follow, Moved};
use crate::frame::{Frame, Picture, Piece, picture_at};
use crate::gaze::Gaze;
use crate::movement::{Basic, Facts, Mix, Movement};
use crate::player::towards;
use crate::pose::{Channel, Character, EVENTS, Pose, Slot, smoothstep};
use crate::value::Needle;

/// The part of a push that still moves a character who blocks.
const BLOCKED_PUSH: f64 = 0.3;
/// Signals that wait for a game which has not fetched them. The oldest are forgotten first.
const KEPT: usize = 64;

/// Clips stand for themselves in `Character::clips`, legs in `Character::legs`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Signal {
    AttackStarted,
    HitStarted,
    /// What `Actor::touched` was told, once for each attack.
    Hit(u32),
    HitEnded,
    AttackFinished,
    HurtFinished,
    Blocked,
    StunFinished,
    DefeatFinished,
    Revived,
    /// A clip has passed one of its marks, by its place among them.
    ClipMark(usize, usize),
    /// It reached its length, or it was cut before. One of them comes right before every `ClipFinished`.
    ClipCompleted(usize),
    ClipCut(usize),
    ClipFinished(usize),
    Landed,
    Footstep(usize),
}

enum Event {
    Say(Signal),
    /// The next strike of a chain.
    Strike(usize),
}

/// Where the character is after the world moved it, and how fast.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub at: Vec2,
    pub speed: Vec2,
    /// Stands on something.
    pub floor: bool,
}

/// How it stands in the world, as of the last tick or order.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Standing {
    pub moving: bool,
    /// In the crouch before a jump.
    pub jumping: bool,
    pub grounded: bool,
    /// The landing is over.
    pub settled: bool,
    pub down: bool,
    /// Seconds on the ground and in the air. One of them is 0.
    pub landed_for: f64,
    pub airborne_for: f64,
}

/// A one-shot clip over the basic movement.
struct Layer {
    clip: usize,
    /// Plays the clip of reduced motion, also if that was switched since.
    calm: bool,
    time: f64,
    weight: f64,
    leaving: bool,
    ended: bool,
    /// A recoil that only bridges the fall to the ground before lying down.
    waiting: bool,
    /// A block or a stun, which lasts.
    held: bool,
}

/// A lasting state of `Character::states`.
#[derive(Clone, Copy, Default)]
struct Held {
    on: bool,
    time: f64,
    weight: f64,
}

impl Held {
    fn goal(&self) -> f64 {
        f64::from(u8::from(self.on))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Strike {
    Before,
    Hits,
    After,
}

pub struct Actor {
    /// Of the drawing in the world. Speeds follow it.
    pub size: f64,
    /// Px per second at the size it was built with.
    pub walk_speed: f64,
    pub run_speed: f64,
    pub jump_speed: f64,
    pub gravity: f64,
    /// Keeps only the motion that shows what the character does.
    pub reduced_motion: bool,
    c: Arc<Character>,
    direction: f64,
    running: bool,
    facing: f64,
    /// Follows `facing`, through a quick squash.
    turn: f64,
    wants_jump: bool,
    /// In the crouch before a jump, with so many seconds left of it.
    jumping: bool,
    crouch: f64,
    down: bool,
    guard: bool,
    stun: f64,
    freeze: f64,
    frozen: bool,
    calm: bool,
    /// Which clips the basic movement plays. They change one tick after everything else.
    calm_clips: bool,
    /// Whether the last pose was made of those clips.
    caught_up: bool,
    place: Place,
    /// The place at the last pose.
    posed_at: Vec2,
    moving: bool,
    grounded: bool,
    landed_for: f64,
    settled: bool,
    airborne_for: f64,
    floor_y: f64,
    /// What it wants to run at, and the seconds of this tick.
    target: f64,
    dt: f64,
    /// How much the feet follow the steps, and how much it is on the ground, eased.
    steps: f64,
    ground: f64,
    mix: Mix,
    trail: bool,
    movement: Movement,
    layers: Vec<Layer>,
    states: Vec<Held>,
    values: Vec<Needle>,
    /// How often each of `EVENTS` was answered.
    answered: [usize; 4],
    /// A tick has passed, so that a state has something to fade from and a value a place to come from.
    begun: bool,
    strike: Strike,
    struck: Vec<u32>,
    next: Option<usize>,
    /// Told at the end of this tick, told now, and waiting to be fetched.
    events: Vec<Event>,
    due: VecDeque<Event>,
    told: VecDeque<Signal>,
    effects: Vec<Picture>,
    /// The effect where a strike connects, its seconds and its place in the world.
    burst: Option<(usize, f64, Vec2)>,
    dust: Dust,
    follow: Follow,
    gaze: Gaze,
    pose: Pose,
    fresh: bool,
}

impl Actor {
    /// Stands at `at` and faces right. The seed decides where puffs of dust fly and nothing else.
    pub fn new(c: &Arc<Character>, at: Vec2, seed: u32) -> Actor {
        let head = &c.file.head;
        Actor {
            size: head.size,
            walk_speed: head.walk_speed,
            run_speed: head.run_speed,
            jump_speed: head.jump_speed,
            gravity: head.gravity,
            reduced_motion: false,
            c: Arc::clone(c),
            direction: 0.0,
            running: false,
            facing: 1.0,
            turn: 1.0,
            wants_jump: false,
            jumping: false,
            crouch: 0.0,
            down: false,
            guard: false,
            stun: 0.0,
            freeze: 0.0,
            frozen: false,
            calm: false,
            calm_clips: false,
            caught_up: true,
            place: Place {
                at,
                speed: Vec2::ZERO,
                floor: false,
            },
            posed_at: at,
            moving: false,
            grounded: true,
            landed_for: 1.0,
            settled: true,
            airborne_for: 0.0,
            floor_y: at.y,
            target: 0.0,
            dt: 0.0,
            steps: 0.0,
            ground: 1.0,
            mix: Mix {
                phase: 0.0,
                run: 0.0,
                brake: 0.0,
                fall: 0.0,
            },
            trail: false,
            movement: Movement::new(c),
            layers: vec![],
            states: vec![Held::default(); c.states.len()],
            values: vec![Needle::NEW; c.values.len()],
            answered: [0; 4],
            begun: false,
            strike: Strike::Before,
            struck: vec![],
            next: None,
            events: vec![],
            due: VecDeque::new(),
            told: VecDeque::new(),
            effects: vec![],
            burst: None,
            dust: Dust::new(c, seed),
            follow: Follow::new(c),
            gaze: Gaze::new(c),
            pose: c.rest(),
            fresh: false,
        }
    }

    // --- orders --------------------------------------------------------------

    /// Keeps moving this way until the next call. -1 is left, 1 is right, parts of 1 are slower, 0 stops.
    pub fn go(&mut self, direction: f64, run: bool) {
        if self.c.is_mascot() {
            return;
        }
        self.direction = direction.clamp(-1.0, 1.0);
        self.running = run;
    }

    pub fn jump(&mut self) {
        self.wants_jump = true;
    }

    /// Strikes with what fits the moment, or asks for the next strike of the chain. False if it cannot right now.
    /// `again` cuts a running attack short and starts anew.
    pub fn attack(&mut self, again: bool) -> bool {
        if !self.can_act() {
            return false;
        }
        if !again && self.attacking() {
            return self.ask_next();
        }
        let clip = if !self.grounded {
            "attack_air"
        } else if self.mix.run > 0.5 && self.action("attack_run").is_some() {
            "attack_run"
        } else {
            "attack"
        };
        let Some(clip) = self.action(clip) else {
            return false;
        };
        self.start_strike(clip);
        true
    }

    /// Which strike of the chain is running: 1 for the first, 0 when it does not attack.
    pub fn strike(&self) -> u32 {
        if !self.attacking() {
            return 0;
        }
        let number = self.playing().strip_prefix("attack");
        number.and_then(|n| n.parse().ok()).unwrap_or(1).max(1)
    }

    /// Holds its guard up until `block(false)`.
    pub fn block(&mut self, on: bool) {
        self.guard = on && self.action("block").is_some() && !self.c.is_mascot();
    }

    /// Reels for this long and cannot act. A second stun never shortens the first.
    pub fn stun(&mut self, seconds: f64) {
        if self.down || self.action("stun").is_none() || self.c.is_mascot() {
            return;
        }
        self.jumping = false;
        self.stun = self.stun.max(seconds);
        self.hold_states();
    }

    /// Recoils, with a knockback in px per second. False if it does not hurt: defeated or blocked.
    pub fn hurt(&mut self, push: Vec2) -> bool {
        if self.down || self.c.is_mascot() {
            return false;
        }
        if self.blocking() && push.x * self.facing <= 0.0 {
            self.place.speed += push * BLOCKED_PUSH;
            self.start("block", false, true); // the guard jerks and comes up again
            self.told.push_back(Signal::Blocked);
            return false;
        }
        self.jumping = false;
        self.start("hurt", false, false);
        self.place.speed += push;
        true
    }

    /// Falls down and stays there. In the air it first drops to the ground.
    pub fn defeat(&mut self) {
        if self.down || self.c.is_mascot() {
            return;
        }
        self.down = true;
        self.jumping = false;
        if self.stun > 0.0 {
            self.stun = 0.0;
            self.later(Signal::StunFinished);
        }
        match self.grounded {
            true => self.start("defeated", false, false),
            false => self.start("hurt", true, false),
        }
    }

    pub fn revive(&mut self) {
        if self.down && self.playing() != "get_up" {
            self.start("get_up", false, false);
        }
    }

    /// Plays a clip of the character's own. Everything else cuts it short, and while one of those runs it is refused.
    pub fn play(&mut self, clip: &str) -> bool {
        let busy = self.attacking() || self.blocking();
        if self.action(clip).is_none() || !self.can_act() || busy {
            return false;
        }
        self.start(clip, false, false);
        true
    }

    /// Plays what the file answers to one of `EVENTS`, the next clip each time. False if it has no answer now.
    pub fn react(&mut self, event: &str) -> bool {
        let c = Arc::clone(&self.c);
        let Some(i) = EVENTS.iter().position(|e| *e == event) else {
            return false;
        };
        let (clips, times) = (&c.on[i], self.answered[i]);
        let over = event == "seen" && times > 0 && !c.file.head.seen_again;
        if clips.is_empty() || over || !self.play(&c.clips[clips[times % clips.len()]].name) {
            return false;
        }
        self.answered[i] += 1;
        true
    }

    /// Switches a lasting state on or off. False if the file has none of this name.
    pub fn set(&mut self, state: &str, on: bool) -> bool {
        let found = self.c.state(state);
        if let Some(i) = found {
            self.states[i].on = on;
        }
        found.is_some()
    }

    /// Whether a state is on, by its place in `Character::states`.
    pub fn is_on(&self, state: usize) -> bool {
        self.states[state].on
    }

    /// Gives a value of the file its number. It is held between 0 and 1, and what is no number changes nothing. False if
    /// the file has none of this name.
    pub fn set_value(&mut self, value: &str, number: f64) -> bool {
        let found = self.c.dial(value);
        if let Some(i) = found.filter(|_| !number.is_nan()) {
            self.values[i].number = number.clamp(0.0, 1.0);
        }
        found.is_some()
    }

    /// The number that a value was given last, by its place in `Character::values`.
    pub fn value(&self, value: usize) -> f64 {
        self.values[value].number
    }

    /// Its eyes, and what else follows, go after a point of the world until the next call. None looks ahead again. False
    /// if nothing of it can follow.
    pub fn look_at(&mut self, to: Option<Vec2>) -> bool {
        self.gaze.to = to.filter(|to| to.is_finite());
        self.c.heed.is_some()
    }

    /// Holds everything still for a moment, to give a hit its weight.
    pub fn hit_stop(&mut self, seconds: f64) {
        self.freeze = self.freeze.max(seconds);
    }

    pub fn face_towards(&mut self, x: f64) {
        if x != 0.0 {
            self.facing = x.signum();
        }
    }

    /// The world put the character somewhere else.
    pub fn put(&mut self, at: Vec2) {
        self.place.at = at;
    }

    /// The world, or a game, gave it another speed in px per second.
    pub fn set_speed(&mut self, speed: Vec2) {
        self.place.speed = speed;
    }

    /// Something whose middle is at `x` in the world lies in the hit area. Hits it once for each attack.
    pub fn touched(&mut self, target: u32, x: f64) {
        if self.strike != Strike::Hits || self.struck.contains(&target) {
            return;
        }
        self.struck.push(target);
        let effects = &self.c.file.head.effects;
        let burst = effects
            .iter()
            .rposition(|e| e.clips.iter().any(|c| c == "hit"));
        if let (Some(burst), Some([left, top, wide, high])) = (burst, self.hit_area()) {
            let middle = self.place.at + Vec2::new(left + wide / 2.0, top + high / 2.0);
            // Between weapon and target, but never back over the attacker when the target stands close.
            let reach = ((x - middle.x) * self.facing * 0.5).max(0.0);
            let at = middle + Vec2::new((reach + 0.2 * wide) * self.facing, 0.0);
            self.burst = Some((burst, 0.0, at));
        }
        self.told.push_back(Signal::Hit(target));
    }

    // --- what can be read ----------------------------------------------------

    pub fn can_act(&self) -> bool {
        !self.down && self.playing() != "hurt" && self.stun <= 0.0
    }

    /// Defeated, until it has got up again.
    pub fn is_down(&self) -> bool {
        self.down
    }

    /// The next tick only lets the time of a hit stop pass.
    pub fn is_held(&self) -> bool {
        self.freeze > 0.0
    }

    pub fn standing(&self) -> Standing {
        Standing {
            moving: self.moving,
            jumping: self.jumping,
            grounded: self.grounded,
            settled: self.settled,
            down: self.down,
            landed_for: self.landed_for,
            airborne_for: self.airborne_for,
        }
    }

    /// How much the feet follow the steps: 0 when it stands, 1 when it walks or runs.
    pub fn steps(&self) -> f64 {
        self.steps
    }

    /// idle, walk, run, crouch, air, land, attack, block, stun, hurt, defeated, get_up, or the name of an own clip.
    pub fn state(&self) -> &str {
        if self.attacking() {
            return "attack";
        }
        let now = self.playing();
        if !now.is_empty() {
            return now;
        }
        match self.movement.now {
            Basic::Idle => "idle",
            Basic::Walk if self.mix.run > 0.5 => "run",
            Basic::Walk => "walk",
            Basic::Crouch => "crouch",
            Basic::Air => "air",
            Basic::Land => "land",
        }
    }

    /// 1 right, -1 left.
    pub fn facing(&self) -> f64 {
        self.facing
    }

    pub fn place(&self) -> Place {
        self.place
    }

    /// How the drawing is stretched in the world. Negative in x when it faces left.
    pub fn stretch(&self) -> Vec2 {
        let thin = lerp(0.55, 1.0, fabs(self.turn));
        let way = if self.turn == 0.0 {
            self.facing
        } else {
            self.turn
        };
        Vec2::new(thin * way.signum(), pow(2.0 - thin, 0.15)) * self.size
    }

    /// Px below the character, size against the one it was built with, and how much of it is seen.
    pub fn shadow(&self) -> [f64; 3] {
        let below = self.floor_y - self.place.at.y;
        let height = (below / 260.0).clamp(0.0, 1.0);
        let scale = self.growth() * lerp(1.0, 0.6, height);
        [below, scale, lerp(1.0, 0.45, height)]
    }

    /// Left, top, width and height in px from the character, while an attack hits.
    pub fn hit_area(&self) -> Option<[f64; 4]> {
        let hit = self.settings(self.layers.last()?)?.hit?;
        let [left, top, wide, high] = hit.map(|x| x * self.size);
        let left = match self.facing < 0.0 {
            true => -left - wide,
            false => left,
        };
        (self.strike == Strike::Hits).then_some([left, top, wide, high])
    }

    pub fn effects(&self) -> &[Picture] {
        &self.effects
    }

    /// Feet raise dust right now.
    pub fn trail(&self) -> bool {
        self.trail
    }

    pub fn puffs(&self) -> &[Puff] {
        &self.dust.puffs
    }

    /// Size against the one it was built with.
    fn growth(&self) -> f64 {
        self.size / self.c.file.head.size
    }

    fn action(&self, name: &str) -> Option<usize> {
        self.c
            .clip(name)
            .filter(|i| self.c.clips[*i].action.is_some())
    }

    fn settings(&self, layer: &Layer) -> Option<&Action> {
        self.c.clips[layer.clip].action.as_ref()
    }

    /// The one-shot that runs, or nothing.
    fn playing(&self) -> &str {
        match self.layers.last() {
            Some(l) if !l.leaving => &self.c.clips[l.clip].name,
            _ => "",
        }
    }

    /// What makes an attack is that it hits. A clip of its own may be called attack_big and is none.
    fn attacking(&self) -> bool {
        let running = self.layers.last().filter(|l| !l.leaving);
        running.is_some_and(|l| self.settings(l).is_some_and(|a| a.active.is_some()))
    }

    fn blocking(&self) -> bool {
        self.playing() == "block" && self.layers.last().is_some_and(|l| l.held)
    }

    // --- a tick --------------------------------------------------------------

    /// How fast it wants to move in px per second, or None while a hit stop holds it, and for a mascot.
    pub fn tick(&mut self, dt: f64) -> Option<Vec2> {
        self.settle();
        // Those that a game does not ask for shall not pile up.
        let old = self.told.len().saturating_sub(KEPT);
        self.told.drain(..old);
        self.dt = dt;
        if self.calm != self.reduced_motion {
            self.calm = self.reduced_motion;
            self.follow.still();
        }
        self.dust.tick(self.trail, self.place.at, self.growth(), dt);
        self.frozen = self.freeze > 0.0;
        if self.frozen {
            self.freeze -= dt;
            return None;
        }
        if self.c.is_mascot() {
            self.arrive(Place {
                at: self.place.at,
                speed: Vec2::ZERO,
                floor: true,
            });
            return None;
        }
        if self.stun > 0.0 {
            self.stun -= dt;
            if self.stun <= 0.0 {
                self.later(Signal::StunFinished);
            }
        }
        Some(self.want(dt))
    }

    fn want(&mut self, dt: f64) -> Vec2 {
        let k = self.growth();
        let (walk, run) = (self.walk_speed * k, self.run_speed * k);
        let want = if self.can_act() { self.direction } else { 0.0 };
        let was_grounded = std::mem::replace(&mut self.grounded, self.place.floor);
        if self.grounded && !was_grounded && self.airborne_for > 0.08 {
            if !self.calm {
                self.dust.land(self.place.at, k);
            }
            self.landed_for = 0.0;
            self.later(Signal::Landed);
        }
        if self.grounded {
            self.landed_for += dt;
            self.airborne_for = 0.0;
        } else {
            self.landed_for = 0.0;
            self.airborne_for += dt;
        }
        self.settled = self.landed_for > lerp(0.28, 0.1, self.mix.run);
        if self.grounded && self.down && self.playing() == "hurt" {
            self.start("defeated", false, false);
        }
        let mut speed = self.place.speed;
        let fast = fabs(speed.x);
        if self.grounded && !self.jumping && self.wants_jump && self.can_act() {
            self.jumping = true;
            // A running jump pushes off in passing instead of squatting first.
            let crouch = self
                .c
                .clip("crouch")
                .map_or(0.0, |i| self.c.clips[i].length);
            self.crouch = crouch * lerp(1.0, 0.4, self.mix.run);
        }
        self.wants_jump = false;
        // Turns only once the old speed is gone: it brakes facing forward, then leaves the other way.
        if fabs(want) > 0.1
            && self.grounded
            && !self.jumping
            && speed.x * want >= -0.2 * walk * fabs(want)
        {
            self.facing = want.signum();
        }
        let runs = self.running && !self.blocking();
        self.target = want * if runs { run } else { walk };
        if self.grounded {
            // A standing jump and a landing plant the feet, so the character stops there unless it runs.
            if (self.jumping || self.landed_for < 0.2) && self.mix.run < 0.3 && fast < walk * 1.2 {
                self.target = 0.0;
            }
            let slows = fabs(self.target) < fast || self.target * speed.x < 0.0;
            let rate = if !self.can_act() {
                walk * 3.5
            } else if fabs(self.target) <= walk && fast <= walk * 1.05 {
                walk * 6.5
            } else {
                run * if slows { 4.6 } else { 3.4 }
            };
            speed.x = towards(speed.x, self.target, dt * rate);
        } else if want != 0.0 {
            speed.x = towards(speed.x, want * fast.max(walk * 1.35), dt * walk * 3.0);
        }
        if self.jumping {
            self.crouch -= dt;
            if self.crouch <= 0.0 {
                self.jumping = false;
                self.grounded = false;
                self.airborne_for = 0.1;
                if want != 0.0 {
                    speed.x = want * fast.max(walk * 1.35);
                }
                speed.y = -self.jump_speed * sqrt(k);
            }
        }
        speed.y += dt * self.gravity * if speed.y < 0.0 { 2150.0 } else { 2600.0 };
        self.place.speed = speed;
        speed
    }

    /// What the world made of it. Nothing happens in a tick that a hit stop holds.
    pub fn arrive(&mut self, place: Place) {
        if self.frozen {
            return;
        }
        self.place = place;
        let dt = self.dt;
        let k = self.growth();
        let (walk, run) = (self.walk_speed * k, self.run_speed * k);
        if place.floor {
            self.floor_y = place.at.y;
        }
        if !self.c.is_mascot() {
            self.take_steps(walk, run);
        }
        let want = if self.can_act() { self.direction } else { 0.0 };
        let fast = fabs(place.speed.x);
        self.moving = self.grounded
            && !self.jumping
            && self.can_act()
            && (fabs(want) > 0.1 || fast > 0.1 * walk);
        self.turn = match self.calm {
            true => self.facing,
            false => towards(self.turn, self.facing, dt * 20.0),
        };
        // Touching down stops the fall, and that must not look like the top of the jump.
        if !place.floor {
            self.mix.fall = (place.speed.y / 700.0).clamp(-1.0, 1.0);
        }
        self.trail = !self.calm
            && self.grounded
            && (self.mix.brake > 0.5 || self.mix.run > 0.4)
            && fast > walk;
        self.advance_layers(dt);
        self.hold_states();
        let first = !std::mem::replace(&mut self.begun, true);
        self.advance_states(dt, first);
        self.advance_values(dt, first);
        self.follow_point(dt);
        self.show_effects(dt);
        self.due.extend(self.events.drain(..));
        self.fresh = true;
    }

    /// Advances the steps by the distance really covered, so a planted foot moves back exactly as fast as the ground.
    fn take_steps(&mut self, walk: f64, run: f64) {
        let dt = self.dt;
        let speed = self.place.speed.x;
        let fast = fabs(speed);
        let stepping = self.grounded && self.can_act() && fast > 0.05 * walk;
        let on = |yes| f64::from(u8::from(yes));
        self.steps = towards(self.steps, on(stepping), dt * 9.0);
        let mix = &mut self.mix;
        mix.run = towards(
            mix.run,
            ((fast - walk) / (run - walk)).clamp(0.0, 1.0),
            dt * 6.0,
        );
        self.ground = towards(self.ground, on(self.grounded), dt * 10.0);
        let slows = self.target * speed < 0.0 || fabs(self.target) < fast - 0.5 * walk;
        let braking = self.grounded && fast > 0.5 * walk && slows;
        let brake = if braking { (fast / walk).min(1.0) } else { 0.0 };
        mix.brake = towards(mix.brake, brake, dt * 9.0);
        let before = mix.phase;
        mix.phase += fast * dt / (self.c.cycle_length(mix.run) * self.size);
        if self.grounded && self.steps > 0.5 {
            for (i, leg) in self.c.legs.iter().enumerate() {
                let at = leg.between(mix.run).phase;
                if libm::floor(mix.phase - at) > libm::floor(before - at) {
                    self.events.push(Event::Say(Signal::Footstep(i)));
                }
            }
        }
    }

    // --- signals -------------------------------------------------------------

    fn later(&mut self, signal: Signal) {
        self.events.push(Event::Say(signal));
    }

    /// What happened, in order. An order given between two calls counts from there on.
    pub fn signal(&mut self) -> Option<Signal> {
        loop {
            if let Some(signal) = self.told.pop_front() {
                return Some(signal);
            }
            match self.due.pop_front()? {
                Event::Say(signal) => return Some(signal),
                Event::Strike(clip) => self.chain(clip),
            }
        }
    }

    /// Whether [`Actor::signal`] has something to tell.
    pub fn has_signals(&self) -> bool {
        !self.told.is_empty() || !self.due.is_empty()
    }

    /// Only what an order has sent at once, such as the start of an attack. The rest of the tick waits for
    /// [`Actor::signal`].
    pub fn at_once(&mut self) -> Option<Signal> {
        self.told.pop_front()
    }

    /// Carries out what waits among the signals, for a game that does not ask for them.
    fn settle(&mut self) {
        while let Some(event) = self.due.pop_front() {
            match event {
                Event::Say(signal) => self.told.push_back(signal),
                Event::Strike(clip) => self.chain(clip),
            }
        }
    }

    /// The next strike, unless something came in between, such as a hit answered at the end of the strike before.
    fn chain(&mut self, clip: usize) {
        if self.can_act() {
            self.start_strike(clip);
        }
    }

    // --- one-shot clips ------------------------------------------------------

    fn start_strike(&mut self, clip: usize) {
        if self.attacking() {
            // Cut short: its end is told before the new start.
            self.end_current();
            let say = |event| match event {
                Event::Say(signal) => Some(signal),
                Event::Strike(_) => None,
            };
            self.told.extend(self.events.drain(..).filter_map(say));
        }
        self.start_clip(clip, false, false);
        self.strike = Strike::Before;
        self.struck.clear();
        self.told.push_back(Signal::AttackStarted);
    }

    /// The next strike of the chain waits until this one has done its work.
    fn ask_next(&mut self) -> bool {
        let Some(l) = self.layers.last() else {
            return false;
        };
        let next = self.action(&format!("attack{}", self.strike() + 1));
        let strikes = |i: &usize| {
            self.c.clips[*i]
                .action
                .as_ref()
                .is_some_and(|a| a.active.is_some())
        };
        let Some(next) = next.filter(strikes) else {
            return false;
        };
        let clip = &self.c.clips[l.clip];
        let Some(action) = clip.action.as_ref() else {
            return false;
        };
        let Some(active) = action.active else {
            return false;
        };
        if clip.name == "attack_air" || !self.grounded {
            return false;
        }
        let [from, to] = action.combo.unwrap_or([active[0], clip.length]);
        if l.time < from || l.time > to {
            return false;
        }
        self.next = Some(next);
        true
    }

    /// Stun and block last as long as they are asked for, and show whenever nothing stronger runs.
    fn hold_states(&mut self) {
        let held = self.layers.last().is_some_and(|l| l.held && !l.leaving);
        let stunned = self.stun > 0.0;
        if held {
            let still = if self.playing() == "stun" {
                stunned
            } else {
                self.guard
            };
            if !still {
                self.end_current();
            }
        }
        let now = self.playing();
        let held = held && !now.is_empty();
        if self.down || now == "hurt" || held && (now == "stun" || !stunned) {
            return;
        }
        if stunned {
            self.start("stun", false, true);
        } else if self.guard && self.grounded && !self.jumping && !self.attacking() {
            self.start("block", false, true);
        }
    }

    fn start(&mut self, clip: &str, waiting: bool, held: bool) {
        if let Some(clip) = self.action(clip) {
            self.start_clip(clip, waiting, held);
        }
    }

    fn start_clip(&mut self, clip: usize, waiting: bool, held: bool) {
        self.end_current();
        self.layers.push(Layer {
            clip,
            calm: self.calm,
            time: 0.0,
            weight: 0.0,
            leaving: false,
            ended: false,
            waiting,
            held,
        });
    }

    /// Lets go of the running one-shot and reports it, whether it ran out or was cut short.
    fn end_current(&mut self) {
        let Some(l) = self.layers.last_mut().filter(|l| !l.ended) else {
            return;
        };
        l.leaving = true;
        l.ended = true;
        self.next = None;
        if l.held {
            return;
        }
        let (index, waiting, time) = (l.clip, l.waiting, l.time);
        let clip = &self.c.clips[index];
        let whole = time >= clip.length;
        if clip.action.as_ref().is_some_and(|a| a.active.is_some()) {
            if self.strike == Strike::Hits {
                self.later(Signal::HitEnded);
            }
            self.strike = Strike::After;
            self.later(Signal::AttackFinished);
            return;
        }
        match &clip.name[..] {
            "hurt" if waiting => {}
            "hurt" => self.later(Signal::HurtFinished),
            "defeated" => {}
            "get_up" => {
                self.down = false;
                self.later(Signal::Revived);
            }
            _ => {
                self.later(match whole {
                    true => Signal::ClipCompleted(index),
                    false => Signal::ClipCut(index),
                });
                self.later(Signal::ClipFinished(index));
            }
        }
    }

    fn advance_layers(&mut self, dt: f64) {
        for i in 0..self.layers.len() {
            let last = i + 1 == self.layers.len();
            let l = &mut self.layers[i];
            let clip = &self.c.clips[l.clip];
            let (name, length) = (&clip.name, clip.length);
            let Some(action) = &clip.action else {
                continue;
            };
            let active = action.active;
            let before = l.time;
            l.time += dt;
            let time = l.time;
            let stays = action.hold || l.waiting || l.held;
            let going = l.leaving || !stays && time > length - action.fade_out;
            let (to, fade) = match going {
                true => (0.0, action.fade_out),
                false => (1.0, action.fade_in),
            };
            l.weight = towards(l.weight, to, dt / fade.max(0.001));
            if l.leaving {
                continue;
            }
            for (i, (at, _)) in clip.marks.iter().enumerate() {
                if time >= *at && (before < *at || before == 0.0) {
                    self.events.push(Event::Say(Signal::ClipMark(l.clip, i)));
                }
            }
            if name == "defeated" && before < length && time >= length {
                self.events.push(Event::Say(Signal::DefeatFinished));
            }
            if let Some([from, to]) = active.filter(|_| last) {
                if self.strike == Strike::Before && time >= from {
                    self.strike = Strike::Hits;
                    self.events.push(Event::Say(Signal::HitStarted));
                } else if self.strike == Strike::Hits && time >= to {
                    self.strike = Strike::After;
                    self.events.push(Event::Say(Signal::HitEnded));
                }
            }
            let next = self.next.filter(|_| self.strike == Strike::After && last);
            if let Some(next) = next {
                self.end_current();
                if self.grounded {
                    self.events.push(Event::Strike(next));
                }
            } else if !stays && time >= length {
                self.end_current();
            }
        }
        self.layers.retain(|l| l.weight > 0.0 || !l.leaving);
    }

    // --- lasting states ------------------------------------------------------

    fn advance_states(&mut self, dt: f64, first: bool) {
        let at_once = self.calm || first;
        for (s, state) in self.states.iter_mut().zip(&self.c.states) {
            if s.on || s.weight > 0.0 {
                s.time += dt;
            }
            s.weight = match at_once {
                true => s.goal(),
                false => towards(s.weight, s.goal(), dt / state.fade.max(0.001)),
            };
            if !s.on && s.weight == 0.0 {
                s.time = 0.0;
            }
        }
    }

    fn states_rest(&self) -> bool {
        let mut states = self.states.iter().zip(&self.c.states);
        states.all(|(s, state)| {
            let clip = &state.clip;
            let still = self.calm
                || !s.on
                || !clip.looped && s.time >= clip.length
                || !clip.tracks.iter().any(Track::moves);
            s.weight == s.goal() && still
        })
    }

    // --- values --------------------------------------------------------------

    fn advance_values(&mut self, dt: f64, first: bool) {
        for (n, dial) in self.values.iter_mut().zip(&self.c.values) {
            let Some(before) = n.tick(dial, dt, first, self.calm) else {
                continue;
            };
            let clip = &self.c.clips[dial.clip];
            for (i, (at, _)) in clip.marks.iter().enumerate() {
                if n.at * clip.length >= *at && before * clip.length < *at {
                    self.events.push(Event::Say(Signal::ClipMark(dial.clip, i)));
                }
            }
        }
    }

    fn values_rest(&self) -> bool {
        let mut values = self.values.iter().zip(&self.c.values);
        values.all(|(n, dial)| n.rests(dial, self.calm))
    }

    // --- following a point ---------------------------------------------------

    fn follow_point(&mut self, dt: f64) {
        let Some(heed) = &self.c.heed else {
            return;
        };
        if self.calm {
            return self.gaze.clear();
        }
        let to = self.gaze.to.filter(|_| !self.down).map(|to| {
            let away = to - self.place.at;
            Vec2::new(away.x / (self.size * self.facing), away.y / self.size)
        });
        self.gaze.tick(heed, to, dt);
    }

    /// How much of the look the values, the states and the one-shots that move it take for themselves.
    fn own_look(&self) -> f64 {
        let looks = |clip: &Clip| {
            let mut tracks = clip.tracks.iter();
            tracks.any(|t| self.c.channels[t.channel].slot == Slot::Face(0))
        };
        let states = self.states.iter().zip(&self.c.states);
        let states = states.map(|(s, state)| (s.weight, &state.clip));
        let layers = self
            .layers
            .iter()
            .map(|l| (l.weight, &self.c.clips[l.clip]));
        let values = self.c.values.iter().map(|v| (1.0, &self.c.clips[v.clip]));
        let all = values
            .chain(states)
            .chain(layers)
            .filter(|(_, clip)| looks(clip));
        1.0 - all.fold(1.0, |free, (w, _)| free * (1.0 - smoothstep(0.0, 1.0, w)))
    }

    // --- what is seen --------------------------------------------------------

    /// Drawn effects such as a slash, and the one where a strike connects.
    fn show_effects(&mut self, dt: f64) {
        self.effects.clear();
        let c = Arc::clone(&self.c);
        for (i, e) in c.file.head.effects.iter().enumerate() {
            let burst = self.burst.as_mut().filter(|b| b.0 == i);
            let (time, at) = if let Some((_, time, at)) = burst {
                *time += dt;
                (*time, Some(*at))
            } else if e.clips.iter().any(|clip| clip == self.playing()) {
                (self.layers.last().map_or(0.0, |l| l.time) - e.start, None)
            } else {
                continue;
            };
            match picture_at(e, i, time, self.calm) {
                Some(mut picture) => {
                    if let Some(at) = at {
                        let (stretch, from) = (self.stretch(), at - self.place.at);
                        picture.at = Vec2::new(from.x / stretch.x, from.y / stretch.y);
                    }
                    self.effects.push(picture);
                }
                None if at.is_some() && time >= 0.0 => self.burst = None,
                None => {}
            }
        }
    }

    /// The pose of this tick. A hit stop keeps the last one.
    pub fn pose(&mut self) -> &Pose {
        self.settle();
        if std::mem::take(&mut self.fresh) {
            self.pose = self.make_pose();
        }
        &self.pose
    }

    fn make_pose(&mut self) -> Pose {
        let c = Arc::clone(&self.c);
        let clips = |calm: bool| if calm { c.calm() } else { &c.clips[..] };
        let dt = self.dt;
        let facts = Facts {
            moving: self.moving,
            jumping: self.jumping,
            grounded: self.grounded,
            settled: self.settled,
            airborne_for: self.airborne_for,
        };
        let before = std::mem::replace(&mut self.calm_clips, self.calm);
        self.caught_up = before == self.calm;
        let basic = clips(before);
        let mut pose = self.movement.pose(&c, basic, &self.mix, &facts, dt);
        let moved = self.place.at - self.posed_at;
        self.posed_at = self.place.at;
        let mut by = Vec2::new(moved.x / (self.size * self.facing), moved.y / self.size);
        if by.hypot() > 150.0 {
            // Placed somewhere else, not walked there.
            by = Vec2::ZERO;
            self.follow.placed();
        }
        c.take_steps(&mut pose, self.mix.phase, self.mix.run, self.steps);
        let hold = |pose: &mut Pose, clip: &Clip, time: f64, weight: f64| {
            let faded = smoothstep(0.0, 1.0, weight);
            lay_part(&c, pose, clip, time, weight > 0.5, |_| faded);
        };
        for (n, dial) in self.values.iter().zip(&c.values) {
            let clip = &c.clips[dial.clip];
            hold(&mut pose, clip, n.at * clip.length, 1.0);
        }
        for (s, state) in self.states.iter().zip(&c.states) {
            if s.weight > 0.0 {
                let clip = if self.calm { &state.calm } else { &state.clip };
                hold(&mut pose, clip, s.time, s.weight);
            }
        }
        for l in &self.layers {
            let clip: &Clip = &clips(l.calm)[l.clip];
            let air = clip.action.as_ref().is_some_and(|a| a.air);
            // The steps keep the legs while moving, and the jump keeps them in the air, unless the clip is made for it.
            let free = match air {
                true => 1.0 - self.ground,
                false => self.ground * (1.0 - self.steps),
            };
            let weight = smoothstep(0.0, 1.0, l.weight);
            let shows = !l.leaving || l.weight > 0.5;
            lay_part(&c, &mut pose, clip, l.time, shows, |x| {
                weight * if x.lower { free } else { 1.0 }
            });
        }
        if let Some(heed) = &c.heed {
            heed.lay(&mut pose, &self.gaze.at, self.own_look());
        }
        let left = if self.turn == 0.0 {
            self.facing
        } else {
            self.turn
        } < 0.0;
        c.sides(&mut pose, left);
        if left {
            c.change_sides(&mut pose);
        }
        if !self.calm {
            self.follow.swing(&c, &mut pose, by, dt);
        }
        let moved = Moved {
            by,
            dt,
            grounded: self.grounded,
            turned: fabs(self.turn) == 1.0,
            going: self.moving || self.jumping,
        };
        self.follow.stand(&c, &mut pose, moved);
        pose
    }

    /// Whether every tick from here on looks like the last one until an order comes, so that nobody has to paint it
    /// anew. Only a mascot rests, when its `idle` does not move. Ask after the pose of a tick.
    pub fn rests(&self) -> bool {
        let clips = if self.calm {
            self.c.calm()
        } else {
            &self.c.clips[..]
        };
        let still = |clip: usize| !clips[clip].tracks.iter().any(Track::moves);
        self.c.is_mascot()
            && self.layers.is_empty()
            && self.states_rest()
            && self.values_rest()
            && self.effects.is_empty()
            && self.burst.is_none()
            && self.events.is_empty()
            && !self.has_signals()
            && self.dust.puffs.is_empty()
            && self.freeze <= 0.0
            && self.turn == self.facing
            && self.calm == self.reduced_motion
            && self.caught_up
            && self.follow.rests()
            && self.gaze.still
            && self.c.clip("idle").is_some_and(still)
    }

    /// What there is to see after this tick. Two of them can be mixed, for screens that are faster than the ticks.
    pub fn look(&mut self) -> Look {
        self.pose();
        Look {
            pose: self.pose.clone(),
            at: self.place.at,
            stretch: self.stretch(),
            shadow: self.shadow(),
        }
    }

    /// Everything to draw, in the space of the drawing. [`Actor::stretch`] and the place bring it into the world.
    pub fn frame(&mut self) -> Frame {
        let look = self.look();
        let pieces = look.pieces(&self.c, &self.effects);
        self.c.draw(&look.pose, &pieces)
    }
}

/// Lays a clip over a pose after so many seconds. Parts follow it only if it `shows` them.
fn lay_part(
    c: &Character,
    pose: &mut Pose,
    clip: &Clip,
    time: f64,
    shows: bool,
    weight: impl Fn(&Channel) -> f64,
) {
    let shown = (!shows).then(|| pose.shown.clone());
    c.lay(pose, clip, clip.moment(time), weight);
    if let Some(shown) = shown {
        pose.shown = shown;
    }
}

/// A character as it stands in the world at one moment.
#[derive(Clone)]
pub struct Look {
    pub pose: Pose,
    pub at: Vec2,
    /// As [`Actor::stretch`].
    pub stretch: Vec2,
    /// As [`Actor::shadow`].
    pub shadow: [f64; 3],
}

impl Look {
    pub fn towards(&self, next: &Look, t: f64) -> Look {
        // Turned round in between: both arms have changed roles, and nothing lies in the middle.
        if t >= 1.0 || self.stretch.x * next.stretch.x < 0.0 {
            return next.clone();
        }
        let shadow = |i: usize| lerp(self.shadow[i], next.shadow[i], t);
        Look {
            pose: self.pose.towards(&next.pose, t),
            at: self.at.lerp(next.at, t),
            stretch: self.stretch.lerp(next.stretch, t),
            shadow: std::array::from_fn(shadow),
        }
    }

    /// Everything to draw, in the space of the drawing.
    pub fn pieces(&self, c: &Character, effects: &[Picture]) -> Vec<Piece> {
        let [below, scale, alpha] = self.shadow;
        // The shadow keeps the size of the world.
        let shadow = Affine::scale_non_uniform(1.0 / self.stretch.x, 1.0 / self.stretch.y)
            * Affine::translate((0.0, below))
            * Affine::scale(scale);
        c.pieces(&self.pose, (shadow, alpha as f32), effects)
    }
}
