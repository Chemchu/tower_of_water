//! The player's state machine: on the ground, in the air, or recovering from a hard landing.
//! The state decides what the player may do: while landing, movement, turning and jumping are
//! held and the rig plays its landing clip. Builds on the controller's `Grounded`, `Landed` and
//! `MovementLock` and the rig's `Land`.

use avian3d::prelude::*;
use bevy::prelude::*;
use character_anim::prelude::*;
use character_controller::prelude::*;

use crate::base::roles::Player;

const SOFT_LANDING_SPEED: f32 = 6.5;
const HARD_LANDING_SPEED: f32 = 12.0;
const MIN_LANDING_STRENGTH: f32 = 0.15;
const FULL_RECOVERY: f32 = 0.6;

/// Tracks the player's state and applies what each state allows.
pub(super) fn plugin(app: &mut App) {
    app.add_observer(land).add_systems(
        Update,
        (track_ground, hold_while_landing)
            .chain()
            .in_set(PlayerStateSystems)
            .before(CharacterControllerSystems),
    );
}

/// Updates [`PlayerState`] and holds the body while it lands; runs before the controller.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlayerStateSystems;

/// What the player is doing, which decides what it may do.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub enum PlayerState {
    /// Standing, walking or running on the ground.
    #[default]
    Grounded,
    /// Jumping or falling.
    Airborne,
    /// Recovering from a hard landing: no moving, turning or jumping.
    Landing {
        /// Seconds of recovery left.
        remaining: f32,
    },
}

/// A landing hard enough to recover from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HardLanding {
    /// How hard, from 0 to 1; the landing clip plays at this weight.
    pub strength: f32,
    /// Seconds the player is held.
    pub recovery: f32,
}

/// The hard landing for touching down at `fall_speed`, or `None` for one the legs absorb.
pub fn hard_landing(fall_speed: f32) -> Option<HardLanding> {
    let share = (fall_speed - SOFT_LANDING_SPEED) / (HARD_LANDING_SPEED - SOFT_LANDING_SPEED);
    let strength = share.clamp(0.0, 1.0);
    (strength >= MIN_LANDING_STRENGTH).then_some(HardLanding {
        strength,
        recovery: FULL_RECOVERY * strength,
    })
}

impl PlayerState {
    /// The state after a frame of `delta` seconds with this ground contact: leaving the ground
    /// makes it airborne, and a landing's recovery runs out.
    pub fn advance(self, grounded: bool, delta: f32) -> Self {
        match self {
            PlayerState::Grounded | PlayerState::Landing { .. } if !grounded => {
                PlayerState::Airborne
            }
            PlayerState::Airborne if grounded => PlayerState::Grounded,
            PlayerState::Landing { remaining } if remaining <= delta => PlayerState::Grounded,
            PlayerState::Landing { remaining } => PlayerState::Landing {
                remaining: remaining - delta,
            },
            state => state,
        }
    }

    /// The state after touching down at `fall_speed`: recovering from a hard landing, or
    /// straight back on the ground.
    pub fn landed(self, fall_speed: f32) -> Self {
        hard_landing(fall_speed).map_or(PlayerState::Grounded, |landing| PlayerState::Landing {
            remaining: landing.recovery,
        })
    }

    /// Whether the player may move, turn and jump.
    pub fn in_control(self) -> bool {
        !matches!(self, PlayerState::Landing { .. })
    }
}

/// Moves the player into its landing state when it touches down; triggered by `Landed`, emits
/// `Land` for a hard landing and stops the body dead.
fn land(
    landed: On<Landed>,
    mut players: Query<(&mut PlayerState, &mut Momentum, &mut LinearVelocity), With<Player>>,
    mut commands: Commands,
) {
    let Ok((mut state, mut momentum, mut velocity)) = players.get_mut(landed.entity) else {
        return;
    };
    *state = state.landed(landed.fall_speed);
    let Some(landing) = hard_landing(landed.fall_speed) else {
        return;
    };
    commands.trigger(Land {
        entity: landed.entity,
        strength: landing.strength,
    });
    momentum.speed = 0.0;
    velocity.x = 0.0;
    velocity.z = 0.0;
}

/// Advances the player's state from its ground contact, every frame.
fn track_ground(time: Res<Time>, mut players: Query<(&mut PlayerState, &Grounded), With<Player>>) {
    for (mut state, grounded) in &mut players {
        let next = state.advance(grounded.on_ground, time.delta_secs());
        if next != *state {
            *state = next;
        }
    }
}

/// Locks the controller's movement and facing for what is left of a landing, every frame.
fn hold_while_landing(mut players: Query<(&PlayerState, &mut MovementLock), With<Player>>) {
    for (state, mut lock) in &mut players {
        if let PlayerState::Landing { remaining } = *state {
            lock.lock_for(remaining);
            lock.lock_facing_for(remaining);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    #[test]
    fn ordinary_jumps_land_straight_on_the_ground() {
        let state = PlayerState::Airborne.landed(5.7);

        assert_eq!(state, PlayerState::Grounded);
        assert!(state.in_control());
    }

    #[test]
    fn a_long_drop_takes_control_away() {
        let state = PlayerState::Airborne.landed(16.0);

        assert_eq!(
            state,
            PlayerState::Landing {
                remaining: FULL_RECOVERY
            }
        );
        assert!(!state.in_control());
    }

    #[test]
    fn harder_landings_take_longer_to_recover() {
        let medium = hard_landing(9.0).unwrap();
        let hard = hard_landing(12.0).unwrap();

        assert!(medium.recovery < hard.recovery);
        assert!(medium.strength < hard.strength);
    }

    #[test]
    fn control_comes_back_when_the_recovery_runs_out() {
        let mut state = PlayerState::Landing { remaining: 0.1 };

        for _ in 0..5 {
            state = state.advance(true, STEP);
        }
        assert!(!state.in_control());
        for _ in 0..2 {
            state = state.advance(true, STEP);
        }
        assert_eq!(state, PlayerState::Grounded);
    }

    #[test]
    fn leaving_the_ground_is_airborne() {
        assert_eq!(
            PlayerState::Grounded.advance(false, STEP),
            PlayerState::Airborne
        );
        assert_eq!(
            PlayerState::Landing { remaining: 0.3 }.advance(false, STEP),
            PlayerState::Airborne
        );
    }

    #[test]
    fn touching_down_without_a_landing_event_is_grounded() {
        assert_eq!(
            PlayerState::Airborne.advance(true, STEP),
            PlayerState::Grounded
        );
    }
}
