"""Disassembles code from the memory of a save state, overlays included.

Usage: disassemble.py SAVE_STATE ADDRESS [ADDRESS...]
Each function is followed to its last return. Values loaded from literal pools
are shown. Needs the `capstone` package.
"""

import sys

from capstone import CS_ARCH_ARM, CS_MODE_ARM, Cs

from script_oracle import DTCM, ITCM, MAIN, sections


class Memory:
    def __init__(self, path):
        parts = sections(open(path, "rb").read())
        self.regions = [
            (MAIN, parts["NDSG"][4 : 4 + 0x400000]),
            (ITCM, parts["CP15"][12 : 12 + 0x8000]),
            (DTCM, parts["CP15"][12 + 0x8000 : 12 + 0xC000]),
        ]

    def read(self, address, size):
        for base, data in self.regions:
            if base <= address < base + len(data):
                return data[address - base : address - base + size]
        return b""

    def word(self, address):
        return int.from_bytes(self.read(address, 4), "little")


def function(memory, start):
    engine = Cs(CS_ARCH_ARM, CS_MODE_ARM)
    address, furthest = start, start

    while True:
        code = memory.read(address, 4)
        found = next(engine.disasm(code, address), None)
        if found is None:
            print(f"{address:08x}  .word {memory.word(address):#x}")
            address += 4
            continue

        note = ""
        if "[pc, #" in found.op_str:
            offset = int(found.op_str.split("#")[1].split("]")[0], 0)
            note = f"  ; {memory.word(address + 8 + offset):#x}"
        print(f"{address:08x}  {found.mnemonic:8}{found.op_str}{note}")

        if found.mnemonic[0] == "b" and found.op_str.startswith("#") and not found.mnemonic.startswith("bl"):
            target = int(found.op_str[1:], 0)
            if start <= target < start + 0x4000:
                furthest = max(furthest, target)

        ends = found.mnemonic in ("bx", "b") or (found.mnemonic in ("pop", "ldm") and "pc" in found.op_str)
        if ends and address >= furthest:
            return
        address += 4


def main():
    memory = Memory(sys.argv[1])
    for address in sys.argv[2:]:
        print(f"--- {address}")
        function(memory, int(address, 16))


if __name__ == "__main__":
    main()
