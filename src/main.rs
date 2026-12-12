//! Tower of Water: a third-person exploration game on Bevy and Avian.
//!
//! The game is built in layers; each one only imports the layers above it in this list:
//!
//! 1. [`base`] — pausing and controls
//! 2. [`world`] — light, sky and the level geometry
//!
//! Workspace crate plugins come first, from [`crate_plugins`].

mod base;
mod crate_plugins;
mod world;

use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Tower of Water".into(),
                    ..default()
                }),
                ..default()
            }),
            crate_plugins::CratePlugins,
            base::BasePlugins,
            world::WorldPlugins,
        ))
        .run();
}
