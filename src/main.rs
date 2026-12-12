//! Tower of Water: a third-person exploration game on Bevy and Avian.
//!
//! The game is built in layers; each one only imports the layers above it in this list:
//!
//! 1. [`base`] — pausing, physics layers, controls, role markers
//! 2. [`world`] — light, sky and the level geometry
//! 3. [`humanoid`] — the character model, body and animation
//! 4. [`actors`] — the player
//! 5. [`presentation`] — the camera
//! 6. [`tools`] — scripted probe runs
//!
//! Workspace crate plugins come first, from [`crate_plugins`].

mod actors;
mod base;
mod crate_plugins;
mod humanoid;
mod presentation;
mod tools;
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
            humanoid::HumanoidPlugins,
            actors::ActorsPlugins,
            presentation::PresentationPlugins,
            tools::ToolsPlugins,
        ))
        .run();
}
