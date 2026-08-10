//! A CHIP-8 emulator core.
//!
//! This crate implements the CHIP-8 virtual machine. It is deliberately
//! platform-independent: it has no graphics, audio, or CLI dependencies, so it
//! can be embedded in a CLI, a GUI frontend, or a debugger.
//!
//! # Status
//!
//! `memory`, `registers`, `stack`, and `opcode` (typed representation +
//! decoder) are implemented and tested. The remaining components (`cpu`,
//! `timers`, `display`, `input`) are still placeholders and will be filled in
//! test-first.

pub mod cpu;
pub mod display;
pub mod error;
pub mod input;
pub mod memory;
pub mod opcode;
pub mod registers;
pub mod stack;
pub mod timers;
pub mod vm;

pub use error::Chip8Error;
pub use opcode::{Opcode, OpcodeKind};
pub use vm::Vm;
