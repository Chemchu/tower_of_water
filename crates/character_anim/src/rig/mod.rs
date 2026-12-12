use bevy_skeleton::BoneIndex;
mod graph;
mod skeleton;

use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy_ik::IkChain;

pub(crate) use graph::{FULL_BODY, RigGraph, UPPER_BODY_ONLY};
pub(crate) use skeleton::Skeleton;

use crate::action::{ActionLayer, ActionSpec, ActionStatus};
use crate::air::{AirClips, AirRig, GroundContact};
use crate::bands::{BandRig, SpeedBand};
use crate::foot::{FootPlacement, FootRig};
use crate::gait::GaitRig;
use crate::posture::{Posture, PostureRig};
use crate::retarget::{Retarget, RetargetRig};
use graph::{RigSources, build_rig};
use skeleton::{ClipSources, Hierarchy, attach_player};

/// One value per direction of movement, clockwise from forward.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Directional<T> {
    /// Moving forward.
    pub forward: T,
    /// Moving forward and right.
    pub forward_right: T,
    /// Moving right.
    pub right: T,
    /// Moving back and right.
    pub back_right: T,
    /// Moving back.
    pub back: T,
    /// Moving back and left.
    pub back_left: T,
    /// Moving left.
    pub left: T,
    /// Moving forward and left.
    pub forward_left: T,
}

impl<T> Directional<T> {
    /// The values in order, clockwise from forward.
    pub fn into_array(self) -> [T; 8] {
        [
            self.forward,
            self.forward_right,
            self.right,
            self.back_right,
            self.back,
            self.back_left,
            self.left,
            self.forward_left,
        ]
    }
}

/// How a character moves its legs.
#[derive(Debug, Clone, PartialEq)]
pub enum Locomotion {
    /// One clip per direction relative to the facing, blended by the direction of travel;
    /// for characters that strafe.
    Directional(Box<Directional<LocomotionClip>>),
    /// Forward clips for rising speeds, blended by ground speed; for characters that always
    /// face where they move.
    Bands(Vec<SpeedBand>),
}

/// The built locomotion: graph nodes and timing for either kind.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LocomotionRig {
    Directional {
        nodes: [AnimationNodeIndex; 8],
        stride_speeds: [f32; 8],
    },
    Bands(Vec<BandRig>),
}

/// A locomotion clip and the speed it was authored at.
#[derive(Debug, Clone, PartialEq)]
pub struct LocomotionClip {
    /// Clip name.
    pub name: String,
    /// Ground speed of the clip, in metres per second; playback scales to match the real speed.
    pub stride_speed: f32,
}

impl LocomotionClip {
    /// A clip `name` moving at `stride_speed`.
    pub fn new(name: impl Into<String>, stride_speed: f32) -> Self {
        Self {
            name: name.into(),
            stride_speed,
        }
    }
}

/// Everything a character can play; the rig is built from it once its assets load.
///
/// # Examples
///
/// ```
/// use bevy::prelude::*;
/// use character_anim::prelude::*;
///
/// fn animate(mut commands: Commands, assets: Res<AssetServer>, character: Entity) {
///     let walk = |name: &str| LocomotionClip::new(name, 1.4);
///     commands.entity(character).insert(AnimationSet {
///         gltf: assets.load("models/character.glb"),
///         upper_body_root: "spine_01".into(),
///         idle: "Idle".into(),
///         locomotion: Locomotion::Directional(Box::new(Directional {
///             forward: walk("Walk_F"),
///             forward_right: walk("Walk_FR"),
///             right: walk("Walk_R"),
///             back_right: walk("Walk_BR"),
///             back: walk("Walk_B"),
///             back_left: walk("Walk_BL"),
///             left: walk("Walk_L"),
///             forward_left: walk("Walk_FL"),
///         })),
///         gaits: Vec::new(),
///         actions: vec![ActionSpec::new("Reload", Cancel::After(0.8))],
///         feet: None,
///         air: None,
///         retarget: None,
///         postures: Vec::new(),
///         extra_clips: Vec::new(),
///         clip_overrides: None,
///     });
/// }
/// ```
#[derive(Component, Debug, Clone)]
#[require(GroundContact)]
pub struct AnimationSet {
    /// The character's glTF, with its skeleton and clips.
    pub gltf: Handle<Gltf>,
    /// Bone above which upper-body actions play.
    pub upper_body_root: String,
    /// Idle clip.
    pub idle: String,
    /// Base locomotion.
    pub locomotion: Locomotion,
    /// Alternative directional sets chosen by [`ActiveGait`](crate::gait::ActiveGait); only
    /// used with [`Locomotion::Directional`].
    pub gaits: Vec<Directional<LocomotionClip>>,
    /// Actions it can play.
    pub actions: Vec<ActionSpec>,
    /// Foot placement, if any.
    pub feet: Option<FootPlacement>,
    /// Falling and landing clips, if any.
    pub air: Option<AirClips>,
    /// Retargeting for clips made on another skeleton, if any.
    pub retarget: Option<Retarget>,
    /// Postures chosen by [`ActivePosture`](crate::posture::ActivePosture).
    pub postures: Vec<Posture>,
    /// More glTFs whose clips are added to the set.
    pub extra_clips: Vec<Handle<Gltf>>,
    /// A glTF whose clips replace same-named ones.
    pub clip_overrides: Option<Handle<Gltf>>,
}

