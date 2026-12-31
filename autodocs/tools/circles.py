"""Goes round in the scripts that call each other in circles, in the original program.

    circles.py MELON ROM CASE [ROUNDS]

MELON is the melon-script program, see melon/README.md. Prints the number of entries on the stack of
callers along the way, and what happens after the last round. Run it with the ROM of the game, and with the
one from `perihelion-tool patch`. See ../script-fixes.md.
"""

import struct
import subprocess
import sys
from dataclasses import dataclass, field

SCRIPT_START = b"scx\0\0\0\0\0\xbf;\0\0"
SCENE = 0x020DBA40
START_SEGMENT = 0x020DBA7C
VARIABLES = 0x020DDC10
DEPTH = 0x020DDEA0
SEGMENT = 0x027E028E
TEXT_SCENE = 8

PLACE, CHAPTER, STEP, PART = 1165, 1243, 1242, 1079
CHIOS, VOLOS = 30, 28
# Boyhood Chapter 4, with the bartender's two talks done, and on the way into a tavern.
TAVERN = {
    CHAPTER: 4,
    STEP: 16,
    553: 2,
    1270: 1,
    1950: 0,
    1253: 0,
    1951: 0,
    1952: 3,
    213: 0,
    1120: 0,
}
# Adult Chapter 6, with the key to the shop.
HEADQUARTERS = {PART: 1, CHAPTER: 6, STEP: 5, 1886: 1, 1058: 0, 1888: 0, 1885: 1, PLACE: 351}

Place = tuple[int, int]
Choice = tuple[int, int]


@dataclass
class Case:
    """A circle, and how to go round in it. A choice is the number of options, and the one to take."""

    variables: dict[int, int]
    home: Place
    choices: dict[Place, Choice]
    last: Choice
    rounds: int
    start: int | None = None
    before_last: dict[int, int] = field(default_factory=dict)
    choices_after: dict[Place, Choice] = field(default_factory=dict)


CASES = {
    "enr-second": Case(
        HEADQUARTERS, (0x2A, 2), {(0x2A, 2): (4, 1), (0x128, 5): (3, 2)}, (4, 0), 66, start=0x2A
    ),
    "enr-third": Case(
        HEADQUARTERS | {1875: 1},
        (0x2A, 2),
        {(0x2A, 2): (4, 2), (0x397, 4): (2, 1)},
        (4, 0),
        66,
        start=0x2A,
    ),
    "chios-friends": Case(
        TAVERN | {PLACE: CHIOS},
        (0x340, 15),
        {(0x340, 15): (3, 0), (0x3C, 2): (2, 0)},
        (3, 1),
        33,
    ),
    "chios-rhea": Case(
        TAVERN | {PLACE: CHIOS, 213: 2},
        (0x340, 4),
        {(0x340, 4): (3, 0), (0x340, 15): (3, 0), (0x3C, 2): (2, 0)},
        (3, 1),
        33,
    ),
    "volos-friends": Case(
        TAVERN | {PLACE: VOLOS},
        (0x340, 15),
        {(0x340, 15): (3, 0), (0x38C, 2): (2, 0)},
        (3, 1),
        33,
    ),
    "prison": Case(
        {PART: 1, CHAPTER: 0, STEP: 3, 1628: 2, 1629: 2, 1630: 3, 1625: 1, 1626: 1, 1627: 1},
        (0x338, 10),
        {(0x338, 10): (4, 0)},
        (4, 0),
        130,
        start=0x338,
        before_last={1628: 5, 1629: 4, 1630: 5},
        choices_after={(0x1C5, 3): (4, 3), (0x1C5, 6): (3, 1)},
    ),
}


class Melon:
    """The game in melonDS."""

    def __init__(self, program: str, rom: str) -> None:
        self.process = subprocess.Popen(
            [program, rom],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            bufsize=1,
        )
        self.frames = 0

    def send(self, command: str) -> None:
        """Sends one command."""
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def run(self, frames: int) -> None:
        """Lets the game run."""
        self.send(f"run {frames}")
        self.frames += frames

    def press(self, command: str, frames: int = 3) -> None:
        """Holds a key or touches the screen for a moment."""
        self.send(command)
        self.run(frames)
        self.send("keys")
        self.send("release")
        self.run(5)

    def read(self, address: int, size: int) -> bytes:
        """Reads memory."""
        self.send(f"read {address:#x} {size}")
        while line := self.process.stdout.readline():
            words = line.split()
            try:
                data = bytes.fromhex(words[-1]) if words else b""
            except ValueError:
                continue
            if len(data) == size:
                return data
        raise SystemExit("melon-script ended")

    def word(self, address: int) -> int:
        """Reads a number of four bytes."""
        return struct.unpack("<I", self.read(address, 4))[0]


