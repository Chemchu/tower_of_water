//! The gait chooser: how far the stick is pushed, the walk toggle and the sprint button pick
//! walking, jogging or sprinting, and the gait sets the player's top speed.

use bevy::prelude::*;
use character_controller::prelude::*;

use crate::base::controls::Controls;
use crate::base::roles::Player;

const WALK_TILT: f32 = 0.6;
const WALK_SPEED: f32 = 1.4;
const JOG_SPEED: f32 = 4.5;
const SPRINT_SPEED: f32 = 7.0;

/// Picks the player's gait before the controller runs.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, choose_gait.before(CharacterControllerSystems));
}

/// How the player moves on foot.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Gait {
    /// A slow, careful walk.
    Walk,
    /// The everyday pace.
    #[default]
    Jog,
    /// A flat-out run.
    Sprint,
}

impl Gait {
    /// The speed of each gait, slowest first, for the animation's speed bands.
    pub const BAND_SPEEDS: [f32; 3] = [WALK_SPEED, JOG_SPEED, SPRINT_SPEED];

    /// The gait for a stick pushed `tilt` of the way, the walk toggle and the sprint button;
    /// sprinting wins over walking.
    pub fn choose(tilt: f32, walking: bool, sprinting: bool) -> Self {
        if sprinting {
            Gait::Sprint
        } else if walking || tilt < WALK_TILT {
            Gait::Walk
        } else {
            Gait::Jog
        }
    }

    /// Top speed in this gait, in metres per second.
    pub fn speed(self) -> f32 {
        match self {
            Gait::Walk => WALK_SPEED,
            Gait::Jog => JOG_SPEED,
            Gait::Sprint => SPRINT_SPEED,
        }
    }
}

/// Whether the keyboard walk toggle is on.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WalkToggle(pub bool);

/// Flips the walk toggle on its button, picks the gait and sets the top speed.
fn choose_gait(
    controls: Res<Controls>,
    mut players: Query<(&mut Gait, &mut WalkToggle, &mut CharacterMovement), With<Player>>,
) {
    for (mut gait, mut toggle, mut movement) in &mut players {
        if controls.walk_toggled {
            toggle.0 = !toggle.0;
        }
        let tilt = controls.movement.length();
        gait.set_if_neq(Gait::choose(tilt, toggle.0, controls.sprint));
        movement.speed = gait.speed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_push_jogs_and_a_light_one_walks() {
        assert_eq!(Gait::choose(1.0, false, false), Gait::Jog);
        assert_eq!(Gait::choose(0.4, false, false), Gait::Walk);
    }

    #[test]
    fn the_walk_toggle_walks_at_full_push() {
        assert_eq!(Gait::choose(1.0, true, false), Gait::Walk);
    }

    #[test]
    fn sprinting_wins_over_walking() {
        assert_eq!(Gait::choose(0.3, true, true), Gait::Sprint);
    }

    #[test]
    fn each_gait_is_faster_than_the_last() {
        assert!(Gait::Walk.speed() < Gait::Jog.speed());
        assert!(Gait::Jog.speed() < Gait::Sprint.speed());
    }
}
