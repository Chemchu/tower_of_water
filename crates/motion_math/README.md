# motion_math

Small, engine-agnostic helpers for motion, on `glam`. Forward is `-Z` and up is `+Y`, as in Bevy.

| Function | What it gives |
|---|---|
| `decay(rate, dt)` | the share left after exponential decay: `exp(-rate * dt)` |
| `smoothing(rate, dt)` | the frame-rate independent share to move toward a target |
| `blend_towards(current, target, max_step)` | a step toward a target, capped |
| `wrap_angle(angle)` | an angle wrapped into `[-π, π)` |
| `yaw_of_direction(v)`, `yaw_of(q)` | yaw about `+Y` of a direction or rotation |
| `pitch_of(v)` | pitch of a direction above the horizontal |

## Example

```rust
use motion_math::smoothing;

fn follow(current: f32, target: f32, dt: f32) -> f32 {
    current + (target - current) * smoothing(12.0, dt)
}
```

## Used by

`character_controller`, `character_anim` and the game's camera code; use these instead of re-deriving the formulas.
