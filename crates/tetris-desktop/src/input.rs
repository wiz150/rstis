//! Keyboard keys mapped to core actions. The core owns every game rule; this
//! module only translates a logical key press/release into an `Action`.

use tetris_core::Action;

/// Logical keys the game uses; the desktop maps OS keys onto this enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Left,
    Right,
    RotateCW,
    RotateCCW,
    SoftDrop,
    HardDrop,
    Hold,
    Pause,
    Restart,
}

/// Maps a key to an action, or `None` for an unrelated key.
///
/// Left/right/soft drop are stateful: their release clears the hold so core
/// stops auto-repeating. Other actions fire once, on press only (releasing must
/// not trigger them again). Core handles DAS/ARR while a key is held.
pub fn action_for_key(key: Key, pressed: bool) -> Option<Action> {
    let action = match key {
        Key::Left => Action::Left,
        Key::Right => Action::Right,
        Key::RotateCW => Action::RotateCW,
        Key::RotateCCW => Action::RotateCCW,
        Key::SoftDrop => Action::SoftDrop,
        Key::HardDrop => Action::HardDrop,
        Key::Hold => Action::Hold,
        Key::Pause => Action::TogglePause,
        Key::Restart => Action::Restart,
    };

    Some(match action {
        Action::Left => {
            if pressed {
                Action::Left
            } else {
                Action::LeftRelease
            }
        }
        Action::Right => {
            if pressed {
                Action::Right
            } else {
                Action::RightRelease
            }
        }
        Action::SoftDrop => {
            if pressed {
                Action::SoftDrop
            } else {
                Action::SoftDropRelease
            }
        }
        _ => {
            if pressed {
                action
            } else {
                return None;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_mvp_keys() {
        assert_eq!(action_for_key(Key::Left, true), Some(Action::Left));
        assert_eq!(action_for_key(Key::Right, true), Some(Action::Right));
        assert_eq!(action_for_key(Key::RotateCW, true), Some(Action::RotateCW));
        assert_eq!(
            action_for_key(Key::RotateCCW, true),
            Some(Action::RotateCCW)
        );
        assert_eq!(action_for_key(Key::SoftDrop, true), Some(Action::SoftDrop));
        assert_eq!(action_for_key(Key::HardDrop, true), Some(Action::HardDrop));
        assert_eq!(action_for_key(Key::Hold, true), Some(Action::Hold));
        assert_eq!(action_for_key(Key::Pause, true), Some(Action::TogglePause));
        assert_eq!(action_for_key(Key::Restart, true), Some(Action::Restart));
    }

    #[test]
    fn releases_clear_hold_only_for_stateful_keys() {
        assert_eq!(action_for_key(Key::Left, false), Some(Action::LeftRelease));
        assert_eq!(
            action_for_key(Key::Right, false),
            Some(Action::RightRelease)
        );
        assert_eq!(
            action_for_key(Key::SoftDrop, false),
            Some(Action::SoftDropRelease)
        );
        assert_eq!(action_for_key(Key::Pause, false), None);
        assert_eq!(action_for_key(Key::HardDrop, false), None);
        assert_eq!(action_for_key(Key::Hold, false), None);
    }

    #[test]
    fn pause_fires_once_per_press() {
        assert_eq!(action_for_key(Key::Pause, true), Some(Action::TogglePause));
        assert_eq!(action_for_key(Key::Pause, false), None);
    }
}
