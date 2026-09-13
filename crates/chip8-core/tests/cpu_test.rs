//! Integration tests for the CPU fetch/decode/execute cycle.
//!
//! Each test loads a small hand-crafted ROM, steps the machine for a bounded
//! number of instructions, and asserts the resulting register/memory state.
//! See `docs/architecture.md` §7.2.

use chip8_core::{Chip8Error, Vm};

/// Packs a program of 16-bit instruction words into big-endian bytes.
fn rom(program: &[u16]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(program.len() * 2);
    for &word in program {
        bytes.extend_from_slice(&word.to_be_bytes());
    }
    bytes
}

/// Builds a machine with the given program already loaded at `0x0200`.
fn machine(program: &[u16]) -> Vm {
    let mut vm = Vm::new();
    vm.load_rom(&rom(program)).unwrap();
    vm
}

// ---------------------------------------------------------------------------
// Program counter
// ---------------------------------------------------------------------------

#[test]
fn pc_starts_at_rom_start() {
    let vm = Vm::new();
    assert_eq!(vm.cpu().registers().pc(), 0x0200);
}

#[test]
fn pc_advances_by_two_after_each_instruction() {
    let mut vm = machine(&[0x6000, 0x6000]);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().pc(), 0x0202);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().pc(), 0x0204);
}

// ---------------------------------------------------------------------------
// System
// ---------------------------------------------------------------------------

#[test]
fn sys_is_a_noop_that_still_advances_pc() {
    let mut vm = machine(&[0x0ABC, 0x6001]);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().pc(), 0x0202);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().get(0x0), 0x01);
}

#[test]
fn ret_on_empty_stack_underflows() {
    let mut vm = machine(&[0x00EE]);
    assert_eq!(vm.step(), Err(Chip8Error::StackUnderflow));
}

// ---------------------------------------------------------------------------
// Jumps / calls
// ---------------------------------------------------------------------------

#[test]
fn jump_changes_program_counter() {
    let mut vm = machine(&[0x1204, 0x0000, 0x6011]);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().pc(), 0x0204);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().get(0x0), 0x11);
}

#[test]
fn call_and_return_round_trip() {
    let mut vm = machine(&[
        0x2206, // call subroutine at 0x0206
        0x6001, // V0 = 1
        0x6010, // V0 = 0x10
        0x6005, // V0 = 5
        0x00EE, // return
    ]);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().pc(), 0x0206);
    assert_eq!(vm.cpu().stack().len(), 1);

    vm.step().unwrap(); // V0 = 5
    vm.step().unwrap(); // return -> PC = 0x0202
    assert_eq!(vm.cpu().stack().len(), 0);
    assert_eq!(vm.cpu().registers().pc(), 0x0202);

    vm.step().unwrap(); // V0 = 1
    vm.step().unwrap(); // V0 = 0x10
    assert_eq!(vm.cpu().registers().get(0x0), 0x10);
    assert_eq!(vm.cpu().registers().pc(), 0x0206);
}

#[test]
fn seventeen_nested_calls_overflow_the_stack() {
    let mut vm = machine(&[0x2200, 0x0000]);
    for _ in 0..16 {
        vm.step().unwrap();
    }
    assert_eq!(vm.step(), Err(Chip8Error::StackOverflow));
}

#[test]
fn jump_offset_v0_adds_v0_to_target() {
    let mut vm = machine(&[0x6010, 0xB210]);
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().pc(), 0x0220);
}

#[test]
fn jump_offset_v0_wraps_within_the_12_bit_address_space() {
    let mut vm = machine(&[0x60FF, 0xBFFF]);
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().pc(), 0x00FE);
}

// ---------------------------------------------------------------------------
// Skips
// ---------------------------------------------------------------------------

#[test]
fn skip_eq_vx_byte_skips_next_instruction_when_equal() {
    let mut vm = machine(&[
        0x6105, // V1 = 5
        0x3105, // skip next if V1 == 5
        0x6001, // V0 = 1 (skipped)
        0x6002, // V0 = 2
    ]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x02);
}

