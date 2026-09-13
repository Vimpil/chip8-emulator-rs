"""Generates the Rust golden-array module used by the chip8-core conformance
tests from the independent reference renderer.

Writes `crates/chip8-core/tests/goldens/mod.rs` with one `pub const` 256-byte
framebuffer per scenario. Framebuffers are row-major, one bit per pixel, bit 7
of each byte = leftmost pixel of its 8-pixel group (same packing as the Rust
`Display`).

The arrays are derived data, not hand-written: they come from running each ROM
deterministically in `reference_rom_render.py`, which mirrors the profile
documented in `docs/architecture.md`. Re-run with `-VerifyOnly` (default) after
touching the ROMs or the profile to check the arrays match the reference;
pass `-Write` to refresh them.
"""

import argparse
import os
import pathlib
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import reference_rom_render as R  # noqa: E402

SEQUENCE = [
    ("corax89", R.scenario_corax89),
    ("logo", R.scenario_logo),
    ("ibm", R.scenario_ibm),
    ("flags", R.scenario_flags),
    ("quirks", R.scenario_quirks),
    ("keypad", R.scenario_keypad),
]

HEADER = """\
//! Golden framebuffers for the ROM-conformance tests in this directory.
//!
//! GENERATED FILE - do not edit by hand. These arrays are produced by
//! `scripts/emit_reference_goldens.py` (which runs the independent renderer in
//! `scripts/reference_rom_render.py`) against the *.ch8 files under
//! `tests/roms/`. Each array is the 64x32 framebuffer, packed row-major with
//! one bit per pixel and bit 7 of each byte being the leftmost pixel of its
//! 8-pixel group.

"""


def rust_array(frame):
    out = []
    for i in range(0, 256, 16):
        chunk = ", ".join("0x%02X" % b for b in frame[i:i + 16])
        out.append("    %s," % chunk)
    return "\n".join(out)


def emit_all():
    items = []
    for scenario, runner in SEQUENCE:
        name, frame, pc, steps = runner()
        text = "/// Final framebuffer after a deterministic run.\n"
        text += "/// See `tests/reference_conformance.rs` for the scenario driver.\n"
        text += "pub const %s: [u8; 256] = [\n%s\n];\n" % (name, rust_array(frame))
        items.append(text)
    return HEADER + "\n".join(items)


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-Write", action="store_true", help="rewrite the goldens file")
    args = parser.parse_args(argv)

    target = pathlib.Path(__file__).resolve().parent.parent / "crates" / "chip8-core" / "tests" / "goldens" / "mod.rs"
    generated = emit_all()
    target.parent.mkdir(parents=True, exist_ok=True)

    if args.Write:
        target.write_text(generated, encoding="utf-8")
        print("wrote %s" % target)
        return 0

    if target.exists() and target.read_text(encoding="utf-8") == generated:
        print("goldens up to date: %s" % target)
        return 0
    print("goldens differ from the reference: %s" % target)
    print("re-run with -Write to refresh")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))