use glam::Vec3;

use crate::{IkError, IkSolver};

/// Analytic two-bone IK (hip–knee–ankle, shoulder–elbow–wrist), exact in one step.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct TwoBone;

impl TwoBone {
    /// Solves a root–mid–tip chain toward `target`, bending in the plane of `pole` (or of the
    /// current mid joint); the target is clamped to what the bones can reach.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::Vec3;
    /// use ik::TwoBone;
    ///
    /// let [root, mid, tip] = TwoBone::solve_joints(
    ///     Vec3::ZERO,
    ///     Vec3::new(0.0, -1.0, 0.0),
    ///     Vec3::new(0.0, -2.0, 0.0),
    ///     Vec3::new(0.5, -1.5, 0.0),
    ///     Some(Vec3::new(0.0, -1.0, 1.0)),
    /// );
    /// assert!((tip - Vec3::new(0.5, -1.5, 0.0)).length() < 1e-4);
    /// assert!((mid - root).length() - 1.0 < 1e-4);
    /// ```
    pub fn solve_joints(
        root: Vec3,
        mid: Vec3,
        tip: Vec3,
        target: Vec3,
        pole: Option<Vec3>,
    ) -> [Vec3; 3] {
        let upper = root.distance(mid);
        let lower = mid.distance(tip);
        let to_target = target - root;
        let Some(direction) = to_target.try_normalize() else {
            return [root, mid, tip];
        };

        let distance = to_target
            .length()
            .clamp((upper - lower).abs(), upper + lower);
        let bend = bend_direction(root, direction, pole.unwrap_or(mid))
            .or_else(|| bend_direction(root, direction, mid))
            .unwrap_or_else(|| direction.any_orthonormal_vector());

        let cos_root = if upper * distance > f32::EPSILON {
            ((upper * upper + distance * distance - lower * lower) / (2.0 * upper * distance))
                .clamp(-1.0, 1.0)
        } else {
            1.0
        };
        let sin_root = (1.0 - cos_root * cos_root).max(0.0).sqrt();

        let new_mid = root + direction * (upper * cos_root) + bend * (upper * sin_root);
        let new_tip = root + direction * distance;
        [root, new_mid, new_tip]
    }
}

fn bend_direction(root: Vec3, direction: Vec3, hint: Vec3) -> Option<Vec3> {
    let offset = hint - root;
    (offset - direction * offset.dot(direction)).try_normalize()
}

impl IkSolver for TwoBone {
    fn solve(&self, joints: &mut [Vec3], target: Vec3, pole: Option<Vec3>) -> Result<(), IkError> {
        let [root, mid, tip] = joints else {
            return Err(IkError::WrongJointCount {
                expected: 3,
                found: joints.len(),
            });
        };
        [*root, *mid, *tip] = Self::solve_joints(*root, *mid, *tip, target, pole);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f32 = 1e-4;

    fn leg() -> [Vec3; 3] {
        [
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 0.5, -0.1),
            Vec3::new(0.0, 0.0, 0.0),
        ]
    }

    fn lengths(joints: &[Vec3; 3]) -> (f32, f32) {
        (joints[0].distance(joints[1]), joints[1].distance(joints[2]))
    }

    fn assert_close(a: Vec3, b: Vec3) {
        assert!(a.distance(b) < EPSILON, "{a} != {b}");
    }

    #[test]
    fn reaches_a_reachable_target_and_keeps_bone_lengths() {
        let [root, mid, tip] = leg();
        let target = Vec3::new(0.1, 0.3, 0.05);
        let solved = TwoBone::solve_joints(root, mid, tip, target, None);
        assert_close(solved[2], target);
        let (a, b) = lengths(&leg());
        let (sa, sb) = lengths(&solved);
        assert!((a - sa).abs() < EPSILON && (b - sb).abs() < EPSILON);
    }

    #[test]
    fn the_knee_bends_towards_the_pole() {
        let [root, mid, tip] = leg();
        let target = Vec3::new(0.0, 0.4, 0.0);
        for pole_z in [-1.0, 1.0] {
            let pole = Vec3::new(0.0, 0.5, pole_z);
            let solved = TwoBone::solve_joints(root, mid, tip, target, Some(pole));
            assert!(
                solved[1].z * pole_z > 0.0,
                "knee {} with pole z {pole_z}",
                solved[1]
            );
        }
    }

    #[test]
    fn without_a_pole_the_current_bend_plane_is_kept() {
        let [root, mid, tip] = leg();
        let solved = TwoBone::solve_joints(root, mid, tip, tip, None);
        assert_close(solved[1], mid);
        assert_close(solved[2], tip);
    }

    #[test]
    fn unreachable_targets_straighten_the_chain_towards_them() {
        let [root, mid, tip] = leg();
        let (a, b) = lengths(&leg());
        let target = Vec3::new(0.0, -5.0, 0.0);
        let solved = TwoBone::solve_joints(root, mid, tip, target, None);
        assert_close(solved[2], root + Vec3::NEG_Y * (a + b));
        assert!(solved[1].distance(root + Vec3::NEG_Y * a) < 1e-3);
    }

    #[test]
    fn targets_too_close_fold_the_chain() {
        let root = Vec3::new(0.0, 1.0, 0.0);
        let mid = Vec3::new(0.0, 0.4, -0.05);
        let tip = Vec3::ZERO;
        let shortest = (root.distance(mid) - mid.distance(tip)).abs();
        let solved = TwoBone::solve_joints(root, mid, tip, root + Vec3::NEG_Y * 0.05, None);
        assert!((solved[2].distance(root) - shortest).abs() < EPSILON);
    }

    #[test]
    fn a_straight_chain_still_bends_somewhere() {
        let root = Vec3::new(0.0, 1.0, 0.0);
        let mid = Vec3::new(0.0, 0.5, 0.0);
        let tip = Vec3::ZERO;
        let solved = TwoBone::solve_joints(root, mid, tip, Vec3::new(0.0, 0.3, 0.0), None);
        assert!(solved.iter().all(|joint| joint.is_finite()));
        assert_close(solved[2], Vec3::new(0.0, 0.3, 0.0));
    }

    #[test]
    fn the_solver_trait_checks_the_joint_count() {
        let mut joints = [Vec3::ZERO; 4];
        assert_eq!(
            TwoBone.solve(&mut joints, Vec3::X, None),
            Err(IkError::WrongJointCount {
                expected: 3,
                found: 4
            })
        );
        let mut joints = leg();
        let target = Vec3::new(0.0, 0.2, 0.1);
        TwoBone.solve(&mut joints, target, None).unwrap();
        assert_close(joints[2], target);
    }
}
