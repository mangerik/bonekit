//! Checks the data of a character and puts everything together: bones, meshes with weights, legs, chains and clips.

use std::collections::HashMap;

use kurbo::{Line, ParamCurveNearest, Vec2};
use serde::Deserialize;
use toml::de::DeTable;

use crate::clips::{
    self, ACTIONS, AFTER_DOT, Channel, FACE, GAITS, Gait, HELD, Kind, LOCOMOTION, Motion,
    NOT_SEEN_SO, OPACITY, can_fade, is_action, strike_number,
};
use crate::data::{Entry, Section, check, check_section, read, section};
use crate::hints;
use crate::mesh::{Atlas, Mesh, RIM, thin};
use crate::problem::{About, At, Log, Problem, Source, nearest};
use crate::svg::{Drawing, Layer, Paint, Point, Rgba, TOLERANCE, color, vec};

/// Size of the squares that bend, in drawing units.
const CELL: f64 = 10.0;
const BODIES: [(&str, Source<'static>); 3] = [
    (
        "two_legs",
        Source {
            name: "two_legs.toml (built in)",
            text: include_str!("body/two_legs.toml"),
        },
    ),
    (
        "four_legs",
        Source {
            name: "four_legs.toml (built in)",
            text: include_str!("body/four_legs.toml"),
        },
    ),
    (
        OWN,
        Source {
            name: "own.toml (built in)",
            text: include_str!("body/own.toml"),
        },
    ),
];
/// The body type whose skeleton the character file defines itself.
const OWN: &str = "own";
/// The same for eyelids, which bend less.
const LID_CELL: f64 = 4.0;
const SECTIONS: [&str; 13] = [
    "character",
    "bones",
    "legs",
    "chains",
    "parts",
    "face",
    "eyes",
    "face_parts",
    "effects",
    "rest",
    "facing_left",
    "on",
    "follow",
];
/// What a file can answer by itself. The same as in crates/play/src/pose.rs.
const EVENTS: [&str; 4] = ["click", "double_click", "hold", "seen"];
/// The settings of [follow] that are no part.
const FOLLOWS: [&str; 3] = ["eyes", "reach", "forget"];
/// Degrees that a part may turn after a point, and the share of the height that it may move.
const TURNS: f64 = 45.0;
const SHIFTS: f64 = 0.25;
const WHITE: Rgba = [1.0; 4];
/// Settings of [character] that only a game has a use for, and those of a leg that stands.
const FOR_A_GAME: [&str; 4] = ["collision", "jump_speed", "gravity", "dust"];
const FOR_STANDING: [&str; 3] = ["bones", "ball", "bend"];
/// Settings of [character] that follow from the box of a ui character, and sections that it has no use for.
const FROM_THE_BOX: [&str; 6] = [
    "body",
    "origin",
    "shadow",
    "collision",
    "jump_speed",
    "gravity",
];
const NOT_IN_UI: [&str; 2] = ["legs", "facing_left"];
/// Seconds until a state is seen whole when its file does not say it.
const FADE: f64 = 0.15;
/// The states that <bonekit-view> switches by itself.
pub const BY_ITSELF: [&str; 6] = ["hover", "focus", "press", "on", "busy", "disabled"];
/// The value that <bonekit-view> takes from the way of the drawing through the window.
const SCROLL: &str = "scroll";
/// Seconds that a value whose number jumps is behind when its file does not say it.
const EASE: f64 = 0.15;
/// What else people call the states.
const CALLED: [(&str, &str); 14] = [
    ("hovered", "hover"),
    ("over", "hover"),
    ("focused", "focus"),
    ("focus_visible", "focus"),
    ("pressed", "press"),
    ("active", "press"),
    ("down", "press"),
    ("checked", "on"),
    ("selected", "on"),
    ("toggled", "on"),
    ("off", "on"),
    ("loading", "busy"),
    ("inactive", "disabled"),
    ("enabled", "disabled"),
];
/// Seconds that each is behind a point that it follows: the eyes are there first, and the body comes last.
const EYES_BEHIND: f64 = 0.12;
const HEAD_BEHIND: f64 = 0.3;
const BODY_BEHIND: f64 = 0.55;
/// What a drawn thing gets on a screen when its file does not say it: a switch 200 wide, twice as sharp.
const PIXELS: f64 = 400.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    #[serde(default)]
    pub kind: Made,
    /// Empty only until `build` has looked at the kind, as `collision`.
    #[serde(default)]
    body: String,
    /// Left, top, width and height of what is fitted to an element of a page. Only a ui character has it.
    #[serde(rename = "box")]
    pub fitted: Option<[f64; 4]>,
    /// How many pixels its longer side gets on a screen at most. Decides how smooth its curves are.
    pub pixels: Option<f64>,
    #[serde(default)]
    pub origin: Point,
    #[serde(default = "one")]
    pub size: f64,
    #[serde(default = "thousand")]
    pub jump_speed: f64,
    #[serde(default = "one")]
    pub gravity: f64,
    /// For a mascot the size of what is drawn.
    #[serde(default)]
    pub collision: Point,
    #[serde(default)]
    pub shadow: Point,
    #[serde(default = "ink")]
    ink: String,
    dust: Option<String>,
    /// Extra width of the line around the whole silhouette.
    #[serde(default)]
    contour: f64,
}

/// What a character is made for.
#[derive(Deserialize, Default, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Made {
    /// Moves through a world and has every movement of a game.
    #[default]
    Game,
    /// Stands somewhere and plays clips.
    Mascot,
    /// A drawn thing in a page, such as a switch: still until something happens, without a ground or a shadow.
    Ui,
}

impl Made {
    fn word(self) -> &'static str {
        match self {
            Made::Game => "character for a game",
            Made::Mascot => "mascot",
            Made::Ui => "ui character",
        }
    }
}

