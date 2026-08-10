//! Top-level CHIP-8 virtual machine.
//!
//! TODO: Own the CPU, memory, display, timers, and input, and drive the
//! fetch/decode/execute cycle.

use crate::{
    cpu::Cpu, display::Display, error::Chip8Error, input::Input, memory::Memory, stack::Stack,
    timers::Timers,
};

/// CHIP-8 virtual machine.
///
/// TODO: Assemble the individual components into a runnable machine.
// Keep the fields for the future `step` implementation; the machine is not
// wired up yet.
#[allow(dead_code)]
pub struct Vm {
    cpu: Cpu,
    memory: Memory,
    display: Display,
    input: Input,
    stack: Stack,
    timers: Timers,
}

impl Vm {
    pub fn new() -> Self {
        Self {
            cpu: Cpu::new(),
            memory: Memory::new(),
            display: Display::new(),
            input: Input::new(),
            stack: Stack::new(),
            timers: Timers::new(),
        }
    }

    pub fn step(&mut self) -> Result<(), Chip8Error> {
        todo!()
    }
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}
