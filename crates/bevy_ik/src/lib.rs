//! Inverse kinematics on Bevy bones: put an [`IkChain`] on the tip bone of a chain and it is
//! solved toward its target every frame in `PostUpdate`, after animation and before
//! transform propagation ([`IkSystems::Solve`]), blended with the animated pose by its
//! weight.
//!
//! The solvers are in the `ik` crate.

#![warn(missing_docs)]

use bevy::app::AnimationSystems;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bevy_skeleton::world_transform;
use ik::{Fabrik, IkSolver, TwoBone, bone_rotations};

const BEND_HINT_WEIGHT: f32 = 0.02;

/// IK sets in `PostUpdate`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum IkSystems {
    /// Solves every [`IkChain`], after animation and before transform propagation.
    Solve,
}

/// Solves IK chains in [`IkSystems::Solve`].
pub struct IkPlugin;

impl Plugin for IkPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            PostUpdate,
            IkSystems::Solve
                .after(AnimationSystems)
                .before(TransformSystems::Propagate),
        )
        .add_systems(PostUpdate, solve_chains.in_set(IkSystems::Solve));
    }
}

/// Which solver a chain uses.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Solver {
    /// Exact two-bone IK (the default); without a pole it bends the way the animation does.
    #[default]
    TwoBone,
    /// FABRIK over a longer chain.
    Fabrik {
        /// Bones above the tip.
        bones: usize,
        /// Most passes per solve.
        iterations: usize,
        /// Distance from the target at which the solve stops early.
        tolerance: f32,
    },
}

impl Solver {
    /// How many bones the chain spans above its tip.
    pub fn bones(&self) -> usize {
        match self {
            Solver::TwoBone => 2,
            Solver::Fabrik { bones, .. } => *bones,
        }
    }

    fn uses_animated_pole(&self) -> bool {
        matches!(self, Solver::TwoBone)
    }

    fn solve(
        &self,
        joints: &mut [Vec3],
        target: Vec3,
        pole: Option<Vec3>,
    ) -> Result<(), ik::IkError> {
        match self {
            Solver::TwoBone => TwoBone.solve(joints, target, pole),
            Solver::Fabrik {
                iterations,
                tolerance,
                ..
            } => Fabrik::new(*iterations, *tolerance).solve(joints, target, pole),
        }
    }
}

/// What happens to the tip bone's own rotation.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum TipRotation {
    /// It turns with the bone above it.
    Follow,
    /// It keeps its animated rotation (the default).
    #[default]
    KeepAnimated,
    /// It blends toward this world rotation by the chain's weight.
    World(Quat),
}

/// An IK chain ending at this bone, solved toward `target` each frame.
///
/// # Examples
///
/// ```
/// use bevy::prelude::*;
/// use bevy_ik::prelude::*;
///
/// fn plant_foot(mut feet: Query<&mut IkChain>, ground: Vec3) {
///     for mut chain in &mut feet {
///         chain.target = ground;
///         chain.weight = 1.0;
///     }
/// }
/// # let _ = IkChain::two_bone(Vec3::ZERO);
/// ```
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct IkChain {
    /// The solver and the number of bones it spans.
    pub solver: Solver,
    /// Where the tip should reach, in world space.
    pub target: Vec3,
    /// A world point the chain bends toward; `None` uses the animated bend.
    pub pole: Option<Vec3>,
    /// A world direction that nudges the animated bend, for chains that are nearly straight.
    pub bend_hint: Option<Vec3>,
    /// How much of the solve is applied over the animated pose, from 0 (none) to 1.
    pub weight: f32,
    /// What happens to the tip's rotation.
    pub tip_rotation: TipRotation,
}

impl IkChain {
    /// A FABRIK chain of `bones` bones above the tip, reaching for `target`.
    pub fn fabrik(target: Vec3, bones: usize) -> Self {
        Self {
            solver: Solver::Fabrik {
                bones,
                iterations: 10,
                tolerance: 1e-3,
            },
            ..Self::two_bone(target)
        }
    }

    /// A two-bone chain reaching for `target`, at full weight, keeping the tip's animated rotation.
    pub fn two_bone(target: Vec3) -> Self {
        Self {
            solver: Solver::TwoBone,
            target,
            pole: None,
            bend_hint: None,
            weight: 1.0,
            tip_rotation: TipRotation::KeepAnimated,
        }
    }
}

