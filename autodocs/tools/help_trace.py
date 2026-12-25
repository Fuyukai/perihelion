"""Condenses a trace of the original's help for comparison.

Usage: help_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/help.md gives.
Output matches `perihelion-tool explain`: the clock when the scene starts, and then the input and the
resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020ed68c"
FLAGS, LISTS = "027e0060", "020f2200"
STACK = 0x27E39D0


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    word = lambda address: struct.unpack_from("<i", memory[FLAGS], address - 0x60)[0]
    half = lambda address: struct.unpack_from("<H", memory[FLAGS], address - 0x60)[0]
    # Other overlays have code at the same address.
    if line.split()[2] != LOOP or f"sp={STACK:x}" not in line:
        return {"is_loop": False, "start": f"{word(0xA0)}"}

    lists = lambda *places: [struct.unpack_from("<i", memory[LISTS], place)[0] for place in places]
    stage = struct.unpack_from("<i", memory[f"{STACK:08x}"], 0x18)[0]
    topic = int(re.search(r" r7=([0-9a-f]+)", line)[1], 16)

    return {
        "is_loop": True,
        "input": f"{word(0xF0)} {half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"stage={stage} topic={topic - (topic >> 31 << 32)} first={lists(0x3C, 0x14)}"
        f" positions={lists(0x40, 0)} fade={word(0x14C)} leaving={int(word(0x8C) == 2)} clock={word(0xA0)}",
    }


def main():
    lines = [{"is_loop": False}]
    lines += [read(line) for line in open(sys.argv[1]) if line.startswith("exec")]
    start = next(at for at in range(1, len(lines)) if lines[at]["is_loop"] and not lines[at - 1]["is_loop"])

    print("start", lines[start - 1]["start"])
    for at in range(start, len(lines) - 1):
        if not lines[at + 1]["is_loop"]:
            break
        print(f"in {lines[at]['input']} | {lines[at + 1]['state']}")


if __name__ == "__main__":
    main()
