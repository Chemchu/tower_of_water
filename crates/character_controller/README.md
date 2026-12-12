# character_controller

A character controller for Bevy and Avian, on a dynamic capsule with locked rotation.

- `movement`: `MovementInput` (the wanted direction) becomes velocity through `CharacterMovement` (speed, strafe and backpedal shares, a speed scale). `Traction` makes ice slippery; `MovementLock` holds input still, drives a lunge or freezes the facing; `Towed` and `RopeLimit` let a rope pull or restrain the character.
- `ground`: `GroundFollow` rides the capsule at a fixed height over the ground with a shape cast, following slopes; `Grounded` reports what was found.
- `facing`: `FaceMovement` turns the body toward its input.
- `hang`: `Hanging` pulls a body toward a grip with gravity off (rope climbing).

## Systems

`CharacterControllerPlugin` puts everything in `CharacterControllerSystems` in `Update`. Write `MovementInput` before the set; read velocities and `Grounded` after it.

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

`topdown` (camera-relative input and aim), and the game's player, zombies and NPCs; ropes, the lasso and climbing use `Towed`, `RopeLimit` and `Hanging`.
