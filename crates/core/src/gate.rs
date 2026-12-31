//! The gate in front of the reader, for a piece that comes from a stranger: it either hands back the same drawing and data
//! without what is only words, or refuses with a reason. The server of the gallery and the editor both use it, and neither
//! believes that the other has. Everything is looked at before anything is computed from it, so a file made to do harm
//! costs no more time than an honest one.
//!
//! It cannot tell an honest name from an order to an agent that is spelled as a row of names. Whoever gives such a piece
//! to an agent has to say that the words in it are content.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use roxmltree::{Document, Node, NodeId, NodeType};
use serde::{Deserialize, Serialize};
use toml::de::{DeTable, DeValue};

use crate::problem::{Log, Problem, Source};
use crate::svg::{self, Drawing, SHAPES, SVG, href};
use crate::{Character, Scene};

/// Bytes of the two files, and of what is built from them.
pub const DRAWING: usize = 1 << 20;
pub const DATA: usize = 256 << 10;
pub const BUILT: usize = 8_000_000;
/// Elements in the file, and what is drawn when every `<use>` and every clip is followed.
const ELEMENTS: usize = 20_000;
const DRAWN: u64 = 20_000;
/// How deep elements lie in each other, and how far one may refer to the next.
const DEEP: usize = 64;
const CHAIN: usize = 256;
const NUMBER: f64 = 1e6;
/// Characters of an attribute that is no path, and of a word in the data.
const WORDS: usize = 200;
const WORD: usize = 80;
/// Numbers in all paths together, counted as often as they are drawn.
const POINTS: u64 = 150_000;
/// Rules in the style sheets. Each is held against each element.
const RULES: usize = 1_000;
/// Seconds of a clip.
const LONG: f64 = 120.0;
/// What an address on the page of a maker may have, and the other words, in characters.
const LINK: usize = 200;
const NAME: usize = 60;
const ABOUT: usize = 140;

const HOLDS: [&str; 9] = [
    "svg",
    "g",
    "use",
    "defs",
    "symbol",
    "clipPath",
    "linearGradient",
    "radialGradient",
    "stop",
];
const ONLY_WORDS: [&str; 3] = ["desc", "title", "metadata"];
/// What drawing programs leave in a file although nothing shows it. Where something does, the piece is refused.
const UNSHOWN: [&str; 3] = ["filter", "mask", "switch"];
/// Attributes that Bonekit reads itself, and reads as numbers.
const OWN_NUMBERS: [&str; 5] = [
    "data-box",
    "data-line",
    "data-size",
    "data-spacing",
    "data-weight",
];
/// Movements of all kinds. A person looks at each of them before a piece is shown.
const MOVEMENTS: usize = 100;
const XLINK: &str = "http://www.w3.org/1999/xlink";

/// Why a piece does not get through, and where.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Refused {
    pub why: String,
    pub file: Option<&'static str>,
    pub line: Option<usize>,
}

/// The two files of a piece. Without data it is just a drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub drawing: String,
    pub data: Option<String>,
}

fn no<T>(file: &'static str, line: Option<usize>, why: impl Into<String>) -> Result<T, Refused> {
    let why = why.into();
    let file = Some(file);
    Err(Refused { why, file, line })
}

fn line(text: &str, at: usize) -> Option<usize> {
    let before = &text.as_bytes()[..at.min(text.len())];
    Some(before.iter().filter(|b| **b == b'\n').count() + 1)
}

/// Gives the piece back without comments, notes, words that nobody sees and anything else that the built file does not
/// need, and otherwise byte for byte as it was.
pub fn clean(drawing: &str, data: Option<&str>) -> Result<Piece, Refused> {
    let data = data.map(clean_data).transpose()?;
    if drawing.len() > DRAWING {
        return no(D, None, "the drawing is larger than 1 MB");
    }
    let whole = without_doctype(drawing)?;
    let (drawing, doubt) = clean_drawing(&whole)?;
    let piece = Piece { drawing, data };
    // Only when nothing at all has changed was it something that nobody sees.
    if let Some((what, here)) = doubt {
        let before = Piece {
            drawing: whole,
            data: piece.data.clone(),
        };
        let before = before.build("piece")?.bytes;
        if piece.build("piece").map(|c| c.bytes) != Ok(before) {
            return no(D, here, format!("{what} has no place in a drawing"));
        }
    }
    Ok(piece)
}

