use bevy::prelude::*;

use crate::movement_lock::{LockMovement, MovementLockRequest};
use crate::rig::{AnimationRig, FULL_BODY, RigGraph};
use motion_math::blend_towards;

const AIR_DELAY: f32 = 0.1;
const FALL_BLEND_TIME: f32 = 0.15;
const LAND_FADE_IN: f32 = 0.05;
const LAND_FADE_OUT: f32 = 0.3;
const MIN_LAND_STRENGTH: f32 = 0.15;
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
    /// Clip played on landing, stronger the harder the landing.
    pub landing: String,
    /// Seconds of the landing clip.
    pub landing_duration: f32,
    /// Landing speed below which no landing clip plays, in metres per second.
    pub soft_impact_speed: f32,
    /// Landing speed at which the landing clip plays at full weight, in metres per second.
    pub full_impact_speed: f32,
    /// Whether landing locks movement, and for how long.
    pub landing_lock: Option<LockMovement>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AirSettings {
    pub landing_duration: f32,
    pub soft_impact_speed: f32,
    pub full_impact_speed: f32,
    pub landing_lock: Option<f32>,
}

impl AirSettings {
    /// How strongly a landing at `fall_speed` plays: nothing below the soft speed, rising to
    /// full at the full impact speed.
    pub fn landing_strength(&self, fall_speed: f32) -> f32 {
        let range = (self.full_impact_speed - self.soft_impact_speed).max(f32::EPSILON);
        ((fall_speed - self.soft_impact_speed) / range).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Landing {
    pub elapsed: f32,
    pub strength: f32,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct AirState {
    pub airborne_time: f32,
    pub fall_speed: f32,
    pub fall_weight: f32,
    pub landing: Option<Landing>,
    pub rising: bool,
    pub takeoff_weight: f32,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct AirChanges {
    pub landed: bool,
    pub landing_finished: bool,
    pub took_off: bool,
}

impl AirState {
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
            if self.airborne_time >= AIR_DELAY {
                let strength = settings.landing_strength(self.fall_speed);
                if strength >= MIN_LAND_STRENGTH {
                    changes.landed = true;
                    self.landing = Some(Landing {
                        elapsed: 0.0,
                        strength,
                    });
                }
            }
            self.airborne_time = 0.0;
            self.fall_speed = 0.0;
            self.rising = false;
        } else {
            if self.airborne_time == 0.0 && vertical_velocity > MIN_TAKEOFF_RISE {
                self.rising = true;
                changes.took_off = true;
            }
            self.airborne_time += delta;
            self.fall_speed = self.fall_speed.max(-vertical_velocity);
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

pub(crate) fn update_air(
    time: Res<Time>,
    mut commands: Commands,
    mut rigs: Query<(Entity, &mut AnimationRig, &GroundContact)>,
    mut players: Query<&mut AnimationPlayer>,
) {
    for (entity, mut rig, contact) in &mut rigs {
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
        if changes.landed {
            player.start(air.landing).set_weight(0.0);
            if let (Some(seconds), Some(landing)) = (air.settings.landing_lock, air.state.landing) {
                commands.trigger(MovementLockRequest {
                    entity,
                    seconds: seconds * landing.strength,
                });
            }
        }
        if air.state.fall_weight > 0.0 {
            player.play(air.falling).repeat();
        } else {
            player.stop(air.falling);
        }
    }
}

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
            soft_impact_speed: air.soft_impact_speed,
            full_impact_speed: air.full_impact_speed,
            landing_lock: air
                .landing_lock
                .map(|lock| lock.seconds(air.landing_duration)),
        },
        state: AirState::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTINGS: AirSettings = AirSettings {
        landing_duration: 0.8,
        soft_impact_speed: 0.0,
        full_impact_speed: 6.0,
        landing_lock: Some(0.8),
    };
    const STEP: f32 = 1.0 / 60.0;

    fn run(state: &mut AirState, grounded: bool, vy: f32, seconds: f32) -> Vec<AirChanges> {
        (0..(seconds / STEP).round() as usize)
            .map(|_| state.advance(&SETTINGS, grounded, vy, STEP))
            .collect()
    }

    #[test]
    fn brief_air_time_does_not_fall_or_land() {
        let mut state = AirState::default();
        run(&mut state, false, -3.0, 0.05);
        let changes = run(&mut state, true, 0.0, 0.5);
        assert_eq!(state.fall_weight, 0.0);
        assert!(changes.iter().all(|c| !c.landed));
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
    fn landing_strength_follows_impact_speed() {
        let mut state = AirState::default();
        run(&mut state, false, -3.0, 0.5);
        let changes = state.advance(&SETTINGS, true, 0.0, STEP);
        assert!(changes.landed);
        assert!((state.landing.unwrap().strength - 0.5).abs() < 1e-5);
    }

    #[test]
    fn landings_softer_than_the_soft_speed_play_nothing() {
        let settings = AirSettings {
            soft_impact_speed: 4.0,
            full_impact_speed: 8.0,
            ..SETTINGS
        };

        assert_eq!(settings.landing_strength(3.5), 0.0);
        assert!((settings.landing_strength(6.0) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn hard_landings_are_capped() {
        let mut state = AirState::default();
        run(&mut state, false, -20.0, 1.0);
        state.advance(&SETTINGS, true, 0.0, STEP);
        assert_eq!(state.landing.unwrap().strength, 1.0);
    }

    #[test]
    fn soft_landings_are_skipped() {
        let mut state = AirState::default();
        run(&mut state, false, -0.5, 0.3);
        let changes = state.advance(&SETTINGS, true, 0.0, STEP);
        assert!(!changes.landed);
        assert!(state.landing.is_none());
    }

    #[test]
    fn the_landing_fades_out_and_finishes() {
        let mut state = AirState::default();
        run(&mut state, false, -6.0, 0.5);
        state.advance(&SETTINGS, true, 0.0, STEP);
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
