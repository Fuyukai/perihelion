"""Runs the scripts that the balance fixes change in the original interpreter, and prints what comes out.

    balance_check.py ROM SAVE_STATE

Take the state in melonDS at the title menu, with the same ROM. Compare the output for the ROM of the game with that for
the one from `perihelion-tool patch --balance`. Needs the `unicorn` package. See ../script-fixes.md.
"""

import struct
import sys

from fix_check import Runner
from script_oracle import GAME_STATE, LOAD_TEXT, MAIN, STUBS, TABLES, TERMINATE, UC_ARM_REG_R1

PARTY, SHIPS = 0, 1
LAUNCH, ENEMY_LAUNCH, DOGFIGHT, FLEE, CREW = 0x2EE, 0x243, 0x2EA, 0x5B, 0x82
RETURN_HOME, DEPARTURE = 0xEE, 0x16A
# The first row of the enemy, and the first of the player's ships in the space port.
ENEMY, OWNED = 5, 10

# Variables with the numbers of columns, in the party table and in that of the types of ships.
PRESENT, FIGHTERS, STATE, LAUNCHED, SHIP = 12, 33, 31, 29, 733
DURABILITY, TOTAL, STRENGTH = 28, 1031, 32
CREW_NOW, ROOM = 15, 21
SPEED, PLACE_IN_FLEET, BONUS = 30, 734, 1070
SQUAD, CATAPULTS = 249, 250
# Variables with fixed values.
IS_PRESENT, STOWED = 447, 846
IN_FLIGHT = 866
NO_ORDER, ANTI_AIR = 833, 751
ON_BOARD, NO_FIGHTERS = 864, 1033
WEAPONS, REACHES = 440, 834
# Variables of a battle.
ORDER, STANCE, GAUGE, PLAYER_GAUGE, HAS_ANTI_AIR = 767, 781, 1035, 1036, 831
HOLDS_ANTI_AIR = 382
PLAYER_SQUADRON, ENEMY_SQUADRON = 862, 863
ENEMY_FIGHTERS_AT, ENEMY_AT, ENEMY_SPEED = 861, 832, 389
FLAGSHIP_BONUS = 1785

NAMES = {1: "barrage", 2: "fire", 3: "dodge", 4: "melee", 5: "fighters", 6: "anti-air"}


class Fleet(Runner):
    """Runs whole scripts, one after the other, in a copy of the memory that keeps their results."""

    def on_call(self, uc, address, size, data):
        """Ends when a script returns, which leads to the first segment of all if nothing has called it."""
        if address == LOAD_TEXT and uc.reg_read(UC_ARM_REG_R1) == 0:
            self.outcome = "returned"
            uc.emu_stop()
            return
        super().on_call(uc, address, size, data)

    def begin(self) -> None:
        """Goes back to the state, without any ships."""
        self.original = getattr(self, "original", self.main)
        self.main = self.original
        self.variables = self.word_at(self.main, GAME_STATE + 0x24)
        segments = self.word_at(self.main, GAME_STATE + 0x10)
        self.starts: dict[int, int] = {}
        count = struct.unpack_from("<I", self.scx, 8)[0]
        for segment in range(count):
            group = struct.unpack_from("<H", self.main, segments - MAIN + segment * 0x1C)[0]
            self.starts.setdefault(group, segment)
        for row in range(ENEMY * 2):
            self.set(PARTY, row, PRESENT, 0)

    def get_variable(self, number: int) -> int:
        """Reads a variable."""
        return struct.unpack_from("<H", self.main, self.variables - MAIN + number * 4 + 2)[0]

    def set_variable(self, number: int, value: int) -> None:
        """Writes a variable."""
        self.put(self.variables - MAIN + number * 4 + 2, value)

    def put(self, at: int, value: int) -> None:
        """Writes a number of two bytes."""
        self.main = self.main[:at] + struct.pack("<H", value) + self.main[at + 2 :]

    def cell(self, table: int, row: int, name: int) -> int:
        """Finds a cell, by the variable that has the number of its column."""
        base = self.word_at(self.main, TABLES + table * 4) - MAIN
        columns = struct.unpack_from("<H", self.main, base)[0]
        return base + 4 + (row * columns + self.get_variable(name)) * 2

    def get(self, table: int, row: int, name: int) -> int:
        """Reads a cell."""
        return struct.unpack_from("<H", self.main, self.cell(table, row, name))[0]

    def set(self, table: int, row: int, name: int, value: int) -> None:
        """Writes a cell."""
        self.put(self.cell(table, row, name), value)

    def play(self, group: int, end: str = "returned") -> None:
        """Runs a script to its end."""
        outcome = self.run(self.starts[group], 2000).split()[0]
        if outcome != end:
            raise SystemExit(f"{group:#x} ended with {outcome}")
        self.main = bytes(self.uc.mem_read(MAIN, len(self.main)))


def carriers(fleet: Fleet, ships: int, fighters: int, durability: int, strength: int) -> None:
    """Gives each side the same carriers."""
    fleet.begin()
    for side in (0, ENEMY):
        for row in range(side, side + ships):
            values = {
                PRESENT: fleet.get_variable(IS_PRESENT),
                SHIP: 1,
                FIGHTERS: fighters,
                STATE: fleet.get_variable(STOWED),
                LAUNCHED: 0,
                DURABILITY: durability,
                TOTAL: durability * fighters,
                STRENGTH: strength,
            }
            for name, value in values.items():
                fleet.set(PARTY, row, name, value)


