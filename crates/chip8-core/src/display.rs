//! CHIP-8 display.
//!
//! Implements the 64x32 monochrome framebuffer and sprite drawing with XOR
//! semantics and collision detection. See `docs/architecture.md` §4.

use crate::memory::MEMORY_SIZE;

/// Number of columns in the display.
pub const DISPLAY_WIDTH: usize = 64;

/// Number of rows in the display.
pub const DISPLAY_HEIGHT: usize = 32;

/// Size of the packed framebuffer in bytes (64 x 32 pixels / 8 bits per byte).
pub const FRAME_BUFFER_SIZE: usize = DISPLAY_WIDTH * DISPLAY_HEIGHT / 8;

/// The CHIP-8 framebuffer.
///
/// The buffer is packed row-major, one bit per pixel, with bit 7 of each byte
/// being the leftmost pixel of its 8-pixel group. Drawing sprites uses XOR and
/// reports whether any already-set pixel was flipped off.
pub struct Display {
    buffer: [u8; FRAME_BUFFER_SIZE],
}

impl Default for Display {
    fn default() -> Self {
        Self {
            buffer: [0; FRAME_BUFFER_SIZE],
        }
    }
}

impl Display {
    /// Creates a blank (all pixels off) display.
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears every pixel to off (the `00E0` instruction).
    pub fn clear(&mut self) {
        self.buffer = [0; FRAME_BUFFER_SIZE];
    }

    /// Reads the pixel at `(x, y)` (wrapping coordinates into range).
    pub fn pixel(&self, x: usize, y: usize) -> bool {
        let x = x % DISPLAY_WIDTH;
        let y = y % DISPLAY_HEIGHT;
        let byte = y * (DISPLAY_WIDTH / 8) + x / 8;
        let bit = 7 - (x % 8);
        (self.buffer[byte] >> bit) & 1 == 1
    }

    /// Writes a pixel at `(x, y)` (wrapping coordinates into range) on or off.
    pub fn set_pixel(&mut self, x: usize, y: usize, on: bool) {
        let x = x % DISPLAY_WIDTH;
        let y = y % DISPLAY_HEIGHT;
        let byte = y * (DISPLAY_WIDTH / 8) + x / 8;
        let bit = 7 - (x % 8);
        if on {
            self.buffer[byte] |= 1 << bit;
        } else {
            self.buffer[byte] &= !(1 << bit);
        }
    }

    /// Returns `true` if every pixel is off.
    pub fn is_blank(&self) -> bool {
        self.buffer.iter().all(|&byte| byte == 0)
    }

    /// Draws the `n`-byte sprite at memory address `i` onto the display at
    /// `(vx, vy)`.
    ///
    /// The starting coordinates wrap into the 64x32 display; sprite pixels that
    /// would fall beyond the right or bottom edges are clipped (not drawn).
    /// Sprite rows whose address falls outside the 4096-byte address space
    /// (including a 16-bit rollover of `i + row`) read as blank bytes and draw
    /// nothing. Pixels are combined with the existing frame using XOR. Returns
    /// `true` if a `1` sprite pixel flipped an already-set pixel to `0` (a
    /// collision).
    pub fn draw_sprite(
        &mut self,
        i: u16,
        n: u8,
        vx: u8,
        vy: u8,
        read_byte: impl Fn(u16) -> u8,
    ) -> bool {
        let start_x = vx as usize % DISPLAY_WIDTH;
        let start_y = vy as usize % DISPLAY_HEIGHT;
        let mut collision = false;
        for row in 0..n as usize {
            let y = start_y + row;
            if y >= DISPLAY_HEIGHT {
                continue;
            }
            let byte = match i.checked_add(row as u16) {
                Some(address) if (address as usize) < MEMORY_SIZE => read_byte(address),
                _ => 0,
            };
            for bit in 0..8 {
                let sprite_pixel = (byte >> (7 - bit)) & 1 == 1;
                if !sprite_pixel {
                    continue;
                }
                let x = start_x + bit;
                if x >= DISPLAY_WIDTH {
                    continue;
                }
                let was_set = self.pixel(x, y);
                let on = !was_set;
                self.set_pixel(x, y, on);
                if was_set {
                    collision = true;
                }
            }
        }
        collision
    }
}

impl std::fmt::Debug for Display {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Display")
            .field("width", &DISPLAY_WIDTH)
            .field("height", &DISPLAY_HEIGHT)
            .field("is_blank", &self.is_blank())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_display_is_blank() {
        let display = Display::new();
        assert!(display.is_blank());
        for y in 0..DISPLAY_HEIGHT {
            for x in 0..DISPLAY_WIDTH {
                assert!(!display.pixel(x, y));
            }
        }
    }

    #[test]
    fn set_pixel_and_read_back() {
        let mut display = Display::new();
        display.set_pixel(0, 0, true);
        assert!(display.pixel(0, 0));
        assert!(!display.is_blank());

        display.set_pixel(0, 0, false);
        assert!(!display.pixel(0, 0));
        assert!(display.is_blank());
    }

