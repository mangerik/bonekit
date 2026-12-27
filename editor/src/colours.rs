//! The named colours of a drawing. They stand once at its top, in <style>, as `.off { fill: #858A94 }`, and only those are
//! found here: a colour that stands at a shape belongs to that shape.

use std::ops::Range;

/// One colour in the text: the name and what it paints, which stay when the colour changes, and where it stands.
struct Found {
    key: String,
    place: Range<usize>,
}

/// Colours that look the same are one: what somebody sees as the green of a switch may have two names.
#[derive(Clone, Debug, PartialEq)]
pub struct Colour {
    pub rgb: [u8; 3],
    /// Such as `off fill`.
    pub keys: Vec<String>,
}

impl Colour {
    /// Its names, each once, as a person reads them.
    pub fn name(&self) -> String {
        let mut names: Vec<_> = self
            .keys
            .iter()
            .filter_map(|k| k.split(' ').next())
            .collect();
        names.dedup();
        names.join(", ")
    }
}

pub fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// `#rgb` or `#rrggbb`, also without the sign.
pub fn read(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().trim_start_matches('#');
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let number = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        3 => Some([8, 4, 0].map(|by| (number >> by & 15) as u8 * 17)),
        6 => Some([16, 8, 0].map(|by| (number >> by) as u8)),
        _ => None,
    }
}

fn find(drawing: &str) -> Vec<Found> {
    let mut found = vec![];
    let Some(start) = drawing.find("<style") else {
        return found;
    };
    let end = drawing[start..].find("</style>").map(|n| start + n);
    let Some((start, end)) = drawing[start..].find('>').map(|n| start + n + 1).zip(end) else {
        return found;
    };
    let mut at = start;
    while let Some(open) = drawing[at..end.max(at)].find('{').map(|n| at + n) {
        let Some(close) = drawing[open..end].find('}').map(|n| open + n) else {
            break;
        };
        let name = drawing[at..open].trim();
        // Only a plain name. A rule for several of them is left to who has written it.
        let plain = |c: char| c.is_alphanumeric() || "_-".contains(c);
        let name = name
            .strip_prefix('.')
            .filter(|n| !n.is_empty() && n.chars().all(plain));
        let mut from = open + 1;
        for part in drawing[open + 1..close].split(';') {
            if let Some((name, (what, value))) = name.zip(part.split_once(':'))
                && ["fill", "stroke"].contains(&what.trim())
                && value.trim().starts_with('#')
                && read(value).is_some()
            {
                let begin = from + what.len() + 1 + value.len() - value.trim_start().len();
                found.push(Found {
                    key: format!("{name} {}", what.trim()),
                    place: begin..begin + value.trim().len(),
                });
            }
            from += part.len() + 1;
        }
        at = close + 1;
    }
    found
}

/// Every colour of the drawing once, in the order of the file.
pub fn all(drawing: &str) -> Vec<Colour> {
    let mut out: Vec<Colour> = vec![];
    for found in find(drawing) {
        let rgb = read(&drawing[found.place]).expect("only such are found");
        match out.iter_mut().find(|c| c.rgb == rgb) {
            Some(same) => same.keys.push(found.key),
            None => out.push(Colour {
                rgb,
                keys: vec![found.key],
            }),
        }
    }
    out
}

/// Names with the text of their colours, as `set` takes and gives them.
pub type Values = Vec<(String, String)>;

/// Writes these colours, and gives those that stood there. The rest of the file stays as it is.
pub fn set(drawing: &str, values: &[(String, String)]) -> (String, Values) {
    let mut text = drawing.to_string();
    let mut before = vec![];
    for found in find(drawing).into_iter().rev() {
        if let Some((_, value)) = values.iter().find(|(key, _)| *key == found.key) {
            before.push((found.key, drawing[found.place.clone()].to_string()));
            text.replace_range(found.place, value);
        }
    }
    (text, before)
}

/// The colours of `now` that are others in `before`.
pub fn between(before: &str, now: &str) -> Values {
    let of = |text: &str| -> Values {
        let value = |f: Found| (f.key, text[f.place].to_string());
        find(text).into_iter().map(value).collect()
    };
    let old = of(before);
    let mut new = of(now);
    new.retain(|(key, value)| old.iter().any(|(k, v)| k == key && v != value));
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_and_changes_only_the_colours_at_the_top() {
        let text = "<svg><!-- a -->\n<style>\n.off { fill: #858A94 } .on{fill:#0b9;stroke : #00BB99} .a .b { fill: #111111 } .c { fill: red; stroke-width: 3 }\n</style><path fill=\"#858A94\"/></svg>";
        let colours = all(text);
        assert_eq!(colours.len(), 2);
        assert_eq!(
            (colours[0].name(), colours[0].rgb),
            ("off".into(), [0x85, 0x8A, 0x94])
        );
        assert_eq!(
            (colours[1].name(), colours[1].rgb),
            ("on".into(), [0, 0xBB, 0x99])
        );
        let values: Values = colours[1]
            .keys
            .iter()
            .map(|k| (k.clone(), hex([1, 2, 255])))
            .collect();
        let (new, before) = set(text, &values);
        let wanted = text
            .replace("#0b9", "#0102FF")
            .replace("#00BB99", "#0102FF");
        assert_eq!(new, wanted);
        assert_eq!(between(text, &new), values);
        assert_eq!(set(&new, &before).0, text);
        for text in [
            "",
            "<style>",
            "<style>.a { fill: #12",
            "</style><style>.a{",
            "<svg/>",
        ] {
            assert!(all(text).is_empty(), "{text}");
        }
        assert_eq!([read("#12"), read("é12"), read("+12345")], [None; 3]);
    }

    #[test]
    fn every_component_has_its_colours_there() {
        for one in bonekit_core::FINISHED {
            let [(_, drawing), _] = one.files;
            assert!(!all(drawing).is_empty(), "{}", one.name);
        }
    }
}
