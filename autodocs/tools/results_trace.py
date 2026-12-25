"""Condenses a trace of the original's screen after a battle for comparison.

Usage: results_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/results.md gives.
Output matches `perihelion-tool results`: the clock, the random numbers, and the money, fame, and
experience when the scene starts, and then the input and the resulting state of each pass of its
main loop.
"""

import re
import struct
import sys

INIT, LOOP = "020ee7f0", "020eee68"
CAMERA, DICE, FLAGS, GAINS = "020d6034", "02074134", "027e0060", "0228afe4"
STACK = 0x27E3A00


def signed(value):
    return value - (1 << 64) if value >> 63 else value


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    stack = int(re.search(r" sp=([0-9a-f]+)", line)[1], 16) - STACK
    word = lambda address: struct.unpack_from("<i", memory[FLAGS], address - 0x60)[0]
    half = lambda address: struct.unpack_from("<H", memory[FLAGS], address - 0x60)[0]
    dice = signed(struct.unpack_from("<Q", memory[DICE])[0])
    found = {"address": line.split()[2], "clock": word(0xA0), "dice": dice}
    if found["address"] != LOOP:
        return found | {"gains": struct.unpack_from("<6h", memory[GAINS])[1::2]}

    local = lambda offset, count: list(struct.unpack_from(f"<{count}i", memory["027e3a00"], stack + offset))
    page, count, turn, shot, state, position = local(0x78, 6)
    fame, shown_fame, experience, shown_experience, money, shown_money = local(0x90, 6)
    tallies = [(shown_fame, fame), (shown_experience, experience), (shown_money, money)]
    target = list(struct.unpack_from("<3i", memory[CAMERA]))
    angles = list(struct.unpack_from("<2H", memory[CAMERA], 0x1C))
    distance = struct.unpack_from("<i", memory[CAMERA], 0x20)[0]

    return found | {
        "phase": word(0xF0),
        # The loop reads the input right after this point, so these are what the pass before it saw.
        "last_input": f"{half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"outcome={word(0x13C)} state={state} page={page} count={count} tallies={tallies}"
        f" shot={shot} position={position} turn={turn} target={target} angles={angles} distance={distance}"
        f" leaving={int(word(0x8C) == 2)} clock={word(0xA0)} dice={dice}",
    }


def main():
    lines = [read(line) for line in open(sys.argv[1]) if re.match(rf"exec \d+ ({INIT}|{LOOP})", line)]
    print("start", lines[0]["clock"], lines[0]["dice"], *lines[0]["gains"])

    for line, after in zip(lines[1:], lines[2:]):
        print(f"in {line['phase']} {after['last_input']} | {after['state']}")


if __name__ == "__main__":
    main()
