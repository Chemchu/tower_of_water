//! The action layer of one rig: plays at most one action at a time over locomotion, crossfades
//! between actions, settles claims each frame and reports the blend weights for the graph.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::ActionStatus;
use super::claim::{ActiveClaim, Claim, Keep, Running, Verdict, judge};
use super::clip::{ActionClip, Seek, Variants, spread, with_variants};
use super::playback::{CROSSFADE, FadingAction, RunningAction};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ActionRequest {
    Started {
        node: AnimationNodeIndex,
        variants: Option<Variants>,
    },
    Locked,
    Unknown,
}

#[derive(Debug, Default)]
pub(crate) struct ActionLayer {
    clips: HashMap<String, ActionClip>,
    current: Option<RunningAction>,
    fading: Vec<FadingAction>,
    pitch: f32,
    seeks: Vec<Seek>,
    claim: Option<ActiveClaim>,
    spent: Option<String>,
    wanted: Vec<String>,
}

impl ActionLayer {
    pub fn new(clips: HashMap<String, ActionClip>) -> Self {
        Self { clips, ..default() }
    }

    pub fn clip(&self, name: &str) -> Option<&ActionClip> {
        self.clips.get(name)
    }

    pub fn status(&self) -> Option<ActionStatus<'_>> {
        self.current.as_ref().map(|running| ActionStatus {
            name: &running.name,
            progress: running.progress(),
            cancellable: running.cancellable(),
            full_body: running.clip.full_body,
        })
    }

    pub fn full_body_weight(&self) -> f32 {
        let current = self
            .current
            .as_ref()
            .filter(|running| running.clip.full_body)
            .map_or(0.0, RunningAction::weight);
        let fading: f32 = self
            .fading
            .iter()
            .filter(|fading| fading.full_body)
            .map(FadingAction::weight)
            .sum();
        (current + fading).min(1.0)
    }

    pub fn release(&mut self) {
        self.claim = None;
        if let Some(previous) = self.current.take() {
            self.fading.push(previous.into_fading());
        }
    }

    pub fn claim(&self) -> Option<(&str, u8)> {
        self.claim
            .as_ref()
            .map(|claim| (claim.name.as_str(), claim.priority))
    }

    fn settle(&mut self) {
        let live = |claim: &ActiveClaim| {
            self.current
                .as_ref()
                .is_some_and(|running| running.name == claim.name)
        };
        if let Some(claim) = self.claim.take_if(|claim| !live(claim))
            && claim.keep == Keep::While
        {
            self.spent = Some(claim.name);
        }
    }

    pub fn want(&mut self, wanted: &Claim) -> ActionRequest {
        if !self.clips.contains_key(&wanted.name) {
            return ActionRequest::Unknown;
        }
        if wanted.keep == Keep::While && !self.wanted.contains(&wanted.name) {
            self.wanted.push(wanted.name.clone());
        }
        self.settle();
        let running = self.current.as_ref().map(|running| Running {
            cancellable: running.cancellable(),
            recovering: running.recovering(),
        });
        let verdict = judge(self.claim.as_ref(), running, self.spent.as_deref(), wanted);
        match verdict {
            Verdict::Renew => {
                if let Some(claim) = self.claim.as_mut() {
                    claim.renewed = true;
                }
                ActionRequest::Locked
            }
            Verdict::Refuse => ActionRequest::Locked,
            Verdict::Start => {
                let started = self.start(&wanted.name);
                if let ActionRequest::Started { .. } = started {
                    self.claim = Some(ActiveClaim {
                        name: wanted.name.clone(),
                        priority: wanted.priority,
                        keep: wanted.keep,
                        renewed: true,
                    });
                }
                started
            }
        }
    }

    pub fn expire_claims(&mut self) {
        self.settle();
        let lapsed = self
            .claim
            .as_ref()
            .is_some_and(|claim| claim.keep == Keep::While && !claim.renewed);
        if lapsed {
            self.release();
        }
        if let Some(claim) = self.claim.as_mut() {
            claim.renewed = false;
        }
        if self
            .spent
            .as_ref()
            .is_some_and(|spent| !self.wanted.contains(spent))
        {
            self.spent = None;
        }
        self.wanted.clear();
    }

    pub fn weight_of(&self, name: &str) -> f32 {
        let current = self
            .current
            .as_ref()
            .filter(|running| running.name == name)
            .map_or(0.0, RunningAction::weight);
        let fading: f32 = self
            .fading
            .iter()
            .filter(|fading| fading.name == name)
            .map(FadingAction::weight)
            .sum();
        (current + fading).min(1.0)
    }

    pub fn presence(&self) -> f32 {
        let current = self.current.as_ref().map_or(0.0, RunningAction::weight);
        let fading: f32 = self.fading.iter().map(FadingAction::weight).sum();
        (current + fading).min(1.0)
    }

    pub fn set_pitch(&mut self, pitch: f32) {
        self.pitch = pitch;
    }

    pub fn weights(&self) -> impl Iterator<Item = (AnimationNodeIndex, f32)> + '_ {
        let pitch = self.pitch;
        self.current
            .iter()
            .flat_map(move |running| {
                spread(running.node, running.variants, running.weight(), pitch)
            })
            .chain(self.fading.iter().flat_map(move |fading| {
                spread(fading.node, fading.variants, fading.weight(), pitch)
            }))
    }

    fn start(&mut self, name: &str) -> ActionRequest {
        let Some(clip) = self.clips.get(name).copied() else {
            return ActionRequest::Unknown;
        };
        if let Some(previous) = self.current.take() {
            self.fading.push(previous.into_fading());
        }

        let node = self.free_slot(&clip);
        let variants = Variants::for_slot(&clip, node);
        self.current = Some(RunningAction {
            name: name.to_owned(),
            node,
            variants,
            clip,
            elapsed: 0.0,
            blend: 0.0,
            released: false,
        });
        ActionRequest::Started { node, variants }
    }

    fn free_slot(&mut self, clip: &ActionClip) -> AnimationNodeIndex {
        if let Some(&node) = clip
            .nodes
            .iter()
            .find(|node| self.fading.iter().all(|fading| fading.node != **node))
        {
            return node;
        }
        let (index, _) = self
            .fading
            .iter()
            .enumerate()
            .filter(|(_, fading)| clip.nodes.contains(&fading.node))
            .min_by(|(_, a), (_, b)| a.weight().total_cmp(&b.weight()))
            .expect("every slot of the clip is fading");
        self.fading.swap_remove(index).node
    }

    fn jump(&mut self, to: f32) {
        let Some(running) = self.current.take() else {
            return;
        };
        let (name, clip, released) = (running.name.clone(), running.clip, running.released);
        self.fading.push(running.into_fading());
        let node = self.free_slot(&clip);
        let variants = Variants::for_slot(&clip, node);
        self.seeks
            .extend(with_variants(node, variants).map(|node| Seek {
                node,
                clip_time: to * clip.speed,
                speed: clip.speed,
            }));
        self.current = Some(RunningAction {
            name,
            node,
            variants,
            clip,
            elapsed: to,
            blend: 0.0,
            released,
        });
    }

    pub fn release_section(&mut self, name: &str) {
        let Some(running) = self.current.as_mut().filter(|running| running.name == name) else {
            return;
        };
        if running.released {
            return;
        }
        running.released = true;
        let exit = running
            .clip
            .section
            .map(|section| section.exit)
            .filter(|exit| running.elapsed < *exit);
        if let Some(exit) = exit {
            self.jump(exit);
        }
    }

    pub fn take_seeks(&mut self) -> Vec<Seek> {
        std::mem::take(&mut self.seeks)
    }

    pub fn advance(&mut self, delta: f32, moving: bool) -> Vec<AnimationNodeIndex> {
        let mut stopped = Vec::new();

        if self
            .current
            .as_ref()
            .is_some_and(|running| moving && running.clip.exit_on_move && running.cancellable())
            && let Some(previous) = self.current.take()
        {
            self.fading.push(previous.into_fading());
        }

        let wrap = self.current.as_mut().and_then(|running| {
            running.elapsed += delta;
            running.blend += delta;
            running.section_wrap()
        });
        if let Some(to) = wrap {
            self.jump(to);
        }
        if let Some(running) = self.current.as_mut() {
            if running.clip.looping {
                if running.clip.duration > 0.0
                    && running.elapsed >= running.clip.duration + CROSSFADE
                {
                    running.elapsed =
                        CROSSFADE + (running.elapsed - CROSSFADE) % running.clip.duration;
                }
            } else if running.clip.hold {
                running.elapsed = running.elapsed.min(running.clip.duration);
            } else if running.elapsed >= running.clip.duration {
                stopped.extend(with_variants(running.node, running.variants));
                self.current = None;
            }
        }

        self.fading.retain_mut(|fading| {
            fading.elapsed += delta;
            let done = fading.weight() <= 0.0;
            if done {
                stopped.extend(with_variants(fading.node, fading.variants));
            }
            !done
        });

        stopped
    }
}

#[cfg(test)]
mod tests;