/// The drawing without its document type and without what that declares, which nothing unfolds. The lines stay where they
/// are, so that a reason names the right one.
fn without_doctype(text: &str) -> Result<String, Refused> {
    const TYPE: &str = "<!DOCTYPE";
    let mut at = 0;
    // Only comments and notes to programs stand before it.
    loop {
        at += text[at..].len()
            - text[at..]
                .trim_start_matches([' ', '\t', '\r', '\n', '\u{feff}'])
                .len();
        let skip = [("<!--", "-->"), ("<?", "?>")];
        let Some((_, end)) = skip.iter().find(|(b, _)| text[at..].starts_with(b)) else {
            break;
        };
        match text[at..].find(end) {
            Some(n) => at += n + end.len(),
            None => break,
        }
    }
    if !text[at..].starts_with(TYPE) {
        return Ok(text.into());
    }
    let (from, mut inside, mut quote) = (at, false, None);
    at += TYPE.len();
    let end = loop {
        let Some(c) = text[at..].chars().next() else {
            return no(D, line(text, from), "the drawing is cut off");
        };
        if quote.is_none() && text[at..].starts_with("<!--") {
            let Some(n) = text[at..].find("-->") else {
                return no(D, line(text, at), "the drawing is cut off");
            };
            at += n + 3;
            continue;
        }
        at += c.len_utf8();
        match (quote, c) {
            (Some(q), c) if q == c => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '[') => inside = true,
            (None, ']') => inside = false,
            (None, '>') if !inside => break at,
            (None, _) => {}
        }
    };
    let lines = "\n".repeat(text[from..end].matches('\n').count());
    Ok(format!("{}{lines}{}", &text[..from], &text[end..]))
}

/// Something that was taken out although it could be seen, and where it stood.
type Doubt = Option<(String, Option<usize>)>;

const D: &str = "drawing.svg";
const T: &str = "character.toml";

fn clean_drawing(text: &str) -> Result<(String, Doubt), Refused> {
    let (mut cut, mut doubt) = tags(text)?;
    let doc = match svg::parse(text) {
        Ok(doc) => doc,
        Err(e) if e.to_string().contains("entity") => {
            let why = "the drawing uses entities. Save it as a plain SVG";
            return no(D, Some(e.line), why);
        }
        Err(e) => return no(D, Some(e.line), e.to_string()),
    };
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return no(D, None, "the drawing is not an <svg> file");
    }
    let mut rules = 0;
    let mut kept = HashSet::new();
    for node in doc.descendants() {
        // Goes with what holds it.
        if node.parent().is_some_and(|p| !kept.contains(&p.id())) && node.id() != doc.root().id() {
            continue;
        }
        let here = line(text, node.range().start);
        match node.node_type() {
            NodeType::Root => {
                kept.insert(node.id());
            }
            NodeType::Comment | NodeType::PI => cut.push(node.range()),
            NodeType::Text => {
                let holder = node.parent().filter(|p| p.tag_name().name() == "style");
                if let Some(holder) = holder {
                    let sheet = node.text().unwrap_or("");
                    // Written with &#42; it would not be seen as one when the comments are taken out.
                    if sheet.matches("/*").count() > text[holder.range()].matches("/*").count() {
                        return no(D, here, "<style> holds a hidden comment");
                    }
                    rules += sheet_of(sheet, here)?;
                }
            }
            NodeType::Element => {
                let name = node.tag_name().name();
                let foreign = node.tag_name().namespace().is_some_and(|n| n != SVG);
                if foreign || ONLY_WORDS.contains(&name) {
                    cut.push(node.range());
                    continue;
                }
                if UNSHOWN.contains(&name) {
                    cut.push(node.range());
                    doubt.get_or_insert((format!("<{name}>"), here));
                    continue;
                }
                kept.insert(node.id());
                if !HOLDS.contains(&name) && name != "style" && !SHAPES.contains(&name) {
                    let more = match name {
                        "text" => ". Turn the words into shapes first",
                        "image" => ". Draw what is in the picture",
                        _ => "",
                    };
                    return no(D, here, format!("<{name}> has no place in a drawing{more}"));
                }
                if name == "style" && node.children().any(|n| n.is_element()) {
                    return no(D, here, "<style> holds more than rules");
                }
                cut.extend(attributes(text, node, here)?);
            }
        }
    }
    if rules > RULES {
        return no(
            D,
            None,
            format!("the style sheet has more than {RULES} rules"),
        );
    }
    drawn(text, &doc)?;
    Ok((without(text, cut), doubt))
}

