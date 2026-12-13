# character_anim

Character animation for Bevy rigs built from glTF clips.

- `AnimationSet`: everything a character can play: idle, `locomotion` (`Locomotion::Directional`: eight `LocomotionClip`s blended by direction of travel and scaled by stride speed; or `Locomotion::Bands`: forward `SpeedBand`s — walk, jog, sprint — blended by ground speed with their cycles locked together), alternative `gaits`, `postures`, `ActionSpec`s, `AirClips`, `FootPlacement` and `Retarget`. Extra glTFs add clips or override them.
- `AnimationRig`: built and inserted (with a `bevy_skeleton::BoneIndex`) once the assets load. Observe `On<Add<AnimationRig>>` to attach props to bones.
- `FootPlacement` casts rays under the heel, ankle and ball of each foot. A sole on one plane follows it (flat ground, ramps); a sole across a step edge slides up to 12 cm along its length until it fits on one tread, or else rests flat on its highest point; a foot with nothing within a step below slides up to 30 cm in toward the body. Two-bone IK places the feet and the pelvis lowers so the lowest foot reaches.
- Actions are state-driven claims: trigger `Want::hold(entity, name, priority)` every frame you want an action held, or `Want::once(...)` to play it to its end. Higher priorities interrupt once the running action's `Cancel` allows; upper-body actions play over locomotion. `ActionStarted` reports starts; `ReleaseAction` lets a repeating section or held pose finish; `ActionPitch` blends aimed variants.
- `ActiveGait` and `ActivePosture` choose a gait and a posture; `GroundContact` drives the air clips: an optional `TakeoffClip` when the body leaves the ground rising (started past its crouch, held until the top of the jump), falling, and the landing clip when the game triggers `Land { entity, strength }` (the game decides what counts as a hard landing).

## Systems

`CharacterAnimPlugin` adds `CharacterAnimSystems` to `PostUpdate`: rig building, actions, air and locomotion before `AnimationSystems`; retargeting and foot placement after it and before `IkSystems::Solve`. Per the project rules, every pose comes from a clip; only foot IK moves bones in code.

## Example

```rust
use bevy::prelude::*;
use character_anim::prelude::*;

fn hold_aim(mut commands: Commands, shooters: Query<Entity, With<AnimationRig>>) {
    for shooter in &shooters {
        commands.trigger(Want::hold(shooter, "Rifle_Idle_Aiming_Upright", 2));
    }
}
```

## Used by

The game's `humanoid::character` (the mannequin, its clips and air and foot settings).
