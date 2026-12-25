"""Condenses a trace of the original's screen for giving people posts, for comparison.

Usage: crew_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/crew.md gives.
Output matches `perihelion-tool crew`: the clock when the scene starts, and then the input and the
resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020f0b20"
FLAGS = "027e0060"
STACK = "027e35c0"
STATE = "020f3860"
POST = "020f3380"
CREW = "020dbc50"

POSTS = 35
ROW_SIZE = 0x24


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    word = lambda address, kind="<i": struct.unpack_from(kind, memory[FLAGS], address - 0x60)[0]
    if line.split()[2] != LOOP:
        return {"is_loop": False, "start": f"{word(0xA0)}"}

    local = lambda address, kind="<i": struct.unpack_from(kind, memory[STACK], address)[0]
    own = lambda address, kind="<i": struct.unpack_from(kind, memory[STATE], address)[0]
    crew = struct.unpack(f"<{POSTS}i", memory[CREW])
    rows = memory[f"{local(0x38, '<I'):08x}"]
    people = [struct.unpack_from("<h", rows, at)[0] for at in range(0, len(rows) - 1, ROW_SIZE)]
    people = people[: people.index(-1)]

    stage = local(0x68)
    inquiry = f"{stage} {local(0x54)} {local(0x50)} {local(0x18, '<f'):.4f}" if stage else "None"
    return {
        "is_loop": True,
        "input": f"{word(0xF0)} {word(0x64, '<H')} {word(0x68, '<H')} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"inquiry={inquiry} crew={' '.join(map(str, crew))} people={' '.join(map(str, people))}"
        f" key={local(0x58)} menu={local(0x60) & 1} selected={local(0x28)} drag={own(0x14)} position={own(0x28)}"
        f" target={own(0x44, '<f'):.4f} post={struct.unpack('<i', memory[POST])[0]} holder={local(0x48)}"
        f" group={local(0x20)} chart={own(0xC)},{own(0x30)},{own(0)} countdown={local(0x14)}"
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
