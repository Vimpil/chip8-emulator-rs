//! CHIP-8 opcodes.
//!
//! Defines the typed [`Opcode`] representation and the pure decoder that maps
//! a raw 16-bit instruction word to a decoded instruction. Decoding has no
//! side effects and never reads or mutates VM state; see
//! `docs/architecture.md` §6.

use crate::error::Chip8Error;

/// A decoded CHIP-8 instruction.
///
/// Holds the raw 16-bit word it was decoded from plus the typed instruction
/// [`kind`](Self::kind). Field extraction follows `docs/architecture.md` §6.2:
/// `x`/`y` are 4-bit register indexes, `nnn` is a 12-bit address, `nn` is a
/// byte constant, and `n` is a nibble constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opcode {
    raw: u16,
    kind: OpcodeKind,
}

impl Opcode {
    /// Decodes a raw 16-bit instruction word into a typed [`Opcode`].
    ///
    /// This is a pure function with no side effects: it never reads or mutates
    /// VM state. Malformed or unsupported words produce
    /// [`Chip8Error::InvalidOpcode`] carrying the raw word.
    pub fn decode(raw: u16) -> Result<Self, Chip8Error> {
        let nnn = raw & 0x0FFF;
        let nn = (raw & 0x00FF) as u8;
        let n = (raw & 0x000F) as u8;
        let x = ((raw >> 8) & 0x000F) as u8;
        let y = ((raw >> 4) & 0x000F) as u8;

        let kind = match raw & 0xF000 {
            0x0000 => match raw {
                0x00E0 => OpcodeKind::ClearDisplay,
                0x00EE => OpcodeKind::Return,
                _ => OpcodeKind::Sys(nnn),
            },
            0x1000 => OpcodeKind::Jump(nnn),
            0x2000 => OpcodeKind::Call(nnn),
            0x3000 => OpcodeKind::SkipEqVxByte { x, byte: nn },
            0x4000 => OpcodeKind::SkipNeVxByte { x, byte: nn },
            0x5000 => match n {
                0x0 => OpcodeKind::SkipEqVxVy { x, y },
                _ => return Err(Chip8Error::InvalidOpcode(raw)),
            },
            0x6000 => OpcodeKind::SetVxByte { x, byte: nn },
            0x7000 => OpcodeKind::AddVxByte { x, byte: nn },
            0x8000 => match n {
                0x0 => OpcodeKind::SetVxVy { x, y },
                0x1 => OpcodeKind::OrVxVy { x, y },
                0x2 => OpcodeKind::AndVxVy { x, y },
                0x3 => OpcodeKind::XorVxVy { x, y },
                0x4 => OpcodeKind::AddVxVy { x, y },
                0x5 => OpcodeKind::SubVxVy { x, y },
                0x6 => OpcodeKind::ShiftRight { x, y },
                0x7 => OpcodeKind::SubVyVx { x, y },
                0xE => OpcodeKind::ShiftLeft { x, y },
                _ => return Err(Chip8Error::InvalidOpcode(raw)),
            },
            0x9000 => match n {
                0x0 => OpcodeKind::SkipNeVxVy { x, y },
                _ => return Err(Chip8Error::InvalidOpcode(raw)),
            },
            0xA000 => OpcodeKind::SetI(nnn),
            0xB000 => OpcodeKind::JumpOffsetV0(nnn),
            0xC000 => OpcodeKind::Random { x, byte: nn },
            0xD000 => OpcodeKind::Draw { x, y, n },
            0xE000 => match nn {
                0x9E => OpcodeKind::SkipIfKey { x },
                0xA1 => OpcodeKind::SkipIfNotKey { x },
                _ => return Err(Chip8Error::InvalidOpcode(raw)),
            },
            0xF000 => match nn {
                0x07 => OpcodeKind::GetDelay { x },
                0x0A => OpcodeKind::WaitKey { x },
                0x15 => OpcodeKind::SetDelay { x },
                0x18 => OpcodeKind::SetSound { x },
                0x1E => OpcodeKind::AddToI { x },
                0x29 => OpcodeKind::SetFont { x },
                0x33 => OpcodeKind::Bcd { x },
                0x55 => OpcodeKind::StoreRegisters { x },
                0x65 => OpcodeKind::LoadRegisters { x },
                _ => return Err(Chip8Error::InvalidOpcode(raw)),
            },
            _ => return Err(Chip8Error::InvalidOpcode(raw)),
        };

        Ok(Self { raw, kind })
    }

    /// Returns the raw 16-bit instruction word this opcode was decoded from.
    pub fn raw(&self) -> u16 {
        self.raw
    }

