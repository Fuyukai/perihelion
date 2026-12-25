#!/usr/bin/env python3
"""Turns save states of melonDS version 7.1 into version 13.0, which melonDS 1.1 loads.

Usage: upgrade_state.py TEMPLATE OLD NEW
TEMPLATE is any state of version 13.0 from the same game. It gives what the old version did not
save. States of version 7.1 come from development builds of early 2021.

Sections are read in step with the template, and each has to end where both end. Two things
do not fit the new version even where the layout does:

- The ARM7 usually waits inside the BIOS. The scripted melonDS has a BIOS of its own, so the call
  is finished as the original BIOS would. If the ARM7 is busy, its idle thread is what waits
  there, and goes on from registers in memory.
- With the JIT, the old version saved outdated instructions as the next ones.
"""

import struct
import sys
from pathlib import Path

HEADER = 16
OLD_VERSION, NEW_VERSION = (7, 1), (13, 0)

MAIN_MEMORY, NEW_MAIN_MEMORY = 0x400000, 0x1000000
SHARED_MEMORY, ARM7_MEMORY = 0x8000, 0x10000
CODE_MEMORY = 0x8000

# Events have a place each in the list. The new version has one for the clock after the first three.
OLD_EVENTS, NEW_EVENTS = 15, 17
FIRST_EVENTS, SHARED_EVENTS = 3, 9
SOUND_EVENT, CLOCK_EVENT = 1, 3
NO_EVENT = 0xFFFFFFFF
# Numbers that the old version gave to functions of events with more than one.
EVENT_FUNCTIONS = {0: 1, 1: 0, 2: 2, 7: 1}
SOUND_INTERVAL = 1024
CLOCK_INTERVAL = 1023

VERTEX, VERTICES, TEMPORARY_VERTICES = 56, 6144 * 2, 4
POLYGON, POLYGONS = 188, 2048 * 2
FIFO_HEADER = 12
# Where the 3D hardware has the distance from which polygons of a single dot are not drawn.
DOT_LIMIT = 2 * FIFO_HEADER + (256 + 4) * 8 + 6 * 4 + 275
STATUS, THUMB = 18, 0x20
STACK, LINK, PROGRAM = 13, 14, 15
BIOS_END = 0x4000

# Where the game keeps the registers of the idle thread of the ARM7: status, all from R0 to R15,
# and the stack of the supervisor.
IDLE_THREAD, THREAD_WORDS = 0x38077C8, 18


class Merge:
    """Builds a section from an old one and the one of the template."""

    def __init__(self, old: bytes, template: bytes) -> None:
        self.old, self.template = old, template
        self.read = self.passed = 0
        self.new = bytearray()

    def take(self, size: int) -> bytes:
        """Reads from the old section only."""
        self.read += size
        return self.old[self.read - size : self.read]

    def put(self, data: bytes) -> None:
        """Writes in place of what the template has."""
        self.passed += len(data)
        self.new += data

    def copy(self, size: int) -> None:
        """Goes on in both, with what is old."""
        self.put(self.take(size))

    def keep(self, size: int) -> None:
        """Goes on in the template only."""
        self.put(self.template[self.passed : self.passed + size])

    def finish(self) -> bytes:
        """Returns the new section, which has to be complete."""
        assert self.read == len(self.old), (self.read, len(self.old))
        assert self.passed == len(self.template), (self.passed, len(self.template))
        return bytes(self.new)


def sections(state: bytes, version: tuple[int, int]) -> dict[str, bytes]:
    """Returns the sections of a state by their names."""
    assert state[:4] == b"MELN" and struct.unpack_from("<HH", state, 4) == version, "wrong version"

    found = {}
    at = HEADER
    while at < len(state):
        size = struct.unpack_from("<I", state, at + 4)[0]
        found[state[at : at + 4].decode()] = state[at + HEADER : at + size]
        at += size

    return found


def merge_system(merge: Merge) -> None:
    """Memory, interrupts, timers, and events."""
    merge.keep(4)
    merge.copy(MAIN_MEMORY)
    merge.put(bytes(NEW_MAIN_MEMORY - MAIN_MEMORY))
    merge.copy(SHARED_MEMORY + ARM7_MEMORY)
    merge.copy(4 + 32 + 2 + 3 * 8)
    merge.put(bytes(8))
    merge.copy(2 + 3 * 2 + 4 * 2)
    merge.copy(2 * (FIFO_HEADER + 16 * 4))
    merge.copy(2 * 2 + 4 + 8 * 12 + 2 + 2 * 8 + 4 * 4)

    events = [struct.unpack("<IQI", merge.take(16)) for _ in range(OLD_EVENTS)]
    mask = struct.unpack("<I", merge.take(4))[0]
    times = merge.take(7 * 8)
    now = struct.unpack_from("<Q", times, 4 * 8)[0]

    new = [(0, 0, 0)] * NEW_EVENTS
    new_mask = 0
    for place, (function, time, parameter) in enumerate(events[:SHARED_EVENTS]):
        if function == NO_EVENT:
            continue

        # Sound now hears how much of its clock has gone by, which is half of that of the system.
        if place == SOUND_EVENT:
            parameter = SOUND_INTERVAL // 2

        moved = place + (place >= FIRST_EVENTS)
        new[moved] = (time, EVENT_FUNCTIONS.get(function, 0), parameter)
        new_mask |= (mask >> place & 1) << moved

    new[CLOCK_EVENT] = (now + CLOCK_INTERVAL, 0, 0)
    new_mask |= 1 << CLOCK_EVENT

    merge.put(b"".join(struct.pack("<QII", *event) for event in new))
    merge.put(struct.pack("<I", new_mask))
    merge.put(times)
    merge.copy(3 * 4)
    merge.copy(2)
    merge.put(bytes(2))
    merge.copy(2 + 1 + 4)


