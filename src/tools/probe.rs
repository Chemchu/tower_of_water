//! Scripted runs for checking the game without playing it: `TW_PROBE=<script>` drives the
//! controls on a timeline, logs the player's state, saves screenshots to
//! `target/probe_<script>_<name>.png` and quits at the end.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use character_controller::prelude::Grounded;
use orbit_camera::prelude::OrbitCamera;

use crate::base::controls::{Controls, ControlsSystems};
use crate::base::roles::Player;

const PROBE_VAR: &str = "TW_PROBE";
const LOG_EVERY: f32 = 0.25;

/// Runs the script named by `TW_PROBE`, if any.
pub struct ProbePlugin;

impl Plugin for ProbePlugin {
    fn build(&self, app: &mut App) {
        let Ok(name) = std::env::var(PROBE_VAR) else {
            return;
        };
        let Some(steps) = script(&name) else {
            error!("unknown probe script {name}");
            return;
        };
        app.insert_resource(Probe {
            name,
            steps,
            next: 0,
            elapsed: 0.0,
            held: Controls::default(),
            since_log: 0.0,
        })
        .add_systems(PreUpdate, drive.after(ControlsSystems))
        .add_systems(Last, log_player);
    }
}

/// One thing a script does at its time.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Holds these controls until changed.
    Hold(Controls),
    /// Puts the player at a point, standing still.
    Teleport(Vec3),
    /// Turns the camera to this yaw and pitch, in degrees.
    Look(f32, f32),
    /// Saves a screenshot under this name.
    Shot(&'static str),
    /// Ends the run.
    Quit,
}

/// A script's steps, each at its time in seconds.
type Script = Vec<(f32, Step)>;

#[derive(Resource, Debug)]
struct Probe {
    name: String,
    steps: Script,
    next: usize,
    elapsed: f32,
    held: Controls,
    since_log: f32,
}

/// Controls that move forward, optionally sprinting.
fn forward(sprint: bool) -> Controls {
    Controls {
        movement: Vec2::Y,
        sprint,
        ..default()
    }
}

/// The steps of the script `name`.
fn script(name: &str) -> Option<Script> {
    let steps = match name {
        "tour" => vec![
            (3.0, Step::Shot("start")),
            (3.1, Step::Hold(forward(false))),
            (5.0, Step::Shot("running")),
            (5.1, Step::Hold(Controls::default())),
            (5.2, Step::Teleport(Vec3::new(-18.0, 0.0, -13.0))),
            (5.3, Step::Look(90.0, 15.0)),
            (7.0, Step::Shot("house_outside")),
            (7.1, Step::Teleport(Vec3::new(-24.0, 0.1, -12.0))),
            (9.0, Step::Shot("house_inside")),
            (9.1, Step::Teleport(Vec3::new(24.0, 0.0, -2.0))),
            (9.2, Step::Look(0.0, 10.0)),
            (11.0, Step::Shot("ramps")),
            (11.1, Step::Teleport(Vec3::new(60.0, 0.0, -40.0))),
            (11.2, Step::Look(-27.0, 5.0)),
            (13.0, Step::Shot("hills")),
            (13.1, Step::Quit),
        ],
        _ => return None,
    };
    Some(steps)
}

/// Runs the steps that are due and holds the scripted controls.
fn drive(
    time: Res<Time<Real>>,
    mut probe: ResMut<Probe>,
    mut controls: ResMut<Controls>,
    mut players: Query<(&mut Position, &mut LinearVelocity), With<Player>>,
    mut cameras: Query<&mut OrbitCamera>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    probe.elapsed += time.delta_secs();
    while let Some((at, step)) = probe.steps.get(probe.next).cloned() {
        if at > probe.elapsed {
            break;
        }
        probe.next += 1;
        match step {
            Step::Hold(held) => probe.held = held,
            Step::Teleport(point) => {
                for (mut position, mut velocity) in &mut players {
                    position.0 = point + Vec3::Y * crate::humanoid::character::STANDING_HEIGHT;
                    velocity.0 = Vec3::ZERO;
                }
                for mut camera in &mut cameras {
                    camera.pivot = point + Vec3::Y * camera.profile.pivot_height;
                }
            }
            Step::Look(yaw, pitch) => {
                for mut camera in &mut cameras {
                    camera.yaw = yaw.to_radians();
                    camera.pitch = pitch.to_radians();
                }
            }
            Step::Shot(shot) => {
                let path = format!("target/probe_{}_{shot}.png", probe.name);
                info!("probe shot {path}");
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path));
            }
            Step::Quit => {
                exit.write(AppExit::Success);
            }
        }
    }
    *controls = probe.held;
}

/// Logs the player's position, speed and ground contact a few times a second.
fn log_player(
    time: Res<Time<Real>>,
    mut probe: ResMut<Probe>,
    players: Query<(&Position, &LinearVelocity, &Grounded), With<Player>>,
) {
    probe.since_log += time.delta_secs();
    if probe.since_log < LOG_EVERY {
        return;
    }
    probe.since_log = 0.0;
    for (position, velocity, grounded) in &players {
        info!(
            "probe t={:.2} pos={:.2} speed={:.2} vy={:.2} grounded={}",
            probe.elapsed,
            position.0,
            velocity.0.xz().length(),
            velocity.y,
            grounded.on_ground
        );
    }
}
