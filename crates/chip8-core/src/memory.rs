//! CHIP-8 memory.
//!
//! Implements the 4 KiB RAM, the built-in font set, and ROM loading. See
//! `docs/architecture.md` §2 for the full memory model.

use crate::error::Chip8Error;

/// Total size of the CHIP-8 address space in bytes (0x0000..=0x0FFF).
pub const MEMORY_SIZE: usize = 4096;

/// Address at which program (ROM) code begins loading.
pub const PROGRAM_START: u16 = 0x0200;

/// Number of bytes available for program code (0x0200..=0x0FFF).
pub const PROGRAM_SIZE: usize = MEMORY_SIZE - PROGRAM_START as usize;

/// Number of bytes per font glyph.
pub const FONT_GLYPH_SIZE: usize = 5;

/// CHIP-8 font set: 16 glyphs (`0x0`..=`0xF`), 5 bytes each, in numeric order.
/// Each byte encodes 8 horizontal pixels, bit 7 being the leftmost.
const FONT_DATA: [u8; 80] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0, // 0
    0x20, 0x60, 0x20, 0x20, 0x70, // 1
    0xF0, 0x10, 0xF0, 0x80, 0xF0, // 2
    0xF0, 0x10, 0xF0, 0x10, 0xF0, // 3
    0x90, 0x90, 0xF0, 0x10, 0x10, // 4
    0xF0, 0x80, 0xF0, 0x10, 0xF0, // 5
    0xF0, 0x80, 0xF0, 0x90, 0xF0, // 6
    0xF0, 0x10, 0x20, 0x40, 0x40, // 7
    0xF0, 0x90, 0xF0, 0x90, 0xF0, // 8
    0xF0, 0x90, 0xF0, 0x10, 0xF0, // 9
    0xF0, 0x90, 0xF0, 0x90, 0x90, // A
    0xE0, 0x90, 0xE0, 0x90, 0xE0, // B
    0xF0, 0x80, 0x80, 0x80, 0xF0, // C
    0xE0, 0x90, 0x90, 0x90, 0xE0, // D
    0xF0, 0x80, 0xF0, 0x80, 0xF0, // E
    0xF0, 0x80, 0xF0, 0x80, 0x80, // F
];

/// The CHIP-8 address space: 4 KiB of RAM with the font set loaded at boot.
pub struct Memory {
    ram: [u8; MEMORY_SIZE],
}

impl Memory {
    /// Creates a zeroed 4 KiB address space with the font set loaded into
    /// `0x0000..=0x004F`.
    pub fn new() -> Self {
        let mut ram = [0u8; MEMORY_SIZE];
        ram[..FONT_DATA.len()].copy_from_slice(&FONT_DATA);
        Self { ram }
    }

    /// Returns the address of the font glyph for the given digit.
    ///
    /// The digit must be in `0x0..=0xF`; other values are ignored by masking to
    /// a nibble, matching CHIP-8 behavior where sprite indexes come from a
    /// register.
    pub fn font_addr(digit: u8) -> u16 {
        (digit & 0x0F) as u16 * FONT_GLYPH_SIZE as u16
    }

    /// Reads a single byte, erroring if the address is out of range.
    pub fn read(&self, address: u16) -> Result<u8, Chip8Error> {
        let index = address as usize;
        self.ram
            .get(index)
            .copied()
            .ok_or(Chip8Error::MemoryOutOfBounds(address))
    }

    /// Writes a single byte, erroring if the address is out of range.
    pub fn write(&mut self, address: u16, value: u8) -> Result<(), Chip8Error> {
        let index = address as usize;
        let slot = self
            .ram
            .get_mut(index)
            .ok_or(Chip8Error::MemoryOutOfBounds(address))?;
        *slot = value;
        Ok(())
    }

    /// Reads `len` consecutive bytes starting at `address`, erroring if the
    /// range extends past the end of the address space.
    pub fn read_bytes(&self, address: u16, len: usize) -> Result<Vec<u8>, Chip8Error> {
        let start = address as usize;
        let end = start
            .checked_add(len)
            .ok_or(Chip8Error::MemoryOutOfBounds(address))?;
        if end > MEMORY_SIZE {
            return Err(Chip8Error::MemoryOutOfBounds(address));
        }
        Ok(self.ram[start..end].to_vec())
    }

