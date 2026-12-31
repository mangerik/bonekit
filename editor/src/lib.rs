//! The editor: a window that plays a character without Godot.

mod acp;
mod agent;
mod agents;
mod alive;
mod app;
mod attach;
pub mod backend;
mod bench;
mod brands;
mod cast;
mod changed;
mod chat;
mod chat_panel;
mod claude;
pub mod clicks;
mod clips;
mod codex;
mod colours;
mod curves;
pub mod document;
mod draw;
mod earth;
mod film;
mod first;
mod hand;
mod icons;
mod joints;
mod look;
mod motion;
mod movie;
mod news;
#[cfg(test)]
#[path = "../../tests/own.rs"]
mod own;
pub mod paint;
mod palette;
mod playback;
mod pointer;
mod preferences;
pub mod quick;
pub mod report;
mod settings;
mod shelf;
mod show;
mod stage;
mod start;
mod tabs;
mod text;
mod thing;
mod tree;
mod update;
mod web;
mod welcome;

pub use app::{App, LEAST};
pub use draw::BLANK;
pub use settings::of_this_person;

#[cfg(test)]
mod broken {
    #[test]
    fn broken_on_purpose() {
        assert_eq!(1 + 1, 3);
    }
}
