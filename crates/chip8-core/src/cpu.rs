//! CHIP-8 central processing unit.
//!
//! TODO: Implement the fetch/decode/execute cycle over the opcode type.

/// Placeholder for the CHIP-8 CPU.
///
/// TODO: Implement the fetch/decode/execute cycle. The program counter and
/// index register live in [`crate::registers::Registers`].
#[derive(Default)]
pub struct Cpu {}

impl Cpu {
    pub fn new() -> Self {
        Self {}
    }
}
