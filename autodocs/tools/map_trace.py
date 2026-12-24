"""Condenses a trace of the original's star map for comparison.

Usage: map_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/star-map.md gives.
Output matches `perihelion-tool map`: the clock, the random numbers, and the distances
along the route when the map opens, and then the input and the resulting state of each pass of its main loop.
"""

import re
import struct
import sys

ROUTE, SCRATCH, FLAGS, DICE = "020dbae0", "020f3e20", "027e0060", "02074134"
APPROACH = 100000


def main():
    last, is_open = None, False
    for line in open(sys.argv[1]):
        if not line.startswith("exec"):
            continue

        memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
        route = struct.unpack("<92i", memory[ROUTE])
        scratch = struct.unpack("<15i", memory[SCRATCH])
        flags = memory[FLAGS]
        word = lambda address: struct.unpack_from("<i", flags, address - 0x60)[0]
        half = lambda address: struct.unpack_from("<H", flags, address - 0x60)[0]
        dice = struct.unpack_from("<q", memory[DICE])[0]
        depth, target = scratch[3], scratch[6]

        phase, last = last, word(0xF0)
        if not is_open:
            is_open = depth == target - APPROACH
            if is_open:
                # The scene before this one can still have changed the distances.
                print("start", word(0xA0), dice, *route[60:92])
            continue

        length = route[0]
        nodes, legs = route[28 : 28 + length + 1], route[60 : 60 + length]
        fleet = [word(0xDC), word(0xD8), word(0xD4)]
        print(
            f"in {phase} {half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}"
            f" | remaining={word(0xCC)} nodes={list(nodes)} legs={list(legs)}"
            f" depth={depth} target={target} fleet={fleet} clock={word(0xA0)} dice={dice}"
        )


if __name__ == "__main__":
    main()
