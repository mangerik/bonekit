//! `bonekit text`: words in a drawing, which stay shapes for every program and can be written again here and in the
//! editor.

use std::path::Path;

use bonekit_core::{Element, Scene, edit};
use bonekit_words::{Align, FACES, Made, SIZES, Words};
use kurbo::{Affine, Point};
use serde::Deserialize;

/// How far from the middle words may be put, in units of the drawing. Much further away numbers are too large to paint.
const FAR: f64 = 1e6;

/// What is asked for. What is left out stays as it is, or is the usual for new words.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    pub folder: String,
    pub words: Option<String>,
    pub id: Option<String>,
    pub at: Option<[f64; 2]>,
    pub font: Option<String>,
    pub size: Option<f64>,
    pub weight: Option<f64>,
    pub spacing: Option<f64>,
    pub align: Option<String>,
    pub fill: Option<String>,
    pub into: Option<String>,
    #[serde(default)]
    pub anew: bool,
}

pub fn help() -> String {
    let fonts = FACES.iter().map(|f| {
        let [light, bold] = f.weights;
        let weights = match light == bold {
            true => "one weight".to_string(),
            false => format!("{light} to {bold}"),
        };
        format!("  {:<16}{}, {weights}\n", f.name, f.about)
    });
    format!(
        "\
bonekit text <folder> \"<words>\" --at <x,y> --size <n> [--id <name>] ...   puts words into drawing.svg
bonekit text <folder> [\"<words>\"] --id <name> ...                         changes words that are there

The words become shapes, one for each letter, so every page and game shows them. Their group remembers what they say,
and this command and the editor can write them again: their place, colour and movement stay.

  --id <name>       of the group. With the name of words that are there, these are changed
  --at <x,y>        where the first line stands, in the units of the drawing: x as --align says, y the line under the
                    letters
  --size <n>        of the font, in the units of the drawing. Capitals are about 0.7 of it high
  --align <side>    left, center or right: what of each line is at x. left without it
  --font <name>     Inter without it
  --weight <n>      400 is usual and used without it, 700 is bold
  --spacing <n>     more room between the letters, or less, in the units of the drawing
  --fill <colour>   #17181B without it
  --into <id>       the group of the drawing that new words go into, such as the part that they move with
  --anew            also where letters were changed by hand, which is lost then

\\n in the words begins a new line.

Fonts:
{}",
        fonts.collect::<String>().trim_end()
    )
}

impl Ask {
    pub fn read(words: &[&str]) -> Result<Ask, String> {
        let [folder, rest @ ..] = words else {
            return Err("text needs a folder".into());
        };
        let mut out = Ask {
            folder: folder.to_string(),
            ..Ask::default()
        };
        const OPTIONS: [&str; 10] = [
            "--id",
            "--at",
            "--size",
            "--align",
            "--font",
            "--weight",
            "--spacing",
            "--fill",
            "--into",
            "--anew",
        ];
        let mut rest = rest.iter().copied();
        while let Some(word) = rest.next() {
            // Words may begin with a dash too, as in "-50 %".
            if !OPTIONS.contains(&word) {
                if word.starts_with("--") || out.words.is_some() {
                    return Err(format!("text does not know \"{word}\""));
                }
                out.words = Some(word.replace("\\n", "\n"));
                continue;
            }
            if word == "--anew" {
                out.anew = true;
                continue;
            }
            let value = rest.next().ok_or_else(|| format!("{word} needs a value"))?;
            let number = |text: &str| {
                let read = text.trim().parse::<f64>().ok();
                read.ok_or_else(|| format!("{word} needs a number, not \"{value}\""))
            };
            match word {
                "--id" => out.id = Some(value.into()),
                "--at" => {
                    let two = value.split_once(',');
                    let (x, y) = two.ok_or("--at needs two numbers, as in 120,56")?;
                    out.at = Some([number(x)?, number(y)?]);
                }
                "--size" => out.size = Some(number(value)?),
                "--align" => out.align = Some(value.into()),
                "--font" => out.font = Some(value.into()),
                "--weight" => out.weight = Some(number(value)?),
                "--spacing" => out.spacing = Some(number(value)?),
                "--fill" => out.fill = Some(value.into()),
                _ => out.into = Some(value.into()),
            }
        }
        Ok(out)
    }

    /// The words as they shall be, from those that are there or from the usual ones.
    fn over(&self, before: Option<&Words>) -> Result<Words, String> {
        let mut out = match before {
            Some(before) => before.clone(),
            None => Words {
                text: String::new(),
                font: "Inter".into(),
                size: self
                    .size
                    .ok_or("new words need a size, in the units of the drawing")?,
                weight: 400.0,
                spacing: 0.0,
                align: Align::Left,
            },
        };
        if let Some(text) = &self.words {
            out.text = bonekit_words::clean(text);
        }
        if out.text.trim().is_empty() {
            return Err("there are no words to write".into());
        }
        if self
            .words
            .as_ref()
            .is_some_and(|w| w.chars().count() > bonekit_words::MOST)
        {
            return Err(format!(
                "these are more than {} letters",
                bonekit_words::MOST
            ));
        }
        if let Some(font) = &self.font {
            out.font = font.clone();
        }
        let face = bonekit_words::face(&out.font).ok_or_else(|| {
            let names: Vec<&str> = FACES.iter().map(|f| f.name).collect();
            format!(
                "the font \"{}\" is not inside Bonekit. Choose one of {}",
                out.font,
                names.join(", ")
            )
        })?;
        out.font = face.name.into();
        out.size = self.size.unwrap_or(out.size);
        if !SIZES.contains(&out.size) {
            return Err(format!("a size of {} cannot be written", out.size));
        }
        out.weight = self.weight.unwrap_or(out.weight);
        if out.weight.is_nan() {
            return Err("a weight has to be a number, such as 700".into());
        }
        // The nearest that the font has.
        out.weight = out.weight.clamp(face.weights[0], face.weights[1]);
        out.spacing = self.spacing.unwrap_or(out.spacing);
        if !out.spacing.is_finite() || out.spacing.abs() > *SIZES.end() {
            return Err(format!("a spacing of {} cannot be written", out.spacing));
        }
        if let Some(align) = &self.align {
            out.align = Align::named(align)
                .ok_or_else(|| format!("align is left, center or right, not \"{align}\""))?;
        }
        match bonekit_words::cannot(&out) {
            Some(why) => Err(format!("{why}. Nothing was written")),
            None => Ok(out),
        }
    }
}

/// Which element has this name. That of the hand, which other drawing programs show, counts after the ids.
fn named(scene: &Scene, name: &str) -> Option<usize> {
    let all = || scene.elements.iter().skip(1);
    let by_id = all().position(|e| e.id.as_deref() == Some(name));
    by_id
        .or_else(|| all().position(|e| e.name == name))
        .map(|i| i + 1)
}

/// Writes the words into the drawing of this folder, and says where they are.
pub fn write(folder: &Path, ask: &Ask) -> Result<String, String> {
    let file = folder.join("drawing.svg");
    let place = file.display();
    let said = |e: std::io::Error| format!("{place}: {e}");
    let drawing = std::fs::read_to_string(&file).map_err(said)?;
    let read = |text: &str| Scene::read(text, None).map_err(|e| format!("{place}: {e}"));
    let scene = read(&drawing)?;
    if let Some([x, y]) = ask.at
        && !(x.abs() <= FAR && y.abs() <= FAR)
    {
        return Err(format!("nothing can be written at {x},{y}"));
    }
    // It would end the colour and begin something else in the style of a group that has one.
    if let Some(fill) = ask.fill.as_ref().filter(|f| f.contains(';')) {
        return Err(format!(
            "colour \"{fill}\" is not understood. Nothing was written"
        ));
    }
    let there = ask.id.as_deref().and_then(|id| named(&scene, id));
    let (mut new, one) = match there {
        Some(one) => change(&drawing, &scene.elements[one], one, ask)?,
        None => begin(&drawing, &scene, ask)?,
    };
    if let Some(at) = ask.at {
        // Under everything that turns or sizes the groups around it.
        let to = read(&new)?.elements[one].to();
        let by = Point::from((at[0], at[1])) - to * Point::ZERO;
        if by.hypot() > 5e-4 {
            new = edit::place(&new, &[(one, Affine::translate(by))])?;
        }
    }
    let scene = read(&new)?;
    let e = &scene.elements[one];
    if let Some(why) = scene.whole(one).find_map(|i| scene.elements[i].why.clone()) {
        return Err(format!("{why}. Nothing was written"));
    }
    let (words, _) = e.words.as_ref().ok_or("the words were lost")?;
    bonekit_core::replace_file(&file, new.as_bytes()).map_err(said)?;
    let r = e.bounds.map(|b| e.to().transform_rect_bbox(b));
    let r = r.unwrap_or_default();
    let n = |x: f64| (x * 10.0).round() / 10.0 + 0.0;
    Ok(format!(
        "wrote \"{}\" into {place}, id {}: x {} to {}, y {} to {}. {} {}, size {}, {}",
        words.text.replace('\n', "\\n"),
        e.id.as_deref().unwrap_or("none"),
        n(r.x0),
        n(r.x1),
        n(r.y0),
        n(r.y1),
        words.font,
        words.weight,
        words.size,
        words.align.name(),
    ))
}

type Written = Result<(String, usize), String>;

fn begin(drawing: &str, scene: &Scene, ask: &Ask) -> Written {
    if ask.words.is_none() {
        let id = ask.id.as_deref().unwrap_or_default();
        return Err(match id.is_empty() {
            true => "text needs the words, or --id with the name of words that are there".into(),
            false => format!("there is no id \"{id}\" in the drawing, and no words were given"),
        });
    }
    let words = ask.over(None)?;
    if ask.at.is_none() {
        return Err("new words need a place, as in 120,56".into());
    }
    let into = match &ask.into {
        None => 0,
        Some(name) => {
            let one = named(scene, name);
            let one = one.ok_or_else(|| format!("there is no id \"{name}\" in the drawing"))?;
            if !scene.elements[one].is_group() || scene.elements[one].words.is_some() {
                return Err(format!("\"{name}\" is no group that words can go into"));
            }
            one
        }
    };
    let id = ask.id.as_deref().unwrap_or("words");
    if id.is_empty() || id.contains(|c: char| c.is_whitespace() || "\"'<>&#();{}".contains(c)) {
        return Err(format!(
            "\"{id}\" cannot be an id. Use letters, numbers, - and _"
        ));
    }
    let fill = ask.fill.as_deref().unwrap_or("#17181B");
    let (new, all) = bonekit_words::add(drawing, into, id, fill, Point::ZERO, &words)?;
    Ok((new, *all.first().ok_or("the words were lost")?))
}

fn change(drawing: &str, e: &Element, one: usize, ask: &Ask) -> Written {
    let id = ask.id.as_deref().unwrap_or_default();
    let Some((before, made)) = &e.words else {
        return Err(format!(
            "\"{id}\" is no words that can be written again, only shapes. Put new words beside it and take it out"
        ));
    };
    if ask.into.is_some() {
        return Err(format!(
            "\"{id}\" is there already, so it cannot go into another group"
        ));
    }
    if *made == Made::ByHand && !ask.anew {
        return Err(format!(
            "a letter of \"{id}\" was changed by hand, and that would be lost. Ask the person, and then add anew"
        ));
    }
    let words = ask.over(Some(before))?;
    let again = bonekit_words::again(drawing, one, before, &words)?;
    if !again.lost.is_empty() && !ask.anew {
        return Err(format!(
            "in \"{id}\" the letters {} have a colour, a place or something else of their own, which would be lost with them. Ask the person, and then add anew",
            again.lost.join(", ")
        ));
    }
    let new = match &ask.fill {
        Some(fill) => edit::set(&again.drawing, &[one], "fill", fill)?,
        None => again.drawing,
    };
    Ok((new, one))
}
