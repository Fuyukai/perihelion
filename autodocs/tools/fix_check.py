"""Runs the segments that the fixes change in the original interpreter, and prints what they do.

    fix_check.py ROM SAVE_STATE

Take the state in melonDS at the title menu, with the same ROM, since the interpreter reads the script from
memory. Compare the output for the ROM of the game with that for the one from `perihelion-tool patch`.
Needs the `unicorn` package. See ../script-fixes.md.
"""

import struct
import sys

from script_oracle import GAME_STATE, MAIN, STUBS, TABLES, TERMINATE, UC_ARM_REG_R1, Oracle

VARIABLES = 2096
CHARACTERS = 4
# Variables that hold the numbers of columns: whether someone is aboard, and the Combat skill.
ABOARD, COMBAT = 307, 313
MONEY_TENS, MONEY = 824, 825

# What to run: a title, the segment, the variables to set, and values for characters by row and column.
CASES = [
    ("Fourth pilot", 7047, {713: 10, 714: 11, 715: 12, 716: 13}),
    ("Training on Noldau, 999 of 1,000 G", 13089, {MONEY_TENS: 0, MONEY: 999, 1954: 1, 1955: 1000}),
    (
        "Training on Noldau, 1,000 of 1,000 G",
        13089,
        {MONEY_TENS: 0, MONEY: 1000, 1954: 1, 1955: 1000},
    ),
    ("Relief fund, no money, long way", 10550, {MONEY_TENS: 0, MONEY: 0, 1275: 0, 1281: 5000}),
    ("Relief fund, much money, short way", 10550, {MONEY_TENS: 5, MONEY: 0, 1275: 0, 1281: 0}),
    ("Medics, 499 G", 8924, {MONEY_TENS: 0, MONEY: 499}),
    ("Medics, 500 G", 8924, {MONEY_TENS: 0, MONEY: 500}),
    ("Medics, 501 G", 8924, {MONEY_TENS: 0, MONEY: 501}),
    ("Voyage, 9,000 and 5,000 G", 1696, {MONEY_TENS: 0, MONEY: 9000, 1740: 5000, 1741: 0}),
    ("Voyage, 1,000 and 5,000 G", 1696, {MONEY_TENS: 0, MONEY: 1000, 1740: 5000, 1741: 0}),
    ("First place", 976, {2011: 0, 2020: 1}),
    ("Plans of the Tsahih", 831, {}),
    ("Linus, Chapter 3", 14698, {2001: 0, 1243: 3}, {(121, ABOARD): 1}),
    ("Linus, Chapter 8", 14698, {2001: 0, 1243: 8}, {(121, ABOARD): 1}),
    ("Linus not aboard", 14698, {2001: 0, 1243: 8}, {(121, ABOARD): 0}),
    ("Transports, not accepted", 3543, {1401: 4, 276: 0}),
    ("Transports, first one", 3543, {1401: 0, 276: 3}),
    ("Transports, last one", 3543, {1401: 4, 276: 4}),
    ("Soneto, sorry", 10604, {823: 500, 1772: 500}),
    ("Soneto, fact of life", 10605, {823: 500, 1772: 500}),
    ("Delis", 4508, {823: 500, 1772: 500}),
    ("Bartender on Arenberg", 11597, {823: 500, 1772: 500}),
    ("Guild, Franny aboard", 989, {713: 0}, {(84, ABOARD): 1}),
    ("Guild, Franny not aboard", 989, {713: 6}, {(84, ABOARD): 0}),
    ("Phyllis on Hydrus, 0 lessons", 738, {1957: 0}, {(78, ABOARD): 0}),
    ("Phyllis on Hydrus, 6 lessons", 738, {1957: 6}, {(78, ABOARD): 0}),
    ("Phyllis on Hydrus, 7 lessons", 738, {1957: 7}, {(78, ABOARD): 0}),
    ("Phyllis on Hydrus, 8 lessons", 738, {1957: 8}, {(78, ABOARD): 0}),
    ("Phyllis on Hydrus, aboard", 738, {1957: 8}, {(78, ABOARD): 1}),
    ("Phyllis on Noldau, 0 lessons", 13098, {1954: 0}, {(78, ABOARD): 0}),
    ("Phyllis on Noldau, 6 lessons", 13098, {1954: 6}, {(78, ABOARD): 0}),
    ("Phyllis on Noldau, 7 lessons", 13098, {1954: 7}, {(78, ABOARD): 0}),
    ("Phyllis on Noldau, 8 lessons", 13098, {1954: 8}, {(78, ABOARD): 0}),
    ("Phyllis on Noldau, aboard", 13098, {1954: 8}, {(78, ABOARD): 1}),
    ("Barrage, player dodges", 1628, {593: 1, 1229: 0, 782: 3, 895: 1, 1722: 0}),
    ("Barrage, player dodges, too weak to sink", 1628, {593: 0, 1229: 0, 782: 3, 895: 1, 1722: 0}),
    ("Barrage, player does not dodge", 1628, {593: 1, 1229: 0, 782: 0, 895: 1, 1722: 0}),
    ("Barrage, player uses anti-air", 1628, {593: 1, 1229: 0, 782: 6, 895: 1, 1722: 0}),
    ("Barrage, player dodges, character 45", 1628, {593: 1, 1229: 0, 782: 3, 895: 1, 1722: 1}),
    ("Normal fire, player dodges", 1628, {593: 1, 1229: 0, 782: 3, 895: 0, 1722: 0}),
    ("Dodge after a short barrage", 1963, {593: 1, 1229: 0, 1657: 2}),
    ("Dodge after a long barrage", 1963, {593: 1, 1229: 0, 1657: 3}),
    ("Dodge after a weak barrage", 1963, {593: 0, 1229: 0, 1657: 2}),
    ("Dodge after a special attack", 1963, {593: 1, 1229: 0, 1657: 0}),
    ("Semias, talk", 4741, {713: 0}),
    ("Semias, leave", 4741, {713: 1}),
    ("Semias alone, leave", 4746, {713: 1}),
    ("Franny in the block, leave", 11183, {713: 1}),
    ("Franny, leave", 13072, {713: 1}),
    ("Gen, leave", 13215, {713: 1}),
    ("Fame for the embassy", 695, {823: 500, 1772: 500}),
    ("Sparring", 4738, {}),
    ("Sparring at the limit", 4738, {}, {(1, COMBAT): 99}),
]


