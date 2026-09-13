# ROM reference-conformance tests

`crates/chip8-core/tests/reference_conformance.rs` pins the interpreter to a
**pinned behaviour profile** (see `docs/architecture.md`) using real CHIP-8
programs and a golden framebuffer oracle produced by an independent renderer.

## Layout

- `scripts/reference_rom_render.py` — a standalone, dependency-free Python
  emulator that executes the ROMs headlessly. It is intentionally independent
  of the Rust core: the register semantics, quirks and framebuffer layout are
  re-derived here, so a bug mirrored across both implementations (rather than a
  divergence between them) would require a different cross-check.
- `scripts/emit_reference_goldens.py` — renders every scenario and writes
  `crates/chip8-core/tests/goldens/mod.rs`. Re-run with `-Write` to regenerate;
  plain `python scripts/emit_reference_goldens.py` verifies the checked-in
  arrays are current (exit 0 when up-to-date).
- `crates/chip8-core/tests/reference_conformance.rs` — six tests, one per
  scenario, asserting:
  - the terminal framebuffer equals the golden array bit-for-bit;
  - the quiescent register/memory signature (final PC, waiting state,
    scratchpad bytes) is reproduced;
  - the engine advances the expected number of steps (step-count equality is
    the strongest guard: it turns the whole trace, not just the last frame,
    into a fingerprint).

## Scenarios

| Test | ROM | Point | Steps | Terminal |
|------|-----|-------|-------|----------|
| `corax89_opcode_test...` | `tests/roms/test_opcode.ch8` (committed) | executed instr. count 0x18 | 202 | PC `0x3DC` |
| `chip8_logo_...` | `tests/roms/timendus/v4.2/1-chip8-logo.ch8` | 0x0F | 39 | PC `0x24E` |
| `ibm_logo_...` | v4.2 `2-ibm-logo.ch8` | 0x10 | 20 | PC `0x228` |
| `flags_...` | v4.2 `4-flags.ch8` | 0x16 | 945 | PC `0x542` |
| `quirks_...` | v4.2 `5-quirks.ch8` | 0x17 | 54,925 | waiting at `FX0A`, PC `0x768` |
| `keypad_...` | v4.2 `6-keypad.ch8` | — | 120/143 | waits, parked `0x3CE`/`0x3EE` |

The quirks/keypad scenarios require the Timendus ROMs, which are gitignored.
If they are missing the corresponding tests skip gracefully and print a hint
to fetch them via `scripts/fetch_timendus.ps1`, so a fresh clone and CI stay
green offline. All other scenarios only need the committed `test_opcode.ch8`.

## Intentional deviations (pinned profile)

The suite's reference results are low-level -> high-level (L: shifted into the
Vx quirk, H: shifted into Vy). This engine implements a **pinned hybrid profile**
(matching `docs/architecture.md` and the identified common practice among
latter-day interpreters) that is fully self-consistent. The results of the six
Timendus rows for that profile, as manufactured by the independent renderer:

| Row | Result | Notes |
|-----|--------|-------|
| VF reset | ok | AND/OR/XOR clear VF |
| MEMORY | err1 | `FX55`/`FX65` do **not** increment I (true-CHIP-8 semantics) |
| DISP.WAIT | ok/ON | at the documented driving cadence (see below) the pixel stays lit |
| CLIPPING | ok | sprites clip at the edges, wrap at line origins |
| SHIFTING | err1 | `8XY6`/`8XYE` shift **Vx**, not Vy |
| JUMPING | ok | `BNNN` = `V0 + 12-bit immediate` |

So the engine matches the run `CALL 0202` (true-*CHIP-8*) mode of the suite
except for two deliberate divergences (MEMORY, SHIFTING), which are the point
of the pinned profile and are re-derived independently by the oracle.

## Determinism and cadence

Everything in `reference_rom_render.py` is deterministic: the xorshift32 RNG is
seeded with `0x2B9E_C11F` and injected RNG values are captured per scenario so
the Rust test replays the identical sequence. The suite's timing-dependent rows
are resolved through the **documented driving cadence**: **one tick per full
block** of the ROM's own measurement loop (`TICK_EVERY = 300` CHIP-8
instructions). This makes `DISP.WAIT` resolve to ok/ON (measurement ends with
`V2=220`, `V3=0`) and `KEYPAD` resolve correctly on release. The driver in the
test (`TICK_EVERY::Steps(300)`) is therefore part of the pinned contract and is
asserted to stay in sync with the oracle.

## Running

```sh
# regenerate goldens (optional; emits the arrays into the repo)
python scripts/emit_reference_goldens.py -Write

# check checked-in goldens are current
python scripts/emit_reference_goldens.py

# run the conformance suite
cargo test -p chip8-core --test reference_conformance
```