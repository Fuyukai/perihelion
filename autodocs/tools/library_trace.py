"""Condenses a trace of the original's database for comparison.

Usage: library_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/database.md gives.
Output matches `perihelion-tool library`: the category, the place and the selection that are
remembered, and the clock when the scene starts, and then the input and the resulting state of each
pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020efa60"
FLAGS = "027e0060"
STATE = "020f2200"
MEMORY = "020dba80"


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    registers = {key: int(value, 16) for key, value in re.findall(r" (r\d+)=([0-9a-f]+)", line)}
    word = lambda address: struct.unpack_from("<i", memory[FLAGS], address - 0x60)[0]
    half = lambda address: struct.unpack_from("<H", memory[FLAGS], address - 0x60)[0]
    own = lambda address, kind="<i": struct.unpack_from(kind, memory[STATE], address)[0]
    kept = lambda address: struct.unpack_from("<i", memory[MEMORY], address)[0]
    category = kept(0x54)
    if line.split()[2] != LOOP:
        return {
            "is_loop": False,
            "start": f"{category} {kept(category * 4)} {kept(0x10 + category * 4)} {word(0xA0)}",
        }

    return {
        "is_loop": True,
        "input": f"{word(0xF0)} {half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"rows={registers['r11']} selected={registers['r10']} drag={own(0x8)} position={own(0x10)}"
        f" target={own(0x4, '<f'):.4f} zoom={own(0x28)} spin={own(0x44)}"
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
