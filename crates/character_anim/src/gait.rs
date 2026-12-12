use bevy::animation::graph::AnimationMask;
use bevy::prelude::*;

use crate::rig::{Directional, LocomotionClip, RigGraph};

const GAIT_BLEND_TIME: f32 = 0.2;

/// Which of the set's `gaits` the character walks with; `None` uses the base locomotion.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ActiveGait(pub Option<usize>);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GaitRig {
    pub nodes: [AnimationNodeIndex; 8],
    pub stride_speeds: [f32; 8],
    pub blend: f32,
}

pub(crate) fn blend_gaits(gaits: &mut [GaitRig], active: Option<usize>, delta: f32) -> f32 {
    let step = delta / GAIT_BLEND_TIME;
    for (index, gait) in gaits.iter_mut().enumerate() {
        let wanted = if active == Some(index) { 1.0 } else { 0.0 };
        gait.blend += (wanted - gait.blend).clamp(-step, step);
    }
    gaits.iter().map(|gait| gait.blend).sum::<f32>().min(1.0)
}

pub(crate) fn build_gaits(
    gaits: &[Directional<LocomotionClip>],
    graph: &mut RigGraph,
    mask: AnimationMask,
) -> Result<Vec<GaitRig>, String> {
    gaits
        .iter()
        .map(|gait| {
            let clips = gait.clone().into_array();
            let mut nodes = [AnimationNodeIndex::new(0); 8];
            let mut stride_speeds = [0.0; 8];
            for (index, clip) in clips.iter().enumerate() {
                nodes[index] = graph.add(&clip.name, mask)?;
                stride_speeds[index] = clip.stride_speed;
            }
            Ok(GaitRig {
                nodes,
                stride_speeds,
                blend: 0.0,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn gaits(count: usize) -> Vec<GaitRig> {
        (0..count)
            .map(|_| GaitRig {
                nodes: [AnimationNodeIndex::new(0); 8],
                stride_speeds: [1.0; 8],
                blend: 0.0,
            })
            .collect()
    }

    fn run(gaits: &mut [GaitRig], active: Option<usize>, seconds: f32) -> f32 {
        let mut total = 0.0;
        for _ in 0..(seconds / STEP).round() as usize {
            total = blend_gaits(gaits, active, STEP);
        }
        total
    }

    #[test]
    fn a_gait_blends_in_and_back_out() {
        let mut gaits = gaits(1);
        let halfway = run(&mut gaits, Some(0), GAIT_BLEND_TIME / 2.0);
        assert!((halfway - 0.5).abs() < 0.1, "{halfway}");
        assert!((run(&mut gaits, Some(0), GAIT_BLEND_TIME) - 1.0).abs() < 1e-5);
        assert!(run(&mut gaits, None, GAIT_BLEND_TIME * 1.1) < 1e-5);
    }

    #[test]
    fn switching_gaits_never_exceeds_full_weight() {
        let mut gaits = gaits(2);
        run(&mut gaits, Some(0), 1.0);
        for _ in 0..30 {
            assert!(blend_gaits(&mut gaits, Some(1), STEP) <= 1.0 + 1e-6);
        }
    }

    #[test]
    fn an_unknown_gait_keeps_the_default_locomotion() {
        let mut gaits = gaits(1);
        assert_eq!(run(&mut gaits, Some(4), 1.0), 0.0);
    }
}