#[test]
fn skip_eq_vx_byte_does_not_skip_when_different() {
    let mut vm = machine(&[
        0x6105, // V1 = 5
        0x3106, // skip next if V1 == 6 (false)
        0x6001, // V0 = 1 (executed)
        0x6002, // V0 = 2
    ]);
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x02);
}

#[test]
fn skip_ne_vx_byte_skips_next_instruction_when_different() {
    let mut vm = machine(&[
        0x6105, // V1 = 5
        0x4106, // skip next if V1 != 6 (true)
        0x6001, // V0 = 1 (skipped)
        0x6002, // V0 = 2
    ]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x02);
}

#[test]
fn skip_eq_vx_vy_skips_when_registers_equal() {
    let mut vm = machine(&[
        0x6105, // V1 = 5
        0x6205, // V2 = 5
        0x5120, // skip next if V1 == V2
        0x6001, // V0 = 1 (skipped)
        0x6002, // V0 = 2
    ]);
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x02);
}

#[test]
fn skip_ne_vx_vy_skips_when_registers_differ() {
    let mut vm = machine(&[
        0x6105, // V1 = 5
        0x6206, // V2 = 6
        0x9120, // skip next if V1 != V2
        0x6001, // V0 = 1 (skipped)
        0x6002, // V0 = 2
    ]);
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x02);
}

// ---------------------------------------------------------------------------
// Immediate data manipulation
// ---------------------------------------------------------------------------

#[test]
fn set_vx_byte_and_add_vx_byte() {
    let mut vm = machine(&[0x6A7F, 0x7A21]);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().get(0xA), 0x7F);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().get(0xA), 0xA0);
}

#[test]
fn add_vx_byte_wraps_around() {
    let mut vm = machine(&[0x6BFF, 0x7B01]);
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0xB), 0x00);
}

// ---------------------------------------------------------------------------
// Register operations
// ---------------------------------------------------------------------------

#[test]
fn set_vx_vy_copies_y_into_x() {
    let mut vm = machine(&[0x61AB, 0x8010]);
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0xAB);
}

#[test]
fn or_vx_vy_resets_vf() {
    let mut vm = machine(&[0x6F80, 0x60F0, 0x610F, 0x8011]);
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0xFF);
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

#[test]
fn and_vx_vy_resets_vf() {
    let mut vm = machine(&[0x6F80, 0x60FF, 0x610F, 0x8012]);
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x0F);
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

#[test]
fn xor_vx_vy_resets_vf() {
    let mut vm = machine(&[0x6F80, 0x60F0, 0x610F, 0x8013]);
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0xFF);
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

#[test]
fn add_vx_vy_sets_carry_flag_on_overflow() {
    let mut vm = machine(&[0x60FF, 0x6101, 0x8014]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x00);
    assert_eq!(vm.cpu().registers().vf(), 0x01);
}

