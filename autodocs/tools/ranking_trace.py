"""Condenses a trace of the original's ranking of fleets for comparison.

Usage: ranking_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/ranking.md gives.
Output matches `perihelion-tool ranking`: the clock and the random numbers when the scene starts, and then the input and the
resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020f1198"
FLAGS, DICE, SCROLL = "027e0060", "02074134", "020f2240"
STACK = 0x27E3630


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    word = lambda address: struct.unpack_from("<i", memory[FLAGS], address - 0x60)[0]
    half = lambda address: struct.unpack_from("<H", memory[FLAGS], address - 0x60)[0]
    # Other overlays have code at the same address.
    if line.split()[2] != LOOP or f"sp={STACK:x}" not in line:
        dice = struct.unpack_from("<q", memory[DICE])[0]
        return {"is_loop": False, "start": f"{word(0xA0)} {dice}"}

    position, target = (struct.unpack_from("<i", memory[SCROLL], place)[0] for place in (0x8, 0x10))
    player, placed = (struct.unpack_from("<i", memory[f"{STACK:08x}"], place)[0] for place in (0x14, 0x3C))

    return {
        "is_loop": True,
        "input": f"{word(0xF0)} {half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"player={player} placed={placed} position={position} target={target}"
        f" leaving={int(word(0x8C) == 2)} clock={word(0xA0)}",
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
