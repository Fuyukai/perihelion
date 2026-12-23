"""Runs the original script interpreter in a CPU emulator, for comparison.

Output matches `perihelion-tool run-all`: one line for each script group, with
the outcome, segment count, last segment, and a digest of the changed state.

Usage: script_oracle.py ROM SAVE_STATE [LIMIT]
Needs the `unicorn` package.
"""

import struct
import sys

from unicorn import UC_ARCH_ARM, UC_HOOK_CODE, UC_MODE_ARM, Uc, UcError
from unicorn.arm_const import UC_ARM_REG_LR, UC_ARM_REG_PC, UC_ARM_REG_R0, UC_ARM_REG_R1, UC_ARM_REG_SP

MAIN, ITCM, DTCM = 0x02000000, 0x01FF8000, 0x027E0000
TEXT_BUFFER, RETURN, STACK = 0x03000000, 0x03100000, 0x03200000
PROCESS, LOAD_TEXT = 0x01FF864C, 0x02033ABC

# Native effects that the port's comparison host also drops: sound, areas,
# enemy setup, ship resets, and unlock updates.
STUBS = [
    0x02028338, 0x02028444, 0x02027FD8, 0x02027F2C, 0x0202939C, 0x0203F930,
    0x0203239C, 0x02032424, 0x020323F8, 0x02031B10, 0x020340BC,
]

# The diagnostic that precedes termination, and termination itself.
TERMINATE = [0x02033C20, 0x02042A64]

ARRAY = DTCM + 0x1F4
NEXT_SEGMENT, PARAMETERS, NEXT_SCENE = ARRAY + 0x4D * 2, ARRAY + 0x4E * 2, ARRAY + 0x2B * 2
CONTEXT, GAME_STATE, TABLES, SEED = 0x020DDE8C, 0x020DDBEC, 0x020DBB0C, 0x0207414C


def sections(state):
    offset, found = 16, {}
    while offset + 16 <= len(state):
        name, size = state[offset : offset + 4].decode(), struct.unpack_from("<I", state, offset + 4)[0]
        found[name] = state[offset + 16 : offset + size]
        offset += size
    return found


def script_file(rom):
    start = rom.index(b"scx\0\0\0\0\0\xbf;\0\0")
    return rom[start:]


class Oracle:
    def __init__(self, rom, state, stubs, terminate):
        parts = sections(state)
        self.main = parts["NDSG"][4 : 4 + 0x400000]
        self.itcm = parts["CP15"][12 : 12 + 0x8000]
        self.dtcm = parts["CP15"][12 + 0x8000 : 12 + 0xC000]
        self.scx = script_file(rom)
        self.stubs, self.terminate = stubs, terminate

        self.uc = Uc(UC_ARCH_ARM, UC_MODE_ARM)
        self.uc.mem_map(MAIN, 0x400000)
        self.uc.mem_map(ITCM, 0x8000)
        self.uc.mem_map(DTCM, 0x4000)
        self.uc.mem_map(TEXT_BUFFER, 0x300000)
        for address in [LOAD_TEXT, *stubs, *terminate]:
            self.uc.hook_add(UC_HOOK_CODE, self.on_call, begin=address, end=address)

    def word(self, address):
        return struct.unpack("<I", self.uc.mem_read(address, 4))[0]

    def half(self, address):
        return struct.unpack("<H", self.uc.mem_read(address, 2))[0]

    def on_call(self, uc, address, _size, _data):
        if address in self.terminate:
            self.outcome = "fault"
            uc.emu_stop()
            return

        if address == LOAD_TEXT:
            if self.count == self.limit:
                self.outcome = "limit"
                uc.emu_stop()
                return
            self.count += 1
            segment = uc.reg_read(UC_ARM_REG_R1)
            offset = struct.unpack_from("<I", self.scx, 0x58 + segment * 4)[0]
            text = self.scx[offset : self.scx.index(b"\0", offset) + 1] if offset else b"\0"
            uc.mem_write(TEXT_BUFFER, text)
            segments = self.word(GAME_STATE + 0x10)
            uc.mem_write(segments + segment * 0x1C + 4, struct.pack("<I", TEXT_BUFFER))

        uc.reg_write(UC_ARM_REG_PC, uc.reg_read(UC_ARM_REG_LR))

    def run(self, segment, limit):
        uc = self.uc
        uc.mem_write(MAIN, self.main)
        uc.mem_write(ITCM, self.itcm)
        uc.mem_write(DTCM, self.dtcm)
        uc.mem_write(NEXT_SEGMENT, struct.pack("<H", segment))
        uc.mem_write(CONTEXT + 0x14, bytes(4))
        uc.reg_write(UC_ARM_REG_SP, STACK)
        uc.reg_write(UC_ARM_REG_LR, RETURN)
        self.count, self.limit, self.outcome = 0, limit, None
        try:
            uc.emu_start(PROCESS, RETURN, timeout=60_000_000)
        except UcError as error:
            self.outcome = f"error:{error}@{uc.reg_read(UC_ARM_REG_PC):#x}"
        if self.outcome is None:
            routed = uc.reg_read(UC_ARM_REG_R0) == 1
            self.outcome = f"scene:{self.half(NEXT_SCENE)}" if routed else "stop"
        return f"{self.outcome} {self.count} {self.half(NEXT_SEGMENT)} {self.digest():08x}"

    def digest(self):
        uc = self.uc
        variables = uc.mem_read(self.word(GAME_STATE + 0x24), 2096 * 4)
        data = b"".join(bytes(variables[i : i + 2]) for i in range(2, len(variables), 4))
        data += bytes(uc.mem_read(PARAMETERS, 4)) + bytes(uc.mem_read(SEED, 4))
        for index in range(17):
            base = self.word(TABLES + index * 4)
            data += bytes(uc.mem_read(base, 4 + self.half(base) * self.half(base + 2) * 2))
        data += bytes(uc.mem_read(self.word(0x02035284), 0x8C))
        data += bytes(uc.mem_read(self.word(0x02035288), 0x174 * 10))
        value = 0x811C9DC5
        for byte in data:
            value = (value ^ byte) * 0x01000193 & 0xFFFFFFFF
        return value


def main():
    rom = open(sys.argv[1], "rb").read()
    state = open(sys.argv[2], "rb").read()
    limit = int(sys.argv[3]) if len(sys.argv) > 3 else 2000

    oracle = Oracle(rom, state, STUBS, TERMINATE)

    scx, group = oracle.scx, 0
    count = struct.unpack_from("<I", scx, 8)[0]
    for segment in range(count):
        if struct.unpack_from("<H", scx, 0x58 + count * 4 + segment * 0x1C)[0] == group:
            print(group, oracle.run(segment, limit), flush=True)
            group += 1


if __name__ == "__main__":
    main()
