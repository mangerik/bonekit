//! Reads the TOML of a character or a body preset, and remembers where everything was written.

use serde::de::{DeserializeOwned, IntoDeserializer};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::problem::{At, Log, Source};

/// Names and their values in the order of the file.
pub type Section<T> = Vec<(String, T)>;

#[derive(Clone)]
pub struct Entry<'a> {
    value: Spanned<DeValue<'a>>,
    pub at: At<'a>,
}

impl<'a> Entry<'a> {
    fn new(value: &Spanned<DeValue<'a>>, source: Source<'a>) -> Self {
        Entry {
            at: source.at(value.span().start),
            value: value.clone(),
        }
    }

    /// As it is written, with every distance in it resized.
    pub fn written(&self, scale: f64) -> String {
        let whole = self.value.span();
        let mut out = self.at.source.text[whole.clone()].to_string();
        if scale == 1.0 {
            return out;
        }
        let mut places = vec![];
        self.distances(&mut places);
        for (place, value) in places.into_iter().rev() {
            let new = format!("{}", (value * scale * 10.0).round() / 10.0);
            out.replace_range(place.start - whole.start..place.end - whole.start, &new);
        }
        out
    }

    /// As it would have to be written to fit into `length` seconds: keys whose seconds are drawn together, or a pair such
    /// as `active`. `usual` is the length it was made for.
    pub fn written_within(&self, scale: f64, usual: f64, length: f64) -> String {
        let whole = self.value.span();
        let mut places: Vec<(std::ops::Range<usize>, f64)> = vec![];
        self.distances(&mut places);
        // Of a pair of seconds nothing is a distance.
        let keys: Vec<Entry> = self.list().unwrap_or_default();
        let pair = keys.iter().all(|k| k.list().is_none());
        let mut out: Vec<(std::ops::Range<usize>, String)> = vec![];
        if !pair {
            let resized = |(place, value): (_, f64)| {
                (place, format!("{}", (value * scale * 10.0).round() / 10.0))
            };
            out.extend(places.into_iter().filter(|_| scale != 1.0).map(resized));
        }
        let seconds = keys.iter().flat_map(|key| match key.list() {
            Some(parts) => parts[0].list().unwrap_or_else(|| vec![parts[0].clone()]),
            None => vec![key.clone()],
        });
        for second in seconds {
            if let Some(t) = read::<f64>(&second) {
                let t = (t * length / usual * 100.0).floor() / 100.0;
                out.push((second.value.span(), format!("{t}")));
            }
        }
        out.sort_by_key(|(place, _)| std::cmp::Reverse(place.start));
        let mut text = self.at.source.text[whole.clone()].to_string();
        for (place, new) in out {
            text.replace_range(place.start - whole.start..place.end - whole.start, &new);
        }
        text
    }

    /// Where the values of a fixed pose, of keys or of waves stand, but not their seconds, easing and counts.
    fn distances(&self, out: &mut Vec<(std::ops::Range<usize>, f64)>) {
        let mut take = |e: &Entry| {
            let items = e.list().unwrap_or_else(|| vec![e.clone()]);
            let numbers = items
                .iter()
                .filter_map(|n| Some((n.value.span(), read(n)?)));
            out.extend(numbers);
        };
        if let Some(table) = self.table() {
            for (kind, value) in table {
                let items = value.list().unwrap_or_default();
                match items.iter().filter_map(Entry::list).next() {
                    Some(_) => items
                        .iter()
                        .filter_map(Entry::list)
                        .for_each(|w| take(&w[0])),
                    None if kind == "base" => take(&value),
                    None => {}
                }
            }
        } else if let Some(keys) = self.list().filter(|l| l[0].list().is_some()) {
            let keys = keys.iter().filter_map(Entry::list);
            keys.filter(|k| k.len() > 1).for_each(|k| take(&k[1]));
        } else {
            take(self);
        }
    }

    /// What the list holds, if it is a list with something in it.
    pub fn list(&self) -> Option<Vec<Entry<'a>>> {
        let list = self.value.get_ref().as_array()?;
        let items: Vec<_> = list.iter().map(|v| Self::new(v, self.at.source)).collect();
        (!items.is_empty()).then_some(items)
    }

    pub fn table(&self) -> Option<Section<Entry<'a>>> {
        Some(section(self.value.get_ref().as_table()?, self.at.source))
    }
}

pub fn section<'a>(table: &DeTable<'a>, source: Source<'a>) -> Section<Entry<'a>> {
    let entry = |(k, v): (&Spanned<_>, &_)| {
        let k: &std::borrow::Cow<str> = k.get_ref();
        (k.to_string(), Entry::new(v, source))
    };
    table.iter().map(entry).collect()
}

