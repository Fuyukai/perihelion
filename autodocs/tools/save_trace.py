"""Condenses a trace of the original's save screen for comparison.

Usage: save_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/saving.md gives.
Output matches `perihelion-tool save`: whether the screen loads, whether it was opened at a space
port, and the clock when the scene starts, and then the input and the resulting state of each pass
of its main loop.
"""

import re
import struct
import sys

LOOP = "020f2110"
LIST, FLAGS, MODE = "020f4040", "027e0060", "020dbaf4"
STACK, STACK_SIZE = 0x27E3A00, 0x200


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    registers = {key: int(value, 16) for key, value in re.findall(r" (r\d+|sp)=([0-9a-f]+)", line)}
    word = lambda address: struct.unpack_from("<i", memory[FLAGS], address - 0x60)[0]
    half = lambda address: struct.unpack_from("<H", memory[FLAGS], address - 0x60)[0]
    if line.split()[2] != LOOP:
        mode, at_port = struct.unpack_from("<ii", memory[MODE])
        return {"is_loop": False, "start": f"{mode} {at_port} {word(0xA0)}"}

    stack = registers["sp"] - STACK
    local = lambda offset, kind="i": struct.unpack_from("<" + kind, memory["027e3a00"], stack + offset)[0]
    menu = lambda offset, kind="i": struct.unpack_from("<" + kind, memory[LIST], offset)[0]
    state = local(0x48)
    notice = f"{local(0x54)} {local(0x50)} {local(0x14, 'f'):.4f}" if state in (5, 6) else None
    return {
        "is_loop": True,
        "phase": word(0xF0),
        # The loop reads the input right after this point, so these are what the pass before it saw.
        "last_input": f"{half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"state={state} notice={notice} slot={local(0x44)}"
        f" drag={menu(4)} position={menu(8)} target={menu(0x10, 'f'):.4f} clock={word(0xA0)}",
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
