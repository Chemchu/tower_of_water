//! Weighty movement for a body that goes where it faces: speed builds up and bleeds off,
//! turns tighten as it slows and widen as it runs, a sharp reversal at speed brakes before
//! turning, and in the air the body keeps its momentum with a little steering.

use std::f32::consts::FRAC_PI_2;

use avian3d::prelude::*;
use bevy::prelude::*;
use motion_math::{blend_towards, wrap_angle, yaw_of, yaw_of_direction};

use crate::ControllerStep;
use crate::ground::Grounded;
use crate::movement::{CharacterMovement, MovementInput, MovementLock};

const MIN_INPUT: f32 = 0.05;
const MIN_AIR_HEADING_SPEED: f32 = 0.5;

/// Moves [`Momentum`] bodies.
pub struct MomentumPlugin;

impl Plugin for MomentumPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, carry_momentum.in_set(ControllerStep::Move));
    }
}

/// Moves the body along its facing with built-up speed instead of snapping to its input; it
/// turns the body itself, so it replaces [`FaceMovement`](crate::facing::FaceMovement).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(CharacterMovement)]
pub struct Momentum {
    /// Speed gained per second on the ground, in m/s².
    pub acceleration: f32,
    /// Speed lost per second when easing off, in m/s².
    pub deceleration: f32,
    /// Speed lost per second while braking for a reversal, in m/s².
    pub brake: f32,
    /// Turn speed when standing, in radians per second.
    pub slow_turn_rate: f32,
    /// Turn speed at [`Self::fast_speed`] and above, in radians per second.
    pub fast_turn_rate: f32,
    /// Speed at which turning is slowest, in metres per second.
    pub fast_speed: f32,
    /// Turns wider than this brake before turning, in radians.
    pub reverse_angle: f32,
    /// Below this speed a reversal turns at once, in metres per second.
    pub pivot_speed: f32,
    /// Speed change per second from steering in the air, in m/s².
    pub air_acceleration: f32,
    /// Turn speed in the air, in radians per second.
    pub air_turn_rate: f32,
    /// Current ground speed along the facing; never more than the body really moved.
    pub speed: f32,
}

impl Default for Momentum {
    fn default() -> Self {
        Self {
            acceleration: 14.0,
            deceleration: 18.0,
            brake: 30.0,
            slow_turn_rate: 14.0,
            fast_turn_rate: 5.0,
            fast_speed: 7.0,
            reverse_angle: 140f32.to_radians(),
            pivot_speed: 3.5,
            air_acceleration: 4.0,
            air_turn_rate: 4.0,
            speed: 0.0,
        }
    }
}

/// Where a body faces and how fast it moves along that facing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stride {
    /// Facing, as a yaw where 0 faces `-z`.
    pub yaw: f32,
    /// Speed along the facing, in metres per second.
    pub speed: f32,
}

impl Stride {
    /// The horizontal velocity, `x` and `z`.
    pub fn velocity(&self) -> Vec2 {
        Vec2::new(-self.yaw.sin(), -self.yaw.cos()) * self.speed
    }
}

impl Momentum {
    /// Turn speed at `speed`, slower the faster the body goes.
    pub fn turn_rate(&self, speed: f32) -> f32 {
        let share = (speed / self.fast_speed.max(f32::EPSILON)).clamp(0.0, 1.0);
        self.slow_turn_rate.lerp(self.fast_turn_rate, share)
    }

    /// One frame on the ground from `stride` toward `wanted`, the wanted velocity.
    pub fn ground_step(&self, stride: Stride, wanted: Vec2, delta: f32) -> Stride {
        let wanted_speed = wanted.length();
        if wanted_speed < MIN_INPUT {
            return Stride {
                speed: blend_towards(stride.speed, 0.0, self.deceleration * delta),
                ..stride
            };
        }
        let wanted_yaw = yaw_of_direction(Vec3::new(wanted.x, 0.0, wanted.y));
        let gap = wrap_angle(wanted_yaw - stride.yaw);
        if gap.abs() > self.reverse_angle && stride.speed > self.pivot_speed {
            return Stride {
                speed: blend_towards(stride.speed, 0.0, self.brake * delta),
                ..stride
            };
        }
        let step = self.turn_rate(stride.speed) * delta;
        let yaw = wrap_angle(stride.yaw + gap.clamp(-step, step));
        let remaining = wrap_angle(wanted_yaw - yaw).abs();
        let allowed = wanted_speed * (1.0 - remaining / FRAC_PI_2).clamp(0.0, 1.0);
        let rate = if allowed > stride.speed {
            self.acceleration
        } else {
            self.deceleration
        };
        Stride {
            yaw,
            speed: blend_towards(stride.speed, allowed, rate * delta),
        }
    }

    /// One frame in the air: the velocity drifts toward `wanted` and the body turns toward
    /// where it flies (or toward `wanted` when barely moving).
    pub fn air_step(&self, yaw: f32, velocity: Vec2, wanted: Vec2, delta: f32) -> (f32, Vec2) {
        let steer = if wanted.length() < MIN_INPUT {
            Vec2::ZERO
        } else {
            (wanted - velocity).clamp_length_max(self.air_acceleration * delta)
        };
        let velocity = velocity + steer;
        let heading = if velocity.length() > MIN_AIR_HEADING_SPEED {
            velocity
        } else {
            wanted
        };
        if heading.length() < MIN_INPUT {
            return (yaw, velocity);
        }
        let target = yaw_of_direction(Vec3::new(heading.x, 0.0, heading.y));
        let step = self.air_turn_rate * delta;
        let turned = wrap_angle(yaw + wrap_angle(target - yaw).clamp(-step, step));
        (turned, velocity)
    }
}

