//! Speed-banded locomotion for characters that always face where they move: forward clips
//! for rising speeds (walk, jog, sprint) blended by the real ground speed. Every band plays
//! all the time at a rate that gives them one shared cycle, so feet stay in step while two
//! bands blend.

use bevy::prelude::*;

use crate::rig::{FULL_BODY, LocomotionClip, RigGraph};

const MIN_PLAYBACK_RATE: f32 = 0.5;
const MAX_PLAYBACK_RATE: f32 = 2.0;

/// A forward locomotion clip and the ground speed it stands for.
#[derive(Debug, Clone, PartialEq)]
pub struct SpeedBand {
    /// The clip and the speed it was authored at.
    pub clip: LocomotionClip,
    /// The ground speed at which this band plays alone, in metres per second.
    pub speed: f32,
    /// Where in the clip (0 to 1) the same foot lands as at the start of the first band's.
    pub phase: f32,
}

impl SpeedBand {
    /// A band playing `clip` alone at `speed`, in phase with the first band.
    pub fn new(clip: LocomotionClip, speed: f32) -> Self {
        Self {
            clip,
            speed,
            phase: 0.0,
        }
    }
}

/// A built band: its graph node and timing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BandRig {
    pub node: AnimationNodeIndex,
    pub stride_speed: f32,
    pub speed: f32,
    pub duration: f32,
    pub phase: f32,
}

/// Adds every band's clip to the graph, in order of speed.
pub(crate) fn build_bands(
    bands: &[SpeedBand],
    graph: &mut RigGraph,
) -> Result<Vec<BandRig>, String> {
    let mut built = bands
        .iter()
        .map(|band| {
            let clip = graph.clip(&band.clip.name)?;
            let duration = graph.duration(&clip);
            if duration <= 0.0 {
                return Err(format!("the band clip `{}` has no length", band.clip.name));
            }
            Ok(BandRig {
                node: graph.add_clip(clip, FULL_BODY),
                stride_speed: band.clip.stride_speed,
                speed: band.speed,
                duration,
                phase: band.phase,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    built.sort_by(|a, b| a.speed.total_cmp(&b.speed));
    Ok(built)
}

/// Each band's weight at ground speed `speed`: the two bands around it share the weight
/// linearly; below the first band or above the last, that band plays alone.
pub(crate) fn band_weights(speeds: &[f32], speed: f32) -> Vec<f32> {
    let mut weights = vec![0.0; speeds.len()];
    let Some(last) = speeds.len().checked_sub(1) else {
        return weights;
    };
    let upper = speeds.iter().position(|band| *band >= speed);
    match upper {
        Some(0) => weights[0] = 1.0,
        None => weights[last] = 1.0,
        Some(index) => {
            let low = speeds[index - 1];
            let share = (speed - low) / (speeds[index] - low).max(f32::EPSILON);
            weights[index - 1] = 1.0 - share;
            weights[index] = share;
        }
    }
    weights
}

/// The shared cycles per second at ground speed `speed`: each weighted band's own cycle rate
/// (its clip played fast enough for its stride to match the speed), blended by weight.
pub(crate) fn cycle_rate(bands: &[BandRig], weights: &[f32], speed: f32) -> f32 {
    bands
        .iter()
        .zip(weights)
        .map(|(band, weight)| {
            let playback = (speed / band.stride_speed.max(f32::EPSILON))
                .clamp(MIN_PLAYBACK_RATE, MAX_PLAYBACK_RATE);
            weight * playback / band.duration
        })
        .sum()
}

/// Starts every band looping, each at its phase.
pub(crate) fn start_bands(player: &mut AnimationPlayer, bands: &[BandRig]) {
    for band in bands {
        player
            .play(band.node)
            .repeat()
            .set_weight(0.0)
            .seek_to(band.phase * band.duration);
    }
}

/// Weights the bands for ground speed `speed` under the share `moving` and keeps their
/// cycles locked together.
pub(crate) fn drive_bands(
    player: &mut AnimationPlayer,
    bands: &[BandRig],
    speed: f32,
    moving: f32,
) {
    let speeds: Vec<f32> = bands.iter().map(|band| band.speed).collect();
    let weights = band_weights(&speeds, speed);
    let cycles = cycle_rate(bands, &weights, speed);
    for (band, weight) in bands.iter().zip(&weights) {
        if let Some(clip) = player.animation_mut(band.node) {
            clip.set_weight(weight * moving)
                .set_speed(cycles * band.duration);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEEDS: [f32; 3] = [1.4, 4.5, 7.0];

    fn band(stride_speed: f32, speed: f32, duration: f32) -> BandRig {
        BandRig {
            node: AnimationNodeIndex::new(0),
            stride_speed,
            speed,
            duration,
            phase: 0.0,
        }
    }

    #[test]
    fn at_a_band_speed_only_that_band_plays() {
        assert_eq!(band_weights(&SPEEDS, 4.5), vec![0.0, 1.0, 0.0]);
    }

    #[test]
    fn between_two_bands_they_share_the_weight() {
        let weights = band_weights(&SPEEDS, 5.75);

        assert!((weights[1] - 0.5).abs() < 1e-5);
        assert!((weights[2] - 0.5).abs() < 1e-5);
        assert_eq!(weights[0], 0.0);
    }

    #[test]
    fn outside_the_bands_the_nearest_plays_alone() {
        assert_eq!(band_weights(&SPEEDS, 0.3), vec![1.0, 0.0, 0.0]);
        assert_eq!(band_weights(&SPEEDS, 9.0), vec![0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_band_alone_cycles_as_fast_as_its_stride_needs() {
        let jog = band(5.0, 5.0, 1.0);

        let cycles = cycle_rate(&[jog], &[1.0], 4.0);

        assert!((cycles - 0.8).abs() < 1e-5);
    }

    #[test]
    fn blending_two_bands_lands_between_their_cycles() {
        let walk = band(1.0, 1.4, 1.2);
        let jog = band(5.0, 4.5, 0.9);
        let speed = 3.0;

        let alone_walk = cycle_rate(&[walk], &[1.0], speed);
        let alone_jog = cycle_rate(&[jog], &[1.0], speed);
        let blended = cycle_rate(&[walk, jog], &[0.5, 0.5], speed);

        assert!(blended > alone_jog.min(alone_walk) && blended < alone_jog.max(alone_walk));
    }

    #[test]
    fn playback_never_crawls_or_races() {
        let jog = band(5.0, 5.0, 1.0);

        assert!((cycle_rate(&[jog], &[1.0], 0.1) - MIN_PLAYBACK_RATE).abs() < 1e-5);
        assert!((cycle_rate(&[jog], &[1.0], 50.0) - MAX_PLAYBACK_RATE).abs() < 1e-5);
    }
}
