//! CHIP-8 hex keypad.
//!
//! TODO: Implement the 16-key input matrix (0x0..=0xF) and the key-wait
//! behavior used by `LD Vx, K`.

/// Placeholder for the CHIP-8 keypad.
///
/// TODO: Track pressed state for all 16 hex keys.
#[derive(Default)]
pub struct Input {}

impl Input {
    pub fn new() -> Self {
        Self {}
    }
}
