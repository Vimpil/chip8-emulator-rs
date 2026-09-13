//! CHIP-8 central processing unit.
//!
//! Implements the fetch/decode/execute cycle over the typed [`Opcode`]. The CPU
//! owns the register file (including the program counter) and the call stack;
//! memory and timers are borrowed per step. See `docs/architecture.md` §3 and
//! §8.

use crate::{
    display::Display,
    error::Chip8Error,
    input::Input,
    memory::Memory,
    opcode::{Opcode, OpcodeKind},
    registers::Registers,
    stack::Stack,
    timers::Timers,
};

/// Fixed seed for the deterministic `CXNN` random source.
///
/// The core is dependency-free, so the CPU supplies its own tiny PRNG. It is
/// seeded from this constant at construction so the machine is reproducible.
const RNG_SEED: u32 = 0x2B9E_C11F;

/// Deterministic xorshift32 random source used by `CXNN`.
#[derive(Clone, Copy)]
struct Rng {
    state: u32,
}

impl Rng {
    /// Creates a PRNG with a non-zero state derived from `seed`.
    fn new(seed: u32) -> Self {
        Self { state: seed | 1 }
    }

    /// Returns the next pseudo-random byte.
    fn next_u8(&mut self) -> u8 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        (x >> 24) as u8
    }
}

/// The CHIP-8 CPU.
///
/// Each [`step`](Self::step) fetches the instruction at `PC` as a big-endian
/// word, advances `PC` by two bytes, and executes the decoded instruction
/// against the provided memory, timers, display, and input.
pub struct Cpu {
    registers: Registers,
    stack: Stack,
    rng: Rng,
    waiting: Option<u8>,
}

impl Cpu {
    /// Creates a fresh CPU: zeroed registers with `PC` at the ROM start, an
    /// empty call stack, and a freshly seeded PRNG.
    pub fn new() -> Self {
        Self {
            registers: Registers::new(),
            stack: Stack::new(),
            rng: Rng::new(RNG_SEED),
            waiting: None,
        }
    }

    /// Fetches, decodes, and executes a single instruction.
    ///
    /// Fetch and decode failures leave `PC` unchanged; execution failures leave
    /// it past the failing instruction. Flow-control instructions overwrite
    /// the advanced `PC` with their target.
    ///
    /// While a `FX0A` key-wait is pending, the machine does not fetch a new
    /// instruction: it returns early, resolving the wait and storing the
    /// pressed key only once [`Input::any_pressed`] yields a key.
    pub fn step(
        &mut self,
        memory: &mut Memory,
        timers: &mut Timers,
        display: &mut Display,
        input: &mut Input,
    ) -> Result<(), Chip8Error> {
        if let Some(target) = self.waiting {
            if let Some(key) = input.any_pressed() {
                self.registers.set(target, key);
                self.waiting = None;
            }
            return Ok(());
        }

        let raw = self.fetch(memory)?;
        let opcode = Opcode::decode(raw)?;
        self.registers.set_pc(self.registers.pc().wrapping_add(2));
        self.execute(opcode, memory, timers, display, input)
    }