class Groups:
    """The numbers of the scripts, and where they start."""

    def __init__(self, rom: str) -> None:
        with open(rom, "rb") as file:
            data = file.read()
        data = data[data.index(SCRIPT_START) :]
        count = struct.unpack_from("<I", data, 8)[0]
        records = 0x58 + count * 4
        self.groups = [
            struct.unpack_from("<H", data, records + number * 0x1C)[0] for number in range(count)
        ]
        self.starts: dict[int, int] = {}
        for number, group in enumerate(self.groups):
            self.starts.setdefault(group, number)

    def place(self, segment: int) -> Place:
        """Returns the group of a segment, and its position there."""
        group = self.groups[segment]
        return group, segment - self.starts[group]


def name(place: Place) -> str:
    """Writes a place as the documents do."""
    return f"{place[0]:#05x} +{place[1]}"


def set_up(melon: Melon, groups: Groups, case: Case) -> int:
    """Starts a new game in the middle of the story. Returns where the variables are."""
    for _ in range(10):
        melon.run(220)
        melon.press("keys A", 4)
    melon.run(220)
    melon.press("touch 190 137", 6)

    variables = melon.word(VARIABLES)
    set_all(melon, variables, case.variables)
    if case.start is not None:
        melon.send(f"poke {START_SEGMENT:#x} {groups.starts[case.start]} 4")
    return variables


def set_all(melon: Melon, variables: int, values: dict[int, int]) -> None:
    """Sets variables of the scripts."""
    for number, value in values.items():
        melon.send(f"poke {variables + number * 4 + 2:#x} {value} 2")


def choose(melon: Melon, choice: Choice) -> None:
    """Touches an option of a complete menu."""
    count, option = choice
    melon.press(f"touch 128 {82 - 16 * count + 32 * option}")


def go_round(melon: Melon, groups: Groups, case: Case, rounds: int) -> None:
    """Plays the rounds, then takes the last choice and shows where it leads."""
    variables = set_up(melon, groups, case)
    last, waited, visits, leaving, shown = None, 0, 0, False, 0
    deepest = 0

    while True:
        segment = struct.unpack("<H", melon.read(SEGMENT, 2))[0]
        depth, scene = melon.word(DEPTH), melon.word(SCENE)
        if scene != TEXT_SCENE and melon.frames > 2900:
            print(f"left for scene {scene}, most entries {deepest}")
            return

        place = groups.place(segment)
        deepest = max(deepest, depth)
        if (segment, depth) != last:
            last, waited = (segment, depth), 0
            visits += place == case.home
            if place == case.home and not leaving and (visits < 4 or visits % 10 == 0):
                print(f"visit {visits}: {depth} entries", flush=True)
            if leaving:
                shown += 1
                print(f"  {name(place)}, {depth} entries", flush=True)
            if shown == 25:
                print(f"goes on, most entries {deepest}")
                return

        waited += 1
        if waited == 300:
            print(f"STUCK at {name(place)}, {depth} entries")
            return

        choices = case.choices | (case.choices_after if leaving else {})
        if place not in choices:
            melon.press("keys A")
            continue
        if waited < 8:
            melon.run(8)
            continue

        if place == case.home and visits > rounds and not leaving:
            print(f"last choice after {visits - 1} rounds, {depth} entries")
            set_all(melon, variables, case.before_last)
            leaving = True
        # Some pages wait for a key before the menu is complete.
        if waited % 4 == 0:
            melon.press("keys A")
        elif place == case.home and leaving and shown == 0 and waited < 40:
            choose(melon, case.last)
        else:
            # After the last choice too, as this shows whether the menu still responds.
            choose(melon, choices[place])


def main() -> None:
    """Runs one case."""
    program, rom, case_name = sys.argv[1:4]
    case = CASES[case_name]
    rounds = int(sys.argv[4]) if len(sys.argv) > 4 else case.rounds
    go_round(Melon(program, rom), Groups(rom), case, rounds)


if __name__ == "__main__":
    main()
