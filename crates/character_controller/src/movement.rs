//! Turning movement input into horizontal velocity: speed by direction relative to facing,
//! traction on slippery ground, and locks and driven motion from actions.

use avian3d::prelude::*;
use bevy::prelude::*;

use motion_math::smoothing;

use crate::ControllerStep;
use crate::momentum::Momentum;

const GRIP_RATE: f32 = 30.0;
const COAST_SHARE: f32 = 0.2;

/// Ticks movement locks and applies movement.
pub struct MovementPlugin;

impl Plugin for MovementPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (tick_movement_locks, apply_movement)
                .chain()
                .in_set(ControllerStep::Move),
        );
    }
}

/// The wanted horizontal direction and strength, `x` and `z`, up to length 1.
#[derive(Component, Debug, Default, Clone, Copy, Deref, DerefMut)]
pub struct MovementInput(pub Vec2);

/// How fast a character moves.
#[derive(Component, Debug, Clone, Copy)]
#[require(MovementInput, MovementLock, LockedAxes::ROTATION_LOCKED)]
pub struct CharacterMovement {
    /// Top speed forward, in metres per second.
    pub speed: f32,
    /// Speed share when moving sideways to the facing.
    pub strafe_factor: f32,
    /// Speed share when moving backwards.
    pub backpedal_factor: f32,
    /// Multiplier on the whole speed (aiming, carrying).
    pub speed_scale: f32,
    /// Whether backwards moves at full speed, ignoring `backpedal_factor`.
    pub full_speed_backwards: bool,
}

impl Default for CharacterMovement {
    fn default() -> Self {
        Self {
            speed: 6.0,
            strafe_factor: 1.0,
            backpedal_factor: 1.0,
            speed_scale: 1.0,
            full_speed_backwards: false,
        }
    }
}

/// Grip on the ground, from 0 (ice) to 1 (full); below 1 velocity slides toward the input.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Traction(pub f32);

impl Default for Traction {
    fn default() -> Self {
        Self(1.0)
    }
}

/// The velocity after one frame of sliding from `current` toward `target` with `traction`.
pub fn slide(current: Vec2, target: Vec2, traction: f32, dt: f32) -> Vec2 {
    if traction >= 1.0 {
        return target;
    }
    let grip = GRIP_RATE * traction.max(0.0);
    let pushing = target.dot(current) >= current.length_squared() * 0.95;
    let rate = if pushing { grip } else { grip * COAST_SHARE };
    current.lerp(target, smoothing(rate, dt))
}

/// Timed locks from actions: no input movement, an action driving the body, or a fixed facing.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct MovementLock {
    remaining: f32,
    drive: Vec2,
    drive_remaining: f32,
    facing_remaining: f32,
}

impl MovementLock {
    /// Locks input movement for at least `seconds`.
    pub fn lock_for(&mut self, seconds: f32) {
        self.remaining = self.remaining.max(seconds);
    }

    /// Drives the body at `velocity` for `seconds`, ignoring input (a lunge).
    pub fn drive(&mut self, velocity: Vec2, seconds: f32) {
        self.drive = velocity;
        self.drive_remaining = seconds;
        self.lock_for(seconds);
    }

    /// Keeps the facing fixed for at least `seconds`.
    pub fn lock_facing_for(&mut self, seconds: f32) {
        self.facing_remaining = self.facing_remaining.max(seconds);
    }

    /// Clears every lock.
    pub fn release(&mut self) {
        *self = Self::default();
    }

    /// Whether input movement is locked.
    pub fn is_locked(&self) -> bool {
        self.remaining > 0.0
    }

    /// The driven velocity, while one is active.
    pub fn driving(&self) -> Option<Vec2> {
        (self.drive_remaining > 0.0).then_some(self.drive)
    }

    /// Whether the facing is locked.
    pub fn facing_locked(&self) -> bool {
        self.facing_remaining > 0.0
    }

    /// Seconds left on the movement lock.
    pub fn remaining(&self) -> f32 {
        self.remaining
    }

