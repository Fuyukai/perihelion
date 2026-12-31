#!/usr/bin/env python3
"""Compares the scripts of a battle that exist twice, once for the player and once for the enemy.

    script_sides.py TOOL ROM

TOOL is `perihelion-tool`. It walks through both scripts of a pair at once. For each pair it prints commands and
conditions of another form, and variables and numbers that have another counterpart than in most other places. Many
differences are on purpose, so each needs a look.
"""

import sys
from collections import Counter, defaultdict

from script_model import Command, Operand, Scripts

# The player's script, and the enemy's.
PAIRS = [
    (0x074, 0x0ED),
    (0x07D, 0x10C),
    (0x07E, 0x057),
    (0x090, 0x2DA),
    (0x0C9, 0x23E),
    (0x0E8, 0x066),
    (0x0EA, 0x2B2),
    (0x0F1, 0x067),
    (0x0F2, 0x1BF),
    (0x0F4, 0x326),
    (0x0F7, 0x12D),
    (0x0F9, 0x1CD),
    (0x18E, 0x175),
    (0x1B5, 0x0EE),
    (0x1B8, 0x20B),
    (0x1C0, 0x22F),
    (0x273, 0x1AF),
    (0x288, 0x2DB),
    (0x2B8, 0x06C),
    (0x2CA, 0x295),
    (0x2E8, 0x051),
    (0x2EA, 0x04D),
    (0x2EE, 0x243),
    (0x309, 0x1AB),
    (0x30A, 0x1BD),
    (0x3AE, 0x2BD),
]


class Sides:
    """What stands where in the two scripts of every pair."""

    def __init__(self, scripts: Scripts):
        self.scripts = scripts
        self.counterparts: dict[Operand, Counter] = defaultdict(Counter)
        self.matches: dict[int, list[tuple[Operand, Operand, str]]] = defaultdict(list)
        self.differences: dict[int, list[str]] = defaultdict(list)

    def form(self, command: Command) -> tuple:
        """Returns what two commands have in common if they do the same for each side."""
        detail = command.detail if command.kind in ("Compute", "ReadTable", "WriteTable") else None
        return command.kind, detail, command.target is None, len(command.sources)

    def match(self, group: int, left: Operand, right: Operand, where: str) -> None:
        """Notes that one operand stands where the other one does."""
        self.counterparts[left][right] += 1
        self.matches[group].append((left, right, where))

    def compare(self, player: int, enemy: int) -> None:
        """Walks through two scripts at once."""
        starts = self.scripts.starts
        waiting, seen = [(starts[player], starts[enemy])], set()
        while waiting:
            pair = waiting.pop(0)
            if pair[0] in seen:
                continue
            seen.add(pair[0])
            left, right = (self.scripts.segments[number] for number in pair)
            places = " and ".join(self.scripts.place(number) for number in pair)

            commands = [[part for part in side.commands if part.kind != "NoOperation"] for side in (left, right)]
            if [self.form(part) for part in commands[0]] != [self.form(part) for part in commands[1]]:
                texts = [[self.scripts.show_command(part) for part in side] for side in commands]
                self.differences[player].append(f"{places}: {'; '.join(texts[0])} | {'; '.join(texts[1])}")
            else:
                for one, other in zip(*commands):
                    where = f"{places}: {self.scripts.show_command(one)} | {self.scripts.show_command(other)}"
                    if one.target is not None:
                        self.match(player, Operand(True, one.target), Operand(True, other.target), where)
                    for source, counterpart in zip(one.sources, other.sources):
                        self.match(player, source, counterpart, where)

            conditions = [[self.scripts.show_tests(branch.tests) for branch in side.branches] for side in (left, right)]
            forms = [
                [[(test.relation, test.join) for test in branch.tests or []] for branch in side.branches]
                for side in (left, right)
            ]
            where = f"{places}: {' / '.join(conditions[0])} | {' / '.join(conditions[1])}"
            if left.transfer != right.transfer or forms[0] != forms[1]:
                self.differences[player].append(where)
            for one, other in zip(left.branches, right.branches):
                waiting.append((one.to, other.to))
                if forms[0] != forms[1]:
                    continue
                for test, counterpart in zip(one.tests or [], other.tests or []):
                    self.match(player, test.left, counterpart.left, where)
                    self.match(player, test.right, counterpart.right, where)


def main() -> None:
    """Prints the differences of all pairs."""
    sides = Sides(Scripts(*sys.argv[1:]))
    for player, enemy in PAIRS:
        sides.compare(player, enemy)

    for player, enemy in PAIRS:
        print(f"{player:#05x} and {enemy:#05x}")
        for difference in sides.differences[player]:
            print(f"    {difference}")
        odd = {}
        for left, right, where in sides.matches[player]:
            usual = sides.counterparts[left].most_common(1)[0][0]
            if right != usual:
                show = sides.scripts.show
                odd.setdefault(where, f"{show(left)} has {show(right)}, usually {show(usual)}")
        for where, text in odd.items():
            print(f"    {text}: {where}")


if __name__ == "__main__":
    main()
