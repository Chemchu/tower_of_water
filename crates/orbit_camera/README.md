# orbit_camera

A third-person orbit camera for Bevy and Avian.

- `OrbitCamera`: yaw and pitch, the `LookSettings` that turn them, the `CameraProfile` in use (distance, pivot height, field of view) and the pivot that trails the `OrbitTarget` (faster sideways than vertically, so jumps barely move the view).
- `OrbitInput`: this frame's mouse motion and stick deflection; the game writes it on the camera.
- `CameraShake` and the `ShakeCamera { trauma }` event: a rotation-only wobble of trauma² that decays over real time.

## Systems

`OrbitCameraPlugin` runs everything in `OrbitCameraSystems` in `PostUpdate`, before transform propagation, chained as `OrbitStep::Turn` → `Follow` → `Place` → `Shake`. Write `OrbitInput` before it.

## Example

```rust
use bevy::prelude::*;
use orbit_camera::prelude::*;

fn spawn_camera(mut commands: Commands) {
    commands.spawn(OrbitCamera::behind(Vec3::ZERO, 0.0));
    commands.spawn((OrbitTarget, Transform::default()));
}
```

## Used by

The game's `presentation::camera` (spawns it, feeds it `Controls`) and `actors::player` (moves relative to its yaw).