/// Looks at one element, and gives the attributes that nothing reads.
fn attributes(text: &str, el: Node, here: Option<usize>) -> Result<Vec<Range<usize>>, Refused> {
    let mut cut = vec![];
    for a in el.attributes() {
        let (name, value) = (a.name(), a.value());
        let low = name.to_ascii_lowercase();
        if low.starts_with("on") {
            return no(D, here, format!("{} would run a script", short(name)));
        }
        let link = name == "href" && a.namespace().is_none_or(|n| n == XLINK);
        if a.namespace().is_some() && !link {
            // Notes of a drawing program, with the space before them.
            let from = a.range().start;
            let from = from - usize::from(text.as_bytes()[from - 1].is_ascii_whitespace());
            cut.push(from..a.range().end);
            continue;
        }
        if link && !value.trim().starts_with('#') {
            return no(D, here, "a link leads out of the drawing");
        }
        if outside(value) {
            return no(D, here, format!("{} leads out of the drawing", short(name)));
        }
        let long = ["d", "points", "style"].contains(&name);
        if !long && value.chars().count() > WORDS {
            return no(D, here, format!("{} is too long", short(name)));
        }
        if name == "style" && value.contains("/*") {
            return no(D, here, "style holds a comment");
        }
        // Names, and words that are kept so that they can be written again.
        let noted = ["data-", "aria-"].iter().any(|n| low.starts_with(n));
        let noted = noted && !OWN_NUMBERS.contains(&name);
        let words = link || noted || ["id", "class"].contains(&name);
        if !words && !numbers(value) {
            return no(D, here, format!("a number in {} is too large", short(name)));
        }
    }
    Ok(cut)
}

fn short(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(40).collect()
}

/// `url(...)` may only name something in the same file, and nothing may be a link to somewhere else.
fn outside(value: &str) -> bool {
    let low = value.to_ascii_lowercase();
    let url = low.split("url(").skip(1).any(|rest| {
        let rest = rest.trim_start().trim_start_matches(['"', '\'']);
        !rest.trim_start().starts_with('#')
    });
    url || ["javascript:", "http:", "https:", "data:", "file:", "\\"]
        .iter()
        .any(|bad| low.contains(bad))
}

/// Whether every number in it is one that a drawing can have.
fn numbers(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        // #1E3000 is a colour and no number.
        if bytes[at] == b'#' {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_alphanumeric() {
                at += 1;
            }
            continue;
        }
        let from = at;
        let digits = |at: &mut usize| {
            let from = *at;
            while bytes.get(*at).is_some_and(u8::is_ascii_digit) {
                *at += 1;
            }
            *at > from
        };
        let whole = digits(&mut at);
        let dot = bytes.get(at) == Some(&b'.') && bytes.get(at + 1).is_some_and(u8::is_ascii_digit);
        if dot {
            at += 1;
            digits(&mut at);
        }
        if !whole && !dot {
            at += 1;
            continue;
        }
        if matches!(bytes.get(at), Some(b'e' | b'E')) {
            let mut end = at + 1;
            end += usize::from(matches!(bytes.get(end), Some(b'+' | b'-')));
            if digits(&mut end) {
                at = end;
            }
        }
        let fine = value[from..at].parse::<f64>().is_ok_and(|n| n <= NUMBER);
        if !fine {
            return false;
        }
    }
    true
}

/// Looks at a style sheet, and gives how many rules it has.
fn sheet_of(sheet: &str, here: Option<usize>) -> Result<usize, Refused> {
    let sheet = charset(sheet).map_or(sheet, |n| &sheet[n..]);
    if sheet.contains('@') || outside(sheet) {
        return no(D, here, "<style> brings something from outside");
    }
    let mut plain = String::new();
    let mut rest = sheet;
    while let Some((before, after)) = rest.split_once("/*") {
        plain += before;
        rest = after.split_once("*/").map_or("", |(_, after)| after);
    }
    plain += rest;
    let values = plain.split(['{', '}']).skip(1).step_by(2);
    for value in values {
        if !numbers(value) {
            return no(D, here, "a number in <style> is too large");
        }
    }
    Ok(plain.matches('{').count())
}

