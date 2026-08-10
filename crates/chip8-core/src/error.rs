//! Error types for the CHIP-8 core.
//!
//! TODO: Define the error variants needed once emulator behavior is
//! implemented (e.g. invalid opcode, memory bounds, stack underflow/overflow).

/// Placeholder for the core error type.
///
/// TODO: Expand into a meaningful error type describing emulator failures.
#[derive(Debug, PartialEq, Eq)]
pub enum Chip8Error {
    /// Attempted to execute an unsupported or malformed opcode.
    InvalidOpcode(u16),

    /// Program cannot fit into available memory.
    RomTooLarge,

    /// Memory access outside the CHIP-8 address space.
    MemoryOutOfBounds(u16),

    /// Stack exceeded its maximum capacity.
    StackOverflow,

    /// Tried to return from an empty stack.
    StackUnderflow,
}
