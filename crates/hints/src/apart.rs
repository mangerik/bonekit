//! What touches in the drawing still touches in every clip. Otherwise a head has left its neck.
//!
//! Every joint keeps some places where the two sides of it touch in the drawing. While one of these pairs of points is
//! still together, the two sides are, and nothing else has to be measured. That is so in nearly every pose, so the
//! distance between the shapes is worked out only where a joint may have a larger gap than any found before.

use bonekit_play::Character;

/// The points of every skin in a pose, or None for one that is hidden.
pub type Moved = Vec<Option<Vec<Point>>>;
type Point = [f32; 2];
type Triangle = [u32; 3];

/// A gap this large is seen, as a part of the height of the character. The examples stay below it.
const GAP: f32 = 0.02;
/// How much larger another gap has to be to take the place of the first, so that a held pose is measured once.
const WORSE: f32 = 0.001;
/// Places to keep for two skins that touch, those nearest to the joint.
const KEPT: usize = 16;

/// A point of one skin that lies in a triangle of another in the drawing.
struct Contact {
    point: (usize, usize),
    on: (usize, Triangle),
    /// How much of each corner of the triangle.
    share: [f32; 3],
}

/// What a bone carries: skin and triangles.
type Carried = Vec<(usize, Vec<Triangle>)>;

struct Joint {
    bone: usize,
    above: usize,
    contacts: Vec<Contact>,
    /// The contact that held last, which most likely holds again.
    last: usize,
    /// The largest gap, its clip and its second.
    worst: Option<(f32, usize, f64)>,
}

pub struct Apart<'c> {
    c: &'c Character,
    built: &'c bonekit_core::Character,
    height: f32,
    carried: Vec<Carried>,
    joints: Vec<Joint>,
}

impl<'c> Apart<'c> {
    pub fn new(built: &'c bonekit_core::Character, c: &'c Character) -> Apart<'c> {
        let mut carried: Vec<Carried> = c.parents.iter().map(|_| vec![]).collect();
        for (n, skin) in c.skins.iter().enumerate() {
            for t in skin.mesh.triangles.as_chunks::<3>().0 {
                // The soft rim is no part of the shape.
                if t.iter().any(|i| skin.mesh.solid[*i as usize] == 0) {
                    continue;
                }
                let Some(bone) = crate::carrier(skin, t[0] as usize) else {
                    continue;
                };
                let own = &mut carried[bone];
                if own.last().is_none_or(|(skin, _)| *skin != n) {
                    own.push((n, vec![]));
                }
                let last = own.last_mut().expect("just added");
                last.1.push(*t);
            }
        }
        let mut joints = vec![];
        for bone in (0..c.parents.len()).filter(|b| !carried[*b].is_empty()) {
            let name = &c.file.head.bones[bone].name;
            let may_leave = built
                .parts
                .iter()
                .any(|p| p.loose && p.bones.contains(name));
            // Its cause is known already, and the hint about it says what to do.
            let misplaced = format!("[bones] {name}: ");
            if may_leave || built.hints.iter().any(|h| h.text.starts_with(&misplaced)) {
                continue;
            }
            let mut above = c.parents[bone];
            while let Some(b) = above.filter(|b| carried[*b].is_empty()) {
                above = c.parents[b];
            }
            let Some(above) = above else {
                continue;
            };
            let contacts = contacts(c, bone, &carried[bone], &carried[above]);
            if !contacts.is_empty() {
                joints.push(Joint {
                    bone,
                    above,
                    contacts,
                    last: 0,
                    worst: None,
                });
            }
        }
        let height = c.bounds[1][1] - c.bounds[0][1];
        Apart {
            c,
            built,
            height,
            carried,
            joints,
        }
    }

    pub fn look(&mut self, clip: usize, second: f64, moved: &Moved) {
        for joint in &mut self.joints {
            let enough = joint
                .worst
                .map_or(self.height * GAP, |w| w.0 + self.height * WORSE);
            // No gap is wider than the way between two points of its sides.
            let mut most = f32::INFINITY;
            let n = joint.contacts.len();
            for i in (joint.last..n).chain(0..joint.last) {
                let Some(d) = joint.contacts[i].length(moved) else {
                    continue;
                };
                most = most.min(d);
                if d <= enough {
                    joint.last = i;
                    break;
                }
            }
            // Without a contact, one side is hidden, or shows only what never touched.
            if most <= enough || most == f32::INFINITY {
                continue;
            }
            let sides = [joint.bone, joint.above].map(|b| corners(&self.carried[b], moved));
            let gap = between(sides, most, enough);
            if gap > enough {
                joint.worst = Some((gap, clip, second));
            }
        }
    }

    /// The clip and what is wrong in it.
    pub fn found(&self) -> impl Iterator<Item = (&'c str, String)> {
        let c = self.c;
        self.joints.iter().filter_map(move |joint| {
            let (gap, clip, second) = joint.worst?;
            let clip = &c.clips[clip].name[..];
            let [bone, above] = [joint.bone, joint.above].map(|b| &c.file.head.bones[b].name);
            let own = self.built.parts.iter().filter(|p| p.bones.contains(bone));
            let own: Vec<&str> = own.map(|p| &p.name[..]).collect();
            let text = format!(
                "what hangs on {bone} ({}) comes off what hangs on {above}, {gap:.0} apart at {second:.2} s, and in the drawing they touch. See it with bonekit look --clip {clip}. If it is meant to fly off, write loose = true in its line of [parts]",
                own.join(", ")
            );
            Some((clip, text))
        })
    }
}

