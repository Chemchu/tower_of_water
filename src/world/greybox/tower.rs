//! A tower north-west of the start: platforms spiralling up around a central column, each a
//! jump above the last, and a high top to drop from.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::kit::{Greybox, Tint};

const ORIGIN: Vec3 = Vec3::new(-30.0, 0.0, -50.0);
const COLUMN_SIZE: Vec3 = Vec3::new(4.0, 11.0, 4.0);
const PLATFORMS: u32 = 10;
const PLATFORM_SIZE: Vec3 = Vec3::new(2.2, 0.4, 2.2);
const PLATFORM_RISE: f32 = 1.0;
const PLATFORM_RADIUS: f32 = 3.4;
const PLATFORMS_PER_TURN: f32 = 8.0;

/// Spawns the tower at startup.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn_tower);
}

/// Where the top of platform `index` sits, spiralling counter-clockwise around the column.
pub fn platform_top(index: u32) -> Vec3 {
    let angle = index as f32 / PLATFORMS_PER_TURN * TAU;
    let around = Vec3::new(angle.cos(), 0.0, angle.sin()) * PLATFORM_RADIUS;
    ORIGIN + around + Vec3::Y * PLATFORM_RISE * (index + 1) as f32
}

/// Spawns the column and its spiral of platforms.
fn spawn_tower(mut greybox: Greybox) {
    greybox.standing("Tower Column", Tint::Stone, COLUMN_SIZE, ORIGIN, 0.0);
    for index in 0..PLATFORMS {
        let top = platform_top(index);
        greybox.block(
            &format!("Tower Platform {index}"),
            Tint::Marker,
            PLATFORM_SIZE,
            Transform::from_translation(top - Vec3::Y * PLATFORM_SIZE.y / 2.0),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_platform_is_one_jump_above_the_last() {
        let rises: Vec<f32> = (1..PLATFORMS)
            .map(|index| platform_top(index).y - platform_top(index - 1).y)
            .collect();

        assert!(rises.iter().all(|rise| (rise - PLATFORM_RISE).abs() < 1e-5));
    }

    #[test]
    fn the_last_platform_reaches_the_top_of_the_column() {
        let last = platform_top(PLATFORMS - 1);

        assert!((last.y - (COLUMN_SIZE.y - 1.0)).abs() < 1e-5);
    }
}
