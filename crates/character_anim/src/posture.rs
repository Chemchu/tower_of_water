use bevy::animation::graph::AnimationMask;
use bevy::prelude::*;

use crate::rig::RigGraph;

const TRANSITION_FADE: f32 = 0.1;

/// A posture the body holds over locomotion, such as crawling.
#[derive(Debug, Clone, PartialEq)]
pub struct Posture {
    /// Clip held while in the posture.
    pub idle: String,
    /// Clip played going into it.
    pub enter: Option<String>,
    /// Clip played coming out of it.
    pub exit: Option<String>,
    /// Seconds to blend in and out.
    pub blend_time: f32,
}

/// Which of the set's `postures` the character is in; `None` is upright.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ActivePosture(pub Option<usize>);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Phase {
    Upright,
    Entering(f32),
    Holding,
    Exiting(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Weights {
    pub enter: f32,
    pub hold: f32,
    pub exit: f32,
}

impl Weights {
    pub fn lowered(&self) -> f32 {
        self.enter + self.hold + self.exit
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Restart {
    Enter,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Transition {
    pub node: Option<AnimationNodeIndex>,
    pub duration: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PostureRig {
    pub hold: AnimationNodeIndex,
    pub enter: Transition,
    pub exit: Transition,
    pub phase: Phase,
}

fn fade(elapsed: f32, duration: f32) -> (f32, f32) {
    let fade = TRANSITION_FADE.min(duration / 2.0).max(f32::EPSILON);
    let fade_in = (elapsed / fade).clamp(0.0, 1.0);
    let fade_out = ((elapsed - (duration - fade)) / fade).clamp(0.0, 1.0);
    (fade_in, fade_out)
}

impl PostureRig {
    pub fn advance(&mut self, active: bool, delta: f32) -> Option<Restart> {
        let (next, restart) = match self.phase {
            Phase::Upright if active => (Phase::Entering(0.0), Some(Restart::Enter)),
            Phase::Upright => (Phase::Upright, None),
            Phase::Entering(_) if !active => (Phase::Exiting(0.0), Some(Restart::Exit)),
            Phase::Entering(elapsed) if elapsed + delta >= self.enter.duration => {
                (Phase::Holding, None)
            }
            Phase::Entering(elapsed) => (Phase::Entering(elapsed + delta), None),
            Phase::Holding if !active => (Phase::Exiting(0.0), Some(Restart::Exit)),
            Phase::Holding => (Phase::Holding, None),
            Phase::Exiting(_) if active => (Phase::Entering(0.0), Some(Restart::Enter)),
            Phase::Exiting(elapsed) if elapsed + delta >= self.exit.duration => {
                (Phase::Upright, None)
            }
            Phase::Exiting(elapsed) => (Phase::Exiting(elapsed + delta), None),
        };
        self.phase = next;
        restart
    }

    pub fn weights(&self) -> Weights {
        match self.phase {
            Phase::Upright => Weights::default(),
            Phase::Holding => Weights {
                hold: 1.0,
                ..default()
            },
            Phase::Entering(elapsed) => {
                if self.enter.node.is_none() {
                    let hold = (elapsed / self.enter.duration.max(f32::EPSILON)).min(1.0);
                    return Weights { hold, ..default() };
                }
                let (fade_in, to_hold) = fade(elapsed, self.enter.duration);
                Weights {
                    enter: fade_in * (1.0 - to_hold),
                    hold: to_hold,
                    exit: 0.0,
                }
            }
            Phase::Exiting(elapsed) => {
                if self.exit.node.is_none() {
                    let upright = (elapsed / self.exit.duration.max(f32::EPSILON)).min(1.0);
                    return Weights {
                        hold: 1.0 - upright,
                        ..default()
                    };
                }
                let (fade_in, to_upright) = fade(elapsed, self.exit.duration);
                Weights {
                    enter: 0.0,
                    hold: 1.0 - fade_in,
                    exit: fade_in * (1.0 - to_upright),
                }
            }
        }
    }

    pub fn is_holding(&self) -> bool {
        self.phase == Phase::Holding
    }
}

fn build_transition(
    clip: Option<&String>,
    blend_time: f32,
    graph: &mut RigGraph,
    mask: AnimationMask,
) -> Result<Transition, String> {
    let Some(name) = clip else {
        return Ok(Transition {
            node: None,
            duration: blend_time,
        });
    };
    let handle = graph.clip(name)?;
    let duration = graph.duration(&handle);
    Ok(Transition {
        node: Some(graph.add_clip(handle, mask)),
        duration,
    })
}

pub(crate) fn build_postures(
    postures: &[Posture],
    graph: &mut RigGraph,
    mask: AnimationMask,
) -> Result<Vec<PostureRig>, String> {
    postures
        .iter()
        .map(|posture| {
            Ok(PostureRig {
                hold: graph.add(&posture.idle, mask)?,
                enter: build_transition(posture.enter.as_ref(), posture.blend_time, graph, mask)?,
                exit: build_transition(posture.exit.as_ref(), posture.blend_time, graph, mask)?,
                phase: Phase::Upright,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;
    const CLIP: f32 = 0.8;

    fn with_clips() -> PostureRig {
        let clip = |index| Transition {
            node: Some(AnimationNodeIndex::new(index)),
            duration: CLIP,
        };
        PostureRig {
            hold: AnimationNodeIndex::new(0),
            enter: clip(1),
            exit: clip(2),
            phase: Phase::Upright,
        }
    }

    fn blended(duration: f32) -> PostureRig {
        let none = Transition {
            node: None,
            duration,
        };
        PostureRig {
            hold: AnimationNodeIndex::new(0),
            enter: none,
            exit: none,
            phase: Phase::Upright,
        }
    }

    fn run(rig: &mut PostureRig, active: bool, seconds: f32) -> Vec<Restart> {
        (0..(seconds / STEP).round() as usize)
            .filter_map(|_| rig.advance(active, STEP))
            .collect()
    }

    #[test]
    fn activating_restarts_the_enter_clip_and_holds_once_it_ends() {
        let mut rig = with_clips();
        assert_eq!(rig.advance(true, STEP), Some(Restart::Enter));
        run(&mut rig, true, CLIP * 0.5);
        let middle = rig.weights();
        assert!((middle.enter - 1.0).abs() < 1e-5 && middle.hold == 0.0);
        run(&mut rig, true, CLIP);
        assert!(rig.is_holding());
        assert_eq!(rig.weights().hold, 1.0);
    }

    #[test]
    fn the_enter_clip_fades_in_from_standing_and_out_into_the_hold() {
        let mut rig = with_clips();
        rig.phase = Phase::Entering(TRANSITION_FADE / 2.0);
        assert!((rig.weights().enter - 0.5).abs() < 1e-4);
        rig.phase = Phase::Entering(CLIP - TRANSITION_FADE / 2.0);
        let weights = rig.weights();
        assert!((weights.enter - 0.5).abs() < 1e-4 && (weights.hold - 0.5).abs() < 1e-4);
    }

    #[test]
    fn deactivating_plays_the_exit_clip_back_to_upright() {
        let mut rig = with_clips();
        rig.phase = Phase::Holding;
        assert_eq!(rig.advance(false, STEP), Some(Restart::Exit));
        run(&mut rig, false, CLIP * 0.5);
        assert!((rig.weights().exit - 1.0).abs() < 1e-5);
        run(&mut rig, false, CLIP);
        assert_eq!(rig.phase, Phase::Upright);
        assert_eq!(rig.weights().lowered(), 0.0);
    }

    #[test]
    fn changing_your_mind_mid_transition_turns_around() {
        let mut rig = with_clips();
        run(&mut rig, true, CLIP * 0.3);
        assert_eq!(rig.advance(false, STEP), Some(Restart::Exit));
        assert!(matches!(rig.phase, Phase::Exiting(_)));
        assert_eq!(rig.advance(true, STEP), Some(Restart::Enter));
    }

    #[test]
    fn lowered_weight_never_exceeds_one() {
        let mut rig = with_clips();
        for active in [true, false, true] {
            for _ in 0..80 {
                rig.advance(active, STEP);
                assert!(rig.weights().lowered() <= 1.0 + 1e-5);
            }
        }
    }

    #[test]
    fn postures_without_transition_clips_crossfade() {
        let mut rig = blended(0.5);
        assert_eq!(rig.advance(true, STEP), Some(Restart::Enter));
        run(&mut rig, true, 0.24);
        assert!((rig.weights().hold - 0.5).abs() < 0.05);
        run(&mut rig, true, 0.3);
        assert!(rig.is_holding());
        rig.advance(false, STEP);
        run(&mut rig, false, 0.6);
        assert_eq!(rig.phase, Phase::Upright);
    }
}