fn one() -> f64 {
    1.0
}
fn thousand() -> f64 {
    1000.0
}
pub fn ink() -> String {
    "#3B1426".into()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegData {
    bones: [String; 3],
    ball: Point,
    bend: Option<f64>,
    phase: Option<f64>,
    lift: Option<f64>,
    roll: Option<f64>,
    toe: Option<f64>,
    heel: Option<f64>,
    run_phase: Option<f64>,
    run_lift: Option<f64>,
    run_roll: Option<f64>,
    run_toe: Option<f64>,
    run_heel: Option<f64>,
}

#[derive(Deserialize, Clone)]
struct LegPreset {
    bend: f64,
    phase: f64,
    lift: f64,
    roll: f64,
    toe: f64,
    heel: f64,
    run_phase: f64,
    run_lift: f64,
    run_roll: f64,
    run_toe: f64,
    run_heel: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChainData {
    bones: Vec<String>,
    tip: Point,
    #[serde(default = "stiffness")]
    stiffness: f64,
    #[serde(default = "damping")]
    damping: f64,
    #[serde(default = "drag")]
    drag: f64,
    #[serde(default = "limit")]
    limit: f64,
}

fn stiffness() -> f64 {
    150.0
}
fn damping() -> f64 {
    9.0
}
fn drag() -> f64 {
    0.3
}
fn limit() -> f64 {
    0.4
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartData {
    art: Option<String>,
    /// Only in a ui character: the point it turns and grows round, and the part or bone it hangs on.
    at: Option<Point>,
    on: Option<String>,
    bone: Option<String>,
    #[serde(default)]
    bones: Vec<String>,
    tip: Option<Point>,
    bends: Option<Vec<f64>>,
    blend: Option<Blend>,
    /// Width of the outline, for drawings from programs that cannot write data-line.
    line: Option<f64>,
    line_under: Option<String>,
    /// Meant to leave the body, such as a weapon that is thrown.
    #[serde(default)]
    loose: bool,
    #[serde(default)]
    shift: Point,
    #[serde(default = "white")]
    tint: Rgba,
}

fn white() -> Rgba {
    WHITE
}

#[derive(Deserialize)]
#[serde(untagged, expecting = "a number or a list of numbers")]
enum Blend {
    One(f64),
    Each(Vec<f64>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FaceData {
    bone: String,
    after: String,
    #[serde(default = "eye_travel")]
    eye_travel: Point,
    mouth_open: Option<String>,
    mouth_closed: Option<String>,
}

fn eye_travel() -> Point {
    [13.0, 11.0]
}

/// The names of the pictures an eye is made of, and where they go.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eye {
    pub eye: String,
    pub at: Point,
    pub iris: String,
    pub iris_at: Point,
    pub iris_pivot: Point,
    pub pupil: String,
    pub glint: String,
    #[serde(default = "one")]
    pub width: f64,
    pub lid: String,
    pub lid_low: String,
    pub lid_at: Point,
    #[serde(default = "lid_drop")]
    pub drop: f64,
    pub brow: String,
    pub brow_at: Point,
    #[serde(default)]
    pub brow_depth: Point,
    #[serde(default)]
    pub depth: Point,
    #[serde(default)]
    pub turn: f64,
    #[serde(default)]
    pub tilt: f64,
}

fn lid_drop() -> f64 {
    70.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacePart {
    pub at: Point,
    #[serde(default)]
    pub depth: Point,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    pub frames: Vec<String>,
    pub clips: Vec<String>,
    pub at: Point,
    #[serde(default)]
    pub start: f64,
    #[serde(default = "effect_step")]
    pub step: f64,
    #[serde(default)]
    pub turn: [f64; 2],
    #[serde(default = "grow")]
    pub grow: [f64; 2],
    #[serde(default, rename = "loop")]
    pub looped: bool,
}

fn effect_step() -> f64 {
    0.04
}
fn grow() -> [f64; 2] {
    [1.0; 2]
}

#[derive(Deserialize)]
struct Body {
    bones: Vec<String>,
    leg_length: f64,
    /// Only for a skeleton of any build, whose trunk has nothing to do with its legs.
    height: Option<f64>,
    lower: Vec<String>,
}

pub struct Bone {
    pub name: String,
    pub parent: Option<String>,
    /// In the drawing.
    pub at: Point,
}

/// Numbers of one way of stepping.
#[derive(serde::Serialize)]
pub struct Step {
    pub phase: f64,
    pub lift: f64,
    pub roll: f64,
    pub toe: f64,
    pub heel: f64,
}

pub struct Leg {
    pub name: String,
    pub bones: [String; 3],
    pub ball: Point,
    pub bend: f64,
    pub walk: Step,
    pub run: Step,
}

pub struct Chain {
    pub name: String,
    pub bones: Vec<String>,
    pub tip: Point,
    pub stiffness: f64,
    pub damping: f64,
    pub drag: f64,
    pub limit: f64,
}

/// A mesh that follows bones. Neighbours in the stack share one.
#[derive(Default)]
pub struct Skin {
    pub mesh: Mesh,
    /// Bone and one weight per point.
    pub weights: Vec<(String, Vec<f32>)>,
    pub parts: Vec<Piece>,
    /// What it fades with, from the outermost.
    pub fade: Vec<String>,
}

impl Skin {
    /// Nothing in it lies over something else in it.
    pub fn flat(&self) -> bool {
        matches!(&self.parts[..], [only] if only.shapes == 1)
    }
}

pub struct Face {
    pub bone: String,
    /// What the whole face fades with, from the outermost.
    pub fade: Vec<String>,
    /// How many skins lie behind it.
    pub below: usize,
    pub eye_travel: Point,
    pub mouth_open: Option<String>,
    pub mouth_closed: Option<String>,
    pub eyes: Section<Eye>,
    pub parts: Section<FacePart>,
}

/// Which points and triangles of a skin belong to which part.
pub struct Piece {
    pub part: String,
    pub role: Role,
    pub points: [usize; 2],
    pub triangles: [usize; 2],
    /// Coloured shapes in it.
    pub shapes: usize,
}

#[derive(Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Fill,
    Line,
    Contour,
}

/// Settings of a one-shot clip for the character script.
pub struct Action {
    pub fade_in: f64,
    pub fade_out: f64,
    pub hold: bool,
    pub air: bool,
    pub strike: Option<Strike>,
}

pub struct Strike {
    pub active: [f64; 2],
    /// When the next strike of the chain can be asked for, if the character says so itself.
    pub combo: Option<[f64; 2]>,
    /// x, y, width and height in the drawing.
    pub hit: [f64; 4],
}

/// What changes roles when the character faces left, instead of being seen in a mirror.
#[derive(Default)]
pub struct Sides {
    /// Bones that exchange their movement.
    pub bones: Vec<[String; 2]>,
    /// A part, and the one that is drawn in its place.
    pub parts: Vec<(String, Option<String>)>,
    /// Bones and parts that exchange how much of them is seen.
    pub fades: Vec<[String; 2]>,
}

pub struct Built {
    pub character: Character,
    pub bones: Vec<Bone>,
    pub atlas: Atlas,
    pub shadow: Mesh,
    /// What it fades with, which is all that carries the whole character.
    pub shadow_fade: Vec<String>,
    pub skins: Vec<Skin>,
    /// Parts of the drawing that move as one piece, for the face and the effects.
    pub pictures: Section<Mesh>,
    /// Those of a single shape.
    pub flat: Vec<String>,
    pub face: Option<Face>,
    pub effects: Section<Effect>,
    /// A small SVG document.
    pub dust: Option<String>,
    pub legs: Vec<Leg>,
    pub chains: Vec<Chain>,
    pub channels: Vec<Channel>,
    /// Walk and run, with their speeds. A mascot has none.
    pub gaits: Option<[(Gait, f64); 2]>,
    pub clips: Vec<(clips::Clip, Option<Action>)>,
    /// What holds for as long as something is true, in the order of the file, each with the seconds of its fade.
    pub states: Vec<(clips::Clip, f64)>,
    /// An event and the clip that answers it, several of one event in turn.
    pub on: Vec<[String; 2]>,
    /// Coming into view is answered each time, and not once.
    pub seen_again: bool,
    /// The numbers that pick the moment in a clip, in the order of the file.
    pub values: Vec<Value>,
    pub follow: Option<Follow>,
    pub lower: Vec<String>,
    pub sides: Sides,
    /// What each clip does without the character file saying so: clip, channel, and how the file would write it.
    pub built_in: Vec<[String; 3]>,
    /// What can be built and still looks like an oversight in the drawing.
    pub hints: Vec<Problem>,
    pub parts: Vec<PartOnBones>,
    /// Where the character file begins to speak of a clip.
    pub clip_lines: Vec<(String, usize)>,
}

/// A number from 0 to 1 that picks the moment in a clip.
pub struct Value {
    pub name: String,
    pub clip: String,
    /// Seconds that a number which jumps is behind.
    pub ease: f64,
    /// Where it stays with reduced motion.
    pub still: Option<f64>,
}

/// What goes after a point.
pub struct Follow {
    pub from: Point,
    pub reach: f64,
    /// Seconds without movement until it looks ahead again.
    pub forget: f64,
    pub moves: Vec<FollowMove>,
}

pub struct FollowMove {
    pub channel: String,
    /// How far at the right and at the bottom.
    pub most: Point,
    /// Seconds that it is behind.
    pub delay: f64,
}

/// A part of the body, as `[parts]` has it.
pub struct PartOnBones {
    pub name: String,
    /// The group of the drawing it shows.
    pub art: String,
    pub bones: Vec<String>,
    /// It may leave the body.
    pub loose: bool,
}

type Sections<'a> = Section<Section<Entry<'a>>>;

fn sections<'a>(table: &DeTable<'a>, source: Source<'a>, log: &mut Log) -> Sections<'a> {
    let mut out = vec![];
    for (name, entry) in section(table, source) {
        let Some(inner) = entry.table() else {
            let text = format!("\"{name}\" stands outside any [section]");
            log.add(entry.at, text);
            continue;
        };
        // [clip.wave], [state.hover] and [value.scroll] are tables in a table.
        let what = match &name[..] {
            "clip" => Some("own clips"),
            "state" => Some("states"),
            "value" => Some("values"),
            _ => None,
        };
        if let Some(what) = what {
            for (own, entry) in inner {
                match entry.table() {
                    Some(t) => out.push((format!("{name}.{own}"), t)),
                    None => log.add(entry.at, format!("{what} are written as [{name}.name]")),
                }
            }
        } else {
            out.push((name, inner));
        }
    }
    out
}

fn find<'s, T>(list: &'s [(String, T)], name: &str) -> Option<&'s T> {
    list.iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

struct Checked {
    character: Character,
    body: Body,
    presets: Section<LegPreset>,
    bones: Vec<Bone>,
    legs: Section<LegData>,
    chains: Section<ChainData>,
    parts: Section<PartData>,
    face: Option<FaceData>,
    eyes: Section<Eye>,
    face_parts: Section<FacePart>,
    effects: Section<Effect>,
    sides: Sides,
    paths: Paths,
}

/// What each bone and each part rides on, from the outermost, with its own name at the end.
type Paths = HashMap<String, Vec<String>>;

struct Checker<'a, 'l> {
    data: &'l Sections<'a>,
    source: Source<'a>,
    log: &'l mut Log,
    bones: Vec<Bone>,
    /// Only of a ui character, whose parts can hang on parts.
    paths: Paths,
}

pub fn build<'a>(
    table: &DeTable<'a>,
    source: Source<'a>,
    doc: &'a roxmltree::Document<'a>,
    drawing: Source<'a>,
    log: &mut Log,
) -> Option<Built> {
    let data = sections(table, source, log);
    let mut character: Character = {
        let Some(entry) = section(table, source)
            .into_iter()
            .find(|(n, _)| n == "character")
        else {
            check_section_names(&data, Made::Game, source, log);
            log.add(source.whole(), "section [character] is missing");
            return None;
        };
        let character: Option<Character> = check(&entry.1, "[character]", log);
        let made = character.as_ref().map_or(Made::Game, |c| c.kind);
        check_section_names(&data, made, source, log);
        let settings = find(&data, "character")?;
        let needed: &[&str] = match made {
            Made::Game => &["origin", "shadow", "body", "collision"],
            Made::Mascot => &["origin", "shadow"],
            Made::Ui => &["box"],
        };
        for (name, entry) in settings {
            let why = match made {
                Made::Ui if FROM_THE_BOX.contains(&&name[..]) => {
                    "a ui character does not stand anywhere, its box says enough. Leave it out"
                }
                Made::Ui if name == "dust" => "nothing in a ui character raises dust, leave it out",
                Made::Mascot if FOR_A_GAME.contains(&&name[..]) => {
                    "only a character for a game has it, leave it out of a mascot"
                }
                Made::Game | Made::Mascot if name == "box" || name == "pixels" => {
                    "only a character with kind = \"ui\" has it"
                }
                _ => continue,
            };
            log.add(entry.at, format!("[character] {name}: {why}"));
        }
        let missing = needed.iter().find(|n| find(settings, n).is_none());
        if let (Some(name), Some(_)) = (missing, &character) {
            log.add(entry.1.at, format!("[character]: missing \"{name}\""));
            return None;
        }
        let mut character = character?;
        if let (Some([x, y, w, h]), Made::Ui) = (character.fitted, made) {
            if !(w > 0.0 && h > 0.0) {
                let at = find(settings, "box").map_or(entry.1.at, |e| e.at);
                log.add(
                    at,
                    "[character] box: its width and its height have to be above 0",
                );
                return None;
            }
            if character
                .pixels
                .is_some_and(|n| !(50.0..=4000.0).contains(&n))
            {
                let at = find(settings, "pixels").map_or(entry.1.at, |e| e.at);
                log.add(at, "[character] pixels: has to be from 50 to 4000");
            }
            // As it stands in a game: on the middle of its lower edge.
            character.origin = [x + w / 2.0, y + h];
            character.collision = [w, h];
        }
        character
    };
    if character.body.is_empty() && character.kind != Made::Game {
        character.body = OWN.into();
    }
    let Some((_, preset_source)) = BODIES.iter().copied().find(|b| b.0 == character.body) else {
        let at = find(&data, "character").and_then(|c| find(c, "body"));
        let text = format!(
            "[character] body: \"{}\" is not a body type, use two_legs, four_legs or own",
            character.body
        );
        log.add(at?.at, text);
        return None;
    };
    let preset_table = DeTable::parse(preset_source.text).expect("the presets are tested");
    let mut preset = sections(preset_table.get_ref(), preset_source, log);

    let grain = (0.6 / character.size.max(0.05)).max(1.0);
    let fine = match character.fitted {
        Some([_, _, w, h]) => Fine::fitted(w.max(h), character.pixels.unwrap_or(PIXELS)),
        None => Fine {
            curve: grain,
            rim: grain,
            cell: CELL,
            step: 0.0,
        },
    };
    let drawing = Drawing::new(doc, drawing, fine.curve, log);
    let mut checker = Checker {
        data: &data,
        source,
        log,
        bones: vec![],
        paths: Paths::new(),
    };
    let mut checked = checker.run(character, &preset_table, preset_source, &drawing)?;
    if !log.0.is_empty() {
        return None;
    }
    if checked.character.body == OWN {
        for (_, motions) in &mut preset {
            *motions = std::mem::take(motions)
                .into_iter()
                .flat_map(|(channel, entry)| {
                    let names = checked.own_names(&channel).into_iter();
                    names.map(move |name| (name, entry.clone()))
                })
                .collect();
        }
        let lower = checked.body.lower.iter();
        checked.body.lower = lower.flat_map(|c| checked.own_names(c)).collect();
    }
    if checked.character.kind == Made::Ui {
        // Nothing breathes or blinks unless its file says so.
        preset.clear();
    }
    assemble(checked, &data, &preset, source, &drawing, &fine, log)
}

/// How finely it is drawn. Drawings of characters all have about the same size, and those for a page any.
struct Fine {
    /// Against the usual gap between a curve and its lines, and against the usual width of the soft rim.
    curve: f64,
    rim: f64,
    /// Size of the squares that bend, in drawing units.
    cell: f64,
    /// How far an edge may move to do with fewer points, or 0 to keep them all.
    step: f64,
}

impl Fine {
    /// For a box with this longer side, shown in so many pixels. There an edge is off by a quarter of one. A rim, of which
    /// only the first pixel is seen, is wide enough from 24 pixels on.
    fn fitted(long: f64, pixels: f64) -> Fine {
        Fine {
            curve: long / pixels / 100.0 / TOLERANCE,
            rim: long / 24.0 / RIM,
            cell: long / 60.0,
            step: long / pixels / 4.0,
        }
    }

    /// The same layers with as few points as this fineness allows.
    fn thin(&self, mut layers: Vec<Layer>) -> Vec<Layer> {
        if self.step > 0.0 {
            for area in layers.iter_mut().flat_map(|l| &mut l.areas) {
                area.iter_mut()
                    .for_each(|ring| *ring = thin(ring, self.step));
                // Without its outer ring nothing is left of an area.
                let outer = area.first().is_some_and(|ring| ring.len() > 2);
                area.retain(|ring| outer && ring.len() > 2);
            }
            layers
                .iter_mut()
                .for_each(|l| l.areas.retain(|a| !a.is_empty()));
        }
        layers
    }
}

fn check_section_names(data: &Sections, made: Made, source: Source, log: &mut Log) {
    let word = made.word();
    for (name, entries) in data {
        let at = entries.first().map_or(source.whole(), |(_, e)| e.at);
        let of_a_game = LOCOMOTION.contains(&&name[..]) && name != "idle" || is_action(name);
        if made != Made::Game && of_a_game {
            log.add(at, format!("[{name}]: a {word} has [idle] and clips of its own, which are written as [clip.name]"));
            continue;
        }
        if made == Made::Game && name == "on" {
            log.add(at, format!("[on]: a {word} has no reactions yet. They are for kind = \"mascot\" and kind = \"ui\""));
            continue;
        }
        if made == Made::Game && name == "follow" {
            log.add(at, format!("[follow]: a {word} follows when the game says look_to(point), without a word in its file. The section is for kind = \"mascot\" and kind = \"ui\""));
            continue;
        }
        if made == Made::Ui && NOT_IN_UI.contains(&&name[..]) {
            log.add(at, format!("[{name}]: a {word} has no such section"));
            continue;
        }
        let is_word = |own: &str| {
            own.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !own.starts_with(|c: char| c.is_ascii_digit())
                && !own.is_empty()
        };
        if let Some(own) = clips::state(name) {
            if made == Made::Game {
                let text = format!(
                    "[{name}]: a {word} has no states yet. They are for kind = \"mascot\" and kind = \"ui\""
                );
                log.add(at, text);
            } else if !is_word(own) {
                let text = format!("[{name}]: \"{own}\" cannot be the name of a state");
                log.add(at, text);
            }
        } else if let Some(own) = name.strip_prefix("value.") {
            if made == Made::Game {
                let text = format!(
                    "[{name}]: a {word} has no values yet. They are for kind = \"mascot\" and kind = \"ui\""
                );
                log.add(at, text);
            } else if !is_word(own) {
                let text = format!("[{name}]: \"{own}\" cannot be the name of a value");
                log.add(at, text);
            }
        } else if let Some(own) = name.strip_prefix("clip.") {
            if !is_word(own) || clips::is_reserved(own) {
                log.add(
                    at,
                    format!("[{name}]: \"{own}\" cannot be the name of an own clip"),
                );
            } else if find(data, own).is_some() {
                let text = format!("[{name}] and [{own}] are the same clip, keep one of them");
                log.add(at, text);
            }
        } else if let Some(number) = strike_number(name) {
            let before = match number {
                2 => continue,
                _ => format!("attack{}", number - 1),
            };
            if find(data, &before).is_none() {
                log.add(at, format!("[{name}] needs [{before}] before it"));
            }
        } else if !SECTIONS.contains(&&name[..])
            && !LOCOMOTION.contains(&&name[..])
            && !is_action(name)
        {
            log.add(
                at,
                format!(
                    "[{name}] is not a known section, own clips are written as [clip.name]{}",
                    nearest(
                        name,
                        SECTIONS
                            .into_iter()
                            .chain(LOCOMOTION)
                            .chain(ACTIONS)
                            .chain(HELD)
                    )
                ),
            );
        }
    }
    let body = find(data, "character").and_then(|c| find(c, "body"));
    let own = match body {
        Some(body) => read::<String>(body).as_deref() == Some(OWN),
        None => made != Made::Game,
    };
    for name in ["bones", "legs", "parts"] {
        let free = own && name == "legs" || made == Made::Ui && name == "bones";
        if find(data, name).is_none() && !free {
            log.add(source.whole(), format!("section [{name}] is missing"));
        }
    }
}

impl Checked {
    /// What "trunk", "head" and "feet" in the poses for any build are called in this skeleton.
    fn own_names(&self, channel: &str) -> Vec<String> {
        let (who, rest) = channel.split_at(channel.find('.').unwrap_or(channel.len()));
        match who {
            "trunk" => {
                let trunk = self.bones.iter().find(|b| b.parent.is_some());
                trunk.iter().map(|b| b.name.clone() + rest).collect()
            }
            "feet" => self.legs.iter().map(|(id, _)| id.clone() + rest).collect(),
            "head" if !self.bones.iter().any(|b| b.name == "head") => vec![],
            _ => vec![channel.into()],
        }
    }
}

impl<'a> Checker<'a, '_> {
    /// In a skeleton of any build nothing else says which bone hangs on which.
    fn linked(&mut self, at: At, what: &str, list: &[String]) {
        for pair in list.windows(2) {
            let joint = |name: &String| self.bones.iter().find(|b| b.name == *name);
            let (Some(a), Some(b)) = (joint(&pair[0]), joint(&pair[1])) else {
                continue;
            };
            let problem = if b.parent.as_ref() != Some(&a.name) {
                format!("bone \"{}\" has to hang on \"{}\"", b.name, a.name)
            } else if a.at == b.at {
                let (a, b) = (&a.name, &b.name);
                format!("the joints of \"{a}\" and \"{b}\" lie on the same point")
            } else {
                continue;
            };
            self.log.add(at, format!("{what}: {problem}"));
        }
    }

    /// Only root stands alone, and a trunk on it carries the rest.
    fn own_skeleton(&mut self) {
        let written = find(self.data, "bones").and_then(|b| b.first());
        let Some(at) = written.map(|(_, e)| e.at) else {
            return;
        };
        let place = |name: &str| {
            let entry = find(self.data, "bones").and_then(|b| find(b, name));
            entry.map_or(at, |e| e.at)
        };
        let mut problems = vec![];
        for bone in &self.bones {
            match &bone.parent {
                Some(_) if bone.name == "root" => {
                    problems.push((
                        place("root"),
                        "bone \"root\" cannot hang on a bone, write \"\" for its parent".into(),
                    ));
                }
                None if bone.name != "root" => {
                    let text = format!("bone \"{}\" hangs on nothing, only root does", bone.name);
                    problems.push((place(&bone.name), text));
                }
                _ => {}
            }
        }
        if self.bones.len() == 1 {
            let text = "an own body needs a trunk: a bone with the parent \"root\", which carries the others";
            problems.push((at, text.into()));
        }
        for (at, text) in problems {
            self.log.add(at, text);
        }
    }

    /// The bones of a ui character: root in the middle of the box, those of [bones], and one for each part with a point
    /// `at`. A part that does not move by itself goes with what it hangs on. All in an order in which a bone comes after
    /// the one that carries it, whatever the order of the file.
    fn pivots(&mut self, middle: Point) -> Vec<(String, At<'a>, PartData)> {
        type Hung<'a> = (String, At<'a>, Option<Point>, String);
        let mut hung: Vec<Hung> = vec![];
        let or_root = |on: Option<String>| on.filter(|on| !on.is_empty()).unwrap_or("root".into());
        for (id, at, (parent, joint)) in self.entries::<(String, Point)>("bones") {
            hung.push((id, at, Some(joint), or_root(Some(parent))));
        }
        let mut parts = self.entries::<PartData>("parts");
        for (id, at, part) in &mut parts {
            let bends = part.bone.is_some() || !part.bones.is_empty();
            let problem = if bends && (part.at.is_some() || part.on.is_some()) {
                "it has a bone already, which says where it turns. Leave out at and on"
            } else if !bends && hung.iter().any(|h| h.0 == *id) {
                "a bone has the same name. Give the part another one"
            } else {
                ""
            };
            if !problem.is_empty() {
                self.log.add(*at, format!("[parts] {id}: {problem}"));
            } else if !bends {
                hung.push((id.clone(), *at, part.at, or_root(part.on.take())));
            }
        }
        if let Some((_, at, ..)) = hung.iter().find(|h| h.0 == "root") {
            let text = "\"root\" is made for you, in the middle of the box. Use another name";
            self.log.add(*at, text);
            return parts;
        }
        for (id, at, _, on) in &hung {
            if on != "root" && !hung.iter().any(|h| h.0 == *on) {
                let near = nearest(on, hung.iter().map(|h| &h.0[..]).chain(["root"]));
                let text = format!(
                    "\"{id}\" hangs on \"{on}\", which is no bone and no part in one piece{near}"
                );
                self.log.add(*at, text);
                return parts;
            }
        }
        self.bones.push(Bone {
            name: "root".into(),
            parent: None,
            at: middle,
        });
        // What each name moves with: its own bone, or that of what carries it.
        let mut with: HashMap<String, String> = HashMap::from([("root".into(), "root".into())]);
        while !hung.is_empty() {
            let Some(next) = hung.iter().position(|h| with.contains_key(&h.3)) else {
                let names: Vec<&str> = hung.iter().map(|h| &h.0[..]).collect();
                let text = format!("{} hang on each other in a circle", names.join(", "));
                self.log.add(hung[0].1, text);
                return parts;
            };
            let (id, _, joint, on) = hung.remove(next);
            let parent = with[&on].clone();
            let below = self.paths.get(&on).cloned().unwrap_or(vec![on]);
            let path = below.into_iter().chain([id.clone()]).collect();
            self.paths.insert(id.clone(), path);
            let own = joint.map(|at| {
                self.bones.push(Bone {
                    name: id.clone(),
                    parent: Some(parent.clone()),
                    at,
                });
                id.clone()
            });
            with.insert(id, own.unwrap_or(parent));
        }
        for (id, _, part) in &mut parts {
            if part.bone.is_none() && part.bones.is_empty() {
                part.bone = with.get(id).cloned();
            }
        }
        parts
    }

    fn entries<T: serde::de::DeserializeOwned>(
        &mut self,
        section: &str,
    ) -> Vec<(String, At<'a>, T)> {
        let mut out = vec![];
        for (id, entry) in find(self.data, section).into_iter().flatten() {
            if let Some(v) = check(entry, &format!("[{section}] {id}"), self.log) {
                out.push((id.clone(), entry.at, v));
            }
        }
        out
    }

    fn bones_exist(&mut self, at: At, what: &str, list: &[String]) {
        if list.is_empty() {
            self.log.add(at, format!("{what}: bones is empty"));
        }
        for id in list {
            if !self.bones.iter().any(|b| b.name == *id) {
                let near = nearest(id, self.bones.iter().map(|b| &b.name[..]));
                let text = format!("{what}: bone \"{id}\" does not exist{near}");
                self.log.add(at, text);
            }
        }
    }

    fn run(
        &mut self,
        character: Character,
        preset: &toml::Spanned<DeTable<'a>>,
        preset_source: Source<'a>,
        drawing: &Drawing,
    ) -> Option<Checked> {
        let preset = section(preset.get_ref(), preset_source);
        let body_entry = find(&preset, "body")?;
        let body: Body = read(body_entry).expect("the presets are tested");
        let mut presets: Section<LegPreset> = find(&body_entry.table()?, "legs")?
            .table()?
            .iter()
            .map(|(id, e)| (id.clone(), read(e).expect("the presets are tested")))
            .collect();
        let whole = self.source.whole();
        let kind = &character.body;
        let made = character.kind;
        let ui = character.fitted.filter(|_| made == Made::Ui);
        let ready = ui.map(|[x, y, w, h]| self.pivots([x + w / 2.0, y + h / 2.0]));

        let bones = match ui {
            Some(_) => vec![],
            None => self.entries::<(String, Point)>("bones"),
        };
        for (id, at, (parent, joint)) in bones {
            if !parent.is_empty() && !self.bones.iter().any(|b| b.name == parent) {
                let text =
                    format!("bone \"{id}\": parent \"{parent}\" is missing or listed after it");
                self.log.add(at, text);
            }
            self.bones.push(Bone {
                name: id,
                parent: (!parent.is_empty()).then_some(parent),
                at: joint,
            });
        }
        for id in &body.bones {
            if !self.bones.iter().any(|b| b.name == *id) {
                let text = format!("bone \"{id}\" is missing, every {kind} character needs it");
                self.log.add(whole, text);
            }
        }

        let own = *kind == OWN;
        if own {
            if ui.is_none() {
                self.own_skeleton();
            }
            let feet = presets.remove(0).1;
            let legs = find(self.data, "legs").into_iter().flatten().enumerate();
            presets = legs
                .map(|(i, (id, _))| {
                    let half = 0.5 * (i % 2) as f64;
                    let leg = LegPreset {
                        phase: half,
                        run_phase: half,
                        ..feet.clone()
                    };
                    (id.clone(), leg)
                })
                .collect();
        }
        let mut legs = vec![];
        let names: Vec<&str> = presets.iter().map(|(n, _)| &n[..]).collect();
        for (id, at, leg) in self.entries::<LegData>("legs") {
            if !names.contains(&&id[..]) {
                let text = format!("[legs] \"{id}\" is not a leg of a {kind} body");
                self.log.add(at, text);
                continue;
            }
            let what = format!("[legs] {id}");
            self.bones_exist(at, &what, &leg.bones);
            if own {
                self.linked(at, &what, &leg.bones);
                if self.bones.iter().any(|b| b.name == id) {
                    let text = format!("{what} has the same name as a bone");
                    self.log.add(at, text);
                }
            }
            legs.push((id, leg));
        }
        for id in &names {
            if find(self.data, "legs").is_some_and(|l| find(l, id).is_none()) {
                let has = names.join(", ");
                let text = format!("[legs] \"{id}\" is missing, a {kind} body has {has}");
                self.log.add(whole, text);
            }
        }

        for (id, leg) in find(self.data, "legs").into_iter().flatten() {
            let settings = leg.table().unwrap_or_default().into_iter();
            for (name, entry) in settings.filter(|_| made == Made::Mascot) {
                if !FOR_STANDING.contains(&&name[..]) {
                    let text =
                        format!("[legs] {id}: \"{name}\" is for walking, leave it out of a mascot");
                    self.log.add(entry.at, text);
                }
            }
        }

        let mut chains = vec![];
        for (id, at, chain) in self.entries::<ChainData>("chains") {
            if self.bones.iter().any(|b| b.name == id) {
                self.log
                    .add(at, format!("[chains] \"{id}\" has the same name as a bone"));
            }
            let what = format!("[chains] {id}");
            self.bones_exist(at, &what, &chain.bones);
            if own {
                self.linked(at, &what, &chain.bones);
            }
            chains.push((id, chain));
        }

        let mut parts = vec![];
        let written = ready.unwrap_or_else(|| self.entries::<PartData>("parts"));
        for (id, at, part) in written {
            if ui.is_none() && (part.at.is_some() || part.on.is_some()) {
                let text = format!(
                    "[parts] {id}: at and on are only for a character with kind = \"ui\". Give the part a bone"
                );
                self.log.add(at, text);
            }
            self.part(at, &id, &part, drawing);
            parts.push((id, part));
        }
        let eyes = self.eyes(drawing);
        let mut face_parts = vec![];
        for (id, at, part) in self.entries::<FacePart>("face_parts") {
            self.art(at, &format!("[face_parts] {id}"), &id, drawing);
            face_parts.push((id, part));
        }
        let face = self.face();
        let effects = self.effects(made, drawing);
        let sides = self.sides();
        if let Some(dust) = &character.dust {
            let at = find(self.data, "character").and_then(|c| find(c, "dust"));
            self.art(
                at.map_or(whole, |e| e.at),
                "[character] dust",
                dust,
                drawing,
            );
        }
        if color(&character.ink).is_none() {
            let at = find(self.data, "character").and_then(|c| find(c, "ink"));
            let text = format!("[character] ink: \"{}\" is not a colour", character.ink);
            self.log.add(at.map_or(whole, |e| e.at), text);
        }
        Some(Checked {
            character,
            body,
            presets,
            bones: std::mem::take(&mut self.bones),
            legs,
            chains,
            parts,
            face,
            eyes,
            face_parts,
            effects,
            sides,
            paths: std::mem::take(&mut self.paths),
        })
    }

    fn sides(&mut self) -> Sides {
        let mut out = Sides::default();
        let mut seen: Vec<String> = vec![];
        for (id, at, other) in self.entries::<String>("facing_left") {
            let what = format!("[facing_left] {id}");
            let bone = |name: &str| self.bones.iter().any(|b| b.name == name);
            let part = |name: &str| {
                ["parts", "face_parts", "eyes"]
                    .iter()
                    .any(|s| find(self.data, s).is_some_and(|s| find(s, name).is_some()))
            };
            let leg = |name: &String| {
                let legs = find(self.data, "legs").into_iter().flatten();
                legs.filter_map(|(_, e)| read::<LegData>(e))
                    .any(|l| l.bones.contains(name))
            };
            let names = [&id, &other].map(String::clone);
            let problem = if let Some(name) = names.iter().find(|n| seen.contains(n)) {
                format!("\"{name}\" is already part of another pair")
            } else if id == other {
                "a name cannot stand for itself".into()
            } else if let Some(name) = names.iter().find(|n| leg(n)) {
                format!("\"{name}\" belongs to a leg, and legs step by themselves")
            } else if !bone(&id) && !part(&id) {
                "no such bone, part, face part or eye".into()
            } else if other.is_empty() && !part(&id) {
                "only a part can be left out, a bone needs another bone".into()
            } else if !other.is_empty() && !bone(&other) && !part(&other) {
                format!("\"{other}\" is no bone, part, face part or eye")
            } else if !other.is_empty()
                && !(bone(&id) && bone(&other))
                && !(part(&id) && part(&other))
            {
                format!("\"{id}\" and \"{other}\" have to be two bones or two parts")
            } else {
                String::new()
            };
            if !problem.is_empty() {
                self.log.add(at, format!("{what}: {problem}"));
                continue;
            }
            if bone(&id) && bone(&other) {
                out.bones.push(names.clone());
            }
            if part(&id) && (other.is_empty() || part(&other)) {
                let other = (!other.is_empty()).then_some(other);
                // The other one shows when this one does, so nothing else may switch it.
                let show = other.as_ref().map(|o| format!("{o}.show"));
                for (section, entries) in self.data {
                    let set = entries.iter().find(|e| Some(&e.0) == show.as_ref());
                    if let Some((name, entry)) = set {
                        let text = format!(
                            "[{section}] {name}: it follows \"{id}.show\", see [facing_left]"
                        );
                        self.log.add(entry.at, text);
                    }
                }
                out.parts.push((id, other));
            }
            seen.extend(names.into_iter().filter(|n| !n.is_empty()));
        }
        out
    }

    fn art(&mut self, at: At, what: &str, art: &str, drawing: &Drawing) {
        if !drawing.has(art) {
            let near = nearest(art, drawing.names());
            let text = format!("{what}: the drawing has no <g id=\"{art}\">{near}");
            self.log.add(at, text);
        }
    }

    fn eyes(&mut self, drawing: &Drawing) -> Section<Eye> {
        let mut out = vec![];
        for (id, at, e) in self.entries::<Eye>("eyes") {
            for art in [
                &e.eye, &e.iris, &e.pupil, &e.glint, &e.lid, &e.lid_low, &e.brow,
            ] {
                self.art(at, &format!("[eyes] {id}"), art, drawing);
            }
            out.push((id, e));
        }
        out
    }

    fn face(&mut self) -> Option<FaceData> {
        let written = find(self.data, "face").and_then(|f| f.first());
        let Some((_, first)) = written else {
            for section in ["eyes", "face_parts"] {
                if let Some((_, e)) = find(self.data, section).and_then(|s| s.first()) {
                    self.log
                        .add(e.at, format!("[{section}] needs a section [face]"));
                }
            }
            return None;
        };
        let whole = find(self.data, "face").unwrap();
        let face: FaceData = check_section(whole, first.at, "[face]", self.log)?;
        let at = |key: &str| find(whole, key).map_or(first.at, |e| e.at);
        self.bones_exist(at("bone"), "[face]", std::slice::from_ref(&face.bone));
        let holds = |section: &str, id: &String| {
            find(self.data, section).is_some_and(|s| find(s, id).is_some())
        };
        if !holds("parts", &face.after) {
            let text = format!("[face] after: \"{}\" is not in [parts]", face.after);
            self.log.add(at("after"), text);
        }
        for (key, mouth) in [
            ("mouth_open", &face.mouth_open),
            ("mouth_closed", &face.mouth_closed),
        ] {
            if let Some(id) = mouth.as_ref().filter(|id| !holds("face_parts", id)) {
                let text = format!("[face] {key}: \"{id}\" is not in [face_parts]");
                self.log.add(at(key), text);
            }
        }
        Some(face)
    }

    fn effects(&mut self, made: Made, drawing: &Drawing) -> Section<Effect> {
        let mut out = vec![];
        for (id, at, e) in self.entries::<Effect>("effects") {
            let what = format!("[effects] {id}");
            for art in &e.frames {
                self.art(at, &what, art, drawing);
            }
            if e.frames.is_empty() {
                self.log.add(
                    at,
                    format!("{what}: frames needs at least one part of the drawing"),
                );
            }
            for clip in &e.clips {
                let own = find(self.data, &format!("clip.{clip}")).is_some()
                    || strike_number(clip).is_some() && find(self.data, clip).is_some();
                let built_in = ACTIONS.contains(&&clip[..]) || HELD.contains(&&clip[..]);
                if made != Made::Game && !own {
                    let text = format!("{what}: this {} has no [clip.{clip}]", made.word());
                    self.log.add(at, text);
                } else if clip != "hit" && !built_in && !own {
                    let text = format!("{what}: \"{clip}\" is not a one-shot clip, nor \"hit\"");
                    self.log.add(at, text);
                }
            }
            if e.step <= 0.0 {
                self.log.add(at, format!("{what}: step must be above 0"));
            }
            out.push((id, e));
        }
        out
    }

    fn part(&mut self, at: At, id: &str, part: &PartData, drawing: &Drawing) {
        let what = format!("[parts] {id}");
        let art = part.art.as_deref().unwrap_or(id);
        self.art(at, &what, art, drawing);
        if let Some(other) = &part.line_under
            && find(self.data, "parts").is_none_or(|p| find(p, other).is_none())
        {
            let text = format!("{what}: line_under \"{other}\" is not in [parts]");
            self.log.add(at, text);
        }
        if let Some(bone) = &part.bone {
            if !part.bones.is_empty() {
                self.log.add(
                    at,
                    format!("{what}: give either bone = \"...\" or bones = [...]"),
                );
            }
            self.bones_exist(at, &what, std::slice::from_ref(bone));
            return;
        }
        if part.bones.is_empty() {
            self.log.add(
                at,
                format!("{what}: give either bone = \"...\" or bones = [...]"),
            );
            return;
        }
        self.bones_exist(at, &what, &part.bones);
        let joints = part.bones.len() - 1;
        match (&part.bends, part.tip, &part.blend) {
            (Some(_), Some(_), _) | (None, None, _) => self.log.add(
                at,
                format!(
                    "{what}: a part with bones = [...] needs tip = [x, y], or bends = [y, ...] for limbs drawn upright"
                ),
            ),
            (None, Some(_), Some(Blend::One(_))) => {}
            (None, Some(_), _) => self
                .log
                .add(at, format!("{what}: blend must be one number")),
            (Some(bends), None, Some(Blend::Each(blend)))
                if bends.len() == joints && blend.len() == joints => {}
            (Some(_), None, _) => self.log.add(
                at,
                format!("{what}: bends and blend need {joints} numbers each, one per joint between its bones"),
            ),
        }
    }
}