    #[test]
    fn set_pixel_per_byte_is_independent() {
        let mut display = Display::new();
        display.set_pixel(0, 0, true);
        display.set_pixel(7, 0, true);
        // Different bits of the same byte: both on, others stay off.
        assert!(display.pixel(0, 0));
        assert!(display.pixel(7, 0));
        assert!(!display.pixel(1, 0));
        assert!(!display.pixel(8, 0));
    }

    #[test]
    fn clear_turns_everything_off() {
        let mut display = Display::new();
        for y in 0..DISPLAY_HEIGHT {
            for x in 0..DISPLAY_WIDTH {
                display.set_pixel(x, y, y % 2 == 0);
            }
        }
        assert!(!display.is_blank());
        display.clear();
        assert!(display.is_blank());
    }

    #[test]
    fn pixel_access_wraps_coordinates() {
        let mut display = Display::new();
        display.set_pixel(DISPLAY_WIDTH, DISPLAY_HEIGHT, true);
        assert!(display.pixel(0, 0));
    }

    #[test]
    fn draw_sprite_sets_pixels_from_sprite_bytes() {
        // A single row: bits 7..=4 set => leftmost 4 pixels of row 0.
        let mut display = Display::new();
        let collision = display.draw_sprite(0, 1, 0, 0, |_| 0xF0);
        assert!(!collision);
        for x in 0..4 {
            assert!(display.pixel(x, 0));
        }
        for x in 4..8 {
            assert!(!display.pixel(x, 0));
        }
        for y in 1..DISPLAY_HEIGHT {
            assert!(!display.pixel(0, y));
        }
    }

    #[test]
    fn draw_sprite_multi_row_places_each_byte_on_its_own_row() {
        let mut display = Display::new();
        display.draw_sprite(0, 2, 0, 0, |addr| match addr {
            0 => 0x80,
            1 => 0x40,
            _ => 0,
        });
        assert!(display.pixel(0, 0));
        assert!(!display.pixel(1, 0));
        assert!(display.pixel(1, 1));
        assert!(!display.pixel(0, 1));
    }

    #[test]
    fn draw_sprite_xor_flips_existing_pixels() {
        let mut display = Display::new();
        display.set_pixel(0, 0, true);

        // Draw a sprite with a 1 at (0,0): it should flip the pixel off.
        let collision = display.draw_sprite(0, 1, 0, 0, |_| 0x80);
        assert!(collision);
        assert!(!display.pixel(0, 0));
    }

    #[test]
    fn draw_sprite_without_overlap_reports_no_collision() {
        let mut display = Display::new();
        display.set_pixel(0, 0, true);

        // Second row has no overlap with the existing pixel at (0,0).
        let collision = display.draw_sprite(0, 1, 0, 1, |_| 0x80);
        assert!(!collision);
    }

    #[test]
    fn draw_sprite_collision_when_any_pixel_flips_off() {
        let mut display = Display::new();
        display.set_pixel(0, 0, true);
        display.set_pixel(1, 0, true);

        // Overlap only on (0,0): still a collision because one pixel cleared.
        let collision = display.draw_sprite(0, 1, 0, 0, |_| 0xC0);
        assert!(collision);
    }

    #[test]
    fn draw_sprite_clips_at_the_right_edge() {
        let mut display = Display::new();
        // vx = 63, a 2-pixel sprite: bit7 lands at x=63, bit6 is clipped.
        display.draw_sprite(0, 1, 63, 0, |_| 0xC0);
        assert!(display.pixel(63, 0));
        assert!(!display.pixel(0, 0));
    }

    #[test]
    fn draw_sprite_clips_at_the_bottom_edge() {
        let mut display = Display::new();
        // vy = 31, a 2-row sprite: row 0 at y=31, row 1 is clipped.
        display.draw_sprite(0, 2, 0, 31, |addr| if addr == 0 { 0x80 } else { 0x40 });
        assert!(display.pixel(0, 31));
        assert!(!display.pixel(1, 0));
    }

    #[test]
    fn draw_sprite_start_coordinates_wrap_into_the_display() {
        let mut display = Display::new();
        // vx = 64 wraps to x = 0, vy = 32 wraps to y = 0 before drawing.
        display.draw_sprite(0, 1, 64, 32, |_| 0xF0);
        for x in 0..4 {
            assert!(display.pixel(x, 0));
        }
        for x in 4..8 {
            assert!(!display.pixel(x, 0));
        }
    }

    #[test]
    fn draw_sprite_reads_rows_outside_the_address_space_as_blank() {
        // A sprite straddling the end of the 4 KiB address space: the in-range
        // row reads its byte, the out-of-range row is blank.
        let mut display = Display::new();
        display.draw_sprite(0x0FFF, 2, 0, 0, |_| 0xAA);
        assert!(display.pixel(0, 0));
        assert!(!display.pixel(0, 1));

        // A sprite starting past the end of the address space must never read
        // wrapped low-memory addresses, even when `i + row` overflows u16.
        let mut display = Display::new();
        display.draw_sprite(0xFFFF, 2, 0, 0, |_| 0xAA);
        assert!(display.is_blank());
    }
}
