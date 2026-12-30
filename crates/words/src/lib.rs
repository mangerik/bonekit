//! The form of words for a drawing: which font has which letter, where each stands, and its edge. bonekit-core writes
//! them into the file. See tools/word-fonts.py for where the fonts come from.

use std::sync::OnceLock;

pub use bonekit_core::edit::words::{Again, Align, Letter, Made, SIZES, Words, plain, undrawn};
use bonekit_core::edit::words::{add as add_letters, again as letters_again};
use harfrust::{Buffer, Feature, ShapeOptions, ShaperFont, Tag};
use kurbo::{Affine, BezPath, Point, Vec2};
use skrifa::font::{Font, glyph::outline::SvgSink};
use skrifa::{DrawMemory, GlyphId, ScalerFont};

/// The licences of the fonts, each under the name of its font.
pub const LICENCES: &str = include_str!("../fonts/OFL.txt");
/// From one line to the next, in sizes of the font.
pub const LINE: f64 = 1.2;
/// More than a label ever needs, and still written at once.
pub const MOST: usize = 2000;

/// A font that comes along with Bonekit.
pub struct Face {
    pub name: &'static str,
    /// What it is good for, in a few words.
    pub about: &'static str,
    /// The lightest and the boldest that it has.
    pub weights: [f64; 2],
    bytes: &'static [u8],
    font: OnceLock<Font>,
}

macro_rules! face {
    ($name:literal, $file:literal, $about:literal, $weights:expr) => {
        Face {
            name: $name,
            about: $about,
            weights: $weights,
            bytes: include_bytes!(concat!("../fonts/", $file)),
            font: OnceLock::new(),
        }
    };
}

pub static FACES: [Face; 8] = [
    face!(
        "Inter",
        "Inter.ttf",
        "plain, for pages and apps",
        [100.0, 900.0]
    ),
    face!(
        "Fredoka",
        "Fredoka.ttf",
        "round and friendly",
        [300.0, 700.0]
    ),
    face!(
        "Nunito",
        "Nunito.ttf",
        "soft, for longer words",
        [200.0, 1000.0]
    ),
    face!(
        "Space Grotesk",
        "SpaceGrotesk.ttf",
        "technical",
        [300.0, 700.0]
    ),
    face!(
        "Fraunces",
        "Fraunces.ttf",
        "with serifs, warm",
        [100.0, 900.0]
    ),
    face!("Caveat", "Caveat.ttf", "written by hand", [400.0, 700.0]),
    face!(
        "Bangers",
        "Bangers.ttf",
        "comic, capitals only",
        [400.0, 400.0]
    ),
    face!(
        "JetBrains Mono",
        "JetBrainsMono.ttf",
        "every letter equally wide",
        [100.0, 800.0]
    ),
];

/// The face of this name, however it is written.
pub fn face(name: &str) -> Option<&'static Face> {
    let plain = |s: &str| s.replace([' ', '-', '_'], "").to_lowercase();
    FACES.iter().find(|f| plain(f.name) == plain(name))
}

impl Face {
    fn font(&self) -> &Font {
        let read = || Font::new(self.bytes, 0).expect("the fonts inside are whole");
        self.font.get_or_init(read)
    }

    /// The letters of a text that it does not have, each once.
    pub fn lacks(&self, text: &str) -> Vec<char> {
        let mut out = vec![];
        let map = self.font().charmap();
        for c in text.chars().filter(|c| !c.is_whitespace() && !unseen(*c)) {
            if map.map_unicode(c).is_none() && !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }
}

/// Signs that only say something about those beside them, such as where a word may be parted or that a heart is meant as
/// a picture. No font has to draw them.
fn unseen(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
        | '\u{fe00}'..='\u{fe0f}' | '\u{feff}')
}

