//! What a drawing needs before a ready-made movement can be put on it: its first joints, and arms that somebody has shown.

use bonekit_core::{Scene, edit};
use kurbo::{Point, Rect, Vec2};

use crate::joints::carried;
use crate::text::{Outline, put};

/// More pieces beside each other than this go into groups, whatever they are called.
const PIECES: usize = 40;
/// A group is one arm with all that is in it up to this part of the drawing, and one shape is no arm from this part on.
const LIMB: f64 = 0.3;
const BODY: f64 = 0.45;

/// An arm that somebody has shown: what is drawn for it, and where it turns.
#[derive(Clone, Debug, PartialEq)]
pub struct Arm {
    pub shapes: Vec<usize>,
    pub joint: Point,
}

fn is_seen(scene: &Scene, one: usize) -> bool {
    !scene.is(one, |e| e.hidden)
}

/// Every shape that is seen, without groups.
pub fn shapes(scene: &Scene) -> impl Iterator<Item = usize> {
    (1..scene.elements.len())
        .filter(|i| !scene.elements[*i].mesh.points.is_empty() && is_seen(scene, *i))
}

/// Where these lie in the drawing, with their lines. The rim, which has faded out, does not count.
pub fn bounds(scene: &Scene, which: impl Iterator<Item = usize>) -> Option<Rect> {
    let points = which.flat_map(|i| &scene.elements[i].mesh.anchors);
    let points = points.map(|p| Rect::new(p[0], p[1], p[0], p[1]));
    points.reduce(|a, b| a.union(b))
}

/// All that is seen.
pub fn whole(scene: &Scene) -> Option<Rect> {
    bounds(scene, shapes(scene))
}

pub fn bounds_of(scene: &Scene, one: usize) -> Option<Rect> {
    bounds(scene, inside(scene, &[one]))
}

/// Everything that a press could take for an arm, once each.
pub fn limbs(scene: &Scene) -> Vec<usize> {
    let all = shapes(scene).filter_map(|i| limb(scene, i).ok());
    let mut all: Vec<usize> = all.collect();
    all.dedup();
    all
}

/// The shapes that belong to one of these.
pub fn inside<'s>(scene: &'s Scene, which: &'s [usize]) -> impl Iterator<Item = usize> + 's {
    shapes(scene).filter(|i| which.iter().any(|w| scene.within(*i, *w)))
}

pub fn covers(scene: &Scene, one: usize, at: Point) -> bool {
    let mesh = &scene.elements[one].mesh;
    let corner = |i: u32| {
        let [x, y] = mesh.points[i as usize];
        Vec2::new(x, y) - at.to_vec2()
    };
    mesh.triangles.iter().any(|t| {
        let [a, b, c] = t.map(corner);
        let sides = [a.cross(b), b.cross(c), c.cross(a)];
        sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
    })
}

/// What would be the arm if this place of the drawing was pressed: the shape there, or the group that it is drawn with.
/// None beside the drawing, and why not for what is no arm.
pub fn under(scene: &Scene, at: Point) -> Option<Result<usize, &'static str>> {
    let one = shapes(scene).filter(|i| covers(scene, *i, at)).last()?;
    Some(limb(scene, one))
}

fn limb(scene: &Scene, mut one: usize) -> Result<usize, &'static str> {
    let whole = whole(scene).unwrap_or_default();
    let part = |i: usize| bounds(scene, inside(scene, &[i])).unwrap_or_default();
    if part(one).area() > BODY * whole.area() {
        return Err("That is the body. An arm has to be a shape of its own, so draw it as one.");
    }
    loop {
        let up = scene.elements[one].up;
        let there = part(up);
        if up == 0 || there.area() > LIMB * whole.area() || there.contains(whole.center()) {
            return Ok(one);
        }
        one = up;
    }
}

