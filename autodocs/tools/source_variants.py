"""Checks that scripts with random branches survive being decompiled and compiled.

Usage: python3 source_variants.py TOOL ROM [VARIANTS]

TOOL is perihelion-tool, which compares each script file with what its source gives.
"""

import random
import struct
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

HEADER_SIZE = 0x58
SEGMENT_SIZE = 0x1C
SHARES = (0.05, 0.3, 1.0)


def find_script(rom: bytes) -> int:
    """Returns the offset of the script file, which is the only one with its signature."""
    at = rom.index(b"scx\0\0\0\0\0")
    assert rom.find(b"scx\0\0\0\0\0", at + 1) < 0
    return at


def main() -> None:
    tool, path = sys.argv[1:3]
    variants = int(sys.argv[3]) if len(sys.argv) > 3 else 24

    rom = Path(path).read_bytes()
    at = find_script(rom)
    (count,) = struct.unpack_from("<I", rom, at + 8)
    # The last segment only marks the end.
    records = [at + HEADER_SIZE + count * 4 + id * SEGMENT_SIZE for id in range(count - 1)]
    groups = [struct.unpack_from("<H", rom, record)[0] for record in records]
    sizes = Counter(groups)

    failures = 0
    for seed in range(variants):
        chance = random.Random(seed)
        changed = bytearray(rom)
        for record, group in zip(records, groups):
            for target in range(record + 0x14, record + 0x18):
                if changed[target] != 0xFF and chance.random() < SHARES[seed % 3]:
                    changed[target] = chance.randrange(sizes[group])

        with tempfile.TemporaryDirectory() as directory:
            variant = Path(directory, "variant.nds")
            variant.write_bytes(changed)
            command = [tool, "--rom", variant, "decompile", Path(directory, "source")]
            result = subprocess.run(command, capture_output=True, text=True, check=False)
        if result.returncode:
            failures += 1
            print(f"variant {seed}: {result.stderr.strip()}")

    print(f"{variants} variants, {failures} failures")
    sys.exit(failures > 0)


if __name__ == "__main__":
    main()