// --- putting it together -----------------------------------------------------

fn assemble<'a>(
    mut c: Checked,
    data: &Sections<'a>,
    preset: &Sections<'a>,
    source: Source<'a>,
    drawing: &Drawing,
    fine: &Fine,
    log: &mut Log,
) -> Option<Built> {
    let made = c.character.kind;
    let ui = made == Made::Ui;
    let joints: HashMap<&str, Point> = c.bones.iter().map(|b| (&b.name[..], b.at)).collect();
    let mut atlas = Atlas::default();
    if ui {
        // How wide it has to be is known only when all colours are.
        let mut trial = Atlas::default();
        let mut quiet = Log::default();
        skins(&c, data, &joints, drawing, fine, &mut trial, &mut quiet);
        pictures(&c, drawing, fine, &mut trial, &mut quiet);
        atlas = trial.small();
    }
    let shadow = match ui {
        true => Mesh::default(),
        // Without any width it would be a ring of nothing, whose rim has no direction.
        false if c.character.shadow.contains(&0.0) => Mesh::default(),
        false => shadow(c.character.shadow, fine.rim, &mut atlas),
    };
    let (skins, below) = skins(&c, data, &joints, drawing, fine, &mut atlas, log);
    if made == Made::Mascot {
        c.character.collision = drawn(&skins, c.character.origin);
    }
    let (pictures, flat) = pictures(&c, drawing, fine, &mut atlas, log);
    let dust = c.character.dust.as_ref();
    let dust = dust.and_then(|part| drawing.standalone(part, log));

    let length: f64 = c
        .legs
        .iter()
        .map(|(_, leg)| leg.ball[1] - joints[&leg.bones[0][..]][1])
        .sum::<f64>()
        / c.legs.len().max(1) as f64;
    let leg_scale = length / c.body.leg_length;
    let height = c.body.height.map(|h| c.character.collision[1] / h);
    let body_scale = height.unwrap_or(leg_scale);
    // Without legs the step is only a measure of speed, and follows the size of the body.
    let leg_scale = if c.legs.is_empty() {
        body_scale
    } else {
        leg_scale
    };
    let mut channels = channels_of(&c);
    let faded = fading(data, &c, &channels);
    c.sides.fades = twins(&c.sides, &faded);
    channels.extend(faded.iter().map(|id| Channel {
        name: format!("{id}.{OPACITY}"),
        kind: Kind::Fade,
        target: id.clone(),
        property: OPACITY,
        size: 1,
        rest: [1.0, 0.0],
    }));
    let chain_bones: Vec<_> = c
        .chains
        .iter()
        .map(|(id, chain)| (id.clone(), chain.bones.clone()))
        .collect();
    rest(data, &chain_bones, &mut channels, log);
    let twin = |name: &str| {
        let mut twins = c.sides.parts.iter().filter_map(|(_, b)| b.as_ref());
        twins.any(|b| name.strip_suffix(".show") == Some(b))
    };
    for channel in channels.iter_mut().filter(|c| twin(&c.name)) {
        channel.rest = [0.0; 2];
    }

    let mut merged: Section<Section<Motion>> = vec![];
    let own = data.iter().filter(|(n, _)| n.starts_with("clip."));
    let held = HELD
        .iter()
        .filter(|h| find(data, &format!("clip.{h}")).is_none());
    let mut strikes: Vec<(u32, &str)> = data
        .iter()
        .filter_map(|(n, _)| Some((strike_number(n)?, &n[..])))
        .collect();
    strikes.sort_unstable();
    let names = LOCOMOTION.iter().chain(&ACTIONS).chain(held).copied();
    let names = names.chain(strikes.iter().map(|s| s.1));
    let names = names.filter(|name| made == Made::Game || *name == "idle");
    let states = data.iter().filter(|(n, _)| clips::state(n).is_some());
    for clip in names.chain(own.chain(states).map(|(n, _)| &n[..])) {
        let mine = find(data, clip);
        let theirs = find(preset, clip);
        if ACTIONS.contains(&clip) && mine.is_none_or(|m| m.is_empty()) && theirs.is_none() {
            continue;
        }
        let motions = merge(
            clip,
            mine,
            theirs,
            data,
            if ui { &[] } else { &chain_bones },
            [leg_scale, body_scale],
        );
        for (channel, _) in &motions {
            let Some((bone, property)) = channel.rsplit_once('.') else {
                continue;
            };
            if joints.contains_key(bone) && (property == "pos" || property == "scale") {
                let property = if property == "pos" {
                    "position"
                } else {
                    "scale"
                };
                position(channel, property, &mut channels);
            }
        }
        merged.push((clip.into(), motions));
    }

    let marks = take_marks(&mut merged, &channels, &chain_bones, made, log);
    let (on, seen_again) = reactions(data, log);
    let values = values(data, source, log);
    let follow = follow(data, &c, &mut channels, source, log);

    let mut built_in = vec![];
    for (clip, motions) in &merged {
        let own = |channel| find(data, clip).is_some_and(|c| find(c, channel).is_some());
        for (channel, motion) in motions.iter().filter(|(channel, _)| !own(channel)) {
            let text = match motion {
                Motion::Written { entry, scale } => entry.written(*scale),
                Motion::Sway { amount, delay } => {
                    let [first, more] = amount;
                    format!("{{ sin = [[[{first:.1}, {more:.1}], 2, [0.0, {delay}]]] }}")
                }
            };
            built_in.push([clip.clone(), channel.clone(), text]);
        }
    }

    let gaits = [
        gait(GAITS[0], &merged, source, log),
        gait(GAITS[1], &merged, source, log),
    ];
    let rig = clips::Rig {
        channels: &channels,
        chains: &chain_bones,
        ui,
    };
    let mut states = vec![];
    for (clip, motions) in &merged {
        if clips::state(clip).is_some() {
            let length = number(clip, motions, "length", clips::usual_length(clip), log);
            let fade = number(clip, motions, "fade", FADE, log);
            let mine = said(data, clip, source);
            if length == 0.0 {
                log.add(mine, format!("[{clip}] length must be a number above 0"));
            }
            if let Some((entry, _)) = written(motions, "loop")
                && read::<bool>(entry).is_none()
            {
                log.add(
                    entry.at,
                    format!("[{clip}] loop must be true or false. Without it a state repeats"),
                );
            }
            let built = clips::build(clip, length, None, motions, mine, &rig, log);
            states.push((built, fade));
        }
    }
    let mut clips = vec![];
    for (clip, motions) in merged.iter().filter(|m| clips::state(&m.0).is_none()) {
        let steps = GAITS.iter().position(|g| g == clip).map(|i| &gaits[i]);
        let length = match steps {
            Some(Some(g)) => g.cycle * g.loops,
            Some(None) => continue,
            None => number(clip, motions, "length", clips::usual_length(clip), log),
        };
        let action = (!LOCOMOTION.contains(&&clip[..])).then(|| {
            action(
                clip,
                motions,
                length,
                &c.character,
                said(data, clip, source),
                log,
            )
        });
        let gait = steps.and_then(|g| g.as_ref());
        let mine = said(data, clip, source);
        let mut built = clips::build(clip, length, gait, motions, mine, &rig, log);
        if let Some(entry) = find(&marks, clip) {
            built.marks = read_marks(clip, entry, length, log);
        }
        clips.push((built, action));
    }
    // Only parts that something really switches stay in the file.
    let switched = |i: usize| {
        let all = clips.iter().map(|c| &c.0);
        let mut all = all.chain(states.iter().map(|s| &s.0));
        let sided = c.sides.parts.iter().any(|(a, _)| *a == channels[i].target);
        channels[i].kind != Kind::Part
            || channels[i].rest[0] < 0.5
            || sided
            || all.any(|clip| clip.tracks.iter().any(|t| t.channel == i))
    };
    let kept: Vec<bool> = (0..channels.len()).map(switched).collect();
    let all = clips.iter_mut().map(|c| &mut c.0);
    let all = all.chain(states.iter_mut().map(|s| &mut s.0));
    for track in all.flat_map(|clip| &mut clip.tracks) {
        track.channel = kept[..track.channel].iter().filter(|k| **k).count();
    }
    let mut keep = kept.iter();
    channels.retain(|_| *keep.next().unwrap());
    let speed = |g: Gait| {
        let speed = g.stride / (g.duty * g.cycle) * c.character.size;
        (g, speed)
    };
    let gaits = match gaits {
        [Some(walk), Some(run)] => Some([walk, run].map(speed)),
        _ if made != Made::Game => None,
        _ => return None,
    };
    if gaits.as_ref().is_some_and(|[walk, run]| run.1 <= walk.1) {
        let at = find(data, "run").and_then(|r| r.first());
        log.add(
            at.map_or(source.whole(), |(_, e)| e.at),
            "[run] comes out slower than [walk], raise its stride or lower its cycle or duty",
        );
    }

    let mut hints = hints(&c, data, &skins, source);
    hints.extend(never_hits(data, made));
    hints.extend(never_seen(&states, data, source));
    hints.extend(blind_values(
        &values, &clips, &states, &channels, data, source,
    ));
    let on_bones = |(name, p): &(String, PartData)| PartOnBones {
        name: name.clone(),
        art: p.art.as_ref().unwrap_or(name).clone(),
        bones: p.bone.iter().chain(&p.bones).cloned().collect(),
        loose: p.loose,
    };
    let parts = c.parts.iter().map(on_bones).collect();
    let (paths, bones) = (&c.paths, &c.bones);
    let with = |bone: &str| fades_with(&faded, path(paths, bones, bone));
    let shadow_fade = with(&c.bones[0].name);
    let face_fade = c.face.as_ref().map_or(vec![], |f| with(&f.bone));
    let first = |(clip, entries): &(String, Section<Entry>)| {
        let at = entries.first()?.1.at;
        Some((clip.clone(), at.line()?))
    };
    let clip_lines = data.iter().filter_map(first).collect();
    Some(Built {
        hints,
        parts,
        clip_lines,
        legs: legs(c.legs, &c.presets, leg_scale),
        chains: c
            .chains
            .into_iter()
            .map(|(name, d)| Chain {
                name,
                bones: d.bones,
                tip: d.tip,
                stiffness: d.stiffness,
                damping: d.damping,
                drag: d.drag,
                limit: d.limit,
            })
            .collect(),
        character: c.character,
        bones: c.bones,
        atlas,
        shadow,
        shadow_fade,
        skins,
        pictures,
        flat,
        face: c.face.map(|f| Face {
            fade: face_fade,
            bone: f.bone,
            below,
            eye_travel: f.eye_travel,
            mouth_open: f.mouth_open,
            mouth_closed: f.mouth_closed,
            eyes: c.eyes,
            parts: c.face_parts,
        }),
        effects: c.effects,
        dust,
        channels,
        gaits,
        clips,
        states,
        on,
        seen_again,
        values,
        follow,
        lower: c.body.lower,
        sides: c.sides,
        built_in,
    })
}

