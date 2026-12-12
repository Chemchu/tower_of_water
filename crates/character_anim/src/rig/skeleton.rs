use bevy::animation::{AnimatedBy, AnimationTargetId};
use bevy::ecs::system::SystemParam;
use bevy::gltf::{Gltf, GltfNode};
use bevy::platform::collections::HashSet;
use bevy::prelude::*;

use crate::retarget::TargetSkeleton;

#[derive(SystemParam)]
pub(crate) struct ClipSources<'w> {
    pub gltfs: Res<'w, Assets<Gltf>>,
    pub clips: Res<'w, Assets<AnimationClip>>,
    pub nodes: Res<'w, Assets<GltfNode>>,
}

#[derive(SystemParam)]
pub(crate) struct Hierarchy<'w, 's> {
    pub children: Query<'w, 's, &'static Children>,
    pub names: Query<'w, 's, &'static Name>,
    pub targets: Query<'w, 's, &'static AnimationTargetId>,
    pub parents: Query<'w, 's, &'static ChildOf>,
    pub transforms: Query<'w, 's, &'static Transform>,
}

pub(crate) struct Skeleton<'a, 'w, 's> {
    pub root: Entity,
    pub player: Entity,
    pub hierarchy: &'a Hierarchy<'w, 's>,
}

impl Skeleton<'_, '_, '_> {
    pub fn bones(&self) -> impl Iterator<Item = Entity> + '_ {
        std::iter::once(self.player).chain(self.hierarchy.children.iter_descendants(self.player))
    }

    pub fn bone(&self, name: &str) -> Result<Entity, String> {
        self.bones()
            .find(|bone| {
                self.hierarchy
                    .names
                    .get(*bone)
                    .is_ok_and(|bone_name| bone_name.as_str() == name)
            })
            .ok_or_else(|| format!("the model has no bone named `{name}`"))
    }

    pub fn model(&self) -> Entity {
        let mut model = self.player;
        while let Ok(child_of) = self.hierarchy.parents.get(model)
            && child_of.parent() != self.root
        {
            model = child_of.parent();
        }
        model
    }

    pub fn target(&self) -> TargetSkeleton<'_> {
        let bones = self
            .bones()
            .filter_map(|bone| {
                let name = self.hierarchy.names.get(bone).ok()?;
                let transform = *self.hierarchy.transforms.get(bone).ok()?;
                let parent = self.hierarchy.parents.get(bone).ok().map(ChildOf::parent);
                Some((bone, name.as_str(), parent, transform))
            })
            .collect();
        TargetSkeleton {
            root: self.player,
            bones,
        }
    }

    pub fn subtree(&self, root: Entity) -> HashSet<Entity> {
        std::iter::once(root)
            .chain(self.hierarchy.children.iter_descendants(root))
            .collect()
    }
}

pub(crate) fn attach_player(
    commands: &mut Commands,
    entity: Entity,
    gltf: &Gltf,
    nodes: &Assets<GltfNode>,
    hierarchy: &Hierarchy,
) {
    let Some(root_name) = gltf
        .nodes
        .iter()
        .filter_map(|node| nodes.get(node))
        .find(|node| node.is_animation_root)
        .map(|node| node.name.as_str())
    else {
        return;
    };
    let Some(root) = hierarchy
        .children
        .iter_descendants(entity)
        .find(|descendant| {
            hierarchy
                .names
                .get(*descendant)
                .is_ok_and(|name| name.as_str() == root_name)
        })
    else {
        return;
    };

    commands.entity(root).insert(AnimationPlayer::default());
    let mut pending = vec![(root, vec![Name::new(root_name.to_owned())])];
    while let Some((bone, path)) = pending.pop() {
        commands
            .entity(bone)
            .insert((AnimationTargetId::from_names(path.iter()), AnimatedBy(root)));
        let Ok(children) = hierarchy.children.get(bone) else {
            continue;
        };
        for &child in children {
            if let Ok(name) = hierarchy.names.get(child) {
                let mut child_path = path.clone();
                child_path.push(name.clone());
                pending.push((child, child_path));
            }
        }
    }
}
