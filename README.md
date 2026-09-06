# CHIP-8 Emulator in Rust

A CHIP-8 interpreter written in Rust. This project is a Cargo workspace
designed for test-driven development, with the emulator core kept isolated in a
library crate so it can later be reused by a debugger, a GUI frontend, or a
CLI.

> **Status:** the core is feature-complete: memory, registers, stack, opcode
> (typed representation + decoder), timers, CPU (fetch/decode/execute), display
> framebuffer, and hex keypad input are all implemented and tested. The CLI
> execution loop is still to come.

## Overview

The goal is to build a cycle-accurate, well-tested CHIP-8 virtual machine with:

- A platform-independent core crate (`chip8-core`) with no graphics or CLI
  dependencies.
- A thin CLI frontend (`chip8-cli`) that loads ROMs and runs the machine.
- Test-driven development: behavior is specified and verified through unit and
  integration tests.

## Architecture

The workspace is split into two crates:

- **`crates/chip8-core`** — a `lib` crate containing the emulator core:
  CPU, opcode decoding, memory, registers, stack, display framebuffer, timers,
  input, and error types. It has no external dependencies.
- **`crates/chip8-cli`** — a `bin` crate that depends only on `chip8-core`. It
  will be responsible for loading ROM files and driving the core's execution.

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

## Development Status

- [x] Cargo workspace initialized (`resolver = "2"`, edition 2021)
- [x] Toolchain pinned via `rust-toolchain.toml` (stable, rustfmt, clippy)
- [x] Core crate skeleton with placeholder modules
- [x] CLI crate skeleton
- [x] `memory`, `registers`, and `stack` implemented with unit tests (roadmap step 1)
- [x] `opcode` type and pure decoder implemented with unit tests (roadmap step 2)
- [x] CPU fetch/decode/execute cycle and timers implemented with unit and
      integration tests (roadmap step 3)
- [x] `display` framebuffer and hex keypad `input` (roadmap step 4)
- [x] Integration tests for display, input, and CPU opcodes
- [ ] CLI ROM loading and execution loop
- [ ] Debugger / frontend support

## Building

The project uses a stable Rust toolchain with the `x86_64-pc-windows-msvc`
target. Ensure [rustup](https://rustup.rs/) is installed, then build the whole
workspace:

```sh
cargo build --workspace
```

To build only the core library:

```sh
cargo build -p chip8-core
```

To run the CLI frontend:

```sh
cargo run -p chip8-cli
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

## Roadmap

1. **Done** — implement `memory`, `registers`, and `stack` with unit tests.
2. **Done** — define the `opcode` type and decode table.
3. **Done** — implement the CPU fetch/decode/execute cycle and timers.
4. **Done** — implement the display framebuffer and hex keypad input.
5. Wire up the CLI: load a ROM, run the machine, render the display.
6. Add a debugger and/or GUI frontend on top of `chip8-core`.

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE).
