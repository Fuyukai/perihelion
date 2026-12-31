#!/usr/bin/env python3
"""Finds the parts of the scripts that no way through the story can reach.

    script_reach.py TOOL ROM dead
    script_reach.py TOOL ROM stuck
    script_reach.py TOOL ROM why SEGMENT...

TOOL is `perihelion-tool`. It follows the values of the story's variables through all scripts at once. `dead` prints the
branches that can never be taken, although the script gets there. `stuck` prints the segments that may end without a
branch, which stops the script, and with which values. `why` prints what would have to hold to get to a segment.

Values can be more than the game allows, since it only knows act, chapter, and step together, and all other variables
one by one. So a dead branch is certain, as long as NATIVE is complete, and a stuck segment is only a lead.
"""

import sys
from collections import defaultdict, deque

from script_model import LIMIT, RELATIONS, Command, Operand, Scripts, Test

# Variables of the story that the program itself writes.
NATIVE = {
    "PS_SMAP_N",
    "PS_CN_KYORI",
    "PS_EV_SPE_NO",
    "PS_SMAP_L",
    "PS_SMAP_D_LAST",
    "SF_EV_PUB",
    "SF_CN_HELP_COUN",
    "SF_CN_BT_NUM",
}
STORY = ("SF_", "EX_BOSS", "PS_")
# These three go together, in one set of triples under the key TIME.
CLOCK = ("PS_PART", "PS_CHAPTER", "PS_CN_EV_STEP")
TIME = -1
MIRRORED = {"AtLeast": "AtMost", "AtMost": "AtLeast", "Greater": "Less", "Less": "Greater"}
# More separate states than this are joined into one.
MOST_STATES = 12

# The values that variables may have, where they differ from all that they ever have.
State = dict[int, frozenset]


