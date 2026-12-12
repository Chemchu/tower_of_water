//! Every player input on `bevy_enhanced_input`. Each frame the actions are read into the
//! [`Controls`] snapshot (empty while paused), which player and camera systems read.

mod actions;
mod bindings;

use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use super::pause::Pause;
use actions::{Control, GameControls, LookMouse, LookStick, Move};
#[cfg(test)]
use bindings::ButtonBinding;
pub use bindings::ControlBindings;

/// Every player input, read into [`Controls`] each frame and rebindable through
/// [`ControlBindings`].
pub struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.add_input_context::<GameControls>()
            .init_resource::<Controls>()
            .init_resource::<ControlBindings>()
            .add_systems(
                PreUpdate,
                read_controls
                    .in_set(ControlsSystems)
                    .after(EnhancedInputSystems::Apply),
            )
            .add_plugins((actions::plugin, bindings::plugin));
    }
}

/// The `PreUpdate` set that fills [`Controls`]; read it after this.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ControlsSystems;

/// This frame's player input.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Controls {
    /// Wanted movement, `+y` away from the camera and `+x` to its right, up to length 1.
    pub movement: Vec2,
    /// Mouse motion this frame in pixels, `+x` right and `+y` down.
    pub look_mouse: Vec2,
    /// Look stick deflection, `+x` right and `+y` up, up to length 1.
    pub look_stick: Vec2,
    /// The jump button.
    pub jump: Hold,
    /// Whether sprint is held.
    pub sprint: bool,
    /// Whether the walk toggle was just pressed.
    pub walk_toggled: bool,
    /// Whether recentring the camera was just asked for.
    pub recenter: bool,
}

/// A button's state this frame.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Hold {
    /// Pressed this frame.
    pub just_pressed: bool,
    /// Down this frame.
    pub held: bool,
}

impl Hold {
    /// The state of a button action.
    fn from_action(state: TriggerState, events: ActionEvents) -> Self {
        Self {
            just_pressed: events.contains(ActionEvents::START),
            held: state == TriggerState::Fired,
        }
    }
}

/// Writes one button's state into the snapshot.
fn apply_control(controls: &mut Controls, control: Control, button: Hold) {
    match control {
        Control::Jump => controls.jump = button,
        Control::Sprint => controls.sprint = button.held,
        Control::Walk => controls.walk_toggled = button.just_pressed,
        Control::Recenter => controls.recenter = button.just_pressed,
    }
}

/// The value of a single `Vec2` action, or zero when it is missing.
fn axis<A: InputAction<Output = Vec2>>(action: &Query<&Action<A>>) -> Vec2 {
    action.single().map_or(Vec2::ZERO, |action| **action)
}

/// Reads every game action into [`Controls`] after input updates; empty while paused.
fn read_controls(
    buttons: Query<(&Control, &TriggerState, &ActionEvents), With<ActionOf<GameControls>>>,
    movement: Query<&Action<Move>>,
    mouse: Query<&Action<LookMouse>>,
    stick: Query<&Action<LookStick>>,
    pause: Res<State<Pause>>,
    mut controls: ResMut<Controls>,
) {
    let mut next = Controls::default();
    if *pause.get() == Pause::Running {
        next.movement = axis(&movement).clamp_length_max(1.0);
        next.look_mouse = axis(&mouse);
        next.look_stick = axis(&stick).clamp_length_max(1.0);
        for (control, state, events) in &buttons {
            apply_control(&mut next, *control, Hold::from_action(*state, *events));
        }
    }
    controls.set_if_neq(next);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::AssetPlugin;
    use bevy::scene::ScenePlugin;
    use bevy::state::app::StatesPlugin;

    fn controls_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            ScenePlugin,
            StatesPlugin,
            bevy::input::InputPlugin,
            EnhancedInputPlugin,
            ControlsPlugin,
        ))
        .init_state::<Pause>()
        .finish();
        app.update();
        app.update();
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
    }

    #[test]
    fn the_up_key_moves_away_from_the_camera() {
        let mut app = controls_app();

        press(&mut app, KeyCode::KeyW);

        let movement = app.world().resource::<Controls>().movement;
        assert!(movement.distance(Vec2::Y) < 1e-5, "{movement}");
    }

    #[test]
    fn diagonal_keys_are_no_faster_than_one_key() {
        let mut app = controls_app();

        press(&mut app, KeyCode::KeyW);
        press(&mut app, KeyCode::KeyD);

        let movement = app.world().resource::<Controls>().movement;
        assert!((movement.length() - 1.0).abs() < 1e-5, "{movement}");
    }

    #[test]
    fn pressing_jump_reads_as_just_pressed_and_held() {
        let mut app = controls_app();

        press(&mut app, KeyCode::Space);

        let jump = app.world().resource::<Controls>().jump;
        assert_eq!(
            jump,
            Hold {
                just_pressed: true,
                held: true
            }
        );
    }

    #[test]
    fn rebinding_moves_the_control_to_the_new_key() {
        let mut app = controls_app();
        app.world_mut().resource_mut::<ControlBindings>().jump =
            ButtonBinding::keyboard(KeyCode::KeyJ);
        app.update();

        press(&mut app, KeyCode::Space);
        let old_key = app.world().resource::<Controls>().jump.held;
        press(&mut app, KeyCode::KeyJ);
        let new_key = app.world().resource::<Controls>().jump.held;

        assert!(!old_key);
        assert!(new_key);
    }

    #[test]
    fn nothing_reads_while_paused() {
        let mut app = controls_app();
        app.world_mut()
            .resource_mut::<NextState<Pause>>()
            .set(Pause::Paused);
        app.update();

        press(&mut app, KeyCode::Space);

        assert_eq!(*app.world().resource::<Controls>(), Controls::default());
    }
}
