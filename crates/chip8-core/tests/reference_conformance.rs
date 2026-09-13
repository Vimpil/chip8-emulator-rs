//! Deterministic headless conformance tests that drive real ROMs through the
//! public `Vm` API to a known quiescent state and compare the framebuffer
//! against golden arrays produced by an independent reference renderer.
//!
//! Oracular sources:
//!
//! - `scripts/reference_rom_render.py` is an independent CHIP-8 implementation
//!   mirroring the profile in `docs/architecture.md`. The goldens in
//!   `tests/goldens/` are generated from it (see
//!   `scripts/emit_reference_goldens.py`) and compare the Rust engine byte for
//!   byte against a second implementation running the exact same driver.
//! - Each scenario additionally asserts hand-derived marker pixels from the
//!   ROMs' own pass/fail glyphs, so a systematic bug shared by *both* engines
//!   (identical golden) would still trip the independent pixel assertions.
//! - Quiescence is pinned to exact program counters (and, where meaningful,
//!   instruction counts) so the ROMs are observed to run to their natural
//!   terminal state rather than to a stopwatch budget.
//!
//! The Timendus ROMs (`2-*`, `4-*`, `5-*`, `6-*`) live in the gitignored store
//! `tests/roms/timendus/v4.2/`. `1-chip8-logo`, `3-corax+`, `7-beep`, and
//! `8-scrolling` are not exercised: the first two are visually duplicated by
//! the IBM logo / corax89 tests, `7-beep` emits only audio, and `8-scrolling`
//! is Super-CHIP (out of scope). `3-corax+` is covered through the committed
//! corax89 `test_opcode.ch8` (same test + chipsuite).
//!
//! Deviations of the pinned profile from stock CHIP-8 behavior are asserted
//! EXPLICITLY as part of the quirks test, because the suite renders them as
//! failing rows: the memory test row (FX55/65/33 do not increment I) and the
//! shift row (shifting in place on VX). These are intentional, documented
//! choices in `docs/architecture.md`, not regressions.

mod goldens;

use chip8_core::Vm;
use goldens::{
    CORAX89_GOLDEN, FLAGS_GOLDEN, IBM_GOLDEN, KEYPAD_GOLDEN, LOGO_GOLDEN, QUIRKS_GOLDEN,
};

/// Path to the Timendus v4.2 store (gitignored; see `scripts/fetch_timendus.ps1`).
const TIMENDUS_V42: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/roms/timendus/v4.2/"
);

/// Path to the committed corax89 opcode-test ROM.
const CORAX89_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/roms/test_opcode.ch8"
);

/// Cadence used to drive the 60 Hz timers for the timing-sensitive ROMs:
/// one `tick()` per this many instructions. Kept identical to the reference
/// renderer's `run_until_waiting` block size.
const TICK_EVERY: u32 = 300;

/// Reads a committed ROM, panicking with a repair hint if it is missing.
///
/// Committed ROMs are checked into the repository, so a missing file means a
/// broken checkout. (The fetched Timendus ROMs are handled separately by
/// [`timendus_machine`], which skips rather than panics.)
fn read_rom(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|error| {
        panic!("cannot read committed test ROM at {path}: {error}\n(this file is checked into the repository; re-checkout or restore it)")
    })
}

/// Builds a machine with the given committed ROM loaded.
fn machine(path: &str) -> Vm {
    let rom = read_rom(path);
    let mut vm = Vm::new();
    vm.load_rom(&rom)
        .expect("test ROM should fit in the program region");
    vm
}

/// Loads a Timendus store ROM, returning `None` (so the test can skip) when
/// the gitignored store is absent. `cargo test` must pass offline on a fresh
/// clone and under CI: the GPL suite is fetched separately with
/// `scripts/fetch_timendus.ps1` and is never downloaded by the tests.
///
/// The platform byte at `0x01FF` seeds the suite's menu dispatch for the
/// ROMs that present one.
fn timendus_machine(name: &str, platform: Option<u8>) -> Option<Vm> {
    let path = format!("{TIMENDUS_V42}/{name}");
    let rom = std::fs::read(&path).ok()?;
    let mut vm = Vm::new();
    vm.load_rom(&rom)
        .expect("test ROM should fit in the program region");
    if let Some(platform) = platform {
        vm.memory_mut()
            .write(0x01FF, platform)
            .expect("menu byte lives inside the address space");
    }
    Some(vm)
}

/// Skips a test whose Timendus ROM is not present in the local store.
fn skip_if_store_absent() {
    eprintln!(
        "skipping: Timendus store not present; fetch once with:\n    \
         powershell -ExecutionPolicy Bypass -File scripts/fetch_timendus.ps1"
    );
}

