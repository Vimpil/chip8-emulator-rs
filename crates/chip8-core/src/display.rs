//! CHIP-8 display.
//!
//! TODO: Implement the 64x32 monochrome framebuffer and sprite drawing with
//! XOR semantics and collision detection.

/// Placeholder for the CHIP-8 framebuffer.
///
/// TODO: Store one bit per pixel for a 64x32 display.
#[derive(Default)]
pub struct Display {}

impl Display {
    pub fn new() -> Self {
        Self {}
    }
}