#[test]
fn add_vx_vy_clears_carry_flag_without_overflow() {
    let mut vm = machine(&[0x6001, 0x6102, 0x8014]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x03);
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

#[test]
fn sub_vx_vy_sets_borrow_when_x_is_less_than_y() {
    let mut vm = machine(&[0x6001, 0x6102, 0x8015]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0xFF);
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

#[test]
fn sub_vx_vy_clears_borrow_when_x_is_greater_or_equal() {
    let mut vm = machine(&[0x6005, 0x6102, 0x8015]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x03);
    assert_eq!(vm.cpu().registers().vf(), 0x01);
}

#[test]
fn sub_vy_vx_computes_y_minus_x() {
    let mut vm = machine(&[0x6002, 0x6105, 0x8017]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x03);
    assert_eq!(vm.cpu().registers().vf(), 0x01);
}

#[test]
fn sub_vy_vx_sets_borrow_when_y_is_less_than_x() {
    let mut vm = machine(&[0x6005, 0x6102, 0x8017]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0xFD);
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

// ---------------------------------------------------------------------------
// Shifts (quirk: operate on Vx, not Vy)
// ---------------------------------------------------------------------------

#[test]
fn shift_right_operates_on_vx_not_vy() {
    let mut vm = machine(&[
        0x6080, // V0 = 0x80
        0x6101, // V1 = 0x01
        0x8016, // V0 >>= 1
    ]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x40);
    assert_eq!(vm.cpu().registers().get(0x1), 0x01);
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

#[test]
fn shift_right_stores_lsb_in_vf() {
    let mut vm = machine(&[0x6001, 0x8016]);
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x00);
    assert_eq!(vm.cpu().registers().vf(), 0x01);
}

#[test]
fn shift_left_operates_on_vx_not_vy() {
    let mut vm = machine(&[
        0x6080, // V0 = 0x80
        0x61FF, // V1 = 0xFF
        0x801E, // V0 <<= 1
    ]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x00);
    assert_eq!(vm.cpu().registers().get(0x1), 0xFF);
    assert_eq!(vm.cpu().registers().vf(), 0x01);
}

#[test]
fn shift_left_clears_vf_when_msb_is_zero() {
    let mut vm = machine(&[0x6040, 0x800E]);
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x80);
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

#[test]
fn shift_right_on_vf_stores_the_result_when_destination_is_vf() {
    let mut vm = machine(&[
        0x6F01, // VF = 0x01
        0x8FF6, // VF >>= VF (Vx == VF; the shifted result wins over the flag)
    ]);
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

#[test]
fn shift_left_on_vf_stores_the_result_when_destination_is_vf() {
    let mut vm = machine(&[
        0x6F80, // VF = 0x80
        0x8FFE, // VF <<= VF (Vx == VF; the shifted result wins over the flag)
    ]);
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

// ---------------------------------------------------------------------------
// Random
// ---------------------------------------------------------------------------

#[test]
fn random_masks_result_to_the_byte_constant() {
    let mut vm = machine(&[0xC50F]);
    vm.step().unwrap();
    let value = vm.cpu().registers().get(0x5);
    assert_eq!(value & 0xF0, 0);
    assert!(value <= 0x0F);
}

#[test]
fn random_with_zero_mask_is_always_zero() {
    let mut vm = machine(&[0xC600]);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().get(0x6), 0x00);
}

#[test]
fn random_is_deterministic_across_machines() {
    let mut first = machine(&[0xC50F, 0xC50F]);
    let mut second = machine(&[0xC50F, 0xC50F]);
    for _ in 0..2 {
        first.step().unwrap();
        second.step().unwrap();
    }
    assert_eq!(
        first.cpu().registers().get(0x5),
        second.cpu().registers().get(0x5)
    );
}

// ---------------------------------------------------------------------------
// Memory operations
// ---------------------------------------------------------------------------

#[test]
fn set_i_holds_a_12_bit_address() {
    let mut vm = machine(&[0xA3AB]);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().i(), 0x3AB);
}

#[test]
fn bcd_stores_hundreds_tens_and_ones() {
    let mut vm = machine(&[0x6115, 0xA300, 0xF133]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.memory().read(0x300).unwrap(), 0);
    assert_eq!(vm.memory().read(0x301).unwrap(), 2);
    assert_eq!(vm.memory().read(0x302).unwrap(), 1);
}

#[test]
fn bcd_of_255_is_two_five_five() {
    let mut vm = machine(&[0x60FF, 0xA300, 0xF033]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.memory().read(0x300).unwrap(), 2);
    assert_eq!(vm.memory().read(0x301).unwrap(), 5);
    assert_eq!(vm.memory().read(0x302).unwrap(), 5);
}

#[test]
fn bcd_leaves_vf_unchanged() {
    let mut vm = machine(&[0x60AB, 0x6F5A, 0xA300, 0xF033]);
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().vf(), 0x5A);
    assert_eq!(vm.memory().read(0x301).unwrap(), 7);
}

#[test]
fn store_registers_writes_v0_through_vx_at_i() {
    let mut vm = machine(&[0x6011, 0x6122, 0x6233, 0xA300, 0xF255]);
    for _ in 0..5 {
        vm.step().unwrap();
    }
    assert_eq!(vm.memory().read(0x300).unwrap(), 0x11);
    assert_eq!(vm.memory().read(0x301).unwrap(), 0x22);
    assert_eq!(vm.memory().read(0x302).unwrap(), 0x33);
}

#[test]
fn store_registers_leaves_i_unchanged() {
    let mut vm = machine(&[0x6001, 0xA300, 0xF055]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().i(), 0x300);
}

#[test]
fn load_registers_reads_v0_through_vx_from_i() {
    let mut vm = machine(&[0xA300, 0xF265]);
    for (offset, value) in [(0, 0xAA), (1, 0xBB), (2, 0xCC)] {
        vm.memory_mut().write(0x300 + offset, value).unwrap();
    }
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0xAA);
    assert_eq!(vm.cpu().registers().get(0x1), 0xBB);
    assert_eq!(vm.cpu().registers().get(0x2), 0xCC);
}

#[test]
fn load_registers_leaves_i_unchanged() {
    let mut vm = machine(&[0xA300, 0xF065]);
    vm.memory_mut().write(0x300, 0x42).unwrap();
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x42);
    assert_eq!(vm.cpu().registers().i(), 0x300);
}

