#!/usr/bin/env python3
"""Compares the scripts in the form of programs with their listings.

    source_check.py TOOL ROM

TOOL is `perihelion-tool`. For every group, the program that `show --source` prints is read back. Each
segment in it has to do the same as in the listing from `show`, and to go to the same place, for many
random values of the variables that decide it."""

import random
import re
import subprocess
import sys
from collections import Counter

GROUPS = 945
TRIES = 60
NAME = re.compile(r"[A-Za-z_]\w*")
CHANGE = re.compile(r"(\w+) ([-+*/%])= (.*)")
LINE = re.compile(r"(?: *\+(\d+)| {4,}) \| ( *)(.*)")
OPTION = re.compile(r"(\d+) “(.*?)”(?: or |$)")
ENDS = ("return", "jump to ", "leave for ")


def show(tool: str, rom: str, *options: str) -> list[list[str]]:
    """Returns the lines of every group."""
    command = [tool, "--rom", rom, "show", *options, *map(str, range(GROUPS))]
    text = subprocess.run(command, check=True, capture_output=True, text=True).stdout
    return [part.splitlines()[1:] for part in re.split(r"^group (?=0x)", text, flags=re.M)[1:]]


def holds(condition: str, values: dict[str, int]) -> bool:
    text = condition.replace("&&", " and ").replace("||", " or ")
    names = {name: values[name] for name in NAME.findall(text) if name not in ("and", "or", "not")}
    return bool(eval(text, {}, names))


# Listings


def read_listing(lines: list[str]) -> list[dict]:
    segments = []
    for line in lines:
        if line.startswith("+"):
            segments.append({"does": [], "branches": [], "last": None, "options": []})
            continue
        if not line:
            continue

        segment, text = segments[-1], line.strip()
        if match := re.fullmatch(r"if (.*) -> \+(\d+)", text) if line.startswith("    if ") else None:
            segment["branches"].append((match[1], int(match[2])))
        elif match := re.fullmatch(r"    (?:else )?-> \+(\d+)", line):
            segment["last"] = int(match[1])
        elif re.fullmatch(r"    (else )?stop", line):
            segment["last"] = "stop"
        elif segment["does"] and any(does.startswith("choose ") for does in segment["does"]) and (
            match := re.fullmatch(r"      (\d+): (.*)", line)
        ):
            segment["options"].append(match[2].strip())
        elif line.startswith("      "):
            segment["does"].append("> " + line[6:])
        else:
            segment["does"].append(line[4:])
    return segments


def listed_next(segment: dict, values: dict[str, int]):
    if segment["last"] is None:
        return segment["does"][-1]
    for condition, target in segment["branches"]:
        if holds(condition, values):
            return target
    return segment["last"]


# Programs. A block is a list of statements, each a tuple that starts with its kind.


def read_block(lines: list[tuple], at: int) -> tuple[list, int]:
    """Reads statements until a line that closes the block."""
    block = []
    while at < len(lines):
        number, text = lines[at]
        if text.startswith("}"):
            return block, at
        if number is not None:
            block.append(("segment", number))
        at += 1

        if text.startswith("> "):
            block.append(("does", text))
        elif text.startswith("// "):
            pass
        elif text == "loop {":
            body, at = read_block(lines, at)
            block.append(("loop", body))
            at += 1
        elif text.startswith("if "):
            arms = []
            condition = text[3:-2]
            while True:
                body, at = read_block(lines, at)
                arms.append((condition, body))
                text = lines[at][1]
                at += 1
                if text == "}":
                    break
                condition = None if text == "} else {" else re.fullmatch(r"} else if (.*) {", text)[1]
            block.append(("if", arms))
        elif match := re.fullmatch(r"choose (\w+) {", text):
            arms = []
            while lines[at][1] != "}":
                names = lines[at][1].removesuffix(" => {")
                options = None if names == "otherwise" else OPTION.findall(names)
                body, at = read_block(lines, at + 1)
                arms.append((options, body))
                at += 1
            at += 1
            block.append(("choose", match[1], arms))
        elif match := re.fullmatch(r"go to \+(\d+)", text):
            block.append(("go", int(match[1])))
        elif text in ("break", "continue", "stop"):
            block.append((text,))
        elif text.startswith(ENDS):
            block.append(("end", text))
        else:
            block.append(("does", text))
    return block, at


def read_program(lines: list[str]) -> list:
    found = []
    for line in filter(None, lines):
        number, _, text = LINE.fullmatch(line).groups()
        if not text.startswith(("> ", "// ")):
            text = text.split(" // ")[0]
        found.append((None if number is None else int(number), text))
    block, at = read_block(found, 0)
    assert at == len(found), "a block does not end"
    return block


def places(block: list, path: tuple = ()):
    """Lists the start of every segment, with the blocks around it."""
    for position, statement in enumerate(block):
        here = (*path, (block, position, statement[0]))
        if statement[0] == "segment":
            yield statement[1], here
        elif statement[0] == "loop":
            yield from places(statement[1], here)
        elif statement[0] in ("if", "choose"):
            for _, body in statement[-1]:
                yield from places(body, here)