type MomentumBody<'a> = (
    &'a mut Momentum,
    &'a CharacterMovement,
    &'a MovementInput,
    &'a MovementLock,
    Option<&'a Grounded>,
    &'a mut Rotation,
    &'a mut LinearVelocity,
);

/// Steps every [`Momentum`] body on the ground or in the air and writes its facing and
/// horizontal velocity; speed lost to walls since last frame stays lost.
fn carry_momentum(time: Res<Time>, mut bodies: Query<MomentumBody>) {
    let delta = time.delta_secs();
    for (mut momentum, movement, input, lock, grounded, mut rotation, mut velocity) in &mut bodies {
        if let Some(drive) = lock.driving() {
            velocity.x = drive.x;
            velocity.z = drive.y;
            momentum.speed = drive.length();
            continue;
        }
        let wanted = if lock.is_locked() {
            Vec2::ZERO
        } else {
            input.0.clamp_length_max(1.0) * movement.speed * movement.speed_scale
        };
        let yaw = yaw_of(rotation.0);
        let horizontal = Vec2::new(velocity.x, velocity.z);
        momentum.speed = momentum.speed.min(horizontal.length());
        let (yaw, horizontal) = if grounded.is_none_or(|grounded| grounded.on_ground) {
            let stride = momentum.ground_step(
                Stride {
                    yaw,
                    speed: momentum.speed,
                },
                wanted,
                delta,
            );
            momentum.speed = stride.speed;
            (stride.yaw, stride.velocity())
        } else {
            let (yaw, horizontal) = momentum.air_step(yaw, horizontal, wanted, delta);
            momentum.speed = horizontal.length();
            (yaw, horizontal)
        };
        if !lock.facing_locked() {
            rotation.0 = Quat::from_rotation_y(yaw);
        }
        velocity.x = horizontal.x;
        velocity.z = horizontal.y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;
    const NORTH: Vec2 = Vec2::new(0.0, -1.0);

    fn run(momentum: &Momentum, mut stride: Stride, wanted: Vec2, seconds: f32) -> Stride {
        for _ in 0..(seconds / STEP).round() as usize {
            stride = momentum.ground_step(stride, wanted, STEP);
        }
        stride
    }

    fn still() -> Stride {
        Stride {
            yaw: 0.0,
            speed: 0.0,
        }
    }

    #[test]
    fn a_zero_yaw_stride_moves_north() {
        let stride = Stride {
            yaw: 0.0,
            speed: 2.0,
        };

        assert!(stride.velocity().distance(NORTH * 2.0) < 1e-6);
    }

    #[test]
    fn speed_builds_up_instead_of_snapping() {
        let momentum = Momentum::default();

        let early = run(&momentum, still(), NORTH * 6.0, 0.1);
        let later = run(&momentum, still(), NORTH * 6.0, 1.0);

        assert!(early.speed > 0.5 && early.speed < 3.0, "{}", early.speed);
        assert!((later.speed - 6.0).abs() < 1e-4, "{}", later.speed);
    }

    #[test]
    fn letting_go_slows_to_a_stop() {
        let momentum = Momentum::default();
        let running = Stride {
            yaw: 0.0,
            speed: 6.0,
        };

        let stopped = run(&momentum, running, Vec2::ZERO, 1.0);

        assert_eq!(stopped.speed, 0.0);
    }

    #[test]
    fn standing_still_turns_around_on_the_spot_before_moving_off() {
        let momentum = Momentum::default();
        let south = -NORTH * 4.0;

        let first = momentum.ground_step(still(), south, STEP);
        let settled = run(&momentum, still(), south, 0.6);

        assert!(first.speed < 0.05, "{}", first.speed);
        assert!(settled.velocity().normalize().distance(-NORTH) < 1e-3);
    }

    #[test]
    fn running_turns_wider_than_walking() {
        let momentum = Momentum::default();

        assert!(momentum.turn_rate(7.0) < momentum.turn_rate(1.0));
    }

    #[test]
    fn a_sharp_reversal_at_speed_brakes_without_turning() {
        let momentum = Momentum::default();
        let sprinting = Stride {
            yaw: 0.0,
            speed: 7.0,
        };

        let braking = run(&momentum, sprinting, -NORTH * 7.0, 0.1);

        assert_eq!(braking.yaw, 0.0);
        assert!(braking.speed < 5.0, "{}", braking.speed);
    }

    #[test]
    fn a_reversal_turns_around_once_slow_enough() {
        let momentum = Momentum::default();
        let sprinting = Stride {
            yaw: 0.0,
            speed: 7.0,
        };

        let turned = run(&momentum, sprinting, -NORTH * 7.0, 1.2);

        assert!(turned.velocity().normalize().distance(-NORTH) < 1e-3);
    }

    #[test]
    fn the_air_keeps_momentum_with_little_steering() {
        let momentum = Momentum::default();
        let flying = NORTH * 6.0;

        let (_, steered) = momentum.air_step(0.0, flying, Vec2::X * 6.0, 0.1);

        assert!(steered.y < -5.5, "{steered}");
        assert!(steered.x > 0.0 && steered.x < 0.5, "{steered}");
    }

    #[test]
    fn letting_go_in_the_air_keeps_flying() {
        let momentum = Momentum::default();
        let flying = NORTH * 6.0;

        let (_, kept) = momentum.air_step(0.0, flying, Vec2::ZERO, 0.1);

        assert_eq!(kept, flying);
    }
}
