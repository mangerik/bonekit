//! A face that is only drawn, once somebody has shown it: what is an eye there, its brow and its mouth. They become parts
//! with names that say so, which is all that the ready-made movements need.

use bonekit_core::{Scene, edit};
use kurbo::{Point, Rect};

use crate::arms::{
    Cut, bounds, call, covers, fresh, inside, place, shapes, split, stand, whole, with_bone,
};

/// What is larger than this part of the drawing is no eye and no mouth.
const LARGE: f64 = 0.08;

#[derive(Clone, Debug, PartialEq)]
pub enum Mouth {
    Drawn(Vec<usize>),
    /// It has none, and this is where one belongs.
    Place(Point),
}

/// What was shown, in shapes of the drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face {
    pub eyes: Vec<Vec<usize>>,
    pub mouth: Option<Mouth>,
}

impl Face {
    /// Two eyes, or one shape that holds both of them.
    pub fn has_both_eyes(&self, scene: &Scene) -> bool {
        let wide = |eye: &Vec<usize>| {
            bounds(scene, eye.iter().copied()).is_some_and(|r| r.width() > 2.2 * r.height())
        };
        self.eyes.len() > 1 || self.eyes.iter().any(wide)
    }

    /// The brows that are drawn above these eyes.
    pub fn brows(&self, scene: &Scene) -> Vec<usize> {
        let of = |one: usize| bounds(scene, std::iter::once(one)).unwrap_or_default();
        let eyes = self.eyes.iter();
        let eyes: Vec<Rect> = eyes
            .filter_map(|e| bounds(scene, e.iter().copied()))
            .collect();
        let above = |r: Rect| {
            eyes.iter().any(|e| {
                let (wide, high) = (r.width() / e.width(), r.height());
                (r.center().x - e.center().x).abs() < 0.4 * e.width()
                    && r.y1 < e.center().y
                    && r.y0 > e.y0 - 1.2 * e.height().max(0.5 * e.width())
                    && (0.4..1.8).contains(&wide)
                    && high < 0.6 * r.width()
            })
        };
        let taken = |i: &usize| self.holds(*i);
        shapes(scene)
            .filter(|i| !taken(i) && above(of(*i)))
            .collect()
    }

    /// How large a mouth can be, in units of the drawing by each other: what is larger under two eyes is a muzzle.
    fn room(&self, scene: &Scene) -> f64 {
        let all = bounds(scene, self.eyes.iter().flatten().copied());
        let all = all.filter(|_| self.has_both_eyes(scene));
        all.map_or(f64::MAX, |r| 0.35 * r.width() * r.width())
    }

    pub fn holds(&self, one: usize) -> bool {
        let mouth = matches!(&self.mouth, Some(Mouth::Drawn(all)) if all.contains(&one));
        mouth || self.eyes.iter().any(|e| e.contains(&one))
    }
}

/// How far a place is from a shape: 0 on it.
fn far(scene: &Scene, one: usize, at: Point) -> f64 {
    if covers(scene, one, at) {
        return 0.0;
    }
    let mesh = &scene.elements[one].mesh;
    let sides = mesh
        .triangles
        .iter()
        .flat_map(|[a, b, c]| [[a, b], [b, c], [c, a]]);
    sides
        .map(|side| {
            let [a, b] = side
                .map(|i| Point::from((mesh.points[*i as usize][0], mesh.points[*i as usize][1])));
            let way = b - a;
            let part = ((at - a).dot(way) / way.hypot2().max(1e-9)).clamp(0.0, 1.0);
            (a + way * part).distance(at)
        })
        .fold(f64::MAX, f64::min)
}

