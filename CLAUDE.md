# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Tower of Water is a third-person exploration game on Bevy 0.20 with avian3d 0.8 physics, Rust edition 2024. The target feel is Shadow of the Colossus and Breath of the Wild: a character that walks, jogs, runs and jumps with weight, and an orbit camera that never clips and adapts between open fields and interiors. There are no guns or grenades.

Many crates were copied from the sibling project `../round_battler` and are now owned here; they may diverge.

## Environment and Commands

The dev shell is defined with devenv (`devenv.nix`): Rust toolchain, Vulkan/Wayland/X11/ALSA runtime libraries via `LD_LIBRARY_PATH`, linking with `mold`. Run cargo inside it (`devenv shell -- cargo …`).

```bash
cargo run                         # play (Esc pauses and frees the cursor, click resumes)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
TW_PROBE=tour cargo run           # scripted run: screenshots in target/probe_tour_*.png, `probe t=` log lines
TW_PROBE=moves cargo run          # acceleration, sprint reversal, ledge jump, stairs and ramps, logged
TW_PROBE=gaits cargo run          # walk, jog, sprint and jump screenshots
TW_PROBE=drop cargo run           # walk off the tower top holding forward; landing state, recovery and shake logged
TW_PROBE=feet cargo run           # close side shots of foot IK on stairs, a ledge edge and a ramp
```

Pre-commit hooks run `clippy` and `rustfmt`.

## Commits

Claude may commit but never pushes. Messages are `feat|fix|chore|refactor: message`, with no Co-Authored-By trailer. Prefer many small commits that each build.

## Architecture

Reusable systems live in workspace crates under `crates/`; the game is `src/`. `main.rs` only composes plugins. Workspace crate plugins are added once, from `crate_plugins::CratePlugins`. Structure rules (plugin per file, layers, observers vs systems, docs) are in `.claude/rules/rust/bevy-structure.md`.

### Workspace crates

- `motion_math` — `decay`, `smoothing`, angle helpers.
- `ik` → `bevy_ik` — two-bone and FABRIK solvers; used only for foot IK.
- `bevy_skeleton` — `BoneIndex` / `Bones` name lookups.
- `character_controller` — a dynamic capsule riding over the ground (`GroundFollow`, `Grounded`), `CharacterMovement`, `MovementInput`, `MovementLock`, `Traction`, `FaceMovement`, `Momentum` (weighty speed and turning), `Jump` (buffer, coyote time, heavier fall), `GroundRelease`, `Landed`/`Jumped` events. Ground probes start at feet + `max_step`; slopes steeper than `max_slope` block movement into them. Runs in `CharacterControllerSystems` (`Update`), chained by `ControllerStep` (Move → Ground → Jump).
- `character_anim` — glTF rigs, locomotion, actions by claims (`Want`), air clips (the landing clip plays on a `Land` event from the game), foot IK. Every pose comes from a clip; the only bones moved in code are the feet (foot IK).
- `orbit_camera` — `OrbitCamera` (yaw, pitch, `CameraProfile`, trailing pivot led by `LookAhead`), `OrbitInput`, `OrbitTarget`, `CameraCollision` (sphere cast, fast in, slow out), `Recenter` (idle drift, button swing), `Surroundings` (ceiling and wall rays blend an outdoor and an indoor `CameraProfile`), `CameraShake` / `ShakeCamera`. Runs in `OrbitCameraSystems` (`PostUpdate`), chained by `OrbitStep`.

### Game crate (`src/`), bottom layer first

- `base/` — `pause` (`Pause` state: virtual time stops, cursor freed), `physics` (`GameLayer`), `controls/` (every input on `bevy_enhanced_input`, read into the `Controls` snapshot in `ControlsSystems`; rebind via `ControlBindings`; gamepad defaults follow BotW: North jumps, South sprints, ZL recentres), `roles::Player`.
- `world/` — `environment` (sky, sun, ambient), `greybox/` (the test level: plain and hills, ramps of 10–50°, stairs with 15/25/60 cm steps (the round capsule bottom rides over edges up to about 45 cm), ledges, pillars, an alley, a house with a low back room, a spiral tower).
- `humanoid/` — `character/` (capsule body, the UAL1 Standard mannequin and its clips, the controller/animation bridge).
- `actors/` — `player/` (spawn; `gait` picks walk 1.4 / jog 4.5 / sprint 7 m/s from stick tilt, the walk toggle and sprint; camera-relative steering with `Momentum`; jump on the button via `JumpPressed`; `state` is the `PlayerState` machine (`Grounded`, `Airborne`, `Landing`): a hard landing triggers `Land`, stops the body and holds movement, facing and jumping for its recovery).
- `presentation/` — `camera` (spawns the orbit camera with collision, recentring and surroundings on `GameLayer::Default`, feeds it `Controls`, fog), `feedback` (landing shake and gamepad rumble from `Landed`, field of view widening while sprinting), `fade` (the player turns see-through when the camera is closer than 1.2 m).
- `tools/` — `probe` (`TW_PROBE` scripts).

## Assets

`assets/models/ual1_standard.glb` is Quaternius' Universal Animation Library (Standard, CC0), extracted from `art/Universal Animation Library[Standard].zip` (`Unreal-Godot/UAL1_Standard.glb`). Its locomotion is forward-only; measured root speeds: `Walk_Loop` 0.98 m/s, `Jog_Fwd_Loop` 5.36 m/s, `Sprint_Loop` 8.25 m/s. `Jump_Start` is a 1.33 s wind-up.

## Conventions

- No code comments (`//`). Every function gets a short `///` doc; modules a `//!` header.
- Gameplay numbers are named constants next to the code that uses them.
- IK is only for feet. Never fake a missing animation by moving bones in code.
