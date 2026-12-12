use bevy::prelude::*;

/// How long a clip locks the character's movement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LockMovement {
    /// For the clip's length.
    ForClip,
    /// For this many seconds.
    For(f32),
}

impl LockMovement {
    pub(crate) fn seconds(self, clip_duration: f32) -> f32 {
        match self {
            LockMovement::ForClip => clip_duration,
            LockMovement::For(seconds) => seconds,
        }
    }
}

/// The rig asks the game to lock `entity`'s movement (a hard landing).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct MovementLockRequest {
    /// The character.
    pub entity: Entity,
    /// Seconds to lock.
    pub seconds: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn for_clip_uses_the_clip_length() {
        assert_eq!(LockMovement::ForClip.seconds(0.8), 0.8);
    }

    #[test]
    fn for_seconds_ignores_the_clip_length() {
        assert_eq!(LockMovement::For(0.3).seconds(0.8), 0.3);
    }
}
