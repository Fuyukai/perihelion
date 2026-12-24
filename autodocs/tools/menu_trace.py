"""Condenses a trace of the original's title menu for comparison.

Usage: menu_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/title-menu.md gives.
Output matches `perihelion-tool menu`: whether the database opens and the clock when the scene
starts, and then the input and the resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020f1440"
FLAGS, ENTRY = "027e0060", "020dbad0"
STACK = 0x27E3A00


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    registers = {key: int(value, 16) for key, value in re.findall(r" (r\d+|sp)=([0-9a-f]+)", line)}
    word = lambda address: struct.unpack_from("<i", memory[FLAGS], address - 0x60)[0]
    half = lambda address: struct.unpack_from("<H", memory[FLAGS], address - 0x60)[0]
    if line.split()[2] != LOOP:
        opens, _ = struct.unpack_from("<ii", memory[ENTRY])
        return {"is_loop": False, "start": f"{opens} {word(0xA0)}"}

    stack = registers["sp"] - STACK
    local = lambda offset: struct.unpack_from("<i", memory["027e3a00"], stack + offset)[0]
    rows = [local(0x48 + at * 4) for at in range(4)] + [local(0x34 + at * 4) for at in range(5)]
    return {
        "is_loop": True,
        "phase": word(0xF0),
        # The loop reads the input right after this point, so these are what the pass before it saw.
        "last_input": f"{half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"state={registers['r11']} blend={word(0x14C)} timer={local(0xC)} rows={rows}"
        f" leaving={int(word(0x8C) == 2)} clock={word(0xA0)}",
    }


def main():
    lines = [read(line) for line in open(sys.argv[1]) if line.startswith("exec")]
    start = next(at for at in range(1, len(lines)) if lines[at]["is_loop"] and not lines[at - 1]["is_loop"])

    print("start", lines[start - 1]["start"])
    for at in range(start, len(lines) - 1):
        if not lines[at + 1]["is_loop"]:
            break
        print(f"in {lines[at]['phase']} {lines[at + 1]['last_input']} | {lines[at + 1]['state']}")


if __name__ == "__main__":
    main()
