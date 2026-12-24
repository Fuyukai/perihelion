"""Condenses a trace of the original's dialogue scene for comparison.

Usage: text_trace.py TRACE > OUTPUT
TRACE comes from tools/melon, with the probe that autodocs/dialogue.md gives.
Output matches `perihelion-tool dialogue`: the input and the resulting state of
each pass of the scene's main loop, until the scene has disappeared.
"""

import re
import struct
import sys

ARRAY, DATA, CONTEXT, FLAGS = "027e01f4", "020e0f18", "020dde8c", "027e0060"
FIELDS = {"wait": 0x22, "rate": 0x45, "hold": 0x16, "action": 0x33, "advance": 0x12, "speaker": 0x32}


def main():
    phase = None
    is_leaving = False
    for line in open(sys.argv[1]):
        if not line.startswith("exec"):
            continue

        memory = {key: bytes.fromhex(value) for key, value in re.findall(r" ([0-9a-f]{8})=([0-9a-f]+)", line)}
        array = struct.unpack(f"<{len(memory[ARRAY]) // 2}h", memory[ARRAY])
        data = struct.unpack(f"<{len(memory[DATA]) // 4}i", memory[DATA])
        flags = memory[FLAGS]
        word = lambda address: struct.unpack_from("<i", flags, address - 0x60)[0]
        half = lambda address: struct.unpack_from("<H", flags, address - 0x60)[0]
        glyphs = memory[next(key for key in memory if key not in (ARRAY, DATA, CONTEXT, FLAGS))]

        now, phase = phase, word(0xF0)
        if now is None:
            continue

        # The scene may start again after it disappeared.
        if is_leaving and word(0x134) == -1:
            return

        is_leaving = word(0x134) != -1

        shown = []
        for index in range(data[42]):
            tag, _, _, _, code, x, y, _, delay, fired, palette = struct.unpack_from("<11i", glyphs, index * 44)
            shown.append(f"c:{delay}:{fired}" if tag >= 0 else f"{-tag}:{code}:{x}:{y}:{delay}:{palette}")

        lanes = []
        for lane in range(2):
            lanes.append(f"{word(0x16C + lane * 4)}:{word(0x174 + lane * 4)}:{word(0x1C4 + lane * 12)}")

        state = " ".join(f"{name}={array[index]}" for name, index in FIELDS.items())
        print(
            f"in {now} {half(0x64)} {half(0x68)} {word(0x78)} {word(0x74)}"
            f" | {array[0x4D]} {struct.unpack_from('<I', memory[CONTEXT], 4)[0]} {state} gate={data[24]}"
            f" lanes={' '.join(lanes)} | {' '.join(shown)}"
        )


if __name__ == "__main__":
    main()
