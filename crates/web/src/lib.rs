//! The runtime for a web page: what bonekit.js calls in WebAssembly. Numbers go in and out directly, texts and lists
//! through memory that both sides see. Nothing here paints.
//!
//! Every `*mut Kind` and `*mut Cast` comes from `bk_read` and `bk_cast`. Only bonekit.js calls these functions, with
//! pointers that it has not given back, and a page has one thread. That is what every `unsafe` below rests on.
#![allow(clippy::missing_safety_doc)]

use std::cell::RefCell;
use std::sync::Arc;

use bonekit_play::{Actor, Character, EVENTS, Layer, Look, Place, Shape, Signal, Vertex};
use kurbo::{Affine, Vec2};
use serde_json::json;

/// A character file that was read. Any number of characters can be made of it.
pub struct Kind(Arc<Character>);

/// A character on the stage.
pub struct Cast {
    c: Arc<Character>,
    actor: Actor,
    /// At the tick before and at the last one.
    looks: [Look; 2],
    numbers: [f64; 14],
    drawn: Vec<f32>,
}

/// Bones of a character, with the one that never moves. As many as the smallest uniform block of WebGL 2 holds.
const BONES: usize = 512;
/// Bones that move one point.
const PULLS: usize = 4;

thread_local! {
    /// What the last call has to say or to hand over. Good until the next call.
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(vec![]) };
}

fn give(bytes: Vec<u8>) -> *const u8 {
    OUT.with_borrow_mut(|out| {
        *out = bytes;
        out.as_ptr()
    })
}

/// What the last call handed over, when its answer was something else.
#[unsafe(no_mangle)]
pub extern "C" fn bk_text() -> *const u8 {
    OUT.with_borrow(|out| out.as_ptr())
}

/// Length of what the last call handed over.
#[unsafe(no_mangle)]
pub extern "C" fn bk_length() -> usize {
    OUT.with_borrow(Vec::len)
}

/// Room for `length` bytes, to be filled and given to `bk_read` or `bk_play`.
#[unsafe(no_mangle)]
pub extern "C" fn bk_room(length: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; length].into_boxed_slice()).cast()
}

unsafe fn taken(at: *mut u8, length: usize) -> Box<[u8]> {
    unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(at, length)) }
}

// --- a character file --------------------------------------------------------

/// Null when the file cannot be used; the last call then says why.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_read(at: *mut u8, length: usize) -> *mut Kind {
    let bytes = unsafe { taken(at, length) };
    let fits = |c: Character| match c.parents.len() < BONES {
        true => Ok(c),
        false => Err(format!("has more than {} bones", BONES - 1)),
    };
    match Character::read(&bytes).and_then(fits) {
        Ok(c) => Box::into_raw(Box::new(Kind(Arc::new(c)))),
        Err(why) => {
            give(why.into_bytes());
            std::ptr::null_mut()
        }
    }
}

/// The shadow, the skins, the pictures: all meshes of a character in the order in which they are handed over.
fn shapes(c: &Character) -> impl Iterator<Item = Shape> {
    let skins = (0..c.skins.len()).map(Shape::Skin);
    let pictures = (0..c.pictures.len()).map(Shape::Picture);
    [Shape::Shadow].into_iter().chain(skins).chain(pictures)
}

