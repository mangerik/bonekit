//! What a character has to move with: a trunk, a head, arms, wings and front legs, found in its bones and its drawing.

use bonekit_play::{Character, Pose};
use kurbo::{Point, Vec2};
use libm::{atan2, cos, sin};

use crate::art::Top;
use crate::face::{Face, Looks, is_ear};

const DEGREE: f64 = std::f64::consts::PI / 180.0;
/// Words in the name of a bone that make it an arm. Others are never guessed.
const ARMS: [&str; 9] = [
    "arm", "arms", "hand", "wing", "paw", "lengan", "tangan", "sayap", "flipper",
];
const WINGS: [&str; 2] = ["wing", "sayap"];
/// More joints than these are no arm of a shoulder, an elbow and a hand.
const JOINTS: usize = 3;

/// The words in the name of a bone, without numbers.
fn words(name: &str) -> impl Iterator<Item = String> + '_ {
    let all = name.split(|c: char| !c.is_alphabetic());
    all.filter(|w| !w.is_empty()).map(str::to_lowercase)
}

fn is_arm(name: &str) -> bool {
    let of_two_legs = ["an_u", "an_l", "an_h", "af_u", "af_l", "af_h"];
    of_two_legs.contains(&name) || words(name).any(|w| ARMS.contains(&&w[..]))
}

/// An arm, a wing or a front paw that hangs on the body.
pub struct Arm {
    /// Shoulder, elbow, hand, as far as it has them.
    pub bones: Vec<usize>,
    pub is_wing: bool,
    /// Drawn before the head, so the head hides it.
    pub behind: bool,
    /// Its joints and its tip while the character stands.
    pub joints: Vec<Point>,
    /// Something is in its hand.
    pub holds: bool,
    /// Points of the drawing on its last bone, and of what it holds, against the last joint, while the character stands.
    pub hand: Vec<Vec2>,
}

impl Arm {
    /// The direction of each piece while the character stands: 0 hangs down, 90 points to `out`, 180 is straight up.
    pub fn stands(&self, out: f64) -> Vec<f64> {
        let two = self.joints.windows(2);
        two.map(|w| direction(w[1] - w[0], out)).collect()
    }

    pub fn lengths(&self) -> Vec<f64> {
        let two = self.joints.windows(2);
        two.map(|w| (w[1] - w[0]).hypot()).collect()
    }

    /// Where its joints and the points of its hand are when its pieces point there.
    pub fn at(&self, out: f64, to: &[f64], by: Vec2) -> (Vec<Point>, Vec<Point>) {
        let mut joints = vec![self.joints[0] + by];
        for (n, long) in self.lengths().iter().enumerate() {
            let way = to[n] * DEGREE;
            let last = joints[n];
            joints.push(last + Vec2::new(sin(way) * out, cos(way)) * *long);
        }
        let last = self.bones.len() - 1;
        let turn = -out * (to[last] - self.stands(out)[last]) * DEGREE;
        let (s, c) = (sin(turn), cos(turn));
        let hand = self.hand.iter();
        let hand = hand
            .map(|p| joints[last] + Vec2::new(c * p.x - s * p.y, s * p.x + c * p.y))
            .collect();
        (joints, hand)
    }
}

pub fn direction(way: Vec2, out: f64) -> f64 {
    atan2(way.x * out, way.y) / DEGREE
}

/// A convex edge around points, its corners one way round.
pub struct Edge(Vec<Point>);

impl Edge {
    pub fn around(mut points: Vec<Point>) -> Option<Edge> {
        points.sort_by(|a, b| (a.x, a.y).partial_cmp(&(b.x, b.y)).expect("numbers"));
        let mut out: Vec<Point> = vec![];
        for pass in 0..2 {
            let from = out.len();
            let all: Vec<Point> = match pass {
                0 => points.clone(),
                _ => points.iter().rev().copied().collect(),
            };
            for p in all {
                while out.len() >= from + 2 {
                    let [a, b] = [out[out.len() - 2], out[out.len() - 1]];
                    if (b - a).cross(p - a) > 0.0 {
                        break;
                    }
                    out.pop();
                }
                out.push(p);
            }
            out.pop();
        }
        (out.len() >= 3).then_some(Edge(out))
    }

    /// How far a point lies inside, and below 0 how far about it lies outside.
    pub fn depth(&self, p: Point) -> f64 {
        let next = self.0.iter().cycle().skip(1);
        let sides = self.0.iter().zip(next);
        let depths = sides.map(|(a, b)| {
            let way = *b - *a;
            way.cross(p - *a) / way.hypot().max(1e-9)
        });
        depths.fold(f64::MAX, f64::min)
    }
}