#[test]
fn set_font_points_i_at_the_glyph_address() {
    let mut vm = machine(&[0x6103, 0xF129]);
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().i(), 0x000F);
}

// ---------------------------------------------------------------------------
// Timers
// ---------------------------------------------------------------------------

#[test]
fn get_delay_reads_the_delay_timer() {
    let mut vm = machine(&[0x610A, 0xF115, 0xF007]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x0A);
}

#[test]
fn set_sound_loads_the_sound_timer_from_vx() {
    let mut vm = machine(&[0x610F, 0xF118]);
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.timers().sound(), 0x0F);
}

#[test]
fn timers_count_down_only_via_external_ticks() {
    let mut vm = machine(&[0x6103, 0xF115]);
    for _ in 0..2 {
        vm.step().unwrap();
    }
    assert_eq!(vm.timers().delay(), 3);
    vm.tick();
    assert_eq!(vm.timers().delay(), 2);
    vm.tick();
    assert_eq!(vm.timers().delay(), 1);
    vm.tick();
    assert_eq!(vm.timers().delay(), 0);
    vm.tick();
    assert_eq!(vm.timers().delay(), 0);
}

#[test]
fn program_loops_until_the_delay_timer_hits_zero() {
    let mut vm = machine(&[
        0x6103, // V1 = 3
        0xF115, // delay = V1
        0xF107, // V0 = delay
        0x3000, // skip next if V0 == 0
        0x1204, // jump back to 0x204
        0x60FF, // V0 = 0xFF (reached only after the timer runs out)
    ]);
    vm.step().unwrap();
    vm.step().unwrap();
    let mut spins = 0;
    while vm.cpu().registers().pc() != 0x020A {
        vm.step().unwrap();
        if vm.cpu().registers().pc() != 0x020A {
            vm.tick();
        }
        spins += 1;
        assert!(spins < 100, "timer loop did not terminate");
    }
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().get(0x0), 0xFF);
}

// ---------------------------------------------------------------------------
// Index register
// ---------------------------------------------------------------------------

#[test]
fn add_to_i_leaves_vf_unchanged_within_the_address_space() {
    let mut vm = machine(&[0x6F5A, 0xA0F0, 0x610F, 0xF11E]);
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().i(), 0x0FF);
    assert_eq!(vm.cpu().registers().vf(), 0x5A);
}

#[test]
fn add_to_i_leaves_vf_unchanged_when_i_exceeds_0xfff() {
    let mut vm = machine(&[0x6F5A, 0xAFFF, 0x6101, 0xF11E]);
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().i(), 0x1000);
    assert_eq!(vm.cpu().registers().vf(), 0x5A);
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[test]
fn invalid_opcode_stops_the_machine() {
    let mut vm = machine(&[0x8AB8]);
    assert_eq!(vm.step(), Err(Chip8Error::InvalidOpcode(0x8AB8)));
}

