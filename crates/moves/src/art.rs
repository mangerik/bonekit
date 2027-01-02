//! The mouths, the shut eyes, the stars and the spray, drawn for one face out of its own numbers, and how they come into
//! the two files of a character. Each is a part of its own that [rest] hides and a clip shows.

use std::fmt::Write as _;
use std::ops::Range;

use bonekit_play::Character;
use kurbo::{Affine, Point, Vec2};
use libm::{cos, sin};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::face::{Eye, Face, Looks};
use crate::write::sections;

/// Something that is drawn for a movement.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Piece {
    Frown,
    Clenched,
    Laugh,
    Round,
    /// Eyes that laugh, are pressed together, and turn round.
    Joy,
    Pinch,
    Spiral,
    /// Brows for a face that has none to turn.
    Brows,
    Spray,
    Star(usize),
}

const PINK: &str = "#FF6F7D";

const ALL: [Piece; 12] = [
    Piece::Frown,
    Piece::Clenched,
    Piece::Laugh,
    Piece::Round,
    Piece::Joy,
    Piece::Pinch,
    Piece::Spiral,
    Piece::Brows,
    Piece::Spray,
    Piece::Star(0),
    Piece::Star(1),
    Piece::Star(2),
];

/// Whether something of this name is drawn for a movement.
pub fn is_ready(name: &str) -> bool {
    let plain = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let plain = plain.strip_suffix('_').unwrap_or(plain);
    ALL.iter().any(|p| p.name() == plain)
}

impl Piece {
    pub fn mouth(name: &str) -> Option<Piece> {
        Some(match name {
            "frown" => Piece::Frown,
            "clenched" => Piece::Clenched,
            "laugh" => Piece::Laugh,
            "round" => Piece::Round,
            _ => return None,
        })
    }