/// Where a style sheet goes on that begins with the letters it is written in. All of them are UTF-8 here.
fn charset(sheet: &str) -> Option<usize> {
    let rest = sheet.trim_start().strip_prefix("@charset")?;
    let (named, after) = rest.split_once(';')?;
    let named = named.trim().trim_matches(['"', '\'']);
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    named.chars().all(plain).then(|| sheet.len() - after.len())
}

/// The comments of a style sheet.
fn notes(text: &str, at: Range<usize>) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut from = at.start;
    while let Some(begin) = text[from..at.end].find("/*") {
        let begin = from + begin;
        let end = text[begin + 2..at.end].find("*/");
        let end = end.map_or(at.end, |n| begin + 2 + n + 2);
        out.push(begin..end);
        from = end;
    }
    out
}

/// Goes over the marks of the file without building anything from them, because a file that lies very deep takes the
/// parser a very long time. Gives what says nothing about the drawing: the document type, the words between the marks, and
/// the comments of a style sheet.
fn tags(text: &str) -> Result<(Vec<Range<usize>>, Doubt), Refused> {
    let bytes = text.as_bytes();
    let (mut at, mut deep, mut many) = (0, 0usize, 0usize);
    // Where the style sheet began that is being read, and where the last mark ended.
    let (mut sheet, mut last) = (None, 0);
    let (mut cut, mut doubt) = (vec![], None);
    let unfinished = |at| no(D, line(text, at), "the drawing is cut off");
    while let Some(n) = text[at..].find('<') {
        at += n;
        if sheet.is_none() && !text[last..at].trim().is_empty() {
            cut.push(last..at);
        }
        let skip = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")];
        if let Some((begin, end)) = skip.iter().find(|(begin, _)| text[at..].starts_with(begin)) {
            let Some(n) = text[at..].find(end) else {
                return unfinished(at);
            };
            let from = at;
            at += n + end.len();
            if sheet.is_none() && *begin == "<![CDATA[" {
                cut.push(from..at);
            }
            last = at;
            continue;
        }
        let from = at;
        let mut quote = None;
        at += 1;
        let end = loop {
            let Some(b) = bytes.get(at) else {
                return unfinished(from);
            };
            at += 1;
            match (quote, *b) {
                (Some(q), b) if q == b => quote = None,
                (Some(_), _) => {}
                (None, b'"' | b'\'') => quote = Some(*b),
                (None, b'[') if bytes[from + 1] == b'!' => {
                    return no(D, line(text, from), "the drawing declares entities");
                }
                (None, b'>') => break at,
                (None, _) => {}
            }
        };
        last = end;
        let name = text[from + 1..end].trim_start_matches('/');
        let name = name.split(|c: char| c.is_ascii_whitespace() || "/>".contains(c));
        let name = name.map(|n| n.rsplit(':').next().unwrap_or(n)).next();
        if name == Some("style") {
            if let Some(began) = sheet.take() {
                cut.extend(notes(text, began..from));
                if let Some(n) = charset(&text[began..from]) {
                    cut.push(began..began + n);
                    doubt.get_or_insert(("@charset".to_string(), line(text, began)));
                }
            }
            if bytes[from + 1] != b'/' && bytes[end - 2] != b'/' {
                sheet = Some(end);
            }
        }
        match bytes[from + 1] {
            b'!' => cut.push(from..end),
            b'/' => deep = deep.saturating_sub(1),
            _ => {
                many += 1;
                if deep >= DEEP {
                    let why = format!("groups lie more than {DEEP} deep");
                    return no(D, line(text, from), why);
                }
                if many > ELEMENTS {
                    return no(D, None, format!("it has more than {ELEMENTS} elements"));
                }
                deep += usize::from(bytes[end - 2] != b'/');
            }
        }
    }
    Ok((cut, doubt))
}

