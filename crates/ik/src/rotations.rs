use glam::{Quat, Vec3};

/// The rotation each bone needs, accumulated from the root, to move a chain from its
/// `original` joint positions to its `solved` ones; one rotation per bone (`joints - 1`).
pub fn bone_rotations(original: &[Vec3], solved: &[Vec3]) -> Vec<Quat> {
    let mut rotations = Vec::with_capacity(original.len().saturating_sub(1));
    let mut accumulated = Quat::IDENTITY;
    for (old, new) in original.windows(2).zip(solved.windows(2)) {
        let carried = accumulated * (old[1] - old[0]);
        let wanted = new[1] - new[0];
        let correction = match (carried.try_normalize(), wanted.try_normalize()) {
            (Some(from), Some(to)) => Quat::from_rotation_arc(from, to),
            _ => Quat::IDENTITY,
        };
        accumulated = (correction * accumulated).normalize();
        rotations.push(accumulated);
    }
    rotations
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TwoBone;

    fn rebuild(original: &[Vec3], rotations: &[Quat]) -> Vec<Vec3> {
        let mut joints = vec![original[0]];
        for (i, rotation) in rotations.iter().enumerate() {
            let next = joints[i] + *rotation * (original[i + 1] - original[i]);
            joints.push(next);
        }
        joints
    }

    #[test]
    fn rotations_reproduce_the_solved_joints() {
        let original = [
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.05, 0.5, -0.1),
            Vec3::new(0.0, 0.0, 0.02),
        ];
        let solved = TwoBone::solve_joints(
            original[0],
            original[1],
            original[2],
            Vec3::new(0.2, 0.35, 0.1),
            None,
        );
        let rotations = bone_rotations(&original, &solved);
        assert_eq!(rotations.len(), 2);
        for (rebuilt, wanted) in rebuild(&original, &rotations).iter().zip(&solved) {
            assert!(rebuilt.distance(*wanted) < 1e-4, "{rebuilt} != {wanted}");
        }
    }

    #[test]
    fn an_unchanged_chain_gives_identity_rotations() {
        let joints = [Vec3::ZERO, Vec3::Y, Vec3::new(0.0, 2.0, 1.0)];
        for rotation in bone_rotations(&joints, &joints) {
            assert!(rotation.angle_between(Quat::IDENTITY) < 1e-5);
        }
    }

    #[test]
    fn longer_chains_are_supported() {
        let original = [Vec3::ZERO, Vec3::X, Vec3::X * 2.0, Vec3::X * 3.0];
        let solved = [
            Vec3::ZERO,
            Vec3::Y,
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(1.0, 2.0, 0.0),
        ];
        let rotations = bone_rotations(&original, &solved);
        for (rebuilt, wanted) in rebuild(&original, &rotations).iter().zip(&solved) {
            assert!(rebuilt.distance(*wanted) < 1e-4);
        }
    }
}