    /// Fetches the two-byte big-endian instruction word at `PC`.
    fn fetch(&self, memory: &Memory) -> Result<u16, Chip8Error> {
        let bytes = memory.read_bytes(self.registers.pc(), 2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    /// Executes a decoded instruction.
    fn execute(
        &mut self,
        opcode: Opcode,
        memory: &mut Memory,
        timers: &mut Timers,
        display: &mut Display,
        input: &mut Input,
    ) -> Result<(), Chip8Error> {
        match opcode.kind() {
            // System
            OpcodeKind::ClearDisplay => {
                display.clear();
                Ok(())
            }
            OpcodeKind::Sys(_) => Ok(()),
            OpcodeKind::Return => {
                let address = self.stack.pop()?;
                self.registers.set_pc(address);
                Ok(())
            }

            // Jumps / calls
            OpcodeKind::Jump(nnn) => {
                self.registers.set_pc(nnn);
                Ok(())
            }
            OpcodeKind::Call(nnn) => {
                self.stack.push(self.registers.pc())?;
                self.registers.set_pc(nnn);
                Ok(())
            }
            OpcodeKind::JumpOffsetV0(nnn) => {
                let target = nnn + self.registers.get(0) as u16;
                self.registers.set_pc(target & 0x0FFF);
                Ok(())
            }

            // Skips
            OpcodeKind::SkipEqVxByte { x, byte } => self.skip_if(self.registers.get(x) == byte),
            OpcodeKind::SkipNeVxByte { x, byte } => self.skip_if(self.registers.get(x) != byte),
            OpcodeKind::SkipEqVxVy { x, y } => {
                self.skip_if(self.registers.get(x) == self.registers.get(y))
            }
            OpcodeKind::SkipNeVxVy { x, y } => {
                self.skip_if(self.registers.get(x) != self.registers.get(y))
            }

            // Immediate data manipulation
            OpcodeKind::SetVxByte { x, byte } => {
                self.registers.set(x, byte);
                Ok(())
            }
            OpcodeKind::AddVxByte { x, byte } => {
                self.registers
                    .set(x, self.registers.get(x).wrapping_add(byte));
                Ok(())
            }

            // Register operations
            OpcodeKind::SetVxVy { x, y } => {
                let value = self.registers.get(y);
                self.registers.set(x, value);
                Ok(())
            }
            OpcodeKind::OrVxVy { x, y } => {
                self.registers
                    .set(x, self.registers.get(x) | self.registers.get(y));
                self.registers.set_vf(0);
                Ok(())
            }
            OpcodeKind::AndVxVy { x, y } => {
                self.registers
                    .set(x, self.registers.get(x) & self.registers.get(y));
                self.registers.set_vf(0);
                Ok(())
            }
            OpcodeKind::XorVxVy { x, y } => {
                self.registers
                    .set(x, self.registers.get(x) ^ self.registers.get(y));
                self.registers.set_vf(0);
                Ok(())
            }
            OpcodeKind::AddVxVy { x, y } => {
                let (sum, carry) = self.registers.get(x).overflowing_add(self.registers.get(y));
                // The flag reflects the ORIGINAL operand values; storing it first
                // means that when the destination register is VF itself (`8XY4`
                // with `X = 0xF`) the arithmetic result wins over the carry.
                self.registers.set_vf(carry as u8);
                self.registers.set(x, sum);
                Ok(())
            }
            OpcodeKind::SubVxVy { x, y } => {
                let (difference, borrow) =
                    self.registers.get(x).overflowing_sub(self.registers.get(y));
                self.registers.set_vf(if borrow { 0 } else { 1 });
                self.registers.set(x, difference);
                Ok(())
            }
            OpcodeKind::SubVyVx { x, y } => {
                let (difference, borrow) =
                    self.registers.get(y).overflowing_sub(self.registers.get(x));
                self.registers.set_vf(if borrow { 0 } else { 1 });
                self.registers.set(x, difference);
                Ok(())
            }
            OpcodeKind::ShiftRight { x, .. } => {
                let value = self.registers.get(x);
                self.registers.set_vf(value & 0x01);
                self.registers.set(x, value >> 1);
                Ok(())
            }
            OpcodeKind::ShiftLeft { x, .. } => {
                let value = self.registers.get(x);
                self.registers.set_vf((value >> 7) & 0x01);
                self.registers.set(x, value << 1);
                Ok(())
            }

            // Random
            OpcodeKind::Random { x, byte } => {
                let random = self.rng.next_u8();
                self.registers.set(x, random & byte);
                Ok(())
            }

            // Memory
            OpcodeKind::SetI(nnn) => {
                self.registers.set_i(nnn);
                Ok(())
            }
            OpcodeKind::SetFont { x } => {
                self.registers
                    .set_i(Memory::font_addr(self.registers.get(x)));
                Ok(())
            }
            OpcodeKind::Bcd { x } => {
                let value = self.registers.get(x);
                let base = self.registers.i();
                let digits = [value / 100, (value / 10) % 10, value % 10];
                for (offset, digit) in digits.iter().enumerate() {
                    let address = base
                        .checked_add(offset as u16)
                        .ok_or(Chip8Error::MemoryOutOfBounds(base))?;
                    memory.write(address, *digit)?;
                }
                Ok(())
            }
            OpcodeKind::StoreRegisters { x } => {
                let base = self.registers.i();
                for index in 0..=x {
                    let address = base
                        .checked_add(index as u16)
                        .ok_or(Chip8Error::MemoryOutOfBounds(base))?;
                    memory.write(address, self.registers.get(index))?;
                }
                Ok(())
            }
            OpcodeKind::LoadRegisters { x } => {
                let base = self.registers.i();
                for index in 0..=x {
                    let address = base
                        .checked_add(index as u16)
                        .ok_or(Chip8Error::MemoryOutOfBounds(base))?;
                    self.registers.set(index, memory.read(address)?);
                }
                Ok(())
            }

            // Timers
            OpcodeKind::GetDelay { x } => {
                self.registers.set(x, timers.delay());
                Ok(())
            }
            OpcodeKind::SetDelay { x } => {
                timers.set_delay(self.registers.get(x));
                Ok(())
            }
            OpcodeKind::SetSound { x } => {
                timers.set_sound(self.registers.get(x));
                Ok(())
            }

            // Index register
            OpcodeKind::AddToI { x } => {
                let sum = self
                    .registers
                    .i()
                    .wrapping_add(self.registers.get(x) as u16);
                self.registers.set_i(sum);
                Ok(())
            }

            // Display / input
            OpcodeKind::Draw { x, y, n } => {
                let vx = self.registers.get(x);
                let vy = self.registers.get(y);
                let base = self.registers.i();
                let collision =
                    display.draw_sprite(base, n, vx, vy, |addr| memory.read(addr).unwrap_or(0));
                self.registers.set_vf(collision as u8);
                Ok(())
            }
            OpcodeKind::SkipIfKey { x } => {
                let key = self.registers.get(x);
                self.skip_if(input.is_pressed(key))
            }
            OpcodeKind::SkipIfNotKey { x } => {
                let key = self.registers.get(x);
                self.skip_if(!input.is_pressed(key))
            }
            OpcodeKind::WaitKey { x } => {
                if let Some(key) = input.any_pressed() {
                    self.registers.set(x, key);
                } else {
                    // Hold the machine at this instruction until a key is
                    // pressed; the pending wait is resolved by `step`.
                    self.waiting = Some(x);
                }
                Ok(())
            }
        }
    }

    /// Adds two bytes to `PC` when `condition` is true (skipping the next
    /// instruction).
    fn skip_if(&mut self, condition: bool) -> Result<(), Chip8Error> {
        if condition {
            self.registers.set_pc(self.registers.pc().wrapping_add(2));
        }
        Ok(())
    }

    /// Returns the register file for observability.
    pub fn registers(&self) -> &Registers {
        &self.registers
    }

    /// Returns the call stack for observability.
    pub fn stack(&self) -> &Stack {
        &self.stack
    }

    /// Returns `true` if the machine is paused waiting for a key press (`FX0A`).
    pub fn waiting_for_key(&self) -> bool {
        self.waiting.is_some()
    }
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}
