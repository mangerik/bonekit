//! The Rust core inside Godot. `BonekitCore` does for one character what addons/bonekit/runtime/vector_character.gd does
//! by itself where this library is missing. The script stays in front of it: a game talks to the script, and the signals
//! are the script's.
//!
//! Moving a node can call scripts of the game, and those may give the character an order. So while nodes are told
//! something, nothing here is borrowed: the nodes are taken out of the core meanwhile.

mod nodes;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use bonekit_play::{Actor, Character, Place, Signal};
use godot::classes::CharacterBody2D;
use godot::prelude::*;

use nodes::{Around, Nodes, to_core, to_godot};

struct Bonekit;

#[gdextension]
unsafe impl ExtensionLibrary for Bonekit {}

/// Characters that were read, so that copies share one. A game has a handful of kinds.
static READ: OnceLock<Mutex<HashMap<String, Arc<Character>>>> = OnceLock::new();

fn read(id: &str, bytes: &[u8]) -> Result<Arc<Character>, String> {
    let all = READ.get_or_init(Mutex::default);
    let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(c) = all.get(id) {
        return Ok(Arc::clone(c));
    }
    let c = Arc::new(Character::read(bytes)?);
    all.insert(id.into(), Arc::clone(&c));
    Ok(c)
}

#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
struct BonekitCore {
    c: Arc<Character>,
    actor: Actor,
    body: Gd<CharacterBody2D>,
    /// Out of here while they are told something.
    nodes: Option<Nodes>,
    /// An order came meanwhile, so they do not know everything yet.
    behind: bool,
    /// What an attack has hit. `Actor` knows them by their number in here.
    targets: Vec<InstanceId>,
}

#[godot_api]
impl BonekitCore {
    /// Takes over a character. `motion` is what the importer has kept of its file, and `id` tells one such from another.
    #[func]
    fn make(
        body: Gd<CharacterBody2D>,
        id: GString,
        motion: PackedByteArray,
    ) -> Option<Gd<BonekitCore>> {
        let c = match read(&id.to_string(), motion.as_slice()) {
            Ok(c) => c,
            Err(e) => {
                godot_error!("{}: what the importer has kept of it {e}", body.get_name());
                return None;
            }
        };
        Some(Gd::from_object(BonekitCore {
            actor: Actor::new(&c, to_core(body.get_global_position()), 1),
            nodes: Some(Nodes::find(&body, &c)),
            behind: false,
            targets: vec![],
            body,
            c,
        }))
    }

    /// One tick: moves the body through the world and poses the character. True if there is something to tell the game
    /// before the pose: then `next(true)` until it is empty, and `pose()`.
    #[func(gd_self)]
    #[allow(clippy::too_many_arguments)]
    fn tick(
        mut this: Gd<Self>,
        dt: f64,
        direction: f64,
        running: bool,
        size: f64,
        walk: f64,
        run: f64,
        jump: f64,
        gravity: f64,
        calm: bool,
    ) -> bool {
        let (mut body, speed, held) = {
            let mut me = this.bind_mut();
            me.take();
            let a = &mut me.actor;
            a.go(direction, running);
            (a.size, a.walk_speed, a.run_speed) = (size, walk, run);
            (a.jump_speed, a.gravity, a.reduced_motion) = (jump, gravity, calm);
            let held = a.is_held();
            let speed = a.tick(dt);
            (me.body.clone(), speed, held)
        };
        if let Some(speed) = speed {
            body.set_velocity(to_godot(speed));
            body.move_and_slide();
            let place = Place {
                at: to_core(body.get_global_position()),
                speed: to_core(body.get_velocity()),
                floor: body.is_on_floor(),
            };
            this.bind_mut().actor.arrive(place);
        } else if held || !this.bind().c.is_mascot() {
            return false;
        }
        let (around, nodes) = {
            let mut me = this.bind_mut();
            (Around::of(&me.actor), me.nodes.take())
        };
        if let Some(mut nodes) = nodes {
            nodes.stand(around.standing, around.area);
            nodes.follow(around.stretch, around.shadow, around.trail, &around.effects);
            this.bind_mut().give_back(nodes);
        }
        if this.bind().actor.has_signals() {
            return true;
        }
        Self::pose(this);
        false
    }

    /// Moves the nodes to the pose of this tick.
    #[func(gd_self)]
    fn pose(mut this: Gd<Self>) {
        let (c, pose, nodes) = {
            let mut me = this.bind_mut();
            let pose = me.actor.pose().clone();
            (Arc::clone(&me.c), pose, me.nodes.take())
        };
        if let Some(mut nodes) = nodes {
            nodes.pose(&c, &pose);
            this.bind_mut().give_back(nodes);
        }
    }

