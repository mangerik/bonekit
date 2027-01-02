//! Reads moves.toml, where the ready movements are written down for any body.

use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Deserialize)]
struct File {
    movement: Vec<Movement>,
}

/// A movement for every body that has what it needs.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Movement {
    /// The name of the clip that it becomes.
    pub id: String,
    /// What a person reads.
    pub name: String,
    /// Under which word it stands.
    pub group: String,
    /// When it is of use, in a few words.
    pub about: String,
    pub length: f64,
    pub fade: [f64; 2],
    /// Said where none of the ways fits.
    pub needs: String,
    /// Whether a drawn thing of a page has a use for it.
    #[serde(default)]
    pub ui: bool,
    /// The first one that fits the body is taken.
    pub(crate) way: Vec<Way>,
}

/// What a way of moving asks of the body.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum With {
    /// One arm that is no wing, or both.
    Arm,
    /// An arm whose hand comes to the chin.
    Chin,
    Wing,
    Paw,
    Head,
    /// Eyes that can shut.
    Eyes,
    /// A mouth and eyes, or a place for them.
    Face,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum View {
    Front,
    Side,
}

/// Seconds, a value, and how it gets there. Places are parts of the height, `x` to the side of the arm that moves.
pub type Keys = Vec<Vec<V>>;

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum V {
    One(f64),
    Many(Vec<f64>),
    /// Directions against those in which the arm stands.
    By {
        by: Vec<f64>,
    },
    /// `rest`, or a place that the hand goes to: `chin` or `elbow` of the other arm. Of a brow: `angry` or `worried`.
    Word(String),
}

/// How the lids are bent, all the time or in keys.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Bend {
    Always(f64),
    Keys(Keys),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Way {
    #[serde(default)]
    pub with: Vec<With>,
    pub view: Option<View>,
    /// Seconds that each joint is behind the one before, and how far it swings over.
    pub lag: Option<f64>,
    pub over: Option<f64>,
    /// The arm that does it, and the other ones; or all of them, each to its own side.
    pub arm: Option<Keys>,
    pub other: Option<Keys>,
    pub arms: Option<Keys>,
    /// The front paw that is nearest, or both.
    pub paw: Option<Keys>,
    pub paw_roll: Option<Keys>,
    pub paws: Option<Keys>,
    pub chest: Option<Keys>,
    /// The trunk.
    pub turn: Option<Keys>,
    pub pos: Option<Keys>,
    pub squash: Option<Keys>,
    /// All of it, on the ground.
    pub shake: Option<Keys>,
    /// Off the ground, with the feet.
    pub lift: Option<Keys>,
    /// Along the neck.
    pub head: Option<Keys>,
    pub head_pos: Option<Keys>,
    pub head_scale: Option<Keys>,
    pub opacity: Option<Keys>,
    pub look: Option<Keys>,
    pub lid: Option<Keys>,
    pub lid_bend: Option<Bend>,
    pub brow: Option<Keys>,
    pub mouth: Option<Keys>,
    pub pupil: Option<Keys>,
    /// Ears and what stands up like them.
    pub ears: Option<Keys>,
    /// The mouths that are drawn for it, each from one second to another: `frown`, `clenched`, `laugh` or `round`. A beak
    /// has no other mouth, and follows `mouth`.
    #[serde(default)]
    pub mouths: Vec<(String, f64, f64)>,
    /// Shut eyes that laugh, `joy`, or are pressed together, `pinch`.
    #[serde(default)]
    pub shut: Vec<(String, f64, f64)>,
    /// Brows of its own for a face that has none, from one second to another.
    pub brows: Option<[f64; 2]>,
    /// The spray of a sneeze.
    pub spray: Option<[f64; 2]>,
    /// So often the stars go round above it, and its eyes with them.
    pub stars: Option<f64>,
}

/// All of them, in the order in which they are shown.
pub fn all() -> &'static [Movement] {
    static ALL: OnceLock<Vec<Movement>> = OnceLock::new();
    ALL.get_or_init(|| {
        let file: File = toml::from_str(include_str!("moves.toml")).expect("tested");
        file.movement
    })
}

pub fn named(id: &str) -> Option<&'static Movement> {
    all().iter().find(|m| m.id == id)
}
