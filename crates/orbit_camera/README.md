# orbit_camera

A third-person orbit camera for Bevy and Avian.

- `OrbitCamera`: yaw and pitch, the `LookSettings` that turn them, the `CameraProfile` in use (distance, pivot height, field of view) and the pivot that trails the `OrbitTarget` (faster sideways than vertically, so jumps barely move the view). The pivot leads a moving target by its `LookAhead` (a quarter second of horizontal velocity, at most 1.2 m, eased). `fov_widening` adds to the profile's field of view for speed effects.
- `OrbitInput`: this frame's mouse motion, stick deflection and recentre request; the game writes it on the camera.
- `CameraCollision`: a sphere cast from the pivot toward the camera on the `blocking` layers (targets excluded). Walls pull the camera in at once; once clear it eases back out. Never closer than `min_distance`.
- `Surroundings`: a ceiling ray and a ring of eight wall rays from the pivot on the `blocking` layers. A ceiling, or walls on most sides, counts as enclosed; after `enter_hold` (or `leave_hold` to go back out) the camera's `CameraProfile` blends from `outdoor` (5.5 m, 55°) to `indoor` (2.8 m, 65°, lower pivot). `enclosure` reports the blend.
- `Recenter`: after `delay` seconds without look input, the camera drifts behind a target that runs across the view (none when it runs toward or away from the camera, more at higher speed). `OrbitInput::recenter` swings it quickly behind the target's facing and back to `rest_pitch`; any look input cancels the swing.
- `CameraShake` and the `ShakeCamera { trauma }` event: a rotation-only wobble of trauma² that decays over real time.

## Systems

`OrbitCameraPlugin` runs everything in `OrbitCameraSystems` in `PostUpdate`, before transform propagation, chained as `OrbitStep::Turn` → `Recenter` → `Sense` → `Follow` → `Collide` → `Place` → `Shake`. Write `OrbitInput` before it.

## Example

```rust
use bevy::prelude::*;
use orbit_camera::prelude::*;

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        OrbitCamera::behind(Vec3::ZERO, 0.0),
        CameraCollision::default(),
        Recenter::default(),
        Surroundings::default(),
    ));
    commands.spawn((OrbitTarget, Transform::default()));
}
```

## Used by

The game's `presentation::camera` (spawns it, feeds it `Controls`) and `actors::player` (moves relative to its yaw).
