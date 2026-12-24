#!/usr/bin/env python3
"""Compares pictures of a scene with screenshots of the original.

    pictures.py record PROBE PREFIX FRAMES > probe-with-screenshots
    pictures.py compare TRACE OURS PREFIX [FIRST]

`record` changes a probe for tools/melon so that it takes a screenshot of each of
the first FRAMES frames after the trace starts. `compare` takes the trace that
this probe prints, and the directory from `perihelion-tool` with `--pictures`.
FIRST is the number of passes in the trace before the first one that is compared.
Each pass draws one of the screens, which is the one that is compared. The original
shows it as drawn until the next pass ends, and then a copy with fewer colours, so both
are compared. During a fade, our files have no copy.
It needs numpy.
"""

import re
import struct
import sys
from pathlib import Path

WIDTH, HEIGHT = 256, 192

# Frames between the end of a pass and the screenshot that shows its picture.
DISPLAY_DELAY = 2


def record(probe: str, prefix: str, frames: int) -> None:
    """Prints the probe with its first frames recorded."""
    tracing = False

    for line in Path(probe).read_text().splitlines():
        tracing = tracing or line.startswith("exec")
        if not tracing or not line.startswith("run "):
            print(line)
            continue

        count = min(int(line[4:]), frames)
        if count:
            print(f"record {count} {prefix}")

        frames -= count
        if not frames:
            return


def compare(trace: str, ours: str, prefix: str, first: int) -> None:
    """Prints every pass whose screen differs."""
    import numpy as np

    lines = [line for line in open(trace) if line.startswith("exec")][first:]
    ends = [int(line.split()[1]) for line in lines[1:]]
    lower = [is_lower(line) for line in lines]
    compared = [0, 0]
    copies = 0
    wrong = [0, 0]

    def shown_from(index: int) -> int:
        # When a pass ends late, the next one ends in the same frame. Its picture was on time.
        is_late = ends[index + 1 : index + 2] == [ends[index]]
        return ends[index] + DISPLAY_DELAY - is_late

    for path in sorted(Path(ours).glob("*.rgb")):
        index = int(path.stem)
        if index >= len(ends):
            continue

        pictures = np.fromfile(path, np.uint8).reshape(-1, HEIGHT, WIDTH, 3)
        for is_copy, picture in enumerate(pictures):
            if index + is_copy >= len(ends):
                continue

            frame = shown_from(index + is_copy)
            screenshot = Path(f"{prefix}{frame:05d}.ppm")
            if not screenshot.exists():
                continue

            size = WIDTH * HEIGHT * 2 * 3
            screens = np.frombuffer(screenshot.read_bytes()[-size:], np.uint8)
            original = screens.reshape(2, HEIGHT, WIDTH, 3)[int(lower[index])]

            different = (original != picture).any(2)
            compared[lower[index]] += 1
            copies += is_copy
            if different.any():
                wrong[lower[index]] += 1
                y, x = np.argwhere(different)[0]
                name = ("lower" if lower[index] else "upper") + (" copy" if is_copy else "")
                print(f"pass {index} frame {frame}: {name}, {int(different.sum())} pixels differ, first at {x}, {y}")

    print(
        f"{wrong[1]} of {compared[1]} lower and {wrong[0]} of {compared[0]} upper pictures differ"
        f" ({copies} are copies)"
    )


def is_lower(line: str) -> bool:
    """Tells whether the pass that starts at a line of the trace draws the lower screen."""
    flags = re.search(r" 027e0060=([0-9a-f]+)", line)[1]
    return struct.unpack_from("<i", bytes.fromhex(flags), 0x90)[0] == 1


def main() -> None:
    match sys.argv[1:]:
        case ["record", probe, prefix, frames]:
            record(probe, prefix, int(frames))
        case ["compare", trace, ours, prefix, *first]:
            compare(trace, ours, prefix, int(first[0]) if first else 0)
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main()