/// Words with their form.
pub struct Written {
    /// In the order in which they are seen.
    pub letters: Vec<Letter>,
    /// Where the longest line begins and ends, from the place of the words.
    pub sides: [f64; 2],
    /// Of each line, where the caret stands before each of its signs and behind the last one.
    pub stops: Vec<Vec<f64>>,
}

/// What a person or an agent may have typed, as it can stand in a file: no signs that nobody sees, but for new lines.
pub fn clean(text: &str) -> String {
    let text = text
        .replace("\r\n", "\n")
        .replace(['\r', '\u{2028}', '\u{2029}'], "\n");
    let text = text.replace('\t', " ");
    let seen = |c: &char| *c == '\n' || !(c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}'));
    text.chars().filter(seen).take(MOST).collect()
}

/// The form of words in one of our fonts, or None if it has another one. A letter that the font does not have is left
/// out; `Face::lacks` names it.
pub fn form(words: &Words) -> Option<Written> {
    let face = face(&words.font)?;
    let weight = words.weight.clamp(face.weights[0], face.weights[1]);
    let build = face.font().instance_builder();
    let font = build.variations([("wght", weight as f32)]).build();
    let scale = words.size / f64::from(font.units_per_em());
    let shaper = ShaperFont::new(&font);
    let scaler = ScalerFont::unhinted(font.clone(), None);
    // Two letters in one cannot be set apart.
    let apart = [b"liga", b"clig"].map(|t| Feature::new(Tag::new(t), 0, ..));
    let features = if words.spacing == 0.0 {
        &[][..]
    } else {
        &apart
    };
    let (mut letters, mut sides): (Vec<Letter>, _) = (vec![], [0.0f64; 2]);
    let mut stops = vec![];
    for (n, line) in words.text.split('\n').enumerate() {
        let mut buffer = Buffer::new();
        buffer.push_str(line);
        buffer.guess_segment_properties();
        let options = ShapeOptions::new().features(features);
        if harfrust::shape(&shaper, &mut buffer, options).is_err() {
            continue;
        }
        let mut starts: Vec<usize> = vec![line.len()];
        starts.extend(buffer.glyph_infos().iter().map(|i| i.cluster as usize));
        starts.sort_unstable();
        starts.dedup();
        let (mut x, y) = (0.0, n as f64 * words.size * LINE);
        let from = letters.len();
        let (mut last, mut drawn) = (None, None);
        // Where the signs that a font takes together begin and end.
        let mut spans: Vec<(usize, [f64; 2])> = vec![];
        for (glyph, place) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
            let start = glyph.cluster as usize;
            let end = starts[starts.partition_point(|s| *s <= start)];
            // Signs that nobody sees stand between two letters without more room.
            let seen = !line[start..end].chars().all(unseen);
            if seen && last.replace(start).is_some_and(|l| l != start) {
                x += words.spacing;
            }
            let mut sink = SvgSink::new();
            if let Some(outline) = scaler.outline(GlyphId::new(glyph.glyph_id))
                && glyph.glyph_id != 0
            {
                // One that is broken in the font leaves its place empty.
                let _ = outline.draw(DrawMemory::Scratch, &mut sink);
            }
            let path = BezPath::from_svg(sink.as_ref()).unwrap_or_default();
            let offset = Vec2::new(place.x_offset.into(), (-place.y_offset).into()) * scale;
            let to = Affine::translate(Vec2::new(x, y) + offset)
                * Affine::scale_non_uniform(scale, -scale);
            let next = x + f64::from(place.x_advance) * scale;
            match spans.last_mut().filter(|s| s.0 == start) {
                Some(span) => span.1[1] = next,
                None => spans.push((start, [x, next])),
            }
            x = next;
            if path.elements().is_empty() {
                continue;
            }
            let accent = drawn.replace(start) == Some(start);
            match letters.last_mut() {
                Some(letter) if accent => letter.path.extend(to * path),
                _ => letters.push(Letter {
                    text: line[start..end].into(),
                    path: to * path,
                }),
            }
        }
        let left = match words.align {
            Align::Left => 0.0,
            Align::Center => -x / 2.0,
            Align::Right => -x,
        };
        // Arabic runs the other way.
        let back = spans.len() > 1 && spans[0].0 > spans[spans.len() - 1].0;
        spans.sort_by_key(|s| s.0);
        let mut own = vec![];
        for (k, (start, [a, b])) in spans.iter().enumerate() {
            let end = spans.get(k + 1).map_or(line.len(), |s| s.0);
            let count = line[*start..end].chars().count();
            let [a, b] = if back { [b, a] } else { [a, b] };
            own.extend((0..count).map(|n| left + a + (b - a) * n as f64 / count as f64));
        }
        own.push(left + if back { 0.0 } else { x });
        stops.push(own);
        for letter in &mut letters[from..] {
            letter.path.apply_affine(Affine::translate((left, 0.0)));
        }
        sides = match n {
            0 => [left, left + x],
            _ => [sides[0].min(left), sides[1].max(left + x)],
        };
    }
    Some(Written {
        letters,
        sides,
        stops,
    })
}