    /// What it is called in both files, unless something else is called so. What flies has a name that nobody else gives
    /// to a garden hose or a star of their own.
    fn name(self) -> &'static str {
        match self {
            Piece::Frown => "mouth_frown",
            Piece::Clenched => "mouth_clenched",
            Piece::Laugh => "mouth_laugh",
            Piece::Round => "mouth_round",
            Piece::Joy => "eyes_joy",
            Piece::Pinch => "eyes_pinch",
            Piece::Spiral => "eyes_spiral",
            Piece::Brows => "brows_angry",
            Piece::Spray => "sneeze_spray",
            Piece::Star(0) => "dizzy_star_a",
            Piece::Star(1) => "dizzy_star_b",
            Piece::Star(_) => "dizzy_star_c",
        }
    }

    /// Whether it has a bone of its own, because it leaves the face.
    pub fn flies(self) -> bool {
        matches!(self, Piece::Spray | Piece::Star(_))
    }

    /// The name of this piece in the character: that under which it is there already, or a free one. A piece that somebody
    /// has drawn anew under the same name is used as well.
    pub fn called(self, c: &Character, looks: &Looks) -> String {
        let usual = self.name();
        let more = (2..).map(|n| format!("{usual}_{n}"));
        let all: Vec<String> = std::iter::once(usual.to_string())
            .chain(more.take(8))
            .collect();
        let hidden = |name: &String| {
            let show = format!("{name}.show");
            let mut channels = c.channels.iter();
            let off = channels.any(|k| k.name == show && k.rest[0] == 0.0);
            off && (!self.flies() || c.bone(name).is_some())
        };
        if let Some(there) = all.iter().find(|n| hidden(n)) {
            return there.clone();
        }
        let free = |n: &&String| !looks.has(n) && !looks.names(n) && c.bone(n).is_none();
        all.iter().find(free).unwrap_or(&all[0]).clone()
    }

    /// Where its bone turns, or the point of the face that it belongs to.
    pub fn at(self, face: Option<&Face>, top: Top) -> Point {
        let middle = |f: &Face| {
            let sum = f
                .eyes
                .iter()
                .fold(kurbo::Vec2::ZERO, |a, e| a + e.at.to_vec2());
            (sum / f.eyes.len().max(1) as f64).to_point()
        };
        match (self, face) {
            (Piece::Star(_), _) | (_, None) => top.at,
            (Piece::Joy | Piece::Pinch | Piece::Spiral | Piece::Brows, Some(f)) => middle(f),
            (Piece::Spray, Some(f)) => blows(f) + inside(f, top),
            (_, Some(f)) => f.mouth,
        }
    }

    /// As an element of the drawing. In a face that is turned it is turned as well.
    fn draw(self, id: &str, face: Option<&Face>, top: Top) -> String {
        if let (Piece::Spray, Some(face)) = (self, face) {
            let to = inside(face, top);
            let art = self.turned(id, Some(face), top);
            let art = art.replacen(&format!(" id=\"{id}\""), "", 1);
            return format!(
                "<g id=\"{id}\" transform=\"translate({:.2} {:.2})\">{art}</g>",
                to.x, to.y
            );
        }
        self.turned(id, face, top)
    }

    fn turned(self, id: &str, face: Option<&Face>, top: Top) -> String {
        let Some(face) = face.filter(|f| f.tilt != 0.0 && !matches!(self, Piece::Star(_))) else {
            return self.straight(id, face, top);
        };
        let middle = match self {
            Piece::Spray => face.mouth,
            _ => self.at(Some(face), top),
        };
        let back = Affine::rotate_about(-face.tilt, middle);
        let mut flat = face.clone();
        for eye in &mut flat.eyes {
            eye.at = back * eye.at;
        }
        flat.tilt = 0.0;
        let turn = format!(
            "<g id=\"{id}\" transform=\"rotate({:.1} {:.2} {:.2})\">",
            face.tilt.to_degrees(),
            middle.x,
            middle.y
        );
        let inner = self.straight(id, Some(&flat), top);
        format!(
            "{turn}{}</g>",
            inner.replacen(&format!(" id=\"{id}\""), "", 1)
        )
    }

    fn straight(self, id: &str, face: Option<&Face>, top: Top) -> String {
        let small = top.star < 6.0;
        let n = |v: f64| match small {
            true => format!("{}", (v * 1000.0).round() / 1000.0 + 0.0),
            false => format!("{}", (v * 10.0).round() / 10.0 + 0.0),
        };
        if let Piece::Star(_) = self {
            let corner = |i: usize| {
                let r = if i.is_multiple_of(2) {
                    top.star
                } else {
                    top.star * 0.45
                };
                let way = i as f64 * std::f64::consts::PI / 5.0;
                format!(
                    "{},{}",
                    n(top.at.x + r * sin(way)),
                    n(top.at.y - r * cos(way))
                )
            };
            let points: Vec<String> = (0..10).map(corner).collect();
            return format!(
                "<polygon id=\"{id}\" points=\"{}\" fill=\"#FFC83D\" stroke=\"#E08A00\" stroke-width=\"{}\" stroke-linejoin=\"round\"/>",
                points.join(" "),
                n(top.star * 0.16)
            );
        }
        let Some(face) = face else {
            return String::new();
        };
        let (at, w, s) = (face.mouth, face.wide, face.line);
        let (ink, deep) = (&face.ink, &face.deep);
        // Numbers in parts of the width, as a path.
        let path = |text: &str, across: f64, down: f64| {
            let mut out = String::new();
            let mut first = true;
            for one in text.split(' ') {
                match one.parse::<f64>() {
                    Ok(v) => {
                        let v = if first {
                            at.x + v * across
                        } else {
                            at.y + v * down
                        };
                        let apart = !out.ends_with(|c: char| c.is_alphabetic());
                        let _ = write!(out, "{}{}", if apart { " " } else { "" }, n(v));
                        first = !first;
                    }
                    Err(_) => out += one,
                }
            }
            out
        };
        let line = |d: &str, width: f64, ink: &str| {
            format!(
                "<path id=\"{id}\" d=\"{d}\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                n(width)
            )
        };
        // On a dark face the inside of the mouth needs an edge.
        let edge = match ink == deep {
            true => "stroke=\"none\"".to_string(),
            false => format!("stroke=\"{ink}\" stroke-width=\"{}\"", n(s)),
        };
        let eyes = |one: &dyn Fn(&Eye, f64, f64) -> String, thick: f64| {
            let middle = self.at(Some(face), top).x;
            let all: Vec<String> = face
                .eyes
                .iter()
                .map(|e| {
                    // To the nose.
                    let to = if face.eyes.len() < 2 {
                        face.mouth.x
                    } else {
                        middle
                    };
                    let inner = if to >= e.at.x { 1.0 } else { -1.0 };
                    let path = line(&one(e, face.reach(e), inner), face.lash() * thick, ink);
                    path.replacen(&format!(" id=\"{id}\""), "", 1)
                })
                .collect();
            format!("<g id=\"{id}\">{}</g>", all.concat())
        };
        match self {
            Piece::Frown => line(&path("M -0.72 0.3 Q 0 -0.48 0.72 0.3", w, w), s * 1.4, ink),
            Piece::Clenched => {
                let (x, y) = (at.x - 0.75 * w, at.y - 0.2 * w);
                let (x, y, wide, high) = (n(x), n(y), n(1.5 * w), n(0.56 * w));
                let teeth = "M -0.7 0.08 L 0.7 0.08 M -0.36 -0.18 L -0.36 0.34 M 0 -0.18 L 0 0.34 M 0.36 -0.18 L 0.36 0.34";
                format!(
                    "<g id=\"{id}\"><rect x=\"{x}\" y=\"{y}\" width=\"{wide}\" height=\"{high}\" rx=\"{}\" fill=\"#FFFFFF\" stroke=\"{deep}\" stroke-width=\"{}\"/><path d=\"{}\" fill=\"none\" stroke=\"{deep}\" stroke-width=\"{}\"/></g>",
                    n(0.2 * w),
                    n(s),
                    path(teeth, w, w),
                    n(s * 0.6)
                )
            }
            Piece::Laugh => {
                let (a, d) = (face.laugh.x, face.laugh.y / 1.12);
                // Less deep, the corners stay where a smile has them.
                let up = d.min(w);
                let top = path("M -1 -0.3 Q 0 -0.06 1 -0.3", a, up);
                let low = path("C 1.05 0.62 0.6 1.12 0 1.12 C -0.6 1.12 -1.05 0.62", a, d);
                let low = format!("{low} {} {}Z", n(at.x - a), n(at.y - 0.3 * up));
                // A flat one would be all tongue, and teeth say more.
                let flat = face.laugh.y < 0.75 * w;
                let teeth = match flat {
                    true => {
                        let d = path(
                            "M -0.86 -0.27 Q 0 -0.05 0.86 -0.27 L 0.78 0.08 Q 0 0.24 -0.78 0.08 Z",
                            a,
                            up,
                        );
                        format!("<path d=\"{d}\" fill=\"#FFFFFF\" stroke=\"none\"/>")
                    }
                    false => String::new(),
                };
                let tongue = path(
                    if flat {
                        "M -0.5 0.84 Q 0 0.5 0.5 0.84 C 0.36 1 0.2 1.03 0 1.03 C -0.2 1.03 -0.36 1 -0.5 0.84 Z"
                    } else {
                        "M -0.66 0.74 Q 0 0.24 0.66 0.74 C 0.46 1 0.24 1.03 0 1.03 C -0.24 1.03 -0.46 1 -0.66 0.74 Z"
                    },
                    a,
                    d,
                );
                format!(
                    "<g id=\"{id}\"><path d=\"{top}{low}\" fill=\"{deep}\" {edge} stroke-linejoin=\"round\"/>{teeth}<path d=\"{tongue}\" fill=\"{PINK}\" stroke=\"none\"/></g>"
                )
            }
            Piece::Round => {
                let tongue =
                    "M -0.24 0.34 Q 0 0.12 0.24 0.34 Q 0.14 0.47 0 0.47 Q -0.14 0.47 -0.24 0.34 Z";
                format!(
                    "<g id=\"{id}\"><ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{deep}\" {edge}/><path d=\"{}\" fill=\"{PINK}\" stroke=\"none\"/></g>",
                    n(at.x),
                    n(at.y + 0.06 * w),
                    n(0.36 * w),
                    n(0.48 * w),
                    path(tongue, w, w)
                )
            }
            Piece::Joy => eyes(
                &|e, r, _| {
                    let (x, y) = (e.at.x, e.at.y);
                    let ends = n(y + 0.35 * r);
                    format!(
                        "M{} {ends}Q{} {} {} {ends}",
                        n(x - r),
                        n(x),
                        n(y - 1.15 * r),
                        n(x + r)
                    )
                },
                1.0,
            ),
            Piece::Pinch => eyes(
                &|e, r, inner| {
                    let (x, y) = (e.at.x, e.at.y);
                    let out = n(x - inner * 0.8 * r);
                    format!(
                        "M{out} {}L{} {}L{out} {}",
                        n(y - 0.6 * r),
                        n(x + inner * 0.7 * r),
                        n(y),
                        n(y + 0.55 * r)
                    )
                },
                1.0,
            ),
            Piece::Spiral => eyes(
                &|e, r, _| {
                    let steps = 30;
                    let mut out = String::new();
                    for i in 0..=steps {
                        let t = f64::from(i) / f64::from(steps);
                        let way = t * 1.8 * std::f64::consts::TAU;
                        let far = r * (0.08 + 1.15 * t);
                        let _ = write!(
                            out,
                            "{}{} {}",
                            if i == 0 { "M" } else { "L" },
                            n(e.at.x + far * cos(way)),
                            n(e.at.y + far * sin(way))
                        );
                    }
                    out
                },
                0.72,
            ),
            Piece::Brows => eyes(
                &|e, _, inner| {
                    let (wide, high) = (e.half.x.max(0.16 * face.wide), e.half.y);
                    let y = e.at.y - high;
                    let (from, to) = (e.at.x - inner * 1.2 * wide, e.at.x + inner * 0.85 * wide);
                    format!(
                        "M{} {}L{} {}",
                        n(from),
                        n(y - 0.75 * wide),
                        n(to),
                        n(y + 0.08 * wide)
                    )
                },
                1.25,
            ),
            Piece::Spray => {
                let (wide, low) = (1.02 * face.laugh.x, 1.16 * face.laugh.y);
                let ahead = face.ahead();
                let mut all = String::new();
                for (way, long) in [
                    (-58.0, 0.55),
                    (-30.0, 0.7),
                    (-4.0, 0.75),
                    (24.0, 0.7),
                    (52.0, 0.55_f64),
                ] {
                    let way = f64::to_radians(way) + ahead;
                    let out = |far: f64| {
                        let p = at + Vec2::new((wide + far) * sin(way), (low + far) * cos(way));
                        format!("{} {}", n(p.x), n(p.y))
                    };
                    let d = format!("M{}L{}", out(0.0), out(long * w));
                    all += &line(&d, w * 0.16, "#6FC3F7").replacen(&format!(" id=\"{id}\""), "", 1);
                }
                format!("<g id=\"{id}\">{all}</g>")
            }
            Piece::Star(_) => String::new(),
        }
    }
}