def merge_transfer(merge: Merge) -> None:
    """A DMA channel."""
    merge.copy(13 * 4)
    merge.put(bytes(3 * 4 + 256))


def merge_graphics(merge: Merge) -> None:
    """The 3D hardware."""

    def vertices(count: int) -> None:
        for _ in range(count):
            merge.copy(VERTEX)
            merge.put(bytes(8))

    # Everything up to the vertices, which the end of the section tells the size of.
    after = 5 * 4 + (FIFO_HEADER + 64 * 8) + 6 + 3 + 4 + 4 + 6 + 24 + 12 + 4 * 3 + 4 + 128
    lists = 7 * 4 + VERTICES * VERTEX + POLYGONS * POLYGON
    before = len(merge.old) - after - lists - TEMPORARY_VERTICES * VERTEX
    merge.copy(DOT_LIMIT)
    # The old version starts with 0 here, which hides distant polygons as small as a pixel. The
    # game never sets it, so what a DS starts with is right.
    merge.take(4)
    merge.keep(4)
    merge.copy(before - DOT_LIMIT - 4)
    vertices(TEMPORARY_VERTICES)
    merge.copy(7 * 4)
    vertices(VERTICES)
    merge.copy(POLYGONS * POLYGON)
    merge.copy(FIFO_HEADER + 64 * 8 + 5 * 4)
    # No polygons are waiting to be drawn, so one picture can be empty.
    merge.put(bytes(4) + b"\xff" * (2048 * 4))
    merge.copy(6 + 3 + 4 + 4 + 6 + 24 + 12 + 4 * 3 + 4 + 128)
    merge.keep(8 * 4)


def merge_sound(merge: Merge) -> None:
    """The sound channels."""
    merge.copy(2 + 1 + 2)
    merge.put(struct.pack("<2hII", 0, 0, SOUND_INTERVAL, 0))
    for _ in range(16):
        merge.copy(33)
        merge.put(bytes(6))
        merge.copy(66)
    merge.copy(2 * 51)


def merge_card(merge: Merge, memory: bytes) -> None:
    """The slot of the card. MEMORY is the old state of the chip for saves."""
    hold, _, position, data = struct.unpack("<IBIB", memory[-15:-5])

    merge.copy(2 + 4)
    merge.put(struct.pack("<BII", data, position, hold))
    merge.copy(8 + 4 + 0x4000 + 3 * 4 + 8)
    merge.take(2 * 4)
    merge.keep(2 * 4)


def merge_saves(merge: Merge, modes: bytes) -> None:
    """The chip for saves. MODES say how the card encrypts, and were in the slot."""
    merge.put(modes)
    merge.keep(4)
    merge.copy(len(merge.old) - 15)
    _, command, _, _, status, address = struct.unpack("<IBIBBI", merge.take(15))
    merge.put(struct.pack("<BIB", command, address, status))


def merge_clock(merge: Merge) -> None:
    """The clock, which goes on from the time of the template."""
    merge.copy(28)
    merge.copy(2)
    merge.keep(7)
    merge.copy(2 * 3 + 2)
    merge.keep(len(merge.template) - merge.passed)


def merge_wireless(merge: Merge) -> None:
    """The wireless hardware, of which only the memory matters without other players."""
    merge.copy(0x2000 + 0x1000)
    merge.take(len(merge.old) - merge.read)
    merge.keep(len(merge.template) - merge.passed)


class Memory:
    """What the processors read their instructions from."""

    def __init__(self, system: bytes, control: bytes) -> None:
        self.main = system[:MAIN_MEMORY]
        self.shared = system[MAIN_MEMORY:][:SHARED_MEMORY]
        self.arm7 = system[MAIN_MEMORY + SHARED_MEMORY :][:ARM7_MEMORY]
        self.code = control[3 * 4 :][:CODE_MEMORY]

    def word(self, address: int) -> int:
        """Reads a word, with the shared memory at the ARM7."""
        match address >> 24:
            case 0 | 1:
                block = self.code
            case 2:
                block = self.main
            case 3 if address & 0x800000:
                block = self.arm7
            case 3:
                block = self.shared
            case _:
                raise ValueError(f"no memory at {address:08x}")

        return struct.unpack_from("<I", block, address % len(block) & ~3)[0]

    def half(self, address: int) -> int:
        """Reads half a word."""
        return self.word(address) >> (address & 2) * 8 & 0xFFFF