/// How much is drawn when everything that refers to something else is followed. It adds up and draws nothing, so a file
/// of a few lines that unfolds into millions of shapes costs no time here.
fn drawn(text: &str, doc: &Document) -> Result<(), Refused> {
    let drawing = Drawing::new(doc, Source { name: D, text }, 1.0, &mut Log::default());
    // First whether anybody cuts something out at all: to ask each element costs as much as all the rest.
    let cuts = text.contains("clip-path");
    let mut done: HashMap<NodeId, [u64; 2]> = HashMap::new();
    let mut open: HashSet<NodeId> = HashSet::new();
    let next = |el: Node| -> Vec<NodeId> {
        let mut out: Vec<_> = el
            .children()
            .filter(Node::is_element)
            .map(|k| k.id())
            .collect();
        let used = (el.tag_name().name() == "use")
            .then(|| href(node_of(doc, el)))
            .flatten();
        let clip = cuts
            .then(|| drawing.property(node_of(doc, el), "clip-path"))
            .flatten();
        let named = |link: &str| {
            let id = link.trim().trim_start_matches("url(").trim_end_matches(')');
            let id = id.trim().trim_matches(['"', '\'']).trim_start_matches('#');
            drawing.named(id).map(|n| n.id())
        };
        out.extend(used.and_then(named));
        out.extend(clip.and_then(named));
        out
    };
    // Each step is an element and what is still to be added up of it.
    let mut path: Vec<(NodeId, Vec<NodeId>, [u64; 2])> = vec![];
    let begin = |id: NodeId| {
        let el = doc.get_node(id).expect("it is of this document");
        let long = ["d", "points"].iter().filter_map(|n| el.attribute(*n));
        let long: usize = long.map(|v| v.len().div_ceil(4)).sum();
        (id, next(el), [1, long as u64])
    };
    let root = doc.root_element().id();
    open.insert(root);
    path.push(begin(root));
    while let Some((id, left, sum)) = path.last_mut() {
        let Some(one) = left.pop() else {
            let (id, sum) = (*id, *sum);
            path.pop();
            open.remove(&id);
            done.insert(id, sum);
            if let Some((_, _, above)) = path.last_mut() {
                *above = [0, 1].map(|i| above[i].saturating_add(sum[i]));
            }
            continue;
        };
        if let Some(known) = done.get(&one) {
            *sum = [0, 1].map(|i| sum[i].saturating_add(known[i]));
            continue;
        }
        let at = doc.get_node(one).map(|n| n.range().start);
        let at = at.and_then(|at| line(text, at));
        if !open.insert(one) {
            return no(D, at, "something in the drawing is made of itself");
        }
        if path.len() > CHAIN {
            return no(
                D,
                at,
                "too many things in the drawing are made of each other",
            );
        }
        path.push(begin(one));
    }
    let [shapes, points] = done[&root];
    if shapes > DRAWN {
        return no(D, None, format!("it draws more than {DRAWN} shapes"));
    }
    if points > POINTS {
        return no(D, None, "its lines have too many points. Make them simpler");
    }
    Ok(())
}

/// The same element, for as long as the document lives.
fn node_of<'a>(doc: &'a Document<'a>, el: Node) -> Node<'a, 'a> {
    doc.get_node(el.id()).expect("it is of this document")
}

fn without(text: &str, mut cut: Vec<Range<usize>>) -> String {
    cut.sort_by_key(|r| r.start);
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for r in cut {
        if r.start >= at {
            out += &text[at..r.start];
        }
        at = at.max(r.end);
    }
    out + &text[at..]
}

fn clean_data(text: &str) -> Result<String, Refused> {
    if text.len() > DATA {
        return no(T, None, "the data is larger than 256 KB");
    }
    let (mut cut, mut at) = (vec![], 0);
    let bytes = text.as_bytes();
    while let Some(b) = bytes.get(at) {
        match b {
            b'"' | b'\'' => {
                if text[at..].starts_with(&[char::from(*b); 3].iter().collect::<String>()) {
                    return no(T, line(text, at), "the data holds a long text");
                }
                let from = at;
                at += 1;
                while bytes.get(at).is_some_and(|c| c != b && *c != b'\n') {
                    at += 1 + usize::from(*b == b'"' && bytes[at] == b'\\');
                }
                if bytes.get(at) != Some(b) {
                    return no(T, line(text, from), "a word in the data has no end");
                }
                at += 1;
            }
            b'#' => {
                let end = text[at..].find('\n').map_or(text.len(), |n| at + n);
                cut.push(at..end);
                at = end;
            }
            _ => at += 1,
        }
    }
    let plain = without(text, cut);
    let table = match DeTable::parse(&plain) {
        Ok(table) => table,
        Err(e) => {
            let at = e.span().and_then(|s| line(&plain, s.start));
            return no(T, at, format!("the data cannot be read: {}", e.message()));
        }
    };
    let all = table.get_ref().iter();
    let all = all.filter(|(key, _)| ["clip", "state", "value"].contains(&&key.get_ref()[..]));
    let all = all.filter_map(|(_, kinds)| Some(kinds.get_ref().as_table()?.len()));
    if all.sum::<usize>() > MOVEMENTS {
        return no(T, None, format!("it has more than {MOVEMENTS} movements"));
    }
    for (key, value) in table.get_ref() {
        known(&plain, key.get_ref(), key.span().start, value.get_ref())?;
    }
    Ok(plain)
}