/// Where these shapes join the rest: at the end of them that lies deeper in it, and of two ends that lie alike at the
/// upper one.
pub fn joint(scene: &Scene, which: &[usize]) -> Point {
    let own: Vec<usize> = inside(scene, which).collect();
    let points = own.iter().flat_map(|i| &scene.elements[*i].mesh.anchors);
    let points: Vec<Vec2> = points.map(|p| Vec2::new(p[0], p[1])).collect();
    let count = points.len().max(1) as f64;
    let middle = points.iter().fold(Vec2::ZERO, |a, b| a + *b) / count;
    // The way in which it is long.
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for p in &points {
        let d = *p - middle;
        (xx, xy, yy) = (xx + d.x * d.x, xy + d.x * d.y, yy + d.y * d.y);
    }
    let along = Vec2::from_angle(0.5 * f64::atan2(2.0 * xy, xx - yy));
    let across = Vec2::new(-along.y, along.x);
    let spread = |way: Vec2| {
        let all = points.iter().map(|p| (*p - middle).dot(way));
        all.fold((0.0, 0.0), |(a, b): (f64, f64), n| (a.min(n), b.max(n)))
    };
    let ((from, to), (left, right)) = (spread(along), spread(across));
    let half = ((right - left) / 2.0).min((to - from) / 4.0);
    let line = middle + across * ((left + right) / 2.0);
    let ends = [line + along * (from + half), line + along * (to - half)].map(Vec2::to_point);
    let rest: Vec<usize> = shapes(scene).filter(|i| !own.contains(i)).collect();
    let deep = ends.map(|end| {
        let around = (0..8).map(|n| Vec2::from_angle(f64::from(n) * std::f64::consts::FRAC_PI_4));
        let around = around.map(|way| end + way * half * 1.5).chain([end]);
        let hits = around.filter(|p| rest.iter().any(|i| covers(scene, *i, *p)));
        hits.count()
    });
    let first = match deep[0].abs_diff(deep[1]) > 2 {
        true => deep[0] > deep[1],
        false if along.y.abs() > 0.4 => ends[0].y < ends[1].y,
        false => {
            let middle = bounds(scene, rest.iter().copied()).map_or(0.0, |r| r.center().x);
            (ends[0].x - middle).abs() < (ends[1].x - middle).abs()
        }
    };
    ends[usize::from(!first)]
}

/// Whether two of them touch, so that the second is a hand or a sleeve of the first and no other arm.
pub fn touch(scene: &Scene, arm: &[usize], one: usize) -> bool {
    let near = |which: &[usize]| bounds(scene, inside(scene, which));
    let both = near(arm).zip(near(&[one]));
    both.is_some_and(|(a, b)| a.overlaps(b))
}

/// The other end of the arm, for a line that shows it.
pub fn hand(scene: &Scene, arm: &Arm) -> Point {
    let points = inside(scene, &arm.shapes).flat_map(|i| &scene.elements[i].mesh.anchors);
    let points = points.map(|p| Point::new(p[0], p[1]));
    let far = points.max_by(|a, b| a.distance(arm.joint).total_cmp(&b.distance(arm.joint)));
    let far = far.unwrap_or(arm.joint);
    arm.joint + (far - arm.joint) * 0.9
}

/// A name that nothing in the drawing has yet.
pub fn fresh(scene: &Scene, name: &str) -> String {
    let taken = |name: &str| scene.elements.iter().any(|e| e.id.as_deref() == Some(name));
    let more = (2..).map(|n| format!("{name}_{n}"));
    let mut all = std::iter::once(name.to_string()).chain(more);
    all.find(|n| !taken(n)).unwrap_or_default()
}

/// A piece of the drawing that moves by itself, by its name, and the arm that it is.
type Piece = (String, Option<usize>);

pub struct Cut {
    pub drawing: String,
    pub scene: Scene,
    /// The names of the arms in the drawing, or of whatever else is cut out.
    pub arms: Vec<String>,
}

