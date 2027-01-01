//! Lets a character pass over to another colour in one clip, and nowhere else. A second drawing of every part that has the
//! colour lies right above the first one. It is not seen at rest, and the clip lets it come and go.

use std::cmp::Ordering;
use std::ops::Range;

use kurbo::{Point, Shape};
use libm::{atan2, cbrt, cos, fabs, hypot, pow, sin};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::svg::edit::{self, Shade};
use crate::svg::scene::{Element, Ink, Scene};
use crate::svg::{Rgba, color};

/// How fast it passes over where nobody says it, in seconds, and the most of the whole time that this may take.
const PASSES: f64 = 0.5;
const SHARE: f64 = 0.3;
/// Two colours are shades of one up to here: degrees between them, and for greys how much lighter one may be.
const TURN: f64 = 30.0;
const GREY: f64 = 0.04;
const LIGHTER: f64 = 0.3;
/// What has less of the strength of a colour than this is skin, cream or a light, and no shade of it.
const PALE: f64 = 0.4;
/// So dark is an outline or a pupil, and it stays as it is beside a lighter colour.
const DARK: f64 = 0.35;

/// What is wanted.
pub struct Recolor<'a> {
    pub clip: &'a str,
    /// Of the clip, in seconds.
    pub length: f64,
    /// Whether the clip goes round, so that it has to end as it begins.
    pub looped: bool,
    /// What the main colour becomes. Its lighter and darker shades go with it.
    pub to: &'a str,
    /// Empty for every part that has the main colour.
    pub parts: &'a [String],
    /// When it begins to pass over, and when it is back. The whole clip without them.
    pub from: Option<f64>,
    pub until: Option<f64>,
    /// Stays in the new colour until the clip ends.
    pub stay: bool,
}

/// What was made.
#[derive(Debug)]
pub struct Recolored {
    pub data: String,
    pub drawing: String,
    /// What has a second drawing now.
    pub parts: Vec<String>,
    /// The colour that changes.
    pub was: String,
}

/// A name in a section of the data, and where it and its value stand.
struct Said {
    name: String,
    key: Range<usize>,
    value: Range<usize>,
}

/// Lightness, strength and direction of a colour, in Oklab.
type Tone = [f64; 3];

fn tone(c: [f64; 3]) -> Tone {
    let [r, g, b] = c.map(|x| match x <= 0.04045 {
        true => x / 12.92,
        false => pow((x + 0.055) / 1.055, 2.4),
    });
    let l = cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    let m = cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    let s = cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    let light = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
    let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    let b = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
    [light, hypot(a, b), atan2(b, a).to_degrees()]
}

/// The nearest colour that a screen can show, which is a paler one.
fn shown([light, strong, way]: Tone) -> [f64; 3] {
    let at = |strong: f64| {
        let way = way.to_radians();
        let (a, b) = (strong * cos(way), strong * sin(way));
        let l = light + 0.3963377774 * a + 0.2158037573 * b;
        let m = light - 0.1055613458 * a - 0.0638541728 * b;
        let s = light - 0.0894841775 * a - 1.2914855480 * b;
        let [l, m, s] = [l, m, s].map(|x| x * x * x);
        [
            4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
            -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
            -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
        ]
    };
    let fits = |c: &[f64; 3]| c.iter().all(|x| (-0.002..=1.002).contains(x));
    let paler = (0..=40).map(|n| at(strong * (1.0 - f64::from(n) / 40.0)));
    let found = { paler }.find(fits).unwrap_or([light; 3]);
    found.map(|x| match x.clamp(0.0, 1.0) {
        x if x <= 0.0031308 => x * 12.92,
        x => 1.055 * pow(x, 1.0 / 2.4) - 0.055,
    })
}

/// How far two directions are apart, from -180 to 180.
fn turn(from: f64, to: f64) -> f64 {
    (to - from + 540.0).rem_euclid(360.0) - 180.0
}

/// One colour that becomes another, with its shades.
struct Change {
    was: Tone,
    to: Tone,
}

impl Change {
    /// What a colour becomes, or nothing if it is another colour than the one that changes.
    fn of(&self, c: [f64; 3]) -> Option<[f64; 3]> {
        let (own, was, to) = (tone(c), self.was, self.to);
        let grey = was[1] < GREY;
        let same = match grey {
            true => own[1] < GREY && fabs(own[0] - was[0]) < LIGHTER,
            false => {
                let dark = own[0] < DARK && was[0] > DARK + 0.1;
                own[1] >= (was[1] * PALE).max(GREY / 2.0)
                    && fabs(turn(was[2], own[2])) < TURN
                    && !dark
            }
        };
        if !same {
            return None;
        }
        let (strong, way) = match grey {
            true => (to[1], to[2]),
            // A pale shade of it stays as pale beside the new colour.
            false => (
                to[1] * (own[1] / was[1]).min(1.3),
                to[2] + turn(was[2], own[2]),
            ),
        };
        let light = (to[0] + own[0] - was[0]).clamp(0.05, 0.98);
        Some(shown([light, strong, way]))
    }
}