/// Steps the machine `count` instructions.
fn run_steps(vm: &mut Vm, count: u32) {
    for _ in 0..count {
        vm.step()
            .expect("machine halted unexpectedly during the run");
    }
}

/// Steps until the program counter reaches `target`, returning the step count.
fn run_until_pc(vm: &mut Vm, target: u16, budget: u32) -> u32 {
    let mut steps = 0;
    while vm.cpu().registers().pc() != target {
        vm.step()
            .expect("machine halted unexpectedly during the run");
        steps += 1;
        assert!(
            steps <= budget,
            "never reached {target:#06X} within {budget} instructions"
        );
    }
    steps
}

/// Steps in blocks of `block` instructions, ticking the timers once per full
/// block, until an `FX0A` waits for a key. Mirrors the reference renderer's
/// same-name driver exactly: no tick is emitted for the partial block that
/// reaches the wait.
fn run_until_waiting(vm: &mut Vm, block: u32, budget: u32) -> u32 {
    let mut steps = 0;
    while steps < budget {
        for _ in 0..block {
            vm.step()
                .expect("machine halted unexpectedly during the run");
            steps += 1;
            if vm.waiting_for_key() {
                return steps;
            }
        }
        vm.tick();
    }
    panic!("machine never waited for a key within {budget} instructions");
}

/// Asserts the machine's framebuffer equals the golden, reporting the first
/// pixel that differs.
fn assert_frame_eq(vm: &Vm, golden: &[u8; 256]) {
    for y in 0..32u8 {
        for x in 0..64u8 {
            let packed = golden[y as usize * 8 + x as usize / 8];
            let expected = (packed >> (7 - (x % 8))) & 1 == 1;
            assert_eq!(
                vm.display().pixel(x as usize, y as usize),
                expected,
                "pixel mismatch at ({x}, {y})"
            );
        }
    }
}

fn pixel(vm: &Vm, x: usize, y: usize) -> bool {
    vm.display().pixel(x, y)
}

fn registers(vm: &Vm) -> u16 {
    vm.cpu().registers().pc()
}

/// corax89's pass glyph [EA AC AA EA] differs from its fail glyph [CE AA AA AE]
/// at (col+2, row), (col+5, row+1), and (col+1, row+3). Every marker in the
/// test matrix is drawn with the pass glyph on this profile, so those three
/// pixels must be set at every marker slot.
const CORAX89_MARKER_TRIPLE: [[usize; 2]; 3] = [[2, 0], [5, 1], [1, 3]];

#[test]
fn corax89_opcode_test_reaches_its_terminal_matching_reference() {
    let mut vm = machine(CORAX89_PATH);

    // The ROM self-terminates: `03DC: JP 3DC` (infinite loop).
    let steps = run_until_pc(&mut vm, 0x03DC, 100_000);
    assert_eq!(
        steps, 202,
        "instruction count differs from the reference run"
    );
    assert_eq!(registers(&vm), 0x03DC);

    assert_frame_eq(&vm, &CORAX89_GOLDEN);

    // Hand-derived marker pixels: every test succeeded, so every pass-glyph
    // discriminator pixel must be lit in every marker slot.
    for col in [0x0Ausize, 0x20] {
        for row in [1usize, 6, 0x0B, 0x10, 0x15, 0x1A] {
            for [dx, dy] in CORAX89_MARKER_TRIPLE {
                assert!(
                    pixel(&vm, col + dx, row + dy),
                    "pass marker at ({col:#X}, {row:#X}) shows a fail discriminator pixel"
                );
            }
        }
    }
}

#[test]
fn chip8_logo_matches_reference() {
    let Some(mut vm) = timendus_machine("1-chip8-logo.ch8", None) else {
        skip_if_store_absent();
        return;
    };

    // 39 instructions: CLS, 12 sprite triplets, then `024E: JP 24E`.
    run_steps(&mut vm, 39);
    assert_eq!(registers(&vm), 0x024E, "logo should park on its self-loop");
    assert_frame_eq(&vm, &LOGO_GOLDEN);
}

#[test]
fn ibm_logo_matches_reference() {
    let Some(mut vm) = timendus_machine("2-ibm-logo.ch8", None) else {
        skip_if_store_absent();
        return;
    };

    // 20 instructions to `0228: JP 228`.
    run_steps(&mut vm, 20);
    assert_eq!(
        registers(&vm),
        0x0228,
        "IBM logo should park on its self-loop"
    );
    assert_frame_eq(&vm, &IBM_GOLDEN);
}

#[test]
fn flags_results_match_reference() {
    let Some(mut vm) = timendus_machine("4-flags.ch8", None) else {
        skip_if_store_absent();
        return;
    };

    // Straight-line test whose terminal state is `0542: JP 542`.
    let steps = run_until_pc(&mut vm, 0x0542, 1_000_000);
    assert_eq!(
        steps, 945,
        "instruction count differs from the reference run"
    );
    assert_frame_eq(&vm, &FLAGS_GOLDEN);
}