fn missing(font: &str) -> String {
    let names: Vec<&str> = FACES.iter().map(|f| f.name).collect();
    format!(
        "there is no font \"{font}\" here. There are {}",
        names.join(", ")
    )
}

/// Puts new words in front of everything in a group of a drawing, at a place in the coordinates of that group: there
/// the first line begins, has its middle or ends.
pub fn add(
    drawing: &str,
    into: usize,
    id: &str,
    fill: &str,
    at: Point,
    words: &Words,
) -> Result<(String, Vec<usize>), String> {
    let new = form(words).ok_or_else(|| missing(&words.font))?;
    add_letters(drawing, into, id, fill, at, words, &new.letters)
}

/// Writes a group of words again, which said `before`. What was lost by it stands beside the new drawing.
pub fn again(drawing: &str, one: usize, before: &Words, words: &Words) -> Result<Again, String> {
    let new = form(words).ok_or_else(|| missing(&words.font))?;
    let old = form(before);
    // Lines that begin elsewhere now stay where they were seen.
    let turned = Words {
        align: words.align,
        ..before.clone()
    };
    let by = match (&old, form(&turned)) {
        (Some(old), Some(turned)) => old.sides[0] - turned.sides[0],
        _ => 0.0,
    };
    let old = old.as_ref().map(|o| &o.letters[..]);
    let by = Vec2::new(by, 0.0);
    letters_again(drawing, one, words, &new.letters, old, by)
}