/// Width of everything that is drawn, and its height above the ground.
fn drawn(skins: &[Skin], origin: Point) -> Point {
    let points = || skins.iter().flat_map(|s| &s.mesh.points);
    let least = |i: usize| points().map(|p| p[i]).fold(f64::INFINITY, f64::min);
    let most = points().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
    [most - least(0), origin[1] - least(1)].map(|x| x.round().max(1.0))
}

fn shadow(half: Point, grain: f64, atlas: &mut Atlas) -> Mesh {
    let ring = (0..64)
        .map(|i| {
            let p = Vec2::from_angle(std::f64::consts::TAU * f64::from(i) / 64.0);
            // Nudged to lie a little ahead of the feet and deeper than them.
            [p.x * half[0] + 5.0, p.y * half[1] + 2.0]
        })
        .collect();
    let layer = Layer {
        areas: vec![vec![ring]],
        paint: Paint::Solid(color("#21203D").unwrap()),
        alpha: 0.38,
    };
    let mut mesh = Mesh::default();
    mesh.add(&layer, WHITE, 0.0, grain, atlas);
    mesh
}

/// The pictures that the face and the effects use, each once.
fn pictures(
    c: &Checked,
    drawing: &Drawing,
    fine: &Fine,
    atlas: &mut Atlas,
    log: &mut Log,
) -> (Section<Mesh>, Vec<String>) {
    let mut out: Section<Mesh> = vec![];
    let mut flat = vec![];
    let mut add = |name: String, art: &str, cell: f64, layers: usize| {
        if find(&out, &name).is_some() {
            return;
        }
        let mut mesh = Mesh::default();
        let shapes = fine.thin(drawing.layers(art, log));
        for layer in shapes.iter().take(layers) {
            mesh.add(layer, WHITE, cell, fine.rim, atlas);
        }
        if shapes.len().min(layers) == 1 {
            flat.push(name.clone());
        }
        out.push((name, mesh));
    };
    for (_, e) in &c.eyes {
        // The first shape of the eye drawing doubles as the mask for everything drawn inside the eye.
        add(mask_name(&e.eye), &e.eye, 0.0, 1);
        for art in [&e.eye, &e.iris, &e.pupil, &e.glint, &e.brow] {
            add(art.clone(), art, 0.0, usize::MAX);
        }
        for art in [&e.lid, &e.lid_low] {
            add(lid_name(art), art, LID_CELL, usize::MAX);
        }
    }
    let frames = c.effects.iter().flat_map(|(_, e)| &e.frames);
    for art in c.face_parts.iter().map(|(id, _)| id).chain(frames) {
        add(art.clone(), art, 0.0, usize::MAX);
    }
    (out, flat)
}

