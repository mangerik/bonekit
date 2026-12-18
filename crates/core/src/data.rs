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
        .replace("invalid type: ", "found ")
        .replace("invalid length ", "found a list of length ")
        .replace("an array of length", "a list of length")
        .replace("a sequence", "a list")
        .replace("sequence", "a list")
        .replace("floating point", "number")
        .replace("f64", "a number")
}
