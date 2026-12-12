//! The greybox kit: a faint one-metre checker on every surface, a small palette of tinted
//! materials and a helper that spawns a static block.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParam;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

const CHECKER_LIGHT: u8 = 255;
const CHECKER_DARK: u8 = 228;

/// Creates the palette when the app is built.
pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Palette>();
}

/// What a greybox surface is, which picks its tint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    /// Grass and open ground.
    Ground,
    /// Rock, ramps and stairs.
    Stone,
    /// Walls of buildings.
    Wall,
    /// Floors and roofs of buildings.
    Timber,
    /// Things placed to test the camera.
    Marker,
}

impl Tint {
    /// The colour the checker is multiplied by.
    fn color(self) -> Color {
        match self {
            Tint::Ground => Color::srgb(0.42, 0.48, 0.34),
            Tint::Stone => Color::srgb(0.58, 0.56, 0.52),
            Tint::Wall => Color::srgb(0.72, 0.66, 0.56),
            Tint::Timber => Color::srgb(0.46, 0.36, 0.27),
            Tint::Marker => Color::srgb(0.62, 0.42, 0.32),
        }
    }
}

/// A material per [`Tint`], all sharing the checker texture.
#[derive(Resource, Debug, Clone)]
pub struct Palette {
    ground: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    wall: Handle<StandardMaterial>,
    timber: Handle<StandardMaterial>,
    marker: Handle<StandardMaterial>,
}

impl Palette {
    /// The material of `tint`.
    pub fn get(&self, tint: Tint) -> Handle<StandardMaterial> {
        match tint {
            Tint::Ground => self.ground.clone(),
            Tint::Stone => self.stone.clone(),
            Tint::Wall => self.wall.clone(),
            Tint::Timber => self.timber.clone(),
            Tint::Marker => self.marker.clone(),
        }
    }
}

impl FromWorld for Palette {
    fn from_world(world: &mut World) -> Self {
        let checker = world.resource_mut::<Assets<Image>>().add(checker_image());
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        let mut material = |tint: Tint| {
            materials.add(StandardMaterial {
                base_color: tint.color(),
                base_color_texture: Some(checker.clone()),
                perceptual_roughness: 0.9,
                ..default()
            })
        };
        Self {
            ground: material(Tint::Ground),
            stone: material(Tint::Stone),
            wall: material(Tint::Wall),
            timber: material(Tint::Timber),
            marker: material(Tint::Marker),
        }
    }
}

/// A two-by-two checker that repeats, one texel per metre once [`metre_uvs`] maps it.
fn checker_image() -> Image {
    let texel = |value: u8| [value, value, value, 255];
    let data = [
        texel(CHECKER_LIGHT),
        texel(CHECKER_DARK),
        texel(CHECKER_DARK),
        texel(CHECKER_LIGHT),
    ]
    .concat();
    let mut image = Image::new(
        Extent3d {
            width: 2,
            height: 2,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Nearest,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// The texture coordinates of a local point on a surface facing `normal`: its position on the two
/// axes across that face, halved so each checker texel covers one metre.
pub fn metre_uv(position: Vec3, normal: Vec3) -> [f32; 2] {
    let along = normal.abs();
    let uv = if along.y >= along.x && along.y >= along.z {
        position.xz()
    } else if along.x >= along.z {
        Vec2::new(position.z, position.y)
    } else {
        position.xy()
    };
    (uv * 0.5).to_array()
}

/// Replaces a mesh's texture coordinates with [`metre_uv`] of each vertex, so the checker shows
/// metres at any size.
pub fn metre_uvs(mut mesh: Mesh) -> Mesh {
    let (
        Some(VertexAttributeValues::Float32x3(positions)),
        Some(VertexAttributeValues::Float32x3(normals)),
    ) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
    )
    else {
        return mesh;
    };
    let uvs: Vec<[f32; 2]> = positions
        .iter()
        .zip(normals)
        .map(|(position, normal)| metre_uv(Vec3::from(*position), Vec3::from(*normal)))
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh
}

/// Spawns static greybox geometry with the palette's materials.
#[derive(SystemParam)]
pub struct Greybox<'w, 's> {
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    palette: Res<'w, Palette>,
}

impl Greybox<'_, '_> {
    /// Spawns a static box of `size` centred on `transform`.
    pub fn block(&mut self, name: &str, tint: Tint, size: Vec3, transform: Transform) -> Entity {
        let mesh = metre_uvs(Cuboid::from_size(size).into());
        self.commands
            .spawn((
                Name::new(name.to_string()),
                RigidBody::Static,
                Collider::cuboid(size.x, size.y, size.z),
                Mesh3d(self.meshes.add(mesh)),
                MeshMaterial3d(self.palette.get(tint)),
                transform,
            ))
            .id()
    }

    /// Spawns a static box of `size` resting on the ground at `at`, turned by `yaw`.
    pub fn standing(&mut self, name: &str, tint: Tint, size: Vec3, at: Vec3, yaw: f32) -> Entity {
        let transform = Transform::from_translation(at + Vec3::Y * size.y / 2.0)
            .with_rotation(Quat::from_rotation_y(yaw));
        self.block(name, tint, size, transform)
    }

    /// Spawns static ground from a mesh, collided as a triangle mesh.
    pub fn surface(&mut self, name: &str, tint: Tint, mesh: Mesh) -> Entity {
        let mesh = metre_uvs(mesh);
        let collider = Collider::trimesh_from_mesh(&mesh);
        let mut entity = self.commands.spawn((
            Name::new(name.to_string()),
            RigidBody::Static,
            Mesh3d(self.meshes.add(mesh)),
            MeshMaterial3d(self.palette.get(tint)),
            Transform::default(),
        ));
        if let Some(collider) = collider {
            entity.insert(collider);
        } else {
            warn!("no collider for greybox surface {name}");
        }
        entity.id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floors_map_their_ground_plane() {
        let uv = metre_uv(Vec3::new(4.0, 7.0, -2.0), Vec3::Y);

        assert_eq!(uv, [2.0, -1.0]);
    }

    #[test]
    fn walls_map_their_own_face() {
        let facing_x = metre_uv(Vec3::new(9.0, 2.0, 6.0), Vec3::X);
        let facing_z = metre_uv(Vec3::new(4.0, 2.0, 9.0), Vec3::NEG_Z);

        assert_eq!(facing_x, [3.0, 1.0]);
        assert_eq!(facing_z, [2.0, 1.0]);
    }

    #[test]
    fn neighbouring_metres_land_on_different_texels() {
        let here = metre_uv(Vec3::new(0.25, 0.0, 0.25), Vec3::Y);
        let next = metre_uv(Vec3::new(1.25, 0.0, 0.25), Vec3::Y);

        assert!((next[0] - here[0] - 0.5).abs() < 1e-6);
    }
}
