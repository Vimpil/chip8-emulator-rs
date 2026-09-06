//! A CHIP-8 emulator core.
//!
//! This crate implements the CHIP-8 virtual machine. It is deliberately
//! platform-independent: it has no graphics, audio, or CLI dependencies, so it
//! can be embedded in a CLI, a GUI frontend, or a debugger.
//!
//! # Status
//!
//! `memory`, `registers`, `stack`, `opcode` (typed representation + decoder),
//! `timers`, `cpu` (fetch/decode/execute cycle), `display`, and `input` are all
//! implemented and tested.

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

pub use cpu::Cpu;
pub use error::Chip8Error;
pub use opcode::{Opcode, OpcodeKind};
pub use timers::Timers;
pub use vm::Vm;