/// The value as a `T`, or None when it is something else.
pub fn read<T: DeserializeOwned>(entry: &Entry) -> Option<T> {
    T::deserialize(entry.value.clone().into_deserializer()).ok()
}

/// Like `read`, but says in the log what is wrong.
pub fn check<T: DeserializeOwned>(entry: &Entry, what: &str, log: &mut Log) -> Option<T> {
    match T::deserialize(entry.value.clone().into_deserializer()) {
        Ok(value) => Some(value),
        Err(e) => {
            let at = e.span().map_or(entry.at, |s| entry.at.source.at(s.start));
            log.add(at, format!("{what}: {}", plainer(e.message())));
            None
        }
    }
}

/// Like `check`, for a section whose entries are already split up. `at` is used when something is missing.
pub fn check_section<T: DeserializeOwned>(
    entries: &Section<Entry>,
    at: At,
    what: &str,
    log: &mut Log,
) -> Option<T> {
    let pairs = entries
        .iter()
        .map(|(k, e)| (k.as_str(), e.value.clone().into_deserializer()));
    let map = serde::de::value::MapDeserializer::<_, toml::de::Error>::new(pairs);
    match T::deserialize(map) {
        Ok(value) => Some(value),
        Err(e) => {
            let at = e.span().map_or(at, |s| at.source.at(s.start));
            log.add(at, format!("{what}: {}", plainer(e.message())));
            None
        }
    }
}

/// serde speaks Rust; a few words make it readable for anyone.
fn plainer(message: &str) -> String {
    message
        .trim()
        .replace('`', "\"")
        .replace("unknown field", "unknown setting")
        .replace("missing field", "missing")
        .replace("unknown variant", "there is no")
        .replace("invalid type: ", "found ")
        .replace("invalid length ", "found a list of length ")
        .replace("an array of length", "a list of length")
        .replace("a sequence", "a list")
        .replace("sequence", "a list")
        .replace("floating point", "number")
        .replace("f64", "a number")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Leg {
        bones: [String; 2],
        ball: [f64; 2],
        #[serde(default)]
        lift: f64,
    }

    /// Reads `[a]` as a section, its entry `leg` as a leg, and gives the problems as they are shown to the user.
    fn read_leg(text: &str) -> (Option<Leg>, String) {
        let source = Source {
            name: "a.toml",
            text,
        };
        let table = DeTable::parse(text).unwrap();
        let sections = section(table.get_ref(), source);
        let entries = sections[0].1.table().unwrap();
        let mut log = Log::default();
        let leg = check(&entries[0].1, "[a] leg", &mut log);
        let shown: Vec<String> = log.0.iter().map(ToString::to_string).collect();
        (leg, shown.join("\n"))
    }

    #[test]
    fn reads_whole_numbers_as_numbers() {
        let (leg, shown) = read_leg("[a]\nleg = { bones = ['x', 'y'], ball = [1, -2.5] }");
        assert_eq!(shown, "");
        assert_eq!(leg.unwrap().ball, [1.0, -2.5]);
    }

    #[test]
    fn a_mistake_is_shown_at_its_own_line_in_plain_words() {
        let cases = [
            (
                "# é, two bytes\r\n[a]\r\nleg = { bones = ['x', 'y'],\r\n  ball = [1, 'two'] }",
                "a.toml:4: [a] leg: found string \"two\", expected a number",
            ),
            (
                "[a]\nleg = { bones = ['x', 'y'], ball = [1, 2],\n  lft = 3 }",
                "a.toml:3: [a] leg: unknown setting \"lft\", expected one of \"bones\", \"ball\", \"lift\"",
            ),
            (
                "[a]\nleg = { bones = ['x', 'y'] }",
                "a.toml:2: [a] leg: missing \"ball\"",
            ),
            (
                "[a]\nleg = { bones = ['x'], ball = [1, 2] }",
                "a.toml:2: [a] leg: found a list of length 1, expected a list of length 2",
            ),
        ];
        for (text, wanted) in cases {
            assert_eq!(read_leg(text), (None, wanted.to_string()));
        }
    }

    #[test]
    fn sections_keep_the_order_of_the_file() {
        // The order of [parts] is the order in which they are drawn.
        let text = "[parts]\nzebra = 1\napel = 2\nmangga = 3";
        let table = DeTable::parse(text).unwrap();
        let source = Source {
            name: "a.toml",
            text,
        };
        let parts = section(table.get_ref(), source)[0].1.table().unwrap();
        let names: Vec<&str> = parts.iter().map(|p| &p.0[..]).collect();
        assert_eq!(names, ["zebra", "apel", "mangga"]);
    }
}
