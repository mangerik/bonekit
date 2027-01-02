//! `bonekit move`: writes a ready-made movement into character.toml, fitted to the character of the folder.

use std::path::{Path, PathBuf};

use bonekit_moves::{Body, Choice, Side, Size, Speed};
use bonekit_play::Character;
use serde::Deserialize;

pub const HELP: &str = "\
bonekit move <folder>                       lists the ready-made movements that this character can make, and why it cannot
                                            make the others. Writes nothing
bonekit move <folder> <movement> [...]      writes one into character.toml as a clip, fitted to its joints

  --arm left|right           the arm that does it, as you see it in the picture. The one that is seen best without it
  --size small|normal|big    how far it swings
  --speed calm|normal|quick

The clip has the name of the movement. If there is a clip with this name, the new one gets a number, as in wave_2, and
the old one stays. Angry, laugh, sneeze and dizzy also draw the mouth and the eyes that they need into drawing.svg,
as parts that only these clips show. From then on it is a clip like any other: look at it, and change its keys as you like.

Arms are found by the names of their bones: arm, hand, wing, paw or flipper, as in arm_l or left_wing. Other names are
not guessed, and then only the movements of the whole body are offered.";

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    pub folder: String,
    pub movement: Option<String>,
    pub arm: Option<String>,
    pub size: Option<String>,
    pub speed: Option<String>,
}

fn one_of<T: Copy>(
    word: &Option<String>,
    what: &str,
    all: [(&str, T); 3],
    usual: T,
) -> Result<T, String> {
    let Some(word) = word else {
        return Ok(usual);
    };
    let found = all
        .iter()
        .find(|(name, _)| !name.is_empty() && name == word);
    found.map(|f| f.1).ok_or_else(|| {
        let names: Vec<&str> = all.iter().map(|a| a.0).filter(|n| !n.is_empty()).collect();
        format!("{what} is {}, not \"{word}\"", names.join(" or "))
    })
}

impl Ask {
    pub fn read(words: &[&str]) -> Result<Ask, String> {
        let [folder, rest @ ..] = words else {
            return Err("move needs a folder".into());
        };
        let mut out = Ask {
            folder: folder.to_string(),
            ..Ask::default()
        };
        let mut rest = rest.iter();
        while let Some(word) = rest.next() {
            let place = match *word {
                "--arm" => &mut out.arm,
                "--size" => &mut out.size,
                "--speed" => &mut out.speed,
                _ if word.starts_with('-') || out.movement.is_some() => {
                    return Err(format!("move does not know \"{word}\""));
                }
                name => {
                    out.movement = Some(name.into());
                    continue;
                }
            };
            let value = rest.next().ok_or_else(|| format!("{word} needs a value"))?;
            *place = Some(value.to_string());
        }
        Ok(out)
    }

    fn choice(&self) -> Result<Choice, String> {
        let arms = [
            ("left", Side::Left),
            ("right", Side::Right),
            ("", Side::Usual),
        ];
        let sizes = Size::ALL.map(|s| (s.name(), s));
        let speeds = Speed::ALL.map(|s| (s.name(), s));
        Ok(Choice {
            arm: one_of(&self.arm, "arm", arms, Side::Usual)?,
            size: one_of(&self.size, "size", sizes, Size::Normal)?,
            speed: one_of(&self.speed, "speed", speeds, Speed::Normal)?,
        })
    }
}