/// (marker row, expected `ok` pixel at (59, row+1), expected `err2` pixel at
/// (61, row+2)). The `ok` pixel is a discriminator between the pass glyph
/// [A0 C0 80] and the fail glyph [A0 40 A0]; `err2` marks the draw-abort
/// failure mode.
const QUIRK_ROWS: [(usize, bool, bool); 6] = [
    (2, true, false),  // VF RESET: our AND/OR/XOR clear VF (chip-8 behavior)
    (7, false, true),  // MEMORY: FX55/65/33 do not advance I (deviation)
    (12, true, false), // DISP.WAIT: no collisions under the fixed cadence
    (17, true, false), // CLIPPING: sprites clip at the edges
    (22, false, true), // SHIFTING: VX in-place shift (deviation)
    (27, true, false), // JUMPING: BNNN uses V0
];

#[test]
fn quirks_results_match_reference_for_the_pinned_profile() {
    let Some(mut vm) = timendus_machine("5-quirks.ch8", Some(1)) else {
        skip_if_store_absent();
        return;
    };

    // CHIP-8 (menu cell 1): splash, fps measurement, tests, results screen,
    // then `0766: FX0A` parks the machine.
    let steps = run_until_waiting(&mut vm, TICK_EVERY, 5_000_000);
    assert!(vm.waiting_for_key(), "machine should end waiting for a key");
    assert_eq!(
        steps, 54_925,
        "instruction count differs from the reference run"
    );
    assert_eq!(registers(&vm), 0x0768, "parked inside the FX0A at 0x0766");

    // Scratchpad written by the suite: platform, DISP result, CLIP result,
    // memory-test scratch, clip-test scratch.
    let scratch = vm
        .memory()
        .read_bytes(0x0842, 8)
        .expect("scratch addresses are in range");
    assert_eq!(
        scratch,
        vec![0x01, 0x01, 0x01, 0x0B, 0x0C, 0x0D, 0x04, 0x05],
        "suite scratchpad differs from the reference run"
    );

    assert_frame_eq(&vm, &QUIRKS_GOLDEN);

    for (row, ok, err2) in QUIRK_ROWS {
        assert_eq!(
            pixel(&vm, 59, row + 1),
            ok,
            "marker at row {row:>2} shows the wrong pass/flag result"
        );
        assert_eq!(
            pixel(&vm, 61, row + 2),
            err2,
            "marker at row {row:>2} shows the wrong draw-abort flag"
        );
    }
}

#[test]
fn keypad_getkey_flow_matches_reference() {
    let Some(mut vm) = timendus_machine("6-keypad.ch8", Some(3)) else {
        skip_if_store_absent();
        return;
    };

    // GETKEY selected from the menu. The suite sets delay = 3, then waits for a
    // key at `03CC: FX0A` (PC parked at 0x03CE).
    let first = run_until_waiting(&mut vm, TICK_EVERY, 5_000_000);
    assert!(vm.waiting_for_key());
    assert_eq!(registers(&vm), 0x03CE, "first FX0A should be at 0x03CC");
    assert_eq!(
        first, 120,
        "instruction count differs from the reference run"
    );

    // Let the 3-frame delay elapse, press key 5 to resolve the wait, then
    // release it: control flows through `SE V1,DT` and `SKNP V0` to the
    // success path (ok flag glyph at (30,9) + "ALL GOOD").
    for _ in 0..3 {
        vm.tick();
    }
    vm.press_key(5);
    vm.step().expect("resolving FX0A cannot fail");
    assert!(!vm.waiting_for_key(), "key press should resolve the wait");
    assert_eq!(
        vm.cpu().registers().get(0x0),
        0x05,
        "FX0A should store key 5"
    );
    vm.release_key(5);
    vm.step()
        .expect("instruction after FX0A executes immediately");

    // Success screen rendered; terminal wait at `03EC: FX0A` (PC 0x03EE).
    let second = run_until_waiting(&mut vm, TICK_EVERY, 5_000_000);
    assert!(vm.waiting_for_key());
    assert_eq!(registers(&vm), 0x03EE, "terminal FX0A should be at 0x03EC");
    assert_eq!(
        second, 143,
        "instruction count differs from the reference run"
    );

    assert_frame_eq(&vm, &KEYPAD_GOLDEN);

    // Hand-derived getkey flag: ok glyph [A0 C0 80] at (30,9) - its (30,10)
    // pixel is set only for the ok glyph, and (32,11) only for the error glyph.
    assert!(pixel(&vm, 30, 10), "getkey should show the ok flag");
    assert!(!pixel(&vm, 32, 11), "getkey should not show the error flag");
}
