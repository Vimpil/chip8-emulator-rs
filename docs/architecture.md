# CHIP-8 Virtual Machine Specification

This document is the authoritative technical specification for the CHIP-8
emulator implemented in this workspace. It was written ahead of implementation
so that all behavior could be pinned down and tested; it is now updated to
describe the behavior the code actually implements. It follows the original
CHIP-8 specification as published by Cowgod and later clarified by community
interpretations (COSMAC VIP behavior).

> **Status:** the classic CHIP-8 feature set is implemented and tested (memory,
> registers, stack, opcode decoder, CPU, timers, display, input) plus the CLI
> frontend. The behavior described below — including the pinned VIP quirks
> profile — reflects what the tests assert.

---

## 1. VM Overview

The emulator implements the classic CHIP-8 interpreter. It executes 16-bit
instructions at a fixed memory address, maintains 16 general-purpose registers,
an index register, a program counter, a call stack, two countdown timers, a
64x32 monochrome display, and a 16-key hex keypad.

The core crate (`chip8-core`) is a pure, synchronous state machine:

- No I/O happens inside the core.
- External systems (CLI, GUI, debugger) pump state into the machine (key
  presses, timer ticks) and read state out (display buffer, register values).
- The core never blocks; key-wait instructions are represented as a distinct
  machine state the driver must resolve.

Key design decision: the machine exposes its internal state for observability
(registers, stack, timers, framebuffer) so a future debugger can attach without
modifying the core.

---

## 2. Memory Model

| Property | Value |
|---|---|
| Total memory size | 4096 bytes (0x0000 – 0x0FFF) |
| Interpreter / reserved area | 0x0000 – 0x01FF (512 bytes) |
| Program (ROM) load start | 0x0200 |
| Usable program space | 0x0200 – 0x0FFF (3584 bytes) |
| Font data location | 0x0000 – 0x004F (80 bytes, 5 bytes per glyph) |
| Word size | 1 byte |
| Endianness | Big-endian (instructions are two bytes, high byte first) |

### Memory layout diagram

```
0x0000 ┌────────────────────────────┐
       │  Font set (80 bytes)        │  digits 0x0..0xF, 5 bytes each
0x004F ├────────────────────────────┤
       │  Reserved (unused)          │
0x01FF ├────────────────────────────┤
0x0200 │  ROM / program code         │  ← PC starts here
       │   ...                       │
0x0FFF └────────────────────────────┘
```

### ROM loading behavior

1. The interpreter/font area (`0x0000..=0x01FF`) is reserved: the ROM is **never**
   allowed to load into it.
2. A ROM is loaded at `0x0200` sequentially, byte by byte.
3. If a ROM is larger than 3584 bytes, loading fails with an error; the machine
   is not left in a partially-loaded state (load is all-or-nothing).
4. The font set is loaded at boot into `0x0000..=0x004F` and is read-only by
   convention (nothing prevents writes today, but the CPU never writes there).
5. Memory outside `0x0000..=0x0FFF` cannot be addressed; attempts to read/write
   out of range are an error surfaced to the caller. The one exception is sprite
   reading during `DXYN`, where rows outside the address space read as all-zero
   bytes instead of erroring (see §4).

---

## 3. CPU State

### 3.1 Registers

| Register | Size | Purpose |
|---|---|---|
| V0 – VF | 8 bits each (16 total) | General purpose |
| I (index) | 16 bits | Base address for memory operations |
| PC (program counter) | 16 bits | Address of the next instruction |

**VF (`V[0xF]`)** is dual-purpose:

- General-purpose register for normal use.
- **Flag register** written by specific instructions:
  - Arithmetic: carries/borrows.
  - Drawing: collision flag (`1` = collision erased pixels, `0` = clean draw).
  - BCD: flag is left unspecified after `FX33` in the original spec; we pin it
    to **unchanged** (documented, tested).

Instructions that use VF as a flag leave the register overwritten by the flag
value.

When the instruction's **destination register is VF itself** (`8XY4`/`8XY5`/
`8XY7`/`8XY6`/`8XYE` with `X = 0xF`), the flag is computed from the original
operand values and the **operation result is stored into VF last, so it wins**
over the flag byte. This matches the Timendus suite: the flags ROM derives
displayed values from `ADD VF, Vy` / `SUB VF, Vy` / `SHR VF, VF` and expects
the arithmetic/shift result to persist in VF (e.g. `ADD VF, V1` with
`VF = 0x14`, `V1 = 0x0F` leaves `VF = 0x23`, not the carry `0`).

Selected original-COSMAC-VIP flag behavior, pinned by tests:

