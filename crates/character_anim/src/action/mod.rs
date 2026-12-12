mod claim;
mod clip;
mod layer;
mod playback;

use avian3d::prelude::LinearVelocity;
use bevy::animation::graph::AnimationMask;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

pub use claim::{Claim, Keep};
use clip::{ActionClip, PitchNodes, Section, Variants};
pub(crate) use layer::ActionLayer;
use layer::ActionRequest;

use crate::rig::{AnimationRig, FULL_BODY, RigGraph, UPPER_BODY_ONLY};

const MOVING_SPEED: f32 = 0.5;

/// Asks a character's rig to play an action this frame.
///
/// # Examples
///
/// ```
/// use bevy::prelude::*;
/// use character_anim::prelude::*;
///
/// const RELOAD_PRIORITY: u8 = 4;
///
/// fn reload(mut commands: Commands, shooter: Entity) {
///     commands.trigger(Want::once(shooter, "Reload", RELOAD_PRIORITY));
/// }
///
/// fn keep_aiming(mut commands: Commands, shooter: Entity) {
///     commands.trigger(Want::hold(shooter, "Aim", 2));
/// }
/// ```
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Want {
    /// The character.
    pub entity: Entity,
    /// The action, its priority and how long it lasts.
    pub claim: Claim,
}

impl Want {
    /// Holds `action` while this is triggered every frame.
    pub fn hold(entity: Entity, action: impl Into<String>, priority: u8) -> Self {
        Self::new(entity, action, priority, Keep::While)
    }

    /// Plays `action` once to its end.
    pub fn once(entity: Entity, action: impl Into<String>, priority: u8) -> Self {
        Self::new(entity, action, priority, Keep::Once)
    }

    fn new(entity: Entity, action: impl Into<String>, priority: u8, keep: Keep) -> Self {
        Self {
            entity,
            claim: Claim {
                name: action.into(),
                priority,
                keep,
            },
        }
    }
}

/// When a running action may be interrupted.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Cancel {
    /// At any time.
    #[default]
    Always,
    /// Never; it plays to its end.
    Never,
    /// Once this share of it has played.
    After(f32),
}

/// An action clip the rig can play.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionSpec {
    /// Clip name in the glTF.
    pub name: String,
    /// When it may be interrupted.
    pub cancel: Cancel,
    /// Whether it drives the whole body; otherwise only the upper body over locomotion.
    pub full_body: bool,
    /// Whether its last pose is held until released.
    pub hold: bool,
    /// Playback speed multiplier.
    pub speed: f32,
    /// Whether moving ends it once it can be cancelled.
    pub exit_on_move: bool,
    /// Whether it loops.
    pub looping: bool,
    /// A repeating section `(start, end, exit)` in seconds: plays to `end`, loops back to
    /// `start` until released, then jumps to `exit`.
    pub section: Option<(f32, f32, f32)>,
    /// Variants aiming it up and down, blended by [`ActionPitch`].
    pub pitch: Option<PitchVariants>,
}

/// Clips of an action aimed up and down.
#[derive(Debug, Clone, PartialEq)]
pub struct PitchVariants {
    /// Clip aimed fully up.
    pub up: String,
    /// Clip aimed fully down.
    pub down: String,
    /// Pitch at which the up or down clip is fully used, in radians.
    pub range: f32,
}

/// The pitch a character aims pitched actions at, in radians (positive is up).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct ActionPitch(pub f32);

impl ActionSpec {
    /// An upper-body action clip played once at normal speed.
    pub fn new(name: impl Into<String>, cancel: Cancel) -> Self {
        Self {
            name: name.into(),
            cancel,
            full_body: false,
            hold: false,
            speed: 1.0,
            exit_on_move: false,
            looping: false,
            section: None,
            pitch: None,
        }
    }

    /// The same action with up and down variants for aiming.
    pub fn pitched(mut self, up: impl Into<String>, down: impl Into<String>, range: f32) -> Self {
        self.pitch = Some(PitchVariants {
            up: up.into(),
            down: down.into(),
            range,
        });
        self
    }

    /// The same action, looping.
    pub fn looping(mut self) -> Self {
        self.looping = true;
        self
    }

    /// The same action at a different speed.
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// The same action, ended by moving once it can be cancelled.
    pub fn exiting_on_move(mut self) -> Self {
        self.exit_on_move = true;
        self
    }

    /// The same action on the whole body.
    pub fn full_body(mut self) -> Self {
        self.full_body = true;
        self
    }

    /// The same action with a section that repeats until released.
    pub fn repeating(mut self, start: f32, end: f32, exit: f32) -> Self {
        self.section = Some((start, end, exit));
        self
    }

    fn mask(&self) -> AnimationMask {
        if self.full_body {
            FULL_BODY
        } else {
            UPPER_BODY_ONLY
        }
    }

    /// The same action, holding its last pose until released.
    pub fn holding(mut self) -> Self {
        self.hold = true;
        self
    }
}

impl From<&str> for ActionSpec {
    fn from(name: &str) -> Self {
        Self::new(name, Cancel::Always)
    }
}

/// The action a rig is playing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActionStatus<'a> {
    /// Its name.
    pub name: &'a str,
    /// How much of it has played, from 0 to 1.
    pub progress: f32,
    /// Whether it may be interrupted now.
    pub cancellable: bool,
    /// Whether it drives the whole body.
    pub full_body: bool,
}

