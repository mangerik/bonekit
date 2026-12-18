//! Plays a character file without any engine: from a clip and a moment to the points and triangles to draw.
//! It moves a character as godot/addons/bonekit/runtime/vector_character.gd does, and tests/play/ holds both to the same
//! numbers. What a game does with a character, such as walking through a world or being hit, is not in here.

mod clip;
pub mod file;
mod frame;
mod player;
mod pose;

pub use clip::{Clip, Track, ease};
pub use frame::{Batch, Frame, Layer, Vertex};
pub use player::{Player, TICK, Take, stays};
pub use pose::{Channel, Character, Leg, Local, Pose, Property, Skin, Slot};
