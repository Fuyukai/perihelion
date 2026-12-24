"""Condenses a trace of the original's battle for comparison.

Usage: battle_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/battle.md gives.
Output matches `perihelion-tool fight`: the clock and the random numbers when the scene starts, and then the
input and the resulting state of each pass of its main loop, with every variable and cell that changed.
What the player sees follows if the probe also shows the camera (020d6034), the seat (020d6424), and the focus (020dba50).
"""

import re
import struct
import sys

INIT, UPDATE = "020ed41c", "020f06f8"
DICE, SEED, FLAGS, STATE = "02074134", "0207414c", "027e0060", "020f5d80"
VARIABLES, PARTY = "022897e0", "021bcf00"
CAMERA, SEAT, FOCUS = "020d6034", "020d6424", "020dba50"
COLUMNS = 279
# The scene writes the player's orders to these at once, and ours only before the next step.
ORDERS = {1145, 1230, 1233, 1234, 1236}


def read(line):
    memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
    flag = lambda address: struct.unpack_from("<i", memory[FLAGS], address - 0x60)[0]
    half = lambda address: struct.unpack_from("<H", memory[FLAGS], address - 0x60)[0]
    state = lambda offset: struct.unpack_from("<i", memory[STATE], offset)[0]
    values = struct.unpack(f"<{len(memory[VARIABLES]) // 2}h", memory[VARIABLES])[1::2]

    return {
        "clock": flag(0xA0),
        "dice": struct.unpack_from("<q", memory[DICE])[0],
        "view": view(memory),
        "variables": values,
        "party": struct.unpack(f"<{(len(memory[PARTY]) - 4) // 2}H", memory[PARTY][4:]),
        "input": f"{flag(0xF0)} {half(0x64)} {half(0x68)} {flag(0x78)} {flag(0x74)} {flag(0x70)} {flag(0x6C)}",
        "state": f"outcome={flag(0x13C) + 1} event={state(0x3C)} glow={flag(0x14C)} film={flag(0xBC)}"
        f" wait={max(state(0x2C), -1)} seed={struct.unpack_from('<I', memory[SEED])[0]:08x}",
    }


def view(memory):
    """Describes what the player sees, if the trace has it."""
    if CAMERA not in memory:
        return ""

    numbers = lambda key, form, at=0: struct.unpack_from(f"<{form}", memory[key], at)
    places = numbers(STATE, "10f", 0x188 + 40) + numbers(STATE, "2f", 0x118)
    return (
        f" | dice={numbers(DICE, 'q')[0]} focus={numbers(FOCUS, 'i', 8)[0]} shock={numbers(STATE, 'i', 0x38)[0]}"
        f" eye={list(numbers(CAMERA, '3i'))} angles={list(numbers(CAMERA, '2H', 28))}"
        f" seat={list(numbers(SEAT, '3i'))} places={[int(place) for place in places]}"
    )


def changes(before, after):
    pairs = enumerate(zip(before["variables"], after["variables"]))
    variables = [f"{at}:{new}" for at, (old, new) in pairs if old != new and at not in ORDERS]
    pairs = enumerate(zip(before["party"], after["party"]))
    cells = [f"{at // COLUMNS}/{at % COLUMNS}:{new}" for at, (old, new) in pairs if old != new]
    return " ".join(variables + cells)


def main():
    pattern = re.compile(rf"exec \d+ ({INIT}|{UPDATE})")
    lines = [read(line) for line in open(sys.argv[1]) if pattern.match(line)]
    print("start", lines[0]["clock"], lines[0]["dice"])

    for line, after in zip(lines[1:], lines[2:]):
        print(f"in {line['input']} | {after['state']} {changes(line, after)}{after['view']}")


if __name__ == "__main__":
    main()
