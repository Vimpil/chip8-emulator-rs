//! Top-level CHIP-8 virtual machine.
//!
//! Owns the CPU, memory, display, input, and timers, and drives the
//! fetch/decode/execute cycle. A driver pumps key presses and timer ticks into
//! the machine and reads display state out; see `docs/architecture.md` §1 and
//! §3.5.

use crate::{
    cpu::Cpu, display::Display, error::Chip8Error, input::Input, memory::Memory, timers::Timers,
};

/// CHIP-8 virtual machine.
///
/// The composition root: wires the individual components together and exposes
/// the [`step`](Self::step)/[`tick`](Self::tick) API plus state accessors for
/// debuggers.
pub struct Vm {
    cpu: Cpu,
    memory: Memory,
    display: Display,
    input: Input,
    timers: Timers,
}

impl Vm {
    /// Creates a fresh machine: registers zeroed with `PC` at the ROM start,
    /// empty stack, zeroed timers, and a cleared display and keypad.
    pub fn new() -> Self {
        Self {
            cpu: Cpu::new(),
            memory: Memory::new(),
            display: Display::new(),
            input: Input::new(),
            timers: Timers::new(),
        }
    }

    /// Loads a program into memory at `0x0200`.
    pub fn load_rom(&mut self, program: &[u8]) -> Result<(), Chip8Error> {
        self.memory.load_rom(program)
    }

    /// Fetches, decodes, and executes a single instruction.
    pub fn step(&mut self) -> Result<(), Chip8Error> {
        self.cpu.step(
            &mut self.memory,
            &mut self.timers,
            &mut self.display,
            &mut self.input,
        )
    }

    /// Advances the delay and sound timers by one 60 Hz frame.
    pub fn tick(&mut self) {
        self.timers.tick();
    }

    /// Presses a hex key (`0x0`..=`0xF`) on the keypad.
    pub fn press_key(&mut self, key: u8) {
        self.input.press(key);
    }

    /// Releases a hex key (`0x0`..=`0xF`) on the keypad.
    pub fn release_key(&mut self, key: u8) {
        self.input.release(key);
    }

    /// Returns `true` if the given key is currently pressed.
    pub fn key_down(&self, key: u8) -> bool {
        self.input.is_pressed(key)
    }

    /// Returns `true` if the machine is paused waiting for a key press (`FX0A`).
    pub fn waiting_for_key(&self) -> bool {
        self.cpu.waiting_for_key()
    }

    /// Returns the CPU (register file and call stack) for observability.
    pub fn cpu(&self) -> &Cpu {
        &self.cpu
    }

    /// Returns the memory for observability.
    pub fn memory(&self) -> &Memory {
        &self.memory
    }

    /// Returns the memory for mutation (e.g. test seeding or a debugger).
    pub fn memory_mut(&mut self) -> &mut Memory {
        &mut self.memory
    }

    /// Returns the display framebuffer for rendering.
    pub fn display(&self) -> &Display {
        &self.display
    }

    /// Returns the keypad state for observability.
    pub fn input(&self) -> &Input {
        &self.input
    }

    /// Returns the timers for observability.
    pub fn timers(&self) -> &Timers {
        &self.timers
    }
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}
