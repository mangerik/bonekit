//! The nodes of one character, and how they are told what has changed.
//!
//! Only what the runtime in GDScript sets is set here too, so a game may change the rest by itself: the colour of the
//! shadow, or the size of a bone that no clip scales. Telling a node costs more than asking it, so it is asked first.

use bonekit_play::file::{Face, Pair};
use bonekit_play::{
    Actor, Channel, Character, Picture, Pose, Property, Slot, Standing, smoothstep,
};
use godot::classes::{
    CharacterBody2D, CollisionShape2D, CpuParticles2D, Node2D, RectangleShape2D, ShaderMaterial,
};
use godot::prelude::*;
use kurbo::Vec2;

pub fn to_godot(v: Vec2) -> Vector2 {
    Vector2::new(v.x as f32, v.y as f32)
}

pub fn to_core(v: Vector2) -> Vec2 {
    Vec2::new(v.x.into(), v.y.into())
}

fn pair(p: Pair) -> Vec2 {
    Vec2::new(p[0], p[1])
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

const ONE: Vec2 = Vec2::new(1.0, 1.0);

/// What of a node follows the pose.
#[derive(Clone, Copy, Default)]
struct Moves {
    angle: bool,
    at: bool,
    scale: bool,
}

const ANGLE: Moves = Moves {
    angle: true,
    at: false,
    scale: false,
};
const AT: Moves = Moves {
    angle: false,
    at: true,
    scale: false,
};
const SCALE: Moves = Moves {
    angle: false,
    at: false,
    scale: true,
};

impl std::ops::BitOr for Moves {
    type Output = Moves;

    fn bitor(self, other: Moves) -> Moves {
        Moves {
            angle: self.angle || other.angle,
            at: self.at || other.at,
            scale: self.scale || other.scale,
        }
    }
}

struct Placed {
    node: Gd<Node2D>,
    moves: Moves,
    /// What it was told last, and what became of that.
    told: Option<(f32, Vector2, Vector2)>,
    stands: Transform2D,
}

impl Placed {
    fn put(&mut self, angle: f64, at: Vec2, scale: Vec2) {
        let now = (angle as f32, to_godot(at), to_godot(scale));
        // A game may have moved it meanwhile, as it can with the runtime in GDScript, where each tick sets it again.
        if self.told == Some(now) && self.node.get_transform() == self.stands {
            return;
        }
        if self.moves.angle {
            self.node.set_rotation(now.0);
        }
        if self.moves.at {
            self.node.set_position(now.1);
        }
        if self.moves.scale {
            self.node.set_scale(now.2);
        }
        self.told = Some(now);
        self.stands = self.node.get_transform();
    }
}

/// Godot prepares a polygon anew, with all its points, each time it comes into view, even if it was hidden a moment ago.
fn show(node: &mut Gd<Node2D>, on: bool) {
    if node.is_visible() != on {
        node.set_visible(on);
    }
}

/// An eyelid, with the bend its shader gives it.
struct Lid {
    node: Placed,
    shader: Gd<ShaderMaterial>,
    bend: f32,
}

impl Lid {
    fn put(&mut self, at: Vec2, bend: f64) {
        self.node.put(0.0, at, ONE);
        let bend = bend as f32;
        if self.bend != bend {
            self.shader.set_shader_parameter("bend", &bend.to_variant());
            self.bend = bend;
        }
    }
}

struct Eye {
    eye: Placed,
    iris: Placed,
    pupil: Placed,
    lid: Lid,
    lid_low: Lid,
    brow: Placed,
}

struct Features {
    bone: usize,
    node: Gd<Node2D>,
    eyes: Vec<Eye>,
    parts: Vec<Placed>,
    /// In `parts`, with the part of the character that hides it.
    open: Option<(usize, Option<usize>)>,
    closed: Option<(usize, Option<usize>)>,
}

struct Effect {
    node: Placed,
    frames: Vec<Gd<Node2D>>,
}

/// A variable of the script that a game may read.
struct Told<T> {
    name: StringName,
    last: Option<T>,
}

impl<T: PartialEq + Copy + ToGodot> Told<T> {
    fn new(name: &str) -> Told<T> {
        Told {
            name: StringName::from(name),
            last: None,
        }
    }

    fn tell(&mut self, body: &mut Gd<CharacterBody2D>, value: T) {
        if self.last != Some(value) {
            body.set(&self.name, &value.to_variant());
            self.last = Some(value);
        }
    }
}

struct Game {
    trail: Gd<CpuParticles2D>,
    dust: Gd<CpuParticles2D>,
    hit: Gd<Node2D>,
    hit_shape: Gd<CollisionShape2D>,
    hits: bool,
}

pub struct Nodes {
    body: Gd<CharacterBody2D>,
    rig: Gd<Node2D>,
    shadow: Gd<Node2D>,
    /// What only a game needs. A mascot has none of it.
    game: Option<Game>,
    bones: Vec<Placed>,
    feet: Vec<Placed>,
    face: Option<Features>,
    effects: Vec<Effect>,
    /// The nodes that draw each part which clips show and hide.
    parts: Vec<Vec<Gd<Node2D>>>,
    switches: [Told<bool>; 5],
    clocks: [Told<f64>; 2],
    look: Told<Vector2>,
    features: [Told<f64>; 5],
    /// How much was seen of what can fade.
    seen: Vec<f64>,
}

/// Where a node lies: inside the ones that fade it, if there are any.
fn place(body: &Gd<CharacterBody2D>, usual: &str) -> String {
    let places = body.get("places").try_to::<VarDictionary>();
    let place = places.ok().and_then(|p| p.get(usual));
    place.map_or(usual.into(), |p| p.to::<NodePath>().to_string())
}

impl Nodes {
    pub fn find(body: &Gd<CharacterBody2D>, c: &Character) -> Nodes {
        let head = &c.file.head;
        let mut paths: Vec<String> = vec![];
        for (b, parent) in head.bones.iter().zip(&c.parents) {
            let above = parent.map_or("Rig/Skel", |p| &paths[p][..]);
            paths.push(format!("{above}/{}", b.name));
        }
        let bones = paths.iter().zip(moved_bones(c));
        let effect = |e: &bonekit_play::file::Effect| {
            let path = format!("Rig/Effects/{}", e.name);
            let node: Gd<Node2D> = body.get_node_as(&path);
            // By their place: the same picture may come twice, and then Godot gives the second one another name.
            let frame = |i| node.get_child(i).expect("one for each frame").cast();
            Effect {
                frames: (0..node.get_child_count()).map(frame).collect(),
                node: placed(body, &path, ANGLE | AT | SCALE),
            }
        };
        let part = |name: &String| {
            // The mouth is also shown and hidden by how wide it is open, see Features.
            let mouth = head.face.as_ref().is_some_and(|f| {
                [&f.mouth_open, &f.mouth_closed]
                    .iter()
                    .any(|m| m.as_ref() == Some(name))
            });
            let places = [
                format!("Rig/Skin/{name}"),
                format!("Rig/Skin/{name}_line"),
                format!("Rig/Skin/{name}_contour"),
                format!("Rig/Skin/Face/{name}"),
                format!("Rig/Skin/Face/eye_{name}"),
                format!("Rig/Skin/Face/brow_{name}"),
            ];
            let places = places.iter().map(|p| place(body, p));
            let there = places.filter(|p| !mouth && body.has_node(&p[..]));
            there.map(|p| body.get_node_as(&p[..])).collect()
        };
        Nodes {
            rig: body.get_node_as("Rig"),
            shadow: body.get_node_as("Shadow"),
            game: (!c.is_mascot()).then(|| Game {
                trail: body.get_node_as("Trail"),
                dust: body.get_node_as("Dust"),
                hit: body.get_node_as("HitArea"),
                hit_shape: body.get_node_as("HitArea/Shape"),
                hits: false,
            }),
            bones: bones.map(|(p, moves)| placed(body, p, moves)).collect(),
            feet: (c.legs.iter())
                .map(|l| placed(body, &format!("Rig/Feet/{}", l.name), ANGLE | AT | SCALE))
                .collect(),
            face: head.face.as_ref().map(|f| Features::find(body, c, f)),
            effects: head.effects.iter().map(effect).collect(),
            parts: c.parts.iter().map(part).collect(),
            switches: ["moving", "jumping", "grounded", "settled", "down"].map(Told::new),
            clocks: ["landed_for", "airborne_for"].map(Told::new),
            look: Told::new("look"),
            features: ["lid", "lid_bend", "brow", "mouth", "pupil"].map(Told::new),
            seen: vec![],
            body: body.clone(),
        }
    }

    pub fn raise_dust(&mut self) {
        if let Some(game) = &mut self.game {
            game.dust.restart();
        }
    }

    /// What an order changes at once.
    pub fn stand(&mut self, now: Standing, area: Option<[f64; 4]>) {
        let on = [now.moving, now.jumping, now.grounded, now.settled, now.down];
        for (told, value) in self.switches.iter_mut().zip(on) {
            told.tell(&mut self.body, value);
        }
        for (told, value) in self
            .clocks
            .iter_mut()
            .zip([now.landed_for, now.airborne_for])
        {
            told.tell(&mut self.body, value);
        }
        let Some(game) = &mut self.game else {
            return;
        };
        if let Some([left, top, wide, high]) = area {
            let size = Vec2::new(wide, high);
            if let Some(shape) = game.hit_shape.get_shape() {
                let mut shape = shape.cast::<RectangleShape2D>();
                if shape.get_size() != to_godot(size) {
                    shape.set_size(to_godot(size));
                }
            }
            let middle = to_godot(Vec2::new(left, top) + size / 2.0);
            if game.hit_shape.get_position() != middle {
                game.hit_shape.set_position(middle);
            }
        }
        if game.hits != area.is_some() {
            game.hits = area.is_some();
            game.hit.set_deferred("monitoring", &game.hits.to_variant());
            game.hit_shape
                .set_deferred("disabled", &(!game.hits).to_variant());
        }
    }

    /// Everything that follows the body and not the pose.
    pub fn follow(&mut self, stretch: Vec2, shadow: [f64; 3], trail: bool, effects: &[Picture]) {
        let stretch = to_godot(stretch);
        if self.rig.get_scale() != stretch {
            self.rig.set_scale(stretch);
        }
        let [below, scale, alpha] = shadow.map(|x| x as f32);
        let at = self.shadow.get_position();
        if at.y != below {
            self.shadow.set_position(Vector2::new(at.x, below));
        }
        if self.shadow.get_scale() != Vector2::new(scale, scale) {
            self.shadow.set_scale(Vector2::new(scale, scale));
        }
        let colour = self.shadow.get_modulate();
        if colour.a != alpha {
            self.shadow.set_modulate(Color { a: alpha, ..colour });
        }
        if let Some(game) = &mut self.game
            && game.trail.is_emitting() != trail
        {
            game.trail.set_emitting(trail);
        }
        for (i, e) in self.effects.iter_mut().enumerate() {
            let now = effects.iter().find(|p| p.effect == i);
            if let Some(p) = now {
                e.node.put(p.angle, p.at, ONE * p.scale);
            }
            for (n, frame) in e.frames.iter_mut().enumerate() {
                show(frame, now.is_some_and(|p| p.frame == n));
            }
        }
    }

    pub fn pose(&mut self, c: &Character, pose: &Pose) {
        for (node, b) in self.bones.iter_mut().zip(&pose.bones) {
            node.put(b.angle, b.at, b.scale);
        }
        for (node, f) in self.feet.iter_mut().zip(&pose.feet) {
            node.put(f.angle, f.at, f.scale);
        }
        for (nodes, shown) in self.parts.iter_mut().zip(&pose.shown) {
            for node in nodes {
                show(node, *shown);
            }
        }
        if let (Some(nodes), Some(face)) = (&mut self.face, &c.file.head.face) {
            nodes.pose(c, face, pose);
        }
        self.look.tell(&mut self.body, to_godot(pose.look));
        for (told, value) in self.features.iter_mut().zip(pose.face) {
            told.tell(&mut self.body, value);
        }
        // An eye that is seen in part has to hear of each tick.
        if self.seen != pose.seen || pose.seen.iter().any(|s| *s < 1.0) {
            self.seen.clone_from(&pose.seen);
            let seen: VarArray = pose.seen.iter().map(|s| s.to_variant()).collect();
            self.body.call("show_fades", &[seen.to_variant()]);
        }
    }
}

fn placed(body: &Gd<CharacterBody2D>, path: &str, moves: Moves) -> Placed {
    Placed {
        node: body.get_node_as(path),
        moves,
        told: None,
        stands: Transform2D::IDENTITY,
    }
}

/// What of each bone the runtime sets: where a clip has a channel, where a chain swings, where a leg bends, and where
/// two bones change roles.
fn moved_bones(c: &Character) -> Vec<Moves> {
    let mut out = vec![Moves::default(); c.parents.len()];
    let mut add = |bone: usize, moves: Moves| out[bone] = out[bone] | moves;
    for Channel { slot, .. } in &c.channels {
        if let Slot::Bone(bone, property) = slot {
            let moves = match property {
                Property::Angle => ANGLE,
                Property::At => AT,
                Property::Scale => SCALE,
            };
            add(*bone, moves);
        }
    }
    for bone in c.chains.iter().flat_map(|chain| &chain.bones) {
        add(*bone, ANGLE);
    }
    for leg in &c.legs {
        let [upper, lower, foot] = leg.bones;
        add(upper, ANGLE);
        add(lower, ANGLE | AT);
        add(foot, ANGLE | AT | SCALE);
    }
    for name in c.file.head.facing_left.bones.iter().flatten() {
        let bone = c.bone(name).expect("looked up by the reader");
        add(bone, ANGLE | AT | SCALE);
    }
    out
}

impl Features {
    fn find(body: &Gd<CharacterBody2D>, c: &Character, face: &Face) -> Features {
        let at = |name: &str| place(body, &format!("Rig/Skin/Face/{name}"));
        let lid = |path: &str| {
            let node = placed(body, path, AT);
            let shader = node.node.get_material().expect("an eyelid has a shader");
            Lid {
                node,
                shader: shader.cast(),
                bend: f32::NAN,
            }
        };
        let eye = |e: &bonekit_play::file::Eye| {
            let eye = at(&format!("eye_{}", e.name));
            Eye {
                iris: placed(body, &format!("{eye}/iris"), AT),
                pupil: placed(body, &format!("{eye}/iris/pupil"), SCALE),
                lid: lid(&format!("{eye}/lid")),
                lid_low: lid(&format!("{eye}/lid_low")),
                brow: placed(body, &at(&format!("brow_{}", e.name)), ANGLE | AT),
                eye: placed(body, &eye, AT | SCALE),
            }
        };
        let mouth = |name: &Option<String>| {
            let name = name.as_ref()?;
            let i = face.parts.iter().position(|p| p.name == *name)?;
            Some((i, c.parts.iter().position(|p| p == name)))
        };
        let part = |p: &bonekit_play::file::FacePart| {
            let open = face.mouth_open.as_ref() == Some(&p.name);
            placed(body, &at(&p.name), if open { AT | SCALE } else { AT })
        };
        Features {
            bone: c.bone(&face.bone).expect("looked up by the reader"),
            node: body.get_node_as(&place(body, "Rig/Skin/Face")),
            eyes: face.eyes.iter().map(eye).collect(),
            parts: face.parts.iter().map(part).collect(),
            open: mouth(&face.mouth_open),
            closed: mouth(&face.mouth_closed),
        }
    }

    /// The table "The face" of docs/runtime-spec.md, node by node.
    fn pose(&mut self, c: &Character, face: &Face, pose: &Pose) {
        let [a, b, x, y, left, top] = c.place(pose, self.bone).as_coeffs().map(|x| x as f32);
        let place = Transform2D {
            a: Vector2::new(a, b),
            b: Vector2::new(x, y),
            origin: Vector2::new(left, top),
        };
        if self.node.get_transform() != place {
            self.node.set_transform(place);
        }
        let home = c.joints[self.bone];
        let [lid, lid_bend, brow, mouth, pupil] = pose.face;
        let look = |depth: Pair| Vec2::new(pose.look.x * depth[0], pose.look.y * depth[1]);
        for (e, nodes) in face.eyes.iter().zip(&mut self.eyes) {
            let wide = Vec2::new(1.0 + pose.look.x * e.turn, 1.0);
            nodes.eye.put(0.0, pair(e.at) - home + look(e.depth), wide);
            let iris = pair(e.iris_at) - pair(e.at) + look(face.eye_travel);
            nodes.iris.put(0.0, iris, ONE);
            let grown = Vec2::new(pupil, mix(1.0, pupil, 0.5));
            nodes.pupil.put(0.0, Vec2::ZERO, grown);
            let down = e.lid_at[1] - e.at[1] + mix(-4.0, e.drop, lid);
            let low = mix(110.0, 2.0, smoothstep(0.5, 0.9, lid));
            let bow = mix(-13.0, 18.0, lid_bend);
            let bend = mix(14.0, bow, smoothstep(0.1, 0.85, lid));
            nodes.lid.put(Vec2::new(0.0, down), bend);
            nodes.lid_low.put(Vec2::new(0.0, down + low), bend);
            let lower = Vec2::new(0.0, mix(0.0, 10.0, lid) - brow * 11.0);
            let at = pair(e.brow_at) - home + look(e.brow_depth) + lower;
            nodes.brow.put(-brow * e.tilt, at, ONE);
        }
        let wide = Vec2::new(mix(0.8, 1.0, mouth), mouth);
        for (p, node) in face.parts.iter().zip(&mut self.parts) {
            let scale = if node.moves.scale { wide } else { ONE };
            node.put(0.0, pair(p.at) - home + look(p.depth), scale);
        }
        let shown = |part: Option<usize>| part.is_none_or(|p| pose.shown[p]);
        if let Some((i, part)) = self.open {
            show(&mut self.parts[i].node, mouth > 0.04 && shown(part));
        }
        if let Some((i, part)) = self.closed {
            show(&mut self.parts[i].node, mouth <= 0.04 && shown(part));
        }
    }
}

/// What `Nodes::follow` needs, taken out of the actor so that nothing of it stays borrowed meanwhile.
pub struct Around {
    pub standing: Standing,
    pub area: Option<[f64; 4]>,
    pub stretch: Vec2,
    pub shadow: [f64; 3],
    pub trail: bool,
    pub effects: Vec<Picture>,
}

impl Around {
    pub fn of(actor: &Actor) -> Around {
        Around {
            standing: actor.standing(),
            area: actor.hit_area(),
            stretch: actor.stretch(),
            shadow: actor.shadow(),
            trail: actor.trail(),
            effects: actor.effects().to_vec(),
        }
    }
}