/// Where the spray begins.
fn blows(face: &Face) -> Point {
    face.mouth + face.out() * (1.05 * face.laugh.y)
}

/// So far from its place the spray is drawn, in the middle of the head, or it would make the character larger.
pub fn inside(face: &Face, top: Top) -> Vec2 {
    let from = blows(face);
    Vec2::new(top.at.x - from.x, (top.at.y - from.y) / 2.0)
}

/// Where the stars go round, how far to each side, and how large one is.
#[derive(Clone, Copy, Debug)]
pub struct Top {
    pub at: Point,
    pub around: f64,
    /// Higher by so much, or two ears would hide them.
    pub lift: f64,
    pub star: f64,
}

/// A name in a section of the data, and where it and its value stand.
struct Entry {
    name: String,
    from: usize,
    to: usize,
}

fn entries(data: &str, section: &str) -> Result<Option<Vec<Entry>>, String> {
    let table = DeTable::parse(data).map_err(|e| format!("character.toml: {}", e.message()))?;
    let table = table.get_ref();
    let found = table.iter().find(|(k, _)| k.get_ref() == section);
    let Some((_, found)) = found else {
        return Ok(None);
    };
    let inner = match found.get_ref() {
        DeValue::Table(t) => t,
        _ => return Err(format!("has something else than a section [{section}]")),
    };
    let one = |(key, value): (&Spanned<std::borrow::Cow<str>>, &Spanned<DeValue>)| {
        let line = data[..key.span().start].rfind('\n').map_or(0, |n| n + 1);
        // Written as [parts.hat] or beside other names, a new line would belong to something else.
        if !data[line..key.span().start]
            .trim_matches([' ', '\t', '"', '\''])
            .is_empty()
        {
            return Err(format!(
                "needs [{section}] as one section, a line for each name"
            ));
        }
        let end = value.span().end;
        Ok(Entry {
            name: key.get_ref().to_string(),
            from: line,
            to: end + data[end..].find('\n').unwrap_or(data.len() - end),
        })
    };
    let all: Result<Vec<Entry>, String> = inner.iter().map(one).collect();
    let mut all = all?;
    all.sort_by_key(|e| e.from);
    Ok(Some(all))
}

