//! What is in the drawing of a character and not seen while it stands: closed eyelids, another mouth, the pictures of a
//! slash. All of it at once would hide the character, so on the canvas it stays aside until somebody takes it in hand.

use std::collections::HashSet;

use bonekit_play::{Character, Shape};
use kurbo::Affine;

use crate::text::{Entry, Outline};

/// The names of these groups. `text` is that of character.toml.
pub fn of(c: &Character, text: &str) -> HashSet<String> {
    let Ok(outline) = Outline::read(text) else {
        return HashSet::new();
    };
    let arts: Vec<(String, String)> = outline
        .section("parts")
        .into_iter()
        .map(|(name, part)| {
            let art = part.get("art").and_then(Entry::word).unwrap_or(&name);
            (name.clone(), art.to_string())
        })
        .collect();
    let art = |part: &str| {
        let own = arts.iter().find(|a| a.0 == part);
        own.map_or(part, |a| &a.1).to_string()
    };
    let head = &c.file.head;
    let skin = |n: usize| head.skins[n].parts.iter().map(|p| art(&p.name));
    let mut all: HashSet<String> = (0..head.skins.len()).flat_map(skin).collect();
    all.extend(c.pictures.iter().map(|p| p.0.clone()));
    let pose = c.rest();
    for piece in c.pieces(&pose, (Affine::IDENTITY, 1.0), &[]) {
        match piece.shape {
            Shape::Skin(n) => skin(n).for_each(|name| _ = all.remove(&name)),
            Shape::Picture(n) => _ = all.remove(&c.pictures[n].0),
            Shape::Shadow => {}
        }
    }
    // The lids hang above the eyes while these are open, and in the drawing they lie over them. The finished file calls
    // them "lid/lid", after the group.
    let eyes = head.face.iter().flat_map(|f| &f.eyes);
    let group = |lid: &String| lid.split('/').next().map(String::from);
    all.extend(eyes.flat_map(|e| [&e.lid, &e.lid_low]).filter_map(group));
    let whole = outline.section("character").into_iter();
    let dust = whole.filter(|(name, _)| name == "dust");
    all.extend(dust.filter_map(|(_, art)| art.word().map(String::from)));
    all
}
