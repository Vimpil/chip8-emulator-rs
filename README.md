# CHIP-8 Emulator in Rust

[![CI](https://github.com/Vimpil/chip8-emulator-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/Vimpil/chip8-emulator-rs/actions/workflows/ci.yml)

A CHIP-8 interpreter written test first, as a Cargo workspace: a core library with no dependencies and a terminal front end. 160 tests, including runs of real CHIP-8 test programs whose final screen is compared with a reference drawn by a separate Python renderer.

The output of the [corax89 opcode test program](THIRD_PARTY_NOTICES.md) on this emulator. Every `OK` is one checked instruction:

```text
 ### # #  ### # #      ### ###  ### # #     ###  ## ### # #
  ##  #   # # ##       # # ##   # # ##      ###  #  # # ##
   # # #  # # # #      # # #    # # # #     # #   # # # # #
 ### # #  ### # #      ### ###  ### # #     ###  #  ### # #

 # # # #  ### # #      ### ###  ### # #     ### ### ### # #
 ###  #   # # ##       ### # #  # # ##      ### #   # # ##
   # # #  # # # #      # # # #  # # # #     # # ### # # # #
   # # #  ### # #      ### ###  ### # #     ### ### ### # #

  ## # #  ### # #      ### ##   ### # #     ### ### ### # #
  #   #   # # ##       ###  #   # # ##      ### ##  # # ##
   # # #  # # # #      # #  #   # # # #     # # #   # # # #
  #  # #  ### # #      ### ###  ### # #     ### ### ### # #

 ### # #  ### # #      ### ###  ### # #     ###  ## ### # #
   #  #   # # ##       ###   #  # # ##      #    #  # # ##
   # # #  # # # #      # # ##   # # # #     ##    # # # # #
   # # #  ### # #      ### ###  ### # #     #    #  ### # #

 ### # #  ### # #      ### ###  ### # #     ### ### ### # #
 ###  #   # # ##       ###  ##  # # ##      #    ## # # ##
   # # #  # # # #      # #   #  # # # #     ##    # # # # #
 ### # #  ### # #      ### ###  ### # #     #   ### ### # #

  #  # #  ### # #      ### # #  ### # #     ##  # # ### # #
 # #  #   # # ##       ### ###  # # ##       #   #  # # ##
 ### # #  # # # #      # #   #  # # # #      #  # # # # # #
 # # # #  ### # #      ###   #  ### # #     ### # # ### # #
```

## Overview

The goal is to build a well-tested CHIP-8 virtual machine with:

- A platform-independent core crate (`chip8-core`) with no graphics or CLI
  dependencies.
- A thin CLI frontend (`chip8-cli`) that loads ROMs and runs the machine.
- Test-driven development: behavior is specified and verified through unit and
  integration tests, including conformance runs against real CHIP-8 test ROMs.

## Architecture

The workspace is split into two crates:

- **`crates/chip8-core`** — a `lib` crate containing the emulator core:
  CPU, opcode decoding, memory, registers, stack, display framebuffer, timers,
  input, and error types. It has no external dependencies.
- **`crates/chip8-cli`** — a `bin` crate that depends on `chip8-core` plus
  `crossterm` (terminal I/O). It loads ROM files and drives the core's
  execution, either interactively in the terminal or headlessly for
  diagnostics.

Planned frontend support (debugger / GUI) is kept separate from the core so the
core stays testable and dependency-free.

## Project Structure

```
chip8-emulator-rs/
├── Cargo.toml              # workspace manifest (resolver = "2")
├── rust-toolchain.toml     # pinned stable toolchain, rustfmt + clippy
├── crates/
│   ├── chip8-core/         # emulator core library
│   │   └── src/
│   │       ├── lib.rs      # module re-exports
│   │       ├── vm.rs       # top-level virtual machine
│   │       ├── cpu.rs      # CPU fetch/decode/execute
│   │       ├── opcode.rs   # opcode type
│   │       ├── memory.rs   # 4 KiB RAM + font data
│   │       ├── registers.rs
│   │       ├── stack.rs
│   │       ├── display.rs  # 64x32 framebuffer
│   │       ├── timers.rs   # delay/sound timers
│   │       ├── input.rs    # hex keypad
│   │       └── error.rs
│   └── chip8-cli/          # CLI frontend binary
│       └── src/main.rs
└── tests/                  # workspace-level integration tests
```

## Building

The project uses a stable Rust toolchain. Ensure
[rustup](https://rustup.rs/) is installed, then build the whole workspace:

```sh
cargo build --workspace
```

To build only the core library:

```sh
cargo build -p chip8-core
```

## Running the CLI

```sh
cargo run -p chip8-cli -- path/to/rom.ch8
```

The CLI renders the 64x32 display as a block grid in the terminal and polls a
QWERTY keypad mapped to the CHIP-8 hex keys:

| CHIP-8 | 1 | 2 | 3 | C | | 4 | 5 | 6 | D | | 7 | 8 | 9 | E | | A | 0 | B | F |
|--------|---|---|---|---|-|---|---|---|---|-|---|---|---|---|-|---|---|---|---|
| Keys   | 1 | 2 | 3 | 4 | | Q | W | E | R | | A | S | D | F | | Z | X | C | V |

Press **Esc** to quit.

### Headless diagnostic mode

Runs the machine without a terminal, printing the head and tail of a
per-instruction trace plus the final machine state (or the full trace to
`--log`) — useful for debugging ROM or emulator behavior without a real
terminal session:

```sh
cargo run -p chip8-cli -- --diagnostic path/to/rom.ch8 \
    [--max-instructions N] [--log trace.txt]
```

## Testing

```sh
cargo test --workspace
```

Run linting and formatting checks:

```sh
cargo clippy --workspace --all-targets
cargo fmt --check
```

## Reference ROMs

External CHIP-8 ROMs are used as reference inputs for conformance testing.
They are split into two categories (details in [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md)):

- **Committed (MIT):** `tests/roms/test_opcode.ch8`, the corax89 opcode test
  ROM, is committed with its license sidecar so tests work offline.
- **Fetched (GPL-3.0):** the Timendus CHIP-8 test suite is downloaded into the
  gitignored store `tests/roms/timendus/v4.2/` and is never committed.

Fetch the Timendus suite once (needs network; PowerShell 5.1+, no extra
dependencies):

```sh
powershell -ExecutionPolicy Bypass -File scripts/fetch_timendus.ps1
```

The script downloads the exact `v4.2` release, verifies every file against a
pinned SHA-256 hash, and aborts with a non-zero exit code on any mismatch.
Re-check an existing store offline (no network access):

```sh
powershell -ExecutionPolicy Bypass -File scripts/fetch_timendus.ps1 -VerifyOnly
```

`cargo test` never needs network access: the committed MIT ROM is always
present, and the fetched suite is only consumed when its files already exist
in the store. When the store is absent, the Timendus conformance tests skip
gracefully so that a fresh clone and CI remain green.

### Conformance tests

Six deterministic reference-conformance tests (`cargo test -p chip8-core --test reference_conformance`)
drive real CHIP-8 ROMs to a known terminal state and compare the framebuffer
against golden arrays produced by an independent Python reference renderer
(`scripts/reference_rom_render.py`). The goldens live in
`crates/chip8-core/tests/goldens/mod.rs` and can be verified or regenerated
with `scripts/emit_reference_goldens.py`.

## Not built

A debugger and a graphical front end. The core is kept separate so that either can be added on top of `chip8-core`.

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE).