pub fn mask_name(eye: &str) -> String {
    format!("{eye}/mask")
}

pub fn lid_name(lid: &str) -> String {
    format!("{lid}/lid")
}

/// The meshes, and how many of them lie behind the face.
fn skins(
    c: &Checked,
    data: &Sections,
    joints: &HashMap<&str, Point>,
    drawing: &Drawing,
    fine: &Fine,
    atlas: &mut Atlas,
    log: &mut Log,
) -> (Vec<Skin>, usize) {
    // Parts are stacked in the order of the file, each outline right behind its part or behind another one.
    let mut order: Vec<(&str, Role)> = vec![];
    let mut widths: HashMap<&str, f64> = HashMap::new();
    for (id, part) in &c.parts {
        let drawn = drawing.line(part.art.as_ref().unwrap_or(id), log);
        if let Some(width) = part.line.or(drawn).filter(|w| *w > 0.0) {
            widths.insert(id, width);
            let under = order
                .iter()
                .position(|o| Some(o.0) == part.line_under.as_deref());
            order.insert(under.unwrap_or(order.len()), (id, Role::Line));
        }
        order.push((id, Role::Fill));
    }
    // The contour is one more, wider outline behind everything, so only the silhouette as a whole gets thicker.
    if c.character.contour != 0.0 {
        let lines = order.iter().filter(|o| o.1 == Role::Line);
        let contours: Vec<_> = lines.map(|o| (o.0, Role::Contour)).collect();
        order.splice(0..0, contours);
    }
    let ink = color(&c.character.ink).unwrap_or(WHITE);
    // Neighbours in the stack share one mesh, because a renderer pays for every mesh that bends, however small.
    // Only parts that some clip or [rest] switches on and off stay by themselves.
    let channels = data.iter().flat_map(|(_, entries)| entries);
    let switched: Vec<&str> = channels
        .filter_map(|(n, _)| n.strip_suffix(".show"))
        .chain(c.sides.parts.iter().map(|(a, _)| &a[..]))
        .chain(c.sides.parts.iter().filter_map(|(_, b)| b.as_deref()))
        .collect();
    let faded = fading(data, c, &channels_of(c));
    let mut out: Vec<Skin> = vec![];
    let mut below = 0;
    let mut alone = true;
    for (id, role) in order {
        let part = find(&c.parts, id).expect("ordered from the parts");
        let art = part.art.as_deref().unwrap_or(id);
        let extra = match role {
            Role::Contour => c.character.contour,
            _ => 0.0,
        };
        let layers = match role {
            Role::Fill => drawing.layers(art, log),
            Role::Line | Role::Contour => vec![Layer {
                areas: drawing.outline(art, widths[id] + extra, log),
                paint: Paint::Solid(ink),
                alpha: 1.0,
            }],
        };
        let layers = fine.thin(layers);
        let bones: Vec<&str> = match &part.bone {
            Some(bone) => vec![bone],
            None => part.bones.iter().map(|b| &b[..]).collect(),
        };
        let cell = if bones.len() > 1 { fine.cell } else { 0.0 };
        let by_itself = switched.contains(&id);
        let ridden = c.paths.get(id).cloned().unwrap_or_else(|| {
            let mut path = path(&c.paths, &c.bones, bones[0]);
            path.push(id.into());
            path
        });
        let fade = fades_with(&faded, ridden);
        if alone || by_itself || out.last().is_some_and(|s| s.fade != fade) {
            let fade = fade.clone();
            out.push(Skin {
                fade,
                ..Skin::default()
            });
        }
        alone = by_itself;
        let group = out.last_mut().unwrap();
        let (first, first_triangle) = (group.mesh.points.len(), group.mesh.triangles.len());
        for layer in &layers {
            group.mesh.add(layer, part.tint, cell, fine.rim, atlas);
        }
        let last = group.mesh.points.len();
        let weigh = weights(part, &bones, joints);
        for (i, bone) in bones.iter().enumerate() {
            if !group.weights.iter().any(|w| w.0 == *bone) {
                group.weights.push((bone.to_string(), vec![]));
            }
            let w = group.weights.iter_mut().find(|w| w.0 == *bone).unwrap();
            // The parts before this one do not follow this bone.
            w.1.resize(first, 0.0);
            w.1.extend(
                group.mesh.anchors[first..]
                    .iter()
                    .map(|a| weigh(*a)[i] as f32),
            );
        }
        for p in &mut group.mesh.points[first..] {
            *p = [p[0] + part.shift[0], p[1] + part.shift[1]];
        }
        group.parts.push(Piece {
            part: id.into(),
            role,
            points: [first, last - first],
            triangles: [first_triangle, group.mesh.triangles.len() - first_triangle],
            shapes: layers.len(),
        });
        if role == Role::Fill && c.face.as_ref().is_some_and(|f| f.after == id) {
            below = out.len();
            alone = true;
        }
    }
    for skin in &mut out {
        for w in &mut skin.weights {
            w.1.resize(skin.mesh.points.len(), 0.0);
        }
    }
    (out, below)
}

type Weigh = Box<dyn Fn(Point) -> Vec<f64>>;