fn chain_bones(tip: Entity, bones: usize, parents: &Query<&ChildOf>) -> Option<Vec<Entity>> {
    let mut chain = vec![tip];
    for _ in 0..bones {
        let parent = parents.get(*chain.last()?).ok()?.parent();
        chain.push(parent);
    }
    chain.reverse();
    Some(chain)
}

fn animated_pole(joints: &[Vec3], bend_hint: Option<Vec3>) -> Option<Vec3> {
    let root = *joints.first()?;
    let tip = *joints.last()?;
    let mid = joints[joints.len() / 2];
    let axis = (tip - root).normalize_or_zero();
    let offset = mid - root;
    let bend = offset - axis * offset.dot(axis)
        + bend_hint.unwrap_or(Vec3::ZERO).normalize_or_zero() * BEND_HINT_WEIGHT;
    bend.try_normalize().map(|bend| root + bend)
}

type Chain = (Transform, Vec<Transform>);

fn chain_worlds(
    bones: &[Entity],
    parents: &Query<&ChildOf>,
    transforms: &Query<&mut Transform>,
) -> Option<Chain> {
    let parent_world = parents
        .get(bones[0])
        .map_or(Transform::IDENTITY, |child_of| {
            world_transform(child_of.parent(), parents, transforms)
        });
    let mut worlds = Vec::with_capacity(bones.len());
    let mut current = parent_world;
    for &bone in bones {
        current = current.mul_transform(*transforms.get(bone).ok()?);
        worlds.push(current);
    }
    Some((parent_world, worlds))
}

fn solve_positions(tip: Entity, chain: &IkChain, worlds: &[Transform]) -> Option<Vec<Quat>> {
    let original: Vec<Vec3> = worlds.iter().map(|world| world.translation).collect();
    let animated_tip = *original.last()?;
    let target = animated_tip.lerp(chain.target, chain.weight.min(1.0));
    let pole = chain.pole.or_else(|| {
        chain
            .solver
            .uses_animated_pole()
            .then(|| animated_pole(&original, chain.bend_hint))
            .flatten()
    });
    let mut solved = original.clone();
    if let Err(error) = chain.solver.solve(&mut solved, target, pole) {
        warn!("IK chain on {tip} failed: {error}");
        return None;
    }
    Some(bone_rotations(&original, &solved))
}

fn tip_rotation(chain: &IkChain, deltas: &[Quat], animated: Quat) -> Quat {
    match chain.tip_rotation {
        TipRotation::Follow => deltas.last().copied().unwrap_or(Quat::IDENTITY) * animated,
        TipRotation::KeepAnimated => animated,
        TipRotation::World(rotation) => animated.slerp(rotation, chain.weight.min(1.0)),
    }
}

fn write_rotations(
    bones: &[Entity],
    (parent_world, worlds): &Chain,
    deltas: &[Quat],
    tip: Quat,
    transforms: &mut Query<&mut Transform>,
) {
    let mut parent_rotation = parent_world.rotation;
    for (index, &bone) in bones.iter().enumerate() {
        let world_rotation = deltas
            .get(index)
            .map_or(tip, |delta| *delta * worlds[index].rotation);
        if let Ok(mut transform) = transforms.get_mut(bone) {
            transform.rotation = (parent_rotation.inverse() * world_rotation).normalize();
        }
        parent_rotation = world_rotation;
    }
}

fn solve_chains(
    chains: Query<(Entity, &IkChain)>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    for (tip, chain) in &chains {
        if chain.weight <= 0.0 {
            continue;
        }
        let Some(bones) = chain_bones(tip, chain.solver.bones(), &parents) else {
            continue;
        };
        let Some(worlds) = chain_worlds(&bones, &parents, &transforms) else {
            continue;
        };
        let Some(deltas) = solve_positions(tip, chain, &worlds.1) else {
            continue;
        };
        let animated_tip = worlds
            .1
            .last()
            .map_or(Quat::IDENTITY, |world| world.rotation);
        let tip = tip_rotation(chain, &deltas, animated_tip);
        write_rotations(&bones, &worlds, &deltas, tip, &mut transforms);
    }
}

/// The types most users need.
pub mod prelude {
    pub use crate::{IkChain, IkPlugin, IkSystems, Solver, TipRotation};
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Leg {
        world: World,
        hip: Entity,
        knee: Entity,
        foot: Entity,
    }

