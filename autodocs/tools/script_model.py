"""The scripts of the game as Python objects, for the programs here that search them.

It runs `perihelion-tool export`. Segments, groups, and variables go by number, and names are those of the developers.
"""

import json
import subprocess
from collections import defaultdict
from dataclasses import dataclass, field

LIMIT = 32767
CONSTANT, RANDOM = "Constant", "Random"
OPERATORS = {"Add": "+", "Subtract": "-", "Multiply": "*", "Divide": "/", "Remainder": "%", "Percent": "@"}
RELATIONS = {
    "Equal": ("==", lambda left, right: left == right),
    "NotEqual": ("!=", lambda left, right: left != right),
    "AtLeast": (">=", lambda left, right: left >= right),
    "AtMost": ("<=", lambda left, right: left <= right),
    "Greater": (">", lambda left, right: left > right),
    "Less": ("<", lambda left, right: left < right),
    "Never": ("never", lambda left, right: False),
}
JOINS = {"Last": "", "Or": " || ", "And": " && ", "Discard": " ?? "}
# The parts of a command that it reads, in the order in which they are written.
SOURCES = ("value", "left", "right", "row", "column", "selector", "index")

# Groups of the developers' tests, which nothing in the finished game starts.
DEBUG_GROUPS = {0x112, 0x149, 0x181, 0x185, 0x1A3, 0x1A7, 0x1AC, 0x22E, 0x2DF, 0x2EF, 0x3A3, 0x3A4}
# Groups that the program starts and that scripts call too. See ../entry-points.md.
SHARED_GROUPS = {0x162, 0x1D3}


@dataclass(frozen=True)
class Operand:
    """A number, or a variable by its own number."""

    is_variable: bool
    number: int


@dataclass
class Command:
    """A command: what it does, the variable that it sets, what it reads, and anything else."""

    kind: str
    target: int | None = None
    sources: list[Operand] = field(default_factory=list)
    detail: object = None


@dataclass
class Test:
    """One comparison of a condition, and how the next one joins it."""

    left: Operand
    relation: str
    right: Operand
    join: str


@dataclass
class Branch:
    """A way out of a segment. The one without tests is for when no other fits."""

    to: int
    tests: list[Test] | None


@dataclass
class Segment:
    """A segment, with the branch without tests last."""

    number: int
    group: int
    commands: list[Command]
    transfer: str
    target: int | None
    branches: list[Branch]


def operand(value: dict) -> Operand:
    """Reads an operand."""
    kind, number = next(iter(value.items()))
    return Operand(kind == "Variable", number)


def is_operand(value: object) -> bool:
    """Tells whether a part of a command is an operand."""
    return isinstance(value, dict) and len(value) == 1 and next(iter(value)) in ("Variable", "Literal")


def operands(value: object) -> list[Operand]:
    """Collects the operands in a part of a command, in order."""
    if is_operand(value):
        return [operand(value)]
    if isinstance(value, dict):
        return [found for part in value.values() for found in operands(part)]
    if isinstance(value, list):
        return [found for part in value for found in operands(part)]
    return []


def command(part: object) -> Command:
    """Reads a command."""
    if isinstance(part, dict) and "Command" in part:
        part = part["Command"]
    if isinstance(part, str):
        return Command(part)

    kind, value = next(iter(part.items()))
    if kind == "ChoiceStart":
        return Command(kind, value["result"]["Variable"], [operand(value["count"])])
    if kind == "UpdateUnlocks":
        first, target, *rest = (operand(part) for part in value)
        return Command(kind, target.number, [first, *rest])
    if isinstance(value, dict) and "target" in value:
        target = operand(value["target"])
        rest = [value[name] for name in SOURCES if name in value]
        return Command(kind, target.number, operands(rest), value.get("op", value.get("table")))
    if kind == "WriteTable":
        return Command(kind, None, [operand(value[name]) for name in ("value", "row", "column")], value["table"])
    return Command(kind, None, operands(value), value)


