//! What an action clip is: its animation graph nodes (two slots for crossfading), timing,
//! cancel rule, an optional repeating section and optional pitch variants that aim it up or
//! down.

use bevy::prelude::*;

use super::Cancel;

#[derive(Debug, Clone, Copy)]
pub struct ActionClip {
    pub nodes: [AnimationNodeIndex; 2],
    pub duration: f32,
    pub cancel: Cancel,
    pub full_body: bool,
    pub hold: bool,
    pub speed: f32,
    pub exit_on_move: bool,
    pub looping: bool,
    pub section: Option<Section>,
    pub pitch: Option<PitchNodes>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    pub start: f32,
    pub end: f32,
    pub exit: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seek {
    pub node: AnimationNodeIndex,
    pub clip_time: f32,
    pub speed: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchNodes {
    pub up: [AnimationNodeIndex; 2],
    pub down: [AnimationNodeIndex; 2],
    pub range: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Variants {
    pub up: AnimationNodeIndex,
    pub down: AnimationNodeIndex,
    pub range: f32,
}

impl Variants {
    pub fn for_slot(clip: &ActionClip, node: AnimationNodeIndex) -> Option<Self> {
        let pitch = clip.pitch?;
        let slot = clip.nodes.iter().position(|slot| *slot == node)?;
        Some(Self {
            up: pitch.up[slot],
            down: pitch.down[slot],
            range: pitch.range,
        })
    }
}

pub fn spread(
    node: AnimationNodeIndex,
    variants: Option<Variants>,
    weight: f32,
    pitch: f32,
) -> impl Iterator<Item = (AnimationNodeIndex, f32)> {
    let share = variants.map_or(0.0, |variants| {
        (pitch / variants.range.max(f32::EPSILON)).clamp(-1.0, 1.0)
    });
    let up = variants.map(|variants| (variants.up, weight * share.max(0.0)));
    let down = variants.map(|variants| (variants.down, weight * (-share).max(0.0)));
    std::iter::once((node, weight * (1.0 - share.abs())))
        .chain(up)
        .chain(down)
}

pub fn with_variants(
    node: AnimationNodeIndex,
    variants: Option<Variants>,
) -> impl Iterator<Item = AnimationNodeIndex> {
    std::iter::once(node).chain(
        variants
            .into_iter()
            .flat_map(|variants| [variants.up, variants.down]),
    )
}
