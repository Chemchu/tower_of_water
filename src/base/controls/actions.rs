//! The game's input actions on `bevy_enhanced_input`: one action per [`Control`] button and
//! the movement and look axes, spawned under the [`GameControls`] context.

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

const STICK_DEAD_ZONE: f32 = 0.15;

/// Spawns the game's input actions.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn_controls);
}

/// The input context every game action belongs to.
#[derive(Component, Debug, Default, Clone)]
pub struct GameControls;

/// Which button an action entity stands for.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// Jump.
    Jump,
    /// Run while held.
    Sprint,
    /// Toggle walking on the keyboard.
    Walk,
    /// Swing the camera behind the player.
    Recenter,
}

/// Every button control, for tests.
#[cfg(test)]
pub const BUTTONS: [Control; 4] = [
    Control::Jump,
    Control::Sprint,
    Control::Walk,
    Control::Recenter,
];

/// Movement from keys or a stick.
#[derive(InputAction)]
#[action_output(Vec2)]
pub struct Move;

/// Camera turning from mouse motion, in pixels.
#[derive(InputAction)]
#[action_output(Vec2)]
pub struct LookMouse;

/// Camera turning from a stick.
#[derive(InputAction)]
#[action_output(Vec2)]
pub struct LookStick;

/// The jump button.
#[derive(InputAction)]
#[action_output(bool)]
pub struct Jump;

/// The sprint button.
#[derive(InputAction)]
#[action_output(bool)]
pub struct Sprint;

/// The walk toggle.
#[derive(InputAction)]
#[action_output(bool)]
pub struct Walk;

/// The camera recenter button.
#[derive(InputAction)]
#[action_output(bool)]
pub struct Recenter;

/// The dead zone around a stick's centre.
fn stick_dead_zone() -> DeadZone {
    DeadZone {
        lower_threshold: STICK_DEAD_ZONE,
        ..default()
    }
}

/// Spawns the [`GameControls`] context with the axes and an action for every button.
fn spawn_controls(mut commands: Commands) {
    let context = commands
        .spawn((Name::new("GameControls"), GameControls))
        .id();
    commands.spawn((
        Action::<Move>::new(),
        ActionOf::<GameControls>::new(context),
        stick_dead_zone(),
    ));
    commands.spawn((
        Action::<LookMouse>::new(),
        ActionOf::<GameControls>::new(context),
    ));
    commands.spawn((
        Action::<LookStick>::new(),
        ActionOf::<GameControls>::new(context),
        stick_dead_zone(),
    ));
    spawn_button::<Jump>(&mut commands, context, Control::Jump);
    spawn_button::<Sprint>(&mut commands, context, Control::Sprint);
    spawn_button::<Walk>(&mut commands, context, Control::Walk);
    spawn_button::<Recenter>(&mut commands, context, Control::Recenter);
}

/// Spawns one button action tagged with its [`Control`].
fn spawn_button<A: InputAction>(commands: &mut Commands, context: Entity, control: Control) {
    commands.spawn((
        Action::<A>::new(),
        ActionOf::<GameControls>::new(context),
        control,
    ));
}