    fn leg() -> Leg {
        let mut world = World::new();
        let body = world
            .spawn(
                Transform::from_xyz(2.0, 1.0, -1.0)
                    .with_rotation(Quat::from_rotation_y(0.8))
                    .with_scale(Vec3::splat(1.0)),
            )
            .id();
        let hip = world
            .spawn((Transform::from_xyz(0.1, 0.0, 0.0), ChildOf(body)))
            .id();
        let knee = world
            .spawn((Transform::from_xyz(0.0, -0.45, -0.05), ChildOf(hip)))
            .id();
        let foot = world
            .spawn((Transform::from_xyz(0.0, -0.45, 0.05), ChildOf(knee)))
            .id();
        Leg {
            world,
            hip,
            knee,
            foot,
        }
    }

    fn world_of(world: &mut World, entity: Entity) -> Transform {
        let mut state =
            bevy::ecs::system::SystemState::<(Query<&ChildOf>, Query<&mut Transform>)>::new(world);
        let (parents, transforms) = state.get_mut(world).unwrap();
        world_transform(entity, &parents, &transforms)
    }

    fn solve(world: &mut World) {
        let mut schedule = Schedule::default();
        schedule.add_systems(solve_chains);
        schedule.run(world);
    }

    #[test]
    fn the_foot_reaches_the_target_under_a_moved_and_rotated_body() {
        let mut leg = leg();
        let animated = world_of(&mut leg.world, leg.foot).translation;
        let target = animated + Vec3::new(0.05, 0.2, 0.1);
        leg.world
            .entity_mut(leg.foot)
            .insert(IkChain::two_bone(target));
        solve(&mut leg.world);
        let reached = world_of(&mut leg.world, leg.foot).translation;
        assert!(reached.distance(target) < 1e-4, "{reached} != {target}");
    }

    #[test]
    fn keep_animated_preserves_the_foot_world_rotation() {
        let mut leg = leg();
        let before = world_of(&mut leg.world, leg.foot);
        leg.world
            .entity_mut(leg.foot)
            .insert(IkChain::two_bone(before.translation + Vec3::Y * 0.25));
        solve(&mut leg.world);
        let after = world_of(&mut leg.world, leg.foot);
        assert!(after.rotation.angle_between(before.rotation) < 1e-4);
    }

    #[test]
    fn world_tip_rotation_is_applied() {
        let mut leg = leg();
        let before = world_of(&mut leg.world, leg.foot);
        let wanted = Quat::from_rotation_x(0.3);
        leg.world.entity_mut(leg.foot).insert(IkChain {
            tip_rotation: TipRotation::World(wanted),
            ..IkChain::two_bone(before.translation)
        });
        solve(&mut leg.world);
        let after = world_of(&mut leg.world, leg.foot);
        assert!(after.rotation.angle_between(wanted) < 1e-4);
    }

    #[test]
    fn targeting_the_animated_pose_changes_nothing() {
        let mut leg = leg();
        let before: Vec<Quat> = [leg.hip, leg.knee, leg.foot]
            .map(|bone| leg.world.get::<Transform>(bone).unwrap().rotation)
            .to_vec();
        let animated = world_of(&mut leg.world, leg.foot).translation;
        leg.world
            .entity_mut(leg.foot)
            .insert(IkChain::two_bone(animated));
        solve(&mut leg.world);
        for (bone, old) in [leg.hip, leg.knee, leg.foot].iter().zip(before) {
            let new = leg.world.get::<Transform>(*bone).unwrap().rotation;
            assert!(new.angle_between(old) < 1e-4);
        }
    }

    #[test]
    fn raising_the_foot_forward_keeps_the_knee_bending_forward() {
        let mut world = World::new();
        let hip = world.spawn(Transform::from_xyz(0.0, 1.0, 0.0)).id();
        let knee = world
            .spawn((Transform::from_xyz(0.0, -0.45, -0.03), ChildOf(hip)))
            .id();
        let foot = world
            .spawn((Transform::from_xyz(0.0, -0.45, 0.13), ChildOf(knee)))
            .id();
        let animated = world_of(&mut world, foot).translation;
        let forward = Vec3::NEG_Z;
        let target = animated + Vec3::new(0.0, 0.25, -0.35);
        world.entity_mut(foot).insert(IkChain {
            bend_hint: Some(forward),
            ..IkChain::two_bone(target)
        });
        solve(&mut world);
        let hip_at = world_of(&mut world, hip).translation;
        let knee_at = world_of(&mut world, knee).translation;
        let foot_at = world_of(&mut world, foot).translation;
        assert!(foot_at.distance(target) < 1e-3);
        let axis = (foot_at - hip_at).normalize();
        let offset = knee_at - hip_at;
        let bend = offset - axis * offset.dot(axis);
        assert!(bend.dot(forward) > 0.0, "knee bends backward: {bend}");
    }