impl Contact {
    /// How far its two points are from each other now, or None while one of them is hidden.
    fn length(&self, moved: &Moved) -> Option<f32> {
        let p = moved[self.point.0].as_ref()?[self.point.1];
        let on = moved[self.on.0].as_ref()?;
        let corners = self.on.1.map(|i| on[i as usize]);
        let at = |k: usize| (0..3).map(|n| self.share[n] * corners[n][k]).sum::<f32>();
        Some((p[0] - at(0)).hypot(p[1] - at(1)))
    }
}

/// Where two sides of a joint touch in the drawing.
fn contacts(c: &Character, bone: usize, own: &Carried, above: &Carried) -> Vec<Contact> {
    let joint = [c.joints[bone].x as f32, c.joints[bone].y as f32];
    let far = |p: Point| (p[0] - joint[0]).hypot(p[1] - joint[1]);
    let mut out = vec![];
    for (from, to) in [(own, above), (above, own)] {
        let sorted = from.iter().map(|(skin, triangles)| {
            let mut points = triangles.concat();
            points.sort_unstable();
            points.dedup();
            let at = |i: &u32| c.skins[*skin].mesh.points[*i as usize];
            points.sort_by(|a, b| far(at(a)).total_cmp(&far(at(b))));
            (*skin, points)
        });
        let sorted: Vec<(usize, Vec<u32>)> = sorted.collect();
        for (on, triangles) in to {
            let points = &c.skins[*on].mesh.points;
            let boxed: Vec<_> = triangles
                .iter()
                .map(|t| (reach(&t.map(|i| points[i as usize])), t))
                .collect();
            let whole = boxed.iter().fold(NOTHING, |all, (r, _)| join(all, *r));
            for (skin, own) in &sorted {
                let places = &c.skins[*skin].mesh.points;
                let hit = |i: &u32| {
                    let p = places[*i as usize];
                    if !holds(&whole, p) {
                        return None;
                    }
                    let near = boxed.iter().filter(|(r, _)| holds(r, p));
                    let mut found = near.filter_map(|(_, t)| {
                        let share = shares(p, t.map(|i| points[i as usize]))?;
                        Some((**t, share))
                    });
                    let (t, share) = found.next()?;
                    Some(Contact {
                        point: (*skin, *i as usize),
                        on: (*on, t),
                        share,
                    })
                };
                out.extend(own.iter().filter_map(hit).take(KEPT));
            }
        }
    }
    out
}

type Reach = [Point; 2];
const NOTHING: Reach = [[f32::INFINITY; 2], [f32::NEG_INFINITY; 2]];

