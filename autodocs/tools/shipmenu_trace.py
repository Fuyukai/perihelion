"""Condenses a trace of the original's shipyard for comparison.

Usage: shipmenu_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/shipyard.md gives.
Output matches `perihelion-tool yard`: the page, the record of the ship at the dock, and the clock
when the scene starts, and then the input and the resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020ed488"
FLAGS = "027e0060"
STACK = "027e3300"
STATE = "020f40a0"
DOCK = "020dbac0"

FEWEST_ROWS = 5


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    word = lambda address, kind="<i": struct.unpack_from(kind, memory[FLAGS], address - 0x60)[0]
    local = lambda address, kind="<i": struct.unpack_from(kind, memory[STACK], address)[0]
    own = lambda address, kind="<i": struct.unpack_from(kind, memory[STATE], address)[0]
    dock = lambda address: struct.unpack_from("<i", memory[DOCK], address)[0]
    page = dock(4)
    if line.split()[2] != LOOP:
        return {"is_loop": False, "start": f"{page} {dock(0)} {word(0xA0)}"}

    is_finished = word(0x100) == 1
    is_leaving = word(0x8C) == 2
    stage = local(0x7C)
    inquiry = "None"
    if stage in (5, 6):
        inquiry = f"{local(0x6C)} {local(0x68)} {local(0x20, '<f'):.4f}"
    spent = [word(0x118), word(0x110), word(0x114)]
    returned = [word(0x10C), word(0x104), word(0x108)]
    return {
        "is_loop": True,
        "input": f"{word(0xF0)} {word(0x64, '<H')} {word(0x68, '<H')} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        # The page changes at once after a refit, but the screen does not.
        "state": f"page={3 if is_finished else page} stage={stage} inquiry={inquiry} blends={word(0x14C)},{word(0x150)}"
        f" rows={max(local(0x1C), FEWEST_ROWS)} selected={local(0x70)} class={local(0x78)} key={local(0x74)}"
        f" menus={local(0x58) & 1},{local(0x5C) & 1} drag={own(0) | own(0xC)} position={own(4)}"
        f" target={own(0x14, '<f'):.4f} credits={word(0xA8)} price={word(0x11C)} spent={spent} returned={returned}"
        f" name={memory[STACK][0xBC:0xC8].hex()} drawing={local(0x60) & 1} model={own(0x18)} distance={own(8)}"
        f" leaving={int(is_leaving)} clock={word(0xA0)}",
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
