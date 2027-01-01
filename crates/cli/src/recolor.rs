//! `bonekit recolor`: a character passes over to another colour in one clip, and nowhere else.

use std::path::Path;

use bonekit_play::Character;
use serde::Deserialize;

pub const HELP: &str = "\
bonekit recolor <folder> <colour> --clip <name> [...]
                             lets the character pass over to this colour in one clip, and back. Every other clip and the
                             picture at rest stay as they are

  --part <name>[,<name>...]  only these parts. Without it, every part that has the main colour
  --from <second>            when it begins to pass over. 0 without it
  --to <second>              when it is back. The end of the clip without it
  --stay                     stays in the new colour until the clip ends

The colour is written as #E8303A. Lighter and darker shades of the main colour go with it. Outlines, pupils, cheeks and
everything else in another colour stay. Each of these parts, and the eyelids on them, gets a second drawing in the new
colour with the clip at the end of its name, such as body_angry. It is hidden in [rest], and only this clip shows it, with
the keys of its opacity. Both files are written in the order in which they always build.

Said again for the same clip and parts, it makes them anew. The clip has to be there before.";

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    pub folder: String,
    pub color: String,
    pub clip: String,
    #[serde(default)]
    pub parts: Vec<String>,
    pub from: Option<f64>,
    pub to: Option<f64>,
    #[serde(default)]
    pub stay: bool,
}

impl Ask {
    pub fn read(words: &[&str]) -> Result<Ask, String> {
        let mut out = Ask::default();
        let mut plain = vec![];
        let mut words = words.iter();
        while let Some(word) = words.next() {
            if *word == "--stay" {
                out.stay = true;
                continue;
            }
            if !word.starts_with('-') {
                plain.push(word.to_string());
                continue;
            }
            let mut value = || words.next().ok_or(format!("{word} needs a value"));
            let second = |text: &str| {
                let found = text.parse::<f64>().ok().filter(|x| x.is_finite());
                found.ok_or(format!(
                    "{word} needs a second, such as 0.5, not \"{text}\""
                ))
            };
            match *word {
                "--clip" => out.clip = value()?.to_string(),
                "--part" => out
                    .parts
                    .extend(value()?.split(',').map(|p| p.trim().to_string())),
                "--from" => out.from = Some(second(value()?)?),
                "--to" => out.to = Some(second(value()?)?),
                _ => return Err(format!("recolor does not know \"{word}\"")),
            }
        }
        let Ok([folder, color]) = <[String; 2]>::try_from(plain) else {
            return Err(
                "recolor needs a folder and a colour, such as \"#E8303A\" in quotes".into(),
            );
        };
        if out.clip.is_empty() {
            return Err("recolor needs the clip that it is for: --clip <name>".into());
        }
        Ok(Ask {
            folder,
            color,
            ..out
        })
    }
}

/// Writes both files, or neither, and says what is there now.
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
    let clip = c.clip(&ask.clip).ok_or_else(|| {
        let all: Vec<&str> = c.clips.iter().map(|c| &c.name[..]).collect();
        format!(
            "there is no clip \"{}\". There are {}. Write its movement first",
            ask.clip,
            all.join(", ")
        )
    })?;
    let clip = &c.clips[clip];
    let files = ["character.toml", "drawing.svg"].map(|f| folder.join(f));
    let read =
        |file: &Path| std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()));
    let (data, drawing) = (read(&files[0])?, read(&files[1])?);
    let wanted = bonekit_core::Recolor {
        clip: &ask.clip,
        length: clip.length,
        looped: clip.looped,
        to: &ask.color,
        parts: &ask.parts,
        from: ask.from,
        until: ask.to,
        stay: ask.stay,
    };
    let new = bonekit_core::recolor(&data, &drawing, &wanted)
        .map_err(|why| format!("{why}. Nothing was written"))?;
    bonekit_core::compile_text(&c.file.head.name, &new.data, &new.drawing).map_err(wrong)?;
    // Whoever saves in this moment, such as the editor, keeps what is new.
    if read(&files[0])? != data || read(&files[1])? != drawing {
        return Err(
            "a file of the character was changed just now. Nothing was written, so ask once more"
                .into(),
        );
    }
    // First the drawing: what nothing names yet is no mistake, so the files build at every moment.
    let put = |file: &Path, text: &str| {
        bonekit_core::replace_file(file, text.as_bytes())
            .map_err(|e| format!("{}: {e}", file.display()))
    };
    put(&files[1], &new.drawing)?;
    if let Err(why) = put(&files[0], &new.data) {
        put(&files[1], &drawing)?;
        return Err(format!("{why}. Nothing was written"));
    }
    let (clip, parts) = (&ask.clip, new.parts.join(", "));
    Ok(format!(
        "{clip} passes over from {} to {}{}: {parts}. Each has a second drawing, such as {}_{clip}, that only {clip} shows. Every other clip and the picture at rest are as before. Nothing else is needed for the colour. Look at it: bonekit look {} --clip {clip}",
        new.was,
        ask.color,
        if ask.stay { " and stays" } else { " and back" },
        new.parts[0],
        folder.display()
    ))
}