/// JSON: the names of things, and for each shape its first corner, how many it has, and the box around it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_describe(kind: *const Kind) -> *const u8 {
    let c = unsafe { &*kind }.0.as_ref();
    let head = &c.file.head;
    let mut first = 0;
    let shapes: Vec<_> = shapes(c)
        .map(|shape| {
            let mesh = c.mesh(shape);
            let edge = |i: usize, pick: fn(f32, f32) -> f32, from: f32| {
                mesh.points.iter().map(|p| p[i]).fold(from, pick)
            };
            let (low, high) = (f32::INFINITY, f32::NEG_INFINITY);
            let count = mesh.triangles.len();
            first += count;
            json!([
                first - count,
                count,
                edge(0, f32::min, low),
                edge(1, f32::min, low),
                edge(0, f32::max, high),
                edge(1, f32::max, high)
            ])
        })
        .collect();
    let clips = c.clips.iter().map(|clip| {
        let once = clip.action.as_ref();
        json!({"name": clip.name, "length": clip.length, "once": once.is_some(), "strikes": once.is_some_and(|a| a.active.is_some()),
            "marks": clip.marks.iter().map(|m| &m.1).collect::<Vec<_>>()})
    });
    let text = json!({
        "name": head.name,
        "mascot": c.is_mascot(),
        "size": head.size,
        "box": c.bounds,
        "fits": head.fitted.map(|[x, y, w, h]| [x, y, x + w, y + h]),
        "clips": clips.collect::<Vec<_>>(),
        "states": c.states.iter().map(|s| &s.clip.name).collect::<Vec<_>>(),
        "values": c.values.iter().map(|v| json!({"name": v.name, "clip": v.clip})).collect::<Vec<_>>(),
        "on": head.on,
        "again": head.seen_again,
        "forget": head.follow.as_ref().map(|f| f.forget),
        "legs": c.legs.iter().map(|l| &l.name).collect::<Vec<_>>(),
        "bones": head.bones.iter().map(|b| &b.name).collect::<Vec<_>>(),
        "atlas": [head.atlas.width, head.atlas.height],
        "dust": head.dust,
        "shapes": shapes,
    });
    give(text.to_string().into_bytes())
}

/// The points of all shapes, 36 bytes each: place and place in the atlas (f32 x 4), four bones (u16), how strongly each
/// pulls (u16, 65535 is all), and whether the point lies inside the shape (f32). Bone 0 never moves.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_points(kind: *const Kind) -> *const u8 {
    let c = unsafe { &*kind }.0.as_ref();
    let mut out = vec![];
    for shape in shapes(c) {
        let mesh = c.mesh(shape);
        let mut pulls = vec![[(0u16, 0.0f32); PULLS]; mesh.points.len()];
        if let Shape::Skin(n) = shape {
            for (bone, first, values) in &c.skins[n].weights {
                for (pull, w) in pulls[*first..].iter_mut().zip(values) {
                    // shortcut: a fifth bone takes the place of the weakest; the compiler never gives more than three.
                    let weakest = pull.iter_mut().min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some(place) = weakest.filter(|p| p.1 < *w) {
                        *place = (*bone as u16 + 1, *w);
                    }
                }
            }
        } else {
            pulls.fill([(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]);
        }
        for (i, pull) in pulls.iter().enumerate() {
            for n in mesh.points[i].iter().chain(&mesh.uvs[i]) {
                out.extend(n.to_le_bytes());
            }
            pull.iter().for_each(|p| out.extend(p.0.to_le_bytes()));
            let share = |w: f32| (w * 65535.0).round() as u16;
            pull.iter()
                .for_each(|p| out.extend(share(p.1).to_le_bytes()));
            out.extend(f32::from(mesh.solid[i]).to_le_bytes());
        }
    }
    give(out)
}

/// The corners of all triangles of all shapes, as u32.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_corners(kind: *const Kind) -> *const u8 {
    let c = unsafe { &*kind }.0.as_ref();
    let (mut out, mut base) = (vec![], 0);
    for shape in shapes(c) {
        let mesh = c.mesh(shape);
        let corners = mesh.triangles.iter().map(|i| (base + i).to_le_bytes());
        out.extend(corners.flatten());
        base += mesh.points.len() as u32;
    }
    give(out)
}

/// The atlas, RGBA.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_colors(kind: *const Kind) -> *const u8 {
    give(unsafe { &*kind }.0.colors.clone())
}

const NOWHERE: [f32; 4] = [f32::INFINITY, f32::INFINITY, -f32::INFINITY, -f32::INFINITY];

/// A box made wider so that it holds these points.
fn around(from: [f32; 4], points: &[Vertex]) -> [f32; 4] {
    points.iter().fold(from, |b, v| {
        let [x, y] = v.at;
        [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]
    })
}

