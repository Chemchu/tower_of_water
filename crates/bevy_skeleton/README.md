# bevy_skeleton

Bone hierarchy helpers for Bevy rigs.

- `BoneIndex`: a component on a rig root mapping bone names to entities. `character_anim` inserts it with the `AnimationRig` once the rig is built.
- `Bones`: a `SystemParam` with `find(root, name)`, which uses the index when present and walks the hierarchy otherwise.
- `world_transform(entity, parents, transforms)`: a bone's world transform composed from local transforms, for code that runs after bones moved but before transform propagation (IK, ragdolls, held items).

## Example

```rust
use bevy::prelude::*;
use bevy_skeleton::Bones;

fn grab_hand(rigs: Query<Entity, With<Transform>>, bones: Bones) {
    for rig in &rigs {
        if let Some(hand) = bones.find(rig, "hand_r") {
            info!("hand bone {hand}");
        }
    }
}
```

## Used by

`character_anim` (builds the index) and `bevy_ik`.