impl Cut {
    /// Gives every arm one name, so that nothing depends on numbers any more.
    fn new(drawing: &str, arms: &[Arm]) -> Result<Cut, String> {
        let each: Vec<(&[usize], &str)> = arms.iter().map(|a| (&a.shapes[..], "arm")).collect();
        Cut::of(drawing, &each)
    }

    /// The same for anything: its elements, and what it is called if they have to go into a group.
    pub fn of(drawing: &str, arms: &[(&[usize], &str)]) -> Result<Cut, String> {
        let mut out = Cut {
            drawing: drawing.into(),
            scene: Scene::read(drawing, None)?,
            arms: vec![],
        };
        let all: Vec<usize> = arms.iter().flat_map(|a| a.0.iter().copied()).collect();
        if all.is_empty() {
            return Ok(out);
        }
        let (text, ids) = edit::named(&out.drawing, &all)?;
        out.take(text)?;
        let mut ids = ids.into_iter();
        for (shapes, name) in arms {
            let own: Vec<String> = ids.by_ref().take(shapes.len()).collect();
            if let [one] = &own[..] {
                out.arms.push(one.clone());
                continue;
            }
            let which: Vec<usize> = own.iter().filter_map(|id| out.find(id)).collect();
            let name = fresh(&out.scene, name);
            let (text, _) = edit::group(&out.drawing, &which, &name)?;
            out.take(text)?;
            out.arms.push(name);
        }
        Ok(out)
    }

    pub fn take(&mut self, text: String) -> Result<(), String> {
        self.scene = Scene::read(&text, None)?;
        self.drawing = text;
        Ok(())
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        let mut all = self.scene.elements.iter();
        all.position(|e| e.id.as_deref() == Some(id))
    }

    /// Cuts what is in here into pieces, from back to front, so that each arm is one. What has no name of its own goes
    /// into one group with what lies beside it.
    fn pieces(&mut self, up: usize) -> Result<Vec<Piece>, String> {
        let arms: Vec<usize> = self.arms.iter().filter_map(|a| self.find(a)).collect();
        let scene = &self.scene;
        let seen = |i: &usize| inside(scene, &[*i]).next().is_some();
        let kids: Vec<usize> = scene.kids(up).filter(seen).collect();
        let many = kids.len() > PIECES;
        // A traced picture only counts its shapes: t1, t2 and so on are no names.
        let is_name = |id: &String| {
            let number = id.strip_prefix('t').unwrap_or("-");
            number.is_empty() || !number.chars().all(|c| c.is_ascii_digit())
        };
        let mut runs: Vec<(Vec<usize>, bool)> = vec![];
        for kid in kids {
            let whole = arms.iter().any(|a| scene.within(*a, kid));
            let loose = !whole && (many || !scene.elements[kid].id.as_ref().is_some_and(is_name));
            match runs.last_mut() {
                Some((run, true)) if loose => run.push(kid),
                _ => runs.push((vec![kid], loose)),
            }
        }
        let mut out: Vec<Vec<Piece>> = vec![];
        // From the front, so that the numbers of what is still to come stay.
        for (run, _) in runs.into_iter().rev() {
            let one = run[0];
            if let Some(arm) = arms.iter().position(|a| *a == one) {
                out.push(vec![(self.arms[arm].clone(), Some(arm))]);
            } else if arms.iter().any(|a| self.scene.within(*a, one)) {
                out.push(self.pieces(one)?);
            } else if run.len() > 1 {
                let name = fresh(&self.scene, "drawn");
                let (text, _) = edit::group(&self.drawing, &run, &name)?;
                self.take(text)?;
                out.push(vec![(name, None)]);
            } else {
                let (text, ids) = edit::named(&self.drawing, &[one])?;
                self.take(text)?;
                out.push(ids.into_iter().map(|id| (id, None)).collect());
            }
        }
        out.reverse();
        Ok(out.concat())
    }
}