/// Looks at a value and everything in it. The parser has seen to it that it is not deep.
fn known(text: &str, key: &str, at: usize, value: &DeValue) -> Result<(), Refused> {
    let here = line(text, at);
    if key.chars().count() > WORD {
        return no(T, here, "a name in the data is too long");
    }
    let number = match value {
        DeValue::String(word) if word.chars().count() > WORD => {
            return no(T, here, format!("{} holds a long text", short(key)));
        }
        DeValue::Array(all) => {
            for one in all.iter() {
                known(text, key, one.span().start, one.get_ref())?;
            }
            None
        }
        DeValue::Table(all) => {
            for (key, one) in all {
                known(text, key.get_ref(), key.span().start, one.get_ref())?;
            }
            None
        }
        DeValue::Integer(n) => Some(
            i64::from_str_radix(n.as_str(), n.radix())
                .map(|n| n as f64)
                .ok(),
        ),
        DeValue::Float(n) => Some(n.as_str().parse::<f64>().ok()),
        _ => None,
    };
    match number {
        Some(n) if !n.is_some_and(|n| n.abs() <= NUMBER) => {
            no(T, here, format!("{} is too large", short(key)))
        }
        Some(Some(n)) if key == "length" && n > LONG => {
            no(T, here, "a clip is longer than two minutes")
        }
        _ => Ok(()),
    }
}

impl Piece {
    /// Builds it. Just a drawing becomes one still thing for a page, so that it is shown the same way as everything else.
    pub fn build(&self, name: &str) -> Result<Character, Refused> {
        let made;
        let (data, drawing) = match &self.data {
            Some(data) => (data, &self.drawing),
            None => {
                made = still(&self.drawing)?;
                (&made.0, &made.1)
            }
        };
        let built = crate::compile_text(name, data, drawing).map_err(|all| {
            let of = |p: &Problem| [D, T].into_iter().find(|f| *f == p.file);
            Refused {
                why: all[0].text.clone(),
                file: of(&all[0]).filter(|_| self.data.is_some()),
                line: all[0].line.filter(|_| self.data.is_some()),
            }
        })?;
        match built.bytes.len() > BUILT {
            true => no(D, None, "what is built from it is larger than 8 MB"),
            false => Ok(built),
        }
    }
}

/// The data and the drawing for a piece that has no data: all of it is one part that never moves.
fn still(drawing: &str) -> Result<(String, String), Refused> {
    let scene = Scene::read(drawing, None).or_else(|why| no(D, None, why))?;
    if let Some(e) = scene.elements.iter().find(|e| e.why.is_some()) {
        let why = e.why.clone().unwrap_or_default();
        return no(D, line(drawing, e.range.start), why);
    }
    let points = scene.elements.iter().enumerate();
    let points = points.filter(|(i, _)| !scene.is(*i, |e| e.hidden));
    let points = points.flat_map(|(_, e)| e.mesh.points.iter().zip(&e.mesh.solid));
    let boxes = points
        .filter(|p| *p.1)
        .map(|(p, _)| kurbo::Rect::new(p[0], p[1], p[0], p[1]));
    let Some(covers) = boxes.reduce(|a, b| a.union(b)) else {
        return no(D, None, "nothing is drawn yet");
    };
    let r = scene.frame.unwrap_or(covers);
    if !(r.width() >= 1.0 && r.height() >= 1.0) {
        return no(D, None, "the drawing is too small");
    }
    let doc = svg::parse(drawing).or_else(|e| no(D, None, e.to_string()))?;
    let root = doc.root_element();
    let all = root.children().filter(Node::is_element).map(|n| n.range());
    let all = all.reduce(|a, b| a.start..b.end);
    let all = all.expect("something is drawn, so something is there");
    let mut name = "drawing".to_string();
    while drawing.contains(&format!("\"{name}\"")) || drawing.contains(&format!("'{name}'")) {
        name.push('_');
    }
    let data = format!(
        "[character]\nkind = \"ui\"\nbox = [{}, {}, {}, {}]\n\n[parts]\n{name} = {{}}\n",
        r.x0,
        r.y0,
        r.width(),
        r.height()
    );
    let (before, rest) = drawing.split_at(all.start);
    let (inside, after) = rest.split_at(all.len());
    Ok((
        data,
        format!("{before}<g id=\"{name}\">{inside}</g>{after}"),
    ))
}

