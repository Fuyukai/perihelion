"""Condenses a trace of the original's shop for blueprints, for comparison.

Usage: plan_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/blueprints.md gives.
Output matches `perihelion-tool plan`: what the shop sells and the clock when the scene
starts, and then the input and the resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020ed480"
FLAGS = "027e0060"
STACK = "027e3ae0"
STATE = "020f3f00"
KIND = "020dba70"

OFFER_SIZE = 36
NOTHING = -1


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    word = lambda address, kind="<i": struct.unpack_from(kind, memory[FLAGS], address - 0x60)[0]
    if line.split()[2] != LOOP:
        [kind] = struct.unpack("<i", memory[KIND])
        return {"is_loop": False, "start": f"{kind} {word(0xA0)}"}

    local = lambda address, kind="<i": struct.unpack_from(kind, memory[STACK], address)[0]
    own = lambda address, kind="<i": struct.unpack_from(kind, memory[STATE], address)[0]

    stage = local(0x30)
    inquiry = "None"
    if stage in (5, 6):
        inquiry = f"{local(0x28)} {local(0x24)} {local(0x18, '<f'):.4f}"
    [offers] = [value for key, value in memory.items() if key not in (FLAGS, STACK, STATE, KIND)]
    records = [struct.unpack_from("<9i", offers, at) for at in range(0, len(offers), OFFER_SIZE)]
    stock = " ".join(f"{row}{'*' if checked else ''}" for row, _, _, _, checked, *_ in records if row != NOTHING)
    return {
        "is_loop": True,
        "input": f"{word(0xF0)} {word(0x64, '<H')} {word(0x68, '<H')} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"stage={stage} inquiry={inquiry} stock={stock} selected={local(0x2C)}"
        f" total={local(0x20)} credits={word(0xA8)} drag={own(0x4C)} position={own(0x48)}"
        f" target={own(0x54, '<f'):.4f} distance={own(0x40)} spin={own(0x58)}"
        f" leaving={int(word(0x8C) == 2)} clock={word(0xA0)}",
    }


def main():
    lines = [read(line) for line in open(sys.argv[1]) if line.startswith("exec")]
    start = next(at for at in range(1, len(lines)) if lines[at]["is_loop"] and not lines[at - 1]["is_loop"])

    print("start", lines[start - 1]["start"])
    for at in range(start, len(lines) - 1):
        if not lines[at + 1]["is_loop"]:
            break
        print(f"in {lines[at]['input']} | {lines[at + 1]['state']}")


if __name__ == "__main__":
    main()