#[test]
fn fetch_at_the_end_of_memory_errors() {
    let mut vm = machine(&[0x1FFF]);
    vm.step().unwrap();
    assert_eq!(vm.step(), Err(Chip8Error::MemoryOutOfBounds(0x0FFF)));
}

#[test]
fn store_registers_past_memory_errors() {
    let mut vm = machine(&[0xAFFF, 0x6011, 0x6122, 0xF155]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.step(), Err(Chip8Error::MemoryOutOfBounds(0x1000)));
}

// ---------------------------------------------------------------------------
// Display
// ---------------------------------------------------------------------------

#[test]
fn clear_display_clears_the_framebuffer() {
    let mut vm = machine(&[0x00E0]);
    // Seed a pixel via the draw path, then clear the display.
    vm.memory_mut().write(0x300, 0x80).unwrap();
    vm.step().unwrap();
    vm.step().unwrap();
    assert!(vm.display().is_blank());
}

#[test]
fn draw_sprite_writes_pixels_and_sets_vf_clean() {
    let mut vm = machine(&[0x6000, 0xA300, 0xD011]);
    vm.memory_mut().write(0x300, 0xF0).unwrap();
    for _ in 0..3 {
        vm.step().unwrap();
    }
    for x in 0..4 {
        assert!(vm.display().pixel(x, 0));
    }
    for x in 4..8 {
        assert!(!vm.display().pixel(x, 0));
    }
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

#[test]
fn draw_sprite_overlap_flips_pixel_and_sets_vf() {
    // Draw a sprite twice without clearing in between; the second draw flips
    // the pixel off and sets VF.
    let mut vm = machine(&[
        0x6000, // V0 = 0 (x)
        0x6100, // V1 = 0 (y)
        0xA300, // I = 0x300
        0xD015, // draw 1 row (pixel on, VF = 0)
        0xD015, // draw again (pixel off, VF = 1)
        0xD015, // draw a third time (pixel back on, VF = 0)
    ]);
    vm.memory_mut().write(0x300, 0x80).unwrap();
    for _ in 0..5 {
        vm.step().unwrap();
    }
    assert!(!vm.display().pixel(0, 0));
    assert_eq!(vm.cpu().registers().vf(), 0x01);
    // Restore the pixel with a third draw to leave the display consistent.
    vm.step().unwrap();
    assert!(vm.display().pixel(0, 0));
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

#[test]
fn draw_sprite_clips_at_the_right_edge() {
    let mut vm = machine(&[
        0x603F, // V0 = 0x3F (x = 63)
        0x6100, // V1 = 0 (y)
        0xA300, // I = 0x300
        0xD012, // draw 2-pixel sprite: bit7 at x=63, bit6 clips off-screen
    ]);
    vm.memory_mut().write(0x300, 0xC0).unwrap();
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert!(vm.display().pixel(63, 0));
    assert!(!vm.display().pixel(0, 0));
}

#[test]
fn draw_sprite_rows_beyond_the_end_of_memory_draw_blank() {
    // I = 0x0FFF with a 2-row sprite: row 0 reads the byte at 0x0FFF, row 1
    // is at 0x1000, just past the 4096-byte address space, and draws blank.
    let mut vm = machine(&[
        0x6000, // V0 = 0 (x)
        0x6100, // V1 = 0 (y)
        0xAFFF, // I = 0x0FFF
        0xD012, // draw 2 rows starting at 0x0FFF
    ]);
    vm.memory_mut().write(0x0FFF, 0x80).unwrap();
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert!(vm.display().pixel(0, 0));
    assert!(!vm.display().pixel(0, 1));
    assert_eq!(vm.cpu().registers().vf(), 0x00);
}

#[test]
fn draw_sprite_with_i_past_the_end_of_memory_draws_nothing_and_stays_total() {
    // I = 0x1000 (moved past 0x0FFF via FX1E): the sprite row is outside the
    // address space, so the draw reads as blank and does not error.
    let mut vm = machine(&[
        0x6000, // V0 = 0 (x)
        0x6101, // V1 = 1
        0xAFFF, // I = 0x0FFF
        0xF11E, // I += V1 -> 0x1000
        0xD011, // draw 1 row starting at 0x1000
    ]);
    for _ in 0..5 {
        vm.step().unwrap();
    }
    assert!(vm.display().is_blank());
    assert_eq!(vm.cpu().registers().vf(), 0x00);
    assert_eq!(vm.cpu().registers().i(), 0x1000);
}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

#[test]
fn skip_if_key_skips_next_instruction_when_key_is_down() {
    let mut vm = machine(&[
        0x6105, // V1 = 5
        0xE19E, // skip next if key V1 (5) is pressed
        0x6001, // V0 = 1 (skipped)
        0x6002, // V0 = 2
    ]);
    vm.press_key(0x5);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x02);
}

#[test]
fn skip_if_key_does_not_skip_when_key_is_up() {
    let mut vm = machine(&[
        0x6105, // V1 = 5
        0xE19E, // skip next if key V1 (5) is pressed (false)
        0x6001, // V0 = 1 (executed)
        0x6002, // V0 = 2
    ]);
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x02);
}

