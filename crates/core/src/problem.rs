use std::fmt;

/// Something wrong in the files of a character, with the place to fix it.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub file: String,
    /// Counted from 1. None when the whole file is meant.
    pub line: Option<usize>,
    pub text: String,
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

impl<'a> Source<'a> {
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

/// Collects problems, so one run reports them all.
#[derive(Default)]
pub struct Log(pub Vec<Problem>);

impl Log {
    pub fn add(&mut self, at: At, text: impl Into<String>) {
        let line = at.byte.map(|b| {
            let before = &at.source.text.as_bytes()[..b.min(at.source.text.len())];
            before.iter().filter(|c| **c == b'\n').count() + 1
        });
        let problem = Problem {
            file: at.source.name.to_string(),
            line,
            text: text.into(),
        };
        // A picture used by two parts is read twice, and is wrong only once.
        if !self.0.contains(&problem) {
            self.0.push(problem);
        }
    }
}