fn hex(c: [f64; 3]) -> String {
    let [r, g, b] = c.map(|x| (x * 255.0).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn plain([r, g, b, _]: Rgba) -> [f64; 3] {
    [r, g, b]
}

/// The colours of a fill or a line, each with its share.
fn colours(ink: &Ink) -> Vec<([f64; 3], f64)> {
    match (&ink.gradient, ink.rgb) {
        (Some(g), _) => {
            let share = 1.0 / g.stops.len().max(1) as f64;
            g.stops.iter().map(|s| (plain(s.1), share)).collect()
        }
        (None, Some(rgb)) => vec![(rgb.map(|x| f64::from(x) / 255.0), 1.0)],
        _ => vec![],
    }
}

fn inks(e: &Element) -> [(&'static str, &Ink); 2] {
    [("fill", &e.fill), ("stroke", &e.stroke)]
}

/// The element that is this part, by the name that its maker or its program gave it.
fn find(scene: &Scene, art: &str) -> Option<usize> {
    let mut all = scene.elements.iter();
    let by_id = all.position(|e| e.id.as_deref() == Some(art));
    by_id.or_else(|| scene.elements.iter().position(|e| e.name == art))
}

/// Its shapes, which are what has a colour.
fn shapes(scene: &Scene, one: usize) -> impl Iterator<Item = (usize, &Element)> {
    let whole = scene.whole(one).map(|i| (i, &scene.elements[i]));
    whole.filter(|(_, e)| !e.is_group() && !e.hidden)
}

/// The shape or group that a `<use>` shows once more.
fn used(scene: &Scene, drawing: &str, e: &Element) -> Option<usize> {
    let text = drawing.get(e.range.clone()).filter(|_| e.kind == "use")?;
    let link = text.split("href=").nth(1)?.trim_start_matches(['"', '\'']);
    let id = link.strip_prefix('#')?.split(['"', '\'']).next()?;
    let mut all = scene.elements.iter();
    all.position(|e| e.id.as_deref() == Some(id))
}

/// Whether a shape has the colour that changes, in its fill or its line.
fn has_ink(e: &Element, change: &Change) -> bool {
    let mut all = inks(e).into_iter().flat_map(|(_, ink)| colours(ink));
    all.any(|(c, _)| change.of(c).is_some())
}

/// What the drawing `one` shows of other places and has this colour, which cannot be changed from here: where it says so,
/// and what it is.
fn borrowed(scene: &Scene, drawing: &str, one: usize, change: &Change) -> Vec<(usize, usize)> {
    let own: Vec<usize> = scene.whole(one).collect();
    let from = shapes(scene, one).filter_map(|(i, e)| Some((i, used(scene, drawing, e)?)));
    let coloured = |i: usize| shapes(scene, i).any(|(_, e)| has_ink(e, change));
    from.filter(|(_, i)| !own.contains(i) && coloured(*i))
        .collect()
}

/// The colour of these drawings that covers most, and its tone in the middle of all its shades.
fn main_colour(scene: &Scene, arts: &[String]) -> Option<([f64; 3], Tone)> {
    let mut found: Vec<([f64; 3], f64)> = vec![];
    for art in arts {
        let own = shapes(scene, find(scene, art)?).filter(|(_, e)| e.kind != "use");
        for (_, e) in own {
            let area = fabs(e.path.area()) * e.opacity;
            for (c, share) in colours(&e.fill) {
                match found.iter_mut().find(|f| f.0 == c) {
                    Some(f) => f.1 += area * share,
                    None => found.push((c, area * share)),
                }
            }
        }
    }
    // Its shades speak for it too, as in a gradient.
    let family = |c: [f64; 3]| {
        let change = Change {
            was: tone(c),
            to: tone(c),
        };
        let all: Vec<_> = found.iter().filter(|f| change.of(f.0).is_some()).collect();
        let area: f64 = all.iter().map(|f| f.1).sum();
        let middle = |n: usize| all.iter().map(|f| tone(f.0)[n] * f.1).sum::<f64>() / area;
        (area, [middle(0), middle(1), change.was[2]])
    };
    let all = found.iter().map(|f| (f.0, f.1, family(f.0)));
    let most = all.max_by(|a, b| {
        let order = (a.2.0, a.1).partial_cmp(&(b.2.0, b.1));
        order.unwrap_or(Ordering::Equal)
    })?;
    // Where its shades lie far apart, their middle may be none of them.
    let (own, middle) = (tone(most.0), most.2.1);
    let middle = Change {
        was: middle,
        to: middle,
    }
    .of(most.0)
    .map_or(own, |_| middle);
    (most.2.0 > 0.0).then_some((most.0, middle))
}

fn has_it(scene: &Scene, drawing: &str, art: &str, change: &Change) -> bool {
    find(scene, art).is_some_and(|one| {
        shapes(scene, one).any(|(_, e)| has_ink(e, change))
            || !borrowed(scene, drawing, one, change).is_empty()
    })
}

/// Puts a second drawing in the new colour below the first one in the file, so that the drawing by itself looks as
/// before. What it shows of a drawing that goes `along` is pointed at the second one of that later, see `point`.
fn draw(
    drawing: &str,
    art: &str,
    name: &str,
    change: &Change,
    along: &[String],
) -> Result<String, String> {
    let scene = Scene::read(drawing, None)?;
    let gone = || format!("\"{art}\" was not found in drawing.svg");
    let one = find(&scene, art).ok_or_else(gone)?;
    let elsewhere = || {
        format!(
            "the colour of \"{art}\" comes from another place in drawing.svg. Write it at its own shapes first, or name the other parts"
        )
    };
    let stays = |scene: &Scene, text: &str, one: usize| {
        let all = borrowed(scene, text, one, change);
        let goes = |i: usize| along.iter().any(|a| find(scene, a) == Some(i));
        all.into_iter().any(|(_, i)| !goes(i))
    };
    if stays(&scene, drawing, one) {
        return Err(elsewhere());
    }
    let first = &scene;
    let up = scene.elements[one].up;
    let (text, new) = edit::duplicate(drawing, &[one])?;
    let (text, new) = edit::order(&text, &new, up, Some(one))?;
    let new = *new.first().ok_or_else(gone)?;
    let mut text = edit::rename(&text, new, name)?;
    // Its numbers stay the same from here on, for only colours change.
    let scene = Scene::read(&text, None)?;
    // What it shows once more of itself has to be its own copy.
    if stays(&scene, &text, new) {
        return Err(elsewhere());
    }
    for ((i, e), (_, was)) in shapes(&scene, new).zip(shapes(first, one)) {
        // A rule in <style> for the id of the first one does not reach the second.
        let same = |(a, b): ((_, &Ink), (_, &Ink))| colours(a.1) == colours(b.1);
        if !inks(e).into_iter().zip(inks(was)).all(same) {
            return Err(elsewhere());
        }
        for (what, ink) in inks(e) {
            if let Some(g) = &ink.gradient {
                let mut stops = g.stops.clone();
                let mut any = false;
                for stop in &mut stops {
                    if let Some([r, g, b]) = change.of(plain(stop.1)) {
                        stop.1 = [r, g, b, stop.1[3]];
                        any = true;
                    }
                }
                if any {
                    let new = Shade {
                        round: g.round,
                        stops: Some(&stops),
                        ends: None,
                    };
                    text = edit::shade(&text, &[i], what, &new)?;
                }
            } else if let Some(c) = colours(ink).first().and_then(|c| change.of(c.0)) {
                // What shines through it goes on to do so.
                let seen = color(&ink.text).map_or(1.0, |c| c[3]);
                let seen = match seen < 1.0 {
                    true => format!("{:02X}", (seen * 255.0).round() as u8),
                    false => String::new(),
                };
                text = edit::set(&text, &[i], what, &(hex(c) + &seen))?;
            }
        }
    }
    Ok(text)
}

/// Second drawings that show what has a second drawing too show that one.
fn point(
    mut drawing: String,
    all: &[String],
    second: impl Fn(&str) -> String,
    change: &Change,
) -> Result<String, String> {
    let scene = Scene::read(&drawing, None)?;
    let mut found = vec![];
    for one in all.iter().filter_map(|a| find(&scene, &second(a))) {
        for (i, from) in borrowed(&scene, &drawing, one, change) {
            let id = scene.elements[from].id.clone().unwrap_or_default();
            found.push((scene.elements[i].range.clone(), id));
        }
    }
    // From the end, so that the places of the others stay.
    found.sort_by_key(|f| std::cmp::Reverse(f.0.start));
    for (range, id) in found {
        let link = |id: &str, mark: char| format!("#{id}{mark}");
        let mut text = drawing[range.clone()].to_string();
        for mark in ['"', '\''] {
            text = text.replacen(&link(&id, mark), &link(&second(&id), mark), 1);
        }
        drawing.replace_range(range, &text);
    }
    Ok(drawing)
}

/// Takes such second drawings out again, with the gradients that were made for them. All at once, because one may show
/// another.
fn undraw(drawing: &str, names: &[String]) -> Result<String, String> {
    let scene = Scene::read(drawing, None)?;
    let mut all: Vec<usize> = names.iter().filter_map(|n| find(&scene, n)).collect();
    all.sort();
    all.dedup();
    if all.is_empty() {
        return Ok(drawing.into());
    }
    let mut text = drawing.to_string();
    for (i, e) in all.iter().flat_map(|one| shapes(&scene, *one)) {
        for (what, ink) in inks(e) {
            if ink.gradient.is_some() {
                text = edit::flat(&text, &[i], what, "#000000")?;
            }
        }
    }
    edit::remove(&text, &all)
}

fn said(table: &DeTable) -> Vec<Said> {
    let one = |(key, value): (&Spanned<_>, &Spanned<DeValue>)| {
        let name: &std::borrow::Cow<str> = key.get_ref();
        Said {
            name: name.to_string(),
            key: key.span(),
            value: value.span(),
        }
    };
    table.iter().map(one).collect()
}

/// A table by the names on the way to it.
fn table<'t, 'a>(data: &'t DeTable<'a>, way: &[&str]) -> Option<&'t DeTable<'a>> {
    way.iter().try_fold(data, |t, name| {
        let found = t.iter().find(|(k, _)| k.get_ref() == name)?;
        found.1.get_ref().as_table()
    })
}

fn parsed(data: &str) -> Result<Spanned<DeTable<'_>>, String> {
    DeTable::parse(data).map_err(|e| format!("character.toml: {}", e.message()))
}

/// From the beginning of the line of a name to the end of the line of its value.
fn lines(data: &str, one: &Said) -> Result<Range<usize>, String> {
    let from = data[..one.key.start].rfind('\n').map_or(0, |n| n + 1);
    let rest = data[one.value.end.max(one.key.end)..].find('\n');
    let to = rest.map_or(data.len(), |n| one.value.end.max(one.key.end) + n + 1);
    if !data[from..one.key.start].trim().is_empty() {
        let name = &one.name;
        return Err(format!(
            "\"{name}\" does not begin its line in character.toml. Write it as one line, {name} = ..., in its section"
        ));
    }
    Ok(from..to)
}

fn quoted(name: &str) -> String {
    let simple = |c: char| c.is_ascii_alphanumeric() || "_-".contains(c);
    match name.chars().all(simple) {
        true => name.into(),
        false => format!("{name:?}"),
    }
}

/// What is to be written into the data, and where.
#[derive(Default)]
struct Changes(Vec<(Range<usize>, String)>);

impl Changes {
    fn write(mut self, data: &str) -> String {
        // Several at one place follow each other as they were added.
        self.0.sort_by_key(|c| (c.0.start, c.0.end));
        let mut out = String::with_capacity(data.len() * 2);
        let mut at = 0;
        for (place, new) in self.0 {
            out += &data[at..place.start];
            // The last line of a file may have no end.
            if !new.is_empty() && place.is_empty() && !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out += &new;
            at = place.end;
        }
        out + &data[at..]
    }

    fn insert(&mut self, at: usize, text: String) {
        self.0.push((at..at, text));
    }
}

/// The three sections whose names can be seen or not.
const SEEN: [&str; 3] = ["parts", "face_parts", "eyes"];

/// The names in a section that are second drawings for this clip, with what each is one of.
fn copies(data: &DeTable, section: &str, clip: &str) -> Vec<(String, String)> {
    let all = table(data, &[section]).map(said).unwrap_or_default();
    let rest = table(data, &["rest"]).map(said).unwrap_or_default();
    let end = format!("_{clip}");
    let of = |one: &Said| {
        let first = one.name.strip_suffix(&end)?;
        let hidden = format!("{}.opacity", one.name);
        let made = all.iter().any(|o| o.name == first) && rest.iter().any(|r| r.name == hidden);
        made.then(|| (one.name.clone(), first.to_string()))
    };
    all.iter().filter_map(of).collect()
}

fn word(table: Option<&DeTable>, name: &str) -> Option<String> {
    let found = table?.iter().find(|(k, _)| k.get_ref() == name)?;
    Some(found.1.get_ref().as_str()?.to_string())
}

fn place_of(eye: &DeTable) -> Option<Point> {
    let found = eye.iter().find(|(k, _)| k.get_ref() == "at")?;
    let number = |v: &Spanned<DeValue>| match v.get_ref() {
        DeValue::Integer(n) => n.as_str().parse().ok(),
        DeValue::Float(n) => n.as_str().parse().ok(),
        _ => None,
    };
    match &found.1.get_ref().as_array()?[..] {
        [x, y] => Some(Point::new(number(x)?, number(y)?)),
        _ => None,
    }
}

/// Whether one drawing is the other in different colours. What somebody has drawn by hand under such a name is not.
fn same_shapes(scene: &Scene, one: &str, other: &str) -> bool {
    let edges = |art: &str| -> Option<Vec<&kurbo::BezPath>> {
        let all = shapes(scene, find(scene, art)?);
        Some(all.map(|(_, e)| &e.path).collect())
    };
    edges(one).is_some_and(|all| edges(other) == Some(all))
}

/// One of these parts that a section besides those of this clip moves or shows, and that section. What only follows the
/// first part, `.show`, is written anew.
fn seen_elsewhere(
    t: &DeTable,
    place: &str,
    parts: &[(String, String)],
    here: &[String],
) -> Option<(String, String)> {
    if here.iter().any(|h| h == place) {
        return None;
    }
    said(t).into_iter().find_map(|one| {
        if let Some((name, what)) = one.name.rsplit_once('.')
            && what != "show"
            && parts.iter().any(|p| p.0 == name)
        {
            return Some((name.into(), place.into()));
        }
        let inner = match place {
            "" => one.name.clone(),
            _ => format!("{place}.{}", one.name),
        };
        seen_elsewhere(table(t, &[&one.name])?, &inner, parts, here)
    })
}

/// What the two files were before this clip passed over, as far as these parts go, and the names of those parts.
fn without(
    data: &str,
    drawing: &str,
    clip: &str,
    wanted: impl Fn(&str, &str) -> bool,
) -> Result<(String, String, Vec<String>), String> {
    let doc = parsed(data)?;
    let doc = doc.get_ref();
    let scene = Scene::read(drawing, None)?;
    let mut gone: Vec<(String, String)> = vec![];
    let mut changes = Changes::default();
    let mut arts: Vec<String> = vec![];
    for section in SEEN {
        let own = table(doc, &[section]);
        for (name, first) in copies(doc, section, clip) {
            if !wanted(section, &first) {
                continue;
            }
            let entry = own.and_then(|t| table(t, &[&name]));
            let old = own.and_then(|t| table(t, &[&first]));
            let same = match section {
                "parts" => {
                    let art = |t, name: &String| word(t, "art").unwrap_or(name.clone());
                    same_shapes(&scene, &art(entry, &name), &art(old, &first))
                }
                "eyes" => ["lid", "lid_low"]
                    .iter()
                    .all(|l| match (word(entry, l), word(old, l)) {
                        (Some(a), Some(b)) => same_shapes(&scene, &a, &b),
                        (a, b) => a == b,
                    }),
                _ => same_shapes(&scene, &name, &first),
            };
            if !same {
                continue;
            }
            let named = match section {
                "parts" => vec![word(entry, "art").unwrap_or(name.clone())],
                "eyes" => ["lid", "lid_low"]
                    .iter()
                    .filter_map(|l| word(entry, l))
                    .filter(|l| l.ends_with(&format!("_{clip}")))
                    .collect(),
                _ => vec![name.clone()],
            };
            arts.extend(named);
            gone.push((name, first));
        }
    }
    if gone.is_empty() {
        return Ok((data.into(), drawing.into(), vec![]));
    }
    let here = ["rest".into(), clip.into(), format!("clip.{clip}")];
    if let Some((name, place)) = seen_elsewhere(doc, "", &gone, &here) {
        return Err(format!(
            "[{place}] has keys for \"{name}\" too, and would lose them. Take them out first, or give \"{name}\" another \
             name everywhere"
        ));
    }
    fn walk(
        data: &str,
        t: &DeTable,
        gone: &[(String, String)],
        out: &mut Changes,
    ) -> Result<(), String> {
        for one in said(t) {
            let name = one.name.rsplit_once('.').map_or(&one.name[..], |n| n.0);
            let line = data[..one.key.start].rfind('\n').map_or(0, |n| n + 1);
            let heading = data[line..].trim_start().starts_with('[');
            if gone.iter().any(|g| g.0 == name) && !heading {
                out.0.push((lines(data, &one)?, String::new()));
            } else if let Some(inner) = table(t, &[&one.name]).filter(|_| heading) {
                walk(data, inner, gone, out)?;
            }
        }
        Ok(())
    }
    walk(data, doc, &gone, &mut changes)?;
    if let Some(face) = table(doc, &["face"])
        && let Some(after) = word(Some(face), "after")
        && let Some((_, first)) = gone.iter().find(|g| g.0 == after)
        && let Some(one) = said(face).into_iter().find(|s| s.name == "after")
    {
        changes.0.push((one.value, format!("{first:?}")));
    }
    arts.sort();
    arts.dedup();
    // Another part may still show the same one.
    let parts = table(doc, &["parts"]);
    for one in parts.map(said).unwrap_or_default() {
        if !gone.iter().any(|g| g.0 == one.name) {
            let art = word(parts.and_then(|p| table(p, &[&one.name])), "art");
            arts.retain(|a| Some(a) != art.as_ref());
        }
    }
    let drawing = undraw(drawing, &arts)?;
    let gone = gone.into_iter().map(|g| g.1).collect();
    Ok((changes.write(data), drawing, gone))
}

/// Writes the second drawings and what shows them. Said again for the same clip, it makes them anew.
pub fn recolor(data: &str, drawing: &str, ask: &Recolor) -> Result<Recolored, String> {
    let mut left = vec![];
    loop {
        // A second drawing in a colour of its own stays if nothing comes in its place.
        let (new, gone) = pass(data, drawing, ask, &left)?;
        let lost = gone.into_iter().filter(|g| !new.parts.contains(g));
        let lost: Vec<String> = lost.collect();
        if lost.is_empty() {
            return Ok(new);
        }
        left.extend(lost);
    }
}

/// Makes it anew except for the second drawings of the parts that are `left` as they are. Gives the parts too whose
/// second drawing was taken out for it.
fn pass(
    data: &str,
    drawing: &str,
    ask: &Recolor,
    left: &[String],
) -> Result<(Recolored, Vec<String>), String> {
    let clip = ask.clip;
    let to = color(ask.to).ok_or_else(|| {
        let to = ask.to;
        format!("colour \"{to}\" is not understood. Write it as #E8303A")
    })?;
    if to[3] < 1.0 {
        return Err("the new colour cannot be see-through. Write it as #E8303A".into());
    }
    let doc = parsed(data)?;
    let doc = doc.get_ref();
    if word(table(doc, &["character"]), "kind").as_deref() == Some("ui") {
        return Err("this is for characters. A drawn thing of a page has states for it: see bonekit guide ui".into());
    }
    for part in ask.parts {
        let known = SEEN.iter().any(|s| table(doc, &[s, part]).is_some());
        if !known {
            let all = table(doc, &["parts"]).map(said).unwrap_or_default();
            let all: Vec<String> = all.into_iter().map(|s| s.name).collect();
            return Err(format!(
                "there is no part \"{part}\". There are {}",
                all.join(", ")
            ));
        }
    }
    if clip == "idle" && ask.stay {
        return Err("every other clip begins with what idle shows, so the colour would be seen in them too. To have it always, change it in drawing.svg".into());
    }
    // The two of a pair for the two sides go together.
    let mut chosen = ask.parts.to_vec();
    let sides = table(doc, &["facing_left"]);
    for one in sides.map(said).unwrap_or_default() {
        let pair = [word(sides, &one.name).unwrap_or_default(), one.name];
        if pair.iter().any(|p| ask.parts.contains(p)) {
            chosen.extend(pair);
        }
    }
    // The lids have the colour of what the eye lies on, and go with it.
    let under = {
        let scene = Scene::read(drawing, None)?;
        let parts = table(doc, &["parts"]).map(said).unwrap_or_default();
        let parts: Vec<String> = parts.into_iter().map(|p| p.name).collect();
        let before = after_of(doc).and_then(|a| parts.iter().position(|p| *p == a));
        let behind = before.map_or(parts.len(), |n| n + 1);
        // Second drawings lie there too, and are not seen at rest.
        let hidden = table(doc, &["rest"]).map(said).unwrap_or_default();
        let hidden = move |part: &String| {
            let name = format!("{part}.opacity");
            let mut all = hidden.iter().filter(|r| r.name == name);
            all.any(|r| data[r.value.clone()].parse() == Ok(0.0))
        };
        move |eye: &str| {
            let at = place_of(table(doc, &["eyes", eye])?)?;
            let mut seen = parts[..behind].iter().rev().filter(|p| !hidden(p));
            let on = seen.find(|part| {
                let own = table(doc, &["parts", part]);
                let art = word(own, "art").unwrap_or(part.to_string());
                let one = find(&scene, &art);
                one.is_some_and(|one| shapes(&scene, one).any(|(_, e)| e.path.winding(at) != 0))
            })?;
            Some(on.to_string())
        }
    };
    let wanted = |section: &str, name: &str| {
        let named = |name: &str| chosen.iter().any(|p| p == name);
        let lies_on = || under(name).is_some_and(|part| named(&part));
        ask.parts.is_empty() || named(name) || (section == "eyes" && lies_on())
    };
    let again =
        |section: &str, name: &str| wanted(section, name) && !left.iter().any(|l| l == name);
    let (data, drawing, gone) = without(data, drawing, clip, again)?;
    let data = &data[..];
    let doc = parsed(data)?;
    let doc = doc.get_ref();
    let scene = Scene::read(&drawing, None)?;

    let section = |name| table(doc, &[name]).map(said).unwrap_or_default();
    let rest = section("rest");
    let at_rest = |name: &str| {
        let one = rest.iter().find(|r| r.name == format!("{name}.opacity"))?;
        data[one.value.clone()].parse::<f64>().ok()
    };
    let own = [vec!["clip", clip], vec![clip]];
    let own = own.iter().find_map(|way| table(doc, way));
    let keys = own.map(said).unwrap_or_default();
    let fades = |name: &str| keys.iter().any(|k| k.name == format!("{name}.opacity"));
    if let Some(part) = ask.parts.iter().find(|p| fades(p)) {
        return Err(format!(
            "\"{part}.opacity\" has keys of its own in {clip}, and the new colour would show through. Name the other parts"
        ));
    }
    let free = |section: &str, name: &str| {
        let second = copies(doc, section, clip).iter().any(|c| c.0 == name);
        let unseen = at_rest(name) == Some(0.0);
        wanted(section, name)
            && !second
            && !fades(name)
            && (!unseen || ask.parts.iter().any(|p| p == name))
    };
    let art = |name: &str| word(table(doc, &["parts", name]), "art").unwrap_or(name.into());

    // Which colour it is, and who has it.
    let parts_all: Vec<Said> = section("parts");
    let parts: Vec<&Said> = parts_all
        .iter()
        .filter(|p| free("parts", &p.name))
        .collect();
    // What only comes in some clip, such as a flash, does not say which colour a character has.
    let shows = |p: &&&Said| {
        let show = rest.iter().find(|r| r.name == format!("{}.show", p.name));
        show.is_none_or(|r| !["0", "0.0", "false"].contains(&&data[r.value.clone()]))
    };
    let mut seen: Vec<String> = parts.iter().filter(shows).map(|p| art(&p.name)).collect();
    if seen.is_empty() {
        seen = parts.iter().map(|p| art(&p.name)).collect();
    }
    let (was, middle) =
        main_colour(&scene, &seen).ok_or("no part with a colour was found in drawing.svg")?;
    let change = Change {
        was: middle,
        to: tone(plain(to)),
    };
    let parts: Vec<&&Said> = parts
        .iter()
        .filter(|p| has_it(&scene, &drawing, &art(&p.name), &change))
        .collect();
    let mouths = ["mouth_open", "mouth_closed"].map(|m| word(face_of(doc), m));
    let face_parts = section("face_parts");
    let face_parts: Vec<&Said> = face_parts
        .iter()
        .filter(|p| free("face_parts", &p.name) && !mouths.iter().flatten().any(|m| *m == p.name))
        .filter(|p| has_it(&scene, &drawing, &p.name, &change))
        .collect();
    let lid = |eye: &str, which: &str| {
        let own = word(table(doc, &["eyes", eye]), which)?;
        has_it(&scene, &drawing, &own, &change).then_some(own)
    };
    let eyes = section("eyes");
    let eyes: Vec<&Said> = eyes
        .iter()
        .filter(|e| free("eyes", &e.name))
        .filter(|e| lid(&e.name, "lid").or(lid(&e.name, "lid_low")).is_some())
        .collect();

    // The drawing.
    let second = |name: &str| format!("{name}_{clip}");
    let mut drawn: Vec<String> = parts.iter().map(|p| art(&p.name)).collect();
    drawn.extend(face_parts.iter().map(|p| p.name.clone()));
    for eye in &eyes {
        drawn.extend(
            ["lid", "lid_low"]
                .into_iter()
                .filter_map(|l| lid(&eye.name, l)),
        );
    }
    drawn.sort();
    drawn.dedup();
    let mut new_drawing = drawing.clone();
    for one in &drawn {
        if find(&scene, &second(one)).is_some() {
            let second = second(one);
            let users = parts_all
                .iter()
                .filter(|p| p.name != second && art(&p.name) == second);
            let users: Vec<&str> = users
                .map(|p| p.name.strip_suffix(&format!("_{clip}")).unwrap_or(&p.name))
                .collect();
            return Err(match users.is_empty() {
                true => {
                    format!(
                        "there is a drawing \"{second}\" already. Take it out first, or give it another name if it is something else"
                    )
                }
                false => format!(
                    "{} has the same drawing \"{one}\". Name all parts that have it together",
                    users.join(", ")
                ),
            });
        }
        new_drawing = draw(&new_drawing, one, &second(one), &change, &drawn)?;
    }
    let new_drawing = point(new_drawing, &drawn, second, &change)?;

    // The data: first what there is, then what points at it.
    let mut changes = Changes::default();
    let copy =
        |changes: &mut Changes, section: &str, one: &Said, at: usize| -> Result<(), String> {
            lines(data, one)?;
            let mut value = data[one.value.clone()].to_string();
            let inner = table(doc, &[section, &one.name])
                .map(said)
                .unwrap_or_default();
            for set in inner.iter().rev() {
                let old = word(table(doc, &[section, &one.name]), &set.name);
                let changed = match (section, &set.name[..]) {
                    ("parts", "art") | ("eyes", "lid" | "lid_low") => {
                        old.filter(|old| drawn.contains(old))
                    }
                    _ => None,
                };
                if let Some(old) = changed {
                    let place = set.value.start - one.value.start..set.value.end - one.value.start;
                    value.replace_range(place, &format!("{:?}", second(&old)));
                }
            }
            changes.insert(at, format!("{} = {value}\n", quoted(&second(&one.name))));
            Ok(())
        };
    for one in &parts {
        copy(&mut changes, "parts", one, lines(data, one)?.end)?;
    }
    for one in &face_parts {
        copy(&mut changes, "face_parts", one, lines(data, one)?.end)?;
    }
    // The second eyes lie above all the first ones.
    for one in &eyes {
        let last = section("eyes")
            .iter()
            .map(|e| e.value.end)
            .max()
            .unwrap_or(0);
        let end = data[last..].find('\n').map_or(data.len(), |n| last + n + 1);
        copy(&mut changes, "eyes", one, end)?;
    }
    let mut names: Vec<String> = parts.iter().map(|p| p.name.clone()).collect();
    names.extend(face_parts.iter().chain(&eyes).map(|p| p.name.clone()));
    if let Some(after) = after_of(doc).filter(|a| parts.iter().any(|p| p.name == *a))
        && let Some(one) = section("face").iter().find(|s| s.name == "after")
    {
        changes
            .0
            .push((one.value.clone(), format!("{:?}", second(&after))));
    }
    follow(data, doc, &names, clip, &mut changes)?;

    let there = |name: &String| {
        SEEN.iter()
            .any(|s| table(doc, &[s, &second(name)]).is_some())
    };
    if let Some(name) = names.iter().find(|n| there(n)) {
        let second = second(name);
        return Err(format!(
            "there is a part \"{second}\" already. Take it out first, or give it another name if it is something else"
        ));
    }
    let hidden: String = names
        .iter()
        .map(|n| format!("\"{}.opacity\" = 0\n", second(n)))
        .collect();
    let end = |all: &[Said], otherwise: usize| -> usize {
        let last = all.iter().map(|s| s.value.end).max();
        let last = last.unwrap_or(otherwise);
        data[last..].find('\n').map_or(data.len(), |n| last + n + 1)
    };
    match heading(data, "rest") {
        Some(at) => changes.insert(end(&rest, at), hidden),
        // Before the clips, where a person looks for it.
        None => {
            let last = ["eyes", "face_parts", "face", "parts"];
            let last = last
                .iter()
                .flat_map(|s| section(s))
                .map(|s| s.value.end)
                .max();
            let at = end(&[], last.unwrap_or(data.len()));
            changes.insert(at, format!("\n[rest]\n{hidden}"));
        }
    }
    let lines: String = names
        .iter()
        .map(|n| {
            let seen = at_rest(n).filter(|x| *x > 0.0).unwrap_or(1.0);
            Ok(format!(
                "\"{}.opacity\" = {}\n",
                second(n),
                track(ask, seen)?
            ))
        })
        .collect::<Result<_, String>>()?;
    let there = [format!("clip.{clip}"), clip.to_string()];
    match there.iter().find_map(|name| heading(data, name)) {
        Some(at) => changes.insert(end(&keys, at), lines),
        None if own.is_some() => {
            return Err(format!(
                "the heading of {clip} in character.toml has to be [clip.{clip}]"
            ));
        }
        // A clip that the body has by itself keeps its movement, and gets this on top.
        None => changes.insert(data.len(), format!("\n[{clip}]\n{lines}")),
    }
    let mut new = changes.write(data);
    if data.contains("\r\n") {
        new = new.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    let new = Recolored {
        data: new,
        drawing: new_drawing,
        parts: names,
        was: hex(was),
    };
    Ok((new, gone))
}

fn face_of<'t, 'a>(doc: &'t DeTable<'a>) -> Option<&'t DeTable<'a>> {
    table(doc, &["face"])
}

fn after_of(doc: &DeTable) -> Option<String> {
    word(face_of(doc), "after")
}

/// Where the line of a heading begins.
fn heading(data: &str, name: &str) -> Option<usize> {
    let mut at = 0;
    for line in data.split_inclusive('\n') {
        let head = line.trim_start().strip_prefix('[');
        let head = head.and_then(|h| h.split_once(']')).map(|h| h.0.trim());
        if head == Some(name) {
            return Some(at);
        }
        at += line.len();
    }
    None
}

/// What shows and hides the first one does the same with the second, and so does turning round.
fn follow(
    data: &str,
    doc: &DeTable,
    names: &[String],
    clip: &str,
    changes: &mut Changes,
) -> Result<(), String> {
    fn walk(
        data: &str,
        t: &DeTable,
        names: &[String],
        clip: &str,
        out: &mut Changes,
    ) -> Result<(), String> {
        for one in said(t) {
            if let Some(first) = one.name.strip_suffix(".show")
                && names.iter().any(|n| n == first)
            {
                let value = &data[one.value.clone()];
                out.insert(
                    lines(data, &one)?.end,
                    format!("\"{first}_{clip}.show\" = {value}\n"),
                );
            } else if let Some(inner) = table(t, &[&one.name]) {
                walk(data, inner, names, clip, out)?;
            }
        }
        Ok(())
    }
    walk(data, doc, names, clip, changes)?;
    let sides = table(doc, &["facing_left"]);
    for one in sides.map(said).unwrap_or_default() {
        let other = word(sides, &one.name).unwrap_or_default();
        if !names.contains(&one.name) {
            let part = SEEN.iter().any(|s| table(doc, &[s, &one.name]).is_some());
            if part && names.contains(&other) {
                let name = &one.name;
                return Err(format!(
                    "\"{other}\" stands for \"{name}\" when it faces left, and only \"{other}\" has this colour. Name the other parts"
                ));
            }
            continue;
        }
        let other = match names.contains(&other) {
            true => format!("{other}_{clip}"),
            false => String::new(),
        };
        let name = quoted(&format!("{}_{clip}", one.name));
        changes.insert(lines(data, &one)?.end, format!("{name} = {other:?}\n"));
    }
    Ok(())
}

/// The keys of one that is seen from one second to another.
fn track(ask: &Recolor, seen: f64) -> Result<String, String> {
    let length = ask.length;
    let (from, until) = (ask.from.unwrap_or(0.0), ask.until.unwrap_or(length));
    if !(0.0 <= from && from < until && until <= length + 1e-6) {
        return Err(format!(
            "{} is {length} s long, so it begins at 0 or later and is back at {length} or sooner",
            ask.clip
        ));
    }
    if until - from < 0.1 {
        return Err("it needs at least 0.1 s to pass over and back".into());
    }
    if ask.stay && ask.looped {
        return Ok(format!("{seen}"));
    }
    let passes = ((until - from) * SHARE).min(PASSES);
    let at = |x: f64| (x * 100.0).round() / 100.0;
    let (from, until) = (at(from), until.min(length));
    let there = at(from + passes);
    if ask.stay {
        return Ok(format!("[[{from:?}, 0], [{there}, {seen}, -1.8]]"));
    }
    let back = at(until - passes);
    Ok(format!(
        "[[{from:?}, 0], [{there}, {seen}, -1.8], [{back}, {seen}], [{until}, 0, -1.8]]"
    ))
}