/// A place in the file: whole numbers, as somebody would write them, unless the drawing is small.
pub fn place(at: Point, scene: &Scene) -> String {
    let small = scene
        .frame
        .is_some_and(|f| f.width().max(f.height()) < 100.0);
    let by = if small { 100.0 } else { 1.0 };
    let [x, y] = [at.x, at.y].map(|n| (n * by).round() / by + 0.0);
    format!("[{x}, {y}]")
}

/// The bones of the arms: at the left or the right as they are seen, which is how they are asked for.
fn bones(scene: &Scene, arms: &[Arm], taken: &[String]) -> Vec<String> {
    let whole = bounds(scene, shapes(scene)).map_or(0.0, |r| r.center().x);
    let mut out: Vec<String> = vec![];
    let left_first = |n: usize| match arms {
        [a, b] => arms[n].joint.x <= a.joint.x.min(b.joint.x),
        _ => arms[n].joint.x < whole,
    };
    for n in 0..arms.len() {
        let name = if left_first(n) { "arm_l" } else { "arm_r" };
        let more = (2..).map(|n| format!("{name}_{n}"));
        let mut all = std::iter::once(name.to_string()).chain(more);
        let free = |n: &String| !out.contains(n) && !taken.contains(n);
        out.push(all.find(free).unwrap_or_default());
    }
    out
}

/// The two files of a drawing that nothing was said about yet: it stands on the ground, everything goes along with its
/// body, and the arms that were shown have a joint of their own.
pub fn stand(drawing: &str, arms: &[Arm]) -> Result<[String; 2], String> {
    let mut cut = Cut::new(drawing, arms)?;
    let names = bones(&cut.scene, arms, &[]);
    let around = bounds(&cut.scene, shapes(&cut.scene)).ok_or("Nothing is drawn yet")?;
    let pieces = cut.pieces(0)?;
    let ground = place(Point::new(around.center().x, around.y1), &cut.scene);
    let mut out = format!(
        "[character]\nkind = \"mascot\"\norigin = {ground}\nshadow = [0, 0]\n\n[bones]\nroot = [\"\", {ground}]\nbody = [\"root\", {ground}]\n"
    );
    for (name, arm) in names.iter().zip(arms) {
        out += &format!("{name} = [\"body\", {}]\n", place(arm.joint, &cut.scene));
    }
    out += "\n[parts]\n";
    for (id, arm) in pieces {
        let bone = arm.map_or("body", |n| &names[n]);
        out += &format!("{id:?} = {{ bone = {bone:?} }}\n");
    }
    Ok([out, cut.drawing])
}

/// The bones that turn this shape and nothing else, from the body on: it moves already, only nobody could know that it is
/// an arm. Nothing for a shape that goes along with others.
fn own_bones(data: &str, scene: &Scene, one: usize) -> Vec<String> {
    let id = scene.elements[one].id.clone().unwrap_or_default();
    let Ok(outline) = Outline::read(data) else {
        return vec![];
    };
    let parts = outline.section("parts");
    let Some((_, part)) = parts.iter().find(|p| p.0 == id) else {
        return vec![];
    };
    let mut own: Vec<&str> = part.get("bones").map(|b| b.words()).unwrap_or_default();
    own.extend(part.get("bone").and_then(|b| b.word()));
    let hangs = |bone: &str| {
        let bones = outline.section("bones");
        let bone = bones.iter().find(|b| b.0 == bone);
        let on = bone.and_then(|b| b.1.items().first().and_then(|on| on.word()));
        on.is_some_and(|on| !on.is_empty() && on != "root")
    };
    let alone = |bone: &str| carried(data, bone) == [id.clone()] && hangs(bone);
    match !own.is_empty() && own.iter().all(|b| alone(b)) {
        true => own.into_iter().map(String::from).collect(),
        false => vec![],
    }
}

