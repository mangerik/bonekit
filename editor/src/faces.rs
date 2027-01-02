//! A face that is only drawn, once somebody has shown it: what is an eye there, its brow and its mouth. They become parts
//! with names that say so, which is all that the ready-made movements need.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

use bonekit_core::{Scene, edit};
use bonekit_hints::paint::{Canvas, View};
use bonekit_play::{Character, Clip, Frame};
use kurbo::{Point, Rect};

use crate::arms::{
    Cut, Way, bounds, call, covers, fresh, inside, place, shapes, split, stand, with_bone,
};
use crate::text::Outline;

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

    /// Where a mouth belongs if none is drawn: below the eyes, as far as they are apart.
    pub fn below(&self, scene: &Scene) -> Option<Point> {
        let eyes = bounds(scene, self.eyes.iter().flatten().copied())?;
        let wide = match self.has_both_eyes(scene) {
            true => eyes.width(),
            false => 2.5 * eyes.width(),
        };
        Some(Point::new(eyes.center().x, eyes.center().y + 0.5 * wide))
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

/// The shapes of a drawing and where each lies, from back to front.
pub struct Places {
    all: Vec<(usize, Rect)>,
    page: Rect,
}

impl Places {
    pub fn of(scene: &Scene) -> Places {
        let place = |i: usize| Some((i, bounds(scene, std::iter::once(i))?));
        let all: Vec<(usize, Rect)> = shapes(scene).filter_map(place).collect();
        let page = all.iter().map(|a| a.1).reduce(|a, b| a.union(b));
        Places {
            all,
            page: page.unwrap_or_default(),
        }
    }
}

/// The small drawing at this place with everything that lies in it, such as an eye with its pupil and its light.
fn small(
    scene: &Scene,
    places: &Places,
    at: Point,
    near: f64,
    not: &Face,
    is_mouth: bool,
) -> Option<Vec<usize>> {
    let page = places.page;
    let most = match is_mouth {
        true => not.room(scene),
        false => f64::MAX,
    };
    let near = near * page.width().max(page.height());
    let is_small =
        |r: Rect| r.area() < (LARGE * page.area()).min(most) && r.width() < 0.6 * page.width();
    let all = places
        .all
        .iter()
        .filter(|(i, r)| r.inflate(near, near).contains(at) && is_small(*r) && !not.holds(*i));
    let hit = all.map(|(i, r)| (*i, *r, far(scene, *i, at)));
    let hit: Vec<(usize, Rect, f64)> = hit.filter(|h| h.2 <= near).collect();
    let nearest = hit.iter().map(|h| h.2).fold(f64::MAX, f64::min);
    let size = |h: &&(usize, Rect, f64)| h.1.area();
    let (one, r, _) = *match is_mouth {
        // A line on a muzzle is the mouth, and the muzzle is not. A tongue is the mouth that it lies in.
        true => {
            let least = hit.iter().map(|h| size(&h)).fold(f64::MAX, f64::min);
            let all = hit.iter().filter(|h| size(h) <= 8.0 * least);
            all.max_by(|a, b| size(a).total_cmp(&size(b)))?
        }
        // Of those that lie on each other there the largest holds the others.
        false => {
            let hit = hit.iter().filter(|h| h.2 <= nearest + 1e-6);
            hit.max_by(|a, b| size(a).total_cmp(&size(b)))?
        }
    };
    let room = r.inflate(0.12 * r.width(), 0.12 * r.height());
    let inside = |(i, own): &&(usize, Rect)| {
        let lies = own.union(room) == room && own.area() < 1.1 * r.area();
        *i == one || (lies && !not.holds(*i))
    };
    let inside: Vec<(usize, Rect)> = places.all.iter().filter(inside).copied().collect();
    // Whatever has another thing between itself and this one belongs to that, as an ear does behind a head.
    let holds = |i: usize| inside.iter().any(|a| a.0 == i);
    let parted = |i: usize, own: Rect| {
        let between = |k: usize| k > i.min(one) && k < i.max(one);
        let mut all = places.all.iter();
        all.any(|(k, r)| between(*k) && !holds(*k) && r.overlaps(own))
    };
    let all = inside.iter().filter(|(i, own)| !parted(*i, *own));
    Some(all.map(|a| a.0).collect())
}

/// The eye at this place. None beside the drawing, and why not where no eye is.
pub fn eye(
    scene: &Scene,
    places: &Places,
    at: Point,
    not: &Face,
) -> Option<Result<Vec<usize>, &'static str>> {
    if let Some(found) = small(scene, places, at, 0.008, not, false) {
        return Some(Ok(found));
    }
    shapes(scene).any(|i| covers(scene, i, at)).then_some(Err(
        "No eye is drawn there. An eye has to be a shape of its own.",
    ))
}

