//! The movement course around the start: ramps of rising steepness, stairs with ever taller
//! steps, ledges to jump onto, a field of pillars and a narrow alley for the camera.

use bevy::prelude::*;

use super::kit::{Greybox, Tint};

const RAMP_RISE: f32 = 3.0;
const RAMP_WIDTH: f32 = 4.0;
const RAMP_THICKNESS: f32 = 0.5;
const RAMP_OVERLAP: f32 = 0.6;
const RAMP_LANDING: f32 = 3.0;
const RAMP_START_Z: f32 = -6.0;
const RAMPS: [(f32, f32); 5] = [
    (10.0, 14.0),
    (20.0, 19.0),
    (30.0, 24.0),
    (40.0, 29.0),
    (50.0, 34.0),
];
const STAIR_WIDTH: f32 = 3.0;
const STAIR_TREAD: f32 = 0.35;
const STAIR_STEPS: u32 = 8;
const STAIR_START_Z: f32 = -10.0;
const STAIRS: [(f32, f32); 3] = [(0.15, -6.0), (0.25, -2.0), (0.35, 2.0)];
const LEDGE_SIZE: f32 = 2.0;
const LEDGE_Z: f32 = 10.0;
const LEDGES: [(f32, f32); 4] = [(0.5, -3.0), (1.0, 0.0), (1.5, 3.0), (2.0, 6.0)];
const PILLAR_SIZE: Vec3 = Vec3::new(0.8, 6.0, 0.8);
const PILLAR_GRID: u32 = 5;
const PILLAR_SPACING: f32 = 4.0;
const PILLARS_FROM: Vec3 = Vec3::new(-26.0, 0.0, 12.0);
const ALLEY_LENGTH: f32 = 30.0;
const ALLEY_GAP: f32 = 1.6;
const ALLEY_WALL: Vec3 = Vec3::new(0.6, 6.0, ALLEY_LENGTH);
const ALLEY_START: Vec3 = Vec3::new(14.0, 0.0, 14.0);

/// Spawns the course at startup.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Startup,
        (
            spawn_ramps,
            spawn_stairs,
            spawn_ledges,
            spawn_pillars,
            spawn_alley,
        ),
    );
}

/// The centre of a ramp slab rising at `angle` toward `-z` from `start`, and how far it
/// reaches along `z`.
pub fn ramp_slab(start: Vec3, angle: f32) -> (Vec3, f32) {
    let run = RAMP_RISE / angle.tan();
    let normal = Quat::from_rotation_x(angle) * Vec3::Y;
    let top_middle = start + Vec3::new(0.0, RAMP_RISE / 2.0, -run / 2.0);
    (top_middle - normal * RAMP_THICKNESS / 2.0, run)
}

/// Spawns ramps of 10° to 50°, each climbing three metres onto its own landing.
fn spawn_ramps(mut greybox: Greybox) {
    for (degrees, x) in RAMPS {
        let angle = degrees.to_radians();
        let start = Vec3::new(x, 0.0, RAMP_START_Z);
        let (centre, run) = ramp_slab(start, angle);
        let length = RAMP_RISE / angle.sin() + RAMP_OVERLAP;
        greybox.block(
            &format!("Ramp {degrees}°"),
            Tint::Stone,
            Vec3::new(RAMP_WIDTH, RAMP_THICKNESS, length),
            Transform::from_translation(centre).with_rotation(Quat::from_rotation_x(angle)),
        );
        greybox.standing(
            &format!("Ramp {degrees}° Landing"),
            Tint::Stone,
            Vec3::new(RAMP_WIDTH, RAMP_RISE, RAMP_LANDING),
            Vec3::new(x, 0.0, RAMP_START_Z - run - RAMP_LANDING / 2.0),
            0.0,
        );
    }
}

/// Spawns flights of stairs with 15, 25 and 35 cm steps; the last is too tall to walk up.
fn spawn_stairs(mut greybox: Greybox) {
    for (rise, x) in STAIRS {
        for step in 1..=STAIR_STEPS {
            let z = STAIR_START_Z - (step as f32 - 0.5) * STAIR_TREAD;
            greybox.standing(
                &format!("Stair {rise} Step {step}"),
                Tint::Stone,
                Vec3::new(STAIR_WIDTH, rise * step as f32, STAIR_TREAD),
                Vec3::new(x, 0.0, z),
                0.0,
            );
        }
        let top = rise * STAIR_STEPS as f32;
        let landing_z = STAIR_START_Z - STAIR_TREAD * STAIR_STEPS as f32 - STAIR_WIDTH / 2.0;
        greybox.standing(
            &format!("Stair {rise} Landing"),
            Tint::Stone,
            Vec3::new(STAIR_WIDTH, top, STAIR_WIDTH),
            Vec3::new(x, 0.0, landing_z),
            0.0,
        );
    }
}

/// Spawns ledges from half a metre to two metres tall behind the start.
fn spawn_ledges(mut greybox: Greybox) {
    for (height, x) in LEDGES {
        greybox.standing(
            &format!("Ledge {height}"),
            Tint::Marker,
            Vec3::new(LEDGE_SIZE, height, LEDGE_SIZE),
            Vec3::new(x, 0.0, LEDGE_Z),
            0.0,
        );
    }
}

/// Spawns a grid of tall pillars to weave the camera through.
fn spawn_pillars(mut greybox: Greybox) {
    for row in 0..PILLAR_GRID {
        for column in 0..PILLAR_GRID {
            let at = PILLARS_FROM + Vec3::new(column as f32, 0.0, row as f32) * PILLAR_SPACING;
            greybox.standing(
                &format!("Pillar {row}-{column}"),
                Tint::Stone,
                PILLAR_SIZE,
                at,
                0.0,
            );
        }
    }
}

/// Spawns two tall walls with a narrow gap between them.
fn spawn_alley(mut greybox: Greybox) {
    let offset = (ALLEY_GAP + ALLEY_WALL.x) / 2.0;
    for (side, sign) in [("West", -1.0), ("East", 1.0)] {
        let at = ALLEY_START + Vec3::new(sign * offset, 0.0, ALLEY_LENGTH / 2.0);
        greybox.standing(
            &format!("Alley {side} Wall"),
            Tint::Wall,
            ALLEY_WALL,
            at,
            0.0,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ramp_slab_starts_at_the_ground_and_rises_to_its_landing() {
        let angle = 30f32.to_radians();
        let start = Vec3::new(0.0, 0.0, -6.0);

        let (centre, run) = ramp_slab(start, angle);
        let rotation = Quat::from_rotation_x(angle);
        let half_length = RAMP_RISE / angle.sin() / 2.0;
        let top = centre + rotation * Vec3::Y * RAMP_THICKNESS / 2.0;
        let low_end = top + rotation * Vec3::Z * half_length;
        let high_end = top - rotation * Vec3::Z * half_length;

        assert!(low_end.distance(start) < 1e-4, "{low_end}");
        assert!((high_end.y - RAMP_RISE).abs() < 1e-4);
        assert!((high_end.z - (start.z - run)).abs() < 1e-4);
    }
}