/// Left, top, right and bottom of what a clip draws in the drawing, at so many moments from its beginning to its end. The
/// lasting states count on behind the clips, and behind them comes what follows a point, in so many directions. As f32, without the shadow. Moves every point, so it is for once and not for every frame.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_reach(kind: *const Kind, clip: usize, moments: u32) -> *const u8 {
    let c = unsafe { &*kind }.0.as_ref();
    let mut reach = NOWHERE;
    let state = clip.checked_sub(c.clips.len());
    let length = match state {
        None => c.clips[clip].length,
        Some(s) => c.states.get(s).map_or(0.0, |s| s.clip.length),
    };
    for n in 0..moments {
        let time = length * f64::from(n) / f64::from(moments.max(2) - 1);
        let (mut pose, playing) = match state {
            Some(state) if state == c.states.len() => {
                let way = std::f64::consts::TAU * f64::from(n) / f64::from(moments);
                (c.follow_pose(Vec2::from_angle(way)), None)
            }
            Some(state) => (c.state_pose(state, time), None),
            None => (c.pose(clip, time), Some((clip, time))),
        };
        // What only fades in later needs its room as well.
        pose.seen.fill(1.0);
        let frame = c.frame(&pose, playing);
        reach = around(reach, &frame.vertices[c.shadow.points.len()..]);
    }
    give(reach.iter().flat_map(|n| n.to_le_bytes()).collect())
}

// --- a character on the stage ------------------------------------------------

#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_cast(kind: *const Kind, x: f64, y: f64, seed: u32) -> *mut Cast {
    let c = &unsafe { &*kind }.0;
    let mut actor = Actor::new(c, Vec2::new(x, y), seed);
    let look = actor.look();
    Box::into_raw(Box::new(Cast {
        c: Arc::clone(c),
        actor,
        looks: [look.clone(), look],
        numbers: [0.0; 14],
        drawn: vec![],
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_leave(cast: *mut Cast) {
    drop(unsafe { Box::from_raw(cast) });
}

/// The orders of docs/runtime-spec.md. Those that can be refused answer.
macro_rules! orders {
    ($($name:ident($actor:ident $(, $arg:ident: $type:ty)*) $(-> $answer:ty)? $body:block)*) => {$(
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(cast: *mut Cast $(, $arg: $type)*) $(-> $answer)? {
            let $actor = unsafe { &mut (*cast).actor };
            $body
        }
    )*};
}
orders! {
    bk_move(a, direction: f64, run: bool) { a.go(direction, run) }
    bk_jump(a) { a.jump() }
    bk_attack(a, again: bool) -> bool { a.attack(again) }
    bk_block(a, on: bool) { a.block(on) }
    bk_stun(a, seconds: f64) { a.stun(seconds) }
    bk_hurt(a, x: f64, y: f64) -> bool { a.hurt(Vec2::new(x, y)) }
    bk_defeat(a) { a.defeat() }
    bk_revive(a) { a.revive() }
    bk_hit_stop(a, seconds: f64) { a.hit_stop(seconds) }
    bk_face(a, direction: f64) { a.face_towards(direction) }
    bk_touched(a, target: u32, x: f64) { a.touched(target, x) }
    bk_look(a, x: f64, y: f64) -> bool { a.look_at(Some(Vec2::new(x, y))) }
    bk_look_ahead(a) { a.look_at(None); }
    bk_calm(a, on: bool) { a.reduced_motion = on }
    bk_size(a, size: f64) { a.size = size }
    bk_speeds(a, walk: f64, run: f64, jump: f64, gravity: f64) {
        (a.walk_speed, a.run_speed, a.jump_speed, a.gravity) = (walk, run, jump, gravity);
    }
}

/// `clip` counts as in `bk_describe`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_play(cast: *mut Cast, clip: usize) -> bool {
    let cast = unsafe { &mut *cast };
    let clip = cast.c.clips.get(clip);
    clip.is_some_and(|clip| cast.actor.play(&clip.name))
}

/// `event` counts as in `EVENTS` of bonekit.js.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_react(cast: *mut Cast, event: usize) -> bool {
    unsafe { &mut *cast }.actor.react(EVENTS[event])
}

/// `state` counts as in `bk_describe`. True if it was not so before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_set(cast: *mut Cast, state: usize, on: bool) -> bool {
    let cast = unsafe { &mut *cast };
    let changes = cast.actor.is_on(state) != on;
    cast.actor.set(&cast.c.states[state].clip.name, on);
    changes
}