class Scripts:
    """All scripts, with the places that set, test, and read each variable."""

    def __init__(self, tool: str, rom: str):
        output = subprocess.run([tool, "--rom", rom, "export"], check=True, capture_output=True, text=True).stdout
        data = json.loads(output)
        self.variables = data["variables"]
        self.numbers = {variable["name"]: number for number, variable in enumerate(self.variables) if variable["name"]}
        self.segments = [self.segment(number, value) for number, value in enumerate(data["segments"])]

        self.groups: dict[int, list[int]] = defaultdict(list)
        self.callers: dict[int, set[int]] = defaultdict(set)
        self.before: dict[int, list[tuple[int, Branch]]] = defaultdict(list)
        self.writes: dict[int, list[tuple[int, Command]]] = defaultdict(list)
        self.tests: dict[int, list[tuple[int, Test]]] = defaultdict(list)
        for segment in self.segments:
            self.index(segment)
        self.starts = {group: numbers[0] for group, numbers in self.groups.items()}

    def segment(self, number: int, value: dict) -> Segment:
        """Reads a segment."""
        branches = []
        for branch in value["branches"]:
            tests = branch["tests"]
            if tests is not None:
                tests = [
                    Test(operand(test["left"]), test["relation"], operand(test["right"]), test["join"]) for test in tests
                ]
            branches.append(Branch(branch["to"], tests))
        branches.sort(key=lambda branch: branch.tests is None)

        transfer = value["transfer"]
        if transfer["kind"] not in ("none", "call"):
            branches = []
        commands = [command(part) for part in value["parts"]]
        return Segment(number, value["group"], commands, transfer["kind"], transfer.get("group"), branches)

    def index(self, segment: Segment) -> None:
        """Notes what a segment does, for look-ups by variable and by group."""
        self.groups[segment.group].append(segment.number)
        if segment.transfer == "call":
            self.callers[segment.target].add(segment.number)

        for part in segment.commands:
            if part.target is not None:
                self.writes[part.target].append((segment.number, part))
        for branch in segment.branches:
            self.before[branch.to].append((segment.number, branch))
            for test in branch.tests or []:
                for side in (test.left, test.right):
                    if side.is_variable:
                        self.tests[side.number].append((segment.number, test))

    def is_changing(self, side: Operand) -> bool:
        """Tells whether an operand is a variable that scripts can set."""
        return side.is_variable and self.variables[side.number]["kind"] not in (CONSTANT, RANDOM)

    def constant(self, side: Operand) -> int | None:
        """Returns the value of a number, or of a variable that never changes."""
        if not side.is_variable:
            return side.number
        variable = self.variables[side.number]
        return variable["value"] if variable["kind"] == CONSTANT else None

    def name(self, number: int) -> str:
        """Names a variable."""
        return self.variables[number]["name"] or f"v{number}"

    def show(self, side: Operand) -> str:
        """Writes an operand, with the value if it never changes."""
        if not side.is_variable:
            return str(side.number)
        value = self.constant(side)
        return self.name(side.number) + (f"(={value})" if value is not None else "")

    def show_command(self, part: Command) -> str:
        """Writes a command."""
        sources = [self.show(source) for source in part.sources]
        if part.kind == "Assign":
            return f"{self.name(part.target)} = {sources[0]}"
        if part.kind == "Compute":
            return f"{self.name(part.target)} = {sources[0]} {OPERATORS[part.detail]} {sources[1]}"
        if part.kind == "ReadTable":
            return f"{self.name(part.target)} = {part.detail}[{sources[0]}][{sources[1]}]"
        if part.kind == "WriteTable":
            return f"{part.detail}[{sources[1]}][{sources[2]}] = {sources[0]}"
        target = f" {self.name(part.target)}" if part.target is not None else ""
        return f"{part.kind}{target} {', '.join(sources)}".rstrip()

    def show_tests(self, tests: list[Test] | None) -> str:
        """Writes a condition."""
        if tests is None:
            return "else"
        return "".join(
            f"{self.show(test.left)} {RELATIONS[test.relation][0]} {self.show(test.right)}{JOINS[test.join]}"
            for test in tests
        )

    def place(self, number: int) -> str:
        """Names a segment by its group and its place in there."""
        group = self.segments[number].group
        return f"{group:#05x}+{number - self.starts[group]} ({number})"

    def entries(self) -> list[int]:
        """Returns the groups that the program can start."""
        return [
            group for group in self.groups if (not self.callers[group] or group in SHARED_GROUPS) and group not in DEBUG_GROUPS
        ]

    def closure(self, own: dict[int, set]) -> dict[int, set]:
        """Adds to the set of every group those of the groups that it calls, directly or not."""
        found = {group: set(values) for group, values in own.items()}
        changed = True
        while changed:
            changed = False
            for group, callers in self.callers.items():
                for caller in callers:
                    into = found[self.segments[caller].group]
                    size = len(into)
                    into |= found.get(group, set())
                    changed |= len(into) != size
        return found
