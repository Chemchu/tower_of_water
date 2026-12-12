# character_controller

A character controller for Bevy and Avian, on a dynamic capsule with locked rotation.

- `movement`: `MovementInput` (the wanted direction) becomes velocity through `CharacterMovement` (speed, strafe and backpedal shares, a speed scale). `Traction` makes ice slippery; `MovementLock` holds input still, drives a lunge or freezes the facing.
- `momentum`: `Momentum` moves a body along its facing with built-up speed: acceleration and deceleration, turns that widen with speed, a brake before sharp reversals, and air control that keeps momentum. It turns the body itself (use it instead of `FaceMovement`).
- `ground`: `GroundFollow` rides the capsule at a fixed height over the ground with a shape cast, following slopes; `Grounded` reports what was found. `GroundRelease` ignores the ground while a body takes off; `Landed { fall_speed }` fires on touchdown.
- `jump`: `Jump` (height, buffer and coyote times, fall gravity). Trigger `JumpPressed`; `Jumped` fires on takeoff.
- `facing`: `FaceMovement` turns the body toward its input.

## Systems

`CharacterControllerPlugin` puts everything in `CharacterControllerSystems` in `Update`, chained as `ControllerStep::Move` → `Ground` → `Jump`. Write `MovementInput` before the set; read velocities and `Grounded` after it.

## Example

```rust
use avian3d::prelude::*;
use bevy::prelude::*;
use character_controller::prelude::*;

fn spawn_walker(mut commands: Commands) {
    commands.spawn((
        RigidBody::Dynamic,
        Collider::capsule(0.3, 1.0),
        CharacterMovement::default(),
        GroundFollow::new(0.9),
        FaceMovement::default(),
    ));
}
```

## Used by

The game's player (`actors::player`), fed camera-relative input from `base::controls`.