/// Writes lines into a section, behind one of its names or at its end.
fn write(
    data: &mut String,
    section: &str,
    behind: Option<&str>,
    lines: &[String],
) -> Result<(), String> {
    if lines.is_empty() {
        return Ok(());
    }
    let end = if data.contains("\r\n") { "\r\n" } else { "\n" };
    let text = lines.join(end);
    let all = entries(data, section)?;
    let place: Option<Range<usize>> = all.as_ref().and_then(|all| {
        let named = all.iter().find(|e| Some(&e.name[..]) == behind);
        named.or(all.last()).map(|e| e.to..e.to)
    });
    match place {
        Some(place) => {
            let back = data[..place.start].ends_with('\r');
            let at = place.start - usize::from(back);
            data.insert_str(at, &format!("{end}{text}"));
        }
        // A heading with nothing below it.
        None if all.is_some() => {
            let heading = sections(data).into_iter().find(|s| s.0 == section);
            let at = heading
                .ok_or_else(|| format!("has an empty section [{section}]"))?
                .1
                .start;
            let before = if data[..at].ends_with('\n') { "" } else { end };
            data.insert_str(at, &format!("{before}{text}{end}"));
        }
        None => *data = format!("{}{end}{end}[{section}]{end}{text}{end}", data.trim_end()),
    }
    Ok(())
}