fn reach(points: &[Point]) -> Reach {
    points.iter().fold(NOTHING, |all, p| join(all, [*p, *p]))
}

fn join(a: Reach, b: Reach) -> Reach {
    let low = [0, 1].map(|k| a[0][k].min(b[0][k]));
    [low, [0, 1].map(|k| a[1][k].max(b[1][k]))]
}

fn holds(r: &Reach, p: Point) -> bool {
    (0..2).all(|k| r[0][k] <= p[k] && p[k] <= r[1][k])
}

/// Whether two boxes come nearer to each other than this.
fn near(a: &Reach, b: &Reach, than: f32) -> bool {
    (0..2).all(|k| a[0][k] - b[1][k] < than && b[0][k] - a[1][k] < than)
}

/// How much of each corner makes this point, if it lies in the triangle.
fn shares(p: Point, [a, b, c]: [Point; 3]) -> Option<[f32; 3]> {
    let cross = |a: Point, b: Point, c: Point| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let whole = cross(a, b, c);
    if whole == 0.0 {
        return None;
    }
    let share = [cross(p, b, c), cross(a, p, c), cross(a, b, p)].map(|x| x / whole);
    share.iter().all(|x| *x >= 0.0).then_some(share)
}

type Corners = Vec<([Point; 3], Reach)>;

/// The triangles that a bone carries, where they are now.
fn corners(carried: &Carried, moved: &Moved) -> Corners {
    let shown = carried
        .iter()
        .filter_map(|(skin, triangles)| Some((moved[*skin].as_ref()?, triangles)));
    let all = shown.flat_map(|(points, triangles)| {
        triangles.iter().map(move |t| t.map(|i| points[i as usize]))
    });
    all.map(|t| (t, reach(&t))).collect()
}

/// The distance between two shapes, which is `most` at most. Stops as soon as it is not above `enough`.
fn between([mut a, mut b]: [Corners; 2], mut most: f32, enough: f32) -> f32 {
    let whole = |side: &Corners| side.iter().fold(NOTHING, |all, (_, r)| join(all, *r));
    let (all_a, all_b) = (whole(&a), whole(&b));
    a.retain(|(_, r)| near(r, &all_b, most));
    b.retain(|(_, r)| near(r, &all_a, most));
    b.sort_by(|x, y| x.1[0][0].total_cmp(&y.1[0][0]));
    for (s, r) in &a {
        for (t, q) in &b {
            if q[0][0] > r[1][0] + most {
                break;
            }
            if !near(r, q, most) {
                continue;
            }
            most = most.min(apart(s, t));
            if most <= enough {
                return most;
            }
        }
    }
    most
}

fn apart(a: &[Point; 3], b: &[Point; 3]) -> f32 {
    let inside = |p: &[Point; 3], t: &[Point; 3]| p.iter().any(|p| shares(*p, *t).is_some());
    let sides = |t: &[Point; 3]| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]];
    let (own, other) = (sides(a), sides(b));
    let cross = own.iter().any(|s| other.iter().any(|t| cross(*s, *t)));
    if cross || inside(a, b) || inside(b, a) {
        return 0.0;
    }
    let to = |points: &[Point; 3], sides: &[[Point; 2]; 3]| {
        let all = points
            .iter()
            .flat_map(|p| sides.iter().map(|s| off(*p, *s)));
        all.fold(f32::INFINITY, f32::min)
    };
    to(a, &other).min(to(b, &own))
}

/// Whether two lines cross.
fn cross([a, b]: [Point; 2], [c, d]: [Point; 2]) -> bool {
    let side = |a: Point, b: Point, p: Point| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// How far a point is off a line between two others.
fn off(p: Point, [a, b]: [Point; 2]) -> f32 {
    let way = [b[0] - a[0], b[1] - a[1]];
    let from = [p[0] - a[0], p[1] - a[1]];
    let long = way[0] * way[0] + way[1] * way[1];
    let along = match long > 0.0 {
        true => ((from[0] * way[0] + from[1] * way[1]) / long).clamp(0.0, 1.0),
        false => 0.0,
    };
    (from[0] - way[0] * along).hypot(from[1] - way[1] * along)
}
