"""Shows bugs of the battle and of two talks in the original interpreter, and prints what comes out.

    bug_check.py TOOL ROM SAVE_STATE

TOOL is `perihelion-tool`. Take the state in melonDS at the title menu, with the same ROM. Needs the `unicorn` package.
See ../original-bugs.md.
"""

import itertools
import random
import struct
import sys

from balance_check import Fleet
from script_model import Scripts
from script_oracle import MAIN, SEED, STUBS, TERMINATE

PARTY, SHIPS, WEAPONS, CHARACTERS = 0, 1, 3, 4
ENEMY = 5
# Scripts, by what they do.
CREW_TOTAL, MELEE_PLAN, MELEE_ROUND, MELEE_ORDER = 0x042, 0x18F, 0x2B9, 0x2DC
AI_RANGE, AI_TIMEOUT, COMMANDS, BATTLE_EVENT = 0x265, 0x04F, 0x0BB, 0x130
SKILLS, SHIP_STATS, START_LAUNCH, LAUNCH = 0x06F, 0x2A2, 0x0F1, 0x2EE
PAYMENT_CHECK, NADJA_JOINS = 10206, 8595

FIRE, DODGE, MELEE, BACK = 2, 3, 4, 3
IN_EVENT, WITHDRAWAL = 2, 4
SPECIAL = 6


class Battle(Fleet):
    """Runs scripts in a copy of the memory, with the developers' names for variables."""

    names: dict[str, int]

    def value(self, name: str) -> int:
        """Reads a variable."""
        return self.get_variable(self.names[name])

    def prepare(self, **values: int) -> None:
        """Writes variables."""
        for name, value in values.items():
            self.set_variable(self.names[name], value)

    def column(self, row: int, name: str) -> int:
        """Reads a cell of the party table."""
        return self.get(PARTY, row, self.names[name])

    def ship(self, row: int, **values: int) -> None:
        """Writes cells of the party table."""
        for name, value in values.items():
            self.set(PARTY, row, self.names[name], value)

    def fleets(self, **values: int) -> None:
        """Goes back to the state, with one ship on each side."""
        self.begin()
        for row in (0, ENEMY):
            self.ship(row, IPT_SITUATION=self.value("IB_USE_SIT_PA"), IPT_NAME_SHIP=1, **values)

    def start_of(self, row: int) -> int:
        """Finds the first column of a row of the party table."""
        return self.cell(PARTY, row, self.names["IPT_SITUATION"]) - self.value("IPT_SITUATION") * 2

    def clear(self, row: int, first: int, last: int) -> None:
        """Empties columns of a ship, by number."""
        for column in range(first, last + 1):
            self.put(self.start_of(row) + column * 2, 0)

    def advance(self, group: int) -> str:
        """Runs a script to its end, and tells how it ended."""
        outcome = self.run(self.starts[group], 2000).split()[0]
        self.main = bytes(self.uc.mem_read(MAIN, len(self.main)))
        return outcome

    def obeys(self, side: str) -> bool:
        """Tells whether a side can still dodge, if it tries again and again."""
        for _ in range(40):
            self.prepare(**{f"PB_{side}CMD": DODGE, f"PB_{side}CMD_AVOID": 1, f"PB_{side}CMD_GAUGE": 8000})
            self.play(COMMANDS)
            if self.value(f"PB_{side}CMD_ST") == DODGE:
                return True
        return False

    def shuffle(self) -> None:
        """Starts the random numbers somewhere else."""
        at = SEED - MAIN
        self.main = self.main[:at] + struct.pack("<I", random.getrandbits(32)) + self.main[at + 4 :]


def show_crew_total(battle: Battle) -> None:
    """The enemy's crew at the start of a melee adds up over all battles."""
    battle.fleets(IPT_CREW_A=300, IPT_CREW_B=300)
    battle.prepare(PB_VS=0)
    for number in range(1, 7):
        battle.play(CREW_TOTAL)
        total, before = battle.value("VB_HB_STAT_CREW"), battle.main

        # The last plan of 9 sets a flag, which tells it from the others.
        battle.prepare(VB_AI_HB_1ST=5, VB_AI_HB_2ND=5, VB_AI_HB_LAST=9, PB_HB_ECREW=300, VB_AI_HB_NOT=0)
        battle.prepare(PB_HB_ECMD_ST=0, VB_HB_ECMD_BY=0, VB_HB_ESP=0, PB_HB_FLAG_AAD=2, VB_CN_COM=1)
        battle.play(MELEE_PLAN)
        plan = "last plan" if battle.value("VB_AI_HB_VAN") else "an earlier plan"
        print(f"Melee {number}, an enemy with 300 of 300 people: total {total}, {plan}")
        battle.main = before


