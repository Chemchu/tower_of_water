//! Scripted runs for checking the game without playing it: `TW_PROBE=<script>` drives the
//! controls on a timeline, logs the player's state, saves screenshots to
//! `target/probe_<script>_<name>.png` and quits at the end.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use character_controller::prelude::{Grounded, Jumped, Landed, Momentum};
use orbit_camera::prelude::OrbitCamera;
use orbit_camera::prelude::*;

use crate::actors::player::PlayerState;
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
            jump: false,
            since_log: 0.0,
        })
        .add_systems(PreUpdate, drive.after(ControlsSystems))
        .add_systems(Last, log_player)
        .add_observer(log_jump)
        .add_observer(log_landing)
        .add_observer(log_shake);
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
    /// Presses jump for one frame.
    Jump,
    /// Brings the camera this close and its pivot to this height above the body's centre,
    /// indoors and out, in metres.
    Zoom(f32, f32),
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
    jump: bool,
    since_log: f32,
}

/// Controls that move forward, optionally sprinting.
fn forward(sprint: bool) -> Controls {
    toward(Vec2::Y, sprint)
}

/// Controls that move along `movement` relative to the camera, optionally sprinting.
fn toward(movement: Vec2, sprint: bool) -> Controls {
    Controls {
        movement,
        sprint,
        ..default()
    }
}