def main() -> None:
    """Prints every case."""
    with open(sys.argv[1], "rb") as rom, open(sys.argv[2], "rb") as state:
        fleet = Fleet(rom.read(), state.read(), STUBS, TERMINATE)

    carriers(fleet, 5, 50, 120, 30)
    fleet.set(SHIPS, 1, SQUAD, 4)
    fleet.set(SHIPS, 1, CATAPULTS, 4)
    for update in range(1, 5):
        fleet.play(LAUNCH)
        fleet.play(ENEMY_LAUNCH)
        rows = [fleet.get(PARTY, row, LAUNCHED) for row in range(10)]
        stowed = [fleet.get(PARTY, row, STATE) == fleet.get_variable(STOWED) for row in range(10)]
        state = [fleet.get_variable(number) for number in (PLAYER_SQUADRON, ENEMY_SQUADRON)]
        print(f"Launch, update {update}: {rows[:5]} {rows[5:]}, stowed {sum(stowed[:5])} {sum(stowed[5:])}, states {state}")

    for ships, fighters, durability in [(1, 50, 120), (3, 20, 40), (5, 50, 120)]:
        carriers(fleet, ships, fighters, durability, 30)
        for rounds in (1, 39):
            for _ in range(rounds):
                fleet.play(DOGFIGHT)
            full = fighters * durability
            lost = [full - fleet.get(PARTY, row, TOTAL) for row in [*range(ships), *range(ENEMY, ENEMY + ships)]]
            print(f"Dogfight, {ships} ships, {rounds} more: player {lost[:ships]}, enemy {lost[ships:]}")

    for title, player_state, stance in [
        ("fighters on board", ON_BOARD, NO_ORDER),
        ("fighters out", IN_FLIGHT, NO_ORDER),
        ("fighters out, anti-air on", IN_FLIGHT, ANTI_AIR),
    ]:
        carriers(fleet, 1, 0, 0, 0)
        fleet.set_variable(PLAYER_SQUADRON, fleet.get_variable(player_state))
        fleet.set_variable(ENEMY_SQUADRON, fleet.get_variable(NO_FIGHTERS))
        fleet.set_variable(HAS_ANTI_AIR, 1)
        fleet.set_variable(HOLDS_ANTI_AIR, 1)
        fleet.set_variable(GAUGE, 9000)
        fleet.set_variable(PLAYER_GAUGE, 0)
        fleet.set_variable(STANCE, fleet.get_variable(stance))
        fleet.set_variable(ORDER, 0)
        # A normal weapon in range: its type, and whether it reaches.
        start, reach = fleet.get_variable(WEAPONS), fleet.get_variable(REACHES)
        base = fleet.cell(PARTY, ENEMY, PRESENT) - fleet.get_variable(PRESENT) * 2
        fleet.put(base + start * 2, 10)
        fleet.put(base + (start + reach) * 2, 1)
        fleet.play(FLEE)
        order = fleet.get_variable(ORDER)
        print(f"Fleeing, {title}: {NAMES.get(order, order)}")

    # The slowest carrier has sunk, and the enemy still has its speed.
    carriers(fleet, 2, 10, 120, 30)
    for row, speed in [(0, 20), (1, 20), (ENEMY, 40), (ENEMY + 1, 12)]:
        fleet.set(PARTY, row, SPEED, speed)
    fleet.set(PARTY, ENEMY + 1, PRESENT, 0)
    fleet.set_variable(ENEMY_SPEED, 12)
    fleet.set_variable(ENEMY_FIGHTERS_AT, 1000)
    fleet.set_variable(ENEMY_AT, 0)
    fleet.play(RETURN_HOME)
    print(f"Way home, from 1000 at a speed of 40: {fleet.get_variable(ENEMY_FIGHTERS_AT)}")

    # Two types of ships lead a fleet of five in turn, and the second one has the larger bonus.
    fleet.begin()
    fleet.set(SHIPS, 1, BONUS, 10)
    fleet.set(SHIPS, 2, BONUS, 30)
    for place in range(5):
        fleet.set(PARTY, OWNED + place, PRESENT, fleet.get_variable(IS_PRESENT))
        fleet.set(PARTY, OWNED + place, SHIP, 2 if place == 1 else 1)
        fleet.set(PARTY, OWNED + place, PLACE_IN_FLEET, place + 1)
    fleet.play(DEPARTURE, "scene:0")
    fleet.play(DEPARTURE, "scene:0")
    bonuses = [fleet.get_variable(FLAGSHIP_BONUS)]
    fleet.set(PARTY, OWNED, PLACE_IN_FLEET, 2)
    fleet.set(PARTY, OWNED + 1, PLACE_IN_FLEET, 1)
    for _ in range(2):
        fleet.play(DEPARTURE, "scene:0")
        bonuses.append(fleet.get_variable(FLAGSHIP_BONUS))
    print(f"Flagship's bonus: {bonuses[0]}, after a change {bonuses[1]}, and after another visit {bonuses[2]}")

    fleet.begin()
    room = [1000, 200, 1000, 500, 300]
    for title, crew in [("full", room), ("100 each", [100] * 5)]:
        for row in range(5):
            fleet.set(PARTY, row, PRESENT, fleet.get_variable(IS_PRESENT))
            fleet.set(PARTY, row, ROOM, room[row] if crew is room else 1000)
            fleet.set(PARTY, row, CREW_NOW, crew[row])
        for runs in (1, 9):
            for _ in range(runs):
                fleet.play(CREW)
            print(f"Voyage, {title}, {runs} more: {[fleet.get(PARTY, row, CREW_NOW) for row in range(5)]}")


if __name__ == "__main__":
    main()
