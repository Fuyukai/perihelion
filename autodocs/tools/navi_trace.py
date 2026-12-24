"""Condenses a trace of the original's voyage scene for comparison.

Usage: navi_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/voyage.md gives.
Output matches `perihelion-tool voyage`: the clock, the random numbers, and the distances
along the route when the voyage starts, and then the input and the resulting state of each
pass of its main loop.
"""

import re
import struct
import sys

ROUTE, FLAGS, DICE, STACK = "020dbae0", "027e0060", "02074134", "027e3a00"


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    word = lambda address: struct.unpack_from("<i", memory[FLAGS], address - 0x60)[0]
    half = lambda address: struct.unpack_from("<H", memory[FLAGS], address - 0x60)[0]
    local = lambda address, kind="i": struct.unpack_from("<" + kind, memory[STACK], address - 0x3A00)[0]
    route = struct.unpack("<92i", memory[ROUTE])
    length = route[0]

    return {
        "frame": int(line.split()[1]),
        "passes": local(0x3AB4),
        "clock": word(0xA0),
        "dice": struct.unpack_from("<q", memory[DICE])[0],
        "legs": route[60:92],
        "input": f"in {word(0xF0)} {half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"distance={local(0x3AA0)} pace={local(0x3AA4, 'I'):08x} remaining={local(0x3AA8, 'I'):08x}"
        f" hurrying={local(0x3AAC)} passes={local(0x3AB4)} nodes={list(route[28 : 28 + length])}"
        f" legs={list(route[60 : 60 + length])} fleet={word(0xB8)} film={word(0xBC)}"
        f" clock={word(0xA0)} dice={struct.unpack_from('<q', memory[DICE])[0]}",
    }


def main():
    lines = [read(line) for line in open(sys.argv[1]) if line.startswith("exec")]
    follows = lambda at: at > 0 and lines[at]["frame"] - lines[at - 1]["frame"] <= 2
    # Other scenes can run through the same address.
    start = next(at for at in range(len(lines)) if not follows(at) and lines[at]["passes"] == 0)

    first = lines[start]
    print("start", first["clock"], first["dice"], *first["legs"])
    for at in range(start, len(lines) - 1):
        if not follows(at + 1):
            break
        print(f"{lines[at]['input']} | {lines[at + 1]['state']}")


if __name__ == "__main__":
    main()