def show_melee_order(battle: Battle) -> None:
    """The enemy asks whether the player can start a melee."""
    battle.begin()
    before = battle.main
    for player in (0, 1):
        for enemy in (0, 1):
            battle.main = before
            battle.prepare(PB_PCMD_HB=player, PB_ECMD_HB=enemy, PB_ECMD=0, PB_ECMD_GAUGE=7000)
            battle.prepare(VB_EHB_CB_COM=500, VB_PHB_CN_COM=0)
            battle.play(MELEE_ORDER)
            order = "melee" if battle.value("PB_ECMD") == MELEE else "none"
            print(f"Enemy wants a melee, player may {player}, enemy may {enemy}: order {order}")


def show_range(battle: Battle) -> None:
    """The enemy takes the range of its weapons from the wrong ship and column."""
    battle.fleets()
    kind = battle.names["IWB_TYPE_A"]
    weapon = next(number for number in range(1, 60) if battle.get(WEAPONS, number, kind) == 1)
    before = battle.main
    first, each = battle.value("IB_PT_WEP_START"), battle.value("IB_PT_WSFT")
    reach, is_near = battle.value("IB_PT_WSFT_RG"), battle.value("IB_PT_WSFT_RGIN")
    for title, owner in [("player", 0), ("enemy", ENEMY)]:
        battle.main = before
        for row in range(owner, owner + 5):
            for place in range(5):
                battle.put(battle.start_of(row) + (first + each * place) * 2, weapon)
                battle.put(battle.start_of(row) + (first + each * place + reach) * 2, 800)
                battle.put(battle.start_of(row) + (is_near + place) * 2, 1111)
        battle.prepare(VT_CN_PT_NO_1=ENEMY)
        battle.play(AI_RANGE)
        found = battle.value("VT_CAL_RANGE")
        print(f"Range for the enemy, only the {title} has weapons, which reach 800, and 1111 in columns 7 to 11: {found}")


def show_timeout(battle: Battle) -> None:
    """An enemy that waited too long for its special command gives no order."""
    battle.begin()
    before = battle.main
    orders = []
    for _ in range(20):
        battle.main = before
        battle.shuffle()
        battle.prepare(VB_MODE_COM=SPECIAL, VB_STEP_COM=7, PB_ECMD=0)
        battle.play(AI_TIMEOUT)
        orders.append(battle.value("PB_ECMD"))
    print(f"Special command 7 after a timeout: orders {sorted(set(orders))}")


def show_race(battle: Battle) -> None:
    """A withdrawal that fails takes away the other side's commands."""
    battle.begin()
    before = battle.main
    for shooter, runner in (("P", "E"), ("E", "P")):
        obeyed, ignored, left, started, again = 0, 0, 0, 0, 0
        for _ in range(12):
            battle.main = before
            battle.shuffle()
            battle.prepare(PB_VS=0, PB_MAIN_OR_SUB=0, VB_MODE_BT=0, PB_AI_ENEMY=1, PB_CONDI_BT_END=0)
            for side in (shooter, runner):
                battle.prepare(**{f"PB_{side}CMD{name}": 0 for name in ("", "_ST", "_MOV", "_LEAVE", "_PUSH")})
                battle.prepare(**{f"PB_{side}CMD_GAUGE": 8000})
            battle.prepare(**{f"PB_{shooter}CMD": FIRE, f"PB_{shooter}CMD_FIRE": 1, "VB_COM_IN_CN": int(shooter == "E")})
            battle.prepare(**{f"PB_{runner}CMD_MOV": BACK, f"PB_{runner}CMD_LEAVE": 1})
            battle.prepare(**{f"VB_SPEED_{shooter}": 200, f"VB_SPEED_{runner}": 0})
            battle.play(COMMANDS)
            if battle.value(f"PB_{shooter}CMD_ST") != FIRE:
                raise SystemExit("The shot did not start")
            withdraws = battle.value("VB_BT_EV_FG") == WITHDRAWAL
            started += withdraws

            while battle.value("VB_MODE_BT") == IN_EVENT:
                battle.shuffle()
                if battle.advance(BATTLE_EVENT) != "returned":
                    left += 1
                    break
            else:
                works = battle.obeys(shooter)
                obeyed, ignored = obeyed + works, ignored + (not works)
                if withdraws:
                    continue

                # The attack came first, so the withdrawal needs another order.
                battle.prepare(**{"VB_MODE_BT": 0, f"PB_{runner}CMD_MOV": BACK, f"PB_{runner}CMD_LEAVE": 1})
                battle.prepare(**{f"PB_{shooter}CMD": 0, f"PB_{shooter}CMD_MOV": 0})
                battle.play(COMMANDS)
                again += battle.value("VB_BT_EV_FG") == WITHDRAWAL
        print(f"{shooter} fires as {runner} withdraws: {started} of 12 withdrawals start at once, {again} with a second order")
        print(f"    {left} fleets got away, and {shooter} obeys after {obeyed} of the {obeyed + ignored} other events")

    battle.main = before
    battle.prepare(PB_VS=0, VB_MODE_BT=0, PB_PCMD_ST=0, PB_ECMD_ST=0)
    print(f"Without a withdrawal: P obeys {battle.obeys('P')}")