    fn tick(&mut self, delta: f32) {
        self.remaining = (self.remaining - delta).max(0.0);
        self.drive_remaining = (self.drive_remaining - delta).max(0.0);
        self.facing_remaining = (self.facing_remaining - delta).max(0.0);
    }
}

/// Counts every movement lock down.
fn tick_movement_locks(time: Res<Time>, mut locks: Query<&mut MovementLock>) {
    for mut lock in &mut locks {
        if *lock != MovementLock::default() {
            lock.tick(time.delta_secs());
        }
    }
}

impl CharacterMovement {
    /// Top speed in `direction` for a character facing `facing`.
    pub fn speed_towards(&self, facing: Vec2, direction: Vec2) -> f32 {
        let alignment = facing
            .normalize_or_zero()
            .dot(direction.normalize_or_zero());
        let factor = if alignment >= 0.0 {
            self.strafe_factor.lerp(1.0, alignment)
        } else {
            let backpedal = if self.full_speed_backwards {
                1.0
            } else {
                self.backpedal_factor
            };
            self.strafe_factor.lerp(backpedal, -alignment)
        };
        self.speed * self.speed_scale * factor
    }
}

type Mover<'a> = (
    &'a CharacterMovement,
    &'a MovementInput,
    &'a MovementLock,
    Option<&'a Rotation>,
    Option<&'a Traction>,
    &'a mut LinearVelocity,
);

/// The horizontal velocity input asks for, after traction.
fn walking_velocity(
    movement: &CharacterMovement,
    input: &MovementInput,
    rotation: Option<&Rotation>,
    traction: Option<&Traction>,
    current: Vec2,
    delta: f32,
) -> Vec2 {
    let speed = match rotation {
        Some(rotation) => movement.speed_towards((rotation.0 * Vec3::NEG_Z).xz(), input.0),
        None => movement.speed * movement.speed_scale,
    };
    let grip = traction.map_or(1.0, |traction| traction.0);
    slide(current, input.0 * speed, grip, delta)
}

