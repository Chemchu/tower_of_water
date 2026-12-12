use glam::{Quat, Vec3};

use crate::{IkError, IkSolver};

const SEED_BEND: f32 = 0.05;

/// FABRIK (forward and backward reaching) for chains of any length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fabrik {
    /// Most forward-and-backward passes per solve.
    pub iterations: usize,
    /// Distance from the target at which the solve stops early.
    pub tolerance: f32,
}

impl Default for Fabrik {
    fn default() -> Self {
        Self {
            iterations: 10,
            tolerance: 1e-3,
        }
    }
}

impl Fabrik {
    /// A solver with the given pass limit and tolerance.
    pub fn new(iterations: usize, tolerance: f32) -> Self {
        Self {
            iterations,
            tolerance,
        }
    }
}

impl IkSolver for Fabrik {
    fn solve(&self, joints: &mut [Vec3], target: Vec3, pole: Option<Vec3>) -> Result<(), IkError> {
        if joints.len() < 2 {
            return Err(IkError::WrongJointCount {
                expected: 2,
                found: joints.len(),
            });
        }
        let lengths: Vec<f32> = joints
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .collect();
        let reach: f32 = lengths.iter().sum();
        let root = joints[0];
        let last = joints.len() - 1;

        if root.distance(target) >= reach {
            let direction = (target - root)
                .try_normalize()
                .unwrap_or_else(|| (joints[last] - root).normalize_or(Vec3::Y));
            for index in 1..joints.len() {
                joints[index] = joints[index - 1] + direction * lengths[index - 1];
            }
            return Ok(());
        }

        if let Some(pole) = pole {
            seed_bend(joints, target, pole, &lengths);
        }

        for _ in 0..self.iterations {
            if joints[last].distance(target) <= self.tolerance {
                break;
            }
            joints[last] = target;
            for index in (0..last).rev() {
                let direction = toward(joints[index + 1], joints[index], joints[index + 1] - root);
                joints[index] = joints[index + 1] + direction * lengths[index];
            }
            joints[0] = root;
            for index in 1..joints.len() {
                let direction = toward(joints[index - 1], joints[index], target - root);
                joints[index] = joints[index - 1] + direction * lengths[index - 1];
            }
        }

        if let Some(pole) = pole {
            bend_towards(joints, pole);
        }
        Ok(())
    }
}

fn toward(from: Vec3, to: Vec3, fallback: Vec3) -> Vec3 {
    (to - from)
        .try_normalize()
        .unwrap_or_else(|| fallback.normalize_or(Vec3::Y))
}

fn seed_bend(joints: &mut [Vec3], target: Vec3, pole: Vec3, lengths: &[f32]) {
    let root = joints[0];
    let Some(axis) = (target - root).try_normalize() else {
        return;
    };
    let offset = pole - root;
    let Some(side) = (offset - axis * offset.dot(axis)).try_normalize() else {
        return;
    };
    let last = joints.len() - 1;
    for (joint, length) in joints[1..last].iter_mut().zip(lengths) {
        *joint += side * length * SEED_BEND;
    }
}