/// `value` counts as in `bk_describe`. Whether that gave it another number.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_give(cast: *mut Cast, value: usize, number: f64) -> bool {
    let cast = unsafe { &mut *cast };
    let before = cast.actor.value(value);
    cast.actor.set_value(&cast.c.values[value].name, number);
    cast.actor.value(value) != before
}

/// The number that a value was given last.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_number(cast: *const Cast, value: usize) -> f64 {
    unsafe { &*cast }.actor.value(value)
}

/// The page puts the character somewhere else, without a way in between.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_place(cast: *mut Cast, x: f64, y: f64) {
    let cast = unsafe { &mut *cast };
    cast.actor.put(Vec2::new(x, y));
    cast.looks = [(); 2].map(|()| Look {
        at: Vec2::new(x, y),
        ..cast.looks[1].clone()
    });
}

/// False while a hit stop holds it, and for a mascot, which no world moves. Otherwise `bk_state` has the speed it asks for, and `bk_arrive` has to follow.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_tick(cast: *mut Cast, dt: f64) -> bool {
    unsafe { &mut *cast }.actor.tick(dt).is_some()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_arrive(cast: *mut Cast, x: f64, y: f64, vx: f64, vy: f64, floor: bool) {
    unsafe { &mut *cast }.actor.arrive(Place {
        at: Vec2::new(x, y),
        speed: Vec2::new(vx, vy),
        floor,
    });
}

/// The next signal: its number in the list of bonekit.js, and 65536 times what belongs to it. -1 when there is none.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_signal(cast: *mut Cast) -> f64 {
    let Some(signal) = unsafe { &mut *cast }.actor.signal() else {
        return -1.0;
    };
    let (number, what) = match signal {
        Signal::AttackStarted => (0, 0),
        Signal::HitStarted => (1, 0),
        Signal::Hit(target) => (2, target as usize),
        Signal::HitEnded => (3, 0),
        Signal::AttackFinished => (4, 0),
        Signal::HurtFinished => (5, 0),
        Signal::Blocked => (6, 0),
        Signal::StunFinished => (7, 0),
        Signal::DefeatFinished => (8, 0),
        Signal::Revived => (9, 0),
        Signal::ClipFinished(clip) => (10, clip),
        Signal::Landed => (11, 0),
        Signal::Footstep(leg) => (12, leg),
        Signal::ClipMark(clip, mark) => (13, clip + 65536 * mark),
        Signal::ClipCompleted(clip) => (14, clip),
        Signal::ClipCut(clip) => (15, clip),
    };
    f64::from(number) + 65536.0 * what as f64
}

/// After the signals: the pose of this tick.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_pose(cast: *mut Cast) {
    let cast = unsafe { &mut *cast };
    cast.looks.swap(0, 1);
    cast.looks[1] = cast.actor.look();
}

/// After the pose: whether it stays like this until an order comes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_rests(cast: *const Cast) -> bool {
    unsafe { &*cast }.actor.rests()
}

/// Place and speed, whether it stands, its facing, whether it can act, the number of the strike, whether it is down, and
/// the hit area: whether there is one, left, top, width and height from the character.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_state(cast: *mut Cast) -> *const f64 {
    let cast = unsafe { &mut *cast };
    let a = &cast.actor;
    let on = |yes| f64::from(u8::from(yes));
    let Place { at, speed, floor } = a.place();
    let hit = a.hit_area();
    let [left, top, wide, high] = hit.unwrap_or_default();
    cast.numbers = [
        at.x,
        at.y,
        speed.x,
        speed.y,
        on(floor),
        a.facing(),
        on(a.can_act()),
        f64::from(a.strike()),
        on(a.is_down()),
        on(hit.is_some()),
        left,
        top,
        wide,
        high,
    ];
    cast.numbers.as_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_state_name(cast: *const Cast) -> *const u8 {
    give(unsafe { &*cast }.actor.state().as_bytes().to_vec())
}