def run(path: tuple, values: dict[str, int], does: list[str]):
    """Runs a program from the start of a segment to that of the next one."""
    path = [(block, position) for block, position, _ in path]
    path[-1] = (path[-1][0], path[-1][1] + 1)

    for _ in range(1000):
        block, position = path[-1]
        if position == len(block):
            path.pop()
            if not path:
                return "nothing follows"
            outer, at = path[-1]
            if outer[at][0] == "loop":
                path.append((outer[at][1], 0))
            else:
                path[-1] = (outer, at + 1)
            continue

        statement = block[position]
        match statement[0]:
            case "segment" | "go":
                return statement[1]
            case "stop":
                return "stop"
            case "does":
                does.append(statement[1])
                path[-1] = (block, position + 1)
            case "end":
                does.append(statement[1])
                return statement[1]
            case "loop":
                path.append((statement[1], 0))
            case "break" | "continue":
                while path[-1][0][path[-1][1]][0] != "loop":
                    path.pop()
                outer, at = path[-1]
                if statement[0] == "break":
                    path[-1] = (outer, at + 1)
                else:
                    path.append((outer[at][1], 0))
            case "if":
                bodies = [body for test, body in statement[1] if test is None or holds(test, values)]
                path[-1] = (block, position)
                path.append((bodies[0], 0)) if bodies else path.__setitem__(-1, (block, position + 1))
            case "choose":
                does.append(f"choose {statement[1]}:")
                chosen = str(values[statement[1]])
                arms = statement[2]
                bodies = [body for options, body in arms if options is None or chosen in dict(options)]
                path.append((bodies[0], 0))
    return "endless"


def expand(line: str) -> str:
    match = CHANGE.fullmatch(line)
    return f"{match[1]} = {match[1]} {match[2]} {match[3]}" if match else line


def pick_values(segment: dict, dice: random.Random) -> dict[str, int]:
    """Makes up values close to the numbers that the segment compares."""
    text = " ".join(condition for condition, _ in segment["branches"])
    numbers = [int(number) for number in re.findall(r"(?<!\w)-?\d+", text)] or [0]
    names = NAME.findall(text + " " + " ".join(does for does in segment["does"] if does.startswith("choose ")))
    values = {name: dice.choice(numbers) + dice.choice((-1, 0, 0, 0, 1)) for name in names}
    for does in segment["does"]:
        if does.startswith("choose "):
            values[does[7:-1]] = dice.randrange(len(segment["options"]))
    return values


def check(listing: list[str], program: list[str], counts: Counter) -> list[str]:
    dice = random.Random(1)
    segments = read_listing(listing)
    problems = []
    seen = set()

    program_block = read_program(program)
    for number, path in places(program_block):
        segment = segments[number]
        counts["repeated"] += number in seen
        seen.add(number)
        for _ in range(TRIES if segment["branches"] else 1):
            values = pick_values(segment, dice)
            does = []
            found, wanted = run(path, values, does), listed_next(segment, values)
            if found != wanted:
                problems.append(f"+{number} goes to {found}, and not to {wanted}, with {values}")
                break
            does = [expand(line) for line in does]
            told = [line for line in does if not re.match(r"> \d+: ", line)]
            if told != segment["does"]:
                problems.append(f"+{number} does {told}, and not {segment['does']}")
                break

    # Each option of a choice has to be there, with its own text.
    def options(block: list) -> list:
        return [
            option
            for statement in block
            for option in (
                [text for found, body in statement[2] for text in [*(name for _, name in found or []), *options(body)]]
                if statement[0] == "choose"
                else [text for _, body in statement[1] for text in options(body)]
                if statement[0] == "if"
                else options(statement[1])
                if statement[0] == "loop"
                else [statement[1].split(":", 1)[1].strip()]
                if statement[0] == "does" and re.match(r"> \d+: ", statement[1])
                else []
            )
        ]

    listed = Counter(option for segment in segments for option in segment["options"])
    if listed != Counter(options(program_block)):
        problems.append(f"options differ: {listed - Counter(options(program_block))}")
    if missing := set(range(len(segments))) - seen:
        problems.append(f"missing: {sorted(missing)}")
    return problems


def main() -> None:
    tool, rom = sys.argv[1:]
    counts = Counter()
    wrong = 0

    programs = show(tool, rom, "--source")
    for group, (listing, program) in enumerate(zip(show(tool, rom), programs, strict=True)):
        for problem in check(listing, program, counts):
            wrong += 1
            print(f"{group:#x} {problem[:400]}")
        jumps = sum(bool(re.search(r"\| *go to ", line)) for line in program)
        counts["jumps"] += jumps
        counts["groups with jumps"] += jumps > 0

    print(f"{len(programs)} groups, {wrong} problems")
    print(*(f"{name}: {count}" for name, count in counts.items()), sep="\n")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
