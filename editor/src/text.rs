//! Changes single values in the text of character.toml, the way a careful person would: everything else stays as it is.

use std::ops::Range;

use toml::de::{DeTable, DeValue};
use toml::{Spanned, de};

/// The sections that are no clips.
pub const SETUP: [&str; 14] = [
    "character",
    "bones",
    "legs",
    "chains",
    "parts",
    "face",
    "eyes",
    "face_parts",
    "effects",
    "rest",
    "facing_left",
    "follow",
    "on",
    "value",
];

/// The sections that hold one table for each name: own clips, and states that last.
pub const NAMED: [&str; 2] = ["clip", "state"];

/// The file as its parts, each with its place in the text.
pub struct Outline<'t>(Spanned<DeTable<'t>>);

/// A value and where it stands.
#[derive(Clone, Copy)]
pub struct Entry<'o>(&'o Spanned<DeValue<'o>>);

impl<'t> Outline<'t> {
    pub fn read(text: &'t str) -> Result<Outline<'t>, de::Error> {
        DeTable::parse(text).map(Outline)
    }

    /// The names and values of a section, in the order of the file.
    pub fn section(&self, name: &str) -> Vec<(String, Entry<'_>)> {
        let section = self.0.get_ref().get(name);
        section.map(|v| Entry(v).entries()).unwrap_or_default()
    }

    /// The table of a clip: "attack", "clip.wave" for an own one, or "state.on" for a state.
    fn table(&self, clip: &str) -> Option<Entry<'_>> {
        let top = self.0.get_ref();
        match clip.split_once('.') {
            Some((kind, own)) if NAMED.contains(&kind) => Entry(top.get(kind)?).get(own),
            _ => top.get(clip).map(Entry),
        }
    }

    pub fn clip(&self, name: &str) -> Vec<(String, Entry<'_>)> {
        self.table(name).map(Entry::entries).unwrap_or_default()
    }

    /// The sections of all clips and states: "attack", "clip.wave" for an own one, "state.on".
    pub fn clips(&self) -> Vec<String> {
        let mut out = vec![];
        for (name, value) in self.0.get_ref() {
            let name: &str = name.get_ref();
            match name {
                _ if NAMED.contains(&name) => {
                    let own = Entry(value).entries().into_iter();
                    out.extend(own.map(|(own, _)| format!("{name}.{own}")));
                }
                _ if SETUP.contains(&name) => {}
                _ => out.push(name.into()),
            }
        }
        out
    }

    /// Where the section of a clip begins.
    pub fn clip_place(&self, name: &str) -> Option<Range<usize>> {
        self.table(name).map(Entry::span)
    }

    /// The entries of a clip with the places of their names.
    pub fn clip_with_names(&self, name: &str) -> Vec<(String, Range<usize>, Entry<'_>)> {
        let table = self.table(name).and_then(|e| e.0.get_ref().as_table());
        let pairs = table.into_iter().flat_map(|t| t.iter());
        let named = pairs.map(|(k, v)| (k.get_ref().to_string(), k.span(), Entry(v)));
        named.collect()
    }

    /// Every place where this names a bone or a part, and never where it is the name of a clip, a word of the format or
    /// part of a remark.
    pub fn uses(&self, name: &str) -> Vec<Range<usize>> {
        fn values(entry: Entry, name: &str, out: &mut Vec<Range<usize>>) {
            if entry.word() == Some(name) {
                out.push(entry.span());
            }
            for one in entry.items() {
                values(one, name, out);
            }
            for (_, one) in entry.entries() {
                values(one, name, out);
            }
        }
        let is_it = |key: &str| {
            key.strip_prefix(name)
                .is_some_and(|r| r.is_empty() || r.starts_with('.'))
        };
        let mut out = vec![];
        for (section, all) in self.0.get_ref() {
            let section: &str = section.get_ref();
            if section == "character" {
                continue;
            }
            let all = Entry(all);
            let tables = match NAMED.contains(&section) {
                true => all.entries().into_iter().map(|e| e.1).collect(),
                false => vec![all],
            };
            let is_clip = NAMED.contains(&section) || !SETUP.contains(&section);
            for table in tables {
                for (key, value) in table.0.get_ref().as_table().into_iter().flatten() {
                    let value = Entry(value);
                    // "length" of a clip is a number, and a bone in it has moments.
                    let is_word = is_clip && !value.is_table() && value.items().is_empty();
                    if is_it(key.get_ref()) && !is_word {
                        out.push(key.span());
                    }
                    if !is_clip {
                        values(value, name, &mut out);
                    }
                }
            }
        }
        out
    }