/// Where this turns already, if it has a joint of its own.
pub fn turns(data: &str, scene: &Scene, one: usize) -> Option<Point> {
    let bone = own_bones(data, scene, one).into_iter().next()?;
    let all = crate::joints::read(data).into_iter();
    let joint = all.filter(|j| j.kind == crate::joints::Kind::Bone && j.name == bone);
    joint.map(|j| Point::from((j.at[0], j.at[1]))).next()
}

/// The data in which a bone or a part has another name, wherever it is meant.
pub fn call(data: &str, was: &str, is: &str) -> Result<String, String> {
    let mut places = Outline::read(data).map_err(unread)?.uses(was);
    places.sort_by_key(|p| std::cmp::Reverse(p.start));
    let mut out = data.to_string();
    for place in places {
        let new = data[place.clone()].replacen(was, is, 1);
        out.replace_range(place, &new);
    }
    Ok(out)
}

/// The two files of a character with these arms as well. Each is cut out of the part that it was drawn in.
pub fn add([data, drawing]: [&str; 2], arms: &[Arm]) -> Result<[String; 2], String> {
    if data.trim().is_empty() {
        return stand(drawing, arms);
    }
    let outline = Outline::read(data).map_err(unread)?;
    let taken = outline.section("bones");
    let taken: Vec<String> = taken.into_iter().map(|b| b.0).collect();
    let mut cut = Cut::new(drawing, arms)?;
    let names = bones(&cut.scene, arms, &taken);
    let mut out = data.to_string();
    for (n, arm) in arms.iter().enumerate() {
        let one = cut
            .find(&cut.arms[n])
            .ok_or("The arm is not in the drawing")?;
        let own = own_bones(&out, &cut.scene, one);
        if let Some(first) = own.first() {
            // It gets a name that says what it is, and the place of its dot.
            let outline = Outline::read(&out).map_err(unread)?;
            let bones = outline.section("bones");
            let at = bones.iter().find(|b| b.0 == *first).map(|b| b.1.items());
            let at = at
                .and_then(|i| i.get(1).map(|at| at.items()))
                .unwrap_or_default();
            if let [x, y] = at[..] {
                out = put(&out, &[(x.span(), arm.joint.x), (y.span(), arm.joint.y)]);
            }
            for (i, bone) in own.iter().enumerate() {
                let name = match own.len() {
                    1 => names[n].clone(),
                    _ => format!("{}{}", names[n], i + 1),
                };
                out = call(&out, bone, &name)?;
                // A part may have the same name, and that is the one in the drawing.
                if let Some(same) = cut.find(bone) {
                    let text = edit::rename(&cut.drawing, same, &name)?;
                    cut.take(text)?;
                    for arm in cut.arms.iter_mut().filter(|a| *a == bone) {
                        arm.clone_from(&name);
                    }
                }
            }
            continue;
        }
        let bone;
        (out, bone) = split(&out, &mut cut, n, Some(&names[n]), Way::Pieces, "an arm")?;
        let new = format!(
            "{} = [{bone:?}, {}]",
            names[n],
            place(arm.joint, &cut.scene)
        );
        out = with_bone(&out, &new)?;
    }
    Ok([out, cut.drawing])
}

/// The data with one more bone, behind the others.
pub fn with_bone(data: &str, new: &str) -> Result<String, String> {
    let outline = Outline::read(data).map_err(unread)?;
    let last = outline.section("bones").last().map(|b| b.1.span().end);
    let last = last.ok_or("The character has no bones")?;
    let last = last + data[last..].find('\n').unwrap_or(data[last..].len());
    let back = usize::from(data[..last].ends_with('\r'));
    let line = if data.contains("\r\n") { "\r\n" } else { "\n" };
    let (before, after) = data.split_at(last - back);
    Ok(format!("{before}{line}{new}{after}"))
}

fn unread<E>(_: E) -> String {
    "character.toml cannot be read".into()
}