fn weights(part: &PartData, bones: &[&str], joints: &HashMap<&str, Point>) -> Weigh {
    if let (Some(bends), Some(Blend::Each(blend))) = (&part.bends, &part.blend) {
        // Limbs drawn upright bend at fixed heights, so thigh, shin and foot each stay whole.
        let joints: Vec<_> = bends.iter().copied().zip(blend.iter().copied()).collect();
        return Box::new(move |p| {
            let mut passed = vec![1.0];
            for (y, blend) in &joints {
                let before = passed[passed.len() - 1];
                passed.push(smoothstep(y - blend, y + blend, p[1]).min(before));
            }
            shares(&passed)
        });
    }
    let (Some(tip), Some(Blend::One(radius))) = (part.tip, &part.blend) else {
        return Box::new(|_| vec![1.0]);
    };
    let mut line: Vec<Vec2> = bones.iter().map(|b| vec(joints[b])).collect();
    line.push(vec(tip));
    for p in &mut line {
        *p -= vec(part.shift);
    }
    let radius = *radius;
    Box::new(move |p| {
        // How far along the chain the nearest point of it lies.
        let p = kurbo::Point::from((p[0], p[1]));
        let (mut best, mut along, mut start) = (f64::INFINITY, 0.0, 0.0);
        let mut starts = vec![];
        for ends in line.windows(2) {
            starts.push(start);
            let bone = Line::new(ends[0].to_point(), ends[1].to_point());
            let near = bone.nearest(p, 1e-6);
            let length = (ends[1] - ends[0]).hypot();
            if near.distance_sq < best {
                best = near.distance_sq;
                along = start + near.t * length;
            }
            start += length;
        }
        let passed: Vec<f64> = starts
            .iter()
            .enumerate()
            .map(|(i, s)| match i {
                0 => 1.0,
                _ => smoothstep(s - radius, s + radius, along),
            })
            .collect();
        shares(&passed)
    })
}

/// From how far a point has passed each joint to one weight per bone: what passes this joint but not the next.
fn shares(passed: &[f64]) -> Vec<f64> {
    let next = |i: usize| passed.get(i + 1).copied().unwrap_or(0.0);
    passed
        .iter()
        .enumerate()
        .map(|(i, p)| p - next(i))
        .collect()
}

fn smoothstep(from: f64, to: f64, x: f64) -> f64 {
    if from == to {
        return if x < from { 0.0 } else { 1.0 };
    }
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn legs(data: Section<LegData>, presets: &Section<LegPreset>, scale: f64) -> Vec<Leg> {
    data.into_iter()
        .map(|(name, d)| {
            let p = find(presets, &name).expect("checked").clone();
            Leg {
                name,
                bones: d.bones,
                ball: d.ball,
                bend: d.bend.unwrap_or(p.bend),
                walk: Step {
                    phase: d.phase.unwrap_or(p.phase),
                    lift: d.lift.unwrap_or(p.lift * scale),
                    roll: d.roll.unwrap_or(p.roll),
                    toe: d.toe.unwrap_or(p.toe),
                    heel: d.heel.unwrap_or(p.heel),
                },
                run: Step {
                    phase: d.run_phase.unwrap_or(p.run_phase),
                    lift: d.run_lift.unwrap_or(p.run_lift * scale),
                    roll: d.run_roll.unwrap_or(p.run_roll),
                    toe: d.run_toe.unwrap_or(p.run_toe),
                    heel: d.run_heel.unwrap_or(p.run_heel),
                },
            }
        })
        .collect()
}

// --- channels and clips ------------------------------------------------------

fn channels_of(c: &Checked) -> Vec<Channel> {
    let mut out = vec![];
    let mut add = |name: String, kind, target: &str, property, size, rest| {
        out.push(Channel {
            name,
            kind,
            target: target.into(),
            property,
            size,
            rest,
        });
    };
    for (id, _) in &c.legs {
        add(format!("{id}.foot"), Kind::Leg, id, "position", 2, [0.0; 2]);
        add(format!("{id}.roll"), Kind::Leg, id, "rotation", 1, [0.0; 2]);
        add(format!("{id}.scale"), Kind::Leg, id, "scale", 2, [1.0; 2]);
    }
    for b in &c.bones {
        add(b.name.clone(), Kind::Bone, &b.name, "rotation", 1, [0.0; 2]);
    }
    for (name, size, rest) in FACE {
        add(name.into(), Kind::Face, name, "value", size, rest);
    }
    let eyes = c.eyes.iter().map(|(id, _)| id);
    let parts = c.parts.iter().map(|(id, _)| id);
    let face = c.face_parts.iter().map(|(id, _)| id);
    for id in parts.chain(face).chain(eyes) {
        add(format!("{id}.show"), Kind::Part, id, "show", 1, [1.0, 0.0]);
    }
    out
}

/// What the character lets fade somewhere: bones, parts, face parts and eyes, the outermost first.
fn fading(data: &Sections, c: &Checked, channels: &[Channel]) -> Vec<String> {
    let written = |id: &str| {
        let names = data.iter().flat_map(|(_, entries)| entries);
        let mut names = names.filter_map(|(n, _)| n.rsplit_once('.'));
        names.any(|(who, what)| who == id && what == OPACITY)
    };
    let mut out: Vec<String> = vec![];
    for channel in channels.iter().filter(|c| can_fade(c)) {
        // Of two that change sides each takes over from the other.
        let other = |a: &String, b: &String| match channel.target {
            ref id if id == a => written(b),
            ref id if id == b => written(a),
            _ => false,
        };
        let bones = c.sides.bones.iter().any(|[a, b]| other(a, b));
        let parts = c.sides.parts.iter();
        let parts = parts.filter_map(|(a, b)| Some((a, b.as_ref()?)));
        let twin = bones || parts.into_iter().any(|(a, b)| other(a, b));
        if (twin || written(&channel.target)) && !out.contains(&channel.target) {
            out.push(channel.target.clone());
        }
    }
    // What carries others comes before them. Only bones and the parts of a ui character carry anything.
    out.sort_by_key(|id| path(&c.paths, &c.bones, id).len().wrapping_sub(1));
    out
}

fn twins(sides: &Sides, faded: &[String]) -> Vec<[String; 2]> {
    let parts = sides.parts.iter();
    let parts = parts.filter_map(|(a, b)| Some([a.clone(), b.clone()?]));
    let all = sides.bones.iter().cloned().chain(parts);
    all.filter(|pair| faded.contains(&pair[0])).collect()
}

/// Which of the names that fade are on this way.
fn fades_with(faded: &[String], path: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for id in path {
        if faded.contains(&id) && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// What carries a bone, from the root, with its own name at the end.
fn path(known: &Paths, bones: &[Bone], bone: &str) -> Vec<String> {
    if let Some(path) = known.get(bone) {
        return path.clone();
    }
    let above = |b: &&Bone| bones.iter().find(|x| Some(&x.name) == b.parent.as_ref());
    let own = bones.iter().find(|b| b.name == bone);
    let mut out: Vec<String> = std::iter::successors(own, above)
        .map(|b| b.name.clone())
        .collect();
    out.reverse();
    out
}

/// Applies the section [rest] to the resting values.
fn rest(
    data: &Sections,
    chains: &[(String, Vec<String>)],
    channels: &mut [Channel],
    log: &mut Log,
) {
    for (name, entry) in find(data, "rest").into_iter().flatten() {
        let mut set = |id: &str, value: Option<Point>| {
            if let Some(c) = channels.iter_mut().find(|c| c.name == id)
                && let Some(value) = value
            {
                c.rest = value;
                return true;
            }
            false
        };
        if let Some(bones) = find(chains, name) {
            match read::<Vec<f64>>(entry).filter(|l| l.len() == bones.len()) {
                Some(list) => {
                    for (bone, x) in bones.iter().zip(list) {
                        set(bone, Some([x, 0.0]));
                    }
                }
                None => {
                    let n = bones.len();
                    log.add(
                        entry.at,
                        format!("[rest] {name}: needs {n} numbers, one per bone"),
                    );
                }
            }
            continue;
        }
        let value = read::<f64>(entry)
            .map(|x| [x, 0.0])
            .or(read::<Point>(entry));
        if set(name, value) {
            if name.ends_with(".opacity") && value.is_some_and(|v| !(0.0..=1.0).contains(&v[0])) {
                log.add(entry.at, format!("[rest] {name}: {NOT_SEEN_SO}"));
            }
            continue;
        }
        let table = entry.table().unwrap_or_default();
        let dot = table.iter().find(|(k, _)| AFTER_DOT.contains(&&k[..]));
        let text = match dot {
            Some((k, _)) => format!("a name with a dot needs quotes: \"{name}.{k}\" = ..."),
            None => {
                let known = channels.iter().map(|c| &c.name[..]);
                let near = nearest(name, known.chain(chains.iter().map(|c| &c.0[..])));
                format!("no such bone, chain or face value{near}")
            }
        };
        log.add(entry.at, format!("[rest] {name}: {text}"));
    }
}

/// What a clip moves: the preset of the body, the sway of chains, and over both what the character itself says.
fn merge<'a>(
    clip: &str,
    mine: Option<&Section<Entry<'a>>>,
    preset: Option<&Section<Entry<'a>>>,
    data: &Sections<'a>,
    chains: &[(String, Vec<String>)],
    [leg_scale, body_scale]: [f64; 2],
) -> Section<Motion<'a>> {
    let fresh = mine
        .and_then(|m| find(m, "fresh"))
        .and_then(read::<bool>)
        .unwrap_or(false);
    let mut out: Section<Motion> = vec![];
    for (channel, entry) in preset.filter(|_| !fresh).into_iter().flatten() {
        // Distances in a preset were measured on one leg length; other characters get them in proportion.
        let stride = GAITS.contains(&clip) && channel == "stride";
        let scale = match channel.rsplit_once('.') {
            Some((_, "pos")) => body_scale,
            Some((_, "foot")) => leg_scale,
            _ if stride => leg_scale,
            _ => 1.0,
        };
        let entry = entry.clone();
        out.push((channel.clone(), Motion::Written { entry, scale }));
    }
    let written = |e: &Entry<'a>| Motion::Written {
        entry: e.clone(),
        scale: 1.0,
    };
    // Anything that hangs sways a little even when the character file does not say how.
    for (chain, _) in chains {
        let sway = |amount, delay| Motion::Sway { amount, delay };
        let motion = match clip {
            "idle" => sway([2.0, 2.0], 0.1),
            "walk" => sway([6.0, 4.0], 0.12),
            "run" => find(data, "walk")
                .and_then(|w| find(w, chain))
                .map_or(sway([9.0, 5.0], 0.12), written),
            _ => continue,
        };
        out.push((chain.clone(), motion));
    }
    for (channel, entry) in mine.into_iter().flatten() {
        match out.iter_mut().find(|(n, _)| n == channel) {
            Some(old) => old.1 = written(entry),
            None => out.push((channel.clone(), written(entry))),
        }
    }
    out
}

fn hints(c: &Checked, data: &Sections, skins: &[Skin], source: Source) -> Vec<Problem> {
    let at = |section, name: &str| {
        let entry = find(data, section).and_then(|s| find(s, name));
        entry.map_or(source.whole(), |e| e.at)
    };
    let joint = |name: &String| c.bones.iter().find(|b| b.name == *name).map(|b| b.at);
    let filled = skins
        .iter()
        .flat_map(|s| s.parts.iter().map(move |p| (s, p)));
    let mut parts = vec![];
    for (skin, piece) in filled.filter(|(_, p)| p.role == Role::Fill) {
        let Some(part) = find(&c.parts, &piece.part) else {
            continue;
        };
        let line = part.bones.iter().filter_map(joint).chain(part.tip);
        let [first, count] = piece.points;
        parts.push(hints::Part {
            name: &piece.part,
            at: at("parts", &piece.part),
            bones: part
                .bone
                .iter()
                .chain(&part.bones)
                .map(|b| &b[..])
                .collect(),
            along: (part.tip.is_some() && part.bends.is_none()).then(|| line.collect()),
            points: &skin.mesh.points[first..first + count],
            shapes: piece.shapes,
        });
    }
    let joints: Vec<_> = c
        .bones
        .iter()
        .map(|b| hints::Joint {
            name: &b.name,
            at: at("bones", &b.name),
            place: b.at,
        })
        .collect();
    let section = find(data, "parts").and_then(|p| p.first());
    let section = section.map_or(source.whole(), |(_, e)| e.at);
    let lined = skins.iter().flat_map(|s| &s.parts);
    let lined: Vec<_> = lined
        .filter(|p| p.role != Role::Fill)
        .map(|p| &p.part[..])
        .collect();
    let ui = c.character.kind == Made::Ui;
    hints::find(&parts, &joints, section, ui.then_some(&lined))
}

/// Clips that say when and where they hit, and are no attacks: nothing reads it there.
fn never_hits(data: &Sections, made: Made) -> Vec<Problem> {
    let mut log = Log::default();
    for (clip, entries) in data {
        let own = clip.strip_prefix("clip.");
        let state = clips::state(clip).is_some();
        if own.is_none() && !state && (!is_action(clip) || clip.starts_with("attack")) {
            continue;
        }
        let settings = entries
            .iter()
            .filter(|(n, _)| ["active", "hit", "combo"].contains(&&n[..]));
        let (names, places): (Vec<&str>, Vec<At>) = settings.map(|(n, e)| (&n[..], e.at)).unzip();
        let Some(at) = places.first() else {
            continue;
        };
        let why = match made {
            Made::Mascot => "a mascot never hits, so this does nothing. Leave it out",
            Made::Ui => "a ui character never hits, so this does nothing. Leave it out",
            Made::Game => {
                "only an attack hits, so this does nothing here. Write the clip as [attack], [attack2] and so on, [attack_run] or [attack_air], which attack() plays, or leave this out"
            }
        };
        let text = format!("[{clip}] {}: {why}", names.join(", "));
        log.push(Problem {
            file: at.source.name.to_string(),
            line: at.line(),
            text,
            about: Some(About {
                code: "never-hits",
                clip: Some(own.unwrap_or(clip).to_string()),
                part: vec![],
            }),
        });
    }
    log.0
}

