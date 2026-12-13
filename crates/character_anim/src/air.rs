//! Air clips: a takeoff clip while a jump rises, a falling loop once airborne, and a landing
//! clip when the game says the character landed hard ([`Land`]). Ground contact comes from the
//! controller through [`GroundContact`].

use bevy::prelude::*;

use crate::rig::{AnimationRig, FULL_BODY, RigGraph};
use motion_math::blend_towards;

const AIR_DELAY: f32 = 0.1;
const FALL_BLEND_TIME: f32 = 0.15;
const LAND_FADE_IN: f32 = 0.05;
const LAND_FADE_OUT: f32 = 0.3;
const MIN_TAKEOFF_RISE: f32 = 1.5;
const TAKEOFF_FADE_IN: f32 = 0.05;

/// Whether the character stands on the ground; set it from the controller.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GroundContact {
    /// On the ground.
    pub grounded: bool,
}

impl Default for GroundContact {
    fn default() -> Self {
        Self { grounded: true }
    }
}

/// A clip played as the character leaves the ground rising, until the top of the jump.
#[derive(Debug, Clone, PartialEq)]
pub struct TakeoffClip {
    /// Clip name in the glTF.
    pub name: String,
    /// Seconds into the clip to start from, past any crouch before the push.
    pub start: f32,
    /// Playback speed multiplier, so the clip spans the rise.
    pub speed: f32,
}

/// Clips for taking off, falling and landing.
#[derive(Debug, Clone, PartialEq)]
pub struct AirClips {
    /// Clip played while rising after leaving the ground; without one, the falling clip
    /// plays from the start.
    pub takeoff: Option<TakeoffClip>,
    /// Clip played while airborne.
    pub falling: String,
    /// Clip played on a [`Land`], at the landing's strength.
    pub landing: String,
    /// Seconds of the landing clip.
    pub landing_duration: f32,
}

