//! CHIP-8 registers.
//!
//! Holds the 16 general-purpose registers `V0`..=`VF`, the 16-bit index
//! register `I`, and the 16-bit program counter `PC`. See
//! `docs/architecture.md` §3.1 for the full specification.

use crate::memory;

/// Number of general-purpose registers (`V0`..=`VF`).
pub const NUM_REGISTERS: usize = 16;

/// The CHIP-8 register file and control registers.
pub struct Registers {
    v: [u8; NUM_REGISTERS],
    i: u16,
    pc: u16,
}

impl Registers {
    /// Creates a register file with all registers zeroed and `PC` pointing at
    /// the start of the ROM area (`0x0200`).
    pub fn new() -> Self {
        Self {
            v: [0; NUM_REGISTERS],
            i: 0,
            pc: memory::PROGRAM_START,
        }
    }

    /// Reads `V[index]`. The index is masked to a nibble (`0x0`..=`0xF`).
    pub fn get(&self, index: u8) -> u8 {
        self.v[(index & 0x0F) as usize]
    }

    /// Writes `value` to `V[index]`. The index is masked to a nibble.
    pub fn set(&mut self, index: u8, value: u8) {
        self.v[(index & 0x0F) as usize] = value;
    }

    /// Reads `VF` (`V[0xF]`), used as the flag register.
    pub fn vf(&self) -> u8 {
        self.v[0x0F]
    }

    /// Writes `VF` (`V[0xF]`).
    pub fn set_vf(&mut self, value: u8) {
        self.v[0x0F] = value;
    }

    /// Reads the 16-bit index register `I`.
    pub fn i(&self) -> u16 {
        self.i
    }

    /// Writes the 16-bit index register `I`.
    pub fn set_i(&mut self, value: u16) {
        self.i = value;
    }

    /// Reads the program counter.
    pub fn pc(&self) -> u16 {
        self.pc
    }

    /// Overwrites the program counter.
    pub fn set_pc(&mut self, value: u16) {
        self.pc = value;
    }
}

impl Default for Registers {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_zeroes_all_registers_and_resets_pc() {
        let registers = Registers::new();
        for index in 0..NUM_REGISTERS as u8 {
            assert_eq!(registers.get(index), 0);
        }
        assert_eq!(registers.i(), 0);
        assert_eq!(registers.pc(), memory::PROGRAM_START);
    }

    #[test]
    fn set_and_get_round_trip_for_all_registers() {
        let mut registers = Registers::new();
        for index in 0..NUM_REGISTERS as u8 {
            registers.set(index, index.wrapping_mul(17));
            assert_eq!(registers.get(index), index.wrapping_mul(17));
        }
    }

    #[test]
    fn registers_are_independent() {
        let mut registers = Registers::new();
        registers.set(0x1, 0xAA);
        assert_eq!(registers.get(0x0), 0);
        assert_eq!(registers.get(0x2), 0);
    }

    #[test]
    fn register_values_are_8_bit() {
        let mut registers = Registers::new();
        registers.set(0x2, 0x1FFu16 as u8);
        assert_eq!(registers.get(0x2), 0xFF);
    }

    #[test]
    fn vf_aliases_v15() {
        let mut registers = Registers::new();
        registers.set_vf(0x80);
        assert_eq!(registers.get(0x0F), 0x80);
        registers.set(0x0F, 0x40);
        assert_eq!(registers.vf(), 0x40);
    }

    #[test]
    fn index_register_is_16_bit() {
        let mut registers = Registers::new();
        registers.set_i(0xFFFF);
        assert_eq!(registers.i(), 0xFFFF);
        registers.set_i(0x0000);
        assert_eq!(registers.i(), 0x0000);
    }

    #[test]
    fn pc_is_16_bit_and_independently_settable() {
        let mut registers = Registers::new();
        registers.set_pc(0x0FFE);
        assert_eq!(registers.pc(), 0x0FFE);
        registers.set_pc(0xFFFF);
        assert_eq!(registers.pc(), 0xFFFF);
        assert_eq!(registers.i(), 0);
    }
}
