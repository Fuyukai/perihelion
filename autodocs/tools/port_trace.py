"""Condenses a trace of the original's space port for comparison.

Usage: port_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/space-port.md gives.
Output matches `perihelion-tool port`: the view, the clock, whether the fleet has left a port
before, and whether the ground was in view when the scene starts, and then the input and the
resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020efa5c"
# Frames that a pass can take when it loads the models of the other view.
LONGEST_LOAD = 120
MENU, FLAGS, VIEW = "020f3f00", "027e0060", "020dbac0"


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    registers = {key: int(value, 16) for key, value in re.findall(r" (r\d+|sp)=([0-9a-f]+)", line)}
    signed = lambda value: value - (value >> 31 << 32)
    word = lambda address: struct.unpack_from("<i", memory[FLAGS], address - 0x60)[0]
    half = lambda address: struct.unpack_from("<H", memory[FLAGS], address - 0x60)[0]
    local = lambda offset: struct.unpack_from("<i", memory["027e3a00"], registers["sp"] + offset - 0x27E3A00)[0]
    menu = lambda offset: struct.unpack_from("<i", memory[MENU], offset)[0]
    view = lambda address: struct.unpack_from("<i", memory[VIEW], address - 0xBAC0)[0]
    number, address = line.split()[1:3]
    if address != LOOP:
        return {
            "frame": int(number),
            "is_loop": False,
            "start": f"{view(0xBAC8)} {word(0xA0)} {word(0xFC)} {view(0xBAD8)}",
        }

    chosen = menu(0x20)
    card = f"{chosen} {[local(offset) for offset in (0x3C, 0x38)]}" if chosen not in (-1, 100) else None
    return {
        "frame": int(number),
        "is_loop": True,
        "stack": registers["sp"],
        "input": f"in {word(0xF0)} {half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"mode={registers['r4']} departing={int(local(0x28) != 0)} rest={local(0x24)}"
        f" port={[local(offset) for offset in (0x50, 0x4C, 0x48)]}"
        f" planet={[local(0x44), signed(registers['r11']), local(0x40)]}"
        f" slide={registers['r6']} card={card} panel={menu(0x30)} gate={menu(0x38)}"
        f" light={word(0x12C)} ground={view(0xBAD8)} clock={word(0xA0)}",
    }


def main():
    lines = [read(line) for line in open(sys.argv[1]) if line.startswith("exec")]
    start = next(at for at in range(1, len(lines)) if lines[at]["is_loop"] and not lines[at - 1]["is_loop"])

    print("start", lines[start - 1]["start"])
    for at in range(start, len(lines) - 1):
        if not lines[at + 1]["is_loop"] or lines[at + 1]["frame"] - lines[at]["frame"] > LONGEST_LOAD:
            break
        print(f"{lines[at]['input']} | {lines[at + 1]['state']}")


if __name__ == "__main__":
    main()