#[test]
fn skip_if_not_key_skips_next_instruction_when_key_is_up() {
    let mut vm = machine(&[
        0x6105, // V1 = 5
        0xE1A1, // skip next if key V1 (5) is NOT pressed
        0x6001, // V0 = 1 (skipped)
        0x6002, // V0 = 2
    ]);
    for _ in 0..3 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x02);
}

#[test]
fn skip_if_not_key_does_not_skip_when_key_is_down() {
    let mut vm = machine(&[
        0x6105, // V1 = 5
        0xE1A1, // skip next if key V1 (5) is NOT pressed (false)
        0x6001, // V0 = 1 (executed)
        0x6002, // V0 = 2
    ]);
    vm.press_key(0x5);
    for _ in 0..4 {
        vm.step().unwrap();
    }
    assert_eq!(vm.cpu().registers().get(0x0), 0x02);
}

#[test]
fn wait_key_with_key_already_pressed_stores_immediately() {
    let mut vm = machine(&[0x6000, 0xF00A]);
    vm.press_key(0x7);
    vm.step().unwrap(); // V0 = 0
    vm.step().unwrap(); // FX0A: stores 7 immediately
    assert_eq!(vm.cpu().registers().get(0x0), 0x07);
    assert!(!vm.waiting_for_key());
    assert_eq!(vm.cpu().registers().pc(), 0x0204);
}

#[test]
fn wait_key_pauses_until_a_key_is_pressed() {
    let mut vm = machine(&[0x6000, 0xF00A, 0x6011]);
    vm.step().unwrap(); // V0 = 0
    vm.step().unwrap(); // FX0A: no key yet -> machine waits
    assert!(vm.waiting_for_key());

    // Stepping while waiting and no key does nothing.
    vm.step().unwrap();
    assert!(vm.waiting_for_key());

    // Pressing a key resolves the wait on the next step.
    vm.press_key(0xA);
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().get(0x0), 0x0A);
    assert!(!vm.waiting_for_key());

    // Execution resumes after the FX0A instruction.
    vm.step().unwrap();
    assert_eq!(vm.cpu().registers().get(0x0), 0x11);
}

#[test]
fn wait_key_does_not_advance_pc_until_a_key_is_pressed() {
    let mut vm = machine(&[0xF10A, 0x6011]);
    vm.step().unwrap(); // FX0A: waits
    assert!(vm.waiting_for_key());
    assert_eq!(vm.cpu().registers().pc(), 0x0202);

    vm.step().unwrap(); // still waiting
    assert_eq!(vm.cpu().registers().pc(), 0x0202);

    vm.press_key(0x3);
    vm.step().unwrap();
    assert!(!vm.waiting_for_key());
    assert_eq!(vm.cpu().registers().get(0x1), 0x03);

    vm.step().unwrap(); // V0 = 0x11
    assert_eq!(vm.cpu().registers().get(0x0), 0x11);
}
