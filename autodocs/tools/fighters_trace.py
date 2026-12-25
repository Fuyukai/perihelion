"""Condenses a trace of the original's screen for changing the fighters of a ship, for comparison.

Usage: fighters_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/fighters.md gives.
Output matches `perihelion-tool fighters`: the clock when the scene starts, and then the input and the
resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020ed450"
FLAGS = "027e0060"
LOCALS = "027e39f0"
STATE = "020f3860"
# By what the list is narrowed down, and the choice that stands for everything.
EVERYTHING = {0: 3, 1: 2}


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    word = lambda address, kind="<i": struct.unpack_from(kind, memory[FLAGS], address - 0x60)[0]
    # Other overlays have code at the same address.
    if line.split()[2] != LOOP or f"sp={LOCALS[1:]}" not in line:
        return {"is_loop": False, "start": f"{word(0xA0)}"}

    local = lambda address, kind="<i": struct.unpack_from(kind, memory[LOCALS], address)[0]
    own = lambda address, kind="<i": struct.unpack_from(kind, memory[STATE], address)[0]

    stage = local(0x5C)
    inquiry = f"{local(0x40)} {local(0x3C)} {local(0x14, '<f'):.4f}" if stage in (4, 5) else "None"
    key, value = local(0x4C), local(0x48)
    filter = "all" if value == EVERYTHING[key] else f"{('size', 'class')[key]}{value}"
    return {
        "is_loop": True,
        "input": f"{word(0xF0)} {word(0x64, '<H')} {word(0x68, '<H')} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"stage={stage} inquiry={inquiry} fade={word(0x14C)} fighters={local(0x90)}x{local(0x38)}"
        f" room={local(0x20)} menu={local(0x58)} filter={filter} chosen={local(0x44)}"
        f" position={own(0x28)} target={own(0x44, '<f'):.4f} offered={int(local(0x24) != 0)}"
        f" spent={word(0x114)} returned={word(0x108)} leaving={int(word(0x8C) == 2)} clock={word(0xA0)}",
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