/// The small drawing at this place with everything that lies in it, such as an eye with its pupil and its light.
fn small(scene: &Scene, at: Point, near: f64, not: &Face, is_mouth: bool) -> Option<Vec<usize>> {
    let page = whole(scene)?;
    let of = |one: usize| bounds(scene, std::iter::once(one)).unwrap_or_default();
    let most = match is_mouth {
        true => not.room(scene),
        false => f64::MAX,
    };
    let is_small = |i: &usize| {
        of(*i).area() < (LARGE * page.area()).min(most) && of(*i).width() < 0.6 * page.width()
    };
    let all = shapes(scene).filter(|i| is_small(i) && !not.holds(*i));
    let hit: Vec<(usize, f64)> = all.map(|i| (i, far(scene, i, at))).collect();
    let near = near * page.width().max(page.height());
    let nearest = hit.iter().map(|h| h.1).fold(f64::MAX, f64::min);
    if nearest > near {
        return None;
    }
    let size = |h: &&(usize, f64)| of(h.0).area();
    let one = match is_mouth {
        // A line on a muzzle is the mouth, and the muzzle is not. A tongue is the mouth that it lies in.
        true => {
            let hit: Vec<_> = hit.iter().filter(|h| h.1 <= near).collect();
            let least = hit.iter().map(size).fold(f64::MAX, f64::min);
            let all = hit.into_iter().filter(|h| size(h) <= 8.0 * least);
            all.max_by(|a, b| size(a).total_cmp(&size(b)))?.0
        }
        // Of those that lie on each other there the largest holds the others.
        false => {
            let hit = hit.iter().filter(|h| h.1 <= nearest + 1e-6);
            hit.max_by(|a, b| size(a).total_cmp(&size(b)))?.0
        }
    };
    let r = of(one);
    let room = r.inflate(0.12 * r.width(), 0.12 * r.height());
    let holds = |i: &usize| {
        let own = of(*i);
        *i == one || (own.union(room) == room && own.area() < 1.1 * r.area())
    };
    Some(
        shapes(scene)
            .filter(|i| holds(i) && !not.holds(*i))
            .collect(),
    )
}

/// The eye at this place. None beside the drawing, and why not where no eye is.
pub fn eye(scene: &Scene, at: Point, not: &Face) -> Option<Result<Vec<usize>, &'static str>> {
    if let Some(found) = small(scene, at, 0.008, not, false) {
        return Some(Ok(found));
    }
    shapes(scene).any(|i| covers(scene, i, at)).then_some(Err(
        "No eye is drawn there. An eye has to be a shape of its own.",
    ))
}

/// The mouth at this place, or the place for one. A line is thin, so a press beside it counts as well.
pub fn mouth(scene: &Scene, at: Point, not: &Face) -> Option<Mouth> {
    if let Some(found) = small(scene, at, 0.02, not, true) {
        return Some(Mouth::Drawn(found));
    }
    let on = shapes(scene).any(|i| covers(scene, i, at));
    on.then_some(Mouth::Place(at))
}

/// Every small piece that could be an eye or a mouth, once each, for the keyboard.
pub fn pieces(scene: &Scene, not: &Face, is_mouth: bool) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![];
    for one in shapes(scene) {
        let Some(r) = bounds(scene, std::iter::once(one)) else {
            continue;
        };
        let at = match covers(scene, one, r.center()) {
            true => r.center(),
            false => scene.elements[one]
                .mesh
                .anchors
                .first()
                .map_or(r.center(), |p| Point::new(p[0], p[1])),
        };
        if let Some(found) = small(scene, at, 0.008, not, is_mouth)
            && found.contains(&one)
            && !out.iter().any(|o| found.iter().all(|i| o.contains(i)))
        {
            out.push(found);
        }
    }
    out
}

/// The same shapes, as the largest elements that hold them and nothing else.
fn tidy(scene: &Scene, which: &[usize]) -> Vec<usize> {
    let mut out = vec![];
    for one in which {
        let mut one = *one;
        loop {
            let up = scene.elements[one].up;
            if up == 0 || !inside(scene, &[up]).all(|i| which.contains(&i)) {
                break;
            }
            one = up;
        }
        if !out.contains(&one) {
            out.push(one);
        }
    }
    out
}