    /// Returns the typed instruction this opcode decodes to.
    pub fn kind(&self) -> OpcodeKind {
        self.kind
    }
}

/// A typed CHIP-8 instruction.
///
/// One variant per instruction; operands are stored as typed values. The names
/// mirror the CHIP-8 mnemonics, so a shared prefix (e.g. `Skip`, `Set`) is
/// semantically meaningful and is kept intentionally.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpcodeKind {
    /// `00E0` — clear the display.
    ClearDisplay,
    /// `00EE` — return from a subroutine.
    Return,
    /// `0NNN` — legacy SYS call; a no-op in modern implementations.
    Sys(u16),
    /// `1NNN` — jump to address `nnn`.
    Jump(u16),
    /// `2NNN` — call the subroutine at address `nnn`.
    Call(u16),
    /// `3XNN` — skip the next instruction if `Vx == nn`.
    SkipEqVxByte { x: u8, byte: u8 },
    /// `4XNN` — skip the next instruction if `Vx != nn`.
    SkipNeVxByte { x: u8, byte: u8 },
    /// `5XY0` — skip the next instruction if `Vx == Vy`.
    SkipEqVxVy { x: u8, y: u8 },
    /// `6XNN` — set `Vx` to `nn`.
    SetVxByte { x: u8, byte: u8 },
    /// `7XNN` — add `nn` to `Vx`.
    AddVxByte { x: u8, byte: u8 },
    /// `8XY0` — set `Vx` to `Vy`.
    SetVxVy { x: u8, y: u8 },
    /// `8XY1` — `Vx |= Vy`.
    OrVxVy { x: u8, y: u8 },
    /// `8XY2` — `Vx &= Vy`.
    AndVxVy { x: u8, y: u8 },
    /// `8XY3` — `Vx ^= Vy`.
    XorVxVy { x: u8, y: u8 },
    /// `8XY4` — `Vx += Vy`, carry stored in `VF`.
    AddVxVy { x: u8, y: u8 },
    /// `8XY5` — `Vx -= Vy`, borrow stored in `VF`.
    SubVxVy { x: u8, y: u8 },
    /// `8XY6` — shift `Vx` right by one, LSB stored in `VF`.
    ShiftRight { x: u8, y: u8 },
    /// `8XY7` — `Vx = Vy - Vx`, borrow stored in `VF`.
    SubVyVx { x: u8, y: u8 },
    /// `8XYE` — shift `Vx` left by one, MSB stored in `VF`.
    ShiftLeft { x: u8, y: u8 },
    /// `9XY0` — skip the next instruction if `Vx != Vy`.
    SkipNeVxVy { x: u8, y: u8 },
    /// `ANNN` — set the index register `I` to `nnn`.
    SetI(u16),
    /// `BNNN` — jump to `nnn + V0`.
    JumpOffsetV0(u16),
    /// `CXNN` — set `Vx` to `random & nn`.
    Random { x: u8, byte: u8 },
    /// `DXYN` — draw an `n`-byte sprite at `(Vx, Vy)`; collision stored in `VF`.
    Draw { x: u8, y: u8, n: u8 },
    /// `EX9E` — skip the next instruction if key `Vx` is pressed.
    SkipIfKey { x: u8 },
    /// `EXA1` — skip the next instruction if key `Vx` is not pressed.
    SkipIfNotKey { x: u8 },
    /// `FX07` — set `Vx` to the delay timer value.
    GetDelay { x: u8 },
    /// `FX0A` — wait for a key press, then store it in `Vx`.
    WaitKey { x: u8 },
    /// `FX15` — set the delay timer to `Vx`.
    SetDelay { x: u8 },
    /// `FX18` — set the sound timer to `Vx`.
    SetSound { x: u8 },
    /// `FX1E` — add `Vx` to the index register `I`.
    AddToI { x: u8 },
    /// `FX29` — set `I` to the font address of digit `Vx`.
    SetFont { x: u8 },
    /// `FX33` — store the BCD representation of `Vx` at `I`.
    Bcd { x: u8 },
    /// `FX55` — store `V0..=Vx` starting at `I`.
    StoreRegisters { x: u8 },
    /// `FX65` — load `V0..=Vx` starting at `I`.
    LoadRegisters { x: u8 },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind_of(raw: u16) -> OpcodeKind {
        Opcode::decode(raw).unwrap().kind()
    }

    #[test]
    fn decodes_clear_display() {
        assert_eq!(kind_of(0x00E0), OpcodeKind::ClearDisplay);
    }

    #[test]
    fn decodes_return() {
        assert_eq!(kind_of(0x00EE), OpcodeKind::Return);
    }

    #[test]
    fn decodes_sys_with_address() {
        assert_eq!(kind_of(0x0ABC), OpcodeKind::Sys(0xABC));
        assert_eq!(kind_of(0x0000), OpcodeKind::Sys(0x000));
        assert_eq!(kind_of(0x0FFF), OpcodeKind::Sys(0xFFF));
    }

    #[test]
    fn only_exact_00e0_and_00ee_are_system() {
        assert_eq!(kind_of(0x00EF), OpcodeKind::Sys(0x0EF));
        assert_eq!(kind_of(0x00EC), OpcodeKind::Sys(0x0EC));
    }

    #[test]
    fn decodes_jump() {
        assert_eq!(kind_of(0x1ABC), OpcodeKind::Jump(0xABC));
        assert_eq!(kind_of(0x1000), OpcodeKind::Jump(0x000));
        assert_eq!(kind_of(0x1FFF), OpcodeKind::Jump(0xFFF));
    }

    #[test]
    fn decodes_call() {
        assert_eq!(kind_of(0x2ABC), OpcodeKind::Call(0xABC));
    }

    #[test]
    fn decodes_skip_eq_vx_byte() {
        assert_eq!(
            kind_of(0x3A1B),
            OpcodeKind::SkipEqVxByte { x: 0xA, byte: 0x1B }
        );
    }

    #[test]
    fn decodes_skip_ne_vx_byte() {
        assert_eq!(
            kind_of(0x4A1B),
            OpcodeKind::SkipNeVxByte { x: 0xA, byte: 0x1B }
        );
    }

    #[test]
    fn decodes_skip_eq_vx_vy() {
        assert_eq!(kind_of(0x5AB0), OpcodeKind::SkipEqVxVy { x: 0xA, y: 0xB });
    }

    #[test]
    fn decodes_set_vx_byte() {
        assert_eq!(
            kind_of(0x6AFF),
            OpcodeKind::SetVxByte { x: 0xA, byte: 0xFF }
        );
        assert_eq!(
            kind_of(0x6000),
            OpcodeKind::SetVxByte { x: 0x0, byte: 0x00 }
        );
    }

    #[test]
    fn decodes_add_vx_byte() {
        assert_eq!(
            kind_of(0x7A00),
            OpcodeKind::AddVxByte { x: 0xA, byte: 0x00 }
        );
    }

    #[test]
    fn decodes_all_register_operations() {
        assert_eq!(kind_of(0x8AB0), OpcodeKind::SetVxVy { x: 0xA, y: 0xB });
        assert_eq!(kind_of(0x8AB1), OpcodeKind::OrVxVy { x: 0xA, y: 0xB });
        assert_eq!(kind_of(0x8AB2), OpcodeKind::AndVxVy { x: 0xA, y: 0xB });
        assert_eq!(kind_of(0x8AB3), OpcodeKind::XorVxVy { x: 0xA, y: 0xB });
        assert_eq!(kind_of(0x8AB4), OpcodeKind::AddVxVy { x: 0xA, y: 0xB });
        assert_eq!(kind_of(0x8AB5), OpcodeKind::SubVxVy { x: 0xA, y: 0xB });
        assert_eq!(kind_of(0x8AB6), OpcodeKind::ShiftRight { x: 0xA, y: 0xB });
        assert_eq!(kind_of(0x8AB7), OpcodeKind::SubVyVx { x: 0xA, y: 0xB });
        assert_eq!(kind_of(0x8ABE), OpcodeKind::ShiftLeft { x: 0xA, y: 0xB });
    }

    #[test]
    fn decodes_skip_ne_vx_vy() {
        assert_eq!(kind_of(0x9AB0), OpcodeKind::SkipNeVxVy { x: 0xA, y: 0xB });
    }

    #[test]
    fn decodes_set_i() {
        assert_eq!(kind_of(0xABCD), OpcodeKind::SetI(0xBCD));
        assert_eq!(kind_of(0xA000), OpcodeKind::SetI(0x000));
        assert_eq!(kind_of(0xAFFF), OpcodeKind::SetI(0xFFF));
    }

    #[test]
    fn decodes_jump_offset_v0() {
        assert_eq!(kind_of(0xBCDE), OpcodeKind::JumpOffsetV0(0xCDE));
    }

    #[test]
    fn decodes_random() {
        assert_eq!(kind_of(0xCA1B), OpcodeKind::Random { x: 0xA, byte: 0x1B });
    }

    #[test]
    fn decodes_draw() {
        assert_eq!(
            kind_of(0xDABF),
            OpcodeKind::Draw {
                x: 0xA,
                y: 0xB,
                n: 0xF
            }
        );
        assert_eq!(
            kind_of(0xDAB0),
            OpcodeKind::Draw {
                x: 0xA,
                y: 0xB,
                n: 0x0
            }
        );
        assert_eq!(
            kind_of(0xDFFF),
            OpcodeKind::Draw {
                x: 0xF,
                y: 0xF,
                n: 0xF
            }
        );
    }

    #[test]
    fn decodes_key_skips() {
        assert_eq!(kind_of(0xE29E), OpcodeKind::SkipIfKey { x: 0x2 });
        assert_eq!(kind_of(0xE2A1), OpcodeKind::SkipIfNotKey { x: 0x2 });
    }

    #[test]
    fn decodes_all_fx_instructions() {
        assert_eq!(kind_of(0xF007), OpcodeKind::GetDelay { x: 0x0 });
        assert_eq!(kind_of(0xF10A), OpcodeKind::WaitKey { x: 0x1 });
        assert_eq!(kind_of(0xF215), OpcodeKind::SetDelay { x: 0x2 });
        assert_eq!(kind_of(0xF318), OpcodeKind::SetSound { x: 0x3 });
        assert_eq!(kind_of(0xF41E), OpcodeKind::AddToI { x: 0x4 });
        assert_eq!(kind_of(0xF529), OpcodeKind::SetFont { x: 0x5 });
        assert_eq!(kind_of(0xF633), OpcodeKind::Bcd { x: 0x6 });
        assert_eq!(kind_of(0xF755), OpcodeKind::StoreRegisters { x: 0x7 });
        assert_eq!(kind_of(0xF865), OpcodeKind::LoadRegisters { x: 0x8 });
    }

    #[test]
    fn preserves_raw_word() {
        for raw in [
            0x00E0, 0x00EE, 0x0ABC, 0x1ABC, 0x2ABC, 0x3A1B, 0x4A1B, 0x5AB0, 0x6AFF, 0x7A00, 0x8AB4,
            0x9AB0, 0xABCD, 0xBCDE, 0xCA1B, 0xDABF, 0xE29E, 0xF529, 0xF755, 0xF865,
        ] {
            assert_eq!(Opcode::decode(raw).unwrap().raw(), raw);
        }
    }

    #[test]
    fn extracts_boundary_field_values() {
        assert_eq!(kind_of(0x1FFF), OpcodeKind::Jump(0xFFF));
        assert_eq!(
            kind_of(0x6FFF),
            OpcodeKind::SetVxByte { x: 0xF, byte: 0xFF }
        );
        assert_eq!(kind_of(0x8FFE), OpcodeKind::ShiftLeft { x: 0xF, y: 0xF });
        assert_eq!(
            kind_of(0xDFFF),
            OpcodeKind::Draw {
                x: 0xF,
                y: 0xF,
                n: 0xF
            }
        );
    }

    #[test]
    fn extracts_minimum_field_values() {
        assert_eq!(kind_of(0x1000), OpcodeKind::Jump(0x000));
        assert_eq!(
            kind_of(0x6000),
            OpcodeKind::SetVxByte { x: 0x0, byte: 0x00 }
        );
        assert_eq!(kind_of(0x8000), OpcodeKind::SetVxVy { x: 0x0, y: 0x0 });
        assert_eq!(
            kind_of(0xD000),
            OpcodeKind::Draw {
                x: 0x0,
                y: 0x0,
                n: 0x0
            }
        );
    }

    #[test]
    fn rejects_invalid_8xyn_opcodes() {
        for raw in [0x8AB8, 0x8AB9, 0x8ABA, 0x8ABB, 0x8ABC, 0x8ABD, 0x8ABF] {
            assert_eq!(Opcode::decode(raw), Err(Chip8Error::InvalidOpcode(raw)));
        }
    }

    #[test]
    fn rejects_invalid_5xy_and_9xy_opcodes() {
        for raw in [0x5AB1, 0x5ABF, 0x9AB1, 0x9ABF] {
            assert_eq!(Opcode::decode(raw), Err(Chip8Error::InvalidOpcode(raw)));
        }
    }

    #[test]
    fn rejects_invalid_ex_opcodes() {
        for raw in [0xE200, 0xE29F, 0xE2A0, 0xE2FF] {
            assert_eq!(Opcode::decode(raw), Err(Chip8Error::InvalidOpcode(raw)));
        }
    }

    #[test]
    fn rejects_invalid_fx_opcodes() {
        for raw in [
            0xF00B, 0xF0FF, 0xF100, 0xF1FF, 0xF2F0, 0xF3EE, 0xFFFE, 0xFFFF,
        ] {
            assert_eq!(Opcode::decode(raw), Err(Chip8Error::InvalidOpcode(raw)));
        }
    }
}
