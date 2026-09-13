"""Reference CHIP-8 renderer used to derive golden oracles for the conformance
tests (Phase 5).

This is an *independent* implementation of the profile documented in
`docs/architecture.md` and mirrored by the Rust core:

  * 4096-byte address space, font set at 0x0000..0x004F, ROM at 0x0200
  * VF is cleared by OR/AND/XOR (`8xy1/2/3`)
  * shifts operate on VX only (`8xy6/8xyE`); the shifted-out bit goes to VF
  * `ADD I,VX` does not touch VF
  * `FX55`/`FX65`/`FX33` do not advance I
  * `BNNN` = V0 + 12-bit
  * sprite start coordinates wrap; right/bottom edges clip; bytes past the
    address space read as blank; XOR with collision into VF
  * `FX0A` resolves on a press (not a release); `any_pressed` = lowest key
  * delay/sound timers step down once per `tick()`
  * `CXNN` uses a xorshift32 PRNG seeded from 0x2B9E_C11F (not used by any
    ROM exercised here, but kept aligned)

Usage (dev-time only):
    python reference_rom_render.py corax89
    python reference_rom_render.py logo
    python reference_rom_render.py ibm
    python reference_rom_render.py flags
    python reference_rom_render.py quirks
    python reference_rom_render.py keypad
Each scenario drives the ROM deterministically to quiescence and prints the
framebuffer golden plus the hand-checkable state (PC, scratchpad, markers).
"""

import sys

TESTS_ROM_DIR = "tests/roms"

FONT = bytes([
    0xF0, 0x90, 0x90, 0x90, 0xF0,
    0x20, 0x60, 0x20, 0x20, 0x70,
    0xF0, 0x10, 0xF0, 0x80, 0xF0,
    0xF0, 0x10, 0xF0, 0x10, 0xF0,
    0x90, 0x90, 0xF0, 0x10, 0x10,
    0xF0, 0x80, 0xF0, 0x10, 0xF0,
    0xF0, 0x80, 0xF0, 0x90, 0xF0,
    0xF0, 0x10, 0x20, 0x40, 0x40,
    0xF0, 0x90, 0xF0, 0x90, 0xF0,
    0xF0, 0x90, 0xF0, 0x10, 0xF0,
    0xF0, 0x90, 0xF0, 0x90, 0x90,
    0xE0, 0x90, 0xE0, 0x90, 0xE0,
    0xF0, 0x80, 0x80, 0x80, 0xF0,
    0xE0, 0x90, 0x90, 0x90, 0xE0,
    0xF0, 0x80, 0xF0, 0x80, 0xF0,
    0xF0, 0x80, 0xF0, 0x80, 0x80,
])


