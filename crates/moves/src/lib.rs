//! Ready-made movements: a wave, a nod, a cheer. Each is written once, in moves.toml, for what a body has and not for one
//! body, and becomes an ordinary clip of character.toml, fitted to the joints and the pose of the character that gets it. Those
//! that need another face, such as an angry one, draw it into drawing.svg as parts of their own.

mod art;
mod body;
mod face;
mod recipe;
mod write;

pub use body::Body;
pub use recipe::{Movement, all, named};
pub use write::{Choice, Clip, Key, Side, Size, Speed, add, again, chosen};

#[cfg(test)]
mod tests {
    #[test]
    fn every_movement_can_be_read_and_has_its_own_name() {
        let mut names: Vec<_> = super::all().iter().map(|m| &m.id).collect();
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!((names.len(), count), (16, 16));
    }
}