/// The mouth at this place, or the place for one. A line is thin, so a press beside it counts as well.
pub fn mouth(scene: &Scene, places: &Places, at: Point, not: &Face) -> Option<Mouth> {
    if let Some(found) = small(scene, places, at, 0.02, not, true) {
        return Some(Mouth::Drawn(found));
    }
    let on = shapes(scene).any(|i| covers(scene, i, at));
    on.then_some(Mouth::Place(at))
}

/// Every small piece that could be an eye or a mouth, once each, for the keyboard.
pub fn pieces(scene: &Scene, places: &Places, not: &Face, is_mouth: bool) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![];
    for (one, r) in places.all.iter().copied() {
        let at = match covers(scene, one, r.center()) {
            true => r.center(),
            false => scene.elements[one]
                .mesh
                .anchors
                .first()
                .map_or(r.center(), |p| Point::new(p[0], p[1])),
        };
        if let Some(found) = small(scene, places, at, 0.008, not, is_mouth)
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

/// Seconds in each clip or state at which a part comes or goes there, and between them.
fn turns(data: &str) -> Vec<(String, Vec<f64>)> {
    let Ok(outline) = Outline::read(data) else {
        return vec![];
    };
    let parts = outline.section("parts");
    let is_part = |key: &str| {
        let name = key.split_once('.').map(|k| k.0);
        parts.iter().any(|p| Some(&p.0[..]) == name)
    };
    let of = |clip: String| {
        let all = outline.clip(&clip).into_iter().filter(|e| is_part(&e.0));
        let moments = all.flat_map(|e| e.1.items());
        let mut at: Vec<f64> = moments
            .filter_map(|m| m.items().first()?.number())
            .collect();
        at.sort_by(f64::total_cmp);
        at.dedup();
        let between: Vec<f64> = at.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect();
        at.extend(between);
        (clip, at)
    };
    outline.clips().into_iter().map(of).collect()
}

/// How the character stands when nothing plays, and how it looks in some moments of each clip and state.
fn seen(texts: [&str; 2]) -> Result<(Character, Vec<Frame>), String> {
    const EACH: usize = 5;
    let built = bonekit_core::compile_text("face", texts[0], texts[1]);
    let built = built.map_err(|p| p.first().map(ToString::to_string).unwrap_or_default())?;
    let c = Character::read(&built.bytes)?;
    let mut frames = vec![c.frame(&c.pose(c.clip("idle").unwrap_or(0), 0.0), None)];
    let turns = turns(texts[0]);
    let moments = |clip: &Clip| -> Vec<f64> {
        let is_it = |name: &str| name == clip.name || name.ends_with(&format!(".{}", clip.name));
        let own = turns.iter().filter(|t| is_it(&t.0)).flat_map(|t| &t.1);
        let even = (0..EACH).map(|n| (n as f64 + 0.5) / EACH as f64 * clip.length);
        let own = own.copied().filter(|at| *at <= clip.length);
        even.chain(own).collect()
    };
    for (i, clip) in c.clips.iter().enumerate() {
        let all = moments(clip).into_iter();
        frames.extend(all.map(|at| c.frame(&c.pose(i, at), Some((i, at)))));
    }
    for (i, state) in c.states.iter().enumerate() {
        let all = moments(&state.clip).into_iter();
        frames.extend(all.map(|at| c.frame(&c.state_pose(i, at), None)));
    }
    Ok((c, frames))
}

/// Whether nobody could tell these two apart. The edges of a shape may fall a little differently.
fn alike(a: &(Character, Vec<Frame>), b: &(Character, Vec<Frame>)) -> bool {
    if a.1.len() != b.1.len() {
        return false;
    }
    let (mut from, mut to) = ([f32::MAX; 2], [f32::MIN; 2]);
    for v in a.1.iter().chain(&b.1).flat_map(|f| &f.vertices) {
        from = [0, 1].map(|i| from[i].min(v.at[i]));
        to = [0, 1].map(|i| to[i].max(v.at[i]));
    }
    let wide = (to[0] - from[0]).max(to[1] - from[1]).max(1e-3);
    let paint = |c: &Character, frame: &Frame, size: usize| {
        let scale = size as f32 / wide;
        let mut out = Canvas::new([size; 2], [255; 4]);
        let shift = from.map(|n| -n * scale);
        let scale = [scale; 2];
        out.draw(c, frame, View { scale, shift });
        out.pixels
    };
    let differ = |(a, b): &([u8; 4], [u8; 4])| (0..3).any(|i| a[i].abs_diff(b[i]) > 48);
    let same = |n: usize| {
        // The many moments of the clips are painted at half the size: it is the press on Done that waits for them.
        let (size, few) = if n == 0 { (400, 12) } else { (200, 3) };
        let both = paint(&a.0, &a.1[n], size).into_iter();
        let both = both.zip(paint(&b.0, &b.1[n], size));
        both.filter(differ).count() < few
    };
    let (next, all) = (AtomicUsize::new(0), AtomicBool::new(true));
    let work = || {
        while all.load(Relaxed) {
            let n = next.fetch_add(1, Relaxed);
            if n >= a.1.len() {
                break;
            }
            if !same(n) {
                all.store(false, Relaxed);
            }
        }
    };
    std::thread::scope(|s| {
        for _ in 1..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            s.spawn(work);
        }
        work();
    });
    all.into_inner()
}

