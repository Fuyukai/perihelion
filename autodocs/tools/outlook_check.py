#!/usr/bin/env python3
"""Compares what the options of choices are said to change with what then runs.

    outlook_check.py ADDRESS [SEED] [ROUNDS]

A debugger has to run at ADDRESS, such as http://127.0.0.1:7391, and its history is replaced, so
start one for this with `--headless --title`. From the start of a new game, each script group is run
by hand, and up to ROUNDS choices in it are made at random. Until the next choice, or until the
scene ends, everything that the page calls certain has to run, and nothing may run that it only
lists for other options.
"""

import json
import random
import sys
import urllib.request

LONGEST_WAY = 150


class Debugger:
    """The page's side of a running debugger."""

    def __init__(self, address: str) -> None:
        self.address = address.rstrip("/")

    def do(self, action: str, **values: int) -> dict:
        body = json.dumps({"do": action, **values}).encode()
        request = urllib.request.Request(f"{self.address}/do", body, {"Content-Type": "application/json"})
        return json.load(urllib.request.urlopen(request))

    def groups(self) -> list[dict]:
        return json.load(urllib.request.urlopen(f"{self.address}/groups"))


def choices(view: dict) -> list[dict]:
    return [way for way in view["ways"] if way["choice"] is not None]


def scene(view: dict) -> int:
    return view["visits"][-1]["at"]


def effects(way: dict) -> list[dict]:
    return way["consequences"]["changes"] + way["consequences"]["position"]


def runs(effect: dict, ran: set) -> bool:
    return any((place["group"], place["offset"]) in ran for place in effect["places"])


def onward(debugger: Debugger, view: dict) -> tuple[dict, set, bool]:
    """Steps to the next choice or scene. Returns where that is, what ran, and whether it got there."""
    start, ran = scene(view), set()

    for _ in range(LONGEST_WAY):
        if scene(view) != start:
            return view, ran, True
        ran.add((view["group"], view["offset"]))
        # A script without a caller returns to segment 0, and goes around there.
        if choices(view) or (view["group"], view["offset"]) == (0, 0):
            return view, ran, True

        following = debugger.do("step")
        if following["position"] == view["position"]:
            return view, ran, True
        view = following

    return view, ran, False


def compare(chosen: dict, ways: list[dict], ran: set, ended: bool) -> list[str]:
    own = effects(chosen)
    texts = {effect["text"] for effect in own}
    certain = [effect for effect in own if effect["is_certain"]]
    problems = [f"did not run: {e['text']}" for e in certain if ended and not runs(e, ran)]

    if chosen["consequences"]["more"] or chosen["consequences"]["is_partial"]:
        return problems
    others = [effect for way in ways for effect in effects(way) if effect["text"] not in texts]
    return problems + [f"ran unexpectedly: {e['text']}" for e in others if runs(e, ran)]


def main() -> None:
    debugger = Debugger(sys.argv[1])
    random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
    rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 6

    view = debugger.do("restart")
    for text in ("Start", "New Game"):
        way = next(way for way in choices(view) if way["text"] == text)
        view = debugger.do("choose", choice=way["choice"])
    start = view["position"]
    made, places, certain, wrong = 0, set(), 0, 0

    for group in debugger.groups():
        debugger.do("go", to=start)
        view = debugger.do("run", group=group["id"])

        for _ in range(rounds):
            begun = scene(view)
            view, _, _ = onward(debugger, view)
            ways = choices(view)
            if scene(view) != begun or not ways or not ways[0]["consequences"]:
                break

            title, chosen = view["title"], random.choice(ways)
            made += 1
            places.add(title)
            certain += sum(effect["is_certain"] for effect in effects(chosen))
            before = scene(view)
            view = debugger.do("choose", choice=chosen["choice"])
            ran, ended = set(), True
            if scene(view) == before:
                view, ran, ended = onward(debugger, view)

            for problem in compare(chosen, ways, ran, ended):
                wrong += 1
                print(f"{title} | {chosen['text']} | {problem}")

    print(f"{made} choices at {len(places)} places, {certain} certain changes, {wrong} wrong")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
