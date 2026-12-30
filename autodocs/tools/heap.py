"""Shows how full the original's heap is in save states.

Usage: heap.py [--blocks COUNT] SAVE_STATE [SAVE_STATE...]
With --blocks, also lists the largest blocks in use. Needs the `unicorn` package.
"""

import argparse
import struct

from script_oracle import MAIN, sections

HEAP_INFO, SCENE = 0x020E6B78, 0x020DBA40
HEADER = 0x20


class Heap:
    def __init__(self, path):
        with open(path, "rb") as state:
            self.main = sections(state.read())["NDSG"][4 : 4 + 0x400000]

        info = self.word(HEAP_INFO)
        self.start, self.end, descriptors = (self.word(info + offset) for offset in (8, 12, 16))
        self.free = self.blocks(self.word(descriptors + 4))
        self.used = self.blocks(self.word(descriptors + 8))

    def word(self, address):
        return struct.unpack_from("<I", self.main, address - MAIN)[0]

    def blocks(self, address):
        """Follows a list of blocks, and returns the address and size of each."""
        found = []
        while address:
            found.append((address, self.word(address + 8)))
            address = self.word(address + 4)
        return found

    def is_whole(self):
        """Tells whether the free and used blocks cover the heap exactly."""
        address = self.start
        for block, size in sorted(self.free + self.used):
            if block != address:
                return False
            address += size
        return address == self.end


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--blocks", type=int, default=0)
    parser.add_argument("states", nargs="+")
    options = parser.parse_args()

    for path in options.states:
        heap = Heap(path)
        sizes = [size for _, size in heap.free]
        note = "" if heap.is_whole() else ", LISTS DO NOT COVER THE HEAP"
        print(
            f"{path}: scene {heap.word(SCENE)}, {sum(sizes) / 1024:.0f} KiB free of {(heap.end - heap.start) / 1024:.0f}, "
            f"largest {max(sizes, default=0) / 1024:.0f}, {len(heap.used)} blocks in use{note}"
        )

        for address, size in sorted(heap.used, key=lambda block: -block[1])[: options.blocks]:
            print(f"    {address + HEADER:#010x}  {size / 1024:.1f} KiB")


main()
