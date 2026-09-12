//! Smoke test that drives a real ROM through the public `Vm` API.
//!
//! Runs ZeroPong headless for a bounded instruction budget with a deterministic
//! key pattern (the keys the ROM polls), asserting only invariants that any
//! working machine must satisfy: every step succeeds, the program draws
//! something, and the PC never escapes the address space.

use chip8_core::Vm;

/// Path to the ROM relative to this crate's directory
/// (`crates/chip8-core/../../tests/roms`).
const ZERO_PONG_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/roms/ZeroPong [zeroZshadow, 2007].ch8"
);

/// Instruction budget for the bounded run.
const BUDGET: u32 = 10_000;

/// Keys ZeroPong polls via `EX9E`/`EXA1`: player A paddle (2/8), fire (A),
/// player B paddle (B/F).
const KEY_CYCLE: [u8; 5] = [0x2, 0x8, 0xA, 0xB, 0xF];

/// Steps each key is held before the driver switches to the next one.
const STEPS_PER_KEY: u32 = 200;

#[test]
fn zero_pong_runs_within_the_instruction_budget() {
    let rom_path = ZERO_PONG_PATH;
    let rom = std::fs::read(rom_path)
        .unwrap_or_else(|error| panic!("cannot read test ROM at {rom_path}: {error}"));

    let mut vm = Vm::new();
    vm.load_rom(&rom)
        .expect("zero_pong ROM should fit in memory");

    let mut drew_pixels = false;
    for index in 0..BUDGET {
        let slot = (index / STEPS_PER_KEY) as usize % KEY_CYCLE.len();
        let held = KEY_CYCLE[slot];
        let previous = KEY_CYCLE[(slot + KEY_CYCLE.len() - 1) % KEY_CYCLE.len()];
        vm.press_key(held);
        vm.release_key(previous);

        vm.step().expect("the machine should not halt mid-run");
        vm.tick();

        if !vm.display().is_blank() {
            drew_pixels = true;
        }
    }

    let pc = vm.cpu().registers().pc();
    assert!(
        pc < 0x1000,
        "program counter escaped the address space: {pc:#06X}"
    );
    assert!(
        drew_pixels,
        "ZeroPong never drew within {BUDGET} instructions"
    );
}