/// The two files of a character with this face as parts of their own, each cut out of the part that it was drawn in.
pub fn add([data, drawing]: [&str; 2], face: &Face) -> Result<[String; 2], String> {
    let scene = Scene::read(drawing, None)?;
    let middle = |e: &Vec<usize>| bounds(&scene, e.iter().copied()).map_or(0.0, |r| r.center().x);
    let mut eyes = face.eyes.clone();
    eyes.sort_by(|a, b| middle(a).total_cmp(&middle(b)));
    let both = tidy(&scene, &eyes.concat());
    let mut all: Vec<(Vec<usize>, &str)> = match (&eyes[..], &both[..]) {
        ([], _) => return Err("An eye is missing".into()),
        // Drawn as one, or only one is seen.
        ([_], _) | (_, [_]) => vec![(both, "eyes")],
        _ => {
            let names = ["eye_l", "eye_r"]
                .into_iter()
                .chain(std::iter::repeat("eye"));
            eyes.iter().map(|e| tidy(&scene, e)).zip(names).collect()
        }
    };
    for (brow, name) in face
        .brows(&scene)
        .into_iter()
        .zip(["brow_a", "brow_b", "brow_c", "brow_d"])
    {
        all.push((tidy(&scene, &[brow]), name));
    }
    if let Some(Mouth::Drawn(mouth)) = &face.mouth {
        all.push((tidy(&scene, mouth), "mouth"));
    }
    let each: Vec<(&[usize], &str)> = all.iter().map(|(w, n)| (&w[..], *n)).collect();
    let mut cut = Cut::of(drawing, &each)?;
    let mut out = match data.trim().is_empty() {
        true => {
            let [data, drawing] = stand(&cut.drawing, &[])?;
            cut.take(drawing)?;
            data
        }
        false => data.to_string(),
    };
    let mut on = String::new();
    for (n, (_, name)) in all.iter().enumerate() {
        let bone;
        (out, bone) = split(&out, &mut cut, n, None, "a face")?;
        if n == 0 {
            on = bone;
        }
        let was = cut.arms[n].clone();
        let says = |w: &str| was.split(|c: char| !c.is_alphabetic()).any(|p| p == w);
        let word = name.split('_').next().unwrap_or(name);
        if !says(word) {
            let name = fresh(&cut.scene, name);
            let one = cut.find(&was).ok_or("It is not in the drawing")?;
            let text = edit::rename(&cut.drawing, one, &name)?;
            cut.take(text)?;
            out = call(&out, &was, &name);
            cut.arms[n] = name;
        }
    }
    if let Some(Mouth::Place(at)) = face.mouth {
        out = with_bone(
            &out,
            &format!("mouth = [{on:?}, {}]", place(at, &cut.scene)),
        )?;
    }
    Ok([out, cut.drawing])
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRAWING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400"><g id="all">
<path id="t1" d="M60 20H340V380H60Z"/><ellipse id="t2" cx="200" cy="230" rx="80" ry="50"/>
<circle id="t3" cx="140" cy="130" r="25"/><circle id="t4" cx="260" cy="130" r="25"/><circle id="t5" cx="145" cy="125" r="8"/>
<path id="t6" d="M170 240Q200 262 230 240L226 250Q200 272 174 250Z"/></g></svg>"##;

    #[test]
    fn a_mouth_on_a_muzzle_is_not_the_muzzle() {
        let scene = Scene::read(DRAWING, None).unwrap();
        let at = |x, y| Point::new(x, y);
        let mut face = Face::default();
        for x in [140.0, 260.0] {
            let found = eye(&scene, at(x, 140.0), &face).unwrap().unwrap();
            face.eyes.push(found);
        }
        assert_eq!(face.eyes[0].len(), 2, "the light comes along");
        let Some(Mouth::Drawn(found)) = mouth(&scene, at(200.0, 256.0), &face) else {
            panic!("no mouth");
        };
        let names = found.iter().map(|i| scene.elements[*i].id.as_deref());
        assert_eq!(names.collect::<Vec<_>>(), [Some("t6")]);
        // Where none is drawn a press on the muzzle says where one belongs.
        let beside = mouth(&scene, at(200.0, 200.0), &face);
        assert_eq!(beside, Some(Mouth::Place(at(200.0, 200.0))));
        face.mouth = Some(Mouth::Drawn(found));
        let data = "[character]\nkind = \"mascot\"\norigin = [200, 380]\nshadow = [90, 10]\n\n[bones]\nroot = [\"\", [200, 380]]\nbody = [\"root\", [200, 300]]\n\n\
                    [parts]\nall = { bone = \"body\" }\n";
        let [data, drawing] = add([data, DRAWING], &face).unwrap();
        bonekit_core::compile_text("dog", &data, &drawing).unwrap();
        // What the trace has only counted lies together.
        assert!(
            !data.contains("t1") && data.contains("eye_l") && data.contains("mouth"),
            "{data}"
        );
    }
}