/// Both files with these pieces, each hidden while nothing shows it. What is there already stays as it is.
pub fn put(
    [data, drawing]: [&str; 2],
    pieces: &[(Piece, String)],
    face: Option<&Face>,
    (head, top): (&str, Top),
) -> Result<[String; 2], String> {
    let mut there = vec![];
    for section in ["parts", "face_parts"] {
        there.extend(
            entries(data, section)?
                .unwrap_or_default()
                .into_iter()
                .map(|e| e.name),
        );
    }
    let new = pieces.iter().filter(|p| !there.contains(&p.1));
    let pieces: Vec<&(Piece, String)> = new.collect();
    if pieces.is_empty() {
        return Ok([data.into(), drawing.into()]);
    }
    let mut out = data.to_string();
    let small = top.star < 6.0;
    let place = |p: Point| {
        let by = if small { 100.0 } else { 1.0 };
        let [x, y] = [p.x, p.y].map(|n| (n * by).round() / by + 0.0);
        format!("[{x}, {y}]")
    };
    let rigged = face.is_some_and(|f| f.rigged);
    let bone = face.map_or(head, |f| &f.bone);
    let (mut bones, mut loose, mut parts, mut rest) = (vec![], vec![], vec![], vec![]);
    for (piece, name) in &pieces {
        let at = place(piece.at(face, top));
        if piece.flies() {
            let on = if matches!(piece, Piece::Star(_)) {
                head
            } else {
                bone
            };
            bones.push(format!("{name} = [\"{on}\", {at}]"));
            loose.push(format!("{name} = {{ bone = \"{name}\", loose = true }}"));
        } else if let Some(face) = face.filter(|_| rigged) {
            let eyes = matches!(piece, Piece::Joy | Piece::Pinch | Piece::Spiral);
            let [x, y] = face.depth[usize::from(eyes)];
            parts.push(format!("{name} = {{ at = {at}, depth = [{x}, {y}] }}"));
        } else {
            parts.push(format!("{name} = {{ bone = \"{bone}\" }}"));
        }
        rest.push(format!("\"{name}.show\" = 0"));
    }
    let behind = face.and_then(|f| f.behind.as_deref());
    write(&mut out, "bones", None, &bones)?;
    write(
        &mut out,
        if rigged { "face_parts" } else { "parts" },
        behind,
        &parts,
    )?;
    write(&mut out, "parts", None, &loose)?;
    write(&mut out, "rest", None, &rest)?;

    let end = drawing
        .rfind("</svg>")
        .ok_or("needs a drawing that ends with </svg>")?;
    let line = if drawing.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let art: Vec<String> = pieces
        .iter()
        .map(|(p, name)| p.draw(name, face, top))
        .collect();
    let before = if drawing[..end].ends_with('\n') {
        ""
    } else {
        line
    };
    let drawing = format!(
        "{}{before}{}{line}{}",
        &drawing[..end],
        art.join(line),
        &drawing[end..]
    );
    Ok([out, drawing])
}
