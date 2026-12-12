//! The bridge between the character controller and the animation rig.

use bevy::prelude::*;
use character_anim::prelude::*;
use character_controller::prelude::*;

/// Bridges the controller and animation: ground contact for the rig and movement locks from actions.
pub(super) fn plugin(app: &mut App) {
    app.add_observer(forward_movement_lock).add_systems(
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

/// Applies a movement lock asked for by the rig (a hard landing).
fn forward_movement_lock(request: On<MovementLockRequest>, mut locks: Query<&mut MovementLock>) {
    if let Ok(mut lock) = locks.get_mut(request.entity) {
        lock.lock_for(request.seconds);
    }
}