pub struct Body<'c> {
    pub c: &'c Character,
    /// Looks at us, and not to the right.
    pub front: bool,
    /// A drawn thing of a page.
    pub ui: bool,
    pub trunk: Option<usize>,
    /// The chain between the trunk and the head, then the head.
    pub neck: Vec<usize>,
    pub head: Option<usize>,
    pub arms: Vec<Arm>,
    /// Front legs of one that walks on four, the near one first.
    pub paws: Vec<usize>,
    /// Its height, which distances are parts of.
    pub tall: f64,
    /// What an arm behind the head keeps clear of: the head, or else the face.
    pub edge: Option<Edge>,
    /// Around the eyes and the mouth, which an arm before the head keeps clear of.
    pub face: Option<Edge>,
    pub eyes: Option<Edge>,
    /// Right under the mouth, or at the lower edge of the head.
    pub chin: Option<Point>,
    pub(crate) stands: Pose,
    pub(crate) looks: Option<Looks>,
    /// Its mouth and its eyes, as they are drawn.
    pub(crate) drawn: Option<Face>,
    /// Ears and the like, which come after the head.
    pub(crate) ears: Vec<usize>,
    /// Where stars go round, and the bone that they follow.
    pub(crate) top: Option<Top>,
    pub(crate) tops: usize,
}

/// Lower and higher corner of what it is made of, without what was drawn for a movement and is not seen.
fn bounds(c: &Character) -> [[f32; 2]; 2] {
    let ready = |name: &str| {
        let show = format!("{name}.show");
        let hidden = c
            .channels
            .iter()
            .any(|k| k.name == show && k.rest[0] == 0.0);
        hidden && crate::art::is_ready(name)
    };
    let (own, made): (Vec<_>, Vec<_>) = c
        .skins
        .iter()
        .zip(&c.file.head.skins)
        .partition(|(_, h)| !h.parts.iter().any(|p| ready(&p.name)));
    if made.is_empty() {
        return c.bounds;
    }
    let mut out = [[f32::MAX; 2], [f32::MIN; 2]];
    for p in own.iter().flat_map(|s| &s.0.mesh.points) {
        for n in 0..2 {
            out[0][n] = out[0][n].min(p[n]);
            out[1][n] = out[1][n].max(p[n]);
        }
    }
    out
}

impl<'c> Body<'c> {
    /// Whether it is known where its eyes are, so that a mouth can be drawn for it.
    pub fn has_face(&self) -> bool {
        self.drawn.is_some() && self.top.is_some()
    }

