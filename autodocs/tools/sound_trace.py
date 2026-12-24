"""Lists the sounds that the original asks for in a scene.

Usage: sound_trace.py TRACE LOOP [FRAME] > OUTPUT
TRACE comes from tools/melon, with the probes that autodocs/sound.md gives and one at LOOP, an
address in the main loop of the scene. The scene starts with the first pass after FRAME.
Output matches what `perihelion-tool` writes for `--sounds`: the pass, or "start" before the
first one, and the request.
"""

import re
import sys

CHANGE_MUSIC, STOP_MUSIC = 0x02027F2C, 0x02027FD8
PLAY_EFFECT, STOP_EFFECT = 0x02028008, 0x020281D4
# Where the volume of an effect that comes from a place is known.
PLAY_PLACED = 0x0202813C
PLAY_NUMBERED, PLAY_NAMED, STOP_RECORDING = 0x02028338, 0x020283C8, 0x02028444
USUAL_VOLUME = 42
# Where a change of music ends the music before it.
WITHIN_CHANGE = 0x02027F64


def signed(value):
    return value - (1 << 32) if value >> 31 else value


def text(address, shown):
    """Reads a text from the memory that the trace shows, such as the stack."""
    for start, data in shown.items():
        if start <= address < start + len(data):
            return data[address - start :].split(b"\0")[0].decode("ascii")

    return "?"


def describe(address, registers, shown):
    first, second = signed(registers["r0"]), signed(registers["r1"])
    if address == STOP_MUSIC and registers["lr"] == WITHIN_CHANGE:
        return None

    if address == PLAY_NAMED:
        return f"recording {text(registers['r0'], shown)}"

    if 0 in (registers["r0"] if address == PLAY_EFFECT else None, registers["r7"] if address == PLAY_PLACED else None):
        # The original often asks for no effect at all.
        return None

    if address == PLAY_PLACED:
        volume = registers["r6"]
        return f"effect {registers['r7']}" + (f" at {volume}" if volume != USUAL_VOLUME else "")

    return {
        CHANGE_MUSIC: f"music {first}",
        STOP_MUSIC: f"stop-music {first}",
        PLAY_EFFECT: f"effect {first}",
        STOP_EFFECT: f"stop-effect {first} {second}",
        PLAY_NUMBERED: f"recording {first:05}",
        STOP_RECORDING: "stop-recording",
    }.get(address)


def main():
    loop = int(sys.argv[2], 16)
    first_frame = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    number = -1

    for line in open(sys.argv[1]):
        if not line.startswith("exec"):
            continue

        _, frame, address = line.split()[:3]
        if int(frame) < first_frame:
            continue
        if int(address, 16) == loop:
            number += 1
            continue

        registers = {name: int(value, 16) for name, value in re.findall(r" (\w+)=([0-9a-f]+)", line)}
        shown = {
            int(start, 16): bytes.fromhex(data)
            for start, data in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)
        }
        request = describe(int(address, 16), registers, shown)
        if request:
            print("start" if number < 0 else number, request)


if __name__ == "__main__":
    main()
