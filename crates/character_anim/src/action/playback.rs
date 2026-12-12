//! A playing action and one fading out: elapsed time, crossfade weight, the repeating
//! section and the cancel point.

use bevy::prelude::*;

use super::Cancel;
use super::clip::{ActionClip, Variants};

/// Seconds an action takes to blend in, and a replaced one to blend out.
pub const CROSSFADE: f32 = 0.12;
/// Seconds before its end a one-shot action starts fading out.
const FADE_OUT: f32 = 0.2;

#[derive(Debug, Clone)]
pub struct RunningAction {
    pub name: String,
    pub node: AnimationNodeIndex,
    pub variants: Option<Variants>,
    pub clip: ActionClip,
    pub elapsed: f32,
    pub blend: f32,
    pub released: bool,
}

impl RunningAction {
    pub fn section_wrap(&self) -> Option<f32> {
        let section = self.clip.section?;
        if self.released || section.end <= section.start || self.elapsed < section.end {
            return None;
        }
        Some(section.start + (self.elapsed - section.end) % (section.end - section.start))
    }

    pub fn progress(&self) -> f32 {
        if self.clip.duration > 0.0 {
            (self.elapsed / self.clip.duration).min(1.0)
        } else {
            1.0
        }
    }

    pub fn cancellable(&self) -> bool {
        match self.clip.cancel {
            Cancel::Always => true,
            Cancel::Never => false,
            Cancel::After(fraction) => self.progress() >= fraction,
        }
    }

    pub fn recovering(&self) -> bool {
        matches!(self.clip.cancel, Cancel::After(fraction) if self.progress() >= fraction)
    }

    pub fn into_fading(self) -> FadingAction {
        FadingAction {
            from: self.weight(),
            name: self.name,
            node: self.node,
            variants: self.variants,
            elapsed: 0.0,
            full_body: self.clip.full_body,
        }
    }

    pub fn weight(&self) -> f32 {
        let fade_in = (self.blend / CROSSFADE).min(1.0);
        if self.clip.hold || self.clip.looping {
            return fade_in;
        }
        let fade_out = ((self.clip.duration - self.elapsed) / FADE_OUT).clamp(0.0, 1.0);
        fade_in.min(fade_out)
    }
}

#[derive(Debug, Clone)]
pub struct FadingAction {
    pub name: String,
    pub node: AnimationNodeIndex,
    pub variants: Option<Variants>,
    pub from: f32,
    pub elapsed: f32,
    pub full_body: bool,
}

impl FadingAction {
    pub fn weight(&self) -> f32 {
        (self.from * (1.0 - self.elapsed / CROSSFADE)).max(0.0)
    }
}
