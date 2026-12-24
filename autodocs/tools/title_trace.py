"""Condenses a trace of the original's title screen for comparison.

Usage: title_trace.py TRACE [finished] [again] > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/title.md gives.
`finished` says that the game was finished, and `again` that this is not the first scene.
Output matches `perihelion-tool title`: the clock, the random numbers, and whether there was a scene
before when the scene starts, and then the input and the resulting state of each pass of its main loop.
"""

import re
import struct
import sys

LOOP = "020ef508"
CAMERA, DICE, FLAGS, SHIP = "020d6034", "02074134", "027e0060", "020f28e0"
STACK = 0x27E3A00

FACTOR, STEP, LIMIT = 0x5D588B656C078965, 0x269EC3, 1 << 64
# Random numbers that are used before the first pass: the dust, the ship, and the camera.
THROWN = 100 * 4 + 1 + 4


def signed(value):
    return value - LIMIT if value >> 63 else value


def rewind(state, count):
    inverse = pow(FACTOR, -1, LIMIT)
    for _ in range(count):
        state = (state - STEP) * inverse % LIMIT
    return state


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    if line.split()[2] != LOOP:
        return {"is_loop": False}

    registers = {key: int(value, 16) for key, value in re.findall(r" (r\d+|sp)=([0-9a-f]+)", line)}
    word = lambda address: struct.unpack_from("<i", memory[FLAGS], address - 0x60)[0]
    half = lambda address: struct.unpack_from("<H", memory[FLAGS], address - 0x60)[0]
    local = lambda offset: struct.unpack_from("<i", memory["027e3a00"], registers["sp"] - STACK + offset)[0]
    dice = struct.unpack_from("<Q", memory[DICE])[0]
    turn = registers["r7"] - (registers["r7"] >> 31 << 32)
    ship = struct.unpack_from("<i", memory[SHIP], 0xC)[0]
    target = list(struct.unpack_from("<3i", memory[CAMERA]))
    angles = list(struct.unpack_from("<2H", memory[CAMERA], 0x1C))
    distance = struct.unpack_from("<i", memory[CAMERA], 0x20)[0]

    return {
        "is_loop": True,
        "phase": word(0xF0),
        "clock": word(0xA0),
        "dice": dice,
        # The loop reads the input right after this point, so these are what the pass before it saw.
        "last_input": f"{half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)} {word(0x70)} {word(0x6C)}",
        "state": f"ship={ship} position={registers['r6']} shot={local(0x68)} turn={turn} target={target}"
        f" angles={angles} distance={distance} timer={local(0x64)} leaving={int(word(0x8C) == 2)}"
        f" clock={word(0xA0)} dice={signed(dice)}",
    }


def main():
    lines = [read(line) for line in open(sys.argv[1]) if line.startswith("exec")]
    start = next(at for at, line in enumerate(lines) if line["is_loop"])

    # Once the game was finished, the region of space is random too.
    thrown = THROWN + ("finished" in sys.argv)
    seed = signed(rewind(lines[start]["dice"], thrown))
    print("start", lines[start]["clock"], seed, int("again" in sys.argv))
    for at in range(start, len(lines) - 1):
        if not lines[at + 1]["is_loop"]:
            break
        print(f"in {lines[at]['phase']} {lines[at + 1]['last_input']} | {lines[at + 1]['state']}")


if __name__ == "__main__":
    main()
