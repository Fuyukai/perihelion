#!/usr/bin/env python3
"""Compares the index of the scripts with a text search of their listings.

    index_check.py TOOL ROM

TOOL is `perihelion-tool`. For every variable, the segments that `uses` prints have to be those
whose listing from `show` names it, in the same role."""

import re
import subprocess
import sys
from collections import defaultdict

GROUPS = 945
NAME = re.compile(r"[A-Za-z_]\w*")
SEGMENT = re.compile(r"\+\d+ \(segment (\d+)\)")
SETS = re.compile(r"    (\w+) = (.*)")
CHOOSES = re.compile(r"    choose (\w+):")
UNLOCKS = re.compile(r"    update unlocks (\S+), (\S+), (.*)")


def run(*arguments: str) -> list[str]:
    return subprocess.run(arguments, check=True, capture_output=True, text=True).stdout.splitlines()


def roles(line: str) -> list[tuple[str, str]]:
    """Returns the words of a line with the role that each would have as a variable."""
    if line.startswith("      "):
        shown = " ".join(re.findall(r"\{(.*?)\}", line))
        return [("read", word) for word in NAME.findall(shown)]
    if line.startswith("    if "):
        return [("tested", word) for word in NAME.findall(line)]
    if match := CHOOSES.fullmatch(line):
        return [("set", match[1])]
    if match := UNLOCKS.fullmatch(line):
        return [("set", match[2]), *(("read", word) for word in NAME.findall(f"{match[1]} {match[3]}"))]
    if match := SETS.fullmatch(line):
        return [("set", match[1]), *(("read", word) for word in NAME.findall(match[2]))]
    return [("read", word) for word in NAME.findall(line)]


def main() -> None:
    tool, rom = sys.argv[1:]
    indexed = defaultdict(set)
    for line in run(tool, "--rom", rom, "uses"):
        _, name, role, _, segment = line.split(" ")
        indexed[name].add((role, int(segment)))

    listed = defaultdict(set)
    segment = None
    for line in run(tool, "--rom", rom, "show", *map(str, range(GROUPS))):
        if match := SEGMENT.fullmatch(line):
            segment = int(match[1])
            continue
        for role, word in roles(line):
            if word in indexed:
                listed[word].add((role, segment))

    missing = [(name, *use) for name in indexed for use in listed[name] - indexed[name]]
    extra = [(name, *use) for name in indexed for use in indexed[name] - listed[name]]

    print(f"{len(indexed)} variables, {sum(map(len, indexed.values()))} uses")
    print(f"only in the listings: {len(missing)}", *missing[:20], sep="\n  ")
    print(f"only in the index: {len(extra)}", *extra[:20], sep="\n  ")
    sys.exit(bool(missing or extra))


if __name__ == "__main__":
    main()