    /// The next thing to tell the game, as the name of the signal and its arguments. With `all` also what the tick sent,
    /// otherwise only what an order has sent at once.
    #[func]
    fn next(&mut self, all: bool) -> VarArray {
        let signal = match all {
            true => self.actor.signal(),
            false => self.actor.at_once(),
        };
        self.stand(); // the next strike of a chain starts among the signals
        let Some(signal) = signal else {
            return varray![];
        };
        let name = match signal {
            Signal::AttackStarted => "attack_started",
            Signal::HitStarted => "hit_started",
            Signal::Hit(_) => "hit",
            Signal::HitEnded => "hit_ended",
            Signal::AttackFinished => "attack_finished",
            Signal::HurtFinished => "hurt_finished",
            Signal::Blocked => "blocked",
            Signal::StunFinished => "stun_finished",
            Signal::DefeatFinished => "defeat_finished",
            Signal::Revived => "revived",
            Signal::ClipMark(..) => "clip_mark",
            Signal::ClipCompleted(_) => "clip_completed",
            Signal::ClipCut(_) => "clip_cut",
            Signal::ClipFinished(_) => "clip_finished",
            Signal::Landed => "landed",
            Signal::Footstep(_) => "footstep",
        };
        if let (Signal::Landed, false, Some(nodes)) =
            (signal, self.actor.reduced_motion, &mut self.nodes)
        {
            nodes.raise_dust();
        }
        let mut heard = varray![&StringName::from(name)];
        match signal {
            Signal::Hit(target) => {
                let id = self.targets.get(target as usize);
                let node = id.and_then(|id| Gd::<Node2D>::try_from_instance_id(*id).ok());
                heard.push(&node.to_variant());
            }
            Signal::ClipMark(clip, mark) => {
                let clip = &self.c.clips[clip];
                heard.push(&StringName::from(&clip.marks[mark].1).to_variant());
                heard.push(&StringName::from(&clip.name).to_variant());
            }
            Signal::ClipCompleted(clip) | Signal::ClipCut(clip) | Signal::ClipFinished(clip) => {
                heard.push(&StringName::from(&self.c.clips[clip].name).to_variant());
            }
            Signal::Footstep(leg) => {
                heard.push(&StringName::from(&self.c.legs[leg].name).to_variant());
            }
            _ => {}
        }
        heard
    }

    // --- orders, as in the script ---

    #[func]
    fn jump(&mut self) {
        self.actor.jump();
    }

    #[func]
    fn attack(&mut self, again: bool) -> bool {
        let answer = self.actor.attack(again);
        self.stand();
        answer
    }

    #[func]
    fn block(&mut self, on: bool) {
        self.actor.block(on);
    }

    #[func]
    fn stun(&mut self, seconds: f64) {
        self.actor.stun(seconds);
        self.stand();
    }

    #[func]
    fn hurt(&mut self, push: Vector2) -> bool {
        self.take();
        let hurts = self.actor.hurt(to_core(push));
        self.body.set_velocity(to_godot(self.actor.place().speed));
        self.stand();
        hurts
    }

    #[func]
    fn defeat(&mut self) {
        self.actor.defeat();
        self.stand();
    }

    #[func]
    fn revive(&mut self) {
        self.actor.revive();
        self.stand();
    }

    #[func]
    fn play(&mut self, clip: StringName) -> bool {
        let answer = self.actor.play(&clip.to_string());
        self.stand();
        answer
    }

    #[func]
    fn react(&mut self, event: StringName) -> bool {
        self.actor.react(&event.to_string())
    }

    #[func]
    fn set_state(&mut self, state: StringName, on: bool) -> bool {
        self.actor.set(&state.to_string(), on)
    }

    #[func]
    fn set_value(&mut self, value: StringName, number: f64) -> bool {
        self.actor.set_value(&value.to_string(), number)
    }

    #[func]
    fn look_to(&mut self, point: Vector2) {
        self.actor.look_at(Some(to_core(point)));
    }

    #[func]
    fn look_ahead(&mut self) {
        self.actor.look_at(None);
    }

    #[func]
    fn hit_stop(&mut self, seconds: f64) {
        self.actor.hit_stop(seconds);
    }

    #[func]
    fn face_towards(&mut self, x: f64) {
        self.actor.face_towards(x);
    }

    #[func]
    fn touched(&mut self, target: Gd<Node2D>) {
        if self.actor.hit_area().is_none() {
            return;
        }
        let id = target.instance_id();
        let number = self.targets.iter().position(|t| *t == id);
        let number = number.unwrap_or_else(|| {
            self.targets.push(id);
            self.targets.len() - 1
        });
        self.take();
        let x = f64::from(target.get_global_position().x);
        self.actor.touched(number as u32, x);
    }

    // --- what can be read ---

    #[func]
    fn can_act(&self) -> bool {
        self.actor.can_act()
    }

    #[func]
    fn strike(&self) -> i64 {
        self.actor.strike().into()
    }

    #[func]
    fn state(&self) -> StringName {
        StringName::from(self.actor.state())
    }

    #[func]
    fn facing(&self) -> f64 {
        self.actor.facing()
    }

    /// The next tick only lets the time of a hit stop pass.
    #[func]
    fn is_held(&self) -> bool {
        self.actor.is_held()
    }

    /// For the checks in tests/: how much the feet follow the steps, and the parts that do not show.
    #[func]
    fn inside(&mut self) -> VarDictionary {
        let pose = self.actor.pose();
        let parts = self.c.parts.iter().zip(&pose.shown);
        let hidden: VarArray = parts.filter(|p| !p.1).map(|p| p.0.to_variant()).collect();
        let seen: VarArray = pose.seen.iter().map(|s| s.to_variant()).collect();
        vdict! { "hidden" => &hidden, "seen" => &seen, "steps" => self.actor.steps(), "hits" => self.actor.hit_area().is_some() }
    }
}

impl BonekitCore {
    /// Where the world, or the game, has put the body, and how fast it is.
    fn take(&mut self) {
        self.actor.put(to_core(self.body.get_global_position()));
        self.actor.set_speed(to_core(self.body.get_velocity()));
    }

    /// Tells the script and the hit area what an order has changed. None of that calls a script of the game.
    fn stand(&mut self) {
        let (standing, area) = (self.actor.standing(), self.actor.hit_area());
        match &mut self.nodes {
            Some(nodes) => nodes.stand(standing, area),
            None => self.behind = true,
        }
        if area.is_none() {
            self.targets.clear();
        }
    }

    fn give_back(&mut self, nodes: Nodes) {
        self.nodes = Some(nodes);
        if std::mem::take(&mut self.behind) {
            self.stand();
        }
    }
}