/// Numbers for each piece in `bk_draw`.
const PIECE: usize = 11;

/// Everything to draw, `t` of the way from the tick before to the last one, as f32. First how many pieces, bones and puffs
/// of dust there are, and where the character stands in the world. Then for each piece: its shape, its layer (0 the body, 2n+1 inside eye n, 2n+2 the mask of eye n),
/// how much of it is seen, the six numbers that bring its points into the world, and the two of its arc. Before
/// pieces that make one picture stands one more: how many they are, -1, how much of it is seen, and what brings a square
/// to the box around them. Then for each bone
/// two rows of four numbers. Then for each puff its place in the world and its scale.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_draw(cast: *mut Cast, t: f64) -> *const f32 {
    let cast = unsafe { &mut *cast };
    let [old, new] = &cast.looks;
    draw(&cast.c, &old.towards(new, t), &cast.actor, &mut cast.drawn);
    cast.drawn.as_ptr()
}

/// For pictures of single poses: a clip at a moment, standing at 0 0 as it was built. The same numbers as `bk_draw`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bk_still(cast: *mut Cast, clip: usize, time: f64) -> *const f32 {
    let cast = unsafe { &mut *cast };
    let size = cast.c.file.head.size;
    let look = Look {
        pose: cast.c.pose(clip, time),
        at: Vec2::ZERO,
        stretch: Vec2::new(size, size),
        shadow: [0.0, 1.0, 1.0],
    };
    let fresh = Actor::new(&cast.c, Vec2::ZERO, 0);
    draw(&cast.c, &look, &fresh, &mut cast.drawn);
    cast.drawn.as_ptr()
}

fn draw(c: &Character, look: &Look, actor: &Actor, out: &mut Vec<f32>) {
    let pieces = look.pieces(c, actor.effects());
    let moves = c.moves(&look.pose);
    let puffs = actor.puffs();
    let world =
        Affine::translate(look.at) * Affine::scale_non_uniform(look.stretch.x, look.stretch.y);
    out.clear();
    out.reserve(5 + PIECE * pieces.len() + 8 * (moves.len() + 1) + 3 * puffs.len());
    out.extend([pieces.len(), moves.len() + 1, puffs.len()].map(|n| n as f32));
    out.extend([look.at.x as f32, look.at.y as f32]);
    let mut last = None;
    for (i, p) in pieces.iter().enumerate() {
        if let Some(group) = p.group.filter(|_| p.group != last) {
            out[0] += 1.0;
            let run = pieces[i..].iter().take_while(|q| q.group == p.group);
            let run = &pieces[i..i + run.count()];
            let [x0, y0, x1, y1] = around(NOWHERE, &c.draw(&look.pose, run).vertices);
            out.extend([run.len() as f32, -1.0, group.alpha]);
            let place = [x1 - x0, 0.0, 0.0, y1 - y0, x0, y0].map(f64::from);
            out.extend((world * Affine::new(place)).as_coeffs().map(|n| n as f32));
            out.extend([0.0; 2]);
        }
        last = p.group;
        let shape = match p.shape {
            Shape::Shadow => 0,
            Shape::Skin(n) => 1 + n,
            Shape::Picture(n) => 1 + c.skins.len() + n,
        };
        let layer = match p.layer {
            Layer::Body => 0,
            Layer::Inside(n) => 2 * n + 1,
            Layer::Mask(n) => 2 * n + 2,
        };
        out.extend([shape as f32, layer as f32, p.alpha]);
        out.extend((world * p.by).as_coeffs().map(|n| n as f32));
        out.extend([p.arc.drop as f32, p.arc.middle as f32]);
    }
    for m in std::iter::once(&Affine::IDENTITY).chain(&moves) {
        let [a, b, c, d, e, f] = m.as_coeffs().map(|n| n as f32);
        out.extend([a, c, e, 0.0, b, d, f, 0.0]);
    }
    for p in puffs {
        out.extend([p.at.x, p.at.y, p.scale].map(|n| n as f32));
    }
}
