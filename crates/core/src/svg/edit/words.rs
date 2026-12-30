//! Words in a drawing: a group with one path for each letter, which every program can show, and `data-` attributes that
//! remember what they say and how, so that they can be written again. Which form a letter has comes from outside, because
//! nothing here knows a font: see crates/words.

use std::hash::Hasher;
use std::ops::RangeInclusive;

use kurbo::{Affine, BezPath, PathEl, Point, Shape, Vec2};
use roxmltree::Node;

use super::{Added, Pen, escaped, fresh, number, only, rounded, said, usual, write};

/// Where the lines of words begin, seen from the place that they are put at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

impl Align {
    pub const ALL: [(&str, Align); 3] = [
        ("left", Align::Left),
        ("center", Align::Center),
        ("right", Align::Right),
    ];

    pub fn named(name: &str) -> Option<Align> {
        Align::ALL.iter().find(|a| a.0 == name).map(|a| a.1)
    }

    pub fn name(self) -> &'static str {
        Align::ALL[self as usize].0
    }
}

/// How large the font may be, in units of the drawing. Below it all points of a letter fall together, and far above it a
/// letter is cut into so many pieces that nobody waits for them.
pub const SIZES: RangeInclusive<f64> = 0.01..=1e5;

/// What words say and how.
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    /// A new line is `\n`.
    pub text: String,
    /// The name of the font.
    pub font: String,
    /// The height of its letters with their room, in units of the drawing.
    pub size: f64,
    /// 400 is usual, 700 is bold.
    pub weight: f64,
    /// More room between the letters, or less.
    pub spacing: f64,
    pub align: Align,
}

/// Whether a group of words is as it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    /// Or a letter only looks another way or stands elsewhere.
    Whole,
    /// The attributes say something else than the letters, which were not written again.
    Undrawn,
    /// Somebody changed the form of a letter, took one out or put something in.
    ByHand,
}

/// One letter, or several that a font draws as one. Its form is as the font has it, in the coordinates of the group.
#[derive(Debug, Clone, PartialEq)]
pub struct Letter {
    pub text: String,
    pub path: BezPath,
}

const NAMES: [&str; 7] = [
    "data-text",
    "data-font",
    "data-size",
    "data-weight",
    "data-spacing",
    "data-align",
    "data-made",
];

/// The usual hash of a text (FNV), which is the same on every system. Enough to see that somebody was here.
struct Fnv(u32);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0.into()
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u32::from(*b)).wrapping_mul(0x0100_0193);
        }
    }
}

fn stamp<'s>(all: impl Iterator<Item = &'s str>) -> String {
    let mut out = Fnv(0x811c_9dc5);
    for one in all {
        out.write(one.as_bytes());
        out.write(&[0]);
    }
    format!("{:08x}", out.finish())
}

impl Words {
    /// What the group says, but for the last of `NAMES`.
    fn values(&self) -> [String; 6] {
        [
            self.text.clone(),
            self.font.clone(),
            number(self.size),
            number(self.weight),
            number(self.spacing),
            self.align.name().into(),
        ]
    }

    fn made(&self, letters: &[String]) -> String {
        let values = self.values();
        let letters = stamp(letters.iter().map(|l| &l[..]));
        format!("{letters}-{}", stamp(values.iter().map(|v| &v[..])))
    }
}