/// What a person says about a piece that they share, and what stands in the drawing of every copy.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credit {
    pub name: String,
    pub by: String,
    #[serde(default)]
    pub link: Option<String>,
    pub licence: String,
    /// In the gallery, for one that is there.
    #[serde(default)]
    pub id: Option<String>,
    /// The piece that this one was made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_from: Option<Box<Credit>>,
}

pub const BY: &str = "CC-BY-4.0";
pub const ZERO: &str = "CC0-1.0";
/// Of our own things only.
pub const OURS: &str = "MIT OR Apache-2.0";

const LICENCES: [(&str, &str); 3] = [
    (BY, "https://creativecommons.org/licenses/by/4.0/"),
    (ZERO, "https://creativecommons.org/publicdomain/zero/1.0/"),
    (
        OURS,
        "https://github.com/mangerik/bonekit/blob/main/LICENSE-MIT",
    ),
];
const GALLERY: &str = "https://bonekit.com/gallery/";

/// Whether these can stand as one line on a page, in a mail and in the editor, and be what they look like: nothing that
/// cannot be seen, and nothing that turns the direction of what follows.
pub fn is_plain(words: &str, most: usize) -> bool {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{180e}'
                | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
    };
    words.chars().count() <= most && words.trim() == words && !words.chars().any(odd)
}

