# bevy_ik

Inverse kinematics on Bevy bone hierarchies.

Insert an `IkChain` on the tip bone (the foot, the hand) and set its `target` each frame. The chain spans `solver.bones()` bones above the tip; `weight` blends between the animated pose (0) and the solved one (1). `pole` or `bend_hint` steer which way it bends, and `tip_rotation` says whether the tip keeps its animated rotation, follows its parent or turns toward a world rotation.

## Systems

`IkPlugin` adds `IkSystems::Solve` to `PostUpdate`, after `AnimationSystems` and before transform propagation. World transforms are composed from local ones mid-frame with `bevy_skeleton::world_transform`.

## Example

```rust
use bevy::prelude::*;
use bevy_ik::prelude::*;

fn add_foot_ik(mut commands: Commands, foot: Entity) {
    commands.entity(foot).insert(IkChain { weight: 0.0, ..IkChain::two_bone(Vec3::ZERO) });
}
```

## Used by

`character_anim` (foot placement on uneven ground). Foot IK is the only place bones move in code.
