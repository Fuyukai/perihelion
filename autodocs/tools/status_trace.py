"""Condenses a trace of the original's overview of the player's progress for comparison.

Usage: status_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/progress.md gives.
Output matches `perihelion-tool status`: the clock when the scene starts, and then the input and the
resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020ee6c8"
FLAGS = "027e0060"
STACK = "27e3b30"


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    word = lambda address: struct.unpack_from("<i", memory[FLAGS], address - 0x60)[0]
    half = lambda address: struct.unpack_from("<H", memory[FLAGS], address - 0x60)[0]
    # Other overlays have code at the same address.
    if line.split()[2] != LOOP or f"sp={STACK}" not in line:
        return {"is_loop": False, "start": f"{word(0xA0)}"}

    return {
        "is_loop": True,
        "input": f"{word(0xF0)} {half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"leaving={int(word(0x8C) == 2)} clock={word(0xA0)}",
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