/// How something is taken out of the part that it was drawn in.
#[derive(Clone, Copy, PartialEq)]
pub enum Way {
    /// It comes right in front of that part, which stays as it is.
    Front,
    /// That part is cut into all its pieces.
    Pieces,
}

/// The data in which the n-th of these is a part of its own and no longer in the one that holds it. It hangs on `bone`, or
/// where it did. Gives the bone of the part that it was in, too.
pub fn split(
    data: &str,
    cut: &mut Cut,
    n: usize,
    bone: Option<&str>,
    way: Way,
    what: &str,
) -> Result<(String, String), String> {
    let outline = Outline::read(data).map_err(unread)?;
    let parts = outline.section("parts");
    let id = cut.arms[n].clone();
    let mut at = cut.find(&id).ok_or("It is not in the drawing")?;
    let part = loop {
        let own = cut.scene.elements[at].id.as_deref();
        if let Some(part) = parts.iter().find(|p| Some(&p.0[..]) == own) {
            break part;
        }
        at = cut.scene.elements[at].up;
        if at == 0 {
            return Err("This belongs to no part of the character".into());
        }
    };
    let was = part.1.get("bone").and_then(|b| b.word());
    if part.0 == id && bone.is_none() {
        // It is a part already.
        let last = part.1.get("bones").and_then(|b| b.words().pop());
        let on = was.or(last).ok_or("This hangs on no bone")?;
        return Ok((data.into(), on.into()));
    }
    let plain = part.1.entries().len() == 1 || way == Way::Front && part.1.get("on").is_none();
    let Some(was) = was.filter(|_| plain) else {
        return Err(format!(
            "This is drawn in \"{}\", which bends or hangs on something. Ask your agent to give it {what}.",
            part.0
        ));
    };
    let span = part.1.span();
    let from = data[..span.start].rfind('\n').map_or(0, |i| i + 1);
    let to = data[span.end..]
        .find('\n')
        .map_or(data.len(), |i| span.end + i);
    let to = to - usize::from(data[..to].ends_with('\r'));
    let end = if data.contains("\r\n") { "\r\n" } else { "\n" };
    if way == Way::Front && part.0 != id {
        let one = cut.find(&id).ok_or("It is not in the drawing")?;
        let up = cut.scene.elements[at].up;
        let next = cut.scene.kids(up).find(|k| *k > at);
        let (text, _) = edit::order(&cut.drawing, &[one], up, next)?;
        cut.take(text)?;
        let new = format!("{id:?} = {{ bone = {:?} }}", bone.unwrap_or(was));
        return Ok((
            format!("{}{end}{new}{}", &data[..to], &data[to..]),
            was.into(),
        ));
    }
    let pieces = match part.0 == id {
        true => vec![(id, Some(n))],
        // Only this one is cut out here. Another one in the same part comes in its own turn.
        false => cut.pieces(at)?,
    };
    let lines = pieces.iter().map(|(id, arm)| {
        let bone = bone.filter(|_| *arm == Some(n)).unwrap_or(was);
        format!("{id:?} = {{ bone = {bone:?} }}")
    });
    let lines = lines.collect::<Vec<_>>().join(end);
    Ok((
        format!("{}{lines}{}", &data[..from], &data[span.end..]),
        was.into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRAWING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400">
<g id="all"><path id="far" d="M100 200L40 290L54 300L116 215Z"/><path d="M200 40L320 200L200 380L80 200Z"/><path d="M300 200L360 290L346 300L284 215Z"/><circle cx="354" cy="300" r="12"/><circle cx="200" cy="200" r="20"/></g>
</svg>"##;

    fn builds([data, drawing]: &[String; 2]) {
        let built = match bonekit_core::compile_text("leaf", data, drawing) {
            Ok(built) => built,
            Err(p) => panic!("{}\n{data}\n{drawing}", p[0]),
        };
        let c = bonekit_play::Character::read(&built.bytes).unwrap();
        let frame = c.frame(&c.pose(0, 0.0), None);
        let there = |v: &bonekit_play::Vertex| v.at.iter().chain(&v.uv).all(|n| n.is_finite());
        assert!(frame.vertices.iter().all(there));
    }

    fn shown(drawing: &str, at: &[[f64; 2]]) -> Arm {
        let scene = Scene::read(drawing, None).unwrap();
        let under = |at: &[f64; 2]| under(&scene, Point::new(at[0], at[1])).unwrap().unwrap();
        let shapes: Vec<usize> = at.iter().map(under).collect();
        let joint = joint(&scene, &shapes);
        Arm { shapes, joint }
    }

    #[test]
    fn an_arm_turns_where_it_meets_the_body() {
        let far = shown(DRAWING, &[[50.0, 290.0]]);
        assert!(
            far.joint.distance(Point::new(103.0, 212.0)) < 12.0,
            "{far:?}"
        );
        let scene = Scene::read(DRAWING, None).unwrap();
        assert!(under(&scene, Point::new(200.0, 100.0)).unwrap().is_err());
        assert!(under(&scene, Point::new(5.0, 5.0)).is_none());
        assert_eq!(limbs(&scene).len(), 4);
    }

    #[test]
    fn a_drawing_stands_and_its_arms_are_parts() {
        let plain = stand(DRAWING, &[]).unwrap();
        builds(&plain);
        assert!(
            plain[0].contains("origin = [203, 380]") && plain[1] == DRAWING,
            "{}",
            plain[0]
        );
        // The second one is an arm and a hand.
        let near = shown(DRAWING, &[[352.0, 285.0], [354.0, 308.0]]);
        let both = stand(DRAWING, &[shown(DRAWING, &[[50.0, 290.0]]), near]).unwrap();
        builds(&both);
        let parts: Vec<&str> = both[0].split("[parts]\n").nth(1).unwrap().lines().collect();
        assert_eq!(
            parts,
            [
                "\"far\" = { bone = \"arm_l\" }",
                "\"shape-2\" = { bone = \"body\" }",
                "\"arm\" = { bone = \"arm_r\" }",
                "\"circle-2\" = { bone = \"body\" }"
            ],
            "{}",
            both[1]
        );
    }

    #[test]
    fn arms_are_cut_out_of_the_part_of_a_character() {
        let [data, drawing] = stand(DRAWING, &[]).unwrap();
        let far = shown(&drawing, &[[50.0, 290.0]]);
        let near = shown(&drawing, &[[352.0, 285.0]]);
        let both = add([&data, &drawing], &[near, far]).unwrap();
        builds(&both);
        assert!(!both[0].contains("\"all\""), "{}", both[0]);
        for bone in ["arm_l", "arm_r"] {
            assert_eq!(carried(&both[0], bone).len(), 1, "{}", both[0]);
            assert!(
                both[0].contains(&format!("{bone} = [\"body\", [")),
                "{}",
                both[0]
            );
        }
    }

    #[test]
    fn an_arm_with_a_joint_gets_its_name() {
        let far = shown(DRAWING, &[[50.0, 290.0]]);
        let [data, drawing] = stand(DRAWING, &[far]).unwrap();
        let data = call(&data, "arm_l", "far").unwrap()
            + "[clip.lift]\nfar = [[0.0, 0], [0.5, 40], [1.0, 0]]\n";
        let mut again = shown(&drawing, &[[50.0, 290.0]]);
        let scene = Scene::read(&drawing, None).unwrap();
        assert!(turns(&data, &scene, again.shapes[0]).is_some());
        again.joint = Point::new(110.0, 210.0);
        let new = add([&data, &drawing], &[again]).unwrap();
        builds(&new);
        assert!(
            new[0].contains("arm_l = [\"body\", [110, 210]]"),
            "{}",
            new[0]
        );
        assert!(
            new[0].contains("\narm_l = [[0.0, 0]") && !new[0].contains("far"),
            "{}",
            new[0]
        );
    }
}
