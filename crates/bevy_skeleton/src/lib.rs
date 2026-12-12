//! Bone hierarchy helpers for Bevy: find a named bone under a rig root (through a cached
//! [`BoneIndex`] when the rig has one) and compose a bone's world transform from local ones
//! in the middle of a frame, before transform propagation.

#![warn(missing_docs)]

use bevy::ecs::system::SystemParam;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

fn find_named(
    root: Entity,
    name: &str,
    children: &Query<&Children>,
    names: &Query<&Name>,
) -> Option<Entity> {
    children
        .iter_descendants(root)
        .find(|entity| names.get(*entity).is_ok_and(|found| found.as_str() == name))
}

/// A name → entity map of every named descendant of a rig root, built once when the rig is
/// ready so bone lookups do not walk the hierarchy.
#[derive(Component, Debug, Default, Clone, PartialEq)]
pub struct BoneIndex(HashMap<String, Entity>);

impl BoneIndex {
    /// Indexes every named descendant of `root`; the first entity wins when names repeat.
    pub fn build(root: Entity, children: &Query<&Children>, names: &Query<&Name>) -> Self {
        let mut index = HashMap::default();
        for entity in children.iter_descendants(root) {
            if let Ok(name) = names.get(entity) {
                index.entry(name.as_str().to_owned()).or_insert(entity);
            }
        }
        Self(index)
    }

    /// The bone called `name`, if the rig has one.
    pub fn get(&self, name: &str) -> Option<Entity> {
        self.0.get(name).copied()
    }
}

/// Finds bones by name under a root entity, using its [`BoneIndex`] when present and walking
/// the hierarchy otherwise.
///
/// # Examples
///
/// ```
/// use bevy::prelude::*;
/// use bevy_skeleton::Bones;
///
/// fn grab_hand(rigs: Query<Entity, With<Transform>>, bones: Bones) {
///     for rig in &rigs {
///         if let Some(hand) = bones.find(rig, "hand_r") {
///             info!("hand bone {hand}");
///         }
///     }
/// }
/// # bevy::ecs::system::assert_is_system(grab_hand);
/// ```
#[derive(SystemParam)]
pub struct Bones<'w, 's> {
    indices: Query<'w, 's, &'static BoneIndex>,
    /// The hierarchy walked when a root has no index.
    pub children: Query<'w, 's, &'static Children>,
    /// Bone names read when a root has no index.
    pub names: Query<'w, 's, &'static Name>,
}

impl Bones<'_, '_> {
    /// The descendant of `root` called `name`.
    pub fn find(&self, root: Entity, name: &str) -> Option<Entity> {
        match self.indices.get(root) {
            Ok(index) => index.get(name),
            Err(_) => find_named(root, name, &self.children, &self.names),
        }
    }

    /// Whether `root` carries a [`BoneIndex`].
    pub fn is_indexed(&self, root: Entity) -> bool {
        self.indices.contains(root)
    }

    /// Builds a fresh [`BoneIndex`] for `root`.
    pub fn index(&self, root: Entity) -> BoneIndex {
        BoneIndex::build(root, &self.children, &self.names)
    }
}

/// The world transform of `entity` composed from the local transforms of it and its
/// ancestors, valid mid-frame after bones were moved but before propagation.
pub fn world_transform(
    entity: Entity,
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Transform {
    let mut world = transforms
        .get(entity)
        .copied()
        .unwrap_or(Transform::IDENTITY);
    let mut current = entity;
    while let Ok(child_of) = parents.get(current) {
        current = child_of.parent();
        if let Ok(parent) = transforms.get(current) {
            world = parent.mul_transform(world);
        }
    }
    world
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig(world: &mut World) -> (Entity, Entity, Entity) {
        let root = world.spawn(Transform::from_xyz(1.0, 0.0, 0.0)).id();
        let spine = world
            .spawn((
                Name::new("spine"),
                Transform::from_rotation(Quat::from_rotation_y(1.0)).with_translation(Vec3::Y),
                ChildOf(root),
            ))
            .id();
        let hand = world
            .spawn((
                Name::new("hand"),
                Transform::from_xyz(0.0, 0.0, 2.0).with_scale(Vec3::splat(2.0)),
                ChildOf(spine),
            ))
            .id();
        (root, spine, hand)
    }

    #[test]
    fn a_world_transform_composes_every_parent_from_the_root_down() {
        let mut world = World::new();
        let (root, spine, hand) = rig(&mut world);
        let mut state =
            bevy::ecs::system::SystemState::<(Query<&ChildOf>, Query<&mut Transform>)>::new(
                &mut world,
            );
        let (parents, transforms) = state.get_mut(&mut world).expect("params");
        let expected = transforms
            .get(root)
            .unwrap()
            .mul_transform(*transforms.get(spine).unwrap())
            .mul_transform(*transforms.get(hand).unwrap());
        let found = world_transform(hand, &parents, &transforms);
        assert!(found.translation.distance(expected.translation) < 1e-5);
        assert!(found.rotation.angle_between(expected.rotation) < 1e-5);
        assert!(found.scale.distance(expected.scale) < 1e-5);
    }

    #[test]
    fn an_index_finds_the_same_bones_as_a_walk() {
        let mut world = World::new();
        let (root, spine, hand) = rig(&mut world);
        let mut state = bevy::ecs::system::SystemState::<Bones>::new(&mut world);
        let bones = state.get(&world).expect("params");
        let index = bones.index(root);
        assert_eq!(index.get("spine"), Some(spine));
        assert_eq!(index.get("hand"), Some(hand));
        assert_eq!(index.get("tail"), None);
        assert_eq!(bones.find(root, "hand"), Some(hand));
        world.entity_mut(root).insert(index);
        let mut state = bevy::ecs::system::SystemState::<Bones>::new(&mut world);
        let bones = state.get(&world).expect("params");
        assert!(bones.is_indexed(root));
        assert_eq!(bones.find(root, "spine"), Some(spine));
        assert_eq!(bones.find(root, "tail"), None);
    }
}
