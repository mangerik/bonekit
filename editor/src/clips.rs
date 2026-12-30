//! The clips on the left, one row each with a small picture, in groups that fold. And the moment that shows best what a
//! clip is.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

use bonekit_play::{Character, Clip, Frame};
use eframe::egui::{
    Align2, Color32, Pos2, Rect, ScrollArea, Sense, TextureId, Ui, UiBuilder, Vec2, pos2, vec2,
};
use eframe::wgpu;
use kurbo::Affine;

use crate::agent::Changes;
use crate::app::Shown;
use crate::look::{self, BRIGHT, HOVER, MEDIUM, SIZE, SOFT, TEXT};
use crate::paint::{Atlas, Canvas, Painter, View};

const ROW: f32 = look::ROW;
const GROUP: f32 = look::LANE;
/// A small picture. Wider than high, so that a character with its arms out is not smaller than one that stands.
const FILM: Vec2 = vec2(36.0, 28.0);
/// What the small pictures may take of one frame of the window.
const PATIENCE: Duration = Duration::from_millis(1);

/// Clips in the order in which a character is made, with a heading for each group.
pub fn groups(c: &Character) -> Vec<(&'static str, Vec<usize>)> {
    if c.is_mascot() {
        let own = (0..c.clips.len()).filter(|i| c.clips[*i].action.is_some());
        return vec![
            ("Standing", c.clip("idle").into_iter().collect()),
            ("Clips", own.collect()),
        ];
    }
    let known = |names: &[&str]| names.iter().filter_map(|n| c.clip(n)).collect::<Vec<_>>();
    let strike = |n: &u32| c.clip(&format!("attack{n}"));
    let mut fights = known(&["attack"]);
    fights.extend((2..).map_while(|n| strike(&n)));
    fights.extend(known(&["attack_run", "attack_air", "block"]));
    let mut out = vec![
        ("Ground", known(&["idle", "walk", "run", "brake", "crouch"])),
        ("Air", known(&["rise", "top", "fall", "land"])),
        ("Fight", fights),
        ("Hurt", known(&["hurt", "stun", "defeated", "get_up"])),
    ];
    let listed: Vec<usize> = out.iter().flat_map(|g| &g.1).copied().collect();
    let own = (0..c.clips.len()).filter(|i| !listed.contains(i)).collect();
    out.push(("Its own", own));
    out.retain(|g| !g.1.is_empty());
    out
}

/// The second that shows best what a clip is.
pub fn telling(c: &Character, clip: &Clip) -> f64 {
    if let Some((cycle, _)) = c.gait(&clip.name) {
        return 0.3 * cycle;
    }
    let action = clip.action.as_ref();
    match action.and_then(|a| a.active) {
        Some([start, end]) => 0.6 * start + 0.4 * end,
        None if action.is_some_and(|a| a.hold) || clip.name == "block" => clip.length,
        None => 0.35 * clip.length,
    }
}

/// The character in the moment that shows a clip best, in a picture of so many pixels.
pub fn portrait(
    painter: &Painter,
    atlas: &Atlas,
    c: &Character,
    clip: usize,
    size: [u32; 2],
) -> Canvas {
    let (frame, view) = scene(c, clip, size);
    print(painter, atlas, &frame, view, size)
}

fn print(painter: &Painter, atlas: &Atlas, frame: &Frame, view: View, size: [u32; 2]) -> Canvas {
    let mut canvas = painter.canvas(size);
    let clear = Some(wgpu::Color::TRANSPARENT);
    painter.draw(frame, atlas, &mut canvas, view, clear);
    canvas
}

/// What is on such a picture, and where it lies in it.
pub fn scene(c: &Character, clip: usize, size: [u32; 2]) -> (Frame, View) {
    let t = telling(c, &c.clips[clip]);
    let pose = c.pose(clip, t);
    // A slash may leave the picture, the character itself may not.
    let body = c.frame(&pose, None);
    let wide = |axis: usize| {
        let all = body.vertices.iter().map(|v| v.at[axis]);
        all.fold((0.0, 0.0), |(a, b): (f32, f32), n| (a.min(n), b.max(n)))
    };
    let ((left, right), (top, bottom)) = (wide(0), wide(1));
    let [w, h] = size.map(|n| n as f32);
    // Without what is hidden while it stands: lightning high above it would make it small in all of its pictures.
    let tall = h * 0.84 / -crate::stage::usual(c)[0][1];
    let scale = tall.min(w * 0.96 / (right - left)).min(h * 0.9 / -top);
    // A tail may hang below the feet.
    let scale = scale.min(h * 0.96 / (bottom - top));
    let foot = (h * 0.92).min(h * 0.98 - bottom * scale);
    let view = View {
        scale: [scale; 2],
        shift: [w / 2.0 - (left + right) / 2.0 * scale, foot],
    };
    let frame = match c.effects(clip, t).is_empty() {
        true => body,
        false => c.frame(&pose, Some((clip, t))),
    };
    (frame, view)
}