    /// `data` and `drawing` are the two files that the character was made of.
    pub fn of(c: &'c Character, [data, drawing]: [&str; 2]) -> Body<'c> {
        let head = &c.file.head;
        let ui = head.fitted.is_some();
        let idle = c.clip("idle").expect("looked up when the file was read");
        let stands = c.pose(idle, 0.0);
        let placed = c.placed(&stands);
        let moves = c.moves(&stands);
        let joint = |b: usize| placed[b] * Point::ZERO;
        let bones = &head.bones;
        let under = |b: usize, of: usize| {
            let mut now = Some(b);
            while let Some(one) = now {
                if one == of {
                    return true;
                }
                now = c.parents[one];
            }
            false
        };
        let swings = |b: usize| c.chains.iter().any(|chain| chain.bones.contains(&b));
        let steps = |b: usize| c.legs.iter().any(|leg| leg.bones.contains(&b));
        let root = c.parents.iter().position(Option::is_none);
        let solid = |b: usize| !swings(b) && !steps(b);
        let named = |b: usize, name: &str| bones[b].name == name;
        let trunk = (0..bones.len()).find(|b| c.parents[*b] == root && solid(*b) && !ui);
        let the_face = head.face.as_ref().filter(|_| !ui);
        let face = the_face.and_then(|f| c.bone(&f.bone));
        let by_name =
            || (0..bones.len()).find(|b| solid(*b) && (named(*b, "head") || named(*b, "kepala")));
        let found = face.or_else(by_name).filter(|_| !ui);
        let found = found.filter(|b| Some(*b) != trunk && Some(*b) != root);
        let mut neck = vec![];
        let mut now = found;
        while let Some(b) = now.filter(|b| Some(*b) != trunk && Some(*b) != root) {
            if named(b, "chest") || named(b, "spine") {
                break;
            }
            neck.insert(0, b);
            now = c.parents[b];
        }

        // Every solid point with the bones it follows, where it is while the character stands.
        let points = |of: &dyn Fn(usize) -> bool| -> Vec<(usize, Point)> {
            let mut out = vec![];
            for (n, skin) in c.skins.iter().enumerate() {
                if skin.switch.is_some_and(|p| !stands.shown[p]) {
                    continue;
                }
                let moved = skin.moved(&moves);
                for (bone, first, weights) in &skin.weights {
                    if !of(*bone) {
                        continue;
                    }
                    for (i, w) in weights.iter().enumerate() {
                        let p = moved[first + i];
                        if *w > 0.5 && skin.mesh.solid[first + i] > 0 {
                            out.push((n, Point::new(p[0].into(), p[1].into())));
                        }
                    }
                }
            }
            out
        };
        let of_head: Vec<(usize, Point)> = match found {
            Some(h) => points(&|b| under(b, h) && !swings(b)),
            None => vec![],
        };
        // Pictures lie in front of the face too, so what is drawn first counts.
        let head_skin = of_head.iter().map(|p| p.0).min();

        let mut arms = vec![];
        for b in 0..bones.len() {
            let from = c.parents[b];
            if ui || !solid(b) || !is_arm(&bones[b].name) {
                continue;
            }
            if from.is_some_and(|p| is_arm(&bones[p].name)) {
                continue;
            }
            let mut line = vec![b];
            while line.len() < JOINTS {
                let last = line[line.len() - 1];
                let mut next = (0..bones.len())
                    .filter(|k| c.parents[*k] == Some(last) && is_arm(&bones[*k].name))
                    .filter(|k| solid(*k));
                match (next.next(), next.next()) {
                    (Some(one), None) => line.push(one),
                    _ => break,
                }
            }
            let last = line[line.len() - 1];
            let own = points(&|k| k == last);
            let skin = own.iter().map(|p| p.0).max();
            let all: Vec<Point> = own.iter().map(|p| p.1).collect();
            let mut joints: Vec<Point> = line.iter().map(|b| joint(*b)).collect();
            let end = joints[joints.len() - 1];
            let far = |p: &&Point| (**p - end).hypot2();
            let Some(tip) = all.iter().max_by(|a, b| far(a).total_cmp(&far(b))) else {
                continue;
            };
            let long = (*tip - end).hypot();
            if long < 1.0 {
                continue;
            }
            // Along the middle of what is drawn, and not to a corner of it.
            let ends = all.iter().filter(|p| (**p - end).hypot() > long * 0.8);
            let (sum, count) =
                ends.fold((Vec2::ZERO, 0.0), |(sum, n), p| (sum + (*p - end), n + 1.0));
            joints.push(end + (sum / count).normalize() * long);
            // The outer half is the hand, a stick has no other.
            let outer = all.iter().filter(|p| (**p - end).hypot() > long * 0.45);
            let mut hand: Vec<Vec2> = outer.map(|p| *p - end).collect();
            // And what it holds.
            let held = points(&|k| k != last && under(k, last) && !swings(k));
            hand.extend(held.iter().map(|p| p.1 - end));
            let holds = !held.is_empty();
            let step = hand.len().div_ceil(40);
            arms.push(Arm {
                is_wing: words(&bones[b].name).any(|w| WINGS.contains(&&w[..])),
                behind: head_skin.is_some_and(|h| skin.is_some_and(|s| s < h)),
                bones: line,
                holds,
                joints,
                hand: hand.into_iter().step_by(step.max(1)).collect(),
            });
        }
        arms.sort_by(|a, b| a.joints[0].x.total_cmp(&b.joints[0].x));

        let tall = match head.fitted {
            Some(b) => b[3],
            None if head.collision[1] > 0.0 => head.collision[1],
            None => {
                let [low, high] = bounds(c);
                f64::from(high[1] - low[1])
            }
        };
        let two_legs = c.bone("an_u").is_some() || c.bone("ln_u").is_some();
        let eyes = the_face.map(|f| &f.eyes).filter(|e| !e.is_empty());
        let looks_at_us = eyes.is_none_or(|eyes| {
            let mid = eyes.iter().map(|e| e.at[0]).sum::<f64>() / eyes.len() as f64;
            let from = found.or(trunk).map_or(mid, |b| c.joints[b].x);
            let narrow = eyes.iter().map(|e| e.width).fold(1.0, f64::min);
            (mid - from).abs() < 0.05 * tall && narrow > 0.85
        });
        let front = c.is_mascot() && !two_legs && c.legs.len() < 3 && looks_at_us;

        let by = face.map(|b| moves[b]);
        let of_face = |p: [f64; 2]| by.map(|m| m * Point::new(p[0], p[1]));
        let mut seen: Vec<Point> = vec![];
        let mut mouth = None;
        let mut only_eyes = vec![];
        if let Some(f) = the_face {
            for e in &f.eyes {
                let r = 0.05 * tall * e.width;
                for (x, y) in [(-r, -r), (r, -r), (r, r), (-r, r)] {
                    seen.extend(of_face([e.at[0] + x, e.at[1] + y]));
                }
            }
            only_eyes = seen.clone();
            let is_mouth = |name: &String| {
                [&f.mouth_closed, &f.mouth_open]
                    .iter()
                    .any(|m| m.as_ref() == Some(name))
            };
            for p in f.parts.iter().filter(|p| is_mouth(&p.name)) {
                let at = of_face(p.at);
                seen.extend(at);
                mouth = mouth.or(at);
            }
        }
        let of_head: Vec<Point> = of_head.into_iter().map(|p| p.1).collect();
        let low = of_head.iter().map(|p| p.y).fold(f64::MIN, f64::max);
        let chin = match (mouth, found) {
            (Some(m), Some(_)) => {
                // Between the mouth and the edge under it: a hand there hides neither.
                let under = of_head.iter().filter(|p| (p.x - m.x).abs() < 0.03 * tall);
                let under = under.map(|p| p.y).fold(m.y, f64::max);
                Some(Point::new(m.x, m.y + (under - m.y).max(0.05 * tall)))
            }
            (None, Some(h)) => Some(Point::new(joint(h).x, low)),
            _ => None,
        };
        let mut paws: Vec<usize> = match c.legs.len() >= 4 {
            true => (0..c.legs.len()).collect(),
            false => vec![],
        };
        // The two in front, and of these the near one, which stands lower in the picture.
        paws.sort_by(|a, b| c.legs[*b].ball.x.total_cmp(&c.legs[*a].ball.x));
        paws.truncate(2);
        paws.sort_by(|a, b| c.legs[*b].ball.y.total_cmp(&c.legs[*a].ball.y));
        let looks = Looks::read(data, drawing).filter(|_| !ui);
        let drawn = looks.as_ref().and_then(Looks::face);
        let tops = found.or(trunk).unwrap_or(0);
        let carries = |name: &str| {
            let bone = c.bone(name);
            bone.is_some_and(|b| match found {
                Some(head) => under(b, head) && !swings(b),
                None => b == tops,
            })
        };
        let on_it = |name: &str| c.bone(name).is_some_and(|b| under(b, tops));
        let tips = looks.as_ref().and_then(|l| l.crown(&on_it, true));
        let top = looks
            .as_ref()
            .and_then(|l| l.crown(&carries, false))
            .map(|r| {
                let wide = r.width().clamp(0.3 * tall, 1.1 * tall);
                let star = 0.085 * wide;
                Top {
                    // Drawn on the head, so that the character is not larger with them.
                    at: Point::new(r.center().x, r.y0 + 1.8 * star),
                    around: 0.3 * wide,
                    // Halfway up the ears. One that is very long stays behind them.
                    lift: tips.map_or(0.0, |t| (0.6 * (r.y0 - t.y0)).clamp(0.0, 2.0 * star)),
                    star,
                }
            });
        let ears = (0..bones.len()).filter(|b| {
            let first = c.parents[*b].is_none_or(|p| !is_ear(&bones[p].name));
            solid(*b) && is_ear(&bones[*b].name) && first
        });
        let ears = ears.collect();
        let face = Edge::around(seen.clone());
        let edge = Edge::around(if of_head.len() > 2 { of_head } else { seen });
        Body {
            c,
            front,
            ui,
            trunk,
            neck,
            head: found,
            arms,
            paws,
            tall,
            edge,
            face,
            eyes: Edge::around(only_eyes),
            chin,
            stands,
            looks,
            drawn,
            ears,
            top,
            tops,
        }
    }

    /// To which side the arm goes when it moves away from the body.
    pub fn side(&self, arm: usize) -> f64 {
        let middle = self.trunk.map_or(0.0, |b| {
            let placed = self.c.place(&self.stands, b);
            (placed * Point::ZERO).x
        });
        match self.front {
            true if self.arms[arm].joints[0].x < middle => -1.0,
            true => 1.0,
            // From the side the near one goes back when it is lifted, as a shoulder that is turned to us does.
            false if self.arms.len() > 1 && arm == 0 => -1.0,
            false => 1.0,
        }
    }
}