class Runner(Oracle):
    """Runs one segment at a time, from a state with some variables changed."""

    def on_call(self, uc, address, size, data):
        """Notes which segment comes next."""
        super().on_call(uc, address, size, data)
        if address not in self.terminate and address not in self.stubs:
            self.reached = uc.reg_read(UC_ARM_REG_R1)

    def word_at(self, memory, address):
        """Reads a number of four bytes from a copy of the memory."""
        return struct.unpack_from("<I", memory, address - MAIN)[0]

    def changes(self, segment, variables, characters):
        """Runs a segment, and returns the next one and what changed."""
        original = self.main
        memory = bytearray(original)
        start = self.word_at(memory, GAME_STATE + 0x24)
        for number, value in variables.items():
            struct.pack_into("<H", memory, start - MAIN + number * 4 + 2, value)
        base = self.word_at(memory, TABLES + CHARACTERS * 4) - MAIN
        columns = struct.unpack_from("<H", memory, base)[0]
        for (row, name), value in characters.items():
            column = struct.unpack_from("<H", memory, start - MAIN + name * 4 + 2)[0]
            struct.pack_into("<H", memory, base + 4 + (row * columns + column) * 2, value)

        self.main = bytes(memory)
        self.reached = None
        outcome = self.run(segment, 1).split()[0]
        after = self.uc.mem_read(MAIN, len(memory))
        self.main = original

        found = []
        for number in range(VARIABLES):
            at = start - MAIN + number * 4 + 2
            old, new = (struct.unpack_from("<H", data, at)[0] for data in (memory, after))
            if old != new:
                found.append(f"v{number}: {old} -> {new}")
        for table in range(17):
            base = self.word_at(memory, TABLES + table * 4) - MAIN
            columns, rows = struct.unpack_from("<HH", memory, base)
            for cell in range(columns * rows):
                at = base + 4 + cell * 2
                old, new = (struct.unpack_from("<H", data, at)[0] for data in (memory, after))
                if old != new:
                    place = divmod(cell, columns)
                    found.append(f"table {table} row {place[0]} column {place[1]}: {old} -> {new}")
        return (self.reached if outcome == "limit" else outcome), found


def main():
    """Prints every case."""
    with open(sys.argv[1], "rb") as rom, open(sys.argv[2], "rb") as state:
        runner = Runner(rom.read(), state.read(), STUBS, TERMINATE)

    for title, segment, variables, *characters in CASES:
        reached, found = runner.changes(segment, variables, *(characters or [{}]))
        print(f"{title}: {segment} -> {reached}; {', '.join(found)}")


if __name__ == "__main__":
    main()