/// Why a font cannot write this, and which can. None if it can.
pub fn cannot(words: &Words) -> Option<String> {
    let face = face(&words.font)?;
    let lacks = face.lacks(&words.text);
    if lacks.is_empty() {
        return None;
    }
    let some: Vec<String> = lacks.iter().take(6).map(|c| format!("\"{c}\"")).collect();
    let others = FACES.iter().filter(|f| f.lacks(&words.text).is_empty());
    let others: Vec<&str> = others.map(|f| f.name).collect();
    let end = match others.is_empty() {
        true => "None of the fonts of Bonekit has all of these letters".to_string(),
        false => format!("{} can write it", others.join(" or ")),
    };
    Some(format!("{} has no {}. {end}", face.name, some.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Shape;

    fn words(text: &str, font: &str) -> Words {
        Words {
            text: text.into(),
            font: font.into(),
            size: 40.0,
            weight: 700.0,
            spacing: 0.0,
            align: Align::Left,
        }
    }

    const START: &str =
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 760 800\">\n</svg>\n";

    /// Every font with accents, a weight between two others, kerning, room between letters and two lines. A change here
    /// means that words in the drawings of people would come out another way.
    #[test]
    fn the_same_words_give_the_same_bytes_on_every_system() {
        let mut drawing = START.to_string();
        for (n, face) in FACES.iter().enumerate() {
            let all = Words {
                weight: 555.0,
                spacing: if n % 2 == 0 { 0.0 } else { 1.5 },
                align: Align::ALL[n % 3].1,
                ..words(
                    "Click Here, Ayo! \u{c9}t\u{e9} \u{201c}AVATAR\u{201d}\nfi 0123 -> & e\u{301}",
                    face.name,
                )
            };
            assert_eq!(cannot(&all), None);
            let at = Point::new(380.0, 60.0 + 90.0 * n as f64);
            drawing = add(&drawing, 0, face.name, "#17181B", at, &all).unwrap().0;
        }
        let sum = drawing.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        let scene = bonekit_core::Scene::read(&drawing, None).unwrap();
        assert!(scene.elements.iter().all(|e| e.why.is_none()));
        if let Some(file) = std::env::var_os("BONEKIT_WORDS") {
            std::fs::write(file, &drawing).unwrap();
        }
        assert_eq!(
            format!("{} {sum:016x}", drawing.len()),
            "219360 6112067320781f4b"
        );
    }

    #[test]
    fn each_letter_is_one_shape() {
        for face in &FACES {
            let new = form(&words("e\u{301} Buy", face.name)).unwrap();
            let texts: Vec<&str> = new.letters.iter().map(|l| &l.text[..]).collect();
            assert_eq!(texts, ["e\u{301}", "B", "u", "y"], "{}", face.name);
            // On the line, which a hand crosses a little.
            let b = new.letters[1].path.bounding_box();
            assert!(b.y0 < -20.0 && b.y1 < 4.0, "{} {b:?}", face.name);
        }
        // The caret has a place at every sign, also inside of what is one letter.
        let new = form(&words("e\u{301}fi a\n\nb", "Nunito")).unwrap();
        assert_eq!(
            new.stops.iter().map(Vec::len).collect::<Vec<_>>(),
            [7, 1, 2]
        );
        assert!(new.stops[0].is_sorted() && new.stops[0][0] == 0.0);
        // Two lines, the second one lower.
        let two = form(&words("A\nA", "Inter")).unwrap().letters;
        let [a, b] = [0, 1].map(|i| two[i].path.bounding_box());
        assert!((b.y0 - a.y0 - 48.0).abs() < 1e-6 && a.x0 == b.x0);
    }

    #[test]
    fn a_line_begins_ends_or_has_its_middle_at_the_place() {
        for (name, align) in Align::ALL {
            let new = form(&Words {
                align,
                spacing: 3.0,
                ..words("mum\nmumum", "Fredoka")
            });
            let new = new.unwrap();
            let all = new.letters.iter().map(|l| l.path.bounding_box());
            let all = all.reduce(|a, b| a.union(b)).unwrap();
            let at = match align {
                Align::Left => all.x0,
                Align::Center => all.center().x,
                Align::Right => all.x1,
            };
            assert!(at.abs() < 4.0, "{name}: {all:?}");
            assert!(new.sides[0] <= all.x0 && new.sides[1] >= all.x1);
        }
        // Another side is no other place.
        let one = words("mum", "Fredoka");
        let (drawing, all) = add(START, 0, "a", "#000", Point::new(50.0, 50.0), &one).unwrap();
        let seen = |text: &str| {
            let scene = bonekit_core::Scene::read(text, None).unwrap();
            scene.elements[all[0]].to() * scene.elements[all[0]].bounds.unwrap().origin()
        };
        let other = Words {
            align: Align::Right,
            ..one.clone()
        };
        let new = again(&drawing, all[0], &one, &other).unwrap().drawing;
        assert_ne!(new, drawing);
        assert!((seen(&new) - seen(&drawing)).hypot() < 0.01);
        assert_eq!(again(&new, all[0], &other, &one).unwrap().drawing, drawing);
    }

    #[test]
    fn says_which_letters_are_missing() {
        let said = cannot(&words("\u{4f60}\u{597d} a", "Fredoka")).unwrap();
        assert_eq!(
            said,
            "Fredoka has no \"\u{4f60}\", \"\u{597d}\". None of the fonts of Bonekit has all of these letters"
        );
        let said = cannot(&words("\u{41f}\u{440}\u{438}", "Fredoka")).unwrap();
        assert!(
            said.contains("Inter") && said.ends_with("can write it"),
            "{said}"
        );
        // No empty boxes in their place.
        assert_eq!(
            form(&words("\u{4f60}a", "Fredoka")).unwrap().letters.len(),
            1
        );
        assert!(form(&words("a", "Baloo")).is_none());
        assert_eq!(face("space-grotesk").unwrap().name, "Space Grotesk");
        assert_eq!(clean("a\r\nb\u{0}\tc"), "a\nb c");
    }

    #[test]
    fn signs_that_nobody_sees_are_not_missing() {
        // A heart as a picture, a place where a word may be parted, and what a page puts in front of a text.
        for (text, seen) in [
            ("I \u{2764}\u{fe0f} it", "I \u{2764} it"),
            ("soft\u{ad}ly", "softly"),
            ("\u{feff}now\u{200b}", "now"),
            ("a\u{2060}b", "ab"),
        ] {
            let [all, plain] = [text, seen].map(|t| words(t, "Inter"));
            assert_eq!(cannot(&all), None, "{text:?}");
            let count = text.chars().count();
            let far = [&all, &plain].map(|w| Words {
                spacing: 5.0,
                ..w.clone()
            });
            let far = far.map(|w| form(&w).unwrap());
            assert_eq!(far[0].sides, far[1].sides, "{text:?}");
            assert_eq!(far[0].stops[0].len(), count + 1);
            let [all, plain] = [all, plain].map(|w| form(&w).unwrap());
            assert_eq!(all.sides, plain.sides, "{text:?}");
            let paths = |w: &Written| w.letters.iter().map(|l| l.path.clone()).collect::<Vec<_>>();
            assert_eq!(paths(&all), paths(&plain), "{text:?}");
        }
        // The flag of a picture that no font has is not named, but the picture is.
        let said = cannot(&words("\u{1f3f3}\u{fe0f}", "Inter")).unwrap();
        assert!(said.starts_with("Inter has no \"\u{1f3f3}\"."), "{said}");
    }

    /// Somebody else may write any number into a file.
    #[test]
    fn a_size_that_cannot_be_damages_no_letter() {
        let usual = words("ab", "Inter");
        for size in [0.0, -40.0, 1e-9, 1e9, 1e300] {
            let odd = Words {
                size,
                spacing: 1e300,
                ..usual.clone()
            };
            // As a program would write it that believes its number.
            let letters = form(&usual).unwrap().letters;
            let (text, all) =
                add_letters(START, 0, "a", "#000", Point::ZERO, &odd, &letters).unwrap();
            let one = all[0];
            let text =
                bonekit_core::edit::set(&text, &[one + 1], "transform", "rotate(20)").unwrap();
            let read = |text: &str| bonekit_core::Scene::read(text, None).unwrap();
            let (before, _) = read(&text).elements[one].words.clone().unwrap();
            let new = Words {
                text: "abc".into(),
                spacing: 0.0,
                ..before.clone()
            };
            let new = again(&text, one, &before, &new).unwrap().drawing;
            let scene = read(&new);
            assert!(
                scene.elements.iter().all(|e| e.why.is_none()),
                "{size}: {new}"
            );
            assert_eq!(scene.elements[one].words.as_ref().unwrap().1, Made::Whole);
        }
    }

    #[test]
    fn every_font_has_its_licence() {
        for face in &FACES {
            assert!(
                LICENCES.contains(&format!("\n{}\n====", face.name)),
                "{}",
                face.name
            );
        }
        assert_eq!(
            LICENCES.matches("SIL OPEN FONT LICENSE").count(),
            FACES.len()
        );
    }
}