    #[test]
    fn a_straight_leg_bends_along_the_hint() {
        let mut world = World::new();
        let hip = world.spawn(Transform::from_xyz(0.0, 1.0, 0.0)).id();
        let knee = world
            .spawn((Transform::from_xyz(0.0, -0.45, 0.0), ChildOf(hip)))
            .id();
        let foot = world
            .spawn((Transform::from_xyz(0.0, -0.45, 0.0), ChildOf(knee)))
            .id();
        let animated = world_of(&mut world, foot).translation;
        world.entity_mut(foot).insert(IkChain {
            bend_hint: Some(Vec3::NEG_Z),
            ..IkChain::two_bone(animated + Vec3::Y * 0.2)
        });
        solve(&mut world);
        let knee_at = world_of(&mut world, knee).translation;
        assert!(knee_at.z < -0.05, "knee {knee_at}");
    }

    #[test]
    fn a_fabrik_chain_reaches_the_target_under_a_moved_body() {
        let mut world = World::new();
        let body = world
            .spawn(Transform::from_xyz(1.0, 0.5, -2.0).with_rotation(Quat::from_rotation_y(0.6)))
            .id();
        let mut parent = body;
        let mut segments = Vec::new();
        for index in 0..5 {
            let offset = if index == 0 {
                Vec3::ZERO
            } else {
                Vec3::new(0.0, 0.0, 0.3)
            };
            let segment = world
                .spawn((
                    Transform::from_translation(offset).with_rotation(Quat::from_rotation_x(0.1)),
                    ChildOf(parent),
                ))
                .id();
            segments.push(segment);
            parent = segment;
        }
        let tip = *segments.last().unwrap();
        let before: Vec<Vec3> = segments
            .iter()
            .map(|segment| world_of(&mut world, *segment).translation)
            .collect();
        let target = before[0] + Vec3::new(0.3, 0.5, 0.4);
        world.entity_mut(tip).insert(IkChain::fabrik(target, 4));
        solve(&mut world);
        let after: Vec<Vec3> = segments
            .iter()
            .map(|segment| world_of(&mut world, *segment).translation)
            .collect();
        assert!(after[4].distance(target) < 2e-3, "{} != {target}", after[4]);
        assert!(after[0].distance(before[0]) < 1e-5);
        for (old, new) in before.windows(2).zip(after.windows(2)) {
            assert!((old[0].distance(old[1]) - new[0].distance(new[1])).abs() < 1e-4);
        }
    }

    #[test]
    fn a_fabrik_chain_follows_a_pole() {
        let mut world = World::new();
        let root = world.spawn(Transform::IDENTITY).id();
        let mut parent = root;
        let mut segments = vec![root];
        for _ in 0..3 {
            let segment = world
                .spawn((Transform::from_xyz(0.5, 0.0, 0.0), ChildOf(parent)))
                .id();
            segments.push(segment);
            parent = segment;
        }
        world.entity_mut(parent).insert(IkChain {
            pole: Some(Vec3::new(0.75, 1.0, 0.0)),
            ..IkChain::fabrik(Vec3::new(1.0, 0.0, 0.0), 3)
        });
        solve(&mut world);
        let middle = world_of(&mut world, segments[1]).translation;
        assert!(middle.y > 0.1, "{middle}");
    }

    #[test]
    fn half_weight_moves_half_way() {
        let mut leg = leg();
        let animated = world_of(&mut leg.world, leg.foot).translation;
        let target = animated + Vec3::Y * 0.2;
        leg.world.entity_mut(leg.foot).insert(IkChain {
            weight: 0.5,
            ..IkChain::two_bone(target)
        });
        solve(&mut leg.world);
        let reached = world_of(&mut leg.world, leg.foot).translation;
        assert!(reached.distance(animated + Vec3::Y * 0.1) < 1e-4);
    }

    #[test]
    fn zero_weight_skips_the_chain() {
        let mut leg = leg();
        let animated = world_of(&mut leg.world, leg.foot).translation;
        leg.world.entity_mut(leg.foot).insert(IkChain {
            weight: 0.0,
            ..IkChain::two_bone(animated + Vec3::Y)
        });
        solve(&mut leg.world);
        assert!(
            world_of(&mut leg.world, leg.foot)
                .translation
                .distance(animated)
                < 1e-6
        );
    }
}