/// A number for everything that is drawn, however it lies. Another one for whatever looks different.
fn drawing(c: &Character) -> u64 {
    let mut out = DefaultHasher::new();
    let skins = c.skins.iter().map(|s| &s.mesh);
    let pictures = c.pictures.iter().map(|p| &p.1);
    for mesh in skins.chain(pictures).chain([&c.shadow]) {
        for points in [&mesh.points, &mesh.uvs] {
            bytemuck::cast_slice::<_, u8>(points).hash(&mut out);
        }
        (&mesh.solid, &mesh.triangles).hash(&mut out);
    }
    for (bone, first, values) in c.skins.iter().flat_map(|s| &s.weights) {
        (bone, first, bytemuck::cast_slice::<_, u8>(values)).hash(&mut out);
    }
    c.colors.hash(&mut out);
    c.file.head.size.to_bits().hash(&mut out);
    out.finish()
}

/// The same for how it lies in the picture of a clip.
fn lying(c: &Character, clip: usize) -> u64 {
    let t = telling(c, &c.clips[clip]);
    let pose = c.pose(clip, t);
    let pieces = c.pieces(&pose, (Affine::IDENTITY, 1.0), &c.effects(clip, t));
    let mut out = DefaultHasher::new();
    format!("{:?} {pieces:?}", c.moves(&pose)).hash(&mut out);
    out.finish()
}

/// The small picture of a clip.
struct Film {
    /// The version of the character that it was held against last.
    version: u64,
    /// What is on it: the drawing, and how it lies.
    sum: [u64; 2],
    canvas: Canvas,
}

/// The list of clips.
#[derive(Default)]
pub struct Moves {
    /// Clips that nobody has asked for, by their names, while something new is made.
    pub hidden: HashSet<String>,
    /// Groups that are folded.
    closed: HashSet<&'static str>,
    /// By the names of the clips. Empty while they are switched off.
    films: HashMap<String, Film>,
    /// The version of the character, and the number of its drawing.
    drawing: (u64, u64),
    /// The clip that was brought into view last.
    seen: Option<usize>,
    /// They need a light ground.
    pub pale: bool,
    /// They are drawn facing left.
    pub left: bool,
    /// Where the mark of each clip is, for who wants to point at it.
    pub places: Vec<(usize, Pos2)>,
}

impl Moves {
    /// Paints the small pictures that are missing or old, a few in each frame of the window so that it stays quick. One
    /// that would look the same is kept. True when all are there.
    pub fn paint(&mut self, painter: &Painter, shown: &Shown, zoom: f32) -> bool {
        let c = &shown.finished.character;
        // Twice as large as they are seen, because edges are made for larger sizes.
        let size = [FILM.x, FILM.y].map(|n| (n * zoom * 2.0).round() as u32);
        self.films.retain(|name, _| c.clip(name).is_some());
        let version = |film: Option<&Film>| {
            let film = film.filter(|f| f.canvas.size() == size);
            film.map_or(0, |f| f.version)
        };
        let clips = c.clips.iter().enumerate();
        let mut old: Vec<(u64, usize)> = clips
            .map(|(i, clip)| (version(self.films.get(&clip.name)), i))
            .filter(|(version, _)| *version != shown.version)
            .collect();
        // The oldest first, or changes in quick order would never come to the last ones.
        old.sort_unstable();
        let start = Instant::now();
        if !old.is_empty() && self.drawing.0 != shown.version {
            self.drawing = (shown.version, drawing(c));
        }
        for (version, i) in old {
            if start.elapsed() > PATIENCE {
                return false;
            }
            let sum = [self.drawing.1, lying(c, i)];
            let name = &c.clips[i].name;
            if version > 0
                && let Some(film) = self.films.get_mut(name).filter(|f| f.sum == sum)
            {
                film.version = shown.version;
                continue;
            }
            let (frame, view) = scene(c, i, size);
            let film = Film {
                version: shown.version,
                sum,
                canvas: print(painter, &shown.atlas, &frame, view, size),
            };
            self.films.insert(name.clone(), film);
        }
        true
    }

