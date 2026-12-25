"""Condenses a trace of the original's screen for arranging the fleet, for comparison.

Usage: formation_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/formation.md gives.
Output matches `perihelion-tool formation`: the clock when the scene starts, and then the input and the
resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020ed330"
FLAGS = "027e0060"
STACK = "027e3a88"
STATE = "020f0a40"
CARRIED = "020f08c0"
SHIPS = "020dcbf0"

CELLS = 9
SHIP_SIZE = 0x174

def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    word = lambda address, kind="<i": struct.unpack_from(kind, memory[FLAGS], address - 0x60)[0]
    if line.split()[2] != LOOP:
        return {"is_loop": False, "start": f"{word(0xA0)}"}

    local = lambda address, kind="<i": struct.unpack_from(kind, memory[STACK], address)[0]
    own = lambda address, kind="<i": struct.unpack_from(kind, memory[STATE], address)[0]
    carried = struct.unpack("<i", memory[CARRIED])[0]

    stage = local(0x54)
    inquiry = "None"
    if stage in (5, 6):
        inquiry = f"{local(0x48)} {local(0x44)} {local(0x1C, '<f'):.4f}"
    numbers = struct.unpack_from(f"<{CELLS}i", memory[STACK], 0x98)
    ships = struct.unpack_from(f"<{CELLS}i", memory[STACK], 0x74)
    cells = " ".join(f"{number}{'' if ship == -1 else '*'}" for number, ship in zip(numbers, ships))
    records = [struct.unpack_from("<3i", memory[SHIPS], at + 0xC) for at in range(0, len(memory[SHIPS]), SHIP_SIZE)]
    fleet = " ".join(f"{order}@{place}" for kind, order, place in records if kind > 0)
    return {
        "is_loop": True,
        "input": f"{word(0xF0)} {word(0x64, '<H')} {word(0x68, '<H')} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"stage={stage} inquiry={inquiry} blends={word(0x14C)},{word(0x150)} cells={cells} chosen={local(0x20)}"
        f" carried={carried} fleet={fleet} selected={local(0x24)} class={local(0x50)} key={local(0x4C)}"
        f" menus={local(0x38) & 1},{local(0x3C) & 1} drag={own(0x18)} position={own(0xC)}"
        f" target={own(0x14, '<f'):.4f} drawing={local(0x40) & 1} model={own(0x10)} distance={own(0)}"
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