/// The two files of a character with this face as parts of their own, each taken out of the part that it was drawn in.
/// The character looks as before, standing and in its clips, or nothing is changed.
pub fn add([data, drawing]: [&str; 2], face: &Face) -> Result<[String; 2], String> {
    let bare = match data.trim().is_empty() {
        true => Some(stand(drawing, &[])?),
        false => None,
    };
    let was = bare.as_ref().map_or([data, drawing], |b| [&b[0], &b[1]]);
    let was = seen(was)?;
    let mut why = None;
    for way in [Way::Front, Way::Pieces] {
        match take_out([data, drawing], face, way) {
            Ok(texts) => {
                let now = seen([&texts[0], &texts[1]]);
                if now.is_ok_and(|now| alike(&was, &now)) {
                    return Ok(texts);
                }
            }
            Err(says) => why = Some(says),
        }
    }
    Err(why.unwrap_or_else(|| "It would look different, standing or in a clip, with this face taken out. Ask your agent to make the eyes and the mouth parts of their own.".into()))
}

fn take_out([data, drawing]: [&str; 2], face: &Face, way: Way) -> Result<[String; 2], String> {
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
        let was = cut.arms[n].clone();
        let says = |w: &str| was.split(|c: char| !c.is_alphabetic()).any(|p| p == w);
        let is_named = says(name.split('_').next().unwrap_or(name));
        let outline = Outline::read(&out).map_err(|_| "character.toml cannot be read")?;
        let is_part = outline.section("parts").iter().any(|p| p.0 == was);
        if !is_named {
            let name = fresh(&cut.scene, name);
            let one = cut.find(&was).ok_or("It is not in the drawing")?;
            let text = match is_part {
                true => {
                    out = call(&out, &was, &name)?;
                    edit::rename(&cut.drawing, one, &name)?
                }
                // Its own name stays in the drawing, whatever that is used for.
                false => edit::group(&cut.drawing, &[one], &name)?.0,
            };
            cut.take(text)?;
            cut.arms[n] = name;
        }
        let bone;
        (out, bone) = split(&out, &mut cut, n, None, way, "a face")?;
        if n == 0 {
            on = bone;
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
        let places = Places::of(&scene);
        let at = |x, y| Point::new(x, y);
        let mut face = Face::default();
        for x in [140.0, 260.0] {
            let found = eye(&scene, &places, at(x, 140.0), &face).unwrap().unwrap();
            face.eyes.push(found);
        }
        assert_eq!(face.eyes[0].len(), 2, "the light comes along");
        let Some(Mouth::Drawn(found)) = mouth(&scene, &places, at(200.0, 256.0), &face) else {
            panic!("no mouth");
        };
        let names = found.iter().map(|i| scene.elements[*i].id.as_deref());
        assert_eq!(names.collect::<Vec<_>>(), [Some("t6")]);
        // Where none is drawn a press on the muzzle says where one belongs.
        let beside = mouth(&scene, &places, at(200.0, 200.0), &face);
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

    /// One part whose silhouette gives it a line, with a face in it. The names of the eyes and of the mouth are other
    /// things in the data too.
    const LINED: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400"><g id="all" data-line="7">
<path id="all_s" d="M60 20H340V380H60Z" fill="#7dbb42"/><circle id="left" cx="140" cy="130" r="15"/><circle id="right" cx="260" cy="130" r="15"/>
<path id="length" d="M170 240Q200 262 230 240" fill="none" stroke="#22301c" stroke-width="6"/></g></svg>"##;
    const DATA: &str = "# the left one is mine\n[character]\nkind = \"mascot\"\norigin = [200, 380]\nshadow = [90, 10]\nink = \"#222222\"\n\n\
                        [bones]\nroot = [\"\", [200, 380]]\nbody = [\"root\", [200, 300]]\n\n[parts]\nall = { bone = \"body\" }\n\n\
                        # looks to the left and back\n[clip.left]\nlength = 1.0\nbody = [[0.0, 0], [0.5, -10], [1.0, 0]]\n";

    fn shown(drawing: &str) -> Face {
        let scene = Scene::read(drawing, None).unwrap();
        let places = Places::of(&scene);
        let mut face = Face::default();
        for x in [140.0, 260.0] {
            let found = eye(&scene, &places, Point::new(x, 130.0), &face);
            face.eyes.push(found.unwrap().unwrap());
        }
        face.mouth = mouth(&scene, &places, Point::new(200.0, 251.0), &face);
        face
    }

    #[test]
    fn nothing_of_the_person_changes() {
        let [data, drawing] = add([DATA, LINED], &shown(LINED)).unwrap();
        let mut left = data.lines();
        for line in DATA.lines() {
            assert!(left.any(|l| l == line), "{line} is gone:\n{data}");
        }
        for name in ["left", "right", "length", "all_s"] {
            assert!(drawing.contains(&format!("id=\"{name}\"")), "{drawing}");
        }
        for part in ["eye_l", "eye_r", "mouth"] {
            assert!(data.contains(&format!("{part:?} = {{ bone = \"body\" }}")));
        }
    }

    #[test]
    fn a_part_gets_its_new_name_only_where_it_is_meant() {
        let drawing = LINED
            .replace("<g id=\"all\" data-line=\"7\">", "")
            .replace("</g>", "");
        let parts = "all_s = { bone = \"body\" }\nleft = { bone = \"body\" } # mine\nright = { bone = \"body\" }\nlength = { bone = \"body\" }";
        let data = DATA.replace("all = { bone = \"body\" }", parts)
            + "\"left.show\" = [[0.0, 1], [0.5, 0], [1.0, 1]]\n";
        let [new, _] = add([&data, &drawing], &shown(&drawing)).unwrap();
        let want = data
            .replace("\nleft = {", "\neye_l = {")
            .replace("\nright = {", "\neye_r = {")
            .replace("\nlength = {", "\nmouth = {")
            .replace("left.show", "eye_l.show");
        assert_eq!(new, want);
    }

    /// Two ears lie behind the head, and are pressed as if they were eyes.
    #[test]
    fn a_wrong_press_leaves_the_picture() {
        let drawing = LINED.replace(
            "<path id=\"all_s\"",
            "<circle id=\"ear\" cx=\"100\" cy=\"30\" r=\"40\" fill=\"#a33\"/><circle id=\"in\" cx=\"100\" cy=\"5\" r=\"9\"/><path id=\"all_s\"",
        );
        let scene = Scene::read(&drawing, None).unwrap();
        let places = Places::of(&scene);
        let ear = eye(&scene, &places, Point::new(100.0, 5.0), &Face::default());
        let mut face = shown(&drawing);
        face.eyes = vec![ear.unwrap().unwrap()];
        let was = seen([DATA, &drawing]).unwrap();
        if let Ok([data, drawing]) = add([DATA, &drawing], &face) {
            let now = seen([&data, &drawing]).unwrap();
            assert!(alike(&was, &now));
        }
        // The line is gone when the part is cut, and that is seen.
        let cut = take_out([DATA, LINED], &shown(LINED), Way::Pieces).unwrap();
        let was = seen([DATA, LINED]).unwrap();
        let now = seen([&cut[0], &cut[1]]).unwrap();
        assert!(!alike(&was, &now));
    }

    /// Or the face would stay in the air while its part is hidden.
    #[test]
    fn what_hides_the_part_hides_the_face_too() {
        let (clip, rest) = (DATA.to_string(), "# looks to the left");
        for data in [
            clip.clone() + "\"all.show\" = [[0.0, 1], [0.41, 0], [0.43, 1], [1.0, 1]]\n",
            clip.clone() + "\n[state.away]\n\"all.show\" = 0\n",
            clip.replace(rest, &format!("[rest]\n\"all.show\" = 0\n\n{rest}")),
        ] {
            bonekit_core::compile_text("face", &data, LINED).unwrap();
            let why = add([&data, LINED], &shown(LINED)).unwrap_err();
            assert!(why.contains("in a clip"), "{why}");
        }
    }
}
