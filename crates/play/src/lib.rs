//! Plays a character file without any engine.
//!
//! - [`Actor`] is a character in a game: orders in, pose and signals out, as docs/runtime-spec.md describes it.
//! - [`Player`] plays one clip over a basic movement, for an editor.
//! - [`Character::pose`] is a clip at one moment, and [`Character::frame`] turns a pose into points and triangles.
//!
//! The runtime of the Godot addon does the same, and tests/runtime/ and tests/play/ hold both to the same numbers.

mod actor;
mod calm;
mod clip;
mod dust;
mod follow;
mod frame;
mod gaze;
mod movement;
mod player;
mod pose;
mod run;
mod value;

pub use bonekit_file as file;

pub use actor::{Actor, Look, Place, Signal, Standing};
pub use clip::{Clip, Track, ease};
pub use dust::{Chance, Puff};
pub use frame::{Arc, Batch, Frame, Group, Layer, Picture, Piece, Shape, Vertex};
pub use gaze::{Heed, Move};
pub use player::{Player, TICK, Take, stays};
pub use pose::{
    Channel, Character, EVENTS, Leg, Local, Pose, Property, Skin, Slot, State, smoothstep,
};
pub use run::{in_the_air, run, run_follow, run_state, run_value};
pub use value::Dial;