- `FX1E` (add to I) leaves VF **unchanged** (the original VIP does not set VF;
  Cowgod's overflow flag is deliberately not implemented).
- `8XY1` / `8XY2` / `8XY3` (OR/AND/XOR) reset VF to `0`.
- `8XY6` / `8XYE` (shifts) write the shifted-out bit to VF. They operate on
  **Vx only**, not `Vy` — a deliberate deviation from interpreters that shift
  `Vy`, keeping shifts symmetrical with the other `8XYN` register operations.

### 3.2 Program counter

- **Initial value:** `0x0200` (start of ROM).
- **Increment rule:** after fetching an instruction, the PC advances by **2**
  bytes (one instruction).
- Jumps, calls, and returns overwrite the PC directly; the normal increment is
  applied **after** a jump instruction is fetched but the jump target replaces
  the incremented value.
- `SYS addr` (`0NNN`) is a no-op in modern implementations and does **not**
  alter the PC beyond the normal increment.

### 3.3 Index register

- **Purpose:** base address for memory load/store (`FX55`, `FX65`), sprite
  fetch (`DXYN`), and BCD conversion (`FX33`).
- **Size:** 16 bits; only the low 12 bits are valid for addressing within the
  4096-byte address space.

### 3.4 Stack

| Property | Value |
|---|---|
| Depth | 16 entries |
| Entry size | 16 bits (return address) |
| Behavior | LIFO, for `CALL` / `RET` |

- `CALL addr` (`2NNN`): push the address of the instruction **following** the
  call onto the stack, then jump to `addr`.
- `RET` (`00EE`): pop the return address and set the PC to it.
- **Overflow:** pushing onto a full stack is an error (surfaced to caller).
- **Underflow:** popping from an empty stack is an error (surfaced to caller).

### 3.5 Timers

| Timer | Size | Decrement rate |
|---|---|---|
| Delay | 8 bits | 60 Hz |
| Sound | 8 bits | 60 Hz |

- Both timers count down from their loaded value to zero at 60 Hz.
- The core does **not** own a clock. A driver calls a `tick`-style method once
  per 60 Hz frame; the timers decrement by 1 when non-zero.
- Delay timer: purely for program timing; blocks until zero via
  `FX07`/`FX15`.
- Sound timer: when non-zero, the host is expected to produce a beep. The core
  only exposes the value; audio is a frontend concern.

---

## 4. Display

| Property | Value |
|---|---|
| Resolution | 64 x 32 pixels |
| Pixel depth | 1 bit (on/off) |
| Frame buffer size | 256 bytes (64 x 32 / 8) |
| Memory layout | Row-major; bit 7 = leftmost pixel of a byte |

### Drawing rules (`DXYN`)

1. A sprite is `N` bytes fetched from memory starting at address `I`.
2. Each sprite byte encodes 8 horizontal pixels (bit 7 = leftmost).
3. The sprite is drawn at `(Vx, Vy)`, scaled to the display (one pixel per
   sprite pixel — no doubling).
4. Pixels are combined with the existing frame using **XOR**:
   - `pixel_new = pixel_old XOR pixel_sprite`.
5. If a sprite pixel that is `1` flips an already-set pixel to `0`, a
   **collision** occurred.
6. The starting coordinates wrap into the display before drawing:
   `x = Vx % 64`, `y = Vy % 32`.
7. Sprite pixels that fall beyond the right or bottom edge are **clipped** (not
   drawn, not counted as collisions), matching the original COSMAC VIP.
8. Sprite rows whose address falls outside `0x0000..=0x0FFF` read as all-zero
   bytes (blank rows); `DXYN` never fails on such rows. The address `I + row`
   is not masked, so a sum that rolls over a 16-bit address is also blank
   rather than reading wrapped low memory.

### Collision behavior

- VF is set to `1` if any drawn pixels were cleared (collision), `0` otherwise.
- **Clip:** sprites that exceed the right or bottom edge are clipped at the
  display boundary (off-screen pixels are skipped), matching the original
  COSMAC VIP. This is pinned by tests.

---

## 5. Input

| Property | Value |
|---|---|
| Keys | 16 hex keys: `0`–`9`, `A`–`F` |
| Mapping | `0`–`9` → `0`–`9`; `10`–`15` → `A`–`F` |
| State model | Pressed/released; each key has a boolean "down" state |
| Quirk | `FX0A` stores the lowest currently pressed key; no "last pressed" key is tracked |

### Key state model

- The core holds a 16-bit mask or 16 booleans representing key-down state.
- A key remains "down" until explicitly released; the core does not debounce.
- `SKP` / `SKNP` (`EX9E`, `EXA1`) read the current state synchronously.
- `LD Vx, K` (`FX0A`) waits for a key press. Since the core is non-blocking,
  this is modeled as a machine **state** (`WaitingForKey`), not a busy loop.
  When a key is pressed, the machine consumes the press, stores the key in `Vx`,
  and resumes.

---

## 6. Opcode Architecture

All opcodes below are implemented in `chip8-core`. This section defines the
categories and the decode strategy.

### 6.1 Categories

| Category | Opcodes | Effect |
|---|---|---|
| **System** | `00E0` clear display, `00EE` return, `0NNN` SYS (no-op) | Display clear, stack return, legacy call |
| **Jumps / calls** | `1NNN` jump, `2NNN` call, `BNNN` jump + V0 | Flow control |
| **Arithmetic** | `3XNN`–`4XNN` skip, `6XNN` set, `7XNN` add, `8XY0`–`8XYE` register ops, `FX1E` add to I | Data manipulation |
| **Bit operations** | `8XY1` OR, `8XY2` AND, `8XY3` XOR, `8XY6` shift, `8XYE` shift | Logic ops reset VF; shifts are Vx-based and set VF to the shifted-out bit |
| **Memory** | `ANNN` set I, `FX55` store, `FX65` load, `FX33` BCD | Address register + memory transfer |
| **Drawing** | `DXYN` draw sprite | Framebuffer write + collision |
| **Timers** | `FX07` get delay, `FX15` set delay, `FX18` set sound | Timer access |
| **Input** | `EX9E` skip if key, `EXA1` skip if not key, `FX0A` wait for key | Keypad access |

### 6.2 Decode strategy

- Instructions are 16-bit big-endian words.
- Decoding is a pure function `word -> Opcode` with no side effects, which makes
  it trivially unit-testable.
- The opcode type stores the raw word plus decoded fields (nibbles, register
  indexes, addresses, constants) as typed values.
- Quirks (Vx-based shifts with the shifted-out bit in VF, `FX1E` leaving VF
  unchanged, `FX55`/`FX65`/`FX33` not incrementing I, sprite clipping) are
  documented **and** pinned by tests so the behavior set is explicit and
  versioned.

---

## 7. Testing Strategy

### 7.1 Unit tests (in-module `#[cfg(test)]`)

| Module | What is tested |
|---|---|
| `memory` | Read/write at boundaries (`0x000`, `0x1FF`, `0x200`, `0xFFF`), out-of-range errors, ROM load success / oversize failure, font data present |
| `registers` | Access and aliasing of V0–VF, VF flag behavior, index register bounds |
| `stack` | Push/pop LIFO order, full-stack overflow error, empty-stack underflow error, depth limit |
| `opcode` | Decode of every category: nibble extraction, register indexes, addresses, constants, unknown/illegal words |
| `timers` | Load/set/get, 60 Hz decrement to zero, no negative underflow |
| `display` | Pixel set/clear, XOR draw, collision flag, edge clipping, start-coordinate wrap |
| `input` | Key press/release state, skip-key evaluation, wait-for-key state |

### 7.2 Integration tests (`crates/chip8-core/tests/`)

- **ROM execution:** load small hand-crafted ROMs and assert final register /
  memory / display state after a bounded number of steps.
- **VM behavior:** end-to-end scenarios such as:
  - A ROM that clears the display.
  - A ROM that draws a sprite and reports collision.
  - A loop using a timer.
  - A subroutine call/return round trip.
- **Instruction-level programs:** one integration test per opcode category,
  run against a minimal "program" in memory.

### 7.3 Reference tests

- Known CHIP-8 test ROMs are used as reference inputs, acquired and pinned per
  `THIRD_PARTY_NOTICES.md`:
  - `tests/roms/test_opcode.ch8` (corax89, MIT) is committed and always
    available offline.
  - The Timendus CHIP-8 test suite (GPL-3.0) is fetched by
    `scripts/fetch_timendus.ps1` into the gitignored store
    `tests/roms/timendus/v4.2/`; the conformance tests consume it only when the
    pinned files are already present and skip gracefully otherwise, so
    `cargo test` never downloads and a fresh clone / CI needs no network.
- See `docs/reference-tests.md` for the scenario matrix and driver.

---

## 8. Component Responsibilities

| Component | Responsibilities |
|---|---|
| `Memory` | 4096-byte RAM, font data, ROM loading, bounds-checked read/write |
| `Registers` | V0–VF, index register, program counter |
| `Stack` | 16-entry LIFO return-address stack |
| `Opcode` | Raw word + typed decode; pure, testable |
| `Cpu` | Fetch/decode/execute loop; owns PC advancement; applies VF flags |
| `Timers` | Delay and sound counters, 60 Hz tick |
| `Display` | 64x32 frame buffer, XOR sprite drawing, collision |
| `Input` | 16-key state, skip/wait semantics |
| `Vm` | Composition root: wires CPU, memory, display, timers, input; exposes run/tick API and state accessors for debuggers |
| `Error` | Typed failures (bounds, stack, ROM size, illegal opcode) |

---

## 9. Implementation Order

Driven by test-first development; each step landed with its tests. Steps 1–11
are implemented; only the debugger/frontend layer remains unfinished.

1. `error` — define the typed error enum. *(done)*
2. `memory` — RAM, font set, ROM loading, bounds checks. *(done)*
3. `registers` — V0–VF, I, PC. *(done)*
4. `stack` — LIFO with overflow/underflow errors. *(done)*
5. `opcode` — word type + pure decoder. *(done)*
6. `timers` — countdown semantics. *(done)*
7. `display` — framebuffer + XOR draw + collision. *(done)*
8. `input` — key state + skip/wait. *(done)*
9. `cpu` — fetch/decode/execute with quirks pinned by tests. *(done)*
10. `vm` — composition + step/tick API. *(done)*
11. `chip8-cli` — ROM loading, terminal driver, and headless diagnostic mode. *(done)*
12. Debugger / frontend on top of the core.

---

## 10. Open Questions

Recorded separately in the task report; this document is the source of truth
for decisions once they are made.
