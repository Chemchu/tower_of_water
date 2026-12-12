//! The greybox test level: shapes chosen to exercise the controller and camera, not to look
//! finished.

mod course;
mod house;
mod kit;
mod terrain;
mod tower;

use bevy::prelude::*;

/// Spawns the greybox level.
pub struct GreyboxPlugin;

impl Plugin for GreyboxPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            kit::plugin,
            terrain::plugin,
            course::plugin,
            house::plugin,
            tower::plugin,
        ));
    }
}