/// A rig started an action.
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct ActionStarted {
    /// The character.
    pub entity: Entity,
    /// The action's name.
    pub action: String,
    /// The action's length, in seconds.
    pub duration: f32,
}

/// Releases a repeating section or held pose of `action`, letting it finish.
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct ReleaseAction {
    /// The character.
    pub entity: Entity,
    /// The action to release.
    pub action: String,
}

fn start_clips(
    player: &mut AnimationPlayer,
    node: AnimationNodeIndex,
    variants: Option<Variants>,
    speed: f32,
    looping: bool,
) {
    let started = std::iter::once(node).chain(
        variants
            .into_iter()
            .flat_map(|variants| [variants.up, variants.down]),
    );
    for node in started {
        let animation = player.start(node).set_weight(0.0).set_speed(speed);
        if looping {
            animation.repeat();
        }
    }
}

fn begin(
    entity: Entity,
    action: &str,
    request: ActionRequest,
    rig: &AnimationRig,
    players: &mut Query<&mut AnimationPlayer>,
    commands: &mut Commands,
) {
    match request {
        ActionRequest::Started { node, variants } => {
            let (speed, looping, duration) =
                rig.actions.clip(action).map_or((1.0, false, 0.0), |clip| {
                    (clip.speed, clip.looping, clip.duration)
                });
            if let Ok(mut player) = players.get_mut(rig.player) {
                start_clips(&mut player, node, variants, speed, looping);
            }
            commands.trigger(ActionStarted {
                entity,
                action: action.to_owned(),
                duration,
            });
        }
        ActionRequest::Locked => {}
        ActionRequest::Unknown => {
            warn!("{entity} has no action named `{action}`");
        }
    }
}

pub(crate) fn want_action(
    event: On<Want>,
    mut commands: Commands,
    mut rigs: Query<&mut AnimationRig>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let Ok(mut rig) = rigs.get_mut(event.entity) else {
        return;
    };
    let request = rig.actions.want(&event.claim);
    begin(
        event.entity,
        &event.claim.name,
        request,
        &rig,
        &mut players,
        &mut commands,
    );
}

pub(crate) fn expire_claims(mut rigs: Query<&mut AnimationRig>) {
    for mut rig in &mut rigs {
        rig.actions.expire_claims();
    }
}

pub(crate) fn release_action(event: On<ReleaseAction>, mut rigs: Query<&mut AnimationRig>) {
    if let Ok(mut rig) = rigs.get_mut(event.entity) {
        rig.actions.release_section(&event.action);
    }
}

pub(crate) fn advance_actions(
    time: Res<Time>,
    mut rigs: Query<(
        &mut AnimationRig,
        Option<&LinearVelocity>,
        Option<&ActionPitch>,
    )>,
    mut players: Query<&mut AnimationPlayer>,
) {
    for (mut rig, velocity, pitch) in &mut rigs {
        rig.actions.set_pitch(pitch.map_or(0.0, |pitch| pitch.0));
        let player_entity = rig.player;
        let moving = velocity.is_some_and(|velocity| velocity.0.xz().length() > MOVING_SPEED);
        let stopped = rig.actions.advance(time.delta_secs(), moving);
        let Ok(mut player) = players.get_mut(player_entity) else {
            continue;
        };
        for node in stopped {
            player.stop(node);
        }
        for seek in rig.actions.take_seeks() {
            let active = match player.animation_mut(seek.node) {
                Some(active) => active,
                None => player.start(seek.node).set_weight(0.0),
            };
            active.set_speed(seek.speed).seek_to(seek.clip_time);
        }
        for (node, weight) in rig.actions.weights() {
            if let Some(active) = player.animation_mut(node) {
                active.set_weight(weight);
            }
        }
    }
}

fn build_pitch(
    variants: &PitchVariants,
    graph: &mut RigGraph,
    mask: AnimationMask,
) -> Result<PitchNodes, String> {
    let up = graph.clip(&variants.up)?;
    let down = graph.clip(&variants.down)?;
    Ok(PitchNodes {
        up: [0, 1].map(|_| graph.add_clip(up.clone(), mask)),
        down: [0, 1].map(|_| graph.add_clip(down.clone(), mask)),
        range: variants.range,
    })
}

pub(crate) fn build_actions(
    specs: &[ActionSpec],
    graph: &mut RigGraph,
) -> Result<ActionLayer, String> {
    let mut clips = HashMap::default();
    for spec in specs {
        let handle = graph.clip(&spec.name)?;
        let duration = graph.duration(&handle) / spec.speed;
        let mask = spec.mask();
        let nodes = [0, 1].map(|_| graph.add_clip(handle.clone(), mask));
        let pitch = spec
            .pitch
            .as_ref()
            .map(|variants| build_pitch(variants, graph, mask))
            .transpose()?;
        clips.insert(
            spec.name.clone(),
            ActionClip {
                nodes,
                duration,
                cancel: spec.cancel,
                full_body: spec.full_body,
                hold: spec.hold,
                speed: spec.speed,
                exit_on_move: spec.exit_on_move,
                looping: spec.looping,
                section: spec.section.map(|(start, end, exit)| Section {
                    start: start / spec.speed,
                    end: end / spec.speed,
                    exit: exit / spec.speed,
                }),
                pitch,
            },
        );
    }
    Ok(ActionLayer::new(clips))
}