    /// Loads a program sequentially at [`PROGRAM_START`].
    ///
    /// The load is all-or-nothing: if the program does not fit in the
    /// `0x0200..=0x0FFF` region, nothing is written and a [`Chip8Error::RomTooLarge`]
    /// is returned.
    pub fn load_rom(&mut self, program: &[u8]) -> Result<(), Chip8Error> {
        if program.len() > PROGRAM_SIZE {
            return Err(Chip8Error::RomTooLarge);
        }
        let start = PROGRAM_START as usize;
        self.ram[start..start + program.len()].copy_from_slice(program);
        Ok(())
    }
}

impl Default for Memory {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_memory_is_zeroed_outside_font_area() {
        let memory = Memory::new();
        for addr in [PROGRAM_START, 0x0100, 0x0FFF] {
            assert_eq!(memory.read(addr).unwrap(), 0);
        }
    }

    #[test]
    fn read_write_round_trip() {
        let mut memory = Memory::new();
        memory.write(PROGRAM_START, 0xAB).unwrap();
        assert_eq!(memory.read(PROGRAM_START).unwrap(), 0xAB);
    }

    #[test]
    fn write_then_read_at_boundary_addresses() {
        let mut memory = Memory::new();
        for addr in [0x0000, 0x004F, 0x01FF, 0x0200, 0x0FFF] {
            memory.write(addr, 0x5A).unwrap();
            assert_eq!(memory.read(addr).unwrap(), 0x5A);
        }
    }

    #[test]
    fn read_out_of_range_errors() {
        let memory = Memory::new();
        assert_eq!(
            memory.read(0x1000),
            Err(Chip8Error::MemoryOutOfBounds(0x1000))
        );
        assert_eq!(
            memory.read(0xFFFF),
            Err(Chip8Error::MemoryOutOfBounds(0xFFFF))
        );
    }

    #[test]
    fn write_out_of_range_errors() {
        let mut memory = Memory::new();
        assert_eq!(
            memory.write(0x1000, 0x01),
            Err(Chip8Error::MemoryOutOfBounds(0x1000))
        );
    }

    #[test]
    fn read_bytes_returns_consecutive_values() {
        let mut memory = Memory::new();
        memory.write(0x0200, 0x11).unwrap();
        memory.write(0x0201, 0x22).unwrap();
        memory.write(0x0202, 0x33).unwrap();
        assert_eq!(
            memory.read_bytes(0x0200, 3).unwrap(),
            vec![0x11, 0x22, 0x33]
        );
    }

    #[test]
    fn read_bytes_past_end_errors() {
        let memory = Memory::new();
        assert_eq!(
            memory.read_bytes(0x0FFE, 3),
            Err(Chip8Error::MemoryOutOfBounds(0x0FFE))
        );
    }

    #[test]
    fn load_rom_places_program_at_0x0200() {
        let mut memory = Memory::new();
        let rom = [0x12, 0x34, 0x56, 0x78];
        memory.load_rom(&rom).unwrap();
        assert_eq!(memory.read_bytes(PROGRAM_START, rom.len()).unwrap(), rom);
    }

    #[test]
    fn load_rom_of_max_size_succeeds() {
        let mut memory = Memory::new();
        let rom = vec![0xAB; PROGRAM_SIZE];
        assert!(memory.load_rom(&rom).is_ok());
        assert_eq!(memory.read(PROGRAM_START).unwrap(), 0xAB);
        assert_eq!(memory.read(0x0FFF).unwrap(), 0xAB);
    }

    #[test]
    fn load_rom_too_large_fails_and_leaves_memory_unchanged() {
        let mut memory = Memory::new();
        memory.write(PROGRAM_START, 0x42).unwrap();

        let rom = vec![0xCD; PROGRAM_SIZE + 1];
        assert_eq!(memory.load_rom(&rom), Err(Chip8Error::RomTooLarge));

        assert_eq!(memory.read(PROGRAM_START).unwrap(), 0x42);
        assert_eq!(memory.read(0x0FFF).unwrap(), 0x00);
    }

    #[test]
    fn font_data_is_loaded_for_every_digit() {
        let memory = Memory::new();
        for digit in 0u8..=0x0F {
            let addr = Memory::font_addr(digit);
            assert_eq!(memory.read(addr).unwrap(), FONT_DATA[digit as usize * 5]);
        }
    }

    #[test]
    fn font_addr_maps_digits_to_5_byte_slots() {
        assert_eq!(Memory::font_addr(0x0), 0x0000);
        assert_eq!(Memory::font_addr(0x1), 0x0005);
        assert_eq!(Memory::font_addr(0xF), 0x004B);
        assert_eq!(Memory::font_addr(0x13), 0x000F); // high nibble masked away
    }
}
