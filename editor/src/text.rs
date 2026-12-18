//! Changes single values in the text of character.toml, the way a careful person would: everything else stays as it is.

use std::ops::Range;

use toml::de::{DeTable, DeValue};
use toml::{Spanned, de};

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
}

impl<'o> Entry<'o> {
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