    pub fn pictures(&self) -> BTreeMap<String, TextureId> {
        let films = self.films.iter();
        films.map(|(name, f)| (name.clone(), f.canvas.id)).collect()
    }

    /// Text only.
    pub fn hide(&mut self) {
        self.films.clear();
    }

    fn groups(&self, c: &Character) -> Vec<(&'static str, Vec<usize>)> {
        let mut out = groups(c);
        if !self.hidden.is_empty() {
            for group in &mut out {
                group.1.retain(|i| !self.hidden.contains(&c.clips[*i].name));
            }
            out.retain(|g| !g.1.is_empty());
        }
        out
    }

    /// How high the list is with what is open in it.
    pub fn high(&self, c: &Character) -> f32 {
        let one = |g: &(&str, Vec<usize>)| match self.closed.contains(g.0) {
            true => GROUP,
            false => GROUP + ROW * g.1.len() as f32,
        };
        self.groups(c).iter().map(one).sum::<f32>() + 6.0
    }

    /// Gives the clip that was pressed.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        c: &Character,
        chosen: Option<usize>,
        news: &Changes,
    ) -> Option<usize> {
        // A clip that was chosen somewhere else must not hide in a closed group.
        let groups = self.groups(c);
        let new = chosen.filter(|i| self.seen != Some(*i));
        self.seen = chosen.or(self.seen);
        if let Some(i) = new
            && let Some(group) = groups.iter().find(|g| g.1.contains(&i))
        {
            self.closed.remove(group.0);
        }
        let mut pressed = None;
        let pictures = !self.films.is_empty();
        self.places.clear();
        let size = vec2(r.width(), self.high(c));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("clips"));
        inside.shrink_clip_rect(r);
        let area = ScrollArea::vertical().auto_shrink(false);
        let shown = area.show(&mut inside, |ui| {
            let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut y = whole.top();
            for (title, clips) in groups {
                let open = !self.closed.contains(title);
                let row = Rect::from_min_size(pos2(whole.left(), y), vec2(r.width(), GROUP));
                let row = row.shrink2(vec2(look::RIM, 0.0));
                let count = clips.len();
                if look::fold(ui, row, title, count, open) && !self.closed.remove(title) {
                    self.closed.insert(title);
                }
                y += GROUP;
                if !open {
                    continue;
                }
                for i in clips {
                    let row = Rect::from_min_size(pos2(whole.left(), y), vec2(r.width(), ROW));
                    if r.contains(row.center()) {
                        self.places.push((i, row.right_center() - vec2(17.0, 0.0)));
                    }
                    let news = news.clips.contains_key(&c.clips[i].name);
                    let film = self.films.get(&c.clips[i].name).map(|f| &f.canvas);
                    let film = pictures.then_some(film);
                    if Some(i) == new {
                        look::into_view(ui, row.shrink2(vec2(6.0, 0.0)));
                    }
                    if self::row(
                        ui,
                        row,
                        c,
                        i,
                        Some(i) == chosen,
                        news,
                        film,
                        (self.pale, self.left),
                    ) {
                        pressed = Some(i);
                    }
                    y += ROW;
                }
            }
        });
        look::fade(inside.painter(), &shown, look::PANEL);
        pressed
    }
}