class RefVm(object):
    def __init__(self, rom, platform=None):
        self.mem = bytearray(4096)
        self.mem[0:80] = FONT
        if platform is not None:
            self.mem[0x1FF] = platform & 0xFF
        if len(rom) > 4096 - 0x200:
            raise ValueError("ROM does not fit")
        self.mem[0x200:0x200 + len(rom)] = rom
        self.V = [0] * 16
        self.I = 0
        self.PC = 0x200
        self.stack = []
        self.DT = 0
        self.ST = 0
        self.keys = [False] * 16
        self.waiting = None
        self.rng = 0x2B9E_C11F | 1
        self.frame = [0] * 256

    # ---- display ----------------------------------------------------------
    def pixel(self, x, y):
        x %= 64
        y %= 32
        byte = y * 8 + x // 8
        bit = 7 - (x % 8)
        return (self.frame[byte] >> bit) & 1 == 1

    def set_pixel(self, x, y, on):
        x %= 64
        y %= 32
        byte = y * 8 + x // 8
        bit = 7 - (x % 8)
        if on:
            self.frame[byte] |= 1 << bit
        else:
            self.frame[byte] &= ~(1 << bit)

    def draw_sprite(self, i, n, vx, vy):
        start_x = vx % 64
        start_y = vy % 32
        collision = False
        for row in range(n):
            y = start_y + row
            if y >= 32:
                continue
            addr = i + row
            byte = self.mem[addr] if addr < 4096 else 0
            for bit in range(8):
                sprite_pixel = (byte >> (7 - bit)) & 1 == 1
                if not sprite_pixel:
                    continue
                x = start_x + bit
                if x >= 64:
                    continue
                was_set = self.pixel(x, y)
                self.set_pixel(x, y, not was_set)
                if was_set:
                    collision = True
        return collision

    # ---- input / timers / random -----------------------------------------
    def lowest(self):
        for i in range(16):
            if self.keys[i]:
                return i
        return None

    def press(self, key):
        self.keys[key & 0x0F] = True

    def release(self, key):
        self.keys[key & 0x0F] = False

    def key_down(self, key):
        return self.keys[key & 0x0F]

    def tick(self):
        self.DT = max(0, self.DT - 1)
        self.ST = max(0, self.ST - 1)

    def next_u8(self):
        x = self.rng
        x ^= (x << 13) & 0xFFFFFFFF
        x ^= x >> 17
        x ^= (x << 5) & 0xFFFFFFFF
        self.rng = x & 0xFFFFFFFF
        return (x >> 24) & 0xFF

    # ---- stepping ---------------------------------------------------------
    def step(self):
        if self.waiting is not None:
            key = self.lowest()
            if key is not None:
                self.V[self.waiting] = key
                self.waiting = None
            return
        pc = self.PC
        if pc + 1 >= 4096:
            raise RuntimeError("PC out of range: 0x%04X" % pc)
        raw = (self.mem[pc] << 8) | self.mem[pc + 1]
        self.PC = (pc + 2) & 0xFFFF
        self.exec_(raw)

    def skip(self):
        self.PC = (self.PC + 2) & 0xFFFF

    def exec_(self, n):
        t = n >> 12
        x = (n >> 8) & 0x0F
        y = (n >> 4) & 0x0F
        nnn = n & 0x0FFF
        nn = n & 0xFF
        k = n & 0x0F

        if t == 0x0:
            if n == 0x00E0:
                self.frame = [0] * 256
            elif n == 0x00EE:
                self.PC = self.stack.pop()
            # 0NNN syscall: no-op
        elif t == 0x1:
            self.PC = nnn
        elif t == 0x2:
            self.stack.append(self.PC)
            self.PC = nnn
        elif t == 0x3:
            if self.V[x] == nn:
                self.skip()
        elif t == 0x4:
            if self.V[x] != nn:
                self.skip()
        elif t == 0x5:
            if self.V[x] == self.V[y]:
                self.skip()
        elif t == 0x6:
            self.V[x] = nn
        elif t == 0x7:
            self.V[x] = (self.V[x] + nn) & 0xFF
        elif t == 0x8:
            if k == 0x0:
                self.V[x] = self.V[y]
            elif k == 0x1:
                self.V[x] |= self.V[y]
                self.V[0xF] = 0
            elif k == 0x2:
                self.V[x] &= self.V[y]
                self.V[0xF] = 0
            elif k == 0x3:
                self.V[x] ^= self.V[y]
                self.V[0xF] = 0
            elif k == 0x4:
                s = self.V[x] + self.V[y]
                self.V[0xF] = 1 if s > 0xFF else 0
                self.V[x] = s & 0xFF
            elif k == 0x5:
                d = self.V[x] - self.V[y]
                self.V[0xF] = 1 if self.V[x] >= self.V[y] else 0
                self.V[x] = d & 0xFF
            elif k == 0x6:
                v = self.V[x]
                self.V[0xF] = v & 0x01
                self.V[x] = v >> 1
            elif k == 0x7:
                d = self.V[y] - self.V[x]
                self.V[0xF] = 1 if self.V[y] >= self.V[x] else 0
                self.V[x] = d & 0xFF
            elif k == 0xE:
                v = self.V[x]
                self.V[0xF] = (v >> 7) & 0x01
                self.V[x] = (v << 1) & 0xFF
            else:
                raise RuntimeError("unknown 8XY op 0x%04X" % n)
        elif t == 0x9:
            if self.V[x] != self.V[y]:
                self.skip()
        elif t == 0xA:
            self.I = nnn
        elif t == 0xB:
            self.PC = (nnn + self.V[0]) & 0x0FFF
        elif t == 0xC:
            self.V[x] = self.next_u8() & nn
        elif t == 0xD:
            collision = self.draw_sprite(self.I, k, self.V[x], self.V[y])
            self.V[0xF] = 1 if collision else 0
        elif t == 0xE:
            if nn == 0x9E:
                if self.key_down(self.V[x]):
                    self.skip()
            elif nn == 0xA1:
                if not self.key_down(self.V[x]):
                    self.skip()
            else:
                raise RuntimeError("unknown EX op 0x%04X" % n)
        elif t == 0xF:
            if nn == 0x07:
                self.V[x] = self.DT
            elif nn == 0x0A:
                key = self.lowest()
                if key is not None:
                    self.V[x] = key
                else:
                    self.waiting = x
            elif nn == 0x15:
                self.DT = self.V[x]
            elif nn == 0x18:
                self.ST = self.V[x]
            elif nn == 0x1E:
                self.I = (self.I + self.V[x]) & 0xFFFF
            elif nn == 0x29:
                self.I = (self.V[x] & 0x0F) * 5
            elif nn == 0x33:
                v = self.V[x]
                for off, digit in enumerate([v // 100, (v // 10) % 10, v % 10]):
                    addr = self.I + off
                    if addr >= 4096:
                        raise RuntimeError("BCD out of range")
                    self.mem[addr] = digit
            elif nn == 0x55:
                for idx in range(0, x + 1):
                    addr = self.I + idx
                    if addr >= 4096:
                        raise RuntimeError("FX55 out of range")
                    self.mem[addr] = self.V[idx]
            elif nn == 0x65:
                for idx in range(0, x + 1):
                    addr = self.I + idx
                    if addr >= 4096:
                        raise RuntimeError("FX65 out of range")
                    self.V[idx] = self.mem[addr]
            else:
                raise RuntimeError("unknown FX op 0x%04X" % n)
        else:
            raise RuntimeError("unknown top nibble 0x%04X" % n)


# ---------------------------------------------------------------------------
# Deterministic drivers
# ---------------------------------------------------------------------------

def read_rom(name):
    with open("%s/%s" % (TESTS_ROM_DIR, name), "rb") as fh:
        return fh.read()


def run_until_pc(vm, pc, budget=5_000_000):
    steps = 0
    while vm.PC != pc:
        vm.step()
        steps += 1
        if steps > budget:
            raise RuntimeError("never reached PC 0x%04X" % pc)
    return steps


def run_steps(vm, count):
    for _ in range(count):
        vm.step()


def run_until_waiting(vm, block=300, budget=5_000_000):
    """Steps the machine in blocks of `block` instructions, ticking the 60 Hz
    timers once per block, until `FX0A` parks the machine."""
    steps = 0
    while steps < budget:
        for _ in range(block):
            vm.step()
            steps += 1
            if vm.waiting is not None:
                return steps
        vm.tick()
    raise RuntimeError("machine never waited for a key")


def hexdump(frame):
    return "".join("%02X" % b for b in frame)


def rust_const(name, frame):
    out = ["    // %s: %d bytes, row-major, bit 7 = leftmost pixel" % (name, len(frame))]
    for i in range(0, len(frame), 16):
        chunk = ", ".join("0x%02X" % b for b in frame[i:i + 16])
        out.append("    %s," % chunk)
    return "\n".join(out)


def marker_px(vm, col, row):
    return {
        "p0p2": vm.pixel(col + 2, row),
        "p1p1": vm.pixel(col + 1, row + 1),
        "p5p1": vm.pixel(col + 5, row + 1),
    }


def scenario_corax89():
    vm = RefVm(read_rom("test_opcode.ch8"))
    steps = run_until_pc(vm, 0x3DC)
    print("STEP_COUNT", steps)
    print("PC", hex(vm.PC))
    for label, col, rows in (("COL_0A", 0x0A, (1, 6, 0x0B, 0x10, 0x15, 0x1A)),
                             ("COL_20", 0x20, (1, 6, 0x0B, 0x10, 0x15))):
        triples = [row_pass_pixels(vm, col, r) for r in rows]
        print("%s_PASS_TRIPLES" % label, triples)
    print(rust_const("CORAX89_GOLDEN", vm.frame))
    return "CORAX89_GOLDEN", vm.frame, vm.PC, steps


def row_pass_pixels(vm, col, row):
    return {
        "c2y": vm.pixel(col + 2, row),
        "c5y1": vm.pixel(col + 5, row + 1),
        "c1y3": vm.pixel(col + 1, row + 3),
    }


def scenario_logo():
    vm = RefVm(read_rom("timendus/v4.2/1-chip8-logo.ch8"))
    run_steps(vm, 39)
    print("PC", hex(vm.PC))
    print(rust_const("LOGO_GOLDEN", vm.frame))
    return "LOGO_GOLDEN", vm.frame, vm.PC, 39


def scenario_ibm():
    vm = RefVm(read_rom("timendus/v4.2/2-ibm-logo.ch8"))
    run_steps(vm, 20)
    print("PC", hex(vm.PC))
    print(rust_const("IBM_GOLDEN", vm.frame))
    return "IBM_GOLDEN", vm.frame, vm.PC, 20


def scenario_flags():
    vm = RefVm(read_rom("timendus/v4.2/4-flags.ch8"))
    steps = run_until_pc(vm, 0x542)
    print("STEP_COUNT", steps)
    print("PC", hex(vm.PC))
    print(rust_const("FLAGS_GOLDEN", vm.frame))
    return "FLAGS_GOLDEN", vm.frame, vm.PC, steps


def scenario_quirks():
    vm = RefVm(read_rom("timendus/v4.2/5-quirks.ch8"), platform=1)
    steps = run_until_waiting(vm, block=300)
    print("STEP_COUNT", steps)
    print("PC", hex(vm.PC))
    print("WAITING", vm.waiting)
    print("MEM_0x842", " ".join("%02X" % b for b in vm.mem[0x842:0x84E]))
    rows = [("VF", 2), ("MEM", 7), ("DISP", 12), ("CLIP", 17), ("SHIFT", 22), ("JUMP", 27)]
    for label, row in rows:
        print("MARKER_%s" % label, {
            "y": row,
            "ok": vm.pixel(59, row + 1),
            "err2": vm.pixel(61, row + 2),
        })
    print(rust_const("QUIRKS_GOLDEN", vm.frame))
    return "QUIRKS_GOLDEN", vm.frame, vm.PC, steps


def scenario_keypad():
    vm = RefVm(read_rom("timendus/v4.2/6-keypad.ch8"), platform=3)
    steps1 = run_until_waiting(vm, block=300)
    assert vm.PC == 0x03CE, "expected to wait inside FX0A at 0x03CC (PC parked at 0x03CE)"
    for _ in range(3):
        vm.tick()
    vm.press(5)
    vm.step()
    assert vm.waiting is None
    assert vm.V[0] == 5
    vm.release(5)
    vm.step()
    steps2 = run_until_waiting(vm, block=300)
    print("STEP_COUNT_FIRST", steps1)
    print("STEP_COUNT_SECOND", steps2)
    print("PC", hex(vm.PC))
    print("WAITING", vm.waiting)
    print("FLAG_OK_ROW", {
        "ok30_10": vm.pixel(30, 10),
        "err32_11": vm.pixel(32, 11),
        "y0_9": vm.pixel(30, 9),
        "y1_10": vm.pixel(31, 10),
    })
    print(rust_const("KEYPAD_GOLDEN", vm.frame))
    return "KEYPAD_GOLDEN", vm.frame, vm.PC, (steps1, steps2)


SCENARIOS = {
    "corax89": scenario_corax89,
    "logo": scenario_logo,
    "ibm": scenario_ibm,
    "flags": scenario_flags,
    "quirks": scenario_quirks,
    "keypad": scenario_keypad,
}


def main(argv):
    if len(argv) < 2:
        print("usage: python reference_rom_render.py <scenario>")
        print("scenarios: %s" % ", ".join(sorted(SCENARIOS)))
        return 2
    scene = argv[1]
    if scene not in SCENARIOS:
        print("unknown scenario: %s" % scene)
        return 2
    SCENARIOS[scene]()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))