def show_skills(battle: Battle) -> None:
    """The skill of gunners has no effect, and maintenance staff count twice."""
    skills = {"IPT_CSET_GUN1": ("ICR_GUNNAR_B", "IPT_CRE_GUN"), "IPT_CSET_MATE1": ("ICR_C_SHIP_B", "IPT_CRE_MATE")}
    for post, (skill, result) in skills.items():
        found = []
        for level in (10, 90):
            battle.fleets()
            battle.clear(0, 80, 114)
            battle.set(CHARACTERS, 20, battle.names[skill], level)
            battle.ship(0, **{post: 20})
            battle.prepare(VT_CAL_PT_NO_1=0)
            battle.play(SKILLS)
            found.append(battle.column(0, result))
        print(f"{result} with a skill of 10 and 90: {found}")

    found = []
    for staff in (0, 10, 40):
        battle.fleets()
        battle.ship(0, IPT_CRE_MAI=staff, IPT_MSET_HANGAR=0, IPT_MSET_MAINTE=0)
        battle.prepare(VT_CAL_PT_NO_1=0, VT_CAL_NAME_SHI=1)
        battle.play(SHIP_STATS)
        found.append(battle.column(0, "IPT_MAINTE"))
    print(f"IPT_MAINTE with IPT_CRE_MAI of 0, 10, and 40: {found}")


def show_relaunch(battle: Battle) -> None:
    """A squadron that was wiped out starts again at once."""
    for title, state in [("stowed", 0), ("still marked as launched", 1)]:
        battle.fleets(IPT_NAME_CV=1, IPT_LOAD_CV_B=20, IPT_HP_CV=10)
        for name, value in [("ISB_EJECT", 1), ("ISB_CATAPULT", 2)]:
            battle.set(SHIPS, 1, battle.names[name], value)
        battle.ship(0, IPT_SITU_STA_CV=state, IPT_CN_SORTI_CV=0)
        battle.prepare(PB_PCV_ST=0, VT_CN_PT_NO_1=0, PB_PCMD_GAUGE=9000)
        battle.play(START_LAUNCH)
        updates = 0
        while battle.value("PB_PCV_ST") == 1:
            battle.play(LAUNCH)
            updates += 1
        print(f"Launch of 20 fighters by 2, {title}: {updates} updates")


def show_injuries(battle: Battle) -> None:
    """A special attack in a melee hurts the leaders of the side that wins."""
    battle.begin()
    before = battle.main
    for special, order in itertools.product((5, 6, 7), (1, 2, 3)):
        hurt = {"P": 0, "E": 0}
        for _ in range(60):
            battle.main = before
            battle.shuffle()
            most = battle.value("PB_CN_HB_MAX")
            battle.prepare(PB_VS=0, PB_MAIN_OR_SUB=0, PB_HB_PCN=most, PB_HB_ECN=most, PB_HB_PCMD_ST=0)
            battle.prepare(PB_HB_ECMD_ST=0, PB_HB_PSPLV=1, PB_HB_ESPLV=1, VB_HB_PCMD_BY=special, VB_HB_ECMD_BY=order)
            leaders = {side: [f"PB_HB_{side}{who}_AC" for who in ("LE", "SL")] for side in hurt}
            battle.prepare(**{name: 3 for names in leaders.values() for name in names})
            battle.play(MELEE_ROUND)
            for side, names in leaders.items():
                hurt[side] += any(battle.value(name) < 3 for name in names)
        winner = ("the player", "the enemy", "nobody")[battle.value("PB_HB_FLAG_AAD")]
        print(f"Special {special} against order {order}, {winner} wins: hurt in {hurt['P']} and {hurt['E']} of 60 rounds")


def show_talks(battle: Battle) -> None:
    """Paying can hide Torlo from the list of trainees, and Nadja's last line never appears."""
    for tens, rest in [(0, 5000), (1, 100), (1, 99), (1, 0)]:
        battle.begin()
        battle.prepare(PC_MONEY_T=tens, PC_MONEY_D4=rest)
        battle.set(CHARACTERS, 13, battle.names["ICR_APPER"], 1)
        battle.run(PAYMENT_CHECK - 1, 6)
        print(f"Training on Subpremi with {tens * 10000 + rest} G, Torlo aboard: segment {battle.reached}")
    for state in (6, 7, 8):
        battle.begin()
        battle.prepare(SF_C_NAAJA=state)
        battle.run(NADJA_JOINS, 1)
        print(f"Nadja's mission is paid, SF_C_NAAJA is {state}: segment {battle.reached}")


def main() -> None:
    """Prints every case."""
    tool, rom, state = sys.argv[1:]
    scripts = Scripts(tool, rom)
    with open(rom, "rb") as game, open(state, "rb") as saved:
        battle = Battle(game.read(), saved.read(), STUBS, TERMINATE)
    battle.names = scripts.numbers
    random.seed(1)

    for show in (
        show_crew_total,
        show_melee_order,
        show_range,
        show_timeout,
        show_race,
        show_skills,
        show_relaunch,
        show_injuries,
        show_talks,
    ):
        show(battle)


if __name__ == "__main__":
    main()
