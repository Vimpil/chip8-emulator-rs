//! CHIP-8 subroutine stack.
//!
//! A fixed-depth LIFO stack of 16-bit return addresses used by `CALL`/`RET`.
//! See `docs/architecture.md` §3.4 for the full specification.

use crate::error::Chip8Error;

/// Maximum number of return addresses the stack can hold.
pub const STACK_DEPTH: usize = 16;

/// The CHIP-8 call stack.
pub struct Stack {
    entries: [u16; STACK_DEPTH],
    sp: usize,
}

impl Stack {
    /// Creates an empty stack.
    pub fn new() -> Self {
        Self {
            entries: [0; STACK_DEPTH],
            sp: 0,
        }
    }

    /// Pushes a return address onto the stack.
    ///
    /// Returns [`Chip8Error::StackOverflow`] if the stack is already full.
    pub fn push(&mut self, value: u16) -> Result<(), Chip8Error> {
        if self.sp >= STACK_DEPTH {
            return Err(Chip8Error::StackOverflow);
        }
        self.entries[self.sp] = value;
        self.sp += 1;
        Ok(())
    }

    /// Pops the most recently pushed return address.
    ///
    /// Returns [`Chip8Error::StackUnderflow`] if the stack is empty.
    pub fn pop(&mut self) -> Result<u16, Chip8Error> {
        if self.sp == 0 {
            return Err(Chip8Error::StackUnderflow);
        }
        self.sp -= 1;
        Ok(self.entries[self.sp])
    }

    /// Returns the number of entries currently on the stack.
    pub fn len(&self) -> usize {
        self.sp
    }

    /// Returns `true` if the stack holds no entries.
    pub fn is_empty(&self) -> bool {
        self.sp == 0
    }

    /// Returns `true` if the stack has reached its maximum depth.
    pub fn is_full(&self) -> bool {
        self.sp == STACK_DEPTH
    }
}

impl Default for Stack {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_stack_is_empty() {
        let stack = Stack::new();
        assert!(stack.is_empty());
        assert!(!stack.is_full());
        assert_eq!(stack.len(), 0);
    }

    #[test]
    fn push_and_pop_in_lifo_order() {
        let mut stack = Stack::new();
        stack.push(0x0200).unwrap();
        stack.push(0x0300).unwrap();
        stack.push(0x0400).unwrap();
        assert_eq!(stack.len(), 3);

        assert_eq!(stack.pop().unwrap(), 0x0400);
        assert_eq!(stack.pop().unwrap(), 0x0300);
        assert_eq!(stack.pop().unwrap(), 0x0200);
        assert!(stack.is_empty());
    }

    #[test]
    fn push_to_depth_limit_succeeds() {
        let mut stack = Stack::new();
        for i in 0..STACK_DEPTH {
            stack.push(i as u16).unwrap();
        }
        assert!(stack.is_full());
        assert_eq!(stack.len(), STACK_DEPTH);
    }

    #[test]
    fn pushing_past_depth_limit_overflows() {
        let mut stack = Stack::new();
        for i in 0..STACK_DEPTH {
            stack.push(i as u16).unwrap();
        }
        assert_eq!(stack.push(0x0FFE), Err(Chip8Error::StackOverflow));
        assert!(stack.is_full());
    }

    #[test]
    fn popping_after_overflow_still_returns_last_value() {
        let mut stack = Stack::new();
        for i in 0..STACK_DEPTH {
            stack.push(i as u16).unwrap();
        }
        stack.push(0xFFFF).unwrap_err();
        assert_eq!(stack.pop().unwrap(), STACK_DEPTH as u16 - 1);
    }

    #[test]
    fn popping_empty_stack_underflows() {
        let mut stack = Stack::new();
        assert_eq!(stack.pop(), Err(Chip8Error::StackUnderflow));
        stack.push(0x0200).unwrap();
        stack.pop().unwrap();
        assert_eq!(stack.pop(), Err(Chip8Error::StackUnderflow));
    }

    #[test]
    fn reuse_after_drain_works() {
        let mut stack = Stack::new();
        stack.push(0x0200).unwrap();
        stack.push(0x0300).unwrap();
        stack.pop().unwrap();
        stack.pop().unwrap();
        stack.push(0x0ABC).unwrap();
        assert_eq!(stack.pop().unwrap(), 0x0ABC);
    }
}