fn bend_towards(joints: &mut [Vec3], pole: Vec3) {
    let root = joints[0];
    let tip = joints[joints.len() - 1];
    let Some(axis) = (tip - root).try_normalize() else {
        return;
    };
    let flatten = |point: Vec3| {
        let offset = point - root;
        offset - axis * offset.dot(axis)
    };
    let interior = &joints[1..joints.len() - 1];
    let bend: Vec3 = interior.iter().map(|joint| flatten(*joint)).sum();
    let (Some(bend), Some(wanted)) = (bend.try_normalize(), flatten(pole).try_normalize()) else {
        return;
    };
    let angle = bend.cross(wanted).dot(axis).atan2(bend.dot(wanted));
    let rotation = Quat::from_axis_angle(axis, angle);
    let last = joints.len() - 1;
    for joint in &mut joints[1..last] {
        *joint = root + rotation * (*joint - root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f32 = 1e-3;

    fn tail(segments: usize) -> Vec<Vec3> {
        (0..=segments)
            .map(|index| Vec3::new(index as f32 * 0.5, 0.0, (index as f32 * 0.7).sin() * 0.1))
            .collect()
    }

    fn lengths(joints: &[Vec3]) -> Vec<f32> {
        joints
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .collect()
    }

    fn assert_lengths_kept(before: &[Vec3], after: &[Vec3]) {
        for (a, b) in lengths(before).iter().zip(lengths(after)) {
            assert!((a - b).abs() < 1e-4, "bone length {a} became {b}");
        }
    }

    #[test]
    fn reaches_a_reachable_target_and_keeps_bone_lengths() {
        let original = tail(5);
        let mut joints = original.clone();
        let target = Vec3::new(1.2, 1.0, 0.4);
        Fabrik::default().solve(&mut joints, target, None).unwrap();
        assert!(joints[5].distance(target) <= TOLERANCE * 2.0);
        assert_eq!(joints[0], original[0]);
        assert_lengths_kept(&original, &joints);
    }

    #[test]
    fn unreachable_targets_straighten_the_chain_towards_them() {
        let original = tail(4);
        let mut joints = original.clone();
        let target = Vec3::new(0.0, 10.0, 0.0);
        Fabrik::default().solve(&mut joints, target, None).unwrap();
        let reach: f32 = lengths(&original).iter().sum();
        assert!(joints[4].distance(Vec3::new(0.0, reach, 0.0)) < 1e-4);
        assert_lengths_kept(&original, &joints);
    }

    #[test]
    fn a_target_already_at_the_tip_changes_nothing() {
        let original = tail(4);
        let mut joints = original.clone();
        Fabrik::default()
            .solve(&mut joints, original[4], None)
            .unwrap();
        for (a, b) in original.iter().zip(&joints) {
            assert!(a.distance(*b) < 1e-6);
        }
    }

    #[test]
    fn the_pole_chooses_the_bend_side() {
        let original = vec![
            Vec3::ZERO,
            Vec3::new(0.5, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.5, 0.0, 0.0),
        ];
        let target = Vec3::new(0.9, 0.0, 0.0);
        for side in [-1.0, 1.0] {
            let mut start = original.clone();
            start[1].z += 0.01 * -side;
            let mut joints = start.clone();
            Fabrik::default()
                .solve(&mut joints, target, Some(Vec3::new(0.75, 0.0, side)))
                .unwrap();
            assert!(joints[3].distance(target) < 0.01);
            assert!(
                joints[1].z * side > 0.0 && joints[2].z * side > 0.0,
                "{joints:?}"
            );
            assert_lengths_kept(&start, &joints);
        }
    }

    #[test]
    fn a_straight_chain_bends_towards_the_pole() {
        let original = vec![Vec3::ZERO, Vec3::X * 0.5, Vec3::X, Vec3::X * 1.5];
        let mut joints = original.clone();
        let target = Vec3::X;
        Fabrik::default()
            .solve(&mut joints, target, Some(Vec3::new(0.75, 1.0, 0.0)))
            .unwrap();
        assert!(joints[3].distance(target) < 0.01);
        assert!(joints[1].y > 0.1 && joints[2].y > 0.1, "{joints:?}");
        assert_lengths_kept(&original, &joints);
    }

    #[test]
    fn a_single_bone_points_at_the_target() {
        let mut joints = vec![Vec3::ZERO, Vec3::X];
        Fabrik::default()
            .solve(&mut joints, Vec3::new(0.0, 0.0, 0.5), None)
            .unwrap();
        assert!(joints[1].distance(Vec3::new(0.0, 0.0, 1.0)) < 1e-4);
    }

    #[test]
    fn needs_at_least_one_bone() {
        let mut joints = vec![Vec3::ZERO];
        assert_eq!(
            Fabrik::default().solve(&mut joints, Vec3::X, None),
            Err(IkError::WrongJointCount {
                expected: 2,
                found: 1
            })
        );
    }

    #[test]
    fn more_iterations_get_closer() {
        let original = tail(8);
        let target = Vec3::new(1.0, 1.5, -0.5);
        let error = |iterations| {
            let mut joints = original.clone();
            Fabrik::new(iterations, 0.0)
                .solve(&mut joints, target, None)
                .unwrap();
            joints[8].distance(target)
        };
        assert!(error(20) <= error(2));
        assert!(error(20) < 1e-3);
    }
}
