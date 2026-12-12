use bevy::animation::graph::AnimationMask;
use bevy::gltf::{Gltf, GltfNode};
use bevy::prelude::*;

use super::skeleton::Skeleton;
use super::{AnimationRig, AnimationSet, Locomotion, LocomotionRig};
use crate::action::ActionLayer;
use crate::action::build_actions;
use crate::air::AirRig;
use crate::air::build_air;
use crate::bands::build_bands;
use crate::foot::FootRig;
use crate::foot::build_feet;
use crate::gait::GaitRig;
use crate::gait::build_gaits;
use crate::posture::PostureRig;
use crate::posture::build_postures;
use crate::retarget::RetargetRig;
use crate::retarget::build_retarget;

const LOWER_BODY_GROUP: u32 = 0;
const UPPER_BODY_GROUP: u32 = 1;
pub(crate) const FULL_BODY: AnimationMask = 0;
pub(crate) const UPPER_BODY_ONLY: AnimationMask = 1 << LOWER_BODY_GROUP;

pub(crate) struct RigGraph<'a> {
    graph: AnimationGraph,
    libraries: Vec<&'a Gltf>,
    clips: &'a Assets<AnimationClip>,
}

impl<'a> RigGraph<'a> {
    pub fn new(libraries: Vec<&'a Gltf>, clips: &'a Assets<AnimationClip>) -> Self {
        Self {
            graph: AnimationGraph::new(),
            libraries,
            clips,
        }
    }

    pub fn clip(&self, name: &str) -> Result<Handle<AnimationClip>, String> {
        self.libraries
            .iter()
            .find_map(|library| library.named_animations.get(name).cloned())
            .ok_or_else(|| format!("the model has no animation named `{name}`"))
    }

    pub fn duration(&self, clip: &Handle<AnimationClip>) -> f32 {
        self.clips.get(clip).map_or(0.0, AnimationClip::duration)
    }

    pub fn add_clip(
        &mut self,
        clip: Handle<AnimationClip>,
        mask: AnimationMask,
    ) -> AnimationNodeIndex {
        let root = self.graph.root;
        self.graph.add_clip_with_mask(clip, mask, 1.0, root)
    }

    pub fn add(&mut self, name: &str, mask: AnimationMask) -> Result<AnimationNodeIndex, String> {
        let clip = self.clip(name)?;
        Ok(self.add_clip(clip, mask))
    }

    fn split_body(&mut self, skeleton: &Skeleton, upper_body_root: &str) -> Result<(), String> {
        let upper_body = skeleton.subtree(skeleton.bone(upper_body_root)?);
        for bone in skeleton.bones() {
            let Ok(&target) = skeleton.hierarchy.targets.get(bone) else {
                continue;
            };
            let group = if upper_body.contains(&bone) {
                UPPER_BODY_GROUP
            } else {
                LOWER_BODY_GROUP
            };
            self.graph.add_target_to_mask_group(target, group);
        }
        Ok(())
    }
}

pub(crate) struct RigSources<'a> {
    pub base: &'a Gltf,
    pub overrides: Option<&'a Gltf>,
    pub extras: Vec<&'a Gltf>,
    pub clips: &'a Assets<AnimationClip>,
    pub nodes: &'a Assets<GltfNode>,
}

impl<'a> RigSources<'a> {
    fn libraries(&self) -> Vec<&'a Gltf> {
        self.overrides
            .into_iter()
            .chain(std::iter::once(self.base))
            .chain(self.extras.iter().copied())
            .collect()
    }
}

/// Adds the idle and the base locomotion to the graph.
fn build_base(
    set: &AnimationSet,
    graph: &mut RigGraph,
) -> Result<(AnimationNodeIndex, LocomotionRig), String> {
    let idle = graph.add(&set.idle, FULL_BODY)?;
    let locomotion = match &set.locomotion {
        Locomotion::Directional(directional) => {
            let mut nodes = [idle; 8];
            let mut stride_speeds = [0.0; 8];
            for (index, clip) in directional.clone().into_array().iter().enumerate() {
                nodes[index] = graph.add(&clip.name, FULL_BODY)?;
                stride_speeds[index] = clip.stride_speed;
            }
            LocomotionRig::Directional {
                nodes,
                stride_speeds,
            }
        }
        Locomotion::Bands(bands) => LocomotionRig::Bands(build_bands(bands, graph)?),
    };
    Ok((idle, locomotion))
}

struct Features {
    gaits: Vec<GaitRig>,
    postures: Vec<PostureRig>,
    actions: ActionLayer,
    air: Option<AirRig>,
    retarget: Option<RetargetRig>,
    feet: Option<FootRig>,
}

fn build_features(
    set: &AnimationSet,
    sources: &RigSources,
    skeleton: &Skeleton,
    graph: &mut RigGraph,
) -> Result<Features, String> {
    Ok(Features {
        gaits: build_gaits(&set.gaits, graph, FULL_BODY)?,
        postures: build_postures(&set.postures, graph, FULL_BODY)?,
        actions: build_actions(&set.actions, graph)?,
        air: set
            .air
            .as_ref()
            .map(|air| build_air(air, graph))
            .transpose()?,
        retarget: set
            .retarget
            .as_ref()
            .map(|retarget| {
                build_retarget(retarget, sources.base, sources.nodes, &skeleton.target())
            })
            .transpose()?,
        feet: set
            .feet
            .as_ref()
            .map(|feet| build_feet(feet, skeleton))
            .transpose()?,
    })
}

pub(crate) fn build_rig(
    set: &AnimationSet,
    sources: &RigSources,
    skeleton: &Skeleton,
) -> Result<(AnimationGraph, AnimationRig), String> {
    let mut graph = RigGraph::new(sources.libraries(), sources.clips);
    graph.split_body(skeleton, &set.upper_body_root)?;
    let (idle, locomotion) = build_base(set, &mut graph)?;
    let features = build_features(set, sources, skeleton, &mut graph)?;
    let rig = AnimationRig {
        player: skeleton.player,
        model: skeleton.model(),
        idle,
        locomotion,
        gaits: features.gaits,
        actions: features.actions,
        local_velocity: Vec2::ZERO,
        physics_velocity: Vec3::ZERO,
        last_position: None,
        movement: 0.0,
        feet: features.feet,
        air: features.air,
        retarget: features.retarget,
        postures: features.postures,
    };
    Ok((graph.graph, rig))
}