/// Plays the landing clip on a character that just landed hard; the game decides when, so its
/// own state (a recovery that blocks movement) and the clip start together.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct Land {
    /// The character.
    pub entity: Entity,
    /// How hard the landing is, from 0 (barely shown) to 1 (the full clip).
    pub strength: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AirSettings {
    pub landing_duration: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Landing {
    pub elapsed: f32,
    pub strength: f32,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct AirState {
    pub airborne_time: f32,
    pub fall_weight: f32,
    pub landing: Option<Landing>,
    pub rising: bool,
    pub takeoff_weight: f32,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct AirChanges {
    pub landing_finished: bool,
    pub took_off: bool,
}

impl AirState {
    /// Starts a landing of `strength`, replacing any landing still playing.
    pub fn land(&mut self, strength: f32) {
        self.landing = Some(Landing {
            elapsed: 0.0,
            strength: strength.clamp(0.0, 1.0),
        });
    }

    /// Advances the air state by a frame of ground contact and vertical velocity; reports a
    /// takeoff and a finished landing.
    pub fn advance(
        &mut self,
        settings: &AirSettings,
        grounded: bool,
        vertical_velocity: f32,
        delta: f32,
    ) -> AirChanges {
        let mut changes = AirChanges::default();

        if let Some(landing) = self.landing.as_mut() {
            landing.elapsed += delta;
            if landing.elapsed >= settings.landing_duration {
                self.landing = None;
                changes.landing_finished = true;
            }
        }

        if grounded {
            self.airborne_time = 0.0;
            self.rising = false;
        } else {
            if self.airborne_time == 0.0 && vertical_velocity > MIN_TAKEOFF_RISE {
                self.rising = true;
                changes.took_off = true;
            }
            self.airborne_time += delta;
            self.rising &= vertical_velocity > 0.0;
        }

        self.takeoff_weight = if self.rising {
            blend_towards(self.takeoff_weight, 1.0, delta / TAKEOFF_FADE_IN)
        } else {
            blend_towards(self.takeoff_weight, 0.0, delta / FALL_BLEND_TIME)
        };
        let falling = !grounded && !self.rising && self.airborne_time >= AIR_DELAY;
        self.fall_weight = blend_towards(
            self.fall_weight,
            if falling { 1.0 } else { 0.0 },
            delta / FALL_BLEND_TIME,
        );

        changes
    }

    /// The landing clip's weight: faded in and out, scaled by the landing's strength.
    pub fn landing_weight(&self, settings: &AirSettings) -> f32 {
        self.landing.map_or(0.0, |landing| {
            let fade_in = (landing.elapsed / LAND_FADE_IN).min(1.0);
            let fade_out =
                ((settings.landing_duration - landing.elapsed) / LAND_FADE_OUT).clamp(0.0, 1.0);
            landing.strength * fade_in.min(fade_out)
        })
    }
}

#[derive(Debug, Clone)]
pub(crate) struct TakeoffRig {
    pub node: AnimationNodeIndex,
    pub start: f32,
    pub speed: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct AirRig {
    pub takeoff: Option<TakeoffRig>,
    pub falling: AnimationNodeIndex,
    pub landing: AnimationNodeIndex,
    pub settings: AirSettings,
    pub state: AirState,
}

impl AirRig {
    pub fn override_weight(&self) -> f32 {
        self.state
            .fall_weight
            .max(self.state.landing_weight(&self.settings))
            .max(self.takeoff_weight())
    }

    /// The takeoff clip's weight; nothing without a takeoff clip.
    pub fn takeoff_weight(&self) -> f32 {
        self.takeoff
            .as_ref()
            .map_or(0.0, |_| self.state.takeoff_weight)
    }
}

/// Advances each rig's air state from its ground contact and starts, stops and weights the
/// takeoff, falling and landing clips, every frame.
pub(crate) fn update_air(
    time: Res<Time>,
    mut rigs: Query<(&mut AnimationRig, &GroundContact)>,
    mut players: Query<&mut AnimationPlayer>,
) {
    for (mut rig, contact) in &mut rigs {
        let vertical_velocity = rig.physics_velocity.y;
        let player_entity = rig.player;
        let Some(air) = rig.air.as_mut() else {
            continue;
        };
        let changes = air.state.advance(
            &air.settings,
            contact.grounded,
            vertical_velocity,
            time.delta_secs(),
        );
        let Ok(mut player) = players.get_mut(player_entity) else {
            continue;
        };
        if let (true, Some(takeoff)) = (changes.took_off, air.takeoff.as_ref()) {
            player
                .start(takeoff.node)
                .set_speed(takeoff.speed)
                .seek_to(takeoff.start);
        }
        if changes.landing_finished {
            player.stop(air.landing);
        }
        if air.state.fall_weight > 0.0 {
            player.play(air.falling).repeat();
        } else {
            player.stop(air.falling);
        }
    }
}

/// Starts the landing clip on the character that landed; triggered by [`Land`].
pub(crate) fn land(
    land: On<Land>,
    mut rigs: Query<&mut AnimationRig>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let Ok(mut rig) = rigs.get_mut(land.entity) else {
        return;
    };
    let player_entity = rig.player;
    let Some(air) = rig.air.as_mut() else {
        return;
    };
    air.state.land(land.strength);
    if let Ok(mut player) = players.get_mut(player_entity) {
        player.start(air.landing).set_weight(0.0);
    }
}

/// Adds the air clips to the graph.
pub(crate) fn build_air(air: &AirClips, graph: &mut RigGraph) -> Result<AirRig, String> {
    let takeoff = air
        .takeoff
        .as_ref()
        .map(|clip| {
            Ok::<_, String>(TakeoffRig {
                node: graph.add(&clip.name, FULL_BODY)?,
                start: clip.start,
                speed: clip.speed,
            })
        })
        .transpose()?;
    Ok(AirRig {
        takeoff,
        falling: graph.add(&air.falling, FULL_BODY)?,
        landing: graph.add(&air.landing, FULL_BODY)?,
        settings: AirSettings {
            landing_duration: air.landing_duration,
        },
        state: AirState::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTINGS: AirSettings = AirSettings {
        landing_duration: 0.8,
    };
    const STEP: f32 = 1.0 / 60.0;

    fn run(state: &mut AirState, grounded: bool, vy: f32, seconds: f32) -> Vec<AirChanges> {
        (0..(seconds / STEP).round() as usize)
            .map(|_| state.advance(&SETTINGS, grounded, vy, STEP))
            .collect()
    }

    #[test]
    fn brief_air_time_does_not_fall() {
        let mut state = AirState::default();
        run(&mut state, false, -3.0, 0.05);
        run(&mut state, true, 0.0, 0.5);
        assert_eq!(state.fall_weight, 0.0);
    }

    #[test]
    fn touching_down_alone_plays_no_landing() {
        let mut state = AirState::default();
        run(&mut state, false, -12.0, 1.0);
        run(&mut state, true, 0.0, 0.1);
        assert!(state.landing.is_none());
    }

    #[test]
    fn falling_fades_in_after_the_delay() {
        let mut state = AirState::default();
        run(&mut state, false, -3.0, AIR_DELAY);
        assert!(state.fall_weight < 0.2);
        run(&mut state, false, -3.0, FALL_BLEND_TIME + STEP);
        assert_eq!(state.fall_weight, 1.0);
    }

    #[test]
    fn a_landing_plays_at_its_strength() {
        let mut state = AirState::default();
        state.land(0.5);
        run(&mut state, true, 0.0, 0.2);
        assert!((state.landing_weight(&SETTINGS) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn landing_strength_is_capped() {
        let mut state = AirState::default();
        state.land(3.0);
        assert_eq!(state.landing.unwrap().strength, 1.0);
    }

    #[test]
    fn the_landing_fades_out_and_finishes() {
        let mut state = AirState::default();
        run(&mut state, false, -6.0, 0.5);
        state.land(1.0);
        run(&mut state, true, 0.0, 0.2);
        assert!((state.landing_weight(&SETTINGS) - 1.0).abs() < 1e-5);
        run(&mut state, true, 0.0, 0.45);
        assert!(state.landing_weight(&SETTINGS) < 0.5);
        let changes = run(&mut state, true, 0.0, 0.2);
        assert!(changes.iter().any(|c| c.landing_finished));
        assert_eq!(state.landing_weight(&SETTINGS), 0.0);
    }

    #[test]
    fn leaving_the_ground_rising_takes_off() {
        let mut state = AirState::default();

        let changes = state.advance(&SETTINGS, false, 5.0, STEP);

        assert!(changes.took_off);
        assert!(state.rising);
    }

    #[test]
    fn walking_off_an_edge_does_not_take_off() {
        let mut state = AirState::default();

        let changes = run(&mut state, false, -1.0, 0.3);

        assert!(changes.iter().all(|c| !c.took_off));
        assert_eq!(state.takeoff_weight, 0.0);
    }

    #[test]
    fn the_fall_waits_for_the_top_of_the_jump() {
        let mut state = AirState::default();

        run(&mut state, false, 4.0, 0.4);
        assert_eq!(state.fall_weight, 0.0);
        assert_eq!(state.takeoff_weight, 1.0);

        run(&mut state, false, -1.0, FALL_BLEND_TIME + STEP);
        assert_eq!(state.fall_weight, 1.0);
        assert_eq!(state.takeoff_weight, 0.0);
    }

    #[test]
    fn the_falling_pose_fades_out_after_landing() {
        let mut state = AirState::default();
        run(&mut state, false, -6.0, 0.5);
        run(&mut state, true, 0.0, FALL_BLEND_TIME + STEP);
        assert_eq!(state.fall_weight, 0.0);
    }
}
