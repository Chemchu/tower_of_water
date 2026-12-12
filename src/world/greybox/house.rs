//! A small house west of the start for the indoor camera: a hall entered through a door, an
//! inner doorway and a low back room.

use bevy::prelude::*;

use super::kit::{Greybox, Tint};

const ORIGIN: Vec3 = Vec3::new(-24.0, 0.0, -16.0);
const HALF_WIDTH: f32 = 5.0;
const HALF_DEPTH: f32 = 6.0;
const WALL_THICKNESS: f32 = 0.3;
const CEILING: f32 = 3.2;
const LOW_CEILING: f32 = 2.3;
const ROOF_THICKNESS: f32 = 0.3;
const FLOOR_THICKNESS: f32 = 0.1;
const DOOR_WIDTH: f32 = 1.4;
const DOOR_HEIGHT: f32 = 2.3;
const INNER_DOOR_WIDTH: f32 = 1.2;
const INNER_DOOR_HEIGHT: f32 = 2.1;
const PARTITION_Z: f32 = -1.0;
const TABLE_SIZE: Vec3 = Vec3::new(1.6, 0.9, 0.8);
const TABLE_AT: Vec3 = Vec3::new(-2.0, 0.0, 2.5);

/// Spawns the house at startup.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn_house);
}

/// A doorway in a wall: where its centre sits along the wall, how wide and how tall it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Doorway {
    /// Offset of the doorway's centre from the wall's centre, along the wall.
    pub at: f32,
    /// Width of the opening.
    pub width: f32,
    /// Height of the opening.
    pub height: f32,
}

/// The pieces of a wall of `length` and `height` around an optional doorway, as
/// (offset along the wall, length, bottom, height).
pub fn wall_pieces(
    length: f32,
    height: f32,
    doorway: Option<Doorway>,
) -> Vec<(f32, f32, f32, f32)> {
    let Some(door) = doorway else {
        return vec![(0.0, length, 0.0, height)];
    };
    let start = -length / 2.0;
    let end = length / 2.0;
    let door_start = door.at - door.width / 2.0;
    let door_end = door.at + door.width / 2.0;
    [
        ((start + door_start) / 2.0, door_start - start, 0.0, height),
        ((door_end + end) / 2.0, end - door_end, 0.0, height),
        (door.at, door.width, door.height, height - door.height),
    ]
    .into_iter()
    .filter(|(_, length, _, height)| *length > 0.0 && *height > 0.0)
    .collect()
}

/// Spawns one wall from its pieces; `along_x` runs it along `x`, otherwise along `z`.
fn spawn_wall(
    greybox: &mut Greybox,
    name: &str,
    centre: Vec3,
    along_x: bool,
    length: f32,
    doorway: Option<Doorway>,
) {
    for (index, (offset, piece, bottom, height)) in wall_pieces(length, CEILING, doorway)
        .into_iter()
        .enumerate()
    {
        let (size, shift) = if along_x {
            (Vec3::new(piece, height, WALL_THICKNESS), Vec3::X * offset)
        } else {
            (Vec3::new(WALL_THICKNESS, height, piece), Vec3::Z * offset)
        };
        let at = centre + shift + Vec3::Y * (bottom + height / 2.0);
        greybox.block(
            &format!("{name} {index}"),
            Tint::Wall,
            size,
            Transform::from_translation(at),
        );
    }
}

/// Spawns the floor, walls, roof, the low ceiling of the back room and a table.
fn spawn_house(mut greybox: Greybox) {
    let width = HALF_WIDTH * 2.0;
    let depth = HALF_DEPTH * 2.0;
    greybox.block(
        "House Floor",
        Tint::Timber,
        Vec3::new(width, FLOOR_THICKNESS, depth),
        Transform::from_translation(ORIGIN + Vec3::Y * FLOOR_THICKNESS / 2.0),
    );
    let front_door = Doorway {
        at: 2.0,
        width: DOOR_WIDTH,
        height: DOOR_HEIGHT,
    };
    spawn_wall(
        &mut greybox,
        "House East Wall",
        ORIGIN + Vec3::X * HALF_WIDTH,
        false,
        depth,
        Some(front_door),
    );
    spawn_wall(
        &mut greybox,
        "House West Wall",
        ORIGIN - Vec3::X * HALF_WIDTH,
        false,
        depth,
        None,
    );
    spawn_wall(
        &mut greybox,
        "House North Wall",
        ORIGIN - Vec3::Z * HALF_DEPTH,
        true,
        width + WALL_THICKNESS,
        None,
    );
    spawn_wall(
        &mut greybox,
        "House South Wall",
        ORIGIN + Vec3::Z * HALF_DEPTH,
        true,
        width + WALL_THICKNESS,
        None,
    );
    let inner_door = Doorway {
        at: 1.5,
        width: INNER_DOOR_WIDTH,
        height: INNER_DOOR_HEIGHT,
    };
    spawn_wall(
        &mut greybox,
        "House Partition",
        ORIGIN + Vec3::Z * PARTITION_Z,
        true,
        width,
        Some(inner_door),
    );
    greybox.block(
        "House Roof",
        Tint::Timber,
        Vec3::new(
            width + WALL_THICKNESS,
            ROOF_THICKNESS,
            depth + WALL_THICKNESS,
        ),
        Transform::from_translation(ORIGIN + Vec3::Y * (CEILING + ROOF_THICKNESS / 2.0)),
    );
    let back_depth = HALF_DEPTH + PARTITION_Z;
    let lowered = CEILING - LOW_CEILING;
    greybox.block(
        "House Low Ceiling",
        Tint::Timber,
        Vec3::new(width, lowered, back_depth),
        Transform::from_translation(
            ORIGIN
                + Vec3::new(
                    0.0,
                    LOW_CEILING + lowered / 2.0,
                    -HALF_DEPTH + back_depth / 2.0,
                ),
        ),
    );
    greybox.standing(
        "House Table",
        Tint::Timber,
        TABLE_SIZE,
        ORIGIN + TABLE_AT,
        0.0,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_wall_is_one_piece() {
        assert_eq!(wall_pieces(10.0, 3.0, None), vec![(0.0, 10.0, 0.0, 3.0)]);
    }

    #[test]
    fn a_doorway_leaves_two_sides_and_a_lintel() {
        let door = Doorway {
            at: 2.0,
            width: 2.0,
            height: 2.0,
        };

        let pieces = wall_pieces(10.0, 3.0, Some(door));

        assert_eq!(
            pieces,
            vec![
                (-2.0, 6.0, 0.0, 3.0),
                (4.0, 2.0, 0.0, 3.0),
                (2.0, 2.0, 2.0, 1.0)
            ]
        );
    }
}
