//! Error types for the CHIP-8 core.

/// Errors surfaced by the emulator core.
///
/// These describe emulator failures: malformed instructions, memory bounds
/// violations, and stack misuse.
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