#[allow(clippy::too_many_arguments)]
/// `film` is None where the pictures are switched off, and holds None where one is not painted yet.
fn row(
    ui: &Ui,
    r: Rect,
    c: &Character,
    i: usize,
    on: bool,
    news: bool,
    film: Option<Option<&Canvas>>,
    (pale, left): (bool, bool),
) -> bool {
    let clip = &c.clips[i];
    let r = r.shrink2(vec2(6.0, 0.0));
    let response = look::press(ui, r, &clip.name, Some(on));
    let p = ui.painter();
    if on || response.hovered() {
        p.rect_filled(r, 6.0, HOVER);
    }
    let mut at = r.left_center() + vec2(26.0, 0.0);
    if let Some(canvas) = film {
        let place = Rect::from_center_size(at + vec2(FILM.x / 2.0 - 4.0, 0.0), FILM);
        if let Some(canvas) = canvas {
            if pale {
                p.rect_filled(place, 5.0, look::SHEET);
            }
            p.image(canvas.id, place, look::facing(left), Color32::WHITE);
        }
        at.x = place.right() + 8.0;
    }
    let (weight, color) = match (on, response.hovered()) {
        (true, _) => (MEDIUM, BRIGHT),
        (_, true) => (TEXT, BRIGHT),
        _ => (TEXT, SOFT),
    };
    look::text(p, at, Align2::LEFT_CENTER, &clip.name, weight, SIZE, color);
    if news {
        let at = r.right_center() - vec2(11.0, 0.0);
        p.circle_filled(at, 3.0, look::NEWS);
    }
    look::focus(p, &response, r, 6.0);
    let length = format!("{:.2} s", clip.length);
    response.on_hover_text(length).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headings(id: &str) -> Vec<String> {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters");
        let built = bonekit_core::compile_folder(&folder.join(id)).ok().unwrap();
        let c = Character::read(&built.bytes).unwrap();
        let name = |i: &usize| c.clips[*i].name.clone();
        let one = |(title, clips): (&str, Vec<usize>)| {
            let clips: Vec<String> = clips.iter().map(name).collect();
            format!("{title}: {}", clips.join(" "))
        };
        groups(&c).into_iter().map(one).collect()
    }

    /// Of every example, whatever it does: nothing of it is cut off, and it is not lost in its picture.
    #[test]
    fn a_character_fills_its_small_picture() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../godot/characters");
        for file in std::fs::read_dir(folder).unwrap() {
            let file = file.unwrap().path();
            if file.extension().is_none_or(|e| e != "bonekit") {
                continue;
            }
            let c = Character::read(&std::fs::read(&file).unwrap()).unwrap();
            for (i, clip) in c.clips.iter().enumerate() {
                let (_, view) = scene(&c, i, [140, 100]);
                let t = telling(&c, clip);
                assert!((0.0..=clip.length).contains(&t));
                let body = c.frame(&c.pose(i, t), None);
                let at = |axis: usize| {
                    let all = body.vertices.iter().map(move |v| v.at[axis]);
                    let all = all.map(|n| n * view.scale[axis] + view.shift[axis]);
                    all.fold([f32::MAX, f32::MIN], |[a, b], n| [a.min(n), b.max(n)])
                };
                let ([left, right], [top, bottom]) = (at(0), at(1));
                let name = format!(
                    "{} {}: {left} {right} {top} {bottom}",
                    file.display(),
                    clip.name
                );
                assert!(
                    left > -1.0 && right < 141.0 && top > -1.0 && bottom < 101.0,
                    "{name}"
                );
                assert!(right - left > 90.0 || bottom - top > 60.0, "{name}");
            }
        }
    }

    #[test]
    fn the_headings_fit_the_kind_of_character() {
        let mascot = ["Standing: idle", "Clips: wave cheer nod talk"];
        assert_eq!(headings("_mascot"), mascot);
        let game = [
            "Ground: idle walk run brake crouch",
            "Air: rise top fall land",
            "Fight: attack attack_air block",
            "Hurt: hurt stun defeated get_up",
        ];
        assert_eq!(headings("_template"), game);
    }

    /// Naga's lightning strikes from above its crown, and only one clip shows it.
    #[test]
    fn an_effect_that_is_hidden_does_not_count_into_the_size() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../godot/characters/naga.bonekit"
        );
        let all = Character::read(&std::fs::read(file).unwrap()).unwrap();
        let mut bare = Character::read(&std::fs::read(file).unwrap()).unwrap();
        let shown = bare.pose(bare.clip("idle").unwrap(), 0.0).shown;
        bare.skins
            .retain(|s| s.switch.is_none_or(|part| shown[part]));
        let size = [140, 100];
        let scale = |c: &Character, clip| scene(c, c.clip(clip).unwrap(), size).1.scale;
        for clip in ["idle", "walk", "block", "stun"] {
            assert_eq!(scale(&all, clip), scale(&bare, clip), "{clip}");
        }
        // Where it does show, all of it lies in the picture.
        let strike = all.clip("attack2").unwrap();
        let (frame, view) = scene(&all, strike, size);
        assert!(frame.vertices.len() > scene(&bare, strike, size).0.vertices.len());
        for v in &frame.vertices {
            let at = |axis: usize| v.at[axis] * view.scale[axis] + view.shift[axis];
            assert!((0.0..=140.0).contains(&at(0)) && (0.0..=100.0).contains(&at(1)));
        }
    }
}