/// What a group of words says, or None for any other element.
pub(in crate::svg) fn read(el: Node) -> Option<(Words, Made)> {
    if !is_words(el) {
        return None;
    }
    let number = |name, usual: f64| {
        let said = el.attribute(name).and_then(|v| v.trim().parse().ok());
        said.filter(|v: &f64| v.is_finite()).unwrap_or(usual)
    };
    let words = Words {
        text: el.attribute("data-text")?.into(),
        font: el.attribute("data-font").unwrap_or_default().into(),
        // Somebody else may have written the file.
        size: Some(number("data-size", 16.0))
            .filter(|s| SIZES.contains(s))
            .unwrap_or(16.0),
        weight: number("data-weight", 400.0),
        spacing: number("data-spacing", 0.0).clamp(-SIZES.end(), *SIZES.end()),
        align: el
            .attribute("data-align")
            .and_then(Align::named)
            .unwrap_or_default(),
    };
    let blank = |n: &Node| n.is_text() && n.text().is_none_or(|t| t.trim().is_empty());
    let mut letters = vec![];
    for kid in el.children().filter(|n| !blank(n)) {
        // A comment or another shape would be lost.
        match kid.attribute("d").filter(|_| kid.has_tag_name("path")) {
            Some(d) if !kid.has_children() => letters.push(d.to_string()),
            _ => return Some((words, Made::ByHand)),
        }
    }
    let now = words.made(&letters);
    let then = el.attribute("data-made").unwrap_or_default();
    let made = match (then.split_once('-'), now.split_once('-')) {
        (Some(a), Some(b)) if a == b => Made::Whole,
        (Some(a), Some(b)) if a.0 == b.0 => Made::Undrawn,
        // Somebody began a group in our form and left the letters to us.
        _ if letters.is_empty() && !words.text.trim().is_empty() => Made::Undrawn,
        _ => Made::ByHand,
    };
    Some((words, made))
}

pub(in crate::svg) fn is_words(el: Node) -> bool {
    el.has_tag_name("g") && el.has_attribute("data-text")
}

/// As it goes into the file. Three places behind the point, as for every other number.
fn form(path: &BezPath) -> String {
    let mut out = String::new();
    let mut add = |letter: char, points: &[Point]| {
        out.push(letter);
        let all: Vec<String> = points
            .iter()
            .map(|p| format!("{},{}", number(p.x), number(p.y)))
            .collect();
        out += &all.join(" ");
    };
    for e in path.elements() {
        match *e {
            PathEl::MoveTo(a) => add('M', &[a]),
            PathEl::LineTo(a) => add('L', &[a]),
            PathEl::QuadTo(a, b) => add('Q', &[a, b]),
            PathEl::CurveTo(a, b, c) => add('C', &[a, b, c]),
            PathEl::ClosePath => add('Z', &[]),
        }
    }
    out
}