class Reach:
    """The segments that the game can reach, and the values of the variables there."""

    def __init__(self, scripts: Scripts):
        self.scripts = scripts
        self.tracked = {
            number
            for number, variable in enumerate(scripts.variables)
            if (variable["name"] or "").startswith(STORY)
            and variable["name"] not in NATIVE
            and variable["kind"] not in ("Constant", "Random")
            and scripts.writes[number]
        }
        self.clock = {scripts.numbers[name]: place for place, name in enumerate(CLOCK)}
        self.ranges = {number: self.split_range(number) for number in self.tracked}
        self.all = {number: self.cover(number, 0, LIMIT) for number in self.tracked}
        # Every value that a variable ever has when a scene ends, and so when the next one starts.
        self.ever: State = {number: self.exactly(number, self.initial(number)) for number in self.tracked}
        starts = [min(self.exactly(number, self.initial(number))) for number in self.clock]
        self.ever[TIME] = frozenset([tuple(starts)])

        own = {
            group: {
                TIME if part.target in self.clock else part.target
                for number in numbers
                for part in scripts.segments[number].commands
                if part.target in self.tracked
            }
            for group, numbers in scripts.groups.items()
        }
        self.changed_by = scripts.closure(own)
        self.states: dict[int, State] = {}
        self.exits: dict[int, State] = {}
        self.taken: set[tuple[int, int]] = set()
        self.stuck: dict[int, State] = {}
        self.follow()

    def initial(self, number: int) -> int:
        """Returns the value of a variable in a new game."""
        return self.scripts.variables[number]["value"] or 0

    def split_range(self, number: int) -> list[tuple[int, int]]:
        """Divides the values of a variable where a script tests or sets it, so that few ranges say everything."""
        points = {self.initial(number)}
        for _, test in self.scripts.tests[number]:
            points |= {self.scripts.constant(side) for side in (test.left, test.right)}
        for _, part in self.scripts.writes[number]:
            if part.kind == "Assign":
                points.add(self.scripts.constant(part.sources[0]))

        ranges, start = [], 0
        for point in sorted({min(point, LIMIT) for point in points if point is not None}):
            if start < point:
                ranges.append((start, point - 1))
            ranges.append((point, point))
            start = point + 1
        return ranges + ([(start, LIMIT)] if start <= LIMIT else [])

    def cover(self, number: int, low: int, high: int) -> frozenset:
        """Returns the ranges that have some of the values from low to high."""
        low, high = (max(0, min(value, LIMIT)) for value in (low, high))
        return frozenset(
            place for place, (first, last) in enumerate(self.ranges[number]) if first <= high and last >= low
        )

    def exactly(self, number: int, value: int) -> frozenset:
        """Returns the range with one value."""
        return self.cover(number, value, value)

    def values(self, state: State, number: int) -> frozenset:
        """Returns the ranges that a variable may be in."""
        if number in self.clock:
            return frozenset(time[self.clock[number]] for time in state.get(TIME, self.ever[TIME]))
        return state.get(number, self.ever[number])

    def store(self, state: State, number: int, values: frozenset) -> None:
        """Gives a variable new values."""
        if number not in self.clock:
            state[number] = values
            return
        place = self.clock[number]
        times = state.get(TIME, self.ever[TIME])
        state[TIME] = frozenset(time[:place] + (value,) + time[place + 1 :] for time in times for value in values)

    def shifted(self, source: int, target: int, values: frozenset, by: int) -> frozenset:
        """Returns the ranges of one variable for those of another, after adding a number."""
        found = frozenset()
        for place in values:
            low, high = self.ranges[source][place]
            found |= self.cover(target, low + by, high + by)
        return found

    def apply(self, state: State, part: Command) -> None:
        """Changes the state as a command does."""
        target = part.target
        if target not in self.tracked:
            return
        numbers = [self.scripts.constant(source) for source in part.sources]
        first = part.sources[0] if part.sources else Operand(False, 0)
        follows = first.is_variable and first.number in self.tracked

        if part.kind == "Assign" and numbers[0] is not None:
            self.store(state, target, self.exactly(target, numbers[0]))
        elif part.kind == "Assign" and follows:
            values = self.shifted(first.number, target, self.values(state, first.number), 0)
            self.store(state, target, values)
        elif part.kind == "Compute" and part.detail in ("Add", "Subtract") and follows and numbers[1] is not None:
            by = numbers[1] if part.detail == "Add" else -numbers[1]
            if target in self.clock and first.number == target:
                self.advance(state, target, by)
                return
            values = self.shifted(first.number, target, self.values(state, first.number), by)
            self.store(state, target, values)
        elif part.kind == "ChoiceStart" and numbers[0] is not None:
            self.store(state, target, self.cover(target, 0, numbers[0] - 1))
        else:
            self.store(state, target, self.all[target])

    def advance(self, state: State, number: int, by: int) -> None:
        """Adds to the act, chapter, or step, each time in its own triple."""
        place = self.clock[number]
        state[TIME] = frozenset(
            time[:place] + (value,) + time[place + 1 :]
            for time in state.get(TIME, self.ever[TIME])
            for value in self.shifted(number, number, frozenset([time[place]]), by)
        )

    def divide(self, state: State, test: Test) -> tuple[State | None, State | None]:
        """Returns the state if the test holds, and if it does not."""
        left, relation, right = test.left, test.relation, test.right
        if self.scripts.constant(left) is not None:
            left, relation, right = right, MIRRORED.get(relation, relation), left
        number, compare = self.scripts.constant(right), RELATIONS[relation][1]
        fixed = self.scripts.constant(left)
        if fixed is not None and number is not None:
            return (state, None) if compare(fixed, number) else (None, state)
        if relation == "Never":
            return None, state
        if number is None or left.number not in self.tracked:
            return state, state

        key = TIME if left.number in self.clock else left.number
        whole = state.get(key, self.ever[key])
        ranges = self.ranges[left.number]
        place = self.clock.get(left.number)
        holds = frozenset(
            value for value in whole if compare(ranges[value if place is None else value[place]][0], number)
        )
        return tuple(
            None if not values else state if values == whole else {**state, key: values}
            for values in (holds, whole - holds)
        )

    def judge(self, states: list[State], tests: list[Test]) -> tuple[list[State], list[State]]:
        """Divides states into those for which a condition holds, and the rest."""
        holds, fails = [], []
        for test in tests:
            following = []
            for state in states:
                if test.join == "Discard":
                    following.append(state)
                    continue
                yes, no = self.divide(state, test)
                if yes is not None:
                    (following if test.join == "And" else holds).append(yes)
                if no is not None:
                    (following if test.join == "Or" else fails).append(no)
            states = following
        return holds, fails if len(fails) <= MOST_STATES else [self.join(fails)]

    def join(self, states: list[State]) -> State:
        """Returns one state for several."""
        joined, *rest = states
        for state in rest:
            keys = joined.keys() | state.keys()
            both = {key: joined.get(key, self.ever[key]) | state.get(key, self.ever[key]) for key in keys}
            joined = {key: values for key, values in both.items() if values != self.ever[key]}
        return joined

    def enter(self, number: int, state: State) -> None:
        """Adds a state to those in which the game can get to a segment."""
        old = self.states.get(number)
        new = state if old is None else self.join([old, state])
        if old is None or new != old:
            self.states[number] = new
            self.waiting.append(number)

    def finish(self, state: State) -> None:
        """Keeps the values at the end of a scene for the start of all others."""
        for key, values in state.items():
            if not values <= self.ever[key]:
                self.ever[key] |= values
                self.grew = True

    def follow(self) -> None:
        """Runs all scripts with all values until nothing new comes up."""
        self.grew = True
        while self.grew:
            self.grew = False
            for group in self.scripts.entries():
                self.states.setdefault(self.scripts.starts[group], {})
            self.waiting = deque(self.states)
            while self.waiting:
                self.run(self.waiting.popleft())

    def run(self, number: int) -> None:
        """Runs one segment, and passes its state on."""
        segment = self.scripts.segments[number]
        state = dict(self.states[number])
        for part in segment.commands:
            self.apply(state, part)

        if segment.transfer == "return":
            old = self.exits.get(segment.group)
            new = state if old is None else self.join([old, state])
            if old is None or new != old:
                self.exits[segment.group] = new
                self.waiting.extend(caller for caller in self.scripts.callers[segment.group] if caller in self.states)
            return
        if segment.transfer == "call":
            self.enter(self.scripts.starts[segment.target], state)
            if segment.target not in self.exits:
                return
            changed, after = self.changed_by[segment.target], self.exits[segment.target]
            state = {key: values for key, values in state.items() if key not in changed}
            state |= {key: after[key] for key in changed if key in after}
        if segment.transfer not in ("none", "call"):
            self.finish(state)
            return

        states = [state]
        for branch in segment.branches:
            holds, states = (states, []) if branch.tests is None else self.judge(states, branch.tests)
            if holds:
                self.taken.add((number, branch.to))
                self.enter(branch.to, self.join(holds))
            if not states:
                break
        self.stuck.pop(number, None)
        if states:
            self.stuck[number] = self.join(states)
            self.finish(self.stuck[number])

    def show_range(self, number: int, values: frozenset) -> str:
        """Writes the values of a variable."""
        joined: list[list[int]] = []
        for low, high in (self.ranges[number][place] for place in sorted(values)):
            if joined and joined[-1][1] == low - 1:
                joined[-1][1] = high
            else:
                joined.append([low, high])
        return ",".join(str(low) if low == high else f"{low}..{high}" for low, high in joined)

    def describe(self, state: State, variables: set[int]) -> str:
        """Writes the values that some variables may have."""
        parts = [
            f"{self.scripts.name(number)} = {self.show_range(number, self.values(state, number))}"
            for number in sorted(variables & self.tracked - self.clock.keys())
        ]
        if variables & self.clock.keys():
            steps = defaultdict(set)
            act, chapter, step = self.clock
            for time in state.get(TIME, self.ever[TIME]):
                steps[self.ranges[act][time[0]][0], self.ranges[chapter][time[1]][0]].add(time[2])
            parts += [
                f"act {place[0]} chapter {place[1]} step {self.show_range(step, frozenset(values))}"
                for place, values in sorted(steps.items())
            ]
        return "; ".join(part[:160] for part in parts[:8])


