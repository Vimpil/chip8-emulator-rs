//! CHIP-8 hex keypad.
//!
//! Implements the 16-key input matrix (`0x0`..=`0xF`) used by the key-skip
//! instructions (`EX9E`, `EXA1`) and the key-wait instruction (`FX0A`). See
//! `docs/architecture.md` §5.

/// Number of keys on the CHIP-8 keypad.
pub const NUM_KEYS: usize = 16;

/// The CHIP-8 hex keypad.
///
/// Each key has a boolean "down" state. A key remains down until it is
/// explicitly released; the core does not debounce. `EX9E`/`EXA1` read the
/// current state synchronously, while `FX0A` is wired up as a non-blocking
/// wait resolved by the caller.
#[derive(Default)]
pub struct Input {
    keys: [bool; NUM_KEYS],
}

impl Input {
    /// Creates a keypad with all keys released.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks a key as pressed. The key is masked to a valid index.
    pub fn press(&mut self, key: u8) {
        self.keys[(key & 0x0F) as usize] = true;
    }

    /// Marks a key as released. The key is masked to a valid index.
    pub fn release(&mut self, key: u8) {
        self.keys[(key & 0x0F) as usize] = false;
    }

    /// Returns `true` if the given key is currently pressed.
    pub fn is_pressed(&self, key: u8) -> bool {
        self.keys[(key & 0x0F) as usize]
    }

    /// Returns the lowest currently-pressed key, or `None` if none are down.
    pub fn any_pressed(&self) -> Option<u8> {
        self.keys
            .iter()
            .position(|&down| down)
            .map(|index| index as u8)
    }
}

impl std::fmt::Debug for Input {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let pressed: Vec<u8> = self
            .keys
            .iter()
            .enumerate()
            .filter(|(_, &down)| down)
            .map(|(index, _)| index as u8)
            .collect();
        f.debug_struct("Input").field("pressed", &pressed).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_input_has_no_keys_pressed() {
        let input = Input::new();
        for key in 0..NUM_KEYS as u8 {
            assert!(!input.is_pressed(key));
        }
        assert_eq!(input.any_pressed(), None);
    }

    #[test]
    fn press_and_release_round_trip() {
        let mut input = Input::new();
        input.press(0x7);
        assert!(input.is_pressed(0x7));
        assert_eq!(input.any_pressed(), Some(0x7));

        input.release(0x7);
        assert!(!input.is_pressed(0x7));
        assert_eq!(input.any_pressed(), None);
    }

    #[test]
    fn all_keys_can_be_pressed_independently() {
        let mut input = Input::new();
        for key in 0..NUM_KEYS as u8 {
            input.press(key);
            for other in 0..NUM_KEYS as u8 {
                assert_eq!(input.is_pressed(other), other == key);
            }
            input.release(key);
        }
    }

    #[test]
    fn multiple_pressed_keys_reports_lowest() {
        let mut input = Input::new();
        input.press(0x3);
        input.press(0xA);
        input.press(0x1);
        assert_eq!(input.any_pressed(), Some(0x1));
    }

    #[test]
    fn release_only_clears_the_target_key() {
        let mut input = Input::new();
        input.press(0x2);
        input.press(0x5);
        input.release(0x2);
        assert!(!input.is_pressed(0x2));
        assert!(input.is_pressed(0x5));
    }

    #[test]
    fn key_index_is_masked_to_a_nibble() {
        let mut input = Input::new();
        input.press(0x1F);
        assert!(input.is_pressed(0xF));
        input.release(0x1F);
        assert!(!input.is_pressed(0xF));
    }
}
