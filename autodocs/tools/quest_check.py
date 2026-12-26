#!/usr/bin/env python3
"""Checks the list of quests against the scripts of the ROM, and looks for what it leaves out.

    quest_check.py TOOL ROM

TOOL is `perihelion-tool`. Every place in `crates/debugger/quests.json` has to exist, and its listing from
`show` has to contain the command that the stage names. Then come the places that no quest mentions, although
they hand over a blueprint or let someone join the crew."""

import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

GROUPS = 945
QUESTS = Path(__file__).parents[2] / "crates/debugger/quests.json"
SEGMENT = re.compile(r"\+(\d+) \(segment \d+\)")
GIFT = re.compile(r"\w+\[\d+\]\[\w+_HOLD\] = 2")
JOIN = re.compile(r"Character\[\d+\]\[ICR_APPER\] = 1")

Place = tuple[int, int]


def listing(tool: str, rom: str) -> dict[Place, list[str]]:
    """Returns the lines of every segment, by group and position."""
    command = (tool, "--rom", rom, "show", *map(str, range(GROUPS)))
    shown = subprocess.run(command, check=True, capture_output=True, text=True).stdout

    lines = defaultdict(list)
    group = -1
    offset = 0
    for line in shown.splitlines():
        if match := SEGMENT.fullmatch(line):
            offset = int(match[1])
            group += offset == 0
            lines[group, offset] = []
            continue
        if group >= 0:
            lines[group, offset].append(line.strip())
    return dict(lines)


def main() -> None:
    tool, rom = sys.argv[1:]
    segments = listing(tool, rom)
    quests = [quest for chapter in json.loads(QUESTS.read_text()) for quest in chapter["quests"]]

    wrong = []
    named = set()
    for quest in quests:
        for stage in quest["stages"]:
            for group, offset in stage["at"]:
                named.add((group, offset))
                lines = segments.get((group, offset))
                if lines is None:
                    wrong.append(f"{quest['title']}: no segment {group}+{offset}")
                elif "sets" in stage and stage["sets"] not in lines:
                    wrong.append(f"{quest['title']}: {group}+{offset} lacks {stage['sets']}")

    print(f"{len(quests)} quests, {len(named)} places")
    print(f"wrong: {len(wrong)}", *wrong, sep="\n  ")

    for title, pattern in ("blueprints", GIFT), ("crew", JOIN):
        givers = defaultdict(list)
        for place, lines in segments.items():
            for line in lines:
                if pattern.fullmatch(line):
                    givers[line].append(place)

        missed = {line: places for line, places in givers.items() if named.isdisjoint(places)}
        print(f"{title} that no quest mentions: {len(missed)} of {len(givers)}")
        for line, places in missed.items():
            print(f"  {line}:", *(f"{group}+{offset}" for group, offset in places))

    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