    /// Where the last line of the last clip or state ends, or `otherwise` in a file without clips.
    pub fn end_of_clips(&self, otherwise: usize) -> usize {
        let mut ends = vec![];
        for (name, value) in self.0.get_ref() {
            let name: &str = name.get_ref();
            let tables = match name {
                _ if NAMED.contains(&name) => {
                    Entry(value).entries().into_iter().map(|e| e.1).collect()
                }
                _ if SETUP.contains(&name) => vec![],
                _ => vec![Entry(value)],
            };
            for table in tables {
                let last = table.entries().last().map(|e| e.1.span().end);
                ends.push(last.unwrap_or(table.span().end));
            }
        }
        ends.into_iter().max().unwrap_or(otherwise)
    }
}

impl<'o> Entry<'o> {
    pub fn is_table(self) -> bool {
        self.0.get_ref().as_table().is_some()
    }

    pub fn entries(self) -> Vec<(String, Entry<'o>)> {
        let table = self.0.get_ref().as_table();
        let pairs = table.into_iter().flat_map(|t| t.iter());
        pairs
            .map(|(k, v)| (k.get_ref().to_string(), Entry(v)))
            .collect()
    }

    pub fn get(self, name: &str) -> Option<Entry<'o>> {
        Some(Entry(self.0.get_ref().as_table()?.get(name)?))
    }

    pub fn items(self) -> Vec<Entry<'o>> {
        let list = self.0.get_ref().as_array();
        list.map(|l| l.iter().map(Entry).collect())
            .unwrap_or_default()
    }

    pub fn number(self) -> Option<f64> {
        match self.0.get_ref() {
            DeValue::Integer(n) => n.as_str().parse().ok(),
            DeValue::Float(n) => n.as_str().parse().ok(),
            _ => None,
        }
    }

    pub fn word(self) -> Option<&'o str> {
        self.0.get_ref().as_str()
    }

    pub fn words(self) -> Vec<&'o str> {
        self.items().into_iter().filter_map(Entry::word).collect()
    }

    pub fn span(self) -> Range<usize> {
        self.0.span()
    }
}

/// A number the way the one before it was written: 44.0 stays a number with a point, 526 a whole one.
pub fn number(value: f64, like: &str) -> String {
    let value = (value * 1000.0).round() / 1000.0;
    // Not "-0".
    let value = if value == 0.0 { 0.0 } else { value };
    match like.contains('.') && value.fract() == 0.0 {
        true => format!("{value:.1}"),
        false => format!("{value}"),
    }
}

/// Puts new numbers in the place of old ones.
pub fn put(text: &str, changes: &[(Range<usize>, f64)]) -> String {
    let mut changes: Vec<_> = changes.iter().collect();
    // From the end, so that the places before stay right.
    changes.sort_by_key(|c| std::cmp::Reverse(c.0.start));
    let mut out = text.to_string();
    for (place, value) in changes {
        let new = number(*value, &text[place.clone()]);
        out.replace_range(place.clone(), &new);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_like_the_one_before() {
        let cases = [
            (12.0, "526", "12"),
            (12.0, "44.0", "12.0"),
            (12.5, "526", "12.5"),
            (-0.0001, "3", "0"),
            (-7.25, "-1.0", "-7.25"),
        ];
        for (value, like, wanted) in cases {
            assert_eq!(number(value, like), wanted);
        }
    }

    #[test]
    fn only_the_numbers_change() {
        let text = "# é\r\n[bones]   # all\r\nhips = [\"root\",  [ 424 , 526.0 ] ] # a pin\r\n";
        let outline = Outline::read(text).unwrap();
        let point = outline.section("bones")[0].1.items()[1].items();
        let changes = [(point[0].span(), 7.0), (point[1].span(), 8.0)];
        let new = put(text, &changes);
        assert_eq!(
            new,
            "# é\r\n[bones]   # all\r\nhips = [\"root\",  [ 7 , 8.0 ] ] # a pin\r\n"
        );
    }
}
