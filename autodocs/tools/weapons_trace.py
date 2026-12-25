"""Condenses a trace of the original's screen for changing the weapons of a ship, for comparison.

Usage: weapons_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/weapons.md gives.
Output matches `perihelion-tool weapons`: the clock when the scene starts, and then the input and the
resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020f16d8"
FLAGS = "027e0060"
STATE = "020f4960"
CATALOGUE = "0235b3c0"

SLOTS = 0x134
SLOT_SIZES = 0xB0
ROW_SIZE = 32


def read(line, before=None):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    word = lambda address, kind="<i": struct.unpack_from(kind, memory[FLAGS], address - 0x60)[0]
    if line.split()[2] != LOOP:
        return {"is_loop": False, "start": f"{word(0xA0)}"}

    base = next(key for key in memory if key.startswith("027e3"))
    local = lambda address, kind="<i": struct.unpack_from(kind, memory[base], address)[0]
    own = lambda address, kind="<i": struct.unpack_from(kind, memory[STATE], address)[0]

    weapons = [local(SLOTS + at * ROW_SIZE) for at in range(5)]
    slots = " ".join(f"{weapon}:{local(SLOT_SIZES + at * 4)}" for at, weapon in enumerate(weapons))

    subject = local(0x4C, "<I")
    first = int(base, 16) + SLOTS
    if subject == 0:
        number = -1
    elif first <= subject < first + 5 * ROW_SIZE:
        number = weapons[(subject - first) // ROW_SIZE]
    else:
        # The list may already have other weapons, which the pass before did not know yet.
        rows = before["rows"] if before and before["is_loop"] else memory[CATALOGUE]
        number = struct.unpack_from("<i", rows, subject - int(CATALOGUE, 16))[0]

    stage = local(0x70)
    inquiry = f"{local(0x58)} {local(0x54)} {local(0x14, '<f'):.4f}" if stage in (4, 5) else "None"
    return {
        "is_loop": True,
        "rows": memory[CATALOGUE],
        "input": f"{word(0xF0)} {word(0x64, '<H')} {word(0x68, '<H')} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"stage={stage} inquiry={inquiry} fade={word(0x14C)} slots={slots} slot={local(0x1C)}"
        f" class={local(0x68)} chosen={local(0x5C)} position={own(0x10)} target={own(0x30, '<f'):.4f}"
        f" subject={number} spent={word(0x110)} returned={word(0x104)}"
        f" leaving={int(word(0x8C) == 2)} clock={word(0xA0)}",
    }


def main():
    lines = [{"is_loop": False}]
    for line in open(sys.argv[1]):
        if line.startswith("exec"):
            lines.append(read(line, lines[-1]))
    start = next(at for at in range(1, len(lines)) if lines[at]["is_loop"] and not lines[at - 1]["is_loop"])

    print("start", lines[start - 1]["start"])
    for at in range(start, len(lines) - 1):
        if not lines[at + 1]["is_loop"]:
            break
        print(f"in {lines[at]['input']} | {lines[at + 1]['state']}")


if __name__ == "__main__":
    main()
