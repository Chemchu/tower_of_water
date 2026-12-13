//! The bridge between the character controller and the animation rig: ground contact.

use bevy::prelude::*;
use character_anim::prelude::*;
use character_controller::prelude::*;

/// Bridges the controller and animation: ground contact for the rig.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        sync_ground_contact.after(CharacterControllerSystems),
    );
}

/// Copies the controller's ground contact to the rig.
fn sync_ground_contact(mut bodies: Query<(&Grounded, &mut GroundContact)>) {
    for (grounded, mut contact) in &mut bodies {
        contact.grounded = grounded.on_ground;
    }
}