/// A character's built animation rig: its clip graph, layers and feet.
///
/// Inserted together with the character's [`BoneIndex`] once its glTF and clips are loaded.
/// Observe `On<Add<AnimationRig>>` to attach things to its bones as soon as they exist.
#[derive(Component, Debug)]
pub struct AnimationRig {
    pub(crate) player: Entity,
    pub(crate) model: Entity,
    pub(crate) idle: AnimationNodeIndex,
    pub(crate) locomotion: LocomotionRig,
    pub(crate) gaits: Vec<GaitRig>,
    pub(crate) actions: ActionLayer,
    pub(crate) local_velocity: Vec2,
    pub(crate) physics_velocity: Vec3,
    pub(crate) last_position: Option<Vec3>,
    pub(crate) movement: f32,
    pub(crate) feet: Option<FootRig>,
    pub(crate) air: Option<AirRig>,
    pub(crate) retarget: Option<RetargetRig>,
    pub(crate) postures: Vec<PostureRig>,
}

impl AnimationRig {
    /// The entity with the `AnimationPlayer`.
    pub fn player(&self) -> Entity {
        self.player
    }

    /// Velocity in the character's frame (`x` right, `y` forward), smoothed.
    pub fn local_velocity(&self) -> Vec2 {
        self.local_velocity
    }

    /// The action it is playing.
    pub fn action(&self) -> Option<ActionStatus<'_>> {
        self.actions.status()
    }

    /// The claim it is playing and its priority.
    pub fn claim(&self) -> Option<(&str, u8)> {
        self.actions.claim()
    }

    /// Current weight of the action `name`, including any part fading out.
    pub fn action_weight(&self, name: &str) -> f32 {
        self.actions.weight_of(name)
    }

    /// Current weight of the landing clip.
    pub fn landing_weight(&self) -> f32 {
        self.air
            .as_ref()
            .map_or(0.0, |air| air.state.landing_weight(&air.settings))
    }

    pub(crate) fn full_body_weight(&self) -> f32 {
        self.actions.full_body_weight()
    }

    /// Whether the posture at `index` is fully held.
    pub fn posture_holding(&self, index: usize) -> bool {
        self.postures.get(index).is_some_and(PostureRig::is_holding)
    }
}

pub(crate) fn setup_rigs(
    mut commands: Commands,
    pending: Query<(Entity, &AnimationSet), Without<AnimationRig>>,
    sources: ClipSources,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    hierarchy: Hierarchy,
    mut players: Query<&mut AnimationPlayer>,
) {
    for (entity, set) in &pending {
        let Some(gltf) = sources.gltfs.get(&set.gltf) else {
            continue;
        };
        let Some((overrides, extras)) = loaded_libraries(set, &sources) else {
            continue;
        };
        let Some(player_entity) = hierarchy
            .children
            .iter_descendants(entity)
            .find(|descendant| players.contains(*descendant))
        else {
            attach_player(&mut commands, entity, gltf, &sources.nodes, &hierarchy);
            continue;
        };
        let Ok(mut player) = players.get_mut(player_entity) else {
            continue;
        };

        let skeleton = Skeleton {
            root: entity,
            player: player_entity,
            hierarchy: &hierarchy,
        };
        let rig_sources = RigSources {
            base: gltf,
            overrides,
            extras,
            clips: &sources.clips,
            nodes: &sources.nodes,
        };
        match build_rig(set, &rig_sources, &skeleton) {
            Ok(built) => {
                let index = BoneIndex::build(entity, &hierarchy.children, &hierarchy.names);
                install_rig(
                    &mut commands,
                    &mut graphs,
                    &mut player,
                    entity,
                    built,
                    index,
                );
            }
            Err(error) => {
                error!("Cannot animate {entity}: {error}");
                commands.entity(entity).remove::<AnimationSet>();
            }
        }
    }
}

fn install_rig(
    commands: &mut Commands,
    graphs: &mut Assets<AnimationGraph>,
    player: &mut AnimationPlayer,
    entity: Entity,
    (graph, rig): (AnimationGraph, AnimationRig),
    index: BoneIndex,
) {
    start_rig(player, &rig);
    commands
        .entity(rig.player)
        .insert(AnimationGraphHandle(graphs.add(graph)));
    for foot in rig.feet.iter().flat_map(|feet| &feet.feet) {
        commands.entity(foot.bone).insert(IkChain {
            weight: 0.0,
            ..IkChain::two_bone(Vec3::ZERO)
        });
    }
    commands.entity(entity).insert((rig, index));
}

type Libraries<'a> = (Option<&'a Gltf>, Vec<&'a Gltf>);

fn loaded_libraries<'a>(set: &AnimationSet, sources: &'a ClipSources) -> Option<Libraries<'a>> {
    let overrides = match &set.clip_overrides {
        Some(handle) => Some(sources.gltfs.get(handle)?),
        None => None,
    };
    let extras = set
        .extra_clips
        .iter()
        .map(|handle| sources.gltfs.get(handle))
        .collect::<Option<Vec<_>>>()?;
    Some((overrides, extras))
}

fn start_rig(player: &mut AnimationPlayer, rig: &AnimationRig) {
    player.play(rig.idle).repeat().set_weight(1.0);
    match &rig.locomotion {
        LocomotionRig::Directional { nodes, .. } => {
            for node in nodes {
                player.play(*node).repeat().set_weight(0.0);
            }
        }
        LocomotionRig::Bands(bands) => crate::bands::start_bands(player, bands),
    }
    for node in rig.gaits.iter().flat_map(|gait| gait.nodes) {
        player.play(node).repeat().set_weight(0.0);
    }
    for posture in &rig.postures {
        player.play(posture.hold).repeat().set_weight(0.0);
    }
}
