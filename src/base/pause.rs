//! Pausing: virtual time (and with it physics and animation) stops while the game is paused,
//! and the cursor is captured only while it runs.

use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowFocused};

/// Pauses on Esc or focus loss and resumes on a click in the window.
pub struct PausePlugin;

impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Pause>()
            .add_systems(OnEnter(Pause::Paused), (stop_time, release_cursor))
            .add_systems(OnEnter(Pause::Running), (start_time, capture_cursor))
            .add_systems(
                Update,
                (
                    pause_on_escape.run_if(in_state(Pause::Running)),
                    pause_on_focus_loss.run_if(in_state(Pause::Running)),
                    resume_on_click.run_if(in_state(Pause::Paused)),
                ),
            );
    }
}

/// Whether the game runs or is paused.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Pause {
    /// Playing, with the cursor captured.
    #[default]
    Running,
    /// Time stopped, with the cursor free.
    Paused,
}

/// Stops virtual time, which halts physics, animation and movement.
fn stop_time(mut time: ResMut<Time<Virtual>>) {
    time.pause();
}

/// Restarts virtual time.
fn start_time(mut time: ResMut<Time<Virtual>>) {
    time.unpause();
}

/// Hides and locks the cursor so the mouse turns the camera.
fn capture_cursor(mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>) {
    cursor.visible = false;
    cursor.grab_mode = CursorGrabMode::Locked;
}

/// Shows and frees the cursor.
fn release_cursor(mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>) {
    cursor.visible = true;
    cursor.grab_mode = CursorGrabMode::None;
}

/// Pauses when Esc is pressed.
fn pause_on_escape(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<Pause>>) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(Pause::Paused);
    }
}

/// Pauses when the window loses focus.
fn pause_on_focus_loss(
    mut focus: MessageReader<WindowFocused>,
    mut next: ResMut<NextState<Pause>>,
) {
    if focus.read().any(|event| !event.focused) {
        next.set(Pause::Paused);
    }
}

/// Resumes when the window is clicked.
fn resume_on_click(mouse: Res<ButtonInput<MouseButton>>, mut next: ResMut<NextState<Pause>>) {
    if mouse.just_pressed(MouseButton::Left) {
        next.set(Pause::Running);
    }
}