def tested(tests: list[Test]) -> set[int]:
    """Returns the variables in a condition."""
    return {side.number for test in tests for side in (test.left, test.right) if side.is_variable}


def print_dead(reach: Reach) -> None:
    """Prints the branches that can never be taken."""
    scripts = reach.scripts
    print(f"Reached {len(reach.states)} of {len(scripts.segments)} segments")
    for number in sorted(reach.states):
        segment = scripts.segments[number]
        for branch in segment.branches:
            if branch.tests is None or (number, branch.to) in reach.taken:
                continue
            place = branch.to - scripts.starts[segment.group]
            only = "" if branch.to in reach.states else ", the only way there"
            values = reach.describe(reach.states[number], tested(branch.tests))
            print(f"{scripts.place(number)}: {scripts.show_tests(branch.tests)} -> +{place}{only} | {values}")


def print_stuck(reach: Reach) -> None:
    """Prints the segments that may end without a branch, except for the choices that cover all options."""
    scripts = reach.scripts
    for number, state in sorted(reach.stuck.items()):
        segment = scripts.segments[number]
        variables = {found for branch in segment.branches for found in tested(branch.tests or [])}
        chosen = {part.target for part in segment.commands if part.kind == "ChoiceStart"}
        if not segment.branches or (chosen and variables <= chosen):
            continue
        tests = " / ".join(scripts.show_tests(branch.tests) for branch in segment.branches)
        print(f"{scripts.place(number)}: {tests} | {reach.describe(state, variables)}")


def print_why(reach: Reach, wanted: int) -> None:
    """Prints the last branches that the game can get to on the way to a segment."""
    scripts = reach.scripts
    print(f"{scripts.place(wanted)}: {'reached' if wanted in reach.states else 'not reached'}")
    seen, waiting = {wanted}, [wanted]
    while waiting:
        number = waiting.pop()
        ways = [(before, scripts.show_tests(branch.tests)) for before, branch in scripts.before[number]]
        group = scripts.segments[number].group
        if scripts.starts[group] == number:
            ways += [(caller, "call") for caller in scripts.callers[group]]
            if not scripts.callers[group]:
                print(f"    {scripts.place(number)}: nothing calls it")
        for before, condition in ways:
            if before in reach.states:
                print(f"    {scripts.place(before)}: {condition}")
            elif before not in seen:
                seen.add(before)
                waiting.append(before)


def main() -> None:
    """Runs one of the searches."""
    tool, rom, action, *segments = sys.argv[1:]
    reach = Reach(Scripts(tool, rom))
    if action == "dead":
        print_dead(reach)
    elif action == "stuck":
        print_stuck(reach)
    else:
        for segment in segments:
            print_why(reach, int(segment))


if __name__ == "__main__":
    main()