/// Stands still at `at`, looking along `yaw` degrees, from time `from`.
fn stand(from: f32, at: Vec3, yaw: f32) -> [(f32, Step); 3] {
    [
        (from, Step::Hold(Controls::default())),
        (from + 0.05, Step::Teleport(at)),
        (from + 0.1, Step::Look(yaw, 15.0)),
    ]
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
            (9.05, Step::Teleport(Vec3::new(-28.2, 0.1, -16.0))),
            (9.1, Step::Look(-90.0, 15.0)),
            (9.9, Step::Shot("house_wall")),
            (9.95, Step::Teleport(Vec3::new(24.0, 0.0, -2.0))),
            (9.2, Step::Look(0.0, 10.0)),
            (11.0, Step::Shot("ramps")),
            (11.1, Step::Teleport(Vec3::new(60.0, 0.0, -40.0))),
            (11.2, Step::Look(-27.0, 5.0)),
            (13.0, Step::Shot("hills")),
            (13.1, Step::Quit),
        ],
        "moves" => [
            vec![
                (2.0, Step::Hold(forward(false))),
                (4.0, Step::Hold(forward(true))),
                (6.0, Step::Shot("sprint")),
                (6.1, Step::Hold(toward(Vec2::NEG_Y, true))),
                (6.25, Step::Shot("reverse")),
                (8.0, Step::Hold(Controls::default())),
            ],
            stand(9.0, Vec3::new(0.0, 0.0, 6.5), 180.0).to_vec(),
            vec![
                (9.5, Step::Hold(forward(false))),
                (9.85, Step::Jump),
                (10.2, Step::Shot("ledge_jump")),
                (11.0, Step::Hold(Controls::default())),
            ],
            stand(12.0, Vec3::new(-2.0, 0.0, -8.0), 0.0).to_vec(),
            vec![
                (12.5, Step::Hold(forward(false))),
                (13.4, Step::Shot("stairs_climb")),
                (14.2, Step::Hold(Controls::default())),
                (14.9, Step::Shot("stairs_top")),
            ],
            stand(15.0, Vec3::new(2.0, 0.0, -8.0), 0.0).to_vec(),
            vec![(15.5, Step::Hold(forward(false)))],
            stand(18.0, Vec3::new(30.0, 0.0, -4.0), 0.0).to_vec(),
            vec![(18.5, Step::Hold(forward(false)))],
            stand(22.0, Vec3::new(34.0, 0.0, -4.0), 0.0).to_vec(),
            vec![(22.5, Step::Hold(forward(false))), (26.0, Step::Quit)],
        ]
        .concat(),
        "gaits" => vec![
            (2.0, Step::Look(-90.0, 5.0)),
            (2.1, Step::Hold(toward(Vec2::Y * 0.4, false))),
            (4.0, Step::Shot("walk")),
            (4.1, Step::Hold(forward(false))),
            (6.0, Step::Shot("jog")),
            (6.1, Step::Hold(forward(true))),
            (8.0, Step::Shot("sprint")),
            (8.1, Step::Jump),
            (8.35, Step::Shot("jump_rise")),
            (8.75, Step::Shot("jump_fall")),
            (9.2, Step::Shot("jump_land")),
            (9.3, Step::Hold(Controls::default())),
            (10.5, Step::Shot("stopped")),
            (10.6, Step::Quit),
        ],
        "feet" => vec![
            (0.5, Step::Zoom(2.4, -0.7)),
            (1.0, Step::Teleport(Vec3::new(-2.0, 2.0, -13.4))),
            (1.1, Step::Look(180.0, 10.0)),
            (1.2, Step::Hold(toward(Vec2::Y * 0.3, false))),
            (1.62, Step::Hold(Controls::default())),
            (1.7, Step::Look(-90.0, 10.0)),
            (3.0, Step::Shot("edge")),
            (3.1, Step::Hold(toward(Vec2::new(0.3, 0.0), false))),
            (3.5, Step::Shot("down_1")),
            (3.8, Step::Shot("down_2")),
            (4.1, Step::Shot("down_3")),
            (4.4, Step::Shot("down_4")),
            (4.5, Step::Hold(Controls::default())),
            (5.8, Step::Shot("mid_stand")),
            (5.9, Step::Hold(toward(Vec2::new(-0.3, 0.0), false))),
            (6.3, Step::Shot("up_1")),
            (6.6, Step::Shot("up_2")),
            (6.9, Step::Shot("up_3")),
            (7.0, Step::Hold(Controls::default())),
            (8.3, Step::Shot("up_stand")),
            (8.4, Step::Teleport(Vec3::new(0.5, 1.0, 10.0))),
            (8.5, Step::Look(-90.0, 10.0)),
            (8.6, Step::Hold(toward(Vec2::Y * 0.3, false))),
            (8.85, Step::Hold(Controls::default())),
            (9.0, Step::Look(0.0, 10.0)),
            (10.3, Step::Shot("ledge_facing")),
            (10.4, Step::Teleport(Vec3::new(0.95, 1.0, 9.6))),
            (10.5, Step::Look(180.0, 10.0)),
            (10.6, Step::Hold(toward(Vec2::Y * 0.3, false))),
            (10.8, Step::Hold(Controls::default())),
            (10.9, Step::Look(-90.0, 15.0)),
            (12.2, Step::Shot("ledge_along")),
            (12.3, Step::Teleport(Vec3::new(24.0, 1.3, -8.0))),
            (12.4, Step::Look(0.0, 10.0)),
            (12.5, Step::Hold(toward(Vec2::Y * 0.3, false))),
            (12.8, Step::Hold(Controls::default())),
            (12.9, Step::Look(-90.0, 10.0)),
            (14.2, Step::Shot("ramp")),
            (14.3, Step::Quit),
        ],
        "drop" => vec![
            (2.0, Step::Teleport(Vec3::new(-30.0, 11.1, -50.0))),
            (2.1, Step::Look(-90.0, 15.0)),
            (3.0, Step::Hold(forward(false))),
            (7.0, Step::Quit),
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
    mut cameras: Query<(&mut OrbitCamera, Option<&mut Surroundings>)>,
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
                for (mut camera, _) in &mut cameras {
                    camera.pivot = point + Vec3::Y * camera.profile.pivot_height;
                }
            }
            Step::Look(yaw, pitch) => {
                for (mut camera, _) in &mut cameras {
                    camera.yaw = yaw.to_radians();
                    camera.pitch = pitch.to_radians();
                }
            }
            Step::Jump => probe.jump = true,
            Step::Zoom(distance, pivot_height) => {
                for (_, surroundings) in &mut cameras {
                    let Some(mut surroundings) = surroundings else {
                        continue;
                    };
                    let surroundings = &mut *surroundings;
                    for profile in [&mut surroundings.outdoor, &mut surroundings.indoor] {
                        profile.distance = distance;
                        profile.pivot_height = pivot_height;
                    }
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
    if probe.jump {
        controls.jump.just_pressed = true;
        controls.jump.held = true;
        probe.jump = false;
    }
}

/// Logs every takeoff.
fn log_jump(jumped: On<Jumped>, probe: Res<Probe>, bodies: Query<&Position>) {
    let at = bodies
        .get(jumped.entity)
        .map(|position| position.0)
        .unwrap_or_default();
    info!("probe t={:.2} jumped at {at:.2}", probe.elapsed);
}

/// Logs every landing and how hard it was.
fn log_landing(landed: On<Landed>, probe: Res<Probe>) {
    info!(
        "probe t={:.2} landed at {:.2} m/s",
        probe.elapsed, landed.fall_speed
    );
}

/// Logs every camera shake and its trauma.
fn log_shake(shake: On<ShakeCamera>, probe: Res<Probe>) {
    info!(
        "probe t={:.2} shake trauma={:.2}",
        probe.elapsed, shake.trauma
    );
}

/// Logs the player's position, speed and ground contact, and the camera's distance and
/// enclosure, a few times a second.
fn log_player(
    time: Res<Time<Real>>,
    mut probe: ResMut<Probe>,
    players: Query<
        (
            &Position,
            &LinearVelocity,
            &Grounded,
            &Momentum,
            &PlayerState,
        ),
        With<Player>,
    >,
    cameras: Query<(&OrbitCamera, &Surroundings)>,
) {
    probe.since_log += time.delta_secs();
    if probe.since_log < LOG_EVERY {
        return;
    }
    probe.since_log = 0.0;
    for (position, velocity, grounded, momentum, state) in &players {
        info!(
            "probe t={:.2} pos={:.2} speed={:.2} vy={:.2} grounded={} state={state:?}",
            probe.elapsed, position.0, momentum.speed, velocity.y, grounded.on_ground
        );
    }
    for (camera, surroundings) in &cameras {
        info!(
            "probe t={:.2} camera distance={:.2} enclosure={:.2}",
            probe.elapsed, camera.distance, surroundings.enclosure
        );
    }
}