/// States that hold nothing, that another one covers whenever they are on, or whose name nobody switches.
fn never_seen(states: &[(clips::Clip, f64)], data: &Sections, source: Source) -> Vec<Problem> {
    let mut log = Log::default();
    let place = |name: &str| states.iter().position(|(s, _)| s.name == name);
    for (state, _) in states {
        let name = &state.name[..];
        let section = format!("state.{name}");
        let at = heading(&section, data, source);
        if state.tracks.is_empty() {
            let text = format!(
                "[{section}]: nothing is in it, so nothing is seen of it. Say what it holds, for example \"head.pos\" = [0, -4]"
            );
            log.hint(at, "empty-state", &[], text);
        }
        if !BY_ITSELF.contains(&name) {
            let near = match CALLED.iter().find(|c| c.0 == name) {
                Some((_, known)) => format!("; there is \"{known}\""),
                None => nearest(name, BY_ITSELF),
            };
            if !near.is_empty() {
                let text = format!(
                    "[{section}]: a button does not switch it by itself{near}. If this name is meant, the page says set(\"{name}\", true)"
                );
                log.hint(at, "unknown-state", &[], text);
            }
        }
    }
    // Whoever presses with a mouse is over it as well.
    if let Some((press, hover)) = place("press").zip(place("hover"))
        && press < hover
    {
        let [press, hover] = [press, hover].map(|i| &states[i].0.tracks);
        let covers = |t: &clips::Track| hover.iter().any(|h| h.channel == t.channel);
        if !press.is_empty() && press.iter().all(covers) {
            let text = "[state.press]: with a mouse it is never seen, because [state.hover] is written later, moves the same and holds meanwhile. Write [state.press] after it";
            let at = said(data, "state.press", source);
            log.hint(at, "covered-state", &[], text.into());
        }
    }
    log.0
}

/// Takes the marks out of the clips, so that nothing there is taken for a movement. A bone, a chain or a part that is
/// called so was there before them.
fn take_marks<'a>(
    merged: &mut Section<Section<Motion<'a>>>,
    channels: &[Channel],
    chains: &[(String, Vec<String>)],
    made: Made,
    log: &mut Log,
) -> Section<Entry<'a>> {
    let mut out = vec![];
    if channels.iter().any(|c| c.name == "marks") || chains.iter().any(|c| c.0 == "marks") {
        return out;
    }
    for (clip, motions) in merged {
        let Some((entry, _)) = written(motions, "marks") else {
            continue;
        };
        if made == Made::Game || !clip.starts_with("clip.") {
            let text = format!(
                "[{clip}] marks: only the clips [clip.name] of kind = \"mascot\" and kind = \"ui\" have marks yet"
            );
            log.add(entry.at, text);
        }
        out.push((clip.clone(), entry.clone()));
        motions.retain(|(name, _)| name != "marks");
    }
    out
}