def leave_bios(words: list[int], memory: Memory) -> None:
    """Finishes the call of the BIOS in which the ARM7 waits. It still waits afterwards."""
    registers = words[2:]
    supervisor = 2 + STATUS - 1 + 8

    stack = registers[STACK]
    registers[2], registers[LINK] = memory.word(stack), memory.word(stack + 4)
    registers[STACK] = stack + 8

    stack = words[supervisor]
    status, registers[11], registers[12], back = (memory.word(stack + 4 * i) for i in range(4))
    registers[16] = status
    registers[PROGRAM] = back + (2 if status & THUMB else 4)
    words[2:] = registers
    words[supervisor] = stack + 16


def wake_idle_thread(system: bytes, memory: Memory) -> bytes:
    """Finishes the call of the BIOS in which the idle thread of the ARM7 waits."""
    at = MAIN_MEMORY + SHARED_MEMORY + IDLE_THREAD % ARM7_MEMORY
    status, *registers, supervisor = struct.unpack_from(f"<{THREAD_WORDS}I", system, at)
    assert registers[PROGRAM] < BIOS_END, "the idle thread does not wait"

    words = [0, 0, *registers, status, *[0] * 8, supervisor]
    leave_bios(words, memory)

    # An interrupt saves the address of the next instruction plus four, in either state.
    status = words[2 + 16]
    program = words[2 + PROGRAM] + (2 if status & THUMB else 0)
    thread = [status, *words[2 : 2 + PROGRAM], program, words[-1]]
    return system[:at] + struct.pack(f"<{THREAD_WORDS}I", *thread) + system[at + 4 * THREAD_WORDS :]


def mend_processor(section: bytes, memory: Memory, is_arm7: bool) -> bytes:
    """Sets the next instructions to those in memory, and leaves the BIOS."""
    words = list(struct.unpack(f"<{len(section) // 4}I", section))
    if is_arm7 and words[2 + PROGRAM] < BIOS_END:
        leave_bios(words, memory)

    program, status = words[2 + PROGRAM], words[2 + 16]
    if not status & THUMB:
        words[-3:-1] = memory.word(program - 4), memory.word(program)
    elif is_arm7:
        words[-3:-1] = memory.half(program - 2), memory.half(program)
    elif program & 2:
        both = memory.word(program - 2)
        words[-3:-1] = both, both >> 16
    else:
        words[-3:-1] = memory.half(program - 2), memory.word(program)

    return struct.pack(f"<{len(words)}I", *words)


def upgrade(old: bytes, template: bytes) -> bytes:
    """Returns the old state in the new format."""
    before = sections(old, OLD_VERSION)
    model = sections(template, NEW_VERSION)
    memory = Memory(before["NDSG"], before["CP15"])
    if struct.unpack_from("<I", before["ARM7"], 4 * (2 + PROGRAM))[0] >= BIOS_END:
        before["NDSG"] = wake_idle_thread(before["NDSG"], memory)

    special = {
        "NDSG": merge_system,
        "GP3D": merge_graphics,
        "SPU.": merge_sound,
        "NDSC": lambda merge: merge_card(merge, before["NDCS"]),
        "NDCS": lambda merge: merge_saves(merge, before["NDSC"][-8:]),
        "RTC.": merge_clock,
        "WIFI": merge_wireless,
    }

    body = b""
    for name, section in model.items():
        merge = Merge(before.get(name, b""), section)
        if name in special:
            special[name](merge)
        elif name.startswith("DMA"):
            merge_transfer(merge)
        elif name in ("ARM9", "ARM7"):
            merge.put(mend_processor(merge.take(len(section)), memory, name == "ARM7"))
        elif name == "SPIG":
            merge.copy(2)
            merge.take(4)
        elif name in ("MIC.", "GBAC"):
            merge.take(len(merge.old))
            merge.keep(len(section))
        else:
            merge.copy(len(section))

        data = merge.finish()
        body += name.encode() + struct.pack("<III", len(data) + HEADER, 0, 0) + data

    return b"MELN" + struct.pack("<HHII", *NEW_VERSION, len(body) + HEADER, 0) + body


def main() -> None:
    if len(sys.argv) != 4:
        sys.exit(__doc__)

    template, old, new = map(Path, sys.argv[1:])
    new.write_bytes(upgrade(old.read_bytes(), template.read_bytes()))


if __name__ == "__main__":
    main()
