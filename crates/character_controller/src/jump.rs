//! Jumping: a press is remembered for a moment (buffering), the ground still counts for a
//! moment after leaving it (coyote time), the takeoff speed reaches a set height, and the
//! fall pulls harder than the rise.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::ControllerStep;
use crate::ground::{GroundRelease, Grounded};
use crate::movement::MovementLock;

/// Jumps [`Jump`] bodies.
pub struct JumpPlugin;

impl Plugin for JumpPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(buffer_jump)
            .add_systems(Update, jump.in_set(ControllerStep::Jump));
    }
}

/// Lets a [`GroundFollow`](crate::ground::GroundFollow) body jump.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(JumpState)]
pub struct Jump {
    /// How high the body rises, in metres.
    pub height: f32,
    /// How long a press waits for the ground before it is dropped, in seconds.
    pub buffer_time: f32,
    /// How long after leaving the ground a jump still works, in seconds.
    pub coyote_time: f32,
    /// Gravity multiplier while falling.
    pub fall_gravity: f32,
    /// How long the ground is ignored after takeoff, in seconds.
    pub takeoff_time: f32,
}

impl Default for Jump {
    fn default() -> Self {
        Self {
            height: 1.3,
            buffer_time: 0.15,
            coyote_time: 0.12,
            fall_gravity: 1.6,
            takeoff_time: 0.15,
        }
    }
}

impl Jump {
    /// The upward speed that rises [`Self::height`] under `gravity`.
    pub fn takeoff_speed(&self, gravity: f32) -> f32 {
        (2.0 * gravity.abs() * self.height).sqrt()
    }
}

/// What a jumping body remembers between frames.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct JumpState {
    buffered: f32,
    since_ground: f32,
    jumping: bool,
}

impl JumpState {
    /// Whether the body is in the air from a jump (not from walking off an edge).
    pub fn is_jumping(&self) -> bool {
        self.jumping
    }

    /// Advances the timers and says whether the body takes off this frame.
    pub fn advance(&mut self, settings: &Jump, on_ground: bool, delta: f32) -> bool {
        if on_ground {
            self.since_ground = 0.0;
            self.jumping = false;
        } else {
            self.since_ground += delta;
        }
        let takes_off =
            self.buffered > 0.0 && !self.jumping && self.since_ground <= settings.coyote_time;
        if takes_off {
            self.buffered = 0.0;
            self.jumping = true;
            self.since_ground = settings.coyote_time + delta;
        } else {
            self.buffered = (self.buffered - delta).max(0.0);
        }
        takes_off
    }
}

/// Asks a body to jump; it does so as soon as it can within its buffer time.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct JumpPressed {
    /// The body that should jump.
    pub entity: Entity,
}

/// Triggered on a body the frame it takes off.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct Jumped {
    /// The body that jumped.
    pub entity: Entity,
}

/// Remembers a jump press for the body's buffer time.
fn buffer_jump(pressed: On<JumpPressed>, mut bodies: Query<(&Jump, &mut JumpState)>) {
    if let Ok((settings, mut state)) = bodies.get_mut(pressed.entity) {
        state.buffered = settings.buffer_time;
    }
}

type Jumper<'a> = (
    Entity,
    &'a Jump,
    &'a mut JumpState,
    &'a Grounded,
    Option<&'a MovementLock>,
    &'a mut GroundRelease,
    &'a mut LinearVelocity,
    &'a mut GravityScale,
);

/// Launches bodies whose jump is due, triggering [`Jumped`], and makes falls heavier.
fn jump(time: Res<Time>, gravity: Res<Gravity>, mut bodies: Query<Jumper>, mut commands: Commands) {
    let delta = time.delta_secs();
    for (entity, settings, mut state, grounded, lock, mut release, mut velocity, mut scale) in
        &mut bodies
    {
        let locked = lock.is_some_and(MovementLock::is_locked);
        if state.advance(settings, grounded.on_ground, delta) && !locked {
            velocity.y = settings.takeoff_speed(gravity.0.y);
            release.release_for(settings.takeoff_time);
            commands.trigger(Jumped { entity });
        } else if !grounded.on_ground && velocity.y < 0.0 {
            scale.0 = settings.fall_gravity;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn pressed() -> JumpState {
        JumpState {
            buffered: Jump::default().buffer_time,
            ..default()
        }
    }

    #[test]
    fn the_takeoff_speed_reaches_the_height() {
        let jump = Jump::default();
        let speed = jump.takeoff_speed(-9.81);

        let apex = speed * speed / (2.0 * 9.81);

        assert!((apex - jump.height).abs() < 1e-4);
    }

    #[test]
    fn a_press_on_the_ground_jumps_at_once() {
        let mut state = pressed();

        assert!(state.advance(&Jump::default(), true, STEP));
        assert!(state.is_jumping());
    }

    #[test]
    fn a_press_just_before_landing_jumps_on_landing() {
        let jump = Jump::default();
        let mut state = JumpState {
            since_ground: 1.0,
            ..pressed()
        };

        let in_air = state.advance(&jump, false, 0.1);
        let landed = state.advance(&jump, true, STEP);

        assert!(!in_air);
        assert!(landed);
    }

    #[test]
    fn a_press_too_early_is_forgotten() {
        let jump = Jump::default();
        let mut state = JumpState {
            since_ground: 1.0,
            ..pressed()
        };

        state.advance(&jump, false, 0.2);

        assert!(!state.advance(&jump, true, STEP));
    }

    #[test]
    fn walking_off_an_edge_still_jumps_for_a_moment() {
        let jump = Jump::default();
        let mut state = JumpState::default();
        state.advance(&jump, true, STEP);
        state.advance(&jump, false, 0.08);

        state.buffered = jump.buffer_time;

        assert!(state.advance(&jump, false, STEP));
    }

    #[test]
    fn there_is_no_second_jump_in_the_air() {
        let jump = Jump::default();
        let mut state = pressed();
        state.advance(&jump, true, STEP);

        state.buffered = jump.buffer_time;

        assert!(!state.advance(&jump, false, STEP));
    }
}
