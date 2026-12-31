#!/usr/bin/env python3
"""Finds variables of the scripts that are used for two things at once, or never go back to their start.

    script_reuse.py TOOL ROM

TOOL is `perihelion-tool`. The first list has variables that a script sets, that a script it calls may set too, and
that it then uses. If most callers of the same script do so, that is how it returns a result, and the list leaves it out.
The second list has sums that only ever grow or shrink, since no script sets them to anything else.
"""

import sys
from collections import defaultdict

from script_model import Scripts, Segment


class Uses:
    """Which variables the scripts set and use, and where."""

    def __init__(self, scripts: Scripts):
        self.scripts = scripts
        self.sets: dict[int, set[int]] = {}
        self.needs: dict[int, set[int]] = {}
        self.tests: dict[int, set[int]] = {}
        for segment in scripts.segments:
            self.collect(segment)

        self.set_by = scripts.closure(
            {group: set().union(*(self.sets[number] for number in numbers)) for group, numbers in scripts.groups.items()}
        )
        # What a segment, or one after it, uses before it sets it.
        self.used = {number: set(found) for number, found in self.needs.items()}
        self.trace_uses()

    def collect(self, segment: Segment) -> None:
        """Notes what one segment sets, and what it uses that it has not set itself."""
        sets, needs = set(), set()
        for part in segment.commands:
            needs |= {side.number for side in part.sources if self.scripts.is_changing(side)} - sets
            if part.target is not None:
                sets.add(part.target)
        sides = [side for branch in segment.branches for test in branch.tests or [] for side in (test.left, test.right)]
        self.sets[segment.number], self.needs[segment.number] = sets, needs
        self.tests[segment.number] = {side.number for side in sides if self.scripts.is_changing(side)}

    def after(self, segment: Segment) -> set[int]:
        """Returns the variables that a script uses after the commands and the call of a segment."""
        return self.tests[segment.number].union(*(self.used[branch.to] for branch in segment.branches))

    def trace_uses(self) -> None:
        """Follows every use back to where the variable is set. A called script counts as using its variables."""
        changed = True
        while changed:
            changed = False
            for segment in reversed(self.scripts.segments):
                used = self.after(segment)
                if segment.transfer == "call":
                    used = used | self.used[self.scripts.starts[segment.target]]
                used = self.needs[segment.number] | used - self.sets[segment.number]
                if used != self.used[segment.number]:
                    self.used[segment.number] = used
                    changed = True

    def set_before(self, group: int) -> dict[int, set[int]]:
        """Returns what a script may have set itself by the end of each of its segments."""
        start = self.scripts.starts[group]
        found, waiting = {start: set(self.sets[start])}, [start]
        while waiting:
            number = waiting.pop()
            for branch in self.scripts.segments[number].branches:
                known = found.get(branch.to)
                new = self.sets[branch.to] | found[number] | (known or set())
                if new != known:
                    found[branch.to] = new
                    waiting.append(branch.to)
        return found


def print_overwritten(uses: Uses) -> None:
    """Prints the variables that a call may overwrite while its caller still needs them."""
    scripts = uses.scripts
    before: dict[int, set[int]] = {}
    for group in scripts.groups:
        before |= uses.set_before(group)

    lost: dict[tuple[int, int], list[int]] = defaultdict(list)
    for segment in scripts.segments:
        if segment.transfer != "call" or segment.number not in before:
            continue
        for number in before[segment.number] & uses.after(segment) & uses.set_by[segment.target]:
            lost[segment.target, number].append(segment.number)

    for (group, number), places in sorted(lost.items()):
        callers = len(scripts.callers[group])
        if len(places) * 2 > callers > 2:
            continue
        shown = ", ".join(scripts.place(place) for place in places[:5])
        print(f"{scripts.name(number)}, set by {group:#05x} for {len(places)} of {callers} callers: {shown}")


def print_unbounded(scripts: Scripts) -> None:
    """Prints the variables that scripts only add to, or only take from."""
    for number, writes in sorted(scripts.writes.items()):
        sums = [
            part
            for _, part in writes
            if part.kind == "Compute" and part.detail in ("Add", "Subtract") and part.sources[0].number == number
        ]
        if len(sums) != len(writes) or len({part.detail for part in sums}) > 1:
            continue
        shown = ", ".join(f"{scripts.place(place)}: {scripts.show_command(part)}" for place, part in writes[:4])
        print(f"{scripts.name(number)}, set in {len(writes)} places: {shown}")


def main() -> None:
    """Prints both lists."""
    scripts = Scripts(*sys.argv[1:])
    print("Overwritten by a call")
    print_overwritten(Uses(scripts))
    print("Never set back")
    print_unbounded(scripts)


if __name__ == "__main__":
    main()