/// Turns each character's input into horizontal velocity, or follows a driving lock.
fn apply_movement(time: Res<Time>, mut query: Query<Mover, Without<Momentum>>) {
    for (movement, input, lock, rotation, traction, mut velocity) in &mut query {
        if let Some(drive) = lock.driving() {
            velocity.x = drive.x;
            velocity.z = drive.y;
            continue;
        }
        let current = Vec2::new(velocity.x, velocity.z);
        let walked = if lock.is_locked() {
            Vec2::ZERO
        } else {
            walking_velocity(
                movement,
                input,
                rotation,
                traction,
                current,
                time.delta_secs(),
            )
        };
        velocity.x = walked.x;
        velocity.z = walked.y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACING: Vec2 = Vec2::new(0.0, -1.0);

    fn movement() -> CharacterMovement {
        CharacterMovement {
            speed: 10.0,
            strafe_factor: 0.6,
            backpedal_factor: 0.5,
            speed_scale: 1.0,
            full_speed_backwards: false,
        }
    }

    fn assert_speed(direction: Vec2, expected: f32) {
        let speed = movement().speed_towards(FACING, direction);
        assert!(
            (speed - expected).abs() < 1e-4,
            "{direction}: {speed} != {expected}"
        );
    }

    fn run_slide(mut velocity: Vec2, target: Vec2, traction: f32, seconds: f32) -> Vec2 {
        let dt = 1.0 / 60.0;
        for _ in 0..(seconds / dt) as usize {
            velocity = slide(velocity, target, traction, dt);
        }
        velocity
    }

    #[test]
    fn full_traction_moves_and_stops_at_once() {
        let target = Vec2::new(5.0, 0.0);
        assert_eq!(slide(Vec2::ZERO, target, 1.0, 0.016), target);
        assert_eq!(slide(target, Vec2::ZERO, 1.0, 0.016), Vec2::ZERO);
    }

    #[test]
    fn on_ice_you_push_off_quickly_but_coast_a_long_way() {
        let target = Vec2::new(5.0, 0.0);
        let pushed = run_slide(Vec2::ZERO, target, 0.25, 0.4);
        assert!(pushed.x > 4.0, "{pushed}");
        let coasting = run_slide(target, Vec2::ZERO, 0.25, 0.4);
        assert!(coasting.x > 2.5, "{coasting}");
    }

    #[test]
    fn on_ice_turning_carries_the_old_momentum() {
        let turned = run_slide(Vec2::new(5.0, 0.0), Vec2::new(0.0, 5.0), 0.25, 0.3);
        assert!(turned.x > 1.5 && turned.y > 0.0, "{turned}");
    }

    #[test]
    fn locks_extend_but_never_shorten() {
        let mut lock = MovementLock::default();
        assert!(!lock.is_locked());
        lock.lock_for(0.5);
        lock.lock_for(0.2);
        assert_eq!(lock.remaining(), 0.5);
        lock.lock_for(0.8);
        assert_eq!(lock.remaining(), 0.8);
    }

    #[test]
    fn locks_run_out() {
        let mut lock = MovementLock::default();
        lock.lock_for(0.1);
        lock.tick(0.06);
        assert!(lock.is_locked());
        lock.tick(0.06);
        assert!(!lock.is_locked());
        assert_eq!(lock.remaining(), 0.0);
    }

    #[test]
    fn driving_pushes_then_runs_out() {
        let mut lock = MovementLock::default();
        lock.drive(Vec2::new(5.0, 0.0), 0.5);
        lock.lock_for(1.0);
        assert_eq!(lock.driving(), Some(Vec2::new(5.0, 0.0)));
        lock.tick(0.6);
        assert_eq!(lock.driving(), None);
        assert!(lock.is_locked());
    }

    #[test]
    fn facing_locks_independently() {
        let mut lock = MovementLock::default();
        lock.lock_facing_for(0.3);
        assert!(lock.facing_locked() && !lock.is_locked());
        lock.tick(0.4);
        assert!(!lock.facing_locked());
    }

    #[test]
    fn infinite_locks_last_until_released() {
        let mut lock = MovementLock::default();
        lock.lock_for(f32::INFINITY);
        lock.tick(1000.0);
        assert!(lock.is_locked());
        lock.release();
        assert!(!lock.is_locked());
    }

    #[test]
    fn release_ends_the_lock() {
        let mut lock = MovementLock::default();
        lock.lock_for(1.0);
        lock.release();
        assert!(!lock.is_locked());
    }

    #[test]
    fn the_speed_scale_slows_every_direction() {
        let movement = CharacterMovement {
            speed: 6.0,
            strafe_factor: 0.5,
            speed_scale: 0.5,
            ..default()
        };
        assert!((movement.speed_towards(Vec2::Y, Vec2::Y) - 3.0).abs() < 1e-5);
        assert!((movement.speed_towards(Vec2::Y, Vec2::X) - 1.5).abs() < 1e-5);
    }

    #[test]
    fn full_speed_backwards_matches_forward_and_keeps_strafing_slower() {
        let movement = CharacterMovement {
            full_speed_backwards: true,
            ..movement()
        };
        let forward = movement.speed_towards(FACING, FACING);
        assert!((movement.speed_towards(FACING, -FACING) - forward).abs() < 1e-5);
        assert!((movement.speed_towards(FACING, Vec2::X) - 6.0).abs() < 1e-5);
    }

    #[test]
    fn forward_keeps_full_speed() {
        assert_speed(FACING, 10.0);
    }

    #[test]
    fn sideways_uses_the_strafe_factor() {
        assert_speed(Vec2::X, 6.0);
        assert_speed(Vec2::NEG_X, 6.0);
    }

    #[test]
    fn backwards_uses_the_backpedal_factor() {
        assert_speed(-FACING, 5.0);
    }

    #[test]
    fn diagonals_blend_between_factors() {
        let alignment = std::f32::consts::FRAC_1_SQRT_2;
        assert_speed(Vec2::new(1.0, -1.0), 10.0 * 0.6.lerp(1.0, alignment));
        assert_speed(Vec2::new(1.0, 1.0), 10.0 * 0.6.lerp(0.5, alignment));
    }

    #[test]
    fn analog_input_scales_direction_not_factor() {
        let half = movement().speed_towards(FACING, FACING * 0.5);
        assert!((half - 10.0).abs() < 1e-4);
    }
}