/// Which of the old letters is which of the new ones: as many as can be in the same order, and those that have a look of
/// their own before all others.
fn same(old: &[(&str, bool)], new: &[&str]) -> Vec<Option<usize>> {
    let wide = new.len() + 1;
    let worth = |own: bool| if own { wide } else { 1 };
    let mut best = vec![0; (old.len() + 1) * wide];
    for (i, (text, own)) in old.iter().enumerate().rev() {
        for (j, other) in new.iter().enumerate().rev() {
            let without = best[(i + 1) * wide + j].max(best[i * wide + j + 1]);
            let with = best[(i + 1) * wide + j + 1] + worth(*own);
            best[i * wide + j] = if text == other {
                with.max(without)
            } else {
                without
            };
        }
    }
    let mut out = vec![None; old.len()];
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        let here = best[i * wide + j];
        if old[i].0 == new[j] && here == best[(i + 1) * wide + j + 1] + worth(old[i].1) {
            out[i] = Some(j);
            (i, j) = (i + 1, j + 1);
        } else if here == best[(i + 1) * wide + j] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// What is written between the tags of the group, each letter with what it had of its own.
fn inside(letters: &[(String, String)], gap: &str) -> String {
    let one = |(d, own): &(String, String)| format!("{gap}<path d=\"{d}\"{own}/>");
    letters.iter().map(one).collect()
}

/// Puts new words in front of everything in a group. `at` is where they stand in the coordinates of that group.
pub fn add(
    text: &str,
    into: usize,
    id: &str,
    fill: &str,
    at: Point,
    words: &Words,
    letters: &[Letter],
) -> Added {
    write(text, |pen| {
        let into = pen.node(into)?;
        let mut taken = pen.ids();
        let id = match taken.contains(id) {
            true => fresh(id, &mut taken),
            false => id.to_string(),
        };
        let forms: Vec<String> = letters.iter().map(|l| form(&l.path)).collect();
        let mut out = format!("<g id=\"{}\"", escaped(&id));
        let made = words.made(&forms);
        for (name, value) in NAMES.iter().zip(words.values().iter().chain([&made])) {
            out += &format!(" {name}=\"{}\"", escaped(value));
        }
        // The strokes of which a font puts a letter together lie over each other. A line around them, which somebody may
        // give the words, would be seen inside the letter as well if it lay in front.
        out += &format!(" fill=\"{}\" paint-order=\"stroke\"", escaped(fill));
        // Words have no line and no holes because the group around them says so for its own shapes.
        for (name, value) in pen.passed_on(into)? {
            if !["fill", "paint-order"].contains(&name) && value != usual(name) {
                out += &format!(" {name}=\"{}\"", usual(name));
            }
        }
        out.extend(said(Affine::translate(at.to_vec2())).map(|t| format!(" transform=\"{t}\"")));
        let space = pen.space_before(into.range().start);
        let indent = space.rsplit('\n').next().unwrap_or_default();
        let gap = format!("\n{indent}    ");
        let kids: Vec<_> = forms.into_iter().map(|d| (d, String::new())).collect();
        out += &format!(">{}\n{indent}  </g>", inside(&kids, &gap));
        pen.insert(into, None, &[out], &[]);
        Ok(())
    })
}

/// A drawing in which words were written again, and what was lost by it.
pub struct Again {
    pub drawing: String,
    /// The letters that had a colour, a place or anything else of their own and are not there any more.
    pub lost: Vec<String>,
}

/// Writes other words into a group of words, or the same in another way. `old` are the letters that were there, which
/// tells what each path is; without them no letter can be known again.
///
/// Everything else about the group stays, and so does what a letter has of its own, as long as the letter is still
/// there. `by` moves all of it, in the coordinates of the group.
pub fn again(
    text: &str,
    one: usize,
    words: &Words,
    letters: &[Letter],
    old: Option<&[Letter]>,
    by: Vec2,
) -> Result<Again, String> {
    let mut lost = vec![];
    let drawing = only(write(text, |pen| {
        let el = pen.node(one)?;
        let (before, made) = read(el).ok_or("These are no words that can be written again")?;
        let kids: Vec<Node> = el.children().filter(Node::is_element).collect();
        let own = kids
            .iter()
            .map(|k| pen.own_look(*k))
            .collect::<Result<Vec<_>, _>>()?;
        let known = old.filter(|old| made == Made::Whole && old.len() == kids.len());
        let forms: Vec<String> = letters.iter().map(|l| form(&l.path)).collect();
        let mut new: Vec<(String, String)> =
            forms.iter().map(|d| (d.clone(), String::new())).collect();
        if own.iter().any(Option::is_some) {
            let old: Vec<(&str, bool)> = match known {
                Some(old) => {
                    let all = old.iter().zip(&own);
                    all.map(|(l, own)| (&l.text[..], own.is_some())).collect()
                }
                None => vec![],
            };
            let texts: Vec<&str> = letters.iter().map(|l| &l.text[..]).collect();
            let which = same(&old, &texts);
            for (i, look) in own.iter().enumerate() {
                let Some((rest, turn)) = look else { continue };
                let Some(j) = which.get(i).copied().flatten() else {
                    let name = known.map_or("a letter", |old| &old[i].text[..]);
                    lost.push(name.to_string());
                    continue;
                };
                let place = |d: &str| {
                    let path = BezPath::from_svg(d).unwrap_or_default();
                    path.control_box().center().to_vec2()
                };
                // It moves as it did, seen from the letter, wherever and however large the letter is now.
                let to = Affine::translate(place(&forms[j]))
                    * Affine::scale(words.size / before.size)
                    * Affine::translate(-place(kids[i].attribute("d").unwrap_or("")));
                let turn = turn.and_then(|t| said(to * t * to.inverse()));
                let turn = turn.map(|t| format!(" transform=\"{t}\""));
                new[j].1 = format!("{rest}{}", turn.unwrap_or_default());
            }
        }
        let made = words.made(&forms);
        for (name, value) in NAMES.iter().zip(words.values().iter().chain([&made])) {
            if el.attribute(*name) != Some(value) {
                pen.attribute(el, name, Some(value));
            }
        }
        // A gradient over all of it goes on running from its first letter to the last.
        let whole = |letters: &mut dyn Iterator<Item = BezPath>| {
            let boxes = letters.map(|path| path.bounding_box());
            boxes.reduce(|a, b| a.union(b)).unwrap_or_default()
        };
        let old = kids.iter().filter_map(|k| k.attribute("d"));
        let old = whole(&mut old.filter_map(|d| BezPath::from_svg(d).ok()));
        let now = whole(&mut forms.iter().filter_map(|d| BezPath::from_svg(d).ok()));
        pen.stretch(el, old, now)?;
        if by != Vec2::ZERO {
            let to = pen.transform(el)? * Affine::translate(by);
            pen.attribute(el, "transform", said(to).as_deref());
        }
        pen.fill(el, &new);
        Ok(())
    }))?;
    Ok(Again { drawing, lost })
}

/// Makes ordinary shapes out of words. They look the same and cannot be typed any more.
pub fn plain(text: &str, which: &[usize]) -> Result<String, String> {
    only(write(text, |pen| {
        for one in which {
            let el = pen.node(*one)?;
            NAMES.iter().for_each(|n| pen.attribute(el, n, None));
        }
        Ok(())
    }))
}

/// Makes one ordinary shape out of all letters of each, which can be joined with others. Whatever a letter has of its own
/// but its place is lost.
pub fn shape(text: &str, which: &[usize]) -> Added {
    let new = only(write(text, |pen| {
        for one in which {
            let el = pen.node(*one)?;
            if !is_words(el) {
                return Err("These are no words".into());
            }
            let all = pen.quiet(|r| r.shape(el, Affine::IDENTITY));
            NAMES.iter().for_each(|n| pen.attribute(el, n, None));
            pen.attribute(el, "d", Some(&form(&all)));
            let mut kids = el.children();
            if let (Some(first), Some(last)) = (kids.next(), el.last_child()) {
                let place = first.range().start..last.range().end;
                pen.changes.push((place, String::new()));
            }
            pen.rename_tag(el, "path");
        }
        Ok(())
    }))?;
    // Those behind have other numbers without the letters in front of them.
    let scene = crate::Scene::read(text, None)?;
    let gone = |one: usize| {
        which
            .iter()
            .filter(move |w| **w < one)
            .map(|w| scene.whole(*w).count() - 1)
    };
    Ok((
        new,
        which
            .iter()
            .map(|one| one - gone(*one).sum::<usize>())
            .collect(),
    ))
}

/// The groups of words whose letters do not say what their attributes say, by the line and the name.
pub fn undrawn(text: &str) -> Vec<(usize, String)> {
    let Ok(doc) = super::parse(text) else {
        return vec![];
    };
    let all = doc.descendants().filter(Node::is_element);
    let undrawn = all.filter(|el| read(*el).is_some_and(|w| w.1 == Made::Undrawn));
    undrawn
        .map(|el| {
            let line = text[..el.range().start].matches('\n').count() + 1;
            (line, el.attribute("id").unwrap_or_default().to_string())
        })
        .collect()
}

/// What a letter has besides its form: its attributes as they are written, and its transform by itself.
type Look = Option<(String, Option<Affine>)>;

impl<'a> Pen<'a> {
    fn own_look(&self, el: Node<'a, 'a>) -> Result<Look, String> {
        let (mut rest, mut turn) = (String::new(), None);
        for a in el.attributes() {
            match (a.name(), a.namespace()) {
                ("d", None) => {}
                ("transform", None) => turn = Some(self.transform(el)?),
                _ => rest += &format!(" {}", &self.text[a.range()]),
            }
        }
        Ok((!rest.is_empty() || turn.is_some()).then_some((rest, turn)))
    }

    /// Other letters instead of all that is in a group.
    fn fill(&mut self, el: Node<'a, 'a>, letters: &[(String, String)]) {
        let whole = el.range();
        let own = &self.text[whole.clone()];
        let kids: Vec<Node> = el.children().filter(|n| !n.is_text()).collect();
        if let [first, .., last] | [first @ last] = &kids[..] {
            let gap = self.space_before(first.range().start);
            let from = first.range().start - gap.len();
            let place = from..last.range().end;
            self.changes.push((place, inside(letters, gap)));
            return;
        }
        let new = inside(letters, "\n    ");
        if own.ends_with("/>") {
            self.changes
                .push((whole.end - 2..whole.end, format!(">{new}\n  </g>")));
        } else {
            let end = whole.start + own.rfind("</").unwrap_or(own.len());
            let from = el.first_child().map_or(end, |n| n.range().start);
            self.changes.push((from..end, format!("{new}\n  ")));
        }
    }
}

/// The size in units of the drawing at which words are seen, whose group may have been made larger by hand.
pub fn seen_size(words: &Words, to: Affine) -> f64 {
    let size = words.size * libm::sqrt(to.determinant().abs());
    rounded(size, 1e3).parse().unwrap_or(size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scene;

    /// A font in which every letter is a box, as wide as its number in the alphabet.
    fn letters(words: &Words) -> Vec<Letter> {
        let mut x = 0.0;
        let mut out = vec![];
        for c in words.text.chars() {
            let wide = (c as u32 % 32) as f64 * words.size / 32.0 + 1.0;
            if !c.is_whitespace() {
                let r = kurbo::Rect::new(x, -words.size, x + wide, 0.0);
                out.push(Letter {
                    text: c.into(),
                    path: r.to_path(0.1),
                });
            }
            x += wide + 1.0;
        }
        out
    }

    fn words(text: &str) -> Words {
        Words {
            text: text.into(),
            font: "Boxes".into(),
            size: 32.0,
            weight: 400.0,
            spacing: 0.0,
            align: Align::Left,
        }
    }

    const START: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 240 96\">\n  <!-- mine -->\n  <rect id=\"face\" width=\"200\" height=\"56\" data-x='kept'/>\n</svg>\n";

    fn begun(text: &str) -> (String, usize) {
        let words = words(text);
        let at = Point::new(20.0, 50.0);
        let (new, all) = add(START, 0, "label", "#fff", at, &words, &letters(&words)).unwrap();
        (new, all[0])
    }

    fn change(text: &str, one: usize, to: &Words) -> Again {
        let before = Scene::read(text, None).unwrap().elements[one].words.clone();
        let old = letters(&before.unwrap().0);
        again(text, one, to, &letters(to), Some(&old), Vec2::ZERO).unwrap()
    }

    fn state(text: &str, one: usize) -> Made {
        let scene = Scene::read(text, None).unwrap();
        scene.elements[one].words.clone().unwrap().1
    }

    #[test]
    fn words_are_written_and_written_again() {
        let (one, i) = begun("Buy now");
        assert!(one.starts_with(START.trim_end_matches("\n</svg>\n")));
        assert_eq!(state(&one, i), Made::Whole);
        assert_eq!(one.matches("<path").count(), 6);
        // Twice the same id would make one of them unknown.
        let w = words("x");
        let (two, _) = add(&one, 0, "label", "#fff", Point::ZERO, &w, &letters(&w)).unwrap();
        assert!(two.contains("id=\"label-2\""));
        // Moved and coloured by hand, it can still be written, and what the hand did stays.
        let moved = super::super::place(&one, &[(i, Affine::translate((10.0, 5.0)))]).unwrap();
        let moved = super::super::set(&moved, &[i], "fill", "#FFD98A").unwrap();
        assert_eq!(state(&moved, i), Made::Whole);
        let other = change(&moved, i, &words("Sell <it>\n\"&\""));
        assert!(other.lost.is_empty());
        assert!(other.drawing.contains("#FFD98A") && other.drawing.contains("translate(30 55)"));
        let scene = Scene::read(&other.drawing, None).unwrap();
        let said = scene.elements[i].words.clone().unwrap();
        assert_eq!(said, (words("Sell <it>\n\"&\""), Made::Whole));
        // And back, to the byte.
        assert_eq!(change(&other.drawing, i, &words("Buy now")).drawing, moved);
        // Nothing is left of it, and it comes back.
        let none = change(&moved, i, &words(" ")).drawing;
        assert_eq!(state(&none, i), Made::Whole);
        assert_eq!(none.matches("<path").count(), 0);
        assert_eq!(
            state(&change(&none, i, &words("Buy")).drawing, i),
            Made::Whole
        );
    }

    #[test]
    fn a_letter_keeps_what_it_has_of_its_own() {
        let (one, i) = begun("Buy now");
        // The n is red and turned, the y stands higher.
        let one = super::super::set(&one, &[i + 4], "fill", "#f00").unwrap();
        let middle = |text: &str, one: usize| {
            let scene = Scene::read(text, None).unwrap();
            scene.elements[one].path.bounding_box().center()
        };
        let turn = Affine::rotate_about(0.5, middle(&one, i + 4));
        let up = Affine::translate((0.0, -8.0));
        let one = super::super::place(&one, &[(i + 4, turn), (i + 3, up)]).unwrap();
        assert_eq!(state(&one, i), Made::Whole);
        let other = change(&one, i, &words("Do buy it now"));
        assert!(other.lost.is_empty(), "{:?}", other.lost);
        let scene = Scene::read(&other.drawing, None).unwrap();
        let red: Vec<usize> = (0..scene.elements.len())
            .filter(|k| scene.elements[*k].fill.text == "#f00")
            .collect();
        // "Dobuyitnow": the n is the eighth.
        assert_eq!(red, [i + 8]);
        let angle = super::super::turned(scene.elements[i + 8].own).unwrap().0;
        assert!((angle - 0.5f64.to_degrees()).abs() < 1e-3);
        // Around its own middle and not flung away.
        let plain = change(&begun("Do buy it now").0, i, &words("Do buy it now"));
        let off = middle(&other.drawing, i + 8) - middle(&plain.drawing, i + 8);
        assert!(off.hypot() < 0.01, "{off:?}");
        let off = middle(&other.drawing, i + 5) - middle(&plain.drawing, i + 5);
        assert!((off - Vec2::new(0.0, -8.0)).hypot() < 0.01, "{off:?}");
        // Twice as large, it stands twice as much higher.
        let mut large = words("Do buy it now");
        large.size = 64.0;
        let large_one = change(&other.drawing, i, &large);
        let off = middle(&large_one.drawing, i + 5)
            - middle(&change(&plain.drawing, i, &large).drawing, i + 5);
        assert!((off - Vec2::new(0.0, -16.0)).hypot() < 0.01, "{off:?}");
        // Without an n and a y somebody has to be asked.
        assert_eq!(change(&one, i, &words("Sell it")).lost, ["y", "n"]);
        // And without the old letters nobody knows which is which.
        let to = words("Buy now!");
        let blind = again(&one, i, &to, &letters(&to), None, Vec2::ZERO).unwrap();
        assert_eq!(blind.lost, ["a letter", "a letter"]);
    }

    #[test]
    fn says_what_was_done_to_words() {
        let (one, i) = begun("Buy now");
        let bent = one.replacen("d=\"M0,", "d=\"M1,", 1);
        assert_ne!(bent, one);
        assert_eq!(state(&bent, i), Made::ByHand);
        let more = one.replacen("<path", "<!-- mine --><path", 1);
        assert_eq!(state(&more, i), Made::ByHand);
        assert!(undrawn(&bent).is_empty());
        let said = one.replacen("data-text=\"Buy now\"", "data-text=\"Sell\"", 1);
        assert_eq!(state(&said, i), Made::Undrawn);
        assert_eq!(undrawn(&said), [(4, "label".to_string())]);
        assert_eq!(
            state(&change(&said, i, &words("Sell")).drawing, i),
            Made::Whole
        );
        let short = START.replace("</svg>", "<g data-text=\"Hi\"/></svg>");
        assert_eq!(state(&short, 2), Made::Undrawn);
        assert_eq!(
            state(&change(&short, 2, &words("Hi")).drawing, 2),
            Made::Whole
        );
        let shapes = plain(&one, &[i]).unwrap();
        assert!(!shapes.contains("data-text") && shapes.contains("data-x"));
        assert_eq!(shapes.matches("<path").count(), 6);
    }

    #[test]
    fn a_gradient_runs_over_all_letters() {
        use super::super::{Shade, flat, shade};
        let (one, i) = begun("Buy now");
        let stops = [(0.0, [1.0, 0.0, 0.0, 1.0]), (1.0, [0.0, 0.0, 1.0, 1.0])];
        let new = |round| Shade {
            round,
            stops: Some(&stops),
            ends: None,
        };
        let there = |text: &str| {
            let scene = Scene::read(text, None).unwrap();
            let e = &scene.elements[i];
            let r = e.to().transform_rect_bbox(e.bounds.unwrap());
            (e.fill.gradient.clone().unwrap(), r)
        };
        let straight = shade(&one, &[i], "fill", &new(false)).unwrap();
        assert_eq!(state(&straight, i), Made::Whole);
        // Said once, at the words and not at a letter.
        assert_eq!(straight.matches("url(#").count(), 1);
        let near = |text: &str| {
            let (gradient, r) = there(text);
            let [a, b] = gradient.ends;
            assert!(
                (a.x - r.x0).abs() < 0.01 && (b.x - r.x1).abs() < 0.01,
                "{gradient:?} {r:?}"
            );
        };
        near(&straight);
        let longer = change(&straight, i, &words("Buy now or never")).drawing;
        near(&longer);
        // An x1 of 0 needs not be said.
        let back = change(&longer, i, &words("Buy now")).drawing;
        assert_eq!(back, straight.replace(" x1=\"0\"", ""));
        // Its ends go where the hand puts them.
        let ends = [Point::new(30.0, 40.0), Point::new(60.0, 45.0)];
        let by_hand = Shade {
            round: false,
            stops: None,
            ends: Some(ends),
        };
        let pulled = shade(&straight, &[i], "fill", &by_hand).unwrap();
        let got = there(&pulled).0.ends;
        assert!((got[0] - ends[0]).hypot() + (got[1] - ends[1]).hypot() < 0.01);
        assert!(
            there(&shade(&straight, &[i], "fill", &new(true)).unwrap())
                .0
                .round
        );
        // Beside a rectangle each has its own, and one colour takes both away.
        let both = shade(&one, &[i - 1, i], "fill", &new(false)).unwrap();
        near(&both);
        assert_eq!(both.matches("<linearGradient").count(), 2);
        let plain = flat(&both, &[i - 1, i], "fill", "#fff").unwrap();
        assert!(!plain.contains("Gradient"), "{plain}");
    }

    #[test]
    fn words_become_one_shape() {
        let (one, i) = begun("Buy");
        let more =
            super::super::add(&one, 0, "<rect id=\"last\" width=\"5\" height=\"5\"/>").unwrap();
        let (new, which) = shape(&more.0, &[i]).unwrap();
        assert_eq!(which, [i]);
        let [old, now] = [&more.0, &new].map(|t| Scene::read(t, None).unwrap());
        assert_eq!(now.elements.len(), old.elements.len() - 3);
        let e = &now.elements[i];
        assert!(e.kind == "path" && e.why.is_none() && e.id.as_deref() == Some("label"));
        let was = &old.elements[i];
        let was = was.to().transform_rect_bbox(was.bounds.unwrap());
        assert!((e.path.bounding_box().origin() - was.origin()).hypot() < 0.01);
        assert_eq!(
            shape(&more.0, &[more.1[0]]).err().unwrap(),
            "These are no words"
        );
    }

    #[test]
    fn words_are_not_drawn_as_the_group_around_them_says() {
        let outline = START.replace(
            "viewBox",
            "fill=\"none\" stroke=\"#000\" fill-rule=\"evenodd\" viewBox",
        );
        let w = words("Hi");
        let (new, all) = add(&outline, 0, "a", "#fff", Point::ZERO, &w, &letters(&w)).unwrap();
        let scene = Scene::read(&new, None).unwrap();
        let letter = &scene.elements[all[0] + 1];
        assert!(letter.stroke.is_none() && letter.fill.text == "#fff");
        assert!(new.contains("fill-rule=\"nonzero\""));
    }
}