fn read_marks(clip: &str, entry: &Entry, length: f64, log: &mut Log) -> Vec<(f64, String)> {
    let mut out: Vec<(f64, String)> = vec![];
    for item in entry.list().unwrap_or_else(|| vec![entry.clone()]) {
        match read::<(f64, String)>(&item) {
            Some((at, name)) if !name.is_empty() => {
                if !(0.0..=length).contains(&at) {
                    let text = format!(
                        "[{clip}] marks: \"{name}\" at {at} s is outside the clip, which lasts {length:.2} s"
                    );
                    log.add(item.at, text);
                }
                out.push((at, name));
            }
            _ => {
                let text = format!(
                    "[{clip}] marks must be a list of [second, \"name\"], for example marks = [[0.4, \"pop\"]]"
                );
                log.add(item.at, text);
                return vec![];
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// What [on] says: every event with its clips in turn, and whether coming into view is answered each time.
fn reactions(data: &Sections, log: &mut Log) -> (Vec<[String; 2]>, bool) {
    let (mut out, mut again) = (vec![], false);
    for (event, entry) in find(data, "on").into_iter().flatten() {
        if !EVENTS.contains(&&event[..]) {
            let text = format!(
                "[on] {event}: there is no such event, only {}{}",
                EVENTS.join(", "),
                nearest(event, EVENTS)
            );
            log.add(entry.at, text);
            continue;
        }
        let mut clips = Some(entry.clone());
        if let Some(settings) = entry.table().filter(|_| event == "seen") {
            clips = find(&settings, "clip").cloned();
            for (name, value) in &settings {
                match (&name[..], read::<bool>(value)) {
                    ("clip", _) => {}
                    ("again", Some(yes)) => again = yes,
                    ("again", None) => {
                        log.add(value.at, "[on] seen: again must be true or false");
                    }
                    _ => log.add(
                        value.at,
                        format!("[on] seen: unknown setting \"{name}\", it has clip and again"),
                    ),
                }
            }
        }
        let list = clips.map(|c| c.list().unwrap_or_else(|| vec![c]));
        let names = list.iter().flatten().map(|c| (c.at, read::<String>(c)));
        let names: Vec<_> = names.collect();
        if names.is_empty()
            || names
                .iter()
                .any(|(_, n)| n.as_ref().is_none_or(String::is_empty))
        {
            let more = match &event[..] {
                "seen" => ", or seen = { clip = \"wave\", again = true }",
                _ => "",
            };
            let text = format!(
                "[on] {event}: it needs the name of a clip, for example {event} = \"wave\", or several that take turns: {event} = [\"wave\", \"cheer\"]{more}"
            );
            log.add(entry.at, text);
            continue;
        }
        for (at, name) in names {
            let name = name.unwrap_or_default();
            if find(data, &format!("clip.{name}")).is_none() {
                let own = data.iter().filter_map(|(n, _)| n.strip_prefix("clip."));
                let near = nearest(name.trim_start_matches("clip."), own);
                log.add(at, format!("[on] {event}: there is no [clip.{name}]{near}"));
            }
            out.push([event.clone(), name]);
        }
    }
    (out, again)
}

/// What each [value.name] says.
fn values(data: &Sections, source: Source, log: &mut Log) -> Vec<Value> {
    let mut out = vec![];
    for (section, entries) in data {
        let Some(name) = section.strip_prefix("value.") else {
            continue;
        };
        let mut value = Value {
            name: name.into(),
            clip: String::new(),
            ease: EASE,
            // In the middle of its way through the window, where whoever reads the page sees it best.
            still: (name == SCROLL).then_some(0.5),
        };
        for (setting, entry) in entries {
            let number = read::<f64>(entry);
            match &setting[..] {
                "clip" => match read::<String>(entry) {
                    Some(clip) => {
                        if let Some(why) = no_way(&clip, data) {
                            log.add(entry.at, format!("[{section}] clip: {why}"));
                        }
                        value.clip = clip;
                    }
                    None => log.add(
                        entry.at,
                        format!("[{section}] clip must be the name of a clip, for example clip = \"fill\""),
                    ),
                },
                "ease" => match number.filter(|n| (0.0..=3.0).contains(n)) {
                    Some(n) => value.ease = n,
                    None => log.add(
                        entry.at,
                        format!("[{section}] ease must be from 0 to 3 seconds"),
                    ),
                },
                "still" => match number.filter(|n| (0.0..=1.0).contains(n)) {
                    Some(n) => value.still = Some(n),
                    None => log.add(
                        entry.at,
                        format!("[{section}] still must be from 0 to 1: the number that it stays at with reduced motion"),
                    ),
                },
                _ => log.add(
                    entry.at,
                    format!("[{section}]: unknown setting \"{setting}\", it has clip, ease and still"),
                ),
            }
        }
        if find(entries, "clip").is_none() {
            log.add(
                heading(section, data, source),
                format!("[{section}]: it needs the clip that it moves through, for example clip = \"fill\""),
            );
        }
        out.push(value);
    }
    out
}

/// Why a value cannot move through what has this name.
fn no_way(clip: &str, data: &Sections) -> Option<String> {
    let has = |section: &str| find(data, section).is_some();
    if has(&format!("clip.{clip}")) {
        return None;
    }
    let name = clip.split_once('.').map_or(clip, |(_, name)| name);
    if clip == "idle" || has(&format!("state.{name}")) {
        let what = if clip == "idle" {
            "idle"
        } else {
            &format!("state.{name}")
        };
        return Some(format!(
            "[{what}] goes on by itself and has no way from 0 to 1. A value needs a clip of its own, [clip.name]"
        ));
    }
    let own = data.iter().filter_map(|(n, _)| n.strip_prefix("clip."));
    Some(format!("there is no [clip.{name}]{}", nearest(name, own)))
}

/// Where a section begins, also when nothing stands in it.
fn heading<'a>(section: &str, data: &Sections<'a>, source: Source<'a>) -> At<'a> {
    let at = said(data, section, source);
    if at.line().is_some() {
        return at;
    }
    let found = source.text.find(&format!("[{section}]"));
    found.map_or(at, |byte| source.at(byte))
}

/// Values of which something is not seen: the same at both ends, or covered by a state or by a later value.
fn blind_values(
    values: &[Value],
    clips: &[(clips::Clip, Option<Action>)],
    states: &[(clips::Clip, f64)],
    channels: &[Channel],
    data: &Sections,
    source: Source,
) -> Vec<Problem> {
    let mut log = Log::default();
    let tracks = |value: &Value| {
        let clip = clips.iter().find(|(c, _)| c.name == value.clip);
        clip.map_or(&[][..], |(c, _)| &c.tracks)
    };
    for (i, value) in values.iter().enumerate() {
        let (name, mine) = (&value.name, tracks(value));
        let at = said(data, &format!("value.{name}"), source);
        let ends =
            |t: &clips::Track| t.keys.first().map(|k| k.value) == t.keys.last().map(|k| k.value);
        if mine.iter().all(ends) {
            let text = format!(
                "[value.{name}]: [clip.{}] ends as it begins, so 0 and 1 look the same",
                value.clip
            );
            log.hint(at, "same-ends", &[], text);
        }
        let later = values[i + 1..]
            .iter()
            .map(|v| (format!("[value.{}]", v.name), tracks(v), "covers it"));
        let over = states.iter().map(|(s, _)| {
            (
                format!("[state.{}]", s.name),
                &s.tracks[..],
                "covers it for as long as it is on",
            )
        });
        for (other, theirs, how) in later.chain(over) {
            let shared = mine
                .iter()
                .find(|t| theirs.iter().any(|o| o.channel == t.channel));
            if let Some(track) = shared {
                let text = format!(
                    "[value.{name}] and {other} both move \"{}\": {other} {how}, and the number is not seen there. Let each move something of its own",
                    channels[track.channel].name
                );
                log.hint(at, "covered-value", &[], text);
            }
        }
        if name != SCROLL && (name.contains(SCROLL) || !nearest(name, [SCROLL]).is_empty()) {
            let text = format!(
                "[value.{name}]: the page gives its scrolling only to [value.{SCROLL}]. If this name is meant, a script says setValue(\"{name}\", 0.5)"
            );
            log.hint(at, "unknown-value", &[], text);
        }
    }
    log.0
}

/// What [follow] says, over what follows by itself: the eyes, and with a face the head and the trunk.
fn follow(
    data: &Sections,
    c: &Checked,
    channels: &mut Vec<Channel>,
    source: Source,
    log: &mut Log,
) -> Option<Follow> {
    let entries = find(data, "follow")?;
    let mistakes = log.0.len();
    let heading = source.text.find("[follow]");
    let section = heading.map_or(source.whole(), |byte| source.at(byte));
    let tall = c.character.collision[1];
    let face = c.face.as_ref().filter(|_| !c.eyes.is_empty());
    // The middle between the eyes, or of what there is without them.
    let from = match face {
        Some(_) => {
            let sum = |i: usize| c.eyes.iter().map(|(_, e)| e.at[i]).sum::<f64>();
            [0, 1].map(|i| sum(i) / c.eyes.len() as f64)
        }
        None => [c.character.origin[0], c.character.origin[1] - tall / 2.0],
    };
    let glances = face.is_some_and(|f| {
        f.eye_travel != [0.0; 2] || c.eyes.iter().any(|(_, e)| e.depth != [0.0; 2])
    });
    let mut out = Follow {
        from,
        reach: match face {
            Some(_) => 2.0 * (c.character.origin[1] - from[1]).abs(),
            None => 1.6 * tall.max(c.character.collision[0]),
        },
        forget: 2.5,
        moves: vec![],
    };
    let mut add = |channel: &str, most, delay| {
        let channel = channel.to_string();
        out.moves.push(FollowMove {
            channel,
            most,
            delay,
        });
    };
    if glances {
        add("look", [1.0; 2], EYES_BEHIND);
    }
    if let Some(face) = face {
        add(&face.bone, [6.0, 0.0], HEAD_BEHIND);
        add(
            &format!("{}.pos", face.bone),
            [0.014, 0.012].map(|n| (n * tall * 10.0).round() / 10.0),
            HEAD_BEHIND,
        );
        let trunk = c.bones.iter().find(|b| b.parent.is_some());
        if let Some(trunk) = trunk.filter(|b| b.name != face.bone) {
            add(&trunk.name, [2.5, 0.0], BODY_BEHIND);
        }
    }

    for (name, entry) in entries {
        let what = format!("[follow] {name}");
        if name == "reach" || name == "forget" {
            match read::<f64>(entry).filter(|n| *n > 0.0) {
                Some(n) if name == "reach" => out.reach = n,
                Some(n) => out.forget = n,
                None => log.add(entry.at, format!("{what} must be a number above 0")),
            }
            continue;
        }
        let (bone, moves) = match name.strip_suffix(".pos") {
            Some(bone) => (bone, true),
            None => (&name[..], false),
        };
        let eyes = name == "eyes";
        let dotted = entry.table().unwrap_or_default();
        let problem = if dotted.iter().any(|(k, _)| k == "pos") {
            format!("a name with a dot needs quotes: \"{name}.pos\" = ...")
        } else if eyes && face.is_none() {
            "there are no [eyes] that could follow. Leave it out".to_string()
        } else if eyes && !glances {
            "these eyes cannot move: give [face] an eye_travel, for example eye_travel = [9, 8]"
                .into()
        } else if eyes {
            String::new()
        } else if !c.bones.iter().any(|b| b.name == *bone) {
            unfollowed(bone, c)
        } else if c
            .legs
            .iter()
            .any(|(_, l)| l.bones.iter().any(|b| b == bone))
        {
            "a leg follows its foot, so it cannot follow a point as well".into()
        } else {
            String::new()
        };
        if !problem.is_empty() {
            log.add(entry.at, format!("{what}: {problem}"));
            continue;
        }

        let trunk = c.bones.iter().find(|b| b.parent.is_some());
        let mut delay = match face {
            _ if eyes => EYES_BEHIND,
            Some(face) if face.bone != bone && trunk.is_some_and(|t| t.name == bone) => BODY_BEHIND,
            _ => HEAD_BEHIND,
        };
        let mut most = Some(entry.clone());
        if let Some(settings) = entry.table() {
            most = find(&settings, "most").cloned();
            for (setting, value) in &settings {
                match &setting[..] {
                    "most" => {}
                    "delay" => match read::<f64>(value).filter(|n| (0.0..=3.0).contains(n)) {
                        Some(n) => delay = n,
                        None => log.add(
                            value.at,
                            format!("{what}: delay must be from 0 to 3 seconds"),
                        ),
                    },
                    _ => log.add(
                        value.at,
                        format!("{what}: unknown setting \"{setting}\", it has most and delay"),
                    ),
                }
            }
        }
        // One number is meant for both directions, but who turns by it only turns to the sides.
        let both = |n: f64| if eyes || moves { [n, n] } else { [n, 0.0] };
        let most = most.and_then(|e| read::<Point>(&e).or(read::<f64>(&e).map(both)));
        let Some(most) = most.filter(|m| m.iter().all(|n| n.is_finite())) else {
            let example = match (eyes, moves) {
                (true, _) => "eyes = 0.8".to_string(),
                (_, true) => format!("\"{name}\" = [6, 4]"),
                _ => format!("{name} = 8, or {name} = {{ most = 8, delay = 0.3 }}"),
            };
            log.add(
                entry.at,
                format!("{what}: it needs how far it goes, for example {example}"),
            );
            continue;
        };

        let far = most[0].hypot(most[1]);
        let chain = c
            .chains
            .iter()
            .find(|(_, chain)| chain.bones.iter().any(|b| b == bone));
        let bends = chain.map_or(TURNS, |(_, chain)| chain.limit.to_degrees().min(TURNS));
        let too_far = if eyes {
            most.iter()
                .any(|n| !(0.0..=1.0).contains(n))
                .then(|| "from 0, not at all, to 1, as far as the eyes can look".to_string())
        } else if moves {
            // Nobody goes all the way to both sides at once.
            (most[0].abs().max(most[1].abs()) > SHIFTS * tall).then(|| {
                format!(
                    "at most {:.0} units, a quarter of the height, or it leaves its place",
                    SHIFTS * tall
                )
            })
        } else {
            (far > bends + 0.01).then(|| match chain {
                Some((chain, _)) if bends < TURNS => format!(
                    "at most {bends:.0} degrees, which is the limit of its chain \"{chain}\""
                ),
                _ => format!("at most {TURNS:.0} degrees, or the joint tears"),
            })
        };
        if let Some(text) = too_far {
            log.add(entry.at, format!("{what}: {text}"));
            continue;
        }

        let channel = if eyes { "look" } else { &name[..] };
        let new = FollowMove {
            channel: channel.into(),
            most,
            delay,
        };
        match out.moves.iter_mut().find(|m| m.channel == channel) {
            Some(old) => *old = new,
            None => out.moves.push(new),
        }
    }
    out.moves.retain(|m| m.most != [0.0; 2]);
    if out.moves.is_empty() && log.0.len() == mistakes {
        let text = "[follow]: nothing here follows. Name a part with a point it turns around, and how many degrees it leans, for example lamp = 8";
        log.add(section, text);
    }
    for m in &out.moves {
        if m.channel.ends_with(".pos") {
            position(&m.channel, "position", channels);
        }
    }
    Some(out)
}

/// Why nothing of this name can follow.
fn unfollowed(name: &str, c: &Checked) -> String {
    if let Some((_, part)) = c.parts.iter().find(|(id, _)| id == name) {
        return match (&part.bone, c.character.kind) {
            (Some(bone), Made::Ui) => format!(
                "this part has no point of its own and goes with \"{bone}\". Give it one: {name} = {{ at = [x, y] }}"
            ),
            (Some(bone), _) => format!("a part follows with its bone, write {bone}"),
            _ => format!(
                "a part follows with its bones, write {}",
                part.bones.join(" or ")
            ),
        };
    }
    let known = c.bones.iter().map(|b| &b.name[..]).chain(FOLLOWS);
    format!(
        "there is no such bone or part. Only turning and \"name.pos\" can follow{}",
        nearest(name, known)
    )
}

/// The channel for the place or the size of a bone, which exists only where something moves it.
fn position(name: &str, property: &'static str, channels: &mut Vec<Channel>) {
    let Some((bone, _)) = name.rsplit_once('.') else {
        return;
    };
    if channels.iter().any(|c| c.name == name) {
        return;
    }
    channels.push(Channel {
        name: name.into(),
        kind: Kind::Bone,
        target: bone.into(),
        property,
        size: 2,
        rest: [if property == "scale" { 1.0 } else { 0.0 }; 2],
    });
}

/// Where the character says how long a clip is, or else where it speaks of it at all.
fn said<'a>(data: &Sections<'a>, clip: &str, source: Source<'a>) -> At<'a> {
    let entries = find(data, clip);
    let setting = |name| entries.and_then(|e| find(e, name));
    let found = ["length", "cycle", "loops"].into_iter().find_map(setting);
    let found = found.or_else(|| entries.and_then(|e| e.first()).map(|(_, e)| e));
    found.map_or(source.whole(), |e| e.at)
}

fn written<'m, 'a>(motions: &'m Section<Motion<'a>>, name: &str) -> Option<(&'m Entry<'a>, f64)> {
    match find(motions, name)? {
        Motion::Written { entry, scale } => Some((entry, *scale)),
        Motion::Sway { .. } => None,
    }
}

fn number(clip: &str, motions: &Section<Motion>, name: &str, default: f64, log: &mut Log) -> f64 {
    let Some((entry, scale)) = written(motions, name) else {
        return default;
    };
    match read::<f64>(entry) {
        Some(x) if x >= 0.0 => x * scale,
        _ => {
            log.add(
                entry.at,
                format!("[{clip}] {name} must be a number of at least 0"),
            );
            default
        }
    }
}

fn gait(
    clip: &str,
    merged: &Section<Section<Motion>>,
    source: Source,
    log: &mut Log,
) -> Option<Gait> {
    let motions = find(merged, clip)?;
    let mut get = |name| {
        let x = number(clip, motions, name, 0.0, log);
        if x <= 0.0 {
            let at = written(motions, name).map_or(source.whole(), |(e, _)| e.at);
            log.add(at, format!("[{clip}] {name} must be a number above 0"));
            return None;
        }
        Some(x)
    };
    let g = Gait {
        stride: get("stride")?,
        cycle: get("cycle")?,
        duty: get("duty")?,
        loops: get("loops")?,
    };
    if g.duty >= 1.0 || g.loops < 1.0 {
        let wrong = if g.duty >= 1.0 { "duty" } else { "loops" };
        let at = written(motions, wrong).map_or(source.whole(), |(e, _)| e.at);
        log.add(
            at,
            format!("[{clip}] needs duty below 1 and loops of at least 1"),
        );
        return None;
    }
    Some(g)
}

fn action(
    clip: &str,
    motions: &Section<Motion>,
    length: f64,
    character: &Character,
    mine: At,
    log: &mut Log,
) -> Action {
    let mut out = Action {
        fade_in: number(clip, motions, "fade_in", 0.06, log),
        fade_out: number(clip, motions, "fade_out", 0.15, log),
        hold: clip == "defeated",
        air: clip == "attack_air",
        strike: None,
    };
    if !clip.starts_with("attack") || !is_action(clip) {
        return out;
    }
    let active = written(motions, "active").map(|a| a.0);
    let Some(span) = active
        .and_then(read::<[f64; 2]>)
        .filter(|a| a[0] < a[1] && a[1] <= length)
    else {
        let text =
            format!("[{clip}] active must be [start, end] in seconds, within its {length:.2} s");
        match active {
            Some(entry) if entry.at.source.is_built_in() => {
                let usual = clips::usual_length(clip);
                let line = entry.written_within(1.0, usual, length);
                let text = format!(
                    "{text}, and the built-in one is not. Write it there, for example: active = {line}"
                );
                log.add(mine, text);
            }
            Some(entry) => log.add(entry.at, text),
            None => log.add(mine, text),
        }
        return out;
    };
    let [w, h] = character.collision;
    let mut hit = [
        character.origin[0] + w * 0.3,
        character.origin[1] - h * 0.85,
        w * 0.4 + h * 0.35,
        h * 0.75,
    ];
    if let Some((entry, _)) = written(motions, "hit") {
        match read(entry) {
            Some(own) => hit = own,
            None => log.add(
                entry.at,
                format!("[{clip}] hit must be [x, y, width, height] in the drawing"),
            ),
        }
    }
    let combo = written(motions, "combo").and_then(|(entry, _)| {
        let window = read::<[f64; 2]>(entry)
            .filter(|w| 0.0 <= w[0] && w[0] < w[1] && w[1] <= length && clip != "attack_air");
        if window.is_none() {
            let text = match clip {
                "attack_air" => "[attack_air] combo: no strike follows one in the air".into(),
                _ => format!(
                    "[{clip}] combo must be [start, end] in seconds, within its {length:.2} s"
                ),
            };
            log.add(entry.at, text);
        }
        window
    });
    out.strike = Some(Strike {
        active: span,
        combo,
        hit,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(text: &str) -> PartData {
        toml::from_str(text).unwrap()
    }

    fn near(got: &[f64], wanted: &[f64]) {
        let same = got.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-9);
        assert!(same && got.len() == wanted.len(), "{got:?}");
    }

    #[test]
    fn an_upright_part_bends_at_its_heights_only() {
        let joints = HashMap::new();
        let leg = part("bones = ['u', 'l', 'f']\nbends = [100, 200]\nblend = [10, 0]");
        let weigh = weights(&leg, &["u", "l", "f"], &joints);
        near(&weigh([5.0, 90.0]), &[1.0, 0.0, 0.0]);
        near(&weigh([-50.0, 100.0]), &[0.5, 0.5, 0.0]);
        near(&weigh([5.0, 110.0]), &[0.0, 1.0, 0.0]);
        near(&weigh([5.0, 200.0]), &[0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_curved_part_follows_the_nearest_stretch_of_its_chain() {
        // The chain turns a corner, and the picture was drawn 5 units to the left of it.
        let joints = HashMap::from([("a", [0.0, 0.0]), ("b", [100.0, 0.0])]);
        let tail = part("bones = ['a', 'b']\ntip = [100, 100]\nblend = 20\nshift = [5, 0]");
        let weigh = weights(&tail, &["a", "b"], &joints);
        near(&weigh([45.0, 30.0]), &[1.0, 0.0]);
        near(&weigh([95.0, -8.0]), &[0.5, 0.5]);
        near(&weigh([120.0, 60.0]), &[0.0, 1.0]);
    }
}
