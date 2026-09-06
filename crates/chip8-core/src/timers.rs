//! CHIP-8 timers.
//!
//! Implements the two 8-bit countdown timers (delay and sound), both running at
//! 60 Hz. The core does not own a clock: a driver calls [`Timers::tick`] once
//! per 60 Hz frame. See `docs/architecture.md` §3.5.

/// The CHIP-8 delay and sound timers.
///
/// Both timers are 8-bit counters that count down to zero at 60 Hz. The delay
/// timer is used for program timing (`FX07`/`FX15`); while the sound timer is
/// non-zero the host is expected to produce a beep. Audio is a frontend
/// concern; the core only exposes the value.
#[derive(Debug, Default)]
pub struct Timers {
    delay: u8,
    sound: u8,
}

impl Timers {
    /// Creates a new `Timers` with both counters at zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the delay timer value.
    pub fn delay(&self) -> u8 {
        self.delay
    }

    /// Sets the delay timer value.
    pub fn set_delay(&mut self, value: u8) {
        self.delay = value;
    }

    /// Reads the sound timer value.
    pub fn sound(&self) -> u8 {
        self.sound
    }

    /// Sets the sound timer value.
    pub fn set_sound(&mut self, value: u8) {
        self.sound = value;
    }

    /// Advances both timers by one 60 Hz frame.
    ///
    /// Each non-zero counter is decremented by one; counters already at zero
    /// stay at zero (no underflow).
    pub fn tick(&mut self) {
        self.delay = self.delay.saturating_sub(1);
        self.sound = self.sound.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_timers_start_at_zero() {
        let timers = Timers::new();
        assert_eq!(timers.delay(), 0);
        assert_eq!(timers.sound(), 0);
    }

    #[test]
    fn delay_timer_load_and_read_back() {
        let mut timers = Timers::new();
        timers.set_delay(60);
        assert_eq!(timers.delay(), 60);
    }

    #[test]
    fn sound_timer_load_and_read_back() {
        let mut timers = Timers::new();
        timers.set_sound(0x1E);
        assert_eq!(timers.sound(), 0x1E);
    }

    #[test]
    fn tick_decrements_nonzero_timers_by_one() {
        let mut timers = Timers::new();
        timers.set_delay(3);
        timers.set_sound(2);
        timers.tick();
        assert_eq!(timers.delay(), 2);
        assert_eq!(timers.sound(), 1);
    }

    #[test]
    fn tick_counts_down_to_zero() {
        let mut timers = Timers::new();
        timers.set_delay(3);
        for _ in 0..3 {
            timers.tick();
        }
        assert_eq!(timers.delay(), 0);
    }

    #[test]
    fn tick_does_not_underflow_below_zero() {
        let mut timers = Timers::new();
        timers.tick();
        assert_eq!(timers.delay(), 0);
        assert_eq!(timers.sound(), 0);
    }

    #[test]
    fn tick_past_zero_keeps_timers_at_zero() {
        let mut timers = Timers::new();
        timers.set_delay(1);
        timers.set_sound(1);
        for _ in 0..5 {
            timers.tick();
        }
        assert_eq!(timers.delay(), 0);
        assert_eq!(timers.sound(), 0);
    }
}
