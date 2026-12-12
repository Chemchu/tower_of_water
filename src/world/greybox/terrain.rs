//! The ground: a wide flat plain and a field of rolling hills to the north-east.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::kit::{Greybox, Tint};

const PLAIN_SIZE: f32 = 800.0;
const PLAIN_DEPTH: f32 = 2.0;
const HILLS_FROM: Vec2 = Vec2::new(30.0, -230.0);
const HILLS_TO: Vec2 = Vec2::new(230.0, -30.0);
const HILLS_CELL: f32 = 2.0;
const HILLS_SINK: f32 = 0.05;
const NORMAL_STEP: f32 = 0.5;
const HILLS: [(Vec2, f32, f32); 6] = [
    (Vec2::new(80.0, -80.0), 35.0, 9.0),
    (Vec2::new(130.0, -70.0), 25.0, 5.0),
    (Vec2::new(110.0, -140.0), 45.0, 16.0),
    (Vec2::new(180.0, -110.0), 30.0, 12.0),
    (Vec2::new(170.0, -180.0), 40.0, 22.0),
    (Vec2::new(70.0, -170.0), 20.0, 4.0),
];

/// Spawns the plain and the hills at startup.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, (spawn_plain, spawn_hills));
}

/// Spawns the flat plain, its top at height 0.
fn spawn_plain(mut greybox: Greybox) {
    greybox.block(
        "Plain",
        Tint::Ground,
        Vec3::new(PLAIN_SIZE, PLAIN_DEPTH, PLAIN_SIZE),
        Transform::from_xyz(0.0, -PLAIN_DEPTH / 2.0, 0.0),
    );
}

/// Spawns the rolling hills as one triangle mesh.
fn spawn_hills(mut greybox: Greybox) {
    greybox.surface("Hills", Tint::Ground, hills_mesh());
}

/// How high the hills rise at `point`: smooth bumps that fade to nothing at their radius.
pub fn hill_height(point: Vec2) -> f32 {
    HILLS
        .iter()
        .map(|(centre, radius, height)| {
            let t = (1.0 - point.distance(*centre) / radius).clamp(0.0, 1.0);
            height * t * t * (3.0 - 2.0 * t)
        })
        .sum::<f32>()
        - HILLS_SINK
}

/// The upward normal of the hills at `point`, from the slope on both axes.
fn hill_normal(point: Vec2) -> Vec3 {
    let dx =
        hill_height(point + Vec2::X * NORMAL_STEP) - hill_height(point - Vec2::X * NORMAL_STEP);
    let dz =
        hill_height(point + Vec2::Y * NORMAL_STEP) - hill_height(point - Vec2::Y * NORMAL_STEP);
    Vec3::new(-dx, 2.0 * NORMAL_STEP, -dz).normalize()
}

/// A grid mesh of the hills, its triangles facing up.
fn hills_mesh() -> Mesh {
    let size = HILLS_TO - HILLS_FROM;
    let columns = (size.x / HILLS_CELL) as u32;
    let rows = (size.y / HILLS_CELL) as u32;
    let points: Vec<Vec2> = (0..=rows)
        .flat_map(|row| {
            (0..=columns)
                .map(move |column| HILLS_FROM + Vec2::new(column as f32, row as f32) * HILLS_CELL)
        })
        .collect();
    let positions: Vec<[f32; 3]> = points
        .iter()
        .map(|point| [point.x, hill_height(*point), point.y])
        .collect();
    let normals: Vec<[f32; 3]> = points
        .iter()
        .map(|point| hill_normal(*point).to_array())
        .collect();
    let stride = columns + 1;
    let indices: Vec<u32> = (0..rows)
        .flat_map(|row| (0..columns).map(move |column| row * stride + column))
        .flat_map(|corner| {
            let below = corner + stride;
            [corner, below, corner + 1, corner + 1, below, below + 1]
        })
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hills_sink_just_below_the_plain_at_their_edges() {
        let height = hill_height(HILLS_FROM);

        assert!((height + HILLS_SINK).abs() < 1e-6);
    }

    #[test]
    fn a_hill_peaks_at_its_centre() {
        let (centre, _, height) = HILLS[0];

        assert!((hill_height(centre) + HILLS_SINK - height).abs() < 1e-4);
    }

    #[test]
    fn hill_normals_point_up_and_away_from_the_peak() {
        let (centre, radius, _) = HILLS[0];

        let normal = hill_normal(centre + Vec2::X * radius / 2.0);

        assert!(normal.y > 0.0);
        assert!(normal.x > 0.0);
    }
}
