# Third-Party Notices

This project reuses external CHIP-8 ROMs for reference and conformance
testing. Two categories are kept strictly separate:

- **Committed (MIT):** small MIT-licensed test material checked into the
  repository so tests run offline.
- **Fetched (GPL-3.0):** the Timendus CHIP-8 test suite, downloaded by a
  pinned script into a gitignored store. It is never committed and is never
  linked into this project's code.

This project itself is MIT licensed; it contains **no** GPL code. The GPL
assets exist only as externally sourced test inputs, fetched separately for
development-time conformance testing.

## Committed MIT material

| File | Project | Author | License | Pinned revision | Verify |
|---|---|---|---|---|---|
| `tests/roms/test_opcode.ch8` | [corax89/chip8-test-rom](https://github.com/corax89/chip8-test-rom) | corax89 | MIT (full text in `tests/roms/test_opcode.ch8.LICENSE`) | commit `6a2cc38` (master, 2020-05-31); blob `f540f69` | SHA-256 `67759cf9…ce0ab` checked into the sidecar file |

The ROM is byte-for-byte the file published in the upstream repository. Its
`test_opcode.ch8.LICENSE` sidecar records the source, pin, and SHA-256 next to
the binary so attribution cannot drift from the artifact.

## Fetched GPL material (not committed)

| Files | Project | License | Release | Fetch mechanism |
|---|---|---|---|---|
| `1-chip8-logo.ch8`, `2-ibm-logo.ch8`, `3-corax+.ch8`, `4-flags.ch8`, `5-quirks.ch8`, `6-keypad.ch8`, `7-beep.ch8`, `8-scrolling.ch8` | [Timendus/chip8-test-suite](https://github.com/Timendus/chip8-test-suite) | GPL-3.0 (upstream `LICENSE`) | `v4.2` (tagged 2024-08-30) | `scripts/fetch_timendus.ps1` |

The fetch script pins the release tag and the SHA-256 of every asset:

- Released by: **Timendus** (https://github.com/Timendus)
- Source: https://github.com/Timendus/chip8-test-suite/releases/tag/v4.2
- Assets are stored in `tests/roms/timendus/v4.2/`, which is gitignored.
- The script refuses to install a file whose SHA-256 does not match the pinned
  value and fails with a non-zero exit code. `-VerifyOnly` re-checks a
  populated store with no network access.
- License text is kept upstream: the script does not vendor it. If you
  redistribute the fetched assets, copy the GPL-3.0 license from
  https://github.com/Timendus/chip8-test-suite/blob/main/LICENSE with them.

## Other test ROMs

`tests/roms/Pong.ch8`, the two `zeroZshadow` demos, and BallRevival's
`Worm V4` are demo/game ROMs with unconfirmed licensing provenance. They are
kept only for manual smoke-testing — `ZeroPong` doubles as the integration
smoke-test ROM, where it is loaded and executed but never analyzed for
correctness — and are not part of the reference-conformance program.