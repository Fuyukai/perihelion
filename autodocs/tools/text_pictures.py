#!/usr/bin/env python3
"""Compares pictures of the dialogue scene with screenshots of the original.

    text_pictures.py record PROBE PREFIX FRAMES > probe-with-screenshots
    text_pictures.py compare TRACE OURS PREFIX

`record` changes a probe for tools/melon so that it takes a screenshot of each of
the first FRAMES frames after the trace starts. `compare` takes the trace that
this probe prints, and the directory from `perihelion-tool dialogue --pictures`.
It needs numpy.
"""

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


def compare(trace: str, ours: str, prefix: str) -> None:
    """Prints every pass whose lower screen differs where the scene in 3D is covered."""
    import numpy as np

    starts = [int(line.split()[1]) for line in open(trace) if line.startswith("exec")]
    ends = starts[1:]
    compared = covered = 0

    for path in sorted(Path(ours).glob("*.rgba")):
        index = int(path.stem)
        if index >= len(ends):
            continue

        frame = ends[index] + DISPLAY_DELAY
        screenshot = Path(f"{prefix}{frame:05d}.ppm")
        if not screenshot.exists():
            continue

        size = WIDTH * HEIGHT * 2 * 3
        screens = np.frombuffer(screenshot.read_bytes()[-size:], np.uint8)
        original = screens.reshape(HEIGHT * 2, WIDTH, 3)[HEIGHT:]
        picture = np.fromfile(path, np.uint8).reshape(HEIGHT, WIDTH, 4)

        mask = picture[..., 3] > 0
        different = int(((original != picture[..., :3]).any(2) & mask).sum())
        compared += 1
        covered += int(mask.sum())
        if different:
            print(f"pass {index} frame {frame}: {different} pixels differ")

    print(f"{compared} pictures, {covered} pixels compared")


def main() -> None:
    match sys.argv[1:]:
        case ["record", probe, prefix, frames]:
            record(probe, prefix, int(frames))
        case ["compare", trace, ours, prefix]:
            compare(trace, ours, prefix)
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main()