/// Writes the movement that is asked for, or says which there are.
pub fn write(folder: &Path, ask: &Ask) -> Result<String, String> {
    let wrong = |problems: Vec<bonekit_core::Problem>| {
        let all: Vec<String> = problems.iter().map(ToString::to_string).collect();
        format!(
            "the character has mistakes, so nothing was written:\n{}",
            all.join("\n")
        )
    };
    let built = bonekit_core::compile_folder(folder).map_err(wrong)?;
    let c = Character::read(&built.bytes)?;
    let files = ["character.toml", "drawing.svg"].map(|name| folder.join(name));
    let read = |file: &PathBuf| {
        let text = std::fs::read_to_string(file);
        text.map_err(|e| format!("{}: {e}", file.display()))
    };
    let [data, drawing] = [read(&files[0])?, read(&files[1])?];
    let body = Body::of(&c, [&data, &drawing]);
    let choice = ask.choice()?;
    let Some(name) = &ask.movement else {
        return Ok(list(&body));
    };
    let movement = bonekit_moves::named(name).ok_or_else(|| {
        let all: Vec<&str> = bonekit_moves::all().iter().map(|m| &m.id[..]).collect();
        format!(
            "there is no movement \"{name}\". There are {}",
            all.join(", ")
        )
    })?;
    if ask.arm.is_some() && body.fits(movement).is_ok() && !body.has_sides(movement) {
        return Err(format!(
            "{name} has no left and right with this character. Leave arm out"
        ));
    }
    let (new, clip) = bonekit_moves::add([&data, &drawing], &body, movement, choice)
        .map_err(|why| format!("{name} does not fit: it {why}. Nothing was written"))?;
    bonekit_core::compile_text(&c.file.head.name, &new[0], &new[1]).map_err(|problems| {
        let first = problems.first().map(ToString::to_string);
        format!(
            "{name} went wrong on this character, which is a mistake of Bonekit and not of the character. \
             Nothing was written: {}",
            first.unwrap_or_default()
        )
    })?;
    // Whoever saves in this moment, such as the editor, keeps what is new.
    if read(&files[0])? != data || read(&files[1])? != drawing {
        let why =
            "a file of the character was changed just now. Nothing was written, so ask once more";
        return Err(why.into());
    }
    let put = |n: usize, text: &str| {
        bonekit_core::replace_file(&files[n], text.as_bytes())
            .map_err(|e| format!("{}: {e}", files[n].display()))
    };
    // First the drawing: what nothing names yet is no mistake, so the files build at every moment.
    if new[1] != drawing {
        put(1, &new[1])?;
    }
    if let Err(why) = put(0, &new[0]) {
        put(1, &drawing)?;
        return Err(format!("{why}. Nothing was written"));
    }
    let drew = match new[1] == drawing {
        true => "",
        false => {
            " What its face needs for it is drawn into drawing.svg, as parts that nothing else shows."
        }
    };
    let drew = match movement.id == "dizzy" && !body.has_face() {
        true => format!(
            "{drew} No face was found. If one is drawn, it does not change: give its eyes and its mouth parts called eyes and mouth, and ask once more."
        ),
        false => drew.into(),
    };
    Ok(format!(
        "wrote [clip.{clip}] into {}.{drew} Look at it moment by moment: bonekit look {} --clip {clip}",
        files[0].display(),
        folder.display()
    ))
}

fn list(body: &Body) -> String {
    let mut fit = String::new();
    let mut not = String::new();
    for m in bonekit_moves::all() {
        match body.fits(m) {
            Ok(()) => {
                let sides = if body.has_sides(m) {
                    ", with either arm"
                } else {
                    ""
                };
                fit += &format!("  {:<12}{}, {} s{sides}\n", m.id, m.about, m.length);
            }
            Err(why) => not += &format!("  {:<12}{why}\n", m.id),
        }
    }
    let mut out = format!("Movements that this character can make:\n{fit}");
    if !not.is_empty() {
        out += &format!("\nNot these:\n{not}");
    }
    if body.arms.is_empty() && body.paws.is_empty() && !body.ui {
        out += "\nNo arm was found. A bone is an arm if arm, hand, wing or paw is in its name, as in arm_l.\n";
    }
    let there = body.c.clips.iter().map(|c| &c.name[..]).collect::<Vec<_>>();
    out += &format!("\nIt has these clips already: {}", there.join(", "));
    out
}
