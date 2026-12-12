//! Rebindable bindings of the game's controls: keyboard, mouse and gamepad per [`Control`],
//! plus the movement keys and sticks. The gamepad defaults follow a BotW layout.

use bevy::ecs::schedule::common_conditions::resource_changed;
use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use super::actions::{Control, GameControls, LookMouse, LookStick, Move};

/// Rebinds the input actions whenever [`ControlBindings`] changes.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (rebind_buttons, rebind_axes).run_if(resource_changed::<ControlBindings>),
    );
}

/// A button's keyboard or mouse input and its gamepad input; either may be `Binding::None`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonBinding {
    /// Keyboard key or mouse button.
    pub keyboard: Binding,
    /// Gamepad button.
    pub gamepad: Binding,
}

impl ButtonBinding {
    /// A button bound on both devices.
    pub fn new(keyboard: impl Into<Binding>, gamepad: impl Into<Binding>) -> Self {
        Self {
            keyboard: keyboard.into(),
            gamepad: gamepad.into(),
        }
    }

    /// A button bound on the keyboard or mouse only.
    pub fn keyboard(keyboard: impl Into<Binding>) -> Self {
        Self::new(keyboard, Binding::None)
    }

    /// The inputs actually bound.
    fn bound(self) -> impl Iterator<Item = Binding> {
        [self.keyboard, self.gamepad]
            .into_iter()
            .filter(|binding| *binding != Binding::None)
    }
}

/// The four movement keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MovementKeys {
    /// Moves away from the camera.
    pub up: KeyCode,
    /// Moves toward the camera.
    pub down: KeyCode,
    /// Moves left.
    pub left: KeyCode,
    /// Moves right.
    pub right: KeyCode,
}

/// A gamepad stick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stick {
    /// The left stick.
    Left,
    /// The right stick.
    Right,
}

impl Stick {
    /// The stick's horizontal and vertical axes.
    fn axes(self) -> (GamepadAxis, GamepadAxis) {
        match self {
            Stick::Left => (GamepadAxis::LeftStickX, GamepadAxis::LeftStickY),
            Stick::Right => (GamepadAxis::RightStickX, GamepadAxis::RightStickY),
        }
    }
}

/// Every binding of the game; change it to rebind.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct ControlBindings {
    /// Movement keys.
    pub movement: MovementKeys,
    /// Stick that moves.
    pub move_stick: Stick,
    /// Stick that turns the camera.
    pub look_stick: Stick,
    /// Jump.
    pub jump: ButtonBinding,
    /// Sprint while held.
    pub sprint: ButtonBinding,
    /// Toggle walking.
    pub walk: ButtonBinding,
    /// Swing the camera behind the player.
    pub recenter: ButtonBinding,
}

impl Default for ControlBindings {
    fn default() -> Self {
        Self {
            movement: MovementKeys {
                up: KeyCode::KeyW,
                down: KeyCode::KeyS,
                left: KeyCode::KeyA,
                right: KeyCode::KeyD,
            },
            move_stick: Stick::Left,
            look_stick: Stick::Right,
            jump: ButtonBinding::new(KeyCode::Space, GamepadButton::North),
            sprint: ButtonBinding::new(KeyCode::ShiftLeft, GamepadButton::South),
            walk: ButtonBinding::keyboard(KeyCode::ControlLeft),
            recenter: ButtonBinding::new(MouseButton::Middle, GamepadButton::LeftTrigger2),
        }
    }
}

impl ControlBindings {
    /// The binding of a button control.
    pub fn get(&self, control: Control) -> ButtonBinding {
        match control {
            Control::Jump => self.jump,
            Control::Sprint => self.sprint,
            Control::Walk => self.walk,
            Control::Recenter => self.recenter,
        }
    }
}

/// Replaces every button action's bindings with those in [`ControlBindings`].
fn rebind_buttons(
    mut commands: Commands,
    bindings: Res<ControlBindings>,
    actions: Query<(Entity, &Control), With<ActionOf<GameControls>>>,
) {
    for (action, control) in &actions {
        commands.entity(action).despawn_related::<Bindings>();
        for input in bindings.get(*control).bound() {
            commands.spawn((input, BindingOf(action)));
        }
    }
}

/// Replaces the movement and look bindings with those in [`ControlBindings`].
fn rebind_axes(
    mut commands: Commands,
    bindings: Res<ControlBindings>,
    movement: Single<Entity, With<Action<Move>>>,
    mouse: Single<Entity, With<Action<LookMouse>>>,
    stick: Single<Entity, With<Action<LookStick>>>,
) {
    let keys = bindings.movement;
    let (move_x, move_y) = bindings.move_stick.axes();
    let (look_x, look_y) = bindings.look_stick.axes();
    commands
        .entity(*movement)
        .despawn_related::<Bindings>()
        .apply_scene(bsn! {
            Bindings [
                {preset::cardinal::new(keys.up, keys.right, keys.down, keys.left)}
                --
                {preset::axial::new(move_x, move_y)}
            ]
        });
    commands
        .entity(*stick)
        .despawn_related::<Bindings>()
        .apply_scene(bsn! {
            Bindings [
                {preset::axial::new(look_x, look_y)}
            ]
        });
    commands
        .entity(*mouse)
        .despawn_related::<Bindings>()
        .with_related::<BindingOf>(Binding::mouse_motion());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::controls::actions::BUTTONS;

    #[test]
    fn unbound_inputs_are_skipped() {
        let binding = ButtonBinding::keyboard(KeyCode::KeyQ);

        let bound: Vec<Binding> = binding.bound().collect();

        assert_eq!(bound, vec![Binding::from(KeyCode::KeyQ)]);
    }

    #[test]
    fn default_bindings_never_share_an_input() {
        let bindings = ControlBindings::default();

        let inputs: Vec<Binding> = BUTTONS
            .into_iter()
            .flat_map(|control| bindings.get(control).bound())
            .collect();

        let duplicate = inputs
            .iter()
            .enumerate()
            .find(|(index, input)| inputs[index + 1..].contains(input));
        assert_eq!(duplicate, None);
    }
}