/// An address of a page, as it is: it is never put right, only taken or not.
pub fn is_link(link: &str) -> bool {
    let rest = ["https://", "http://"]
        .iter()
        .find_map(|s| link.strip_prefix(s));
    let Some(rest) = rest.filter(|_| is_plain(link, LINK)) else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let (host, port) = host.split_once(':').unwrap_or((host, "443"));
    let part = |p: &str| {
        !p.is_empty() && !p.starts_with('-') && p.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    let odd = |c: char| c.is_whitespace() || "\"'<>\\^`{|}".contains(c);
    let port = !port.is_empty() && port.len() <= 5 && port.bytes().all(|b| b.is_ascii_digit());
    port && host.contains('.') && host.split('.').all(part) && !rest.chars().any(odd)
}

/// Whether somebody calls themselves by our name.
pub fn is_our_name(by: &str) -> bool {
    let letters = by.chars().filter(|c| c.is_alphanumeric());
    let letters: String = letters.flat_map(char::to_lowercase).collect();
    letters.contains("bonekit") || letters.contains("mangerik")
}

/// A sentence about a piece.
pub fn is_about(words: &str) -> bool {
    is_plain(words, ABOUT)
}

impl Credit {
    /// The field that cannot stand so, if there is one. `by` is not looked at for our own name: only the server knows
    /// what is ours.
    pub fn wrong(&self) -> Option<&'static str> {
        let word = |w: &str| !w.is_empty() && is_plain(w, NAME);
        let id = |id: &str| {
            let fine = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
            (4..=40).contains(&id.len()) && id.bytes().all(fine)
        };
        let from = self.made_from.as_ref();
        let checks = [
            ("name", word(&self.name)),
            ("by", word(&self.by)),
            ("link", self.link.as_deref().is_none_or(is_link)),
            ("licence", LICENCES.iter().any(|l| l.0 == self.licence)),
            // Whoever has to name a maker cannot let others go without it.
            (
                "licence",
                self.licence != ZERO || from.is_none_or(|f| f.licence == ZERO),
            ),
            ("id", self.id.as_deref().is_none_or(id)),
            (
                "made_from",
                from.is_none_or(|f| f.made_from.is_none() && f.wrong().is_none()),
            ),
        ];
        checks.iter().find(|c| !c.1).map(|c| c.0)
    }

    /// For the name of a file.
    pub fn slug(&self) -> String {
        let mut out = String::new();
        for c in self.name.chars() {
            match c.to_ascii_lowercase() {
                c if c.is_ascii_lowercase() || c.is_ascii_digit() => out.push(c),
                _ if out.is_empty() || out.ends_with('-') => {}
                _ => out.push('-'),
            }
        }
        out.truncate(40);
        let out = out.trim_end_matches('-');
        if out.is_empty() { "piece" } else { out }.into()
    }

    /// Puts it into a drawing that has come through the gate, which has no other.
    pub fn write(&self, drawing: &str) -> String {
        let Ok(doc) = svg::parse(drawing) else {
            return drawing.into();
        };
        let root = doc.root_element().range();
        let Some(end) = end_of_tag(&drawing[root.clone()]) else {
            return drawing.into();
        };
        let at = root.start + end;
        format!("{}{}{}", &drawing[..at], self.metadata(), &drawing[at..])
    }

    fn metadata(&self) -> String {
        let mut work = format!(
            "<cc:Work rdf:about=\"\"><dc:title>{}</dc:title><cc:attributionName>{}</cc:attributionName>",
            escaped(&self.name),
            escaped(&self.by)
        );
        let mut link = |name: &str, to: &str| {
            work += &format!("<{name} rdf:resource=\"{}\"/>", escaped(to));
        };
        if let Some(to) = &self.link {
            link("cc:attributionURL", to);
        }
        if let Some((_, to)) = LICENCES.iter().find(|l| l.0 == self.licence) {
            link("cc:license", to);
        }
        if let Some(id) = &self.id {
            link("dc:source", &format!("{GALLERY}{id}/"));
        }
        if let Some(from) = &self.made_from {
            let inner = from.metadata();
            let inner = inner
                .split_once("<cc:Work")
                .and_then(|(_, r)| r.split_once("</cc:Work>"));
            let inner = inner.map_or("", |(inner, _)| inner);
            work += &format!("<dc:relation><cc:Work{inner}</cc:Work></dc:relation>");
        }
        format!(
            "<metadata><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" xmlns:cc=\"http://creativecommons.org/ns#\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">{work}</cc:Work></rdf:RDF></metadata>"
        )
    }

    /// What stands in a drawing, if it is one that can be believed.
    pub fn read(drawing: &str) -> Option<Credit> {
        // Most drawings have none, and this one is not parsed for nothing.
        if !drawing.contains("attributionName") || tags(drawing).is_err() {
            return None;
        }
        let doc = svg::parse(drawing).ok()?;
        let is = |n: &Node, name: &str| n.tag_name().name() == name;
        let notes = doc.root_element().children().filter(|n| is(n, "metadata"));
        let mut works = notes
            .flat_map(|n| n.descendants())
            .filter(|n| is(n, "Work"));
        let found = Credit::of(works.next()?, true)?;
        found.wrong().is_none().then_some(found)
    }

    fn of(work: Node, more: bool) -> Option<Credit> {
        let get = |name: &str| work.children().find(|n| n.tag_name().name() == name);
        let word = |name: &str| get(name).and_then(|n| n.text()).map(str::to_string);
        let link = |name: &str| {
            let all = get(name).into_iter().flat_map(|n| n.attributes());
            let mut one = all.filter(|a| a.name() == "resource").map(|a| a.value());
            one.next_back().map(str::to_string)
        };
        let licence = link("license")?;
        let id = link("source").and_then(|s| {
            let id = s.strip_prefix(GALLERY)?;
            Some(id.trim_end_matches('/').to_string())
        });
        let from = get("relation").filter(|_| more);
        let from = from.and_then(|n| n.children().find(Node::is_element));
        Some(Credit {
            name: word("title")?,
            by: word("attributionName")?,
            link: link("attributionURL"),
            licence: LICENCES.iter().find(|l| l.1 == licence)?.0.into(),
            id,
            made_from: from.and_then(|n| Credit::of(n, false)).map(Box::new),
        })
    }
}

/// Behind the `>` of the element that begins here.
fn end_of_tag(text: &str) -> Option<usize> {
    let mut quote = None;
    for (i, b) in text.bytes().enumerate() {
        match (quote, b) {
            (Some(q), b) if q == b => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(b),
            (None, b'>') => return (text.as_bytes()[i - 1] != b'/').then_some(i + 1),
            (None, _) => {}
        }
    }
    None
}

fn escaped(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
#[path = "gate/tests.rs"]
mod tests;
