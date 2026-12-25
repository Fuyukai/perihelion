"""Condenses a trace of the original's screen for building modules into a ship, for comparison.

Usage: modules_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/modules.md gives.
Output matches `perihelion-tool modules`: the clock when the scene starts, and then the input and the
resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020ed850"
FLAGS = "027e0060"
STATE = "020f4960"

ENTRIES = 0x48
ENTRY_SIZE = 64
ROW_SIZE = 52


def read(line, before=None):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    word = lambda address, kind="<i": struct.unpack_from(kind, memory[FLAGS], address - 0x60)[0]
    if line.split()[2] != LOOP:
        return {"is_loop": False, "start": f"{word(0xA0)}"}

    stack = next(value for key, value in memory.items() if key.startswith("027e3"))
    local = lambda address, kind="<i": struct.unpack_from(kind, stack, address)[0]
    own = lambda address, kind="<i": struct.unpack_from(kind, memory[STATE], address)[0]

    fittings = []
    for at in range(own(0x28)):
        entry = struct.unpack_from("<16i", memory[STATE], ENTRIES + at * ENTRY_SIZE)
        fittings.append(f"{entry[0]}@{entry[13]},{entry[14]}:{entry[15]}")

    subject = local(0x48, "<I")
    first = int(STATE, 16) + ENTRIES
    catalogue = local(0x44, "<I")
    if subject == 0:
        number = 0
    elif first <= subject < first + 40 * ENTRY_SIZE:
        number = own(subject - int(STATE, 16))
    else:
        # The list may already have other modules, which the pass before did not know yet.
        rows = before["rows"] if before and before["is_loop"] else memory[f"{catalogue:08x}"]
        number = max(struct.unpack_from("<i", rows, subject - catalogue)[0], 0)

    stage = local(0x54)
    inquiry = f"{local(0x34)} {local(0x30)} {local(0x18, '<f'):.4f}" if stage in (4, 5) else "None"
    spent, returned = word(0x118), word(0x10C)
    return {
        "is_loop": True,
        "rows": memory[f"{catalogue:08x}"],
        "input": f"{word(0xF0)} {word(0x64, '<H')} {word(0x68, '<H')} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"stage={stage} inquiry={inquiry} fade={word(0x14C)} shift={local(0x14)}"
        f" speed={own(0x20, '<f'):.4f} fittings={' '.join(fittings)} selected={own(0x2C)}"
        f" menu={local(0x50)} selection={local(0x40)},{local(0x3C)} chosen={local(0x38)}"
        f" position={own(0x10)} target={own(0x30, '<f'):.4f} subject={number} spent={spent}"
        f" returned={returned} leaving={int(word(0x8C) == 2)} clock={word(0xA0)}",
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
