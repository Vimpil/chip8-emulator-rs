//! Integration tests for the keypad lifecycle driven through the public `Vm`
//! API only (`press_key`, `release_key`, `key_down`, `waiting_for_key`).

use chip8_core::Vm;

/// Builds a machine with the given program loaded at `0x0200`.
fn machine(program: &[u16]) -> Vm {
    let mut rom = Vec::with_capacity(program.len() * 2);
    for word in program {
        rom.extend_from_slice(&word.to_be_bytes());
    }
    let mut vm = Vm::new();
    vm.load_rom(&rom).unwrap();
    vm
}

#[test]
fn press_and_release_reflect_in_key_state_only() {
    let mut vm = Vm::new();
    assert!(!vm.key_down(0xA));

    vm.press_key(0xA);
    assert!(vm.key_down(0xA));

    vm.release_key(0xA);
    assert!(!vm.key_down(0xA));

    // A released key must not affect neighbouring keypad state.
    vm.press_key(0xA);
    assert!(!vm.key_down(0x9));
    assert!(!vm.key_down(0xB));
    vm.release_key(0xA);
}

#[test]
fn skip_if_key_fires_after_press_and_stops_after_release() {
    let mut vm = machine(&[
        0x6105, // V1 = 5
        0xE19E, // skip next if key V1 (5) is pressed
        0x6011, // V0 = 0x11 (skipped while key 5 is down)
        0xE19E, // skip next while key 5 is still down
        0x6022, // V0 = 0x22 (executed once key 5 is released)
    ]);

    vm.press_key(0x5);
    vm.step().unwrap(); // V1 = 5
    vm.step().unwrap(); // E19E skips the 0x6011
    assert_eq!(vm.cpu().registers().get(0x0), 0x00);

    vm.release_key(0x5);
    vm.step().unwrap(); // E19E no longer skips
    vm.step().unwrap(); // V0 = 0x22
    assert_eq!(vm.cpu().registers().get(0x0), 0x22);
}

#[test]
fn skip_if_not_key_resumes_after_release() {
    let mut vm = machine(&[
        0x6107, // V1 = 7
        0xE1A1, // skip next if key V1 (7) is NOT pressed
        0x6011, // V0 = 0x11 (executed while key 7 is down)
        0xE1A1, // skip next now that key 7 is released
        0x6022, // V0 = 0x22 (skipped)
    ]);

    vm.press_key(0x7);
    vm.step().unwrap(); // V1 = 7
    vm.step().unwrap(); // E1A1 does not skip (key down)
    vm.step().unwrap(); // V0 = 0x11
    assert_eq!(vm.cpu().registers().get(0x0), 0x11);

    vm.release_key(0x7);
    vm.step().unwrap(); // E1A1 skips the 0x6022 now that the key is up
    assert_eq!(vm.cpu().registers().get(0x0), 0x11);
}

#[test]
fn wait_key_lifecycle_via_public_api() {
    let mut vm = machine(&[0xF10A, 0x6011]); // wait for a key into V1; then V0 = 0x11

    vm.step().unwrap(); // FX0A with no key down -> machine waits
    assert!(vm.waiting_for_key());

    vm.press_key(0xD);
    vm.step().unwrap(); // pending wait resolves with key D
    assert!(!vm.waiting_for_key());
    assert_eq!(vm.cpu().registers().get(0x1), 0x0D);

    vm.release_key(0xD);
    assert!(!vm.key_down(0xD));

    vm.step().unwrap(); // V0 = 0x11
    assert_eq!(vm.cpu().registers().get(0x0), 0x11);
}
