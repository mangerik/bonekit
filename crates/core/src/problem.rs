use std::fmt;

/// Something wrong in the files of a character, or worth a look, with the place to fix it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Problem {
    pub file: String,
    /// Counted from 1. None when the whole file is meant.
    pub line: Option<usize>,
    pub text: String,
    /// For programs, with every hint. A mistake has none.
    #[serde(flatten)]
    pub about: Option<About>,
}

/// What a hint is about, so that no program has to read it out of the text.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct About {
    /// The kind of hint. docs/guide.md lists them all, and one that stands there keeps its name.
    pub code: &'static str,
    pub clip: Option<String>,
    /// The parts it speaks of, from back to front.
    pub part: Vec<String>,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}:{line}: {}", self.file, self.text),
            None => write!(f, "{}: {}", self.file, self.text),
        }
    }
}

/// One of the files being read.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub name: &'a str,
    pub text: &'a str,
}

/// A place in one of the files.
#[derive(Clone, Copy)]
pub struct At<'a> {
    pub source: Source<'a>,
    pub byte: Option<usize>,
}

/// Ends the name of a source that is part of the program.
pub const BUILT_IN: &str = " (built in)";

impl<'a> Source<'a> {
    pub fn is_built_in(self) -> bool {
        self.name.ends_with(BUILT_IN)
    }

    pub fn at(self, byte: usize) -> At<'a> {
        At {
            source: self,
            byte: Some(byte),
        }
    }

    pub fn whole(self) -> At<'a> {
        At {
            source: self,
            byte: None,
        }
    }
}

impl At<'_> {
    /// Counted from 1.
    pub fn line(&self) -> Option<usize> {
        let text = self.source.text.as_bytes();
        let before = &text[..self.byte?.min(text.len())];
        Some(before.iter().filter(|c| **c == b'\n').count() + 1)
    }
}

/// Collects problems, so one run reports them all.
#[derive(Default)]
pub struct Log(pub Vec<Problem>);

impl Log {
    pub fn add(&mut self, at: At, text: impl Into<String>) {
        self.push(Problem {
            file: at.source.name.to_string(),
            line: at.line(),
            text: text.into(),
            about: None,
        });
    }

    /// Something that looks like an oversight in the drawing of these parts.
    pub fn hint(&mut self, at: At, code: &'static str, parts: &[&str], text: String) {
        self.push(Problem {
            file: at.source.name.to_string(),
            line: at.line(),
            text,
            about: Some(About {
                code,
                clip: None,
                part: parts.iter().map(|p| p.to_string()).collect(),
            }),
        });
    }

    pub fn push(&mut self, mut problem: Problem) {
        problem.text = short_names(&problem.text);
        // A picture used by two parts is read twice, and is wrong only once.
        if !self.0.contains(&problem) {
            self.0.push(problem);
        }
    }
}

/// Names come from the files. A long one would hide what is wrong, and whoever reads this may take it for more than a name.
fn short_names(text: &str) -> String {
    const MOST: usize = 80;
    let pieces = text.split('"').enumerate().map(|(i, piece)| {
        let plain = piece.chars().map(|c| if c.is_control() { ' ' } else { c });
        match i % 2 == 1 && piece.chars().count() > MOST {
            true => plain.take(MOST).chain(['…']).collect::<String>(),
            false => plain.collect(),
        }
    });
    pieces.collect::<Vec<_>>().join("\"")
}

/// What may have been meant by a name that is not there: `; there is "head"`, or nothing.
pub fn nearest<'n>(name: &str, known: impl IntoIterator<Item = &'n str>) -> String {
    let most = ((name.chars().count() + 1) / 3).clamp(1, 3);
    let mut near: Vec<(usize, &str)> = known
        .into_iter()
        .filter(|k| !k.is_empty())
        .map(|k| match name.len() > 2 && k.starts_with(name) {
            true => (1, k),
            false => (steps(name, k), k),
        })
        .filter(|(steps, _)| *steps <= most)
        .collect();
    near.sort_unstable();
    near.dedup();
    let names: Vec<String> = near
        .iter()
        .take(3)
        .map(|n| format!("\"{}\"", n.1))
        .collect();
    match names.is_empty() {
        true => String::new(),
        false => format!("; there is {}", names.join(", ")),
    }
}

/// How many letters have to be added, left out or changed to make one name of the other.
fn steps(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let changed = corner + usize::from(x != *y);
            corner = row[j + 1];
            row[j + 1] = changed.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_name_is_answered_with_those_that_are_near() {
        let known = ["head", "hips", "an_u", "an_l", "scarf_a", "scarf_b"];
        let near = |name| nearest(name, known);
        assert_eq!(near("hed"), "; there is \"head\"");
        assert_eq!(near("scarf"), "; there is \"scarf_a\", \"scarf_b\"");
        assert_eq!(near("an_x"), "; there is \"an_l\", \"an_u\"");
        assert_eq!(near("wing"), "");
    }

    #[test]
    fn long_names_are_cut_and_stay_on_one_line() {
        let text = format!("part \"{}\": draws\nnothing", "x".repeat(200));
        let wanted = format!("part \"{}…\": draws nothing", "x".repeat(80));
        assert_eq!(short_names(&text), wanted);
    }
}
