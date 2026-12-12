# ik

Engine-agnostic inverse kinematics, on `glam`.

- `TwoBone::solve_joints(root, mid, tip, target, pole)`: exact two-bone IK with a pole hint; unreachable targets are clamped.
- `Fabrik { iterations, tolerance }`: FABRIK for longer chains, through the `IkSolver` trait.
- `bone_rotations(original, solved)`: the per-bone rotations that move a chain from its original joints to the solved ones.

## Example

```rust
use glam::Vec3;
use ik::{IkSolver, TwoBone};

let mut leg = [Vec3::ZERO, Vec3::new(0.0, -0.45, 0.05), Vec3::new(0.0, -0.9, 0.0)];
TwoBone.solve(&mut leg, Vec3::new(0.0, -0.8, 0.1), None)?;
# Ok::<(), ik::IkError>(())
```

## Used by

`bevy_ik` (`IkChain` solved in `PostUpdate`), which the game uses only for foot IK.